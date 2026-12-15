//! `bm-lab generate --robust`: are the survivors of `bm-lab generate` robust, or lucky? Two
//! tests, both on **SYNTHETIC** prices (generated, not market data):
//!
//! 1. **Parameter neighbourhood.** Every numeric parameter a survivor's blocks read (entry
//!    windows, the filter's SMA, the vol target or ATR risk, the ATR trail, the time stop, the
//!    drawdown floor) is nudged one at a time, the blocks kept fixed, through
//!    `GenSpec::build_with`, and each neighbour is scored on the same 120 paths the survivors
//!    were chosen on (12 scenarios x 10 seeds, the out-of-sample second halves). A survivor is
//!    **stable** when its median neighbour keeps at least 75% of the survivor's own
//!    out-of-sample Sharpe and no neighbour blows up (a path drawdown of 75% or more).
//! 2. **Chained regimes.** A new generator chains bull, chop, slow crash, V crash, rates shock
//!    and tech crash regimes in random order with random lengths over 20 years, seeds from
//!    5001 (a range no earlier run used). The survivors were picked on other synthetic paths,
//!    so these are fresh for them. Survivors, their blends, the 19 allocator templates and
//!    buy-and-hold SPY and QQQ run on every chained path and are scored over the whole 20
//!    years: CAGR (median and 10th percentile), Sharpe, drawdowns, blow-ups, time under water.
//!
//! Writes `robust.csv` and `robust.md` next to `survivors.csv`, and `robust.svg` (drawn by
//! `robust_charts`). Every setting below was fixed before the first run.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::{rf_series, stats};
use bm_backtest::{BacktestRequest, GenSpec};

use crate::cli::write;
use crate::generated::{cut, f4, md_label, scenario_sets, score, synthetic_path, Agg, PathData};
use crate::generated_blends::{
    blend_row, blend_rows, equity, read_survivors, Item, RowDef, Survivor,
};
use crate::research_report::Table;
use crate::stress::{generate, pct, ph, Phase, Scenario, World, BLOWUP_DD, LEAD, WARMUP};

// ------------------------------------------------------------------ settings (fixed first)

/// A survivor is stable when its median neighbour keeps this share of its own OOS Sharpe.
pub const KEEP: f64 = 0.75;
/// Window parameters (bars) are scaled by these (-40%, -20%, +20%, +40%), rounded to bars.
pub const WINDOW_STEPS: [f64; 4] = [0.6, 0.8, 1.2, 1.4];
/// The vol target and the ATR risk per trade are scaled by these.
pub const SCALE_STEPS: [f64; 2] = [0.8, 1.2];
/// ATR trail multiples tried in place of 3.
pub const ATR_TRAILS: [f64; 2] = [2.5, 3.5];
/// Drawdown floors tried in place of 25%.
pub const DD_FLOORS: [f64; 2] = [0.20, 0.30];
/// Parameters measured in bars.
const WINDOW_KEYS: [&str; 8] = [
    "lookback",
    "sma_fast",
    "sma_slow",
    "entry_window",
    "exit_window",
    "uptrend_sma",
    "filter_sma",
    "time_stop",
];
/// First seed of the chained paths (no earlier run used 5001 and up).
pub const CHAIN_SEED: u64 = 5001;
pub const CHAIN_SEEDS: u64 = 50;
pub const CHAIN_YEARS: usize = 20;
/// Bars of chained regimes after the warm-up.
pub const CHAIN_DAYS: usize = CHAIN_YEARS * 252;
/// A regime is drawn at its base length times a factor in [0.6, 1.6).
const LEN_LO: f64 = 0.6;
const LEN_SPAN: f64 = 1.0;
/// No regime shorter than this; a shorter tail joins the regime before it.
const MIN_REGIME: usize = 126;
/// Crash depths are the base depth's log move times a factor in [0.75, 1.25).
const DEPTH_LO: f64 = 0.75;
const DEPTH_SPAN: f64 = 0.5;
/// "Under water" in the time-share column: this far or more below the running peak.
pub const UNDER: f64 = 0.10;
/// Starting 10-year yield, bill yield and high-yield spread of every chained path, percent.
const LEVELS: (f64, f64, f64) = (3.0, 2.0, 3.5);
pub const CHAIN_ID: &str = "chained_regimes";

// ------------------------------------------------------------------ 1. neighbours

/// One parameter of a rule moved off its default.
#[derive(Debug, Clone, PartialEq)]
pub struct Neighbour {
    pub key: String,
    pub default: f64,
    pub value: f64,
}

