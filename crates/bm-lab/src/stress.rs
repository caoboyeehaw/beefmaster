//! `bm-lab stress`: every no-put catalog strategy through synthetic crash scenarios.
//!
//! **The prices here are generated, not market data.** Market data cannot be downloaded where
//! the newer strategies (S69-S98) were written, so this asks a narrower question than a
//! backtest: given a crash of a known shape, does a rule step aside before the bottom, and
//! which rules (especially those on leveraged funds) lose most of their money?
//!
//! The generator is a five-factor model on daily log returns:
//!
//! * `market` (equity beta), `tech` (technology and semiconductors over the market) and
//!   `commod` (broad commodities) are random walks whose total move over each scenario phase is
//!   fixed (the draws in a phase are demeaned, then the phase's target is spread evenly), with
//!   the phase's volatility;
//! * `rates`: the 10-year (`^TNX`) and 13-week (`^IRX`) yields, in percent, and `credit`: the
//!   high-yield spread, are level paths that hit each phase's end level exactly, with noise.
//!
//! Each fund or stock is `betas x factors - duration x yield change - credit duration x spread
//! change + carry + idiosyncratic noise`. The factors hit each phase's target exactly; the
//! idiosyncratic noise is a plain random walk (not demeaned: pinning it to zero per phase made
//! every fund's lead over its peers revert, round 21), so a fund lands near, not on, its
//! factor-implied move. Correlations come only from shared factors, and rise in crashes because factor vol
//! rises faster than idiosyncratic vol. Leveraged funds are built from their index's daily
//! simple return times 2 or 3, less a 0.95% fee and the borrowing cost at the bill rate.
//! `^VIX` is 1.1 x the EWMA vol of the synthetic SPY plus 2.5 points; `^VIX3M` follows a slower
//! average of the same shocks with a noisy term premium of its own (see `vix_curve`), so it
//! sits above the VIX in calm markets, below it when vol jumps, and the crossing is not a fixed
//! VIX level.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::{catalog, BacktestRequest, BacktestResult, StrategyInfo};
use bm_core::Bar;

use crate::cli::{days_from_civil, write};
use crate::report::ymd;

/// Bars of steady bull market before every scenario, so 12-month and 200-day rules are warm.
pub const WARMUP: usize = 440;
/// Trading starts this many bars before the warm-up ends: a calm lead-in to measure exposure.
pub const LEAD: usize = 126;
/// Leveraged funds: (symbol, index it tracks, daily multiple).
pub const LEVERED: [(&str, &str, f64); 9] = [
    ("UPRO", "SPY", 3.0),
    ("SSO", "SPY", 2.0),
    ("TQQQ", "QQQ", 3.0),
    ("QLD", "QQQ", 2.0),
    ("SOXL", "SOXX", 3.0),
    ("TECL", "XLK", 3.0),
    ("TNA", "IWM", 3.0),
    ("LABU", "XBI", 3.0),
    ("TMF", "TLT", 3.0),
];
/// Annual expense ratio charged on every leveraged fund.
pub const LEVER_FEE: f64 = 0.0095;
/// Buy-and-hold rows printed beside the strategies.
const REFERENCE: [&str; 12] = [
    "SPY", "QQQ", "SOXX", "IWM", "VTV", "TLT", "IEF", "HYG", "GLD", "DBC", "UPRO", "TQQQ",
];
const MORE_REFERENCE: [&str; 3] = ["SOXL", "TMF", "SSO"];
/// First calendar day of every synthetic series (a Monday far from real data on purpose).
const FIRST_DAY: (i64, i64, i64) = (2050, 1, 3);
/// A drawdown this deep in any seed counts as a blow-up.
pub const BLOWUP_DD: f64 = 0.75;
/// Exposure counts as cut when the beta to the crash asset near the trough is below this
/// fraction of the beta before the peak.
const CUT_RATIO: f64 = 0.5;
/// Below this pre-peak beta the strategy was not exposed to the crash asset to begin with.
const MIN_BETA: f64 = 0.15;
const COMMOD_VOL: f64 = 0.18;
const TNX_NOISE: f64 = 0.045;
const IRX_NOISE: f64 = 0.01;
const SPREAD_NOISE: f64 = 0.03;

// ------------------------------------------------------------------ random numbers

/// SplitMix64: small and reproducible on every platform.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        let (a, b) = (self.uniform(), self.uniform());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

/// FNV-1a: a stable seed per name (std's hasher is not stable across releases).
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

fn stream(seed: u64, a: &str, b: &str) -> Rng {
    let mut r = Rng(seed ^ fnv(a).rotate_left(17) ^ fnv(b));
    r.next_u64();
    r
}

// ------------------------------------------------------------------ scenarios

/// One stretch of a scenario. Moves are totals over the phase; yields and the spread are
/// levels reached at its last bar, in percent.
#[derive(Debug, Clone, Copy)]
pub struct Phase {
    pub name: &'static str,
    pub days: usize,
    /// Simple total return of the market factor.
    pub market: f64,
    /// Simple total return of the tech factor (technology over the market).
    pub tech: f64,
    /// Simple total return of the commodity factor.
    pub commod: f64,
    pub tnx: f64,
    pub irx: f64,
    pub spread: f64,
    /// Annualised vol of the market factor; idiosyncratic and commodity vol scale with it.
    pub vol: f64,
    pub tech_vol: f64,
}

#[allow(clippy::too_many_arguments)]
pub(crate) const fn ph(
    name: &'static str,
    days: usize,
    market: f64,
    tech: f64,
    commod: f64,
    tnx: f64,
    irx: f64,
    spread: f64,
    vol: f64,
    tech_vol: f64,
) -> Phase {
    Phase {
        name,
        days,
        market,
        tech,
        commod,
        tnx,
        irx,
        spread,
        vol,
        tech_vol,
    }
}

pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    pub about: &'static str,
    /// Starting ^TNX, ^IRX and high-yield spread, percent.
    pub levels: (f64, f64, f64),
    pub phases: Vec<Phase>,
    /// The asset whose peak and trough define the crash window (None: no crash).
    pub crash: Option<&'static str>,
}