fn num(x: f64) -> String {
    let s = format!("{x:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

impl Neighbour {
    pub fn overrides(&self) -> HashMap<String, f64> {
        HashMap::from([(self.key.clone(), self.value)])
    }
    /// `lookback 63 -> 50`.
    pub fn label(&self) -> String {
        format!("{} {} -> {}", self.key, num(self.default), num(self.value))
    }
}

/// The values a parameter is nudged to (its default left out), or `None` for a key this
/// study does not know.
pub fn steps(key: &str, default: f64) -> Option<Vec<f64>> {
    let raw: Vec<f64> = if WINDOW_KEYS.contains(&key) {
        WINDOW_STEPS
            .iter()
            .map(|m| (default * m).round().max(2.0))
            .collect()
    } else {
        match key {
            "vol_target" | "atr_risk" => SCALE_STEPS.iter().map(|m| default * m).collect(),
            "atr_trail" => ATR_TRAILS.to_vec(),
            "dd_floor" => DD_FLOORS.to_vec(),
            _ => return None,
        }
    };
    let mut out: Vec<f64> = Vec::new();
    for x in raw {
        if (x - default).abs() > 1e-9 && !out.iter().any(|y| (y - x).abs() < 1e-9) {
            out.push(x);
        }
    }
    Some(out)
}

/// Every one-parameter neighbour of `spec`, in parameter order. The blocks never change: each
/// neighbour is `spec` built with one override.
pub fn neighbours(spec: &GenSpec) -> Vec<Neighbour> {
    let mut v = Vec::new();
    for p in spec.param_specs() {
        for x in steps(&p.key, p.default).unwrap_or_default() {
            if x >= p.min && x <= p.max {
                v.push(Neighbour {
                    key: p.key.clone(),
                    default: p.default,
                    value: x,
                });
            }
        }
    }
    v
}

/// One generated rule with `o` overridden, on one path (the same calls as `generate`).
fn run_rule(
    spec: &GenSpec,
    o: &HashMap<String, f64>,
    p: &PathData,
    rf: &[f64],
    index: &HashMap<i64, usize>,
) -> crate::generated::Run {
    let mut strat = spec.build_with(o)?;
    let req = BacktestRequest {
        strategy: spec.id(),
        start: Some(p.t[p.start]),
        ..BacktestRequest::default()
    };
    let res = bm_backtest::run_strategy(&req, &mut strat, &spec.symbols(), p.bars)
        .map_err(|e| e.to_string())?;
    let mut eq = vec![f64::NAN; p.t.len()];
    for (t, e) in res.t.iter().zip(&res.equity) {
        if let Some(&i) = index.get(t) {
            eq[i] = *e;
        }
    }
    Ok(score(p, &eq, rf, res.metrics.exposure))
}

/// A survivor, its own rerun and its neighbours, on the neighbourhood paths.
#[derive(Debug, Clone)]
pub struct SurvivorRobust {
    pub surv: Survivor,
    pub spec: GenSpec,
    pub own: Agg,
    pub neigh: Vec<(Neighbour, Agg)>,
}

fn median(v: &[f64]) -> f64 {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    crate::stress::median(&mut v)
}

/// The `q` quantile (0..1) by linear interpolation; NaN for no data.
pub fn quantile(v: &[f64], q: f64) -> f64 {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let at = q.clamp(0.0, 1.0) * (v.len() - 1) as f64;
    let (lo, hi) = (at.floor() as usize, at.ceil() as usize);
    v[lo] + (v[hi] - v[lo]) * (at - lo as f64)
}

impl SurvivorRobust {
    pub fn own_sharpe(&self) -> f64 {
        self.own.oos_sharpe()
    }
    pub fn median_neighbour(&self) -> f64 {
        let v: Vec<f64> = self.neigh.iter().map(|n| n.1.oos_sharpe()).collect();
        median(&v)
    }
    /// The neighbour with the lowest OOS Sharpe.
    pub fn worst(&self) -> Option<&(Neighbour, Agg)> {
        self.neigh
            .iter()
            .min_by(|a, b| a.1.oos_sharpe().total_cmp(&b.1.oos_sharpe()))
    }
    /// Median neighbour Sharpe over the survivor's own.
    pub fn keep(&self) -> f64 {
        let own = self.own_sharpe();
        if own > 0.0 {
            self.median_neighbour() / own
        } else {
            f64::NAN
        }
    }
    /// Neighbours with a blow-up on some path.
    pub fn neighbour_blowups(&self) -> usize {
        self.neigh.iter().filter(|n| n.1.blowups() > 0).count()
    }
    /// Median neighbour keeps at least `KEEP` of the own OOS Sharpe and none blows up.
    pub fn stable(&self) -> bool {
        !self.neigh.is_empty() && self.keep() >= KEEP && self.neighbour_blowups() == 0
    }
}

/// Every survivor and each of its neighbours on `seeds` seeds of every scenario of `sets`.
pub fn neighbourhood(
    surv: &[Survivor],
    sets: &[(Scenario, u64)],
    seeds: u64,
    threads: usize,
) -> Result<Vec<SurvivorRobust>, String> {
    let mut out: Vec<SurvivorRobust> = Vec::new();
    let mut need: BTreeSet<String> = ["SPY", "QQQ", "^IRX"].map(String::from).into();
    for s in surv {
        let spec = bm_backtest::generated_spec(&s.id)
            .ok_or_else(|| format!("`{}` is not a generated rule", s.id))?;
        need.extend(spec.symbols());
        need.extend(spec.info().optional_symbols);
        out.push(SurvivorRobust {
            surv: s.clone(),
            spec,
            own: Agg::default(),
            neigh: neighbours(&spec)
                .into_iter()
                .map(|n| (n, Agg::default()))
                .collect(),
        });
    }
    let need: Vec<String> = need.into_iter().collect();
    // (survivor, neighbour or None for the survivor itself)
    let jobs: Vec<(usize, Option<usize>)> = out
        .iter()
        .enumerate()
        .flat_map(|(i, s)| {
            std::iter::once((i, None)).chain((0..s.neigh.len()).map(move |k| (i, Some(k))))
        })
        .collect();
    eprintln!(
        "robust: {} survivors, {} neighbours, {} paths",
        out.len(),
        jobs.len() - out.len(),
        sets.len() as u64 * seeds
    );
    for (sc, first) in sets {
        for k in 0..seeds {
            let seed = first + k;
            let w = generate(sc, seed, &need);
            let p = synthetic_path(sc, &w, seed);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
            let none = HashMap::new();
            let res = parallel(jobs.len(), threads, |j| {
                let (i, n) = jobs[j];
                let o = n.map_or(none.clone(), |k| out[i].neigh[k].0.overrides());
                run_rule(&out[i].spec, &o, &p, &rf, &index)
            });
            for ((i, n), r) in jobs.iter().zip(res) {
                match n {
                    None => out[*i].own.push(&p.scenario, r),
                    Some(k) => out[*i].neigh[*k].1.push(&p.scenario, r),
                }
            }
            eprintln!("generate --robust neighbours: {} seed {seed} done", sc.id);
        }
    }
    Ok(out)
}

/// `f(0..n)` on `threads` threads, results in index order.
fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let r = f(k);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((k, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

// ------------------------------------------------------------------ 2. chained regimes

/// The regimes a chained path is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Regime {
    Bull,
    Chop,
    SlowCrash,
    VCrash,
    RatesShock,
    TechCrash,
}

impl Regime {
    pub const ALL: [Regime; 6] = [
        Regime::Bull,
        Regime::Chop,
        Regime::SlowCrash,
        Regime::VCrash,
        Regime::RatesShock,
        Regime::TechCrash,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Regime::Bull => "bull",
            Regime::Chop => "chop",
            Regime::SlowCrash => "slow_crash",
            Regime::VCrash => "v_crash",
            Regime::RatesShock => "rates_shock",
            Regime::TechCrash => "tech_crash",
        }
    }
    /// Length before the random factor, in bars.
    pub fn base_days(self) -> usize {
        match self {
            Regime::Bull => 504,
            Regime::Chop => 380,
            Regime::SlowCrash => 740,
            Regime::VCrash => 323,
            Regime::RatesShock => 505,
            Regime::TechCrash => 700,
        }
    }
    /// What it does, for the report.
    pub fn about(self) -> &'static str {
        match self {
            Regime::Bull => "market +7% to +15% a year at 12-16% vol; yields and the spread drift halfway back to 3.5% / 2.5% / 3.2%",
            Regime::Chop => "+10% / -9.1% swings (amplitude x depth factor) about every 95 bars at 20% vol, ending flat",
            Regime::SlowCrash => "2008-like: rollover, decline, panic and final leg (about -57% x depth factor), yields down, bills to zero, spread to 17%, then a recovery",
            Regime::VCrash => "2020-like: melt-up, -34% (x depth) in about 23 bars at 85% vol, rebound and recovery, bills to zero",
            Regime::RatesShock => "2022-like: stocks -28% in three legs (x depth) while the 10-year rises 2.7 points and bills 4 to 5, then a recovery",
            Regime::TechCrash => "tech run-up, tech factor -41% (x depth) while the market factor falls 10%, then a rotation",
        }
    }
}

/// SplitMix64, as `stress` uses (its own copy: that one is private).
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
    fn below(&mut self, n: usize) -> usize {
        ((self.uniform() * n as f64) as usize).min(n - 1)
    }
}

/// Yields and the spread where the last phase left them, percent.
#[derive(Debug, Clone, Copy)]
struct Levels {
    tnx: f64,
    irx: f64,
    spread: f64,
}

/// `(1 + m)` raised to `j`, less one: a move with its log scaled by `j`.
fn deepen(m: f64, j: f64) -> f64 {
    (1.0 + m).powf(j) - 1.0
}

/// Rescale the phases' lengths (weights) to sum to `total` bars, each at least 5.
fn fit(phases: &mut [Phase], total: usize) {
    let w: f64 = phases.iter().map(|p| p.days as f64).sum();
    let n = phases.len();
    let mut used = 0;
    for (i, p) in phases.iter_mut().enumerate() {
        if i + 1 == n {
            p.days = total.saturating_sub(used).max(5);
        } else {
            p.days = ((p.days as f64 * total as f64 / w).round() as usize).max(5);
            used += p.days;
        }
    }
}