/// The six scenarios. Each follows a warm-up of `WARMUP` calm bull-market bars.
pub fn scenarios() -> Vec<Scenario> {
    let up = 0.10;
    let down = 1.0 / 1.1 - 1.0;
    let chop: Vec<Phase> = (0..8)
        .map(|i| {
            let (m, t) = if i % 2 == 0 {
                (up, 0.03)
            } else {
                (down, 1.0 / 1.03 - 1.0)
            };
            ph("swing", 95, m, t, 0.0, 3.0, 2.0, 3.5, 0.20, 0.10)
        })
        .collect();
    vec![
        Scenario {
            id: "steady_bull",
            title: "Steady bull",
            about: "Three years of a calm uptrend (market +45%, vol 13%), flat rates.",
            levels: (3.0, 2.0, 3.5),
            phases: vec![ph("bull", 756, 0.45, 0.10, 0.06, 3.3, 2.2, 3.2, 0.13, 0.08)],
            crash: None,
        },
        Scenario {
            id: "slow_crash_2008",
            title: "2008-like slow crash",
            about: "A year-long slide, then a panic: market factor -57% over 490 bars, \
                    high-yield spread 3% to 17%, 10-year yield 5.0% to 2.3%, bills to zero, \
                    commodities up then -55%, then a 250-bar recovery.",
            levels: (5.0, 4.8, 3.0),
            phases: vec![
                ph("rollover", 120, -0.05, 0.0, 0.10, 4.6, 3.5, 5.0, 0.17, 0.08),
                ph(
                    "decline", 200, -0.18, -0.03, 0.25, 4.0, 1.6, 8.0, 0.22, 0.09,
                ),
                ph(
                    "crash", 110, -0.38, -0.05, -0.50, 2.3, 0.05, 17.0, 0.55, 0.15,
                ),
                ph(
                    "final_leg",
                    60,
                    -0.12,
                    0.0,
                    -0.10,
                    2.8,
                    0.10,
                    16.0,
                    0.40,
                    0.12,
                ),
                ph(
                    "recovery", 250, 0.55, 0.08, 0.25, 3.6, 0.10, 7.0, 0.24, 0.10,
                ),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "v_crash_2020",
            title: "2020-like V crash",
            about: "Market -34% in 23 bars at 85% vol, yields 1.6% to 0.7%, spread to 8.5%, then \
                    a fast rebound led by tech and a year of recovery.",
            levels: (1.8, 1.55, 3.5),
            phases: vec![
                ph("melt_up", 40, 0.05, 0.03, 0.02, 1.6, 1.55, 3.3, 0.12, 0.08),
                ph("crash", 23, -0.34, 0.02, -0.30, 0.7, 0.05, 8.5, 0.85, 0.15),
                ph("rebound", 60, 0.30, 0.08, 0.05, 0.65, 0.10, 6.0, 0.40, 0.12),
                ph(
                    "recovery", 200, 0.22, 0.08, 0.25, 0.95, 0.08, 3.8, 0.20, 0.10,
                ),
                ph("bull", 180, 0.14, 0.04, 0.15, 1.5, 0.05, 3.2, 0.14, 0.08),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "rates_2022",
            title: "2022-like stock and bond selloff",
            about: "Stocks -28% (tech worse) in three legs while the 10-year yield rises 1.5% to \
                    4.2% and bills 0% to 4%: long Treasuries -35%, no safe haven but cash; \
                    commodities up first; then a recovery under an inverted curve.",
            levels: (1.5, 0.05, 3.0),
            phases: vec![
                ph(
                    "first_leg",
                    60,
                    -0.09,
                    -0.06,
                    0.25,
                    2.4,
                    0.5,
                    3.8,
                    0.24,
                    0.12,
                ),
                ph(
                    "second_leg",
                    100,
                    -0.14,
                    -0.10,
                    0.05,
                    3.2,
                    2.5,
                    5.5,
                    0.27,
                    0.12,
                ),
                ph(
                    "bear_rally",
                    45,
                    0.12,
                    0.05,
                    -0.05,
                    2.7,
                    2.6,
                    4.5,
                    0.20,
                    0.10,
                ),
                ph(
                    "third_leg",
                    70,
                    -0.14,
                    -0.08,
                    -0.12,
                    4.2,
                    4.0,
                    5.2,
                    0.25,
                    0.12,
                ),
                ph(
                    "recovery", 230, 0.22, 0.15, -0.05, 3.8, 5.0, 4.0, 0.17, 0.10,
                ),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "sideways_chop",
            title: "Sideways chop",
            about: "Three years of +10% / -9.1% swings every 95 bars at 20% vol: the market ends \
                    where it started; rates flat.",
            levels: (3.0, 2.0, 3.5),
            phases: chop,
            crash: None,
        },
        Scenario {
            id: "tech_crash",
            title: "Tech-only crash",
            about: "A tech run-up, then semiconductors -60% and QQQ -34% over 250 bars while the \
                    market factor falls 10% (value and defensive sectors -1% to -5%, SPY -19% \
                    from its tech weight), then a rotation-led recovery.",
            levels: (3.0, 2.0, 3.5),
            phases: vec![
                ph(
                    "tech_bubble",
                    150,
                    0.10,
                    0.22,
                    0.03,
                    3.3,
                    2.3,
                    3.2,
                    0.17,
                    0.14,
                ),
                ph(
                    "tech_crash",
                    250,
                    -0.10,
                    -0.409,
                    0.05,
                    2.5,
                    1.5,
                    4.5,
                    0.24,
                    0.32,
                ),
                ph("rotation", 300, 0.14, 0.05, 0.08, 3.0, 1.8, 3.6, 0.16, 0.14),
            ],
            crash: Some("QQQ"),
        },
    ]
}

/// The calm bull market every scenario starts with, at the scenario's starting levels.
fn warmup(sc: &Scenario) -> Phase {
    let years = WARMUP as f64 / 252.0;
    let g = |a: f64| (1.0 + a).powf(years) - 1.0;
    let (tnx, irx, spread) = sc.levels;
    ph(
        "warm_up",
        WARMUP,
        g(0.10),
        g(0.03),
        g(0.02),
        tnx,
        irx,
        spread,
        0.14,
        0.08,
    )
}

// ------------------------------------------------------------------ assets

#[derive(Debug, Clone, Copy)]
enum Carry {
    None,
    /// The 10-year yield plus a term premium, percent.
    Tnx(f64),
    Irx,
    /// The 10-year yield plus the high-yield spread.
    HighYield,
}

/// Factor loadings of one synthetic series. `dur` is duration to ^TNX, `bill_dur` to ^IRX,
/// `credit` to the high-yield spread; `drift` an annual return on top (DBC's roll cost).
#[derive(Debug, Clone, Copy)]
struct Profile {
    sym: &'static str,
    m: f64,
    t: f64,
    c: f64,
    dur: f64,
    bill_dur: f64,
    credit: f64,
    idio: f64,
    carry: Carry,
    drift: f64,
}

const fn eq(
    sym: &'static str,
    m: f64,
    t: f64,
    c: f64,
    dur: f64,
    credit: f64,
    idio: f64,
) -> Profile {
    Profile {
        sym,
        m,
        t,
        c,
        dur,
        bill_dur: 0.0,
        credit,
        idio,
        carry: Carry::None,
        drift: 0.0,
    }
}

const fn bond(sym: &'static str, dur: f64, bill_dur: f64, credit: f64, carry: Carry) -> Profile {
    Profile {
        sym,
        m: 0.0,
        t: 0.0,
        c: 0.0,
        dur,
        bill_dur,
        credit,
        idio: 0.01,
        carry,
        drift: 0.0,
    }
}

/// Every unlevered series the catalog's default symbols need. Unknown symbols fall back to a
/// generic high-beta stock (`fallback`).
const PROFILES: [Profile; 50] = [
    eq("SPY", 1.0, 0.2, 0.0, 0.0, 0.0, 0.01),
    eq("VTI", 1.02, 0.2, 0.0, 0.0, 0.2, 0.02),
    eq("QQQ", 1.0, 0.6, 0.0, 0.0, 0.0, 0.03),
    eq("DIA", 0.95, 0.1, 0.0, 0.0, 0.0, 0.03),
    // Equal-weight S&P 500: less tech, more credit and small-cap risk (the blends' breadth
    // signal, RSP / SPY, reads it).
    eq("RSP", 1.05, -0.05, 0.0, 0.0, 0.5, 0.03),
    eq("XLK", 1.0, 0.8, 0.0, 0.0, 0.0, 0.04),
    eq("SOXX", 1.2, 1.5, 0.0, 0.0, 0.0, 0.08),
    eq("IWM", 1.2, 0.0, 0.0, 0.0, 1.0, 0.08),
    eq("XBI", 1.2, 0.3, 0.0, 0.0, 1.0, 0.25),
    eq("VTV", 0.9, -0.1, 0.0, 0.0, 0.5, 0.03),
    eq("SCHD", 0.85, -0.1, 0.0, 0.0, 0.3, 0.04),
    eq("DVY", 0.85, -0.1, 0.0, 2.0, 0.5, 0.05),
    eq("XLB", 1.0, 0.0, 0.3, 0.0, 0.3, 0.08),
    eq("XLE", 0.8, -0.1, 0.6, 0.0, 0.5, 0.12),
    eq("XLF", 1.15, -0.1, 0.0, 0.0, 3.0, 0.08),
    eq("XLI", 1.05, 0.0, 0.1, 0.0, 0.3, 0.06),
    eq("XLP", 0.6, -0.1, 0.0, 0.0, 0.0, 0.06),
    eq("XLU", 0.5, -0.1, 0.0, 5.0, 0.0, 0.08),
    eq("XLV", 0.7, 0.0, 0.0, 0.0, 0.0, 0.07),
    eq("XLY", 1.1, 0.2, 0.0, 0.0, 0.3, 0.07),
    eq("VNQ", 1.0, -0.1, 0.0, 6.0, 1.5, 0.10),
    eq("EFA", 0.85, 0.0, 0.1, 0.0, 0.3, 0.08),
    eq("EEM", 1.1, 0.1, 0.3, 0.0, 0.5, 0.12),
    eq("VWO", 1.1, 0.1, 0.3, 0.0, 0.5, 0.12),
    eq("EWA", 0.9, -0.1, 0.4, 0.0, 0.3, 0.12),
    eq("EWC", 0.9, -0.1, 0.4, 0.0, 0.3, 0.10),
    // Gold: commodities, and up when yields fall (a duration of 5).
    eq("GLD", 0.0, 0.0, 0.3, 5.0, 0.0, 0.13),
    Profile {
        drift: -0.02,
        ..eq("DBC", 0.0, 0.0, 1.0, 0.0, 0.0, 0.03)
    },
    bond("TLT", 17.0, 0.0, 0.0, Carry::Tnx(0.3)),
    bond("IEF", 7.5, 0.0, 0.0, Carry::Tnx(-0.2)),
    bond("SHY", 0.0, 1.9, 0.0, Carry::Irx),
    bond("AGG", 6.0, 0.0, 0.5, Carry::Tnx(0.3)),
    Profile {
        m: 0.15,
        ..bond("HYG", 4.0, 0.0, 4.0, Carry::HighYield)
    },
    eq("AAPL", 1.1, 0.7, 0.0, 0.0, 0.0, 0.25),
    eq("MSFT", 1.0, 0.7, 0.0, 0.0, 0.0, 0.22),
    eq("GOOGL", 1.1, 0.7, 0.0, 0.0, 0.0, 0.25),
    eq("AMZN", 1.2, 0.7, 0.0, 0.0, 0.0, 0.28),
    eq("META", 1.2, 0.8, 0.0, 0.0, 0.0, 0.32),
    eq("NFLX", 1.2, 0.7, 0.0, 0.0, 0.0, 0.38),
    eq("TSLA", 1.4, 0.8, 0.0, 0.0, 0.0, 0.50),
    eq("NVDA", 1.3, 1.6, 0.0, 0.0, 0.0, 0.35),
    eq("AMD", 1.3, 1.6, 0.0, 0.0, 0.0, 0.40),
    eq("AVGO", 1.2, 1.4, 0.0, 0.0, 0.0, 0.28),
    eq("MU", 1.3, 1.7, 0.0, 0.0, 0.0, 0.40),
    eq("JPM", 1.1, -0.1, 0.0, 0.0, 3.0, 0.20),
    eq("XOM", 0.8, -0.1, 0.6, 0.0, 0.3, 0.20),
    eq("JNJ", 0.6, -0.1, 0.0, 0.0, 0.0, 0.15),
    eq("PG", 0.55, -0.1, 0.0, 0.0, 0.0, 0.15),
    eq("UNH", 0.8, 0.0, 0.0, 0.0, 0.0, 0.20),
    eq("BRK-B", 0.85, -0.1, 0.0, 0.0, 0.5, 0.15),
];

/// Profile of any symbol not in `PROFILES`: a generic high-beta stock.
const FALLBACK: Profile = eq("?", 1.1, 0.3, 0.0, 0.0, 0.5, 0.30);

// ------------------------------------------------------------------ generator

/// One synthetic market: aligned daily bars for every symbol, plus where each phase sits.
pub struct World {
    pub t: Vec<i64>,
    /// First trading bar (bars before it are warm-up history).
    pub start: usize,
    /// (phase name, first bar, last bar), warm-up included.
    pub phases: Vec<(&'static str, usize, usize)>,
    pub bars: HashMap<String, Vec<Bar>>,
    /// Symbols that were not in the profile table and got the generic stock profile.
    pub fallback: Vec<String>,
}

/// Daily log returns: per phase `days` normal draws at `vol`, demeaned, plus the phase's
/// total log move spread evenly, so each phase ends exactly on its target.
fn factor(rng: &mut Rng, phases: &[Phase], f: impl Fn(&Phase) -> (f64, f64)) -> Vec<f64> {
    let mut out = Vec::new();
    for p in phases {
        let (total, vol) = f(p);
        let sd = vol / 252f64.sqrt();
        let z: Vec<f64> = (0..p.days).map(|_| rng.normal() * sd).collect();
        let mean = z.iter().sum::<f64>() / p.days as f64;
        out.extend(z.iter().map(|x| x - mean + total / p.days as f64));
    }
    out
}

/// Idiosyncratic daily log returns: per phase `days` normal draws at `vol`, *not* demeaned, so
/// a fund's own noise is a random walk across phases. Round 21: demeaning it like the factors
/// (so each phase's idiosyncratic total was exactly zero) made every fund's lead over the others
/// revert by the end of its phase, or of its 1-4 month stretch in the roughened holdout shapes:
/// relative strength turned into a losing bet (see docs/STRATEGY-LAB.md, "Round 21").
fn idio_walk(rng: &mut Rng, phases: &[Phase], vol: impl Fn(&Phase) -> f64) -> Vec<f64> {
    let mut out = Vec::new();
    for p in phases {
        let sd = vol(p) / 252f64.sqrt();
        out.extend((0..p.days).map(|_| rng.normal() * sd));
    }
    out
}

/// A level path (percent) from `start` that ends each phase exactly on `end(p)`.
fn level(
    rng: &mut Rng,
    phases: &[Phase],
    start: f64,
    end: impl Fn(&Phase) -> f64,
    noise: impl Fn(&Phase) -> f64,
) -> Vec<f64> {
    let mut out = Vec::new();
    let mut x = start;
    for p in phases {
        let target = end(p);
        let step = (target - x) / p.days as f64;
        let sd = noise(p);
        let z: Vec<f64> = (0..p.days).map(|_| rng.normal() * sd).collect();
        let mean = z.iter().sum::<f64>() / p.days as f64;
        for (i, dz) in z.iter().enumerate() {
            x += step + dz - mean;
            if i + 1 == p.days {
                x = target;
            }
            out.push(x);
        }
    }
    out
}

/// How much a phase's vol exceeds normal (16%): scales idiosyncratic and commodity noise.
fn stress(p: &Phase) -> f64 {
    (p.vol / 0.16).sqrt()
}

fn calendar(n: usize) -> Vec<i64> {
    let (y, m, d) = FIRST_DAY;
    let mut day = days_from_civil(y, m, d);
    let mut t = Vec::with_capacity(n);
    while t.len() < n {
        let wd = (day + 4).rem_euclid(7); // 0 = Sunday
        if (1..=5).contains(&wd) {
            t.push(day * 86_400 + 14 * 3_600 + 1_800);
        }
        day += 1;
    }
    t
}

fn flat_bars(t: &[i64], v: &[f64]) -> Vec<Bar> {
    t.iter()
        .zip(v)
        .map(|(&t, &x)| Bar {
            t,
            open: x,
            high: x,
            low: x,
            close: x,
            adj_close: x,
            volume: 0.0,
        })
        .collect()
}

/// Bars of a fund that returns `k` times its base's daily return, less fees and financing.
pub fn lever(base: &[Bar], irx: &[f64], k: f64) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::with_capacity(base.len());
    let mut prev = 100.0;
    for (i, b) in base.iter().enumerate() {
        let bp = if i == 0 { b.open } else { base[i - 1].close };
        let cost = (LEVER_FEE + (k - 1.0) * irx[i] / 100.0) / 252.0;
        let px = |x: f64| (prev * (1.0 + k * (x / bp - 1.0))).max(1e-4);
        let close = (prev * (1.0 + k * (b.close / bp - 1.0) - cost)).max(1e-4);
        let open = px(b.open);
        let (hi, lo) = (px(b.high), px(b.low));
        out.push(Bar {
            t: b.t,
            open,
            high: hi.max(open).max(close),
            low: lo.min(open).min(close),
            close,
            adj_close: close,
            volume: b.volume,
        });
        prev = close;
    }
    out
}

/// Long-run vol the 3-month VIX reverts to, annualised.
const VIX3M_LONG_RUN: f64 = 0.18;
/// Average term premium of ^VIX3M over the vol it expects, in VIX points.
const VIX3M_PREMIUM: f64 = 1.8;

/// `^VIX` and `^VIX3M` from the synthetic SPY. `^VIX` is 1.1 x the EWMA (lambda 0.94) vol of
/// SPY + 2.5, clamped to 9..85. `^VIX3M` prices the variance expected over three months: 35% the
/// same fast EWMA, 45% a slow EWMA (lambda 0.985, half-life about 46 bars) of the same SPY
/// shocks and 20% a long-run 18%, plus the same 2.5 points and a term premium of its own that
/// mean-reverts (AR(1), 0.97 a bar, 0.25-point daily shocks around 1.8 points). So the curve
/// inverts when vol jumps faster than the slow average can follow (the start of a crash), is
/// back in contango while the VIX is still high once the slow average has caught up, and the
/// level at which it inverts moves from seed to seed and day to day.
fn vix_curve(spy: &[Bar], rng: &mut Rng) -> (Vec<f64>, Vec<f64>) {
    let mut fast = 0.14f64.powi(2) / 252.0;
    let mut slow = fast;
    let mut prem = VIX3M_PREMIUM;
    let (mut vix, mut vix3m) = (Vec::with_capacity(spy.len()), Vec::with_capacity(spy.len()));
    for i in 0..spy.len() {
        if i > 0 {
            let r = (spy[i].close / spy[i - 1].close).ln();
            fast = 0.94 * fast + 0.06 * r * r;
            slow = 0.985 * slow + 0.015 * r * r;
        }
        prem = VIX3M_PREMIUM + 0.97 * (prem - VIX3M_PREMIUM) + 0.25 * rng.normal();
        let three = 252.0 * (0.35 * fast + 0.45 * slow) + 0.2 * VIX3M_LONG_RUN.powi(2);
        vix.push((110.0 * (252.0 * fast).sqrt() + 2.5).clamp(9.0, 85.0));
        vix3m.push((110.0 * three.sqrt() + 2.5 + prem).clamp(10.0, 75.0));
    }
    (vix, vix3m)
}

/// Generate one scenario for one seed: the warm-up, then the scenario's phases, for every
/// profile, every leveraged fund, the four index series and any `extra` symbols.
pub fn generate(sc: &Scenario, seed: u64, extra: &[String]) -> World {
    let mut phases = vec![warmup(sc)];
    phases.extend(sc.phases.iter().copied());
    let n: usize = phases.iter().map(|p| p.days).sum();
    let t = calendar(n);
    let mut spans = Vec::new();
    let mut a = 0;
    let mut phase_of = Vec::with_capacity(n);
    for (k, p) in phases.iter().enumerate() {
        spans.push((p.name, a, a + p.days - 1));
        phase_of.extend(std::iter::repeat_n(k, p.days));
        a += p.days;
    }

    let mut rng = stream(seed, sc.id, "factors");
    let lg = |x: f64| (1.0 + x).ln();
    let mkt = factor(&mut rng, &phases, |p| (lg(p.market), p.vol));
    let tech = factor(&mut rng, &phases, |p| (lg(p.tech), p.tech_vol));
    let com = factor(&mut rng, &phases, |p| {
        (lg(p.commod), COMMOD_VOL * stress(p))
    });
    let (tnx0, irx0, sp0) = sc.levels;
    let tnx = level(
        &mut rng,
        &phases,
        tnx0,
        |p| p.tnx,
        |p| TNX_NOISE * stress(p),
    );
    let irx: Vec<f64> = level(&mut rng, &phases, irx0, |p| p.irx, |_| IRX_NOISE)
        .into_iter()
        .map(|x| x.max(0.02))
        .collect();
    let spread: Vec<f64> = level(
        &mut rng,
        &phases,
        sp0,
        |p| p.spread,
        |p| SPREAD_NOISE * stress(p) * stress(p),
    )
    .into_iter()
    .map(|x| x.max(0.5))
    .collect();
    let d = |v: &[f64], i: usize| if i == 0 { 0.0 } else { v[i] - v[i - 1] };

    let mut profiles: Vec<(String, Profile)> =
        PROFILES.iter().map(|p| (p.sym.to_string(), *p)).collect();
    let mut fell_back = Vec::new();
    for s in extra {
        let known = profiles.iter().any(|p| p.0 == *s)
            || LEVERED.iter().any(|l| l.0 == s.as_str())
            || s.starts_with('^');
        if !known && !fell_back.contains(s) {
            profiles.push((s.clone(), FALLBACK));
            fell_back.push(s.clone());
        }
    }

    let mut bars: HashMap<String, Vec<Bar>> = HashMap::new();
    for (sym, pr) in &profiles {
        let mut r = stream(seed, sc.id, sym);
        let idio = idio_walk(&mut r, &phases, |p| pr.idio * stress(p));
        let mut prev = 100.0;
        let mut v = Vec::with_capacity(n);
        for i in 0..n {
            let p = &phases[phase_of[i]];
            let carry = match pr.carry {
                Carry::None => 0.0,
                Carry::Tnx(x) => (tnx[i] + x) / 100.0 / 252.0,
                Carry::Irx => irx[i] / 100.0 / 252.0,
                Carry::HighYield => (tnx[i] + spread[i]) / 100.0 / 252.0,
            };
            let ret = pr.m * mkt[i] + pr.t * tech[i] + pr.c * com[i]
                - pr.dur * d(&tnx, i) / 100.0
                - pr.bill_dur * d(&irx, i) / 100.0
                - pr.credit * d(&spread, i) / 100.0
                + carry
                + pr.drift / 252.0
                + idio[i];
            // Rough daily vol of this series in this phase, for the open/high/low.
            let sd = ((pr.m * p.vol).powi(2)
                + (pr.t * p.tech_vol).powi(2)
                + (pr.c * COMMOD_VOL).powi(2)
                + (pr.idio * stress(p)).powi(2)
                + (pr.dur * TNX_NOISE * stress(p) * 252f64.sqrt() / 100.0).powi(2))
            .sqrt()
                / 252f64.sqrt();
            let close = prev * ret.exp();
            let open = prev * (0.3 * ret + 0.2 * sd * r.normal()).exp();
            let high = open.max(close) * (0.5 * sd * r.normal().abs()).exp();
            let low = open.min(close) * (-0.5 * sd * r.normal().abs()).exp();
            v.push(Bar {
                t: t[i],
                open,
                high,
                low,
                close,
                adj_close: close,
                volume: 5.0e7,
            });
            prev = close;
        }
        bars.insert(sym.clone(), v);
    }
    for (sym, base, k) in LEVERED {
        let b = lever(&bars[base], &irx, k);
        bars.insert(sym.to_string(), b);
    }

    let (vix, vix3m) = vix_curve(&bars["SPY"], &mut stream(seed, sc.id, "^VIX3M"));
    bars.insert("^VIX".into(), flat_bars(&t, &vix));
    bars.insert("^VIX3M".into(), flat_bars(&t, &vix3m));
    bars.insert("^TNX".into(), flat_bars(&t, &tnx));
    bars.insert("^IRX".into(), flat_bars(&t, &irx));
    World {
        start: WARMUP - LEAD,
        t,
        phases: spans,
        bars,
        fallback: fell_back,
    }
}

// ------------------------------------------------------------------ analysis

/// The crash window of one world: peak and trough of the crash asset after trading starts.
#[derive(Debug, Clone, Copy)]
pub struct Crash {
    pub peak: usize,
    pub trough: usize,
    /// The crash asset's return from peak to trough.
    pub ret: f64,
}

pub fn crash_window(w: &World, asset: &str) -> Option<Crash> {
    let c: Vec<f64> = w.bars.get(asset)?.iter().map(|b| b.close).collect();
    let trough = (w.start..c.len()).min_by(|&a, &b| c[a].total_cmp(&c[b]))?;
    let peak = (w.start..=trough).max_by(|&a, &b| c[a].total_cmp(&c[b]))?;
    (trough > peak + 2).then(|| Crash {
        peak,
        trough,
        ret: c[trough] / c[peak] - 1.0,
    })
}

/// Result of one strategy on one world.
#[derive(Debug, Clone, Default)]
pub struct RunStats {
    pub ret: f64,
    pub max_dd: f64,
    pub exposure: f64,
    pub crash_ret: Option<f64>,
    pub beta_pre: Option<f64>,
    pub beta_late: Option<f64>,
}

impl RunStats {
    /// Some(true) when exposure to the crash asset was cut before the trough; None when the
    /// strategy was not exposed to it before the peak (or there is no crash).
    pub fn cut(&self) -> Option<bool> {
        match (self.beta_pre, self.beta_late) {
            (Some(p), Some(l)) if p >= MIN_BETA => Some(l < CUT_RATIO * p),
            _ => None,
        }
    }
}

fn beta(s: &[f64], a: &[f64], from: usize, to: usize) -> Option<f64> {
    let rets = |v: &[f64]| -> Vec<f64> { (from + 1..=to).map(|i| v[i] / v[i - 1] - 1.0).collect() };
    let (x, y) = (rets(a), rets(s));
    if x.len() < 4 {
        return None;
    }
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let cov: f64 = x.iter().zip(&y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let var: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
    (var > 0.0).then(|| cov / var)
}

/// Equity `eq` on the world calendar (NaN before trading), scored against the crash window.
pub fn analyse(eq: &[f64], exposure: f64, w: &World, crash: Option<(&str, Crash)>) -> RunStats {
    let live: Vec<f64> = eq[w.start..]
        .iter()
        .copied()
        .filter(|x| x.is_finite())
        .collect();
    let mut peak = f64::MIN;
    let mut dd: f64 = 0.0;
    for &x in &live {
        peak = peak.max(x);
        dd = dd.max(1.0 - x / peak);
    }
    let mut st = RunStats {
        ret: live
            .last()
            .zip(live.first())
            .map_or(0.0, |(l, f)| l / f - 1.0),
        max_dd: dd,
        exposure,
        ..RunStats::default()
    };
    if let Some((asset, c)) = crash {
        let a: Vec<f64> = w.bars[asset].iter().map(|b| b.close).collect();
        let ok = |i: usize| eq[i].is_finite();
        if ok(c.peak) && ok(c.trough) {
            st.crash_ret = Some(eq[c.trough] / eq[c.peak] - 1.0);
        }
        // Before the peak: up to 63 bars ending at it (the first 21 trading bars when the
        // peak comes too early to leave 10).
        let first = (w.start + 2).max(c.peak.saturating_sub(63));
        let (pa, pb) = if c.peak >= first + 10 {
            (first, c.peak)
        } else {
            (w.start + 2, w.start + 23)
        };
        let late = ((c.trough - c.peak) / 3).clamp(5, 21);
        if (pa..=pb).all(ok) {
            st.beta_pre = beta(eq, &a, pa, pb);
        }
        let lf = c.trough.saturating_sub(late).max(c.peak);
        if (lf..=c.trough).all(ok) {
            st.beta_late = beta(eq, &a, lf, c.trough);
        }
    }
    st
}

/// A backtest's equity mapped onto the world calendar (NaN where it has no bar).
pub(crate) fn on_calendar(
    res: &BacktestResult,
    w: &World,
    index: &HashMap<i64, usize>,
) -> Vec<f64> {
    let mut eq = vec![f64::NAN; w.t.len()];
    for (t, e) in res.t.iter().zip(&res.equity) {
        if let Some(&i) = index.get(t) {
            eq[i] = *e;
        }
    }
    eq
}

// ------------------------------------------------------------------ the run

/// One row of the report: a catalog strategy, a buy-and-hold reference or the blend (or, in
/// `stress_guard`, a guarded strategy, kind "guarded").
#[derive(Debug, Clone)]
pub(crate) struct RowDef {
    pub(crate) id: String,
    pub(crate) kind: &'static str,
    pub(crate) strategy: String,
    pub(crate) symbols: Vec<String>,
    pub(crate) family: &'static str,
    pub(crate) levered: bool,
    /// Parameter overrides (empty: the catalog defaults).
    pub(crate) params: Vec<(String, f64)>,
}

pub(crate) const BLEND: &str = "zoo_equal_weight";

pub(crate) fn rows(only: Option<&[String]>) -> Vec<RowDef> {
    let lev = |s: &[String]| s.iter().any(|x| LEVERED.iter().any(|l| l.0 == x.as_str()));
    let mut v: Vec<RowDef> = catalog()
        .into_iter()
        .filter(|i: &StrategyInfo| !bm_blend::uses_puts(&i.id) && i.id != "buy_hold")
        .filter(|i| only.is_none_or(|o| o.iter().any(|x| x == &i.id)))
        .map(|i| RowDef {
            family: bm_blend::family(&i.id),
            levered: lev(&i.required_symbols),
            id: i.id.clone(),
            kind: "strategy",
            strategy: i.id,
            symbols: Vec::new(),
            params: Vec::new(),
        })
        .collect();
    for s in REFERENCE.iter().chain(&MORE_REFERENCE) {
        let symbols = vec![s.to_string()];
        v.push(RowDef {
            id: format!("hold {s}"),
            kind: "reference",
            strategy: "buy_hold".into(),
            levered: lev(&symbols),
            symbols,
            family: "buy and hold",
            params: Vec::new(),
        });
    }
    v
}

struct Opts {
    out: PathBuf,
    seeds: u64,
    seed: u64,
    threads: usize,
    only: Option<Vec<String>>,
    scenarios: Option<Vec<String>>,
    /// The zoo's output folder (`blends/*.json`, `leaderboard.csv`) for the blend section.
    zoo: PathBuf,
    blends: bool,
    /// Also run each guarded strategy at guard 0 to 4 (`stress_guard`).
    guard: bool,
}

const USAGE: &str = "usage: bm-lab stress [--out docs/lab/stress] [--seeds 10] [--seed 1] \
[--threads N] [--strategies a,b] [--scenarios steady_bull,slow_crash_2008,...] \
[--zoo docs/lab/zoo] [--no-blends] [--no-guard]
       bm-lab stress --unseen [--help]  (out-of-sample check: fresh seeds and perturbed shapes)
Runs every no-put catalog strategy (default parameters) through six SYNTHETIC crash scenarios
(generated prices, not market data) and writes stress.md and stress.csv; then each strategy with
a crash guard at guard 0 to 4 (stress_guard.csv and a Crash guard section near the top of
stress.md), and the app's allocator templates, the zoo's exported blends and family-balanced
sets from the zoo leaderboard (stress_blends.csv and a Blends section).";

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        out: PathBuf::from("docs/lab/stress"),
        seeds: 10,
        seed: 1,
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        only: None,
        scenarios: None,
        zoo: PathBuf::from("docs/lab/zoo"),
        blends: true,
        guard: true,
    };
    let list = |v: &str| v.split(',').map(|x| x.trim().to_string()).collect();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--out" => o.out = PathBuf::from(val()?),
            "--seeds" => o.seeds = val()?.parse().map_err(|_| "bad --seeds")?,
            "--seed" => o.seed = val()?.parse().map_err(|_| "bad --seed")?,
            "--threads" => o.threads = val()?.parse().map_err(|_| "bad --threads")?,
            "--strategies" => o.only = Some(list(val()?)),
            "--scenarios" => o.scenarios = Some(list(val()?)),
            "--zoo" => o.zoo = PathBuf::from(val()?),
            "--no-blends" => o.blends = false,
            "--no-guard" => o.guard = false,
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    if o.seeds == 0 {
        return Err("--seeds must be at least 1".into());
    }
    Ok(o)
}

pub fn main(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "--unseen") {
        let rest: Vec<String> = args.iter().filter(|a| *a != "--unseen").cloned().collect();
        return crate::stress_unseen::main(&rest);
    }
    let o = match parse(args) {
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        x => x?,
    };
    let defs = rows(o.only.as_deref());
    let gdefs = if o.guard {
        crate::stress_guard::rows(o.only.as_deref())
    } else {
        Vec::new()
    };
    // Guarded rows run alongside the others (their ids differ, and the equal-weight blend
    // takes only kind "strategy"), so the main report and CSV are unchanged by them.
    let all: Vec<RowDef> = defs.iter().chain(&gdefs).cloned().collect();
    let mut need: Vec<String> = Vec::new();
    for i in catalog() {
        for s in i.required_symbols.iter().chain(&i.optional_symbols) {
            if !need.contains(s) {
                need.push(s.clone());
            }
        }
    }
    let (mut bdefs, mut bnotes) = (Vec::new(), Vec::new());
    // The study sets again at tilt 0, for one sensitivity note (not in the tables or CSV).
    let mut zdefs = Vec::new();
    if o.blends {
        bdefs = crate::stress_blends::templates();
        let (z, n) = crate::stress_blends::zoo_blends(&o.zoo.join("blends"));
        bdefs.extend(z);
        bnotes.extend(n);
        let (f, n) = crate::stress_blends::study_sets(&o.zoo.join("leaderboard.csv"));
        bdefs.extend(f);
        bnotes.extend(n);
        zdefs = crate::stress_blends::study_sets_tilt0(&o.zoo.join("leaderboard.csv"));
        for s in crate::stress_blends::symbols(&bdefs) {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let scs: Vec<Scenario> = scenarios()
        .into_iter()
        .filter(|s| {
            o.scenarios
                .as_ref()
                .is_none_or(|l| l.iter().any(|x| x == s.id))
        })
        .collect();
    if scs.is_empty() {
        return Err("no scenario matches --scenarios".into());
    }
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let mut results: Vec<ScenarioResult> = Vec::new();
    let mut blend_results: Vec<Vec<crate::stress_blends::BlendWorld>> = Vec::new();
    let mut tilt0_results: Vec<Vec<crate::stress_blends::BlendWorld>> = Vec::new();
    for sc in &scs {
        let mut bw = Vec::new();
        let mut zw = Vec::new();
        let mut res = ScenarioResult {
            id: sc.id,
            stats: HashMap::new(),
            errors: HashMap::new(),
            shape: Vec::new(),
            fallback: Vec::new(),
        };
        for k in 0..o.seeds {
            let seed = o.seed.wrapping_add(k);
            let w = generate(sc, seed, &need);
            res.fallback.clone_from(&w.fallback);
            let one = run_world(sc, &w, &all, o.threads);
            for (id, r) in one.0 {
                match r {
                    Ok(s) => res.stats.entry(id).or_default().push(s),
                    Err(e) => {
                        res.errors.entry(id).or_insert(e);
                    }
                }
            }
            res.shape.push(one.1);
            if !bdefs.is_empty() {
                bw.push(crate::stress_blends::run_world(sc, &w, &bdefs, o.threads));
            }
            if !zdefs.is_empty() {
                zw.push(crate::stress_blends::run_world(sc, &w, &zdefs, o.threads));
            }
            eprintln!("stress: {} seed {seed} done", sc.id);
        }
        results.push(res);
        blend_results.push(bw);
        tilt0_results.push(zw);
    }
    let blends_md = if bdefs.is_empty() {
        String::new()
    } else {
        write(
            &o.out.join("stress_blends.csv"),
            &crate::stress_blends::csv(&scs, &bdefs, &blend_results),
        )?;
        crate::stress_blends::markdown(&scs, &bdefs, &blend_results, &bnotes)
            + &crate::stress_blends::tilt_note(&scs, &bdefs, &blend_results, &zdefs, &tilt0_results)
    };
    let guard_md = if gdefs.is_empty() {
        String::new()
    } else {
        write(
            &o.out.join("stress_guard.csv"),
            &crate::stress_guard::csv(&scs, &gdefs, &results),
        )?;
        crate::stress_guard::markdown(&scs, &gdefs, &results)
    };
    write(&o.out.join("stress.csv"), &csv(&scs, &defs, &results))?;
    write(
        &o.out.join("stress.md"),
        &markdown(&scs, &defs, &results, &o, &guard_md, &blends_md),
    )?;
    eprintln!("wrote {}", o.out.join("stress.md").display());
    Ok(())
}

/// Shape of one world: the crash asset's peak-to-trough, the ^VIX peak and ^TNX at the first
/// and last trading bar.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shape {
    crash: Option<f64>,
    vix_max: f64,
    tnx: (f64, f64),
}

pub(crate) struct ScenarioResult {
    pub(crate) id: &'static str,
    /// Per row id, one entry per seed that ran, in seed order.
    pub(crate) stats: HashMap<String, Vec<RunStats>>,
    pub(crate) errors: HashMap<String, String>,
    shape: Vec<Shape>,
    fallback: Vec<String>,
}

type WorldRun = (Vec<(String, Result<RunStats, String>)>, Shape);

pub(crate) fn run_world(sc: &Scenario, w: &World, defs: &[RowDef], threads: usize) -> WorldRun {
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let crash = sc.crash.and_then(|a| crash_window(w, a).map(|c| (a, c)));
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(def) = defs.get(i) else { break };
                let req = BacktestRequest {
                    strategy: def.strategy.clone(),
                    symbols: def.symbols.clone(),
                    params: def.params.iter().cloned().collect(),
                    start: Some(w.t[w.start]),
                    ..BacktestRequest::default()
                };
                let r = bm_backtest::run(&req, &w.bars)
                    .map_err(|e| e.to_string())
                    .map(|res| {
                        let eq = on_calendar(&res, w, &index);
                        (eq, res.metrics.exposure)
                    });
                out.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
            });
        }
    });
    let mut done = out.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|x| x.0);

    // Equal weight of every no-put strategy that ran, rebalanced daily.
    let members: Vec<&(Vec<f64>, f64)> = done
        .iter()
        .filter(|(i, _)| defs[*i].kind == "strategy")
        .filter_map(|(_, r)| r.as_ref().ok())
        .collect();
    let mut rows: Vec<(String, Result<RunStats, String>)> = done
        .iter()
        .map(|(i, r)| {
            let st = r
                .as_ref()
                .map(|(eq, x)| analyse(eq, *x, w, crash))
                .map_err(Clone::clone);
            (defs[*i].id.clone(), st)
        })
        .collect();
    if !members.is_empty() {
        let n = w.t.len();
        let mut blend = vec![f64::NAN; n];
        blend[w.start] = 1.0;
        for i in w.start + 1..n {
            let rs: Vec<f64> = members
                .iter()
                .filter(|m| m.0[i].is_finite() && m.0[i - 1].is_finite())
                .map(|m| m.0[i] / m.0[i - 1] - 1.0)
                .collect();
            let r = if rs.is_empty() {
                0.0
            } else {
                rs.iter().sum::<f64>() / rs.len() as f64
            };
            blend[i] = blend[i - 1] * (1.0 + r);
        }
        let x = members.iter().map(|m| m.1).sum::<f64>() / members.len() as f64;
        rows.push((BLEND.into(), Ok(analyse(&blend, x, w, crash))));
    }

    let vix = &w.bars["^VIX"];
    let tnx = &w.bars["^TNX"];
    let shape = Shape {
        crash: crash.map(|c| c.1.ret),
        vix_max: vix[w.start..].iter().map(|b| b.close).fold(0.0, f64::max),
        tnx: (tnx[w.start].close, tnx[tnx.len() - 1].close),
    };
    (rows, shape)
}

// ------------------------------------------------------------------ output

pub(crate) fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Seed summary of one row in one scenario.
#[derive(Debug, Clone, Default)]
pub(crate) struct Agg {
    pub(crate) n: usize,
    pub(crate) ret: f64,
    pub(crate) ret_worst: f64,
    pub(crate) dd: f64,
    pub(crate) dd_worst: f64,
    pub(crate) exposure: f64,
    pub(crate) crash_ret: Option<f64>,
    pub(crate) beta_pre: Option<f64>,
    pub(crate) beta_late: Option<f64>,
    pub(crate) cut: usize,
    pub(crate) exposed: usize,
    pub(crate) blowups: usize,
}

pub(crate) fn agg(v: &[RunStats]) -> Agg {
    let col = |f: &dyn Fn(&RunStats) -> f64| -> Vec<f64> { v.iter().map(f).collect() };
    let opt = |f: &dyn Fn(&RunStats) -> Option<f64>| -> Option<f64> {
        let mut x: Vec<f64> = v.iter().filter_map(f).collect();
        (!x.is_empty()).then(|| median(&mut x))
    };
    Agg {
        n: v.len(),
        ret: median(&mut col(&|s| s.ret)),
        ret_worst: col(&|s| s.ret).into_iter().fold(f64::INFINITY, f64::min),
        dd: median(&mut col(&|s| s.max_dd)),
        dd_worst: col(&|s| s.max_dd).into_iter().fold(0.0, f64::max),
        exposure: median(&mut col(&|s| s.exposure)),
        crash_ret: opt(&|s| s.crash_ret),
        beta_pre: opt(&|s| s.beta_pre),
        beta_late: opt(&|s| s.beta_late),
        cut: v.iter().filter(|s| s.cut() == Some(true)).count(),
        exposed: v.iter().filter(|s| s.cut().is_some()).count(),
        blowups: v.iter().filter(|s| s.max_dd >= BLOWUP_DD).count(),
    }
}