/// The phases of one regime of `total` bars from levels `lv`, and the levels it ends on.
fn regime_phases(r: Regime, total: usize, rng: &mut Rng, lv: Levels) -> (Vec<Phase>, Levels) {
    let j = DEPTH_LO + DEPTH_SPAN * rng.uniform();
    let u = rng.uniform();
    let Levels { tnx, irx, spread } = lv;
    let mut v: Vec<Phase> = match r {
        Regime::Bull => {
            let years = total as f64 / 252.0;
            let g = |a: f64| (1.0 + a).powf(years) - 1.0;
            vec![ph(
                "bull",
                total,
                g(0.07 + 0.08 * u),
                g(0.03),
                g(0.02),
                tnx + 0.5 * (3.5 - tnx),
                irx + 0.5 * (2.5 - irx),
                spread + 0.6 * (3.2 - spread),
                0.12 + 0.04 * rng.uniform(),
                0.08,
            )]
        }
        Regime::Chop => {
            let mut n = ((total as f64 / 95.0).round() as usize).max(2);
            n += n % 2;
            let up = 0.10 * j;
            let down = 1.0 / (1.0 + up) - 1.0;
            (0..n)
                .map(|i| {
                    let (name, m, t) = if i % 2 == 0 {
                        ("chop_up", up, 0.03)
                    } else {
                        ("chop_down", down, 1.0 / 1.03 - 1.0)
                    };
                    ph(name, 95, m, t, 0.0, tnx, irx, spread + 0.3, 0.20, 0.10)
                })
                .collect()
        }
        Regime::SlowCrash => {
            let lo = |x: f64, floor: f64| x.max(floor);
            vec![
                ph(
                    "rollover",
                    120,
                    deepen(-0.05, j),
                    0.0,
                    0.10,
                    lo(tnx - 0.4, 1.0),
                    irx * 0.7,
                    spread + 1.5,
                    0.17,
                    0.08,
                ),
                ph(
                    "decline",
                    200,
                    deepen(-0.18, j),
                    -0.03,
                    0.25,
                    lo(tnx - 1.0, 0.9),
                    irx * 0.33,
                    spread + 4.5,
                    0.22,
                    0.09,
                ),
                ph(
                    "panic",
                    110,
                    deepen(-0.38, j),
                    -0.05,
                    -0.50,
                    lo(tnx - 2.7, 0.8),
                    0.05,
                    (spread + 13.5).min(20.0),
                    0.55,
                    0.15,
                ),
                ph(
                    "final_leg",
                    60,
                    deepen(-0.12, j),
                    0.0,
                    -0.10,
                    lo(tnx - 2.2, 1.0),
                    0.10,
                    (spread + 12.5).min(19.0),
                    0.40,
                    0.12,
                ),
                ph(
                    "recovery",
                    250,
                    0.55,
                    0.08,
                    0.25,
                    lo(tnx - 1.4, 1.2),
                    0.10,
                    7.0,
                    0.24,
                    0.10,
                ),
            ]
        }
        Regime::VCrash => vec![
            ph(
                "melt_up",
                40,
                0.05,
                0.03,
                0.02,
                tnx - 0.2,
                irx,
                (spread - 0.2).max(2.5),
                0.12,
                0.08,
            ),
            ph(
                "crash",
                23,
                deepen(-0.34, j),
                0.02,
                -0.30,
                (tnx - 1.1).max(0.5),
                0.05,
                spread + 5.0,
                0.85,
                0.15,
            ),
            ph(
                "rebound",
                60,
                0.30,
                0.08,
                0.05,
                (tnx - 1.15).max(0.5),
                0.10,
                spread + 2.5,
                0.40,
                0.12,
            ),
            ph(
                "recovery",
                200,
                0.22,
                0.08,
                0.25,
                (tnx - 0.85).max(0.7),
                0.08,
                spread + 0.3,
                0.20,
                0.10,
            ),
        ],
        Regime::RatesShock => {
            let t = |x: f64| (tnx + x).min(9.0);
            let b = |x: f64| (irx + x).min(7.0);
            vec![
                ph(
                    "first_leg",
                    60,
                    deepen(-0.09, j),
                    -0.06,
                    0.25,
                    t(0.9),
                    b(0.5),
                    spread + 0.8,
                    0.24,
                    0.12,
                ),
                ph(
                    "second_leg",
                    100,
                    deepen(-0.14, j),
                    -0.10,
                    0.05,
                    t(1.7),
                    b(2.5),
                    spread + 2.5,
                    0.27,
                    0.12,
                ),
                ph(
                    "bear_rally",
                    45,
                    0.12,
                    0.05,
                    -0.05,
                    t(1.2),
                    b(2.6),
                    spread + 1.5,
                    0.20,
                    0.10,
                ),
                ph(
                    "third_leg",
                    70,
                    deepen(-0.14, j),
                    -0.08,
                    -0.12,
                    t(2.7),
                    b(4.0),
                    spread + 2.2,
                    0.25,
                    0.12,
                ),
                ph(
                    "recovery",
                    230,
                    0.22,
                    0.15,
                    -0.05,
                    t(2.3),
                    b(5.0),
                    spread + 1.0,
                    0.17,
                    0.10,
                ),
            ]
        }
        Regime::TechCrash => vec![
            ph(
                "tech_bubble",
                150,
                0.10,
                0.22,
                0.03,
                tnx + 0.3,
                irx + 0.3,
                (spread - 0.3).max(2.5),
                0.17,
                0.14,
            ),
            ph(
                "tech_bust",
                250,
                -0.10,
                deepen(-0.409, j),
                0.05,
                (tnx - 0.5).max(0.3),
                (irx - 0.5).max(0.05),
                spread + 1.0,
                0.24,
                0.32,
            ),
            ph(
                "rotation",
                300,
                0.14,
                0.05,
                0.08,
                tnx,
                irx,
                spread + 0.1,
                0.16,
                0.14,
            ),
        ],
    };
    fit(&mut v, total);
    let last = v[v.len() - 1];
    let end = Levels {
        tnx: last.tnx,
        irx: last.irx,
        spread: last.spread,
    };
    (v, end)
}

/// One chained path: its scenario (for `stress::generate`) and where each regime sits.
pub struct Chain {
    pub seed: u64,
    pub scenario: Scenario,
    /// (regime, first bar after the warm-up, bars).
    pub regimes: Vec<(Regime, usize, usize)>,
}

/// The chained path of `seed`: regimes drawn at random (never the same twice in a row), each
/// at its base length times a factor in [0.6, 1.6) and a depth factor in [0.75, 1.25),
/// until `CHAIN_DAYS` bars are filled exactly. A regime that does not fit is cut to the bars
/// left (a bull or chop takes its place when even 60% of it does not fit), and a tail under
/// `MIN_REGIME` bars joins the regime before it. Deterministic per seed.
pub fn chain(seed: u64) -> Chain {
    let mut rng = Rng(seed ^ 0xC4A1_ED00_5EED_0014);
    rng.next_u64();
    let mut lv = Levels {
        tnx: LEVELS.0,
        irx: LEVELS.1,
        spread: LEVELS.2,
    };
    let mut phases: Vec<Phase> = Vec::new();
    let mut regimes: Vec<(Regime, usize, usize)> = Vec::new();
    let mut left = CHAIN_DAYS;
    let mut prev: Option<Regime> = None;
    while left > 0 {
        let choices: Vec<Regime> = Regime::ALL
            .iter()
            .copied()
            .filter(|r| Some(*r) != prev)
            .collect();
        let mut r = choices[rng.below(choices.len())];
        let s = LEN_LO + LEN_SPAN * rng.uniform();
        let base = r.base_days() as f64;
        let mut total = (base * s).round() as usize;
        if total > left {
            if base * LEN_LO > left as f64 {
                r = if prev == Some(Regime::Bull) {
                    Regime::Chop
                } else {
                    Regime::Bull
                };
            }
            total = left;
        }
        if left - total < MIN_REGIME {
            total = left;
        }
        let (v, end) = regime_phases(r, total, &mut rng, lv);
        lv = end;
        regimes.push((r, CHAIN_DAYS - left, total));
        phases.extend(v);
        left -= total;
        prev = Some(r);
    }
    Chain {
        seed,
        scenario: Scenario {
            id: CHAIN_ID,
            title: "Chained regimes (20 years)",
            about: "Bull, chop, slow crash, V crash, rates shock and tech crash regimes in random order and lengths.",
            levels: LEVELS,
            phases,
            crash: None,
        },
        regimes,
    }
}

/// One row on one chained path, over the whole trading window.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChainStats {
    pub cagr: f64,
    pub sharpe: f64,
    pub max_dd: f64,
    /// Share of the window's bars at least `UNDER` below the running peak.
    pub underwater: f64,
    /// Longest stretch below the running peak (any depth: the longest wait for a new high), bars.
    pub longest: usize,
}

/// Stats of an equity curve on the world calendar (NaN where it has no bar) from `start`.
pub fn chain_stats(eq: &[f64], rf: &[f64], t: &[i64], start: usize) -> ChainStats {
    let last = eq.len() - 1;
    let (mut r, mut f) = (Vec::new(), Vec::new());
    for i in start + 1..=last {
        if eq[i].is_finite() && eq[i - 1].is_finite() && eq[i - 1] > 0.0 {
            r.push(eq[i] / eq[i - 1] - 1.0);
            f.push(rf[i - 1]);
        }
    }
    let days = (t[last] - t[start]) as f64 / 86_400.0;
    let st = stats(&r, &f, days);
    let (mut peak, mut under, mut n, mut run, mut longest) = (f64::MIN, 0usize, 0usize, 0, 0);
    for x in eq[start..].iter().filter(|x| x.is_finite()) {
        n += 1;
        if *x >= peak * (1.0 - 1e-9) {
            peak = peak.max(*x);
            run = 0;
        } else {
            run += 1;
            longest = longest.max(run);
        }
        if *x <= peak * (1.0 - UNDER) {
            under += 1;
        }
    }
    ChainStats {
        cagr: st.cagr,
        sharpe: st.sharpe,
        max_dd: st.max_dd,
        underwater: if n > 0 {
            under as f64 / n as f64
        } else {
            f64::NAN
        },
        longest,
    }
}