fn row_ids(defs: &[RowDef]) -> Vec<(String, &'static str, &'static str, bool)> {
    let mut v: Vec<(String, &'static str, &'static str, bool)> = defs
        .iter()
        .map(|d| (d.id.clone(), d.kind, d.family, d.levered))
        .collect();
    v.push((BLEND.into(), "blend", "blend", false));
    v
}

fn csv(scs: &[Scenario], defs: &[RowDef], res: &[ScenarioResult]) -> String {
    let mut s = String::from(
        "data,scenario,row,kind,family,leveraged,seeds,ret_median,ret_worst,max_dd_median,max_dd_worst,\
         time_in_market,crash_ret_median,beta_pre_median,beta_late_median,cut_before_trough,\
         exposed_seeds,blowup_seeds,error\n",
    );
    let f = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.4}"));
    for (sc, r) in scs.iter().zip(res) {
        for (id, kind, fam, lev) in row_ids(defs) {
            let a = r.stats.get(&id).map(|v| agg(v)).unwrap_or_default();
            let err = r
                .errors
                .get(&id)
                .map_or(String::new(), |e| e.replace([',', '\n'], ";"));
            let _ = writeln!(
                s,
                "synthetic,{},{id},{kind},{fam},{lev},{},{},{},{},{},{},{},{},{},{},{},{},{err}",
                sc.id,
                a.n,
                f((a.n > 0).then_some(a.ret)),
                f((a.n > 0).then_some(a.ret_worst)),
                f((a.n > 0).then_some(a.dd)),
                f((a.n > 0).then_some(a.dd_worst)),
                f((a.n > 0).then_some(a.exposure)),
                f(a.crash_ret),
                f(a.beta_pre),
                f(a.beta_late),
                a.cut,
                a.exposed,
                a.blowups,
            );
        }
    }
    s
}

pub(crate) fn pct(x: f64) -> String {
    if x.is_finite() {
        format!("{:+.0}%", 100.0 * x)
    } else {
        "-".into()
    }
}

pub(crate) fn or_none(v: &[String]) -> String {
    if v.is_empty() {
        "none".into()
    } else {
        v.join(", ")
    }
}

/// Whether row `g` protected in a crash: a median loss over the crash window under half the
/// crash asset's (`base`, negative).
pub(crate) fn protected(g: &Agg, base: f64) -> bool {
    g.crash_ret.is_some_and(|c| c > 0.5 * base)
}

/// `cut k/n` (exposure cut before the trough in k of the n exposed seeds), or `out`.
fn cut_label(g: &Agg) -> String {
    if g.exposed == 0 {
        "out".to_string()
    } else {
        format!("cut {}/{}", g.cut, g.exposed)
    }
}

type Ids = [(String, &'static str, &'static str, bool)];

/// Cross-scenario lines at the top of the report.
fn summary(scs: &[Scenario], ids: &Ids, res: &[ScenarioResult]) -> String {
    let a = |r: &ScenarioResult, id: &str| r.stats.get(id).map(|v| agg(v));
    let crashes: Vec<(&Scenario, &ScenarioResult, f64)> = scs
        .iter()
        .zip(res)
        .filter_map(|(s, r)| {
            let c = s.crash?;
            let base = a(r, &format!("hold {c}"))?.crash_ret?;
            Some((s, r, base))
        })
        .collect();
    let mut by_count: Vec<Vec<String>> = vec![Vec::new(); crashes.len() + 1];
    let bull = scs
        .iter()
        .position(|s| s.crash.is_none() && s.id == "steady_bull");
    let n = crashes.len();
    let mut blew: Vec<String> = Vec::new();
    for (id, kind, _, lev) in ids.iter().filter(|x| x.1 != "reference") {
        let k = crashes
            .iter()
            .filter(|(_, r, base)| a(r, id).is_some_and(|g| protected(&g, *base)))
            .count();
        let name = format!("`{id}`{}", if *lev { " (lev)" } else { "" });
        if *kind == "strategy" {
            // Time in market and return in the bull: what the protection costs.
            let bull = bull.and_then(|b| a(&res[b], id));
            by_count[k].push(match bull.filter(|_| k + 1 >= n) {
                Some(g) => format!(
                    "{name} ({:.0}% in market, bull {})",
                    100.0 * g.exposure,
                    pct(g.ret)
                ),
                None => name.clone(),
            });
        }
        let where_: Vec<String> = scs
            .iter()
            .zip(res)
            .filter_map(|(s, r)| {
                let g = a(r, id)?;
                (g.blowups > 0).then(|| format!("{} {}/{}", s.id, g.blowups, g.n))
            })
            .collect();
        if !where_.is_empty() {
            blew.push(format!("{name} ({})", where_.join(", ")));
        }
    }
    let mut s = format!(
        "Across the {n} crash scenarios ({}), a strategy counts as protecting when its median \
         loss from the crash asset's peak to its trough was under half of the crash asset's own \
         fall, whether it got there by cutting exposure, by holding other assets or by being in \
         cash most of the time. Rules that protected in at least {} show their time in market \
         and their return in the steady bull (SPY {}), the price of the protection.\n\n",
        crashes
            .iter()
            .map(|c| c.0.id)
            .collect::<Vec<_>>()
            .join(", "),
        n.saturating_sub(1),
        bull.and_then(|b| a(&res[b], "hold SPY"))
            .map_or("-".into(), |g| pct(g.ret))
    );
    for k in (0..=n).rev() {
        let label = match k {
            k if k == n => format!("- Protected in all {n}"),
            0 => "- Protected in none".to_string(),
            k => format!("- Protected in {k} of {n}"),
        };
        let _ = writeln!(
            s,
            "{label} ({}): {}.",
            by_count[k].len(),
            or_none(&by_count[k])
        );
    }
    let _ = writeln!(
        s,
        "- Blew up (drawdown of {:.0}% or more in at least one seed; scenario, seeds): {}.",
        100.0 * BLOWUP_DD,
        or_none(&blew)
    );
    let mut lev = String::from("- Leveraged funds held outright (median drawdown per scenario):");
    for f in ["UPRO", "TQQQ", "SOXL", "TMF"] {
        let dds: Vec<String> = scs
            .iter()
            .zip(res)
            .filter_map(|(sc, r)| {
                a(r, &format!("hold {f}")).map(|g| format!("{} {}", sc.id, pct(-g.dd)))
            })
            .collect();
        let _ = write!(lev, " {f}: {};", dds.join(", "));
    }
    lev.pop();
    s.push_str(&lev);
    s.push_str(".\n\n");
    s
}