/// One row over every chained path.
#[derive(Debug, Clone, Default)]
pub struct ChainAgg {
    pub runs: Vec<ChainStats>,
    pub errors: usize,
    pub first_error: Option<String>,
}

impl ChainAgg {
    fn col(&self, f: impl Fn(&ChainStats) -> f64) -> Vec<f64> {
        self.runs.iter().map(f).collect()
    }
    pub fn cagr_median(&self) -> f64 {
        median(&self.col(|s| s.cagr))
    }
    pub fn cagr_p10(&self) -> f64 {
        quantile(&self.col(|s| s.cagr), 0.10)
    }
    pub fn sharpe_median(&self) -> f64 {
        median(&self.col(|s| s.sharpe))
    }
    pub fn worst_dd(&self) -> f64 {
        self.runs.iter().map(|s| s.max_dd).fold(f64::NAN, f64::max)
    }
    pub fn dd_median(&self) -> f64 {
        median(&self.col(|s| s.max_dd))
    }
    pub fn blowups(&self) -> usize {
        self.runs.iter().filter(|s| s.max_dd >= BLOWUP_DD).count()
    }
    pub fn underwater_median(&self) -> f64 {
        median(&self.col(|s| s.underwater))
    }
    /// The longest underwater stretch of any path, years.
    pub fn longest_years(&self) -> f64 {
        self.runs.iter().map(|s| s.longest).max().unwrap_or(0) as f64 / 252.0
    }
}

/// The rows of the chained test: SPY, QQQ, every survivor, the survivor blends, the templates.
pub fn chain_rows(surv: &[Survivor], decor: &[usize]) -> Result<Vec<RowDef>, String> {
    let mut rows: Vec<RowDef> = ["SPY", "QQQ"]
        .iter()
        .map(|s| RowDef {
            id: format!("hold-{}", s.to_lowercase()),
            name: format!("hold {s}"),
            kind: "reference",
            item: Item::Hold(s.to_string()),
            app: true,
            how: format!("buy and hold {s}"),
        })
        .collect();
    rows.extend(surv.iter().map(|s| RowDef {
        id: s.id.clone(),
        name: s.label.clone(),
        kind: "survivor",
        item: Item::Rule(s.id.clone()),
        app: true,
        how: s.label.clone(),
    }));
    rows.extend(blend_rows(surv, decor)?);
    for spec in bm_blend::templates::allocator_specs() {
        rows.push(blend_row(
            &slug(&spec.name),
            "template",
            &spec,
            "allocator template".into(),
        )?);
    }
    Ok(rows)
}

/// `Crash-aware core and satellite (60/40)` -> `crash-aware-core-and-satellite-60-40`.
pub fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c.to_ascii_lowercase());
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    s.trim_end_matches('-').to_string()
}

/// The chained study: every row on `n` chained paths from seed `first`.
pub struct ChainStudy {
    pub rows: Vec<RowDef>,
    pub aggs: Vec<ChainAgg>,
    pub chains: Vec<Chain>,
    pub first: u64,
}

pub fn chained(
    rows: Vec<RowDef>,
    first: u64,
    n: u64,
    threads: usize,
) -> Result<ChainStudy, String> {
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for d in &rows {
        for s in d.symbols() {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let mut aggs = vec![ChainAgg::default(); rows.len()];
    let mut chains = Vec::new();
    for seed in first..first + n {
        let c = chain(seed);
        let w: World = generate(&c.scenario, seed, &need);
        let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
        let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let res = parallel(rows.len(), threads, |k| {
            equity(&rows[k], &w, &index).map(|(eq, _)| chain_stats(&eq, &rf, &w.t, w.start))
        });
        for (a, r) in aggs.iter_mut().zip(res) {
            match r {
                Ok(s) => a.runs.push(s),
                Err(e) => {
                    a.errors += 1;
                    a.first_error.get_or_insert(e);
                }
            }
        }
        eprintln!("generate --robust chained: seed {seed} done");
        chains.push(c);
    }
    Ok(ChainStudy {
        rows,
        aggs,
        chains,
        first,
    })
}

// ------------------------------------------------------------------ inputs

/// The decorrelated pick of `blends.csv` (`gen-decorrelated`), as indices into `surv`.
pub fn decor_from_blends(text: &str, surv: &[Survivor]) -> Result<Vec<usize>, String> {
    let t = Table::parse(text);
    let r = t
        .rows
        .iter()
        .find(|r| t.get(r, "row") == "gen-decorrelated" && t.get(r, "scenario") == "all")
        .ok_or("blends.csv has no gen-decorrelated row (run `bm-lab generate --blend` first)")?;
    t.get(r, "members")
        .split(" + ")
        .map(|id| {
            surv.iter()
                .position(|s| s.id == id.trim())
                .ok_or_else(|| format!("blends.csv: `{id}` is not a survivor"))
        })
        .collect()
}

/// `full_oos_sharpe` of each survivor as `survivors.csv` reports it.
fn csv_sharpe(s: &Survivor) -> f64 {
    s.oos_sharpe
}

// ------------------------------------------------------------------ outputs

/// Everything the files need.
pub struct RobustStudy {
    pub surv: Vec<SurvivorRobust>,
    pub chain: ChainStudy,
    pub scenarios: Vec<String>,
    pub seeds: u64,
    pub secs: f64,
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub const CSV_COLUMNS: [&str; 27] = [
    "part",
    "row",
    "kind",
    "label",
    "param",
    "default",
    "value",
    "paths",
    "errors",
    "oos_sharpe",
    "own_oos_sharpe",
    "csv_oos_sharpe",
    "keep",
    "neighbours",
    "median_neighbour_sharpe",
    "worst_neighbour_sharpe",
    "worst_neighbour",
    "neighbour_blowups",
    "blowups",
    "worst_dd",
    "stable",
    "cagr_median",
    "cagr_p10",
    "sharpe_median",
    "dd_median",
    "underwater10_median",
    "underwater_longest_years",
];

/// One CSV line from (column, value) pairs; columns not named are empty.
fn line(cells: &[(&str, String)]) -> String {
    let v: Vec<String> = CSV_COLUMNS
        .iter()
        .map(|c| {
            cells
                .iter()
                .find(|x| x.0 == *c)
                .map_or(String::new(), |x| csv_field(&x.1))
        })
        .collect();
    v.join(",") + "\n"
}

pub fn csv(st: &RobustStudy) -> String {
    let mut s = String::from("# SYNTHETIC scenarios, not market data: survivor robustness (bm-lab generate --robust). part=survivor/neighbour: the parameter neighbourhood on the 120 paths the survivors were chosen on (oos_ = second half of each path); part=chained: 20-year chained-regime paths, seeds from 5001, scored over the whole window (fresh paths for the survivors).\n");
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    for r in &st.surv {
        let own = r.own_sharpe();
        let worst = r.worst();
        s.push_str(&line(&[
            ("part", "survivor".into()),
            ("row", r.surv.id.clone()),
            ("kind", "survivor".into()),
            ("label", r.surv.label.clone()),
            ("paths", r.own.paths.len().to_string()),
            ("errors", r.own.errors.to_string()),
            ("oos_sharpe", f4(own)),
            ("own_oos_sharpe", f4(own)),
            ("csv_oos_sharpe", f4(csv_sharpe(&r.surv))),
            ("keep", f4(r.keep())),
            ("neighbours", r.neigh.len().to_string()),
            ("median_neighbour_sharpe", f4(r.median_neighbour())),
            (
                "worst_neighbour_sharpe",
                worst.map_or(String::new(), |w| f4(w.1.oos_sharpe())),
            ),
            (
                "worst_neighbour",
                worst.map_or(String::new(), |w| w.0.label()),
            ),
            ("neighbour_blowups", r.neighbour_blowups().to_string()),
            ("blowups", r.own.blowups().to_string()),
            ("worst_dd", f4(r.own.worst_dd())),
            ("stable", r.stable().to_string()),
        ]));
        for (n, a) in &r.neigh {
            s.push_str(&line(&[
                ("part", "neighbour".into()),
                ("row", r.surv.id.clone()),
                ("kind", "neighbour".into()),
                ("label", n.label()),
                ("param", n.key.clone()),
                ("default", f4(n.default)),
                ("value", f4(n.value)),
                ("paths", a.paths.len().to_string()),
                ("errors", a.errors.to_string()),
                ("oos_sharpe", f4(a.oos_sharpe())),
                ("own_oos_sharpe", f4(own)),
                (
                    "keep",
                    f4(if own > 0.0 {
                        a.oos_sharpe() / own
                    } else {
                        f64::NAN
                    }),
                ),
                ("blowups", a.blowups().to_string()),
                ("worst_dd", f4(a.worst_dd())),
            ]));
        }
    }
    let stable: HashMap<&str, bool> = st
        .surv
        .iter()
        .map(|r| (r.surv.id.as_str(), r.stable()))
        .collect();
    for (d, a) in st.chain.rows.iter().zip(&st.chain.aggs) {
        let mut cells = vec![
            ("part", "chained".to_string()),
            ("row", d.id.clone()),
            ("kind", d.kind.to_string()),
            ("label", d.name.clone()),
            ("paths", a.runs.len().to_string()),
            ("errors", a.errors.to_string()),
            ("blowups", a.blowups().to_string()),
            ("worst_dd", f4(a.worst_dd())),
            ("cagr_median", f4(a.cagr_median())),
            ("cagr_p10", f4(a.cagr_p10())),
            ("sharpe_median", f4(a.sharpe_median())),
            ("dd_median", f4(a.dd_median())),
            ("underwater10_median", f4(a.underwater_median())),
            ("underwater_longest_years", f4(a.longest_years())),
        ];
        if let Some(s) = stable.get(d.id.as_str()) {
            cells.push(("stable", s.to_string()));
        }
        s.push_str(&line(&cells));
    }
    s
}

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn pc(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

/// Chained rows best first: by CAGR p10, then the median.
fn chain_order(c: &ChainStudy) -> Vec<usize> {
    let mut v: Vec<usize> = (0..c.rows.len())
        .filter(|k| !c.aggs[*k].runs.is_empty())
        .collect();
    v.sort_by(|a, b| {
        let (x, y) = (&c.aggs[*a], &c.aggs[*b]);
        y.cagr_p10()
            .total_cmp(&x.cagr_p10())
            .then(y.cagr_median().total_cmp(&x.cagr_median()))
            .then(a.cmp(b))
    });
    v
}

pub fn markdown(st: &RobustStudy, command: &str) -> String {
    let mut md = String::new();
    let n = st.surv.len();
    let stable: Vec<&SurvivorRobust> = st.surv.iter().filter(|r| r.stable()).collect();
    let n_neigh: usize = st.surv.iter().map(|r| r.neigh.len()).sum();
    let paths = st.surv.first().map_or(0, |r| r.own.paths.len());
    let _ = writeln!(
        md,
        "# Survivor robustness on SYNTHETIC scenarios (not market data)\n"
    );
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. The {n} survivors were picked by their out-of-sample Sharpe on the 120 paths of part 1 (`bm-lab generate`'s full seeds), so part 1 is not out of sample for that choice: it asks whether nearby settings would have done as well. The chained paths of part 2 come from a new generator and seeds {}-{} that no earlier run used: the survivors were picked on other synthetic paths, so these paths are fresh for them (and for the blends and templates).\n", st.chain.first, st.chain.first + st.chain.chains.len() as u64 - 1);
    let _ = writeln!(md, "Command: `{command}` ({:.0} s)\n", st.secs);

    let _ = writeln!(md, "## Setup (SYNTHETIC scenarios)\n");
    let _ = writeln!(
        md,
        "- **Survivors**: the {n} rules of `survivors.csv`, best out-of-sample Sharpe first."
    );
    let _ = writeln!(md, "- **Neighbours**: each numeric parameter the rule's blocks read, nudged one at a time with the blocks fixed (`GenSpec::build_with`): entry windows (momentum lookback, SMA fast and slow, breakout and exit windows, the dips' uptrend SMA) and the filter's SMA (200 or 50 bars) and the time stop (63 or 5 bars) at x0.6, x0.8, x1.2 and x1.4, rounded to whole bars; the vol target and the ATR risk per trade (2%) at x0.8 and x1.2; the ATR trail at 2.5 and 3.5 (from 3); the drawdown floor at 20% and 30% (from 25%). The VIX filter, equal weight and the signal-flip exit have no number. {n_neigh} neighbours in all.");
    let _ = writeln!(md, "- **Neighbourhood paths**: {} scenarios ({}), {} seeds each ({paths} paths), the paths `generate` scored its finalists on. Sharpe is the out-of-sample (second-half) Sharpe over the cash yield, averaged over paths, as in `survivors.csv`; the survivor itself is rerun through the same override path with no override (column `csv_oos_sharpe` holds what `survivors.csv` reported).", st.scenarios.len(), st.scenarios.join(", "), st.seeds);
    let _ = writeln!(md, "- **Stable**: the median neighbour keeps at least {:.0}% of the survivor's own out-of-sample Sharpe, and no neighbour blows up (a path with a drawdown of {:.0}% or more over its whole trading window).", KEEP * 100.0, BLOWUP_DD * 100.0);
    let _ = writeln!(md, "- **Chained paths**: {} seeds from {} (`{CHAIN_ID}`, the `stress` five-factor generator with a new phase list): after the usual {WARMUP}-bar calm warm-up, {CHAIN_YEARS} years ({CHAIN_DAYS} bars) of regimes drawn at random, never the same twice in a row, each at its base length times [0.6, 1.6) and crash depths (log moves) times [0.75, 1.25); yields and the spread carry over from one regime to the next. Trading starts {LEAD} bars before the warm-up ends, as in `stress`; every number is over the whole trading window.", st.chain.chains.len(), st.chain.first);
    for r in Regime::ALL {
        let _ = writeln!(
            md,
            "  - `{}` (base {} bars): {}.",
            r.id(),
            r.base_days(),
            r.about()
        );
    }
    let _ = writeln!(md, "- **Chained rows**: buy-and-hold SPY and QQQ, the {n} survivors alone, the 7 survivor blends of `blends.md` (same members; the decorrelated pick read from `blends.csv`), and the {} allocator templates (`bm_blend::templates`); blends and templates run on the app's allocating-blend engine, as in `blends.md`. **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median over paths; **worst DD** the deepest drawdown of any path; a **blow-up** is a path with a drawdown of 75% or more; **under water** the share of bars 10% or more below the running peak (median over paths), and the **longest wait** for a new high (the longest stretch below the running peak, any depth) on any path.\n", st.chain.rows.iter().filter(|r| r.kind == "template").count());

    // Summary.
    let _ = writeln!(md, "## Summary (SYNTHETIC scenarios)\n");
    let blew: Vec<&SurvivorRobust> = st
        .surv
        .iter()
        .filter(|r| r.neighbour_blowups() > 0)
        .collect();
    let low: Vec<&SurvivorRobust> = st
        .surv
        .iter()
        .filter(|r| r.keep().is_nan() || r.keep() < KEEP)
        .collect();
    let _ = writeln!(
        md,
        "- **{} of {n} survivors are stable** (median neighbour keeps at least {:.0}% of the own OOS Sharpe, no neighbour blows up). {} fail the {:.0}% test; {} have a neighbour that blows up.",
        stable.len(),
        KEEP * 100.0,
        low.len(),
        KEEP * 100.0,
        blew.len()
    );
    let keeps: Vec<f64> = st.surv.iter().map(SurvivorRobust::keep).collect();
    let _ = writeln!(
        md,
        "- Median neighbour over own OOS Sharpe across survivors: median {}, lowest {}, highest {}.",
        pc(median(&keeps)),
        pc(keeps.iter().copied().fold(f64::NAN, f64::min)),
        pc(keeps.iter().copied().fold(f64::NAN, f64::max))
    );
    let diffs: Vec<f64> = st
        .surv
        .iter()
        .map(|r| (r.own_sharpe() - csv_sharpe(&r.surv)).abs())
        .collect();
    let _ = writeln!(
        md,
        "- Self-check: the survivors rerun through the override path with no override match `survivors.csv` (largest OOS Sharpe difference {:.4}).",
        diffs.iter().copied().fold(0.0, f64::max)
    );
    let worst_one = st
        .surv
        .iter()
        .flat_map(|r| r.neigh.iter().map(move |n| (r, n)))
        .filter(|(r, _)| r.own_sharpe() > 0.0)
        .min_by(|a, b| {
            let k =
                |x: &(&SurvivorRobust, &(Neighbour, Agg))| x.1 .1.oos_sharpe() / x.0.own_sharpe();
            k(a).total_cmp(&k(b))
        });
    if let Some((r, (nb, a))) = worst_one {
        let _ = writeln!(
            md,
            "- The single worst neighbour: `{}` with {} keeps {} of its own OOS Sharpe ({} vs {}); the largest one-parameter moves (x0.6 / x1.4 windows) cost most, as the table by parameter shows.",
            r.surv.id,
            nb.label().replace("->", "→"),
            pc(a.oos_sharpe() / r.own_sharpe()),
            sh(a.oos_sharpe()),
            sh(r.own_sharpe())
        );
    }
    let c = &st.chain;
    let order = chain_order(c);
    let find = |id: &str| c.rows.iter().position(|r| r.id == id);
    if let Some(k) = find("hold-spy") {
        let crashes = Regime::ALL.len() - 2;
        let _ = writeln!(
            md,
            "- The chained mix is harsh: {crashes} of the {} regimes are crashes or shocks and regimes are drawn evenly, so hold SPY's median CAGR over 20 years is {} with {} of {} paths below a 75% drawdown at some point. Read the chained numbers against SPY and QQQ on the same paths, not against history.",
            Regime::ALL.len(),
            pct(c.aggs[k].cagr_median()),
            c.aggs[k].blowups(),
            c.aggs[k].runs.len()
        );
    }
    let line_of = |k: usize| {
        let a = &c.aggs[k];
        format!(
            "`{}` CAGR median {} / p10 {}, Sharpe {}, worst DD {}, {} blow-ups",
            c.rows[k].id,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pc(-a.worst_dd()),
            a.blowups()
        )
    };
    for id in ["hold-spy", "hold-qqq"] {
        if let Some(k) = find(id) {
            let _ = writeln!(md, "- Chained paths, reference: {}.", line_of(k));
        }
    }
    for (kind, what) in [
        ("survivor", "best survivor"),
        ("blend", "best blend"),
        ("template", "best template"),
    ] {
        if let Some(&k) = order.iter().find(|k| c.rows[**k].kind == kind) {
            let _ = writeln!(md, "- Chained paths, {what} by CAGR p10: {}.", line_of(k));
        }
    }
    if let Some(spy) = find("hold-spy") {
        let s = &c.aggs[spy];
        for kind in ["survivor", "blend", "template"] {
            let ks: Vec<usize> = (0..c.rows.len())
                .filter(|k| c.rows[*k].kind == kind)
                .collect();
            let p10 = ks
                .iter()
                .filter(|k| c.aggs[**k].cagr_p10() > s.cagr_p10())
                .count();
            let med = ks
                .iter()
                .filter(|k| c.aggs[**k].cagr_median() > s.cagr_median())
                .count();
            let shp = ks
                .iter()
                .filter(|k| c.aggs[**k].sharpe_median() > s.sharpe_median())
                .count();
            let dd = ks
                .iter()
                .filter(|k| c.aggs[**k].worst_dd() < s.worst_dd())
                .count();
            let bl = ks.iter().filter(|k| c.aggs[**k].blowups() > 0).count();
            let _ = writeln!(md, "- Against hold SPY on the chained paths, {} {kind}s: {p10} have a higher CAGR p10, {med} a higher median CAGR, {shp} a higher median Sharpe, {dd} a shallower worst drawdown; {bl} blew up on some path.", ks.len());
        }
    }
    let stable_ids: BTreeSet<&str> = stable.iter().map(|r| r.surv.id.as_str()).collect();
    let (mut sp, mut up): (Vec<f64>, Vec<f64>) = (Vec::new(), Vec::new());
    for k in 0..c.rows.len() {
        if c.rows[k].kind == "survivor" {
            if stable_ids.contains(c.rows[k].id.as_str()) {
                sp.push(c.aggs[k].cagr_p10());
            } else {
                up.push(c.aggs[k].cagr_p10());
            }
        }
    }
    if up.is_empty() || sp.is_empty() {
        let _ = writeln!(md, "- {} the stability test, so the chained paths cannot compare stable with unstable survivors; the survivors' median CAGR p10 there is {}.\n", if up.is_empty() { "Every survivor passes" } else { "No survivor passes" }, pct(median(&sp.iter().chain(&up).copied().collect::<Vec<f64>>())));
    } else {
        let _ = writeln!(md, "- Stable vs not stable survivors on the chained paths: median CAGR p10 {} ({} stable) vs {} ({} not stable).\n", pct(median(&sp)), sp.len(), pct(median(&up)), up.len());
    }

    // Part 1 table.
    let _ = writeln!(
        md,
        "## Parameter neighbourhood (SYNTHETIC scenarios, {paths} paths)\n"
    );
    let _ = writeln!(md, "Own: the survivor's OOS Sharpe rerun here (`survivors.csv` in brackets when it differs by 0.005 or more). Keep: median neighbour over own. A rule reads entry · filter · sizing · exit · vehicle.\n");
    let _ = writeln!(md, "| # | id | rule | own OOS Sharpe | neighbours | median neighbour | keep | worst neighbour | neighbour blow-ups | stable |");
    let _ = writeln!(md, "|---:|---|---|---:|---:|---:|---:|---|---:|---|");
    for (i, r) in st.surv.iter().enumerate() {
        let own = r.own_sharpe();
        let mut own_s = sh(own);
        if (own - csv_sharpe(&r.surv)).abs() >= 0.005 {
            let _ = write!(own_s, " ({})", sh(csv_sharpe(&r.surv)));
        }
        let worst = r.worst().map_or("n/a".into(), |w| {
            format!(
                "{} ({})",
                w.0.label().replace("->", "→"),
                sh(w.1.oos_sharpe())
            )
        });
        let _ = writeln!(
            md,
            "| {} | {} | {} | {own_s} | {} | {} | {} | {worst} | {} | {} |",
            i + 1,
            r.surv.id,
            cut(&md_label(&r.surv.label), 80),
            r.neigh.len(),
            sh(r.median_neighbour()),
            pc(r.keep()),
            r.neighbour_blowups(),
            if r.stable() { "yes" } else { "no" }
        );
    }
    let _ = writeln!(md);

    // By parameter.
    let _ = writeln!(md, "### By parameter and step (SYNTHETIC scenarios)\n");
    let _ = writeln!(
        md,
        "Each neighbour's OOS Sharpe over its survivor's own, pooled over survivors.\n"
    );
    let _ = writeln!(
        md,
        "| parameter | step | neighbours | median keep | lowest keep | below 75% | blow-ups |"
    );
    let _ = writeln!(md, "|---|---|---:|---:|---:|---:|---:|");
    let mut by: BTreeMap<(String, String), Vec<(f64, usize)>> = BTreeMap::new();
    for r in &st.surv {
        let own = r.own_sharpe();
        for (nb, a) in &r.neigh {
            let step = step_name(nb);
            let k = if own > 0.0 {
                a.oos_sharpe() / own
            } else {
                f64::NAN
            };
            by.entry((nb.key.clone(), step))
                .or_default()
                .push((k, a.blowups()));
        }
    }
    for ((key, step), v) in &by {
        let ks: Vec<f64> = v.iter().map(|x| x.0).collect();
        let _ = writeln!(
            md,
            "| {key} | {step} | {} | {} | {} | {} | {} |",
            v.len(),
            pc(median(&ks)),
            pc(ks.iter().copied().fold(f64::NAN, f64::min)),
            ks.iter().filter(|k| **k < KEEP).count(),
            v.iter().filter(|x| x.1 > 0).count()
        );
    }
    let _ = writeln!(md);

    // Part 2.
    let _ = writeln!(
        md,
        "## Chained regime paths (SYNTHETIC scenarios, {} paths of {CHAIN_YEARS} years)\n",
        c.chains.len()
    );
    let _ = writeln!(md, "### Regime coverage (SYNTHETIC scenarios)\n");
    let _ = writeln!(
        md,
        "| regime | paths with it | occurrences | median length (bars) | share of all bars |"
    );
    let _ = writeln!(md, "|---|---:|---:|---:|---:|");
    let total_bars = (c.chains.len() * CHAIN_DAYS) as f64;
    for r in Regime::ALL {
        let lens: Vec<f64> = c
            .chains
            .iter()
            .flat_map(|ch| ch.regimes.iter().filter(|x| x.0 == r).map(|x| x.2 as f64))
            .collect();
        let with = c
            .chains
            .iter()
            .filter(|ch| ch.regimes.iter().any(|x| x.0 == r))
            .count();
        let _ = writeln!(
            md,
            "| `{}` | {with} | {} | {:.0} | {} |",
            r.id(),
            lens.len(),
            median(&lens),
            pc(lens.iter().sum::<f64>() / total_bars)
        );
    }
    let per: Vec<f64> = c.chains.iter().map(|ch| ch.regimes.len() as f64).collect();
    let _ = writeln!(
        md,
        "\nRegimes per path: median {:.0}, from {:.0} to {:.0}.\n",
        median(&per),
        per.iter().copied().fold(f64::INFINITY, f64::min),
        per.iter().copied().fold(0.0, f64::max)
    );

    let _ = writeln!(
        md,
        "### Results (SYNTHETIC scenarios, best CAGR p10 first)\n"
    );
    let _ = writeln!(md, "| # | row | kind | stable | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | >10% under water | longest wait for a new high |");
    let _ = writeln!(
        md,
        "|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for (i, &k) in order.iter().enumerate() {
        let (d, a) = (&c.rows[k], &c.aggs[k]);
        let stab = match st.surv.iter().find(|r| r.surv.id == d.id) {
            Some(r) if r.stable() => "yes",
            Some(_) => "no",
            None => "",
        };
        let name = if d.kind == "template" {
            format!("{} ({})", d.id, d.name)
        } else {
            d.id.clone()
        };
        let _ = writeln!(
            md,
            "| {} | `{}` | {} | {stab} | {} | {} | {} | {} | {} | {}/{} | {} | {:.1} y |",
            i + 1,
            name.replace('|', "/"),
            d.kind,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pc(-a.worst_dd()),
            pc(-a.dd_median()),
            a.blowups(),
            a.runs.len(),
            pc(a.underwater_median()),
            a.longest_years()
        );
    }
    let errs: Vec<String> = c
        .rows
        .iter()
        .zip(&c.aggs)
        .filter(|(_, a)| a.errors > 0)
        .map(|(d, a)| {
            format!(
                "`{}` ({} errors: {})",
                d.id,
                a.errors,
                a.first_error.clone().unwrap_or_default()
            )
        })
        .collect();
    if !errs.is_empty() {
        let _ = writeln!(
            md,
            "\nRows with errors (SYNTHETIC scenarios): {}.",
            errs.join("; ")
        );
    }
    let _ = writeln!(md, "\nChart: `docs/lab/report/robust.svg` (left: own vs median neighbour OOS Sharpe with the 75% line; right: chained-path CAGR p10 vs worst drawdown).");
    md
}

/// `x0.8`, `2.5`, `20%`: the step a neighbour takes, comparable across survivors.
fn step_name(n: &Neighbour) -> String {
    if WINDOW_KEYS.contains(&n.key.as_str()) || matches!(n.key.as_str(), "vol_target" | "atr_risk")
    {
        let m = n.value / n.default;
        let snap = WINDOW_STEPS
            .iter()
            .chain(&SCALE_STEPS)
            .copied()
            .min_by(|a, b| (a - m).abs().total_cmp(&(b - m).abs()))
            .unwrap_or(m);
        format!("x{}", num(snap))
    } else if n.key == "dd_floor" {
        pc(n.value)
    } else {
        num(n.value)
    }
}

// ------------------------------------------------------------------ main

/// `bm-lab generate --robust`: both tests, then `robust.csv`, `robust.md` in `out` and the
/// chart at `chart`.
#[allow(clippy::too_many_arguments)]
pub fn main(
    out: &Path,
    chart: &Path,
    seeds: u64,
    chain_first: u64,
    chain_seeds: u64,
    scenarios: &Option<Vec<String>>,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    let read = |f: &str| {
        std::fs::read_to_string(out.join(f))
            .map_err(|e| format!("read {}: {e}", out.join(f).display()))
    };
    let surv = read_survivors(&read("survivors.csv")?)?;
    let decor = decor_from_blends(&read("blends.csv")?, &surv)?;
    let sets = scenario_sets(scenarios);
    if sets.is_empty() {
        return Err("no scenario matches --scenarios".into());
    }
    let robust = neighbourhood(&surv, &sets, seeds, threads)?;
    eprintln!(
        "robust: neighbourhood done in {:.0} s",
        clock.elapsed().as_secs_f64()
    );
    let rows = chain_rows(&surv, &decor)?;
    let chain = chained(rows, chain_first, chain_seeds, threads)?;
    let st = RobustStudy {
        surv: robust,
        chain,
        scenarios: sets.iter().map(|(s, _)| s.id.to_string()).collect(),
        seeds,
        secs: clock.elapsed().as_secs_f64(),
    };
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&st);
    write(&out.join("robust.csv"), &text)?;
    write(&out.join("robust.md"), &markdown(&st, command))?;
    let src = out.join("robust.csv").display().to_string();
    let svg = crate::robust_charts::robust_chart(&text, &src)?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    let stable = st.surv.iter().filter(|r| r.stable()).count();
    println!(
        "{stable} of {} survivors stable (SYNTHETIC); chained paths: {} rows x {} seeds",
        st.surv.len(),
        st.chain.rows.len(),
        st.chain.chains.len()
    );
    for k in chain_order(&st.chain).into_iter().take(5) {
        let a = &st.chain.aggs[k];
        println!(
            "  {} ({}): CAGR median {}, p10 {}, Sharpe {:.2}, worst DD {} (SYNTHETIC)",
            st.chain.rows[k].id,
            st.chain.rows[k].kind,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            a.sharpe_median(),
            pct(-a.worst_dd())
        );
    }
    eprintln!(
        "wrote {}/{{robust.csv,robust.md}} and {} in {:.0} s",
        out.display(),
        chart.display(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn survivor(id: &str) -> Survivor {
        let spec = bm_backtest::generated_spec(id).unwrap();
        Survivor {
            id: id.into(),
            label: spec.label(),
            entry: spec.entry.label().into(),
            family: bm_blend::family(id),
            oos_sharpe: 0.5,
        }
    }

    #[test]
    fn neighbours_are_deterministic_and_keep_blocks_fixed() {
        let mut keys: BTreeSet<String> = BTreeSet::new();
        for s in bm_backtest::generated_specs() {
            for p in s.param_specs() {
                assert!(steps(&p.key, p.default).is_some(), "unknown key {}", p.key);
                keys.insert(p.key);
            }
            let a = neighbours(&s);
            assert_eq!(a, neighbours(&s));
            for n in &a {
                assert!(
                    (n.value - n.default).abs() > 1e-9,
                    "{} {}",
                    s.id(),
                    n.label()
                );
                // One override, a valid one; the built rule has the spec's own blocks.
                let o = n.overrides();
                assert_eq!(o.len(), 1);
                let built = s.build_with(&o).unwrap();
                use bm_backtest::Strategy;
                assert_eq!(built.info().name, s.label());
                assert_eq!(built.info().id, s.id());
            }
        }
        assert_eq!(keys.len(), 12);
        // gen_0346: SMA 20/100, VIX filter, ATR risk, signal flip.
        let s = bm_backtest::generated_spec("gen_0346").unwrap();
        let l: Vec<String> = neighbours(&s).iter().map(Neighbour::label).collect();
        assert_eq!(
            l,
            [
                "sma_fast 20 -> 12",
                "sma_fast 20 -> 16",
                "sma_fast 20 -> 24",
                "sma_fast 20 -> 28",
                "sma_slow 100 -> 60",
                "sma_slow 100 -> 80",
                "sma_slow 100 -> 120",
                "sma_slow 100 -> 140",
                "atr_risk 0.02 -> 0.016",
                "atr_risk 0.02 -> 0.024",
            ]
        );
        // gen_0074: TSMOM 63, credit filter, ATR risk, drawdown floor.
        let s = bm_backtest::generated_spec("gen_0074").unwrap();
        let keys: Vec<String> = neighbours(&s).iter().map(|n| n.key.clone()).collect();
        assert_eq!(keys.iter().filter(|k| *k == "lookback").count(), 4);
        assert_eq!(keys.iter().filter(|k| *k == "filter_sma").count(), 4);
        assert_eq!(keys.iter().filter(|k| *k == "dd_floor").count(), 2);
        assert_eq!(steps("dd_floor", 0.25), Some(vec![0.20, 0.30]));
        assert_eq!(steps("atr_trail", 3.0), Some(vec![2.5, 3.5]));
        assert_eq!(steps("time_stop", 63.0), Some(vec![38.0, 50.0, 76.0, 88.0]));
        assert_eq!(steps("nope", 1.0), None);
    }

    #[test]
    fn chained_paths_are_deterministic_and_cover_every_regime() {
        let mut seen: BTreeSet<Regime> = BTreeSet::new();
        for seed in CHAIN_SEED..CHAIN_SEED + CHAIN_SEEDS {
            let a = chain(seed);
            let b = chain(seed);
            assert_eq!(
                format!("{:?}", a.scenario.phases),
                format!("{:?}", b.scenario.phases)
            );
            assert_eq!(a.regimes, b.regimes);
            let days: usize = a.scenario.phases.iter().map(|p| p.days).sum();
            assert_eq!(days, CHAIN_DAYS, "seed {seed}");
            assert!(a.scenario.phases.iter().all(|p| p.days >= 5));
            let mut at = 0;
            for (k, (r, first, n)) in a.regimes.iter().enumerate() {
                assert_eq!(*first, at);
                at += n;
                assert!(*n >= 5);
                if k > 0 {
                    assert_ne!(a.regimes[k - 1].0, *r, "the same regime twice in a row");
                }
                seen.insert(*r);
            }
            assert_eq!(at, CHAIN_DAYS);
        }
        assert_eq!(seen.len(), Regime::ALL.len(), "{seen:?}");
        assert_ne!(
            format!("{:?}", chain(CHAIN_SEED).regimes),
            format!("{:?}", chain(CHAIN_SEED + 1).regimes)
        );
        // The world of a seed is the same twice.
        let c = chain(CHAIN_SEED);
        let need = vec!["QQQ".to_string()];
        let w1 = generate(&c.scenario, c.seed, &need);
        let w2 = generate(&c.scenario, c.seed, &need);
        assert_eq!(w1.t.len(), WARMUP + CHAIN_DAYS);
        let close = |w: &World| w.bars["SPY"].iter().map(|b| b.close).collect::<Vec<f64>>();
        assert_eq!(close(&w1), close(&w2));
        assert!(close(&w1).iter().all(|x| x.is_finite() && *x > 0.0));
    }

    #[test]
    fn an_override_onto_another_rules_numbers_is_that_rule() {
        // TSMOM 63d with a 126-bar lookback is gen_0134 (TSMOM 126d, same other blocks); SMA
        // 20/100 at 50/200 is gen_0452 (SMA 50/200 cross).
        let sets = scenario_sets(&Some(vec!["rates_shock_2022".into()]));
        let (sc, seed) = (&sets[0].0, sets[0].1 + 3);
        for (from, o, to) in [
            ("gen_0028", vec![("lookback", 126.0)], "gen_0134"),
            (
                "gen_0346",
                vec![("sma_fast", 50.0), ("sma_slow", 200.0)],
                "gen_0452",
            ),
        ] {
            let a = bm_backtest::generated_spec(from).unwrap();
            let b = bm_backtest::generated_spec(to).unwrap();
            assert_eq!(a.symbols(), b.symbols());
            let w = generate(sc, seed, &a.symbols());
            let p = synthetic_path(sc, &w, seed);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
            let o: HashMap<String, f64> = o.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
            let (moved, _) = run_rule(&a, &o, &p, &rf, &index).unwrap();
            let (by_id, _) = crate::generated::run_path(&p, to, &[], &rf).unwrap();
            assert_eq!(moved.oos.sharpe, by_id.oos.sharpe, "{from} -> {to}");
            assert_eq!(moved.dd, by_id.dd, "{from} -> {to}");
            assert!(moved.exposure > 0.0);
        }
    }

    #[test]
    fn stats_quantiles_and_slugs() {
        assert!((quantile(&[1.0, 2.0, 3.0, 4.0, 5.0], 0.1) - 1.4).abs() < 1e-12);
        assert!(quantile(&[], 0.1).is_nan());
        assert_eq!(
            slug("Crash-aware core and satellite (60/40)"),
            "crash-aware-core-and-satellite-60-40"
        );
        let t: Vec<i64> = (0..6).map(|k| k * 86_400).collect();
        let eq = [f64::NAN, 100.0, 110.0, 99.0, 104.5, 121.0];
        let s = chain_stats(&eq, &[0.0; 6], &t, 1);
        assert!((s.max_dd - 0.1).abs() < 1e-12);
        assert!((s.underwater - 0.2).abs() < 1e-12, "{}", s.underwater);
        assert_eq!(s.longest, 2);
    }

    #[test]
    fn a_tiny_robust_study_runs_and_is_labelled() {
        let surv = vec![
            survivor("gen_0028"),
            survivor("gen_0346"),
            survivor("gen_0029"),
        ];
        let sets: Vec<(Scenario, u64)> = scenario_sets(&Some(vec!["v_crash_2020".into()]));
        let robust = neighbourhood(&surv, &sets, 1, 2).unwrap();
        assert_eq!(robust.len(), 3);
        for r in &robust {
            assert_eq!(r.own.paths.len(), 1);
            assert!(r.neigh.iter().all(|n| n.1.paths.len() == 1));
        }
        // The survivor through the override path is the survivor run by id.
        let sc = &sets[0];
        let need: Vec<String> = bm_backtest::generated_spec("gen_0028").unwrap().symbols();
        let w = generate(&sc.0, sc.1, &need);
        let p = synthetic_path(&sc.0, &w, sc.1);
        let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
        let (by_id, _) = crate::generated::run_path(&p, "gen_0028", &[], &rf).unwrap();
        assert!((by_id.oos.sharpe - robust[0].own.paths[0].1.oos.sharpe).abs() < 1e-12);

        let rows: Vec<RowDef> = chain_rows(&surv, &[0, 2])
            .unwrap()
            .into_iter()
            .filter(|r| r.kind != "template" || r.id == "crash-aware-core-and-satellite-60-40")
            .filter(|r| r.id != "gen-top-20" && r.id != "gen-top-10")
            .collect();
        let chain = chained(rows, CHAIN_SEED, 1, 2).unwrap();
        assert!(chain
            .aggs
            .iter()
            .all(|a| a.runs.len() == 1 && a.errors == 0));
        let st = RobustStudy {
            surv: robust,
            chain,
            scenarios: vec!["v_crash_2020".into()],
            seeds: 1,
            secs: 0.0,
        };
        let text = csv(&st);
        assert!(text.starts_with("# SYNTHETIC"));
        let t = Table::parse(&text);
        assert_eq!(t.header.len(), CSV_COLUMNS.len());
        assert!(t.rows.iter().all(|r| r.len() == CSV_COLUMNS.len()));
        let md = markdown(&st, "test");
        for l in md.lines().filter(|l| l.starts_with('#')) {
            assert!(l.contains("SYNTHETIC"), "header without SYNTHETIC: {l}");
        }
        assert!(md.contains("fresh"));
        let svg = crate::robust_charts::robust_chart(&text, "robust.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
    }
}