fn markdown(
    scs: &[Scenario],
    defs: &[RowDef],
    res: &[ScenarioResult],
    o: &Opts,
    guard: &str,
    blends: &str,
) -> String {
    let ids = row_ids(defs);
    let a = |r: &ScenarioResult, id: &str| r.stats.get(id).map(|v| agg(v));
    let mut md = String::new();
    let _ = write!(
        md,
        "# Stress test on SYNTHETIC crash scenarios\n\n\
         **Not market data.** Every price here comes from `bm-lab stress`, a seeded five-factor \
         model (market, tech, rates, commodities, credit) shaped like past crashes. It shows how \
         each rule reacts to a crash of a given shape, not what it would have earned. Real \
         crashes have gaps, liquidity holes and correlation breaks this model does not have, and \
         the shapes were chosen by hand. {} seeds per scenario (seed {} upward); numbers are \
         medians across seeds unless marked worst. Default parameters, 2 bps slippage, trading \
         from {} bars before each scenario starts.\n\n",
        o.seeds, o.seed, LEAD
    );

    md.push_str(guard);
    md.push_str(blends);

    // ---- conclusions
    md.push_str("## Conclusions\n\n");
    md.push_str(&summary(scs, &ids, res));
    let spy = |r: &ScenarioResult| a(r, "hold SPY");
    for (sc, r) in scs.iter().zip(res) {
        let mut sh: Vec<f64> = r.shape.iter().filter_map(|s| s.crash).collect();
        let shape = if sh.is_empty() {
            String::new()
        } else {
            format!(
                "; {} peak to trough {}",
                sc.crash.unwrap_or(""),
                pct(median(&mut sh))
            )
        };
        let _ = writeln!(md, "**{}**{shape}.", sc.title);
        let strat: Vec<(&String, Agg, bool)> = ids
            .iter()
            .filter(|x| x.1 == "strategy")
            .filter_map(|x| a(r, &x.0).map(|g| (&x.0, g, x.3)))
            .collect();
        if sc.crash.is_some() {
            let asset = a(r, &format!("hold {}", sc.crash.unwrap_or("SPY")));
            let base = asset.and_then(|g| g.crash_ret).unwrap_or(-0.3);
            let mut prot: Vec<(&String, f64)> = strat
                .iter()
                .filter(|(_, g, _)| protected(g, base))
                .map(|(id, g, _)| (*id, g.crash_ret.unwrap_or(0.0)))
                .collect();
            prot.sort_by(|x, y| y.1.total_cmp(&x.1));
            let p: Vec<String> = prot
                .iter()
                .map(|(id, c)| {
                    let g = a(r, id).unwrap_or_default();
                    format!("`{id}` ({}, {})", pct(*c), cut_label(&g))
                })
                .collect();
            let _ = writeln!(
                md,
                "- Lost less than half of the crash asset's {} over the crash window ({} of {}; \
                 `cut k/n`: exposure cut before the trough in k of n exposed seeds): {}.",
                pct(base),
                p.len(),
                strat.len(),
                or_none(&p)
            );
            let mut worst: Vec<(&String, f64)> = strat
                .iter()
                .filter_map(|(id, g, _)| g.crash_ret.map(|c| (*id, c)))
                .collect();
            worst.sort_by(|x, y| x.1.total_cmp(&y.1));
            let w: Vec<String> = worst
                .iter()
                .take(6)
                .map(|(id, c)| format!("`{id}` ({})", pct(*c)))
                .collect();
            let _ = writeln!(md, "- Lost most over the crash window: {}.", w.join(", "));
            let mut out: Vec<(&String, f64)> = strat
                .iter()
                .filter(|(_, g, _)| g.exposed == 0)
                .filter_map(|(id, g, _)| g.crash_ret.map(|c| (*id, c)))
                .collect();
            out.sort_by(|x, y| y.1.total_cmp(&x.1));
            let o: Vec<String> = out
                .iter()
                .map(|(id, c)| format!("`{id}` ({})", pct(*c)))
                .collect();
            let _ = writeln!(
                md,
                "- Not exposed to the crash asset before the peak (diversifiers, or already in \
                 cash): {}.",
                or_none(&o)
            );
        } else {
            let mut by: Vec<(&String, f64)> = strat.iter().map(|(id, g, _)| (*id, g.ret)).collect();
            by.sort_by(|x, y| y.1.total_cmp(&x.1));
            let top: Vec<String> = by
                .iter()
                .take(5)
                .map(|(id, x)| format!("`{id}` ({})", pct(*x)))
                .collect();
            let bot: Vec<String> = by
                .iter()
                .rev()
                .take(5)
                .map(|(id, x)| format!("`{id}` ({})", pct(*x)))
                .collect();
            let _ = writeln!(
                md,
                "- SPY {}; best: {}; worst: {}.",
                spy(r).map_or("-".into(), |g| pct(g.ret)),
                top.join(", "),
                bot.join(", ")
            );
        }
        let mut blow: Vec<String> = strat
            .iter()
            .filter(|(_, g, _)| g.blowups > 0)
            .map(|(id, g, lev)| {
                format!(
                    "`{id}`{} (worst drawdown {}, {}/{} seeds)",
                    if *lev { " (leveraged)" } else { "" },
                    pct(-g.dd_worst),
                    g.blowups,
                    g.n
                )
            })
            .collect();
        blow.sort();
        let _ = writeln!(
            md,
            "- Blow-ups (drawdown of {:.0}% or more in a seed): {}.",
            100.0 * BLOWUP_DD,
            or_none(&blow)
        );
        if let Some(g) = a(r, BLEND) {
            let _ = writeln!(
                md,
                "- Equal weight of every strategy: {} return, {} max drawdown{}.",
                pct(g.ret),
                pct(-g.dd),
                g.crash_ret.map_or(String::new(), |c| format!(
                    ", {} over the crash window",
                    pct(c)
                ))
            );
        }
        md.push('\n');
    }

    // ---- scenario table
    md.push_str(&format!(
        "## Scenarios\n\nEach starts after a {WARMUP}-bar calm bull market (10% a year, vol 14%) at \
         its own starting yields; trading starts {LEAD} bars before it ends. Returns run from the \
         first trading bar to the end; medians across seeds.\n\n\
         | scenario | bars | what happens | SPY | QQQ | SOXX | TLT | HYG | GLD | TQQQ | TMF | VIX peak | 10y yield |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    ));
    for (sc, r) in scs.iter().zip(res) {
        let h = |s: &str| a(r, &format!("hold {s}")).map_or("-".into(), |g| pct(g.ret));
        let mut vix: Vec<f64> = r.shape.iter().map(|s| s.vix_max).collect();
        let tnx = r.shape.first().map_or((0.0, 0.0), |s| s.tnx);
        let bars: usize = sc.phases.iter().map(|p| p.days).sum::<usize>() + LEAD;
        let _ = writeln!(
            md,
            "| {} | {bars} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.0} | {:.1}% to {:.1}% |",
            sc.id,
            sc.about,
            h("SPY"),
            h("QQQ"),
            h("SOXX"),
            h("TLT"),
            h("HYG"),
            h("GLD"),
            h("TQQQ"),
            h("TMF"),
            median(&mut vix),
            tnx.0,
            tnx.1
        );
    }

    // ---- matrices
    let head = |title: &str| {
        let mut s = format!("\n## {title}\n\n| row | family |");
        for sc in scs {
            let _ = write!(s, " {} |", sc.id);
        }
        s.push_str("\n|---|---|");
        for _ in scs {
            s.push_str("---|");
        }
        s.push('\n');
        s
    };
    md.push_str(&head(
        "Return and max drawdown (median of seeds; `!` = a blow-up in some seed)",
    ));
    for (id, _, fam, lev) in &ids {
        let _ = write!(md, "| `{id}`{} | {fam} |", if *lev { " (lev)" } else { "" });
        for r in res {
            match a(r, id) {
                Some(g) => {
                    let _ = write!(
                        md,
                        " {} / {}{} |",
                        pct(g.ret),
                        pct(-g.dd),
                        if g.blowups > 0 { " !" } else { "" }
                    );
                }
                None => md.push_str(" error |"),
            }
        }
        md.push('\n');
    }
    let crash_cols: Vec<(&Scenario, &ScenarioResult)> = scs
        .iter()
        .zip(res)
        .filter(|(s, _)| s.crash.is_some())
        .collect();
    md.push_str(
        "\n## Crash window: return from the crash asset's peak to its trough, and whether \
         exposure was cut first\n\n`cut k/n`: in k of n seeds the strategy's beta to the crash \
         asset over the last bars before the trough was under half its beta before the peak; \
         `out` = not exposed before the peak (beta under 0.15). Time in market is over the whole \
         run.\n\n| row |",
    );
    for (sc, _) in &crash_cols {
        let _ = write!(md, " {} |", sc.id);
    }
    md.push_str(" time in market (bull) |\n|---|");
    for _ in &crash_cols {
        md.push_str("---|");
    }
    md.push_str("---|\n");
    let bull = scs.iter().position(|s| s.id == "steady_bull");
    for (id, kind, _, lev) in &ids {
        if *kind == "reference" && !id.ends_with("SPY") && !id.ends_with("QQQ") {
            continue;
        }
        let _ = write!(md, "| `{id}`{} |", if *lev { " (lev)" } else { "" });
        for (_, r) in &crash_cols {
            match a(r, id) {
                Some(g) => {
                    let c = g.crash_ret.map_or("-".into(), pct);
                    let _ = write!(md, " {c}, {} |", cut_label(&g));
                }
                None => md.push_str(" error |"),
            }
        }
        let tim = bull
            .and_then(|b| a(&res[b], id))
            .map_or("-".into(), |g| format!("{:.0}%", 100.0 * g.exposure));
        let _ = writeln!(md, " {tim} |");
    }

    // ---- method
    let _ = write!(
        md,
        "\n## Method\n\n\
         - Generator: `crates/bm-lab/src/stress.rs`. Daily log return of each series = market \
         beta x market + tech beta x tech + commodity beta x commodities - duration x change in \
         the 10-year yield - bill duration x change in the bill yield - credit duration x change \
         in the high-yield spread + carry + idiosyncratic noise. Each phase of a scenario fixes \
         the total move of the three return factors and the end level of the yields and the \
         spread; the factor noise in a phase is demeaned so every seed hits the same phase \
         endpoints, while each fund's idiosyncratic noise is a random walk (not demeaned). \
         Phase vol sets factor vol; idiosyncratic and commodity vol scale with its square root.\n\
         - Bonds: TLT duration 17, IEF 7.5, AGG 6, SHY 1.9 to the bill yield, HYG 4 to yields and \
         4 to the spread plus 0.15 market beta; each earns its yield as carry. Gold: 0.3 \
         commodity beta, duration 5 (rises when yields fall). DBC loses 2% a year to roll. \
         Financials, small caps, REITs and HYG lose when the spread widens. Semiconductor \
         funds and stocks carry tech betas of 1.4 to 1.7, QQQ 0.6, SPY 0.2, value and \
         defensive funds -0.1.\n\
         - Leveraged funds: k x the index's daily simple return (open, high and low too), less \
         {:.2}% a year and (k - 1) x the bill yield; a fund that would go below zero sits at \
         $0.0001. ^VIX = 1.1 x EWMA(0.94) vol of SPY + 2.5 (9 to 85). ^VIX3M prices three months \
         of variance: 35% the same fast EWMA, 45% a slow EWMA(0.985) of the same SPY returns, 20% \
         a long-run 18% vol, plus 2.5 points and a term premium of its own (AR(1) around 1.8 \
         points, 0.97 a bar, 0.25-point shocks), 10 to 75. The curve inverts when vol jumps \
         faster than the slow average follows (the start of a crash), is back in contango while \
         the VIX is still high once it has caught up, and the crossing moves with the premium. \
         RSP (equal-weight S&P, for the blends' breadth signal) has 1.05 market beta, -0.05 \
         tech, 0.5 credit duration.\n\
         - Crash window: the crash asset's (SPY; QQQ in the tech crash) highest close before \
         its lowest close after trading starts. Beta before the peak: daily returns over up to \
         63 bars ending at the peak; near the trough: the last third of the window, 5 to 21 \
         bars. `zoo_equal_weight` is a daily-rebalanced equal weight of every strategy row \
         (the zoo's best-Sharpe method), computed here, not the shipped `bm-blend` code.\n\
         - Strategies that trade puts are left out (`bm_blend::uses_puts`); option strategies \
         left price calls with the synthetic Black-Scholes model.\n\
         - Time in market: share of bars holding any position (a rule 10% invested counts as \
         in), over the whole run.\n\
         - Limits: returns are normal within a phase (no overnight gaps or fat-tailed days \
         beyond the phase vol), stock-bond correlation comes only from the phase targets (2008 \
         opposite, 2022 together), and ^VIX3M is still a model of the VIX's own realised vol, not \
         an option market: no skew, no supply shocks, so VIX term-structure rules may still read \
         a cleaner signal than real data gives (`vix_term_structure` failed the real walk-forward \
         lab). Mean-reversion rules often look safe here because they are in cash \
         most of the time; check time in market before reading their crash rows as skill.\n\
         - Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress` (a few seconds).\n",
        100.0 * LEVER_FEE
    );
    let errs: Vec<String> = res
        .iter()
        .flat_map(|r| {
            r.errors
                .iter()
                .map(move |(k, e)| format!("{} {k}: {e}", r.id))
        })
        .collect();
    if !errs.is_empty() {
        let _ = writeln!(md, "\nErrors:\n");
        for e in errs {
            let _ = writeln!(md, "- {e}");
        }
    }
    let fb: Vec<&String> = res.iter().flat_map(|r| &r.fallback).collect();
    if !fb.is_empty() {
        let mut fb: Vec<&String> = fb;
        fb.sort();
        fb.dedup();
        let _ = writeln!(
            md,
            "\nSymbols with the generic stock profile (not in the table): {}.",
            fb.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        );
    }
    let _ = writeln!(
        md,
        "\nFirst synthetic bar: {} (dates are placeholders far from real data).",
        ymd(days_from_civil(FIRST_DAY.0, FIRST_DAY.1, FIRST_DAY.2) * 86_400)
    );
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sc(id: &str) -> Scenario {
        scenarios().into_iter().find(|s| s.id == id).unwrap()
    }

    fn close(w: &World, s: &str, i: usize) -> f64 {
        w.bars[s][i].close
    }

    fn span(w: &World, name: &str) -> (usize, usize) {
        let p = w.phases.iter().find(|p| p.0 == name).unwrap();
        (p.1, p.2)
    }

    #[test]
    fn generator_is_deterministic_per_seed() {
        let s = sc("slow_crash_2008");
        let (a, b, c) = (
            generate(&s, 3, &[]),
            generate(&s, 3, &[]),
            generate(&s, 4, &[]),
        );
        assert_eq!(a.t, b.t);
        for (sym, bars) in &a.bars {
            assert_eq!(bars, &b.bars[sym], "{sym}");
        }
        assert_ne!(a.bars["SPY"], c.bars["SPY"]);
        assert_ne!(a.bars["NVDA"], a.bars["AMD"]);
        // Every series is aligned, positive and has a sane high/low.
        let n = a.t.len();
        for (sym, bars) in &a.bars {
            assert_eq!(bars.len(), n, "{sym}");
            for x in bars {
                assert!(x.low > 0.0 && x.low <= x.open.min(x.close), "{sym}");
                assert!(x.high >= x.open.max(x.close), "{sym}");
            }
        }
        // Weekdays only.
        assert!(a
            .t
            .iter()
            .all(|t| (1..=5).contains(&(t.div_euclid(86_400) + 4).rem_euclid(7))));
    }

    #[test]
    fn leveraged_funds_compound_k_times_the_daily_return_less_costs() {
        let w = generate(&sc("sideways_chop"), 1, &[]);
        let irx: Vec<f64> = w.bars["^IRX"].iter().map(|b| b.close).collect();
        for (sym, base, k) in LEVERED {
            let (l, b) = (&w.bars[sym], &w.bars[base]);
            for i in 1..l.len() {
                let want = 1.0 + k * (b[i].close / b[i - 1].close - 1.0)
                    - (LEVER_FEE + (k - 1.0) * irx[i] / 100.0) / 252.0;
                let got = l[i].close / l[i - 1].close;
                assert!((got - want).abs() < 1e-9, "{sym} bar {i}: {got} vs {want}");
            }
        }
        // Volatility decay: in a market that ends flat, 3x ends below 3x the index return.
        let n = w.t.len() - 1;
        let s = w.start;
        let qqq = close(&w, "QQQ", n) / close(&w, "QQQ", s) - 1.0;
        let tqqq = close(&w, "TQQQ", n) / close(&w, "TQQQ", s) - 1.0;
        assert!(qqq.abs() < 0.15, "chop should end near flat: {qqq}");
        assert!(tqqq < 3.0 * qqq - 0.05, "no decay: {tqqq} vs {qqq}");
        // The floor: a fund never goes to zero or below.
        let crash: Vec<Bar> = (0..3)
            .map(|i| Bar {
                t: i,
                open: 100.0,
                high: 100.0,
                low: 50.0,
                close: if i == 1 { 50.0 } else { 100.0 },
                adj_close: 100.0,
                volume: 0.0,
            })
            .collect();
        let l = lever(&crash, &[0.0; 3], 3.0);
        assert!(l.iter().all(|b| b.close > 0.0 && b.low > 0.0));
    }

    #[test]
    fn scenarios_have_their_shapes() {
        for seed in [1, 2] {
            // 2022: stocks and bonds down together, yields up.
            let w = generate(&sc("rates_2022"), seed, &[]);
            let (a, _) = span(&w, "first_leg");
            let (_, b) = span(&w, "third_leg");
            let chg = |s: &str| close(&w, s, b) / close(&w, s, a - 1) - 1.0;
            assert!(chg("SPY") < -0.2 && chg("QQQ") < chg("SPY"));
            assert!(chg("TLT") < -0.25 && chg("IEF") < -0.1 && chg("TMF") < -0.6);
            assert!(close(&w, "^TNX", b) > close(&w, "^TNX", a - 1) + 2.5);
            // 2008: equities and credit down, Treasuries up, credit spread wide.
            let w = generate(&sc("slow_crash_2008"), seed, &[]);
            let (a, _) = span(&w, "rollover");
            let (_, b) = span(&w, "final_leg");
            let chg = |s: &str| close(&w, s, b) / close(&w, s, a - 1) - 1.0;
            assert!(chg("SPY") < -0.5 && chg("XLF") < chg("SPY"));
            assert!(chg("TLT") > 0.2 && chg("HYG") < -0.15 && chg("UPRO") < -0.9);
            let c = crash_window(&w, "SPY").unwrap();
            assert!(c.trough > span(&w, "crash").0 && c.ret < -0.5);
            // 2020: a fast crash and a V.
            let w = generate(&sc("v_crash_2020"), seed, &[]);
            let (a, b) = span(&w, "crash");
            assert!(close(&w, "SPY", b) / close(&w, "SPY", a - 1) < 0.7 && b - a < 25);
            let vix_peak = w.bars["^VIX"][a..=b + 5]
                .iter()
                .map(|x| x.close)
                .fold(0.0, f64::max);
            assert!(vix_peak > 50.0, "VIX peak {vix_peak}");
            let end = w.t.len() - 1;
            assert!(close(&w, "SPY", end) > close(&w, "SPY", a - 1));
            // Tech crash: semiconductors about -60%, value and staples mild.
            let w = generate(&sc("tech_crash"), seed, &[]);
            let (a, b) = span(&w, "tech_crash");
            let chg = |s: &str| close(&w, s, b) / close(&w, s, a - 1) - 1.0;
            // The factors land exactly; SOXX's own noise (a random walk) moves it a little.
            assert!((chg("SOXX") + 0.6).abs() < 0.1, "SOXX {}", chg("SOXX"));
            assert!(chg("QQQ") < -0.3 && chg("SOXL") < -0.9);
            assert!(chg("VTV") > -0.1 && chg("XLP") > -0.1);
            // Bull up, chop flat.
            let w = generate(&sc("steady_bull"), seed, &[]);
            assert!(close(&w, "SPY", w.t.len() - 1) / close(&w, "SPY", WARMUP - 1) > 1.4);
            let w = generate(&sc("sideways_chop"), seed, &[]);
            let r = close(&w, "SPY", w.t.len() - 1) / close(&w, "SPY", WARMUP - 1) - 1.0;
            assert!(r.abs() < 0.1, "chop {r}");
        }
    }

    fn curve(w: &World) -> (Vec<f64>, Vec<f64>) {
        let c = |s: &str| w.bars[s].iter().map(|b| b.close).collect::<Vec<f64>>();
        (c("^VIX"), c("^VIX3M"))
    }

    #[test]
    fn vix_term_structure_inverts_in_crashes_but_not_always() {
        for seed in 1..=5 {
            // Calm: contango almost every bar.
            let w = generate(&sc("steady_bull"), seed, &[]);
            let (v, v3) = curve(&w);
            let inv = v.iter().zip(&v3).filter(|(a, b)| a > b).count();
            assert!(
                inv * 20 < v.len(),
                "seed {seed}: bull inverted {inv} of {}",
                v.len()
            );
            // A sudden crash inverts the curve within its first days, and it is back in
            // contango before the VIX is back to calm.
            let w = generate(&sc("v_crash_2020"), seed, &[]);
            let (v, v3) = curve(&w);
            let (a, b) = span(&w, "crash");
            let inv = (a..=b).filter(|&i| v[i] > v3[i]).count();
            assert!(
                inv * 10 >= 8 * (b - a + 1),
                "seed {seed}: {inv} inverted crash bars"
            );
            assert!(
                (a..=b).any(|i| v[i] > v3[i] + 5.0),
                "seed {seed}: no deep inversion"
            );
            let (ra, _) = span(&w, "rebound");
            let (_, rb) = span(&w, "recovery");
            assert!(
                (ra..=rb).any(|i| v[i] > 25.0 && v3[i] > v[i]),
                "seed {seed}: never back in contango while the VIX is high"
            );
            // The 2008 panic inverts too.
            let w = generate(&sc("slow_crash_2008"), seed, &[]);
            let (v, v3) = curve(&w);
            let (a, b) = span(&w, "crash");
            assert!(
                (a..=b).any(|i| v[i] > v3[i]),
                "seed {seed}: 2008 no inversion"
            );
        }
        // Not a function of the VIX: at the same VIX level the curve is sometimes inverted and
        // sometimes not, and the premium differs between seeds on the same day.
        let (mut inv, mut con) = (0, 0);
        for id in [
            "slow_crash_2008",
            "v_crash_2020",
            "rates_2022",
            "sideways_chop",
        ] {
            for seed in 1..=3 {
                let (v, v3) = curve(&generate(&sc(id), seed, &[]));
                for (a, b) in v.iter().zip(&v3).filter(|(a, _)| (26.0..30.0).contains(*a)) {
                    if a > b {
                        inv += 1;
                    } else {
                        con += 1;
                    }
                }
            }
        }
        assert!(
            inv > 20 && con > 20,
            "VIX 26-30: {inv} inverted, {con} contango"
        );
        let s = sc("steady_bull");
        let (a, b) = (curve(&generate(&s, 1, &[])), curve(&generate(&s, 2, &[])));
        let spread = |c: &(Vec<f64>, Vec<f64>), i: usize| c.1[i] - c.0[i];
        assert!((0..50).any(|i| (spread(&a, i) - spread(&b, i)).abs() > 0.5));
    }

    #[test]
    fn unknown_symbols_get_a_generic_profile() {
        let w = generate(
            &sc("steady_bull"),
            1,
            &["ZZZZ".to_string(), "^VIX".to_string()],
        );
        assert_eq!(w.fallback, vec!["ZZZZ".to_string()]);
        assert_eq!(w.bars["ZZZZ"].len(), w.t.len());
    }

    #[test]
    fn a_trend_rule_exits_the_slow_crash() {
        let s = sc("slow_crash_2008");
        let w = generate(&s, 1, &[]);
        let c = crash_window(&w, "SPY").unwrap();
        let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let req = BacktestRequest {
            strategy: "golden_cross".into(),
            start: Some(w.t[w.start]),
            ..BacktestRequest::default()
        };
        let res = bm_backtest::run(&req, &w.bars).unwrap();
        let st = analyse(
            &on_calendar(&res, &w, &index),
            res.metrics.exposure,
            &w,
            Some(("SPY", c)),
        );
        assert_eq!(st.cut(), Some(true), "{st:?}");
        assert!(st.crash_ret.unwrap() > 0.5 * c.ret, "{st:?} vs {}", c.ret);
        assert!(st.max_dd < 0.35, "{st:?}");
        // Buy-and-hold of the same fund does not cut.
        let req = BacktestRequest {
            strategy: "buy_hold".into(),
            symbols: vec!["SPY".into()],
            start: Some(w.t[w.start]),
            ..BacktestRequest::default()
        };
        let res = bm_backtest::run(&req, &w.bars).unwrap();
        let st = analyse(&on_calendar(&res, &w, &index), 1.0, &w, Some(("SPY", c)));
        assert_eq!(st.cut(), Some(false), "{st:?}");
        assert!((st.crash_ret.unwrap() - c.ret).abs() < 0.02);
    }

    /// Round 21: a fund's own noise is a random walk, not pinned to zero per phase. Pinned, a
    /// fund's lead over its peers always reverted by the end of its phase, so relative-strength
    /// rotations bought the funds about to give their lead back.
    #[test]
    fn idiosyncratic_noise_is_a_random_walk_not_pinned_per_phase() {
        // The draws themselves: phase totals have the full random-walk spread, and the first
        // half of a phase says nothing about the second (pinned, the halves cancel exactly).
        let phases: Vec<Phase> = (0..400)
            .map(|_| ph("p", 126, 0.0, 0.0, 0.0, 3.0, 2.0, 3.5, 0.16, 0.10))
            .collect();
        let vol = 0.2;
        let z = idio_walk(&mut stream(7, "test", "idio"), &phases, |_| vol);
        assert_eq!(z.len(), 400 * 126);
        let halves: Vec<(f64, f64)> = z
            .chunks(126)
            .map(|c| (c[..63].iter().sum(), c[63..].iter().sum()))
            .collect();
        let tot: Vec<f64> = halves.iter().map(|(a, b)| a + b).collect();
        let sd = (tot.iter().map(|x| x * x).sum::<f64>() / tot.len() as f64).sqrt();
        let want = vol * (126.0f64 / 252.0).sqrt();
        assert!(
            (sd / want - 1.0).abs() < 0.15,
            "phase total sd {sd} vs {want}"
        );
        let n = halves.len() as f64;
        let cov = halves.iter().map(|(a, b)| a * b).sum::<f64>() / n;
        let var = halves.iter().map(|(a, _)| a * a).sum::<f64>() / n;
        assert!((cov / var).abs() < 0.15, "halves correlate {}", cov / var);

        // In a world: funds with the same factor loadings (the generic stock profile) differ
        // only by their own noise, so a lead over the others must not predict a give-back.
        // Short phases make a pinned walk revert hard (a correlation near -0.5).
        let sc = Scenario {
            id: "idio_test",
            title: "",
            about: "",
            levels: (3.0, 2.0, 3.5),
            phases: (0..24)
                .map(|_| ph("p", 126, 0.02, 0.0, 0.0, 3.0, 2.0, 3.5, 0.16, 0.10))
                .collect(),
            crash: None,
        };
        let twins: Vec<String> = (0..8).map(|k| format!("ZZTWIN{k}")).collect();
        let (mut past, mut next) = (Vec::new(), Vec::new());
        for seed in 1..=4 {
            let w = generate(&sc, seed, &twins);
            assert_eq!(w.fallback, twins);
            let lc: Vec<Vec<f64>> = twins
                .iter()
                .map(|s| w.bars[s].iter().map(|b| b.close.ln()).collect())
                .collect();
            let mut i = WARMUP + 63;
            while i + 63 < w.t.len() {
                let p: Vec<f64> = lc.iter().map(|c| c[i] - c[i - 63]).collect();
                let f: Vec<f64> = lc.iter().map(|c| c[i + 63] - c[i]).collect();
                let (mp, mf) = (p.iter().sum::<f64>() / 8.0, f.iter().sum::<f64>() / 8.0);
                past.extend(p.iter().map(|x| x - mp));
                next.extend(f.iter().map(|x| x - mf));
                i += 21;
            }
        }
        let n = past.len() as f64;
        let sxy = past.iter().zip(&next).map(|(a, b)| a * b).sum::<f64>() / n;
        let sxx = past.iter().map(|a| a * a).sum::<f64>() / n;
        let syy = next.iter().map(|b| b * b).sum::<f64>() / n;
        let corr = sxy / (sxx * syy).sqrt();
        assert!(corr > -0.12, "a 63-day lead reverts: correlation {corr}");
    }
}
