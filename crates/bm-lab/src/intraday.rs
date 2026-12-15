//! `bm-lab generate --intraday`: the survivor blends day-traded on **SYNTHETIC** minute bars
//! (generated prices, not market data).
//!
//! # The question
//!
//! "If you were to day trade this logic, about 20 trades a day, how would each of these two
//! blends do relative to SPY?" The blends: the **Workhorse** (equal money in the first
//! [`POOL_N`] survivors of `survivors.csv`, the app's survivor pool) and the **Aggressive**
//! (each day the [`TOP_N`] of the first [`RULES_N`] survivors with the highest trailing growth
//! over the past [`RANK_DAYS`] days, equal weight: the intraday analogue of "top 5 by trailing
//! CAGR"). Both normally hold for days to weeks. The one survivor with an option overlay
//! (`gen_6318`, a covered call, 44th) is left out of every variant ([`options_left_out`]), so
//! the Aggressive picks from 49.
//!
//! # Prices
//!
//! [`INTRA_SEEDS`] chained-regime worlds (cut from the planned [`PLANNED_SEEDS`] for time) (`generated_robust::chain`, `stress::generate`, the
//! survivors' universe) from seed [`INTRA_SEED`] up, a range no earlier run used. The window
//! is the first [`DAYS`] trading days after each world's warm-up (two years). Every daily bar of
//! the window (and [`WARM_DAYS`] days before it) becomes [`MINUTES`] one-minute bars: a share
//! [`GAP_SHARE`] of the day's variance is the overnight gap from the prior close to the open
//! (the open is redrawn from the move conditional on the close), the rest a Brownian bridge in
//! variance time from the open to the close under a U-shaped volatility profile ([`U_MID`],
//! [`U_EDGE`]), so the last minute closes exactly on the world's daily close. Funds share the
//! minute shocks through their loadings on SPY and on QQQ's part orthogonal to SPY (estimated
//! from the window's daily returns); the 2x and 3x funds are rebuilt from their index's minute
//! path with the daily reset of `stress::lever`, so they close on their daily close too;
//! `^VIX`, `^VIX3M`, `^TNX` and `^IRX` hold the prior close until the last minute, which takes
//! the day's close (they are computed from daily closes, so any path in between would leak the
//! close); `^IRX` is divided by [`MINUTES`] (each minute is a "day" to the engine, so its cash
//! pays a day's interest over the day). Daily bars are rebuilt from the minutes (open, high, low), so
//! the daily references trade the very same days. Everything is deterministic from the seed.
//!
//! # Day trading the logic
//!
//! Each minute is one bar to `bm_backtest`'s own engine (`run_strategy`): the minute bars get a
//! synthetic weekday calendar, one weekday per minute, so the rules' windows, weekly checks and
//! 21-bar minimum holds count minutes. A wrapper ([`DayTrader`]) runs the rule's own
//! `Strategy::on_bar` and then queues a sell of everything at the second-to-last minute's close
//! (filled at the last minute's open: flat at every close, never overnight) and blocks new
//! entries once the sleeve has made [`MAX_TRIPS`] entries that day. Indicators keep their
//! history across days. Costs: [`COSTS_BPS`] per side on traded notional (spread and slippage,
//! commission 0), through the engine's `slippage_bps`. The same rules also run on the daily
//! bars the normal way, with the same blend arithmetic (reference). If the Workhorse's sleeves
//! make fewer than [`FAST_TRIGGER`] round trips a day at 0 bps, a pre-declared faster variant
//! runs too: every window parameter of a rule divided by [`FAST_FACTOR`].
//!
//! Writes `intraday.csv` and `intraday.md` next to `survivors.csv` and the chart
//! `docs/lab/report/gen_intraday.svg`. Not part of `bm-lab report`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::{BacktestRequest, BarContext, Strategy, StrategyInfo};
use bm_core::Bar;

use crate::cli::{days_from_civil, write};
use crate::generated_robust::{chain, quantile};
use crate::report_charts::{AQUA, BLUE, ORANGE, TEXT};
use crate::stress::{generate, World, LEVERED, WARMUP};

// ------------------------------------------------------------------ settings (fixed first)

/// First seed of the intraday paths: 41001 and up. Fixed before the first run; no earlier run
/// used this range (see the assertions below and `tests::seeds_do_not_overlap`).
pub const INTRA_SEED: u64 = 41001;
/// Seeds reserved for this study (41001 to 41030): the 30 paths planned before the first run.
/// `--intraday-seeds` runs at most these.
pub const PLANNED_SEEDS: u64 = 30;
/// Paths the default run uses: cut from the planned 30 to 10 before the full run, because a
/// one-path timing run took 48 s on 4 cores (both minute variants), so 30 paths would take about
/// 24 minutes, over the 20-minute budget fixed with the plan. `--intraday-seeds 30` runs all 30.
pub const INTRA_SEEDS: u64 = 10;
/// Trading days per path: two years. Fixed before the first run.
pub const DAYS: usize = 504;
/// One-minute bars per trading day (09:30 to 16:00). Fixed before the first run.
pub const MINUTES: usize = 390;
/// Days of minute bars before the window, traded by nobody: indicators warm up on them (every
/// default window is at most 252 bars, under one day of minutes). Fixed before the first run.
pub const WARM_DAYS: usize = 2;
/// Share of a day's variance that is the overnight gap (prior close to open). Fixed before
/// the first run.
pub const GAP_SHARE: f64 = 0.30;
/// The U-shaped intraday volatility profile: a minute's volatility is proportional to
/// `U_MID + (U_EDGE - U_MID) * (2x - 1)^2`, `x` the minute's place in the day (0 to 1), then
/// scaled so the day's intraday variance is `1 - GAP_SHARE` of the daily variance: the first
/// and last minutes are about 3.3 times as volatile as midday. Fixed before the first run.
pub const U_MID: f64 = 0.6;
/// See [`U_MID`]. Fixed before the first run.
pub const U_EDGE: f64 = 2.0;
/// Trailing days of a fund's daily log returns that set its daily volatility for the bridge.
/// Fixed before the first run.
pub const VOL_DAYS: usize = 21;
/// A minute's high (low) reaches this many of the minute's standard deviations times |N(0,1)|
/// above (below) the larger (smaller) of its open and close. Fixed before the first run.
pub const WICK: f64 = 0.5;
/// Entries (so round trips: every position closes the same day) a sleeve may make per day;
/// further entries that day are ignored. Fixed before the first run.
pub const MAX_TRIPS: usize = 20;
/// The Workhorse: equal money in the first 30 survivors (screen order). Fixed before the first
/// run.
pub const POOL_N: usize = 30;
/// The Aggressive picks among the first 50 survivors (all of them), less any with an option
/// overlay ([`options_left_out`]: one, `gen_6318`). Fixed before the first run.
pub const RULES_N: usize = 50;
/// The Aggressive holds this many sleeves. Fixed before the first run.
pub const TOP_N: usize = 5;
/// The Aggressive ranks on growth over the past 20 trading days (fewer at the start; on the
/// first day, screen order). Fixed before the first run.
pub const RANK_DAYS: usize = 20;
/// Cost per side on traded notional, basis points (commission 0). Fixed before the first run.
pub const COSTS_BPS: [f64; 4] = [0.0, 0.5, 1.0, 2.0];
/// The faster variant divides every window parameter of a rule (bars) by this, rounded, at
/// least the parameter's minimum (2). Fixed before the first run.
pub const FAST_FACTOR: f64 = 5.0;
/// The faster variant runs when the Workhorse's sleeves average fewer round trips a day than
/// this at 0 bps on the plain minute run (half the cap: "far less than 20"). Fixed before the
/// first run.
pub const FAST_TRIGGER: f64 = 10.0;
/// The window parameters the faster variant scales (those `GenSpec::param_specs` counts in
/// bars). Fixed before the first run.
pub const FAST_KEYS: [&str; 8] = [
    "lookback",
    "sma_fast",
    "sma_slow",
    "entry_window",
    "exit_window",
    "uptrend_sma",
    "filter_sma",
    "time_stop",
];
/// Starting money of every blend and reference. Fixed before the first run.
pub const START_CASH: f64 = 100_000.0;
/// Salt of the minute-noise streams (the worlds use the seed itself).
const NOISE_SALT: u64 = 0x1D7A_2026_0000_0026;
/// First day of the minute bars' synthetic calendar (one weekday per minute).
const FAKE_FIRST_DAY: (i64, i64, i64) = (2200, 1, 1);

/// Output files, next to `survivors.csv`, and the chart's file name.
pub const CSV_FILE: &str = "intraday.csv";
pub const MD_FILE: &str = "intraday.md";
pub const CHART: &str = "gen_intraday.svg";

// Every earlier seed range ends below `INTRA_SEED` (the full list is in the tests).
const _: () =
    assert!(INTRA_SEED > crate::wf_fresh::WF_FRESH_SEED + crate::wf_fresh::WF_FRESH_SEEDS);
const _: () =
    assert!(INTRA_SEED > crate::holdout_fresh::FRESH_NEW_SEED + crate::holdout_fresh::FRESH_SEEDS);
const _: () = assert!(INTRA_SEED > crate::generated_holdout::NEW_SEED + 1000);

// ------------------------------------------------------------------ random numbers

/// SplitMix64 (the same generator as `stress`), with Box-Muller normals.
struct Mix(u64);

impl Mix {
    fn new(seed: u64, name: &str) -> Mix {
        let h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
        });
        let mut m = Mix(seed ^ NOISE_SALT ^ h.rotate_left(23));
        m.next_u64();
        m
    }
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

// ------------------------------------------------------------------ minute bars

/// The minute bars of one path and the daily bars rebuilt from them.
pub struct Market {
    /// Daily bars of every symbol: the world's, with the minute days' open, high and low
    /// rebuilt, cut at the window's last day.
    pub daily: HashMap<String, Vec<Bar>>,
    /// Minute bars of every symbol on a synthetic calendar (one weekday per minute).
    pub minute: HashMap<String, Vec<Bar>>,
    /// Minute timestamps (shared by every minute series).
    pub mt: Vec<i64>,
    /// World index of the first window day; minute days start at `first - warm`.
    pub first: usize,
    pub days: usize,
    pub warm: usize,
    pub minutes: usize,
}

impl Market {
    /// Minute index of the last warm-up minute (where trading starts).
    pub fn start(&self) -> usize {
        self.warm * self.minutes - 1
    }
}

/// Per-minute volatility multipliers of the U profile, scaled so their squares sum to 1.
pub fn profile(minutes: usize) -> Vec<f64> {
    let raw: Vec<f64> = (0..minutes)
        .map(|k| {
            let x = (k as f64 + 0.5) / minutes as f64;
            U_MID + (U_EDGE - U_MID) * (2.0 * x - 1.0).powi(2)
        })
        .collect();
    let norm = raw.iter().map(|m| m * m).sum::<f64>().sqrt();
    raw.iter().map(|m| m / norm).collect()
}

/// One weekday per minute from `FAKE_FIRST_DAY`, at 14:30 UTC like the worlds.
fn fake_calendar(n: usize) -> Vec<i64> {
    let (y, m, d) = FAKE_FIRST_DAY;
    let mut day = days_from_civil(y, m, d);
    let mut t = Vec::with_capacity(n);
    while t.len() < n {
        let wd = (day + 4).rem_euclid(7);
        if (1..=5).contains(&wd) {
            t.push(day * 86_400 + 14 * 3_600 + 1_800);
        }
        day += 1;
    }
    t
}

fn log_returns(b: &[Bar], from: usize, to: usize) -> Vec<f64> {
    (from..to)
        .map(|g| (b[g].close / b[g - 1].close).ln())
        .collect()
}

fn standardize(x: &[f64]) -> Vec<f64> {
    let n = x.len().max(1) as f64;
    let m = x.iter().sum::<f64>() / n;
    let sd = (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n).sqrt();
    if sd < 1e-15 {
        return vec![0.0; x.len()];
    }
    x.iter().map(|v| (v - m) / sd).collect()
}

/// Loadings of a fund's standardized daily returns on SPY and on QQQ's part orthogonal to SPY,
/// and its own share: `(a, b, idio)` with `a^2 + b^2 + idio^2 = 1`.
fn loadings(r: &[f64], x1: &[f64], x2: &[f64]) -> (f64, f64, f64) {
    let s = standardize(r);
    let n = s.len().max(1) as f64;
    let mut a = s.iter().zip(x1).map(|(p, q)| p * q).sum::<f64>() / n;
    let mut b = s.iter().zip(x2).map(|(p, q)| p * q).sum::<f64>() / n;
    let ss = a * a + b * b;
    if ss > 1.0 {
        let k = ss.sqrt();
        a /= k;
        b /= k;
    }
    (a, b, (1.0 - a * a - b * b).max(0.0).sqrt())
}

/// The minute bars of world `w` over days `first - warm .. first + days` (`minutes` a day)
/// and the daily bars rebuilt from them; `seed` drives the minute noise.
pub fn build_market(
    w: &World,
    first: usize,
    days: usize,
    warm: usize,
    minutes: usize,
    seed: u64,
) -> Result<Market, String> {
    if first < warm.max(VOL_DAYS) + 1 || first + days > w.t.len() || minutes < 3 {
        return Err("intraday: the window does not fit the world".into());
    }
    let (d0, d1) = (first - warm, first + days);
    let nd = d1 - d0;
    let mt = fake_calendar(nd * minutes);
    let prof = profile(minutes);
    // Cumulative variance time at the end of each minute (1 at the close).
    let mut vt = Vec::with_capacity(minutes);
    let mut acc = 0.0;
    for m in &prof {
        acc += m * m;
        vt.push(acc);
    }
    let last_v = acc;
    let vt: Vec<f64> = vt.iter().map(|v| v / last_v).collect();

    let spy = w.bars.get("SPY").ok_or("intraday: the world has no SPY")?;
    let qqq = w.bars.get("QQQ").ok_or("intraday: the world has no QQQ")?;
    let est_from = first.saturating_sub(252).max(1);
    let x1 = standardize(&log_returns(spy, est_from, d1));
    let rq = log_returns(qqq, est_from, d1);
    let (aq, _, _) = loadings(&rq, &x1, &vec![0.0; x1.len()]);
    let q_res: Vec<f64> = standardize(&rq)
        .iter()
        .zip(&x1)
        .map(|(q, s)| q - aq * s)
        .collect();
    let x2 = standardize(&q_res);

    // Shared shocks: per day the gap pair, then per minute the pair.
    let mut mk = Mix::new(seed, "market");
    let mut shared: Vec<([f64; 2], Vec<[f64; 2]>)> = Vec::with_capacity(nd);
    for _ in 0..nd {
        let g = [mk.normal(), mk.normal()];
        let z: Vec<[f64; 2]> = (0..minutes).map(|_| [mk.normal(), mk.normal()]).collect();
        shared.push((g, z));
    }

    let levered: HashMap<&str, (&str, f64)> = LEVERED.iter().map(|l| (l.0, (l.1, l.2))).collect();
    let mut syms: Vec<&String> = w.bars.keys().collect();
    syms.sort();
    let mut minute: HashMap<String, Vec<Bar>> = HashMap::new();
    let mut daily: HashMap<String, Vec<Bar>> = HashMap::new();
    let bar = |t: i64, o: f64, h: f64, l: f64, c: f64| Bar {
        t,
        open: o,
        high: h,
        low: l,
        close: c,
        adj_close: c,
        volume: 0.0,
    };

    // Base funds first (the levered ones read their index's minutes).
    for sym in &syms {
        let s = sym.as_str();
        if s.starts_with('^') || levered.contains_key(s) {
            continue;
        }
        let b = &w.bars[s];
        let (la, lb, li) = loadings(&log_returns(b, est_from, d1), &x1, &x2);
        let mut own = Mix::new(seed, s);
        let mut mins = Vec::with_capacity(nd * minutes);
        let mut day_bars = b[..d1].to_vec();
        for (j, g) in (d0..d1).enumerate() {
            let (c0, c) = (b[g - 1].close, b[g].close);
            let r = (c / c0).ln();
            let past = log_returns(b, g - VOL_DAYS, g);
            let sd = (past.iter().map(|x| x * x).sum::<f64>() / past.len() as f64)
                .sqrt()
                .max(1e-4);
            let (gz, z) = (&shared[j].0, &shared[j].1);
            let zg = la * gz[0] + lb * gz[1] + li * own.normal();
            let gap = GAP_SHARE * r + (GAP_SHARE * (1.0 - GAP_SHARE)).sqrt() * sd * zg;
            let open = c0 * gap.exp();
            let move_ = (c / open).ln();
            let s_in = sd * (1.0 - GAP_SHARE).sqrt();
            let mut walk = Vec::with_capacity(minutes);
            let mut wick = Vec::with_capacity(minutes);
            let mut acc = 0.0;
            for k in 0..minutes {
                let e = la * z[k][0] + lb * z[k][1] + li * own.normal();
                acc += s_in * prof[k] * e;
                walk.push(acc);
                wick.push((own.normal().abs(), own.normal().abs()));
            }
            let end = walk[minutes - 1];
            let (mut prev, mut hi, mut lo) = (open, f64::MIN, f64::MAX);
            for k in 0..minutes {
                let close = if k + 1 == minutes {
                    c
                } else {
                    open * (vt[k] * move_ + walk[k] - vt[k] * end).exp()
                };
                let sm = s_in * prof[k];
                let h = prev.max(close) * (WICK * sm * wick[k].0).exp();
                let l = prev.min(close) * (-WICK * sm * wick[k].1).exp();
                hi = hi.max(h);
                lo = lo.min(l);
                mins.push(bar(mt[j * minutes + k], prev, h, l, close));
                prev = close;
            }
            day_bars[g] = bar(b[g].t, open, hi, lo, c);
        }
        minute.insert(s.to_string(), mins);
        daily.insert(s.to_string(), day_bars);
    }

    for sym in &syms {
        let s = sym.as_str();
        let b = &w.bars[s];
        let mut mins = Vec::with_capacity(nd * minutes);
        let mut day_bars = b[..d1].to_vec();
        if let Some(&(base, k)) = levered.get(s) {
            let (Some(bm), Some(bd)) = (minute.get(base), w.bars.get(base)) else {
                continue;
            };
            for (j, g) in (d0..d1).enumerate() {
                let (p0, p) = (b[g - 1].close, b[g].close);
                let c0 = bd[g - 1].close;
                let px = |x: f64| (p0 * (1.0 + k * (x / c0 - 1.0))).max(1e-4);
                let (mut hi, mut lo) = (f64::MIN, f64::MAX);
                let mut open = 0.0;
                for m in 0..minutes {
                    let x = &bm[j * minutes + m];
                    let o = px(x.open);
                    if m == 0 {
                        open = o;
                    }
                    let c = if m + 1 == minutes { p } else { px(x.close) };
                    let h = px(x.high).max(o).max(c);
                    let l = px(x.low).min(o).min(c);
                    hi = hi.max(h);
                    lo = lo.min(l);
                    mins.push(bar(mt[j * minutes + m], o, h, l, c));
                }
                day_bars[g] = bar(b[g].t, open, hi, lo, p);
            }
        } else if s.starts_with('^') {
            // Index levels are computed from daily closes (the VIX from the day's SPY move),
            // so they hold the prior close all day and take the day's close at the last
            // minute: anything in between would leak the close. `^IRX` is per minute-"day".
            let scale = if s == "^IRX" { minutes as f64 } else { 1.0 };
            for (j, g) in (d0..d1).enumerate() {
                let (v0, v) = (b[g - 1].close / scale, b[g].close / scale);
                for m in 0..minutes {
                    let c = if m + 1 == minutes { v } else { v0 };
                    mins.push(bar(mt[j * minutes + m], v0, v0.max(c), v0.min(c), c));
                }
            }
        } else {
            continue;
        }
        minute.insert(s.to_string(), mins);
        daily.insert(s.to_string(), day_bars);
    }
    Ok(Market {
        daily,
        minute,
        mt,
        first,
        days,
        warm,
        minutes,
    })
}

// ------------------------------------------------------------------ the day trader

/// A rule day-traded: the rule's own `on_bar`, then everything sold at the second-to-last
/// minute's close (filled at the last minute's open, so flat at every close) and new entries
/// blocked once the sleeve has entered `cap` times that day. Bar `i` is minute `i % minutes`
/// of day `i / minutes` (the minute series start at a day's first minute).
pub struct DayTrader {
    inner: Box<dyn Strategy>,
    minutes: usize,
    cap: usize,
    day: usize,
    was_in: bool,
    entries: usize,
    /// Entries (= round trips) per day, indexed by `bar / minutes`.
    pub per_day: Vec<u32>,
    /// Bars on which an entry was blocked by the cap.
    pub blocked: usize,
}

impl DayTrader {
    pub fn new(inner: Box<dyn Strategy>, minutes: usize, cap: usize) -> DayTrader {
        DayTrader {
            inner,
            minutes,
            cap,
            day: usize::MAX,
            was_in: false,
            entries: 0,
            per_day: Vec::new(),
            blocked: 0,
        }
    }
}

impl Strategy for DayTrader {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (day, k) = (ctx.i / self.minutes, ctx.i % self.minutes);
        if day != self.day {
            self.day = day;
            self.entries = 0;
        }
        let syms = ctx.symbols();
        let held = syms.iter().any(|s| ctx.shares(s) > 0.0);
        if held && !self.was_in {
            self.entries += 1;
            if self.per_day.len() <= day {
                self.per_day.resize(day + 1, 0);
            }
            self.per_day[day] += 1;
        }
        self.was_in = held;
        self.inner.on_bar(ctx);
        if k + 2 == self.minutes {
            for s in syms {
                ctx.set_weight(s, 0.0);
            }
            for c in ctx.combos() {
                ctx.close_combo(c.id);
            }
        } else if k + 1 < self.minutes && !held && self.entries >= self.cap {
            // The next fill is today: a later weight order replaces the rule's.
            for s in syms {
                ctx.set_weight(s, 0.0);
            }
            self.blocked += 1;
        }
    }
}

// ------------------------------------------------------------------ sleeves

/// How a sleeve trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Variant {
    /// The rule on daily bars, the normal way (reference).
    Daily,
    /// The rule on minute bars, day-traded.
    Minute,
    /// The rule on minute bars with its windows divided by [`FAST_FACTOR`], day-traded.
    Fast,
}

impl Variant {
    pub fn id(self) -> &'static str {
        match self {
            Variant::Daily => "daily",
            Variant::Minute => "minute",
            Variant::Fast => "fast",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Variant::Daily => "daily bars, held overnight (reference)",
            Variant::Minute => "minute bars, day-traded",
            Variant::Fast => "minute bars, day-traded, windows / 5",
        }
    }
}

/// One rule on one path at one cost: its daily returns over the window and its round trips
/// per window day.
#[derive(Debug, Clone)]
pub struct Sleeve {
    pub ret: Vec<f64>,
    pub trips: Vec<u32>,
}

/// The rule's strategy object: defaults, or windows divided by [`FAST_FACTOR`].
pub fn rule(id: &str, fast: bool) -> Result<Box<dyn Strategy>, String> {
    let spec = bm_backtest::generated_spec(id).ok_or_else(|| format!("no generated rule {id}"))?;
    if !fast {
        return Ok(Box::new(spec.build()));
    }
    let over: HashMap<String, f64> = spec
        .param_specs()
        .iter()
        .filter(|p| FAST_KEYS.contains(&p.key.as_str()))
        .map(|p| (p.key.clone(), (p.default / FAST_FACTOR).round().max(p.min)))
        .collect();
    Ok(Box::new(spec.build_with(&over)?))
}

/// Run `strat` day-traded on the market's minute bars at `cost_bps` per side.
pub fn run_minute(
    strat: Box<dyn Strategy>,
    m: &Market,
    cost_bps: f64,
    cap: usize,
) -> Result<(Sleeve, DayTrader), String> {
    let info = strat.info();
    let mut dt = DayTrader::new(strat, m.minutes, cap);
    let req = BacktestRequest {
        strategy: info.id.clone(),
        start: Some(m.mt[m.start()]),
        commission_bps: 0.0,
        slippage_bps: cost_bps,
        initial_cash: START_CASH,
        ..BacktestRequest::default()
    };
    let res = bm_backtest::run_strategy(&req, &mut dt, &info.required_symbols, &m.minute)
        .map_err(|e| format!("{}: {e}", info.id))?;
    if res.equity.len() != m.days * m.minutes + 1 {
        return Err(format!(
            "{}: {} minute equity points, want {}",
            info.id,
            res.equity.len(),
            m.days * m.minutes + 1
        ));
    }
    let eq: Vec<f64> = (0..=m.days).map(|d| res.equity[d * m.minutes]).collect();
    let mut trips = vec![0u32; m.days];
    for (d, t) in trips.iter_mut().enumerate() {
        *t = dt.per_day.get(m.warm + d).copied().unwrap_or(0);
    }
    Ok((
        Sleeve {
            ret: eq.windows(2).map(|x| x[1] / x[0] - 1.0).collect(),
            trips,
        },
        dt,
    ))
}

/// Run the rule `id` on the market's daily bars the normal way at `cost_bps` per side.
pub fn run_daily(id: &str, m: &Market, cost_bps: f64) -> Result<Sleeve, String> {
    let t = &m.daily["SPY"];
    let req = BacktestRequest {
        strategy: id.to_string(),
        start: Some(t[m.first - 1].t),
        end: Some(t[m.first + m.days - 1].t),
        commission_bps: 0.0,
        slippage_bps: cost_bps,
        initial_cash: START_CASH,
        ..BacktestRequest::default()
    };
    let res = bm_backtest::run(&req, &m.daily).map_err(|e| format!("{id}: {e}"))?;
    if res.equity.len() != m.days + 1 {
        return Err(format!(
            "{id}: {} daily equity points, want {}",
            res.equity.len(),
            m.days + 1
        ));
    }
    let index: HashMap<i64, usize> = (0..m.days).map(|d| (t[m.first + d].t, d)).collect();
    let mut trips = vec![0u32; m.days];
    for tr in res.trades.iter().filter(|x| x.label == "long") {
        if let Some(&d) = index.get(&tr.entry_t) {
            trips[d] += 1;
        }
    }
    Ok(Sleeve {
        ret: res.equity.windows(2).map(|x| x[1] / x[0] - 1.0).collect(),
        trips,
    })
}

// ------------------------------------------------------------------ blends

/// One blend on one path: its equity at the start and each close, and its round trips.
#[derive(Debug, Clone, Default)]
pub struct BlendPath {
    pub eq: Vec<f64>,
    /// Mean round trips per held sleeve per day.
    pub trips_sleeve: f64,
    /// Mean round trips per day of the whole blend (all held sleeves).
    pub trips_blend: f64,
}

/// Equal money in `sleeves`, traded back to equal shares every close. Minute sleeves are flat
/// at the close, so that costs nothing; daily sleeves pay `cost` per dollar moved.
pub fn workhorse(sleeves: &[&Sleeve], cost: f64, daily: bool) -> BlendPath {
    let n = sleeves.len();
    let days = sleeves[0].ret.len();
    let mut eq = vec![START_CASH];
    let w = 1.0 / n as f64;
    let mut trips = 0.0;
    for d in 0..days {
        let r: f64 = sleeves.iter().map(|s| w * s.ret[d]).sum();
        let mut x = eq[d] * (1.0 + r);
        if daily && d + 1 < days {
            let turn: f64 = sleeves
                .iter()
                .map(|s| (w - w * (1.0 + s.ret[d]) / (1.0 + r)).abs())
                .sum();
            x *= 1.0 - cost * turn;
        }
        eq.push(x);
        trips += sleeves.iter().map(|s| s.trips[d] as f64).sum::<f64>();
    }
    BlendPath {
        eq,
        trips_sleeve: trips / (n * days) as f64,
        trips_blend: trips / days as f64,
    }
}

/// The sleeves the Aggressive holds on day `d`: the `top` with the highest growth over the
/// past `look` days (screen order on ties and on the first day).
pub fn picks(sleeves: &[&Sleeve], d: usize, top: usize, look: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..sleeves.len()).collect();
    if d == 0 {
        idx.truncate(top);
        return idx;
    }
    let from = d.saturating_sub(look);
    let g: Vec<f64> = sleeves
        .iter()
        .map(|s| s.ret[from..d].iter().map(|r| (1.0 + r).ln()).sum())
        .collect();
    idx.sort_by(|a, b| g[*b].total_cmp(&g[*a]).then(a.cmp(b)));
    idx.truncate(top);
    idx.sort_unstable();
    idx
}

/// Each day the [`TOP_N`] sleeves with the best trailing [`RANK_DAYS`] growth, equal money.
/// Daily sleeves pay `cost` per dollar moved between them; minute sleeves are flat at the close.
pub fn aggressive(sleeves: &[&Sleeve], cost: f64, daily: bool) -> BlendPath {
    let days = sleeves[0].ret.len();
    let mut eq = vec![START_CASH];
    let mut held: Vec<(usize, f64)> = Vec::new();
    let (mut trips, mut sleeve_days) = (0.0, 0.0);
    for d in 0..days {
        let p = picks(sleeves, d, TOP_N, RANK_DAYS);
        let w = 1.0 / p.len() as f64;
        let mut x = eq[d];
        if daily {
            let mut turn = 0.0;
            for (k, hw) in &held {
                let nw = if p.contains(k) { w } else { 0.0 };
                turn += (nw - hw).abs();
            }
            for k in &p {
                if !held.iter().any(|h| h.0 == *k) {
                    turn += w;
                }
            }
            if d > 0 {
                x *= 1.0 - cost * turn;
            }
        }
        let r: f64 = p.iter().map(|k| w * sleeves[*k].ret[d]).sum();
        held = p
            .iter()
            .map(|k| (*k, w * (1.0 + sleeves[*k].ret[d]) / (1.0 + r)))
            .collect();
        eq.push(x * (1.0 + r));
        trips += p.iter().map(|k| sleeves[*k].trips[d] as f64).sum::<f64>();
        sleeve_days += p.len() as f64;
    }
    BlendPath {
        eq,
        trips_sleeve: trips / sleeve_days,
        trips_blend: trips / days as f64,
    }
}

/// SPY bought at the first window open and held, and SPY bought at every open and sold at the
/// close; `cost` per side.
pub fn spy_refs(m: &Market, cost: f64) -> (BlendPath, BlendPath) {
    let b = &m.daily["SPY"];
    let o0 = b[m.first].open;
    let mut held = vec![START_CASH];
    let mut day = vec![START_CASH];
    for d in 0..m.days {
        let x = &b[m.first + d];
        held.push(START_CASH * (1.0 - cost) * x.close / o0);
        day.push(day[d] * x.close / x.open * (1.0 - cost) / (1.0 + cost));
    }
    let n = m.days as f64;
    (
        BlendPath {
            eq: held,
            trips_sleeve: 1.0 / n,
            trips_blend: 1.0 / n,
        },
        BlendPath {
            eq: day,
            trips_sleeve: 1.0,
            trips_blend: 1.0,
        },
    )
}

// ------------------------------------------------------------------ stats

#[derive(Debug, Clone, Copy, Default)]
pub struct PathStats {
    pub cagr: f64,
    pub sharpe: f64,
    pub max_dd: f64,
    pub end: f64,
}

/// CAGR over trading years (252 days), Sharpe of daily returns over the cash yield (sample
/// stdev, x sqrt 252), max drawdown on closes. `rf[d]` is the annual yield at day `d`'s start.
pub fn path_stats(eq: &[f64], rf: &[f64]) -> PathStats {
    let n = eq.len() - 1;
    let r: Vec<f64> = eq.windows(2).map(|x| x[1] / x[0] - 1.0).collect();
    let ex: Vec<f64> = r.iter().zip(rf).map(|(a, f)| a - f / 252.0).collect();
    let m = ex.iter().sum::<f64>() / n as f64;
    let sd = (ex.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n as f64 - 1.0).max(1.0)).sqrt();
    let (mut peak, mut dd) = (f64::MIN, 0.0f64);
    for x in eq {
        peak = peak.max(*x);
        dd = dd.max(1.0 - x / peak);
    }
    PathStats {
        cagr: (eq[n] / eq[0]).powf(252.0 / n as f64) - 1.0,
        sharpe: if sd > 1e-12 {
            m / sd * 252f64.sqrt()
        } else {
            0.0
        },
        max_dd: dd,
        end: eq[n],
    }
}

/// One row of the tables: a blend or reference at one variant and cost over every path.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub variant: &'static str,
    pub cost_bps: f64,
    pub paths: Vec<BlendPath>,
    pub stats: Vec<PathStats>,
}

impl Row {
    fn col(&self, f: impl Fn(&PathStats) -> f64) -> Vec<f64> {
        self.stats.iter().map(f).collect()
    }
    pub fn cagr_median(&self) -> f64 {
        quantile(&self.col(|s| s.cagr), 0.5)
    }
    pub fn cagr_p10(&self) -> f64 {
        quantile(&self.col(|s| s.cagr), 0.1)
    }
    pub fn sharpe_median(&self) -> f64 {
        quantile(&self.col(|s| s.sharpe), 0.5)
    }
    pub fn worst_dd(&self) -> f64 {
        self.col(|s| s.max_dd).into_iter().fold(0.0, f64::max)
    }
    pub fn end_median(&self) -> f64 {
        quantile(&self.col(|s| s.end), 0.5)
    }
    pub fn trips_sleeve(&self) -> f64 {
        mean(self.paths.iter().map(|p| p.trips_sleeve))
    }
    pub fn trips_blend(&self) -> f64 {
        mean(self.paths.iter().map(|p| p.trips_blend))
    }
    /// The median path: each day's median equity over the paths.
    pub fn median_curve(&self) -> Vec<f64> {
        let n = self.paths[0].eq.len();
        (0..n)
            .map(|d| {
                let v: Vec<f64> = self.paths.iter().map(|p| p.eq[d]).collect();
                quantile(&v, 0.5)
            })
            .collect()
    }
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for x in v {
        s += x;
        n += 1.0;
    }
    if n > 0.0 {
        s / n
    } else {
        f64::NAN
    }
}

/// Median over paths of the CAGR lost to cost: `zero`'s CAGR minus `row`'s, path by path.
pub fn cost_drag(zero: &Row, row: &Row) -> f64 {
    let v: Vec<f64> = zero
        .stats
        .iter()
        .zip(&row.stats)
        .map(|(a, b)| a.cagr - b.cagr)
        .collect();
    quantile(&v, 0.5)
}

// ------------------------------------------------------------------ the run

fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|s| {
        for _ in 0..threads.max(1).min(n.max(1)) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let v = f(k);
                out.lock().unwrap()[k] = Some(v);
            });
        }
    });
    out.into_inner()
        .unwrap()
        .into_iter()
        .map(|x| x.expect("every job ran"))
        .collect()
}

/// The survivors the blends draw from (screen order, the first [`RULES_N`] without an option
/// overlay: see [`options_left_out`]) and every symbol they need.
pub fn universe() -> Result<(Vec<String>, Vec<String>), String> {
    let all: Vec<String> = bm_blend::templates::screen_survivors()
        .into_iter()
        .take(RULES_N)
        .collect();
    if all.len() < RULES_N {
        return Err(format!(
            "survivors.csv lists {} survivors, fewer than {RULES_N}",
            all.len()
        ));
    }
    let out = options_left_out(&all)?;
    let ids: Vec<String> = all.iter().filter(|i| !out.contains(i)).cloned().collect();
    if ids[..POOL_N] != all[..POOL_N] {
        return Err(format!(
            "an option rule is among the first {POOL_N} survivors: the Workhorse cannot be day-traded as is"
        ));
    }
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for id in &ids {
        let (info, _) = bm_backtest::strategy(id, &HashMap::new()).map_err(|e| e.to_string())?;
        for s in info.required_symbols.iter().chain(&info.optional_symbols) {
            if !need.contains(s) {
                need.push(s.clone());
            }
        }
    }
    Ok((ids, need))
}

/// The rules of `ids` with an option overlay. They are left out of every variant: the engine
/// prices options by calendar days, and on the minute calendar a minute is a calendar day, so a
/// "30-day" covered call would expire in about 21 minutes and collect a month's premium each
/// time (found on a one-path smoke run before the full run: 257 times its money in two years).
pub fn options_left_out(ids: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for id in ids {
        let (info, _) = bm_backtest::strategy(id, &HashMap::new()).map_err(|e| e.to_string())?;
        if info.synthetic_options || info.category == bm_backtest::StrategyCategory::Options {
            out.push(id.clone());
        }
    }
    Ok(out)
}

/// The world and minute market of seed `seed`.
pub fn path_market(seed: u64, need: &[String]) -> Result<(Market, Vec<f64>), String> {
    let c = chain(seed);
    let w = generate(&c.scenario, seed, need);
    let m = build_market(&w, WARMUP, DAYS, WARM_DAYS, MINUTES, seed)?;
    let irx = &w.bars["^IRX"];
    let rf: Vec<f64> = (0..DAYS)
        .map(|d| (irx[WARMUP + d - 1].close / 100.0).clamp(0.0, 0.25))
        .collect();
    Ok((m, rf))
}

/// Every blend of one path for the variants given, at every cost.
type PathRows = Vec<(String, &'static str, f64, BlendPath)>;

fn run_path(
    seed: u64,
    ids: &[String],
    need: &[String],
    variants: &[Variant],
    threads: usize,
) -> Result<(PathRows, Vec<f64>), String> {
    let (m, rf) = path_market(seed, need)?;
    let jobs: Vec<(Variant, usize, usize)> = variants
        .iter()
        .flat_map(|v| {
            (0..COSTS_BPS.len()).flat_map(move |c| (0..ids.len()).map(move |k| (*v, c, k)))
        })
        .collect();
    let res = parallel(jobs.len(), threads, |j| {
        let (v, c, k) = jobs[j];
        let cost = COSTS_BPS[c];
        match v {
            Variant::Daily => run_daily(&ids[k], &m, cost),
            _ => rule(&ids[k], v == Variant::Fast)
                .and_then(|s| run_minute(s, &m, cost, MAX_TRIPS))
                .map(|x| x.0),
        }
    });
    let mut sleeves: HashMap<(Variant, usize), Vec<Sleeve>> = HashMap::new();
    for (j, r) in res.into_iter().enumerate() {
        let (v, c, _) = jobs[j];
        sleeves.entry((v, c)).or_default().push(r?);
    }
    let mut out = Vec::new();
    for v in variants {
        for (c, cost_bps) in COSTS_BPS.iter().enumerate() {
            let s = &sleeves[&(*v, c)];
            let refs: Vec<&Sleeve> = s.iter().collect();
            let cost = cost_bps / 1e4;
            let daily = *v == Variant::Daily;
            out.push((
                "workhorse".to_string(),
                v.id(),
                *cost_bps,
                workhorse(&refs[..POOL_N], cost, daily),
            ));
            out.push((
                "aggressive".to_string(),
                v.id(),
                *cost_bps,
                aggressive(&refs, cost, daily),
            ));
        }
    }
    if variants.contains(&Variant::Daily) {
        for cost_bps in COSTS_BPS {
            let (held, day) = spy_refs(&m, cost_bps / 1e4);
            if cost_bps == 0.0 {
                out.push(("spy-held".into(), "daily", 0.0, held));
            }
            out.push(("spy-daytrade".into(), "daily", cost_bps, day));
        }
    }
    Ok((out, rf))
}

fn label_of(id: &str) -> &'static str {
    match id {
        "workhorse" => "Workhorse: survivor pool, top 30, equal weight",
        "aggressive" => "Aggressive: top 5 of 49 by trailing 20-day growth",
        "spy-held" => "SPY bought and held",
        "spy-daytrade" => "SPY day-traded (buy the open, sell the close)",
        _ => "?",
    }
}

/// The whole study: rows over every path, the faster variant's trigger value, and whether it
/// ran.
pub struct Study {
    pub rows: Vec<Row>,
    pub paths: usize,
    pub trigger: f64,
    pub fast: bool,
    pub secs: f64,
    pub seeds: u64,
}

impl Study {
    pub fn row(&self, id: &str, variant: &str, cost: f64) -> Option<&Row> {
        self.rows
            .iter()
            .find(|r| r.id == id && r.variant == variant && (r.cost_bps - cost).abs() < 1e-9)
    }
}

fn add_rows(rows: &mut Vec<Row>, per_path: Vec<PathRows>, rf: &[Vec<f64>]) {
    for (p, pr) in per_path.into_iter().enumerate() {
        for (id, v, c, bp) in pr {
            let st = path_stats(&bp.eq, &rf[p]);
            match rows
                .iter_mut()
                .find(|r| r.id == id && r.variant == v && (r.cost_bps - c).abs() < 1e-9)
            {
                Some(r) => {
                    r.paths.push(bp);
                    r.stats.push(st);
                }
                None => rows.push(Row {
                    label: label_of(&id).to_string(),
                    id,
                    variant: v,
                    cost_bps: c,
                    paths: vec![bp],
                    stats: vec![st],
                }),
            }
        }
    }
}

/// Run the study on `seeds` paths from [`INTRA_SEED`].
pub fn study(seeds: u64, threads: usize) -> Result<Study, String> {
    let clock = Instant::now();
    let (ids, need) = universe()?;
    let seed_list: Vec<u64> = (0..seeds).map(|k| INTRA_SEED + k).collect();
    let mut rf = Vec::new();
    let mut first = Vec::new();
    for (k, seed) in seed_list.iter().enumerate() {
        let t = Instant::now();
        let (pr, r) = run_path(
            *seed,
            &ids,
            &need,
            &[Variant::Daily, Variant::Minute],
            threads,
        )?;
        rf.push(r);
        first.push(pr);
        eprintln!(
            "intraday: path {}/{} (seed {seed}) in {:.0} s",
            k + 1,
            seeds,
            t.elapsed().as_secs_f64()
        );
    }
    let mut rows = Vec::new();
    add_rows(&mut rows, first, &rf);
    let trigger = rows
        .iter()
        .find(|r| r.id == "workhorse" && r.variant == "minute" && r.cost_bps == 0.0)
        .map_or(f64::NAN, Row::trips_sleeve);
    let fast = trigger < FAST_TRIGGER;
    if fast {
        eprintln!(
            "intraday: the Workhorse's sleeves make {trigger:.2} round trips a day (< {FAST_TRIGGER}): running the faster variant"
        );
        let mut second = Vec::new();
        for (k, seed) in seed_list.iter().enumerate() {
            let t = Instant::now();
            second.push(run_path(*seed, &ids, &need, &[Variant::Fast], threads)?.0);
            eprintln!(
                "intraday: fast path {}/{} in {:.0} s",
                k + 1,
                seeds,
                t.elapsed().as_secs_f64()
            );
        }
        add_rows(&mut rows, second, &rf);
    }
    Ok(Study {
        rows,
        paths: seeds as usize,
        trigger,
        fast,
        secs: clock.elapsed().as_secs_f64(),
        seeds,
    })
}

// ------------------------------------------------------------------ output

fn pct(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}%", 100.0 * x)
    } else {
        "n/a".into()
    }
}

fn f2(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn dollars(x: f64) -> String {
    if !x.is_finite() {
        return "n/a".into();
    }
    let k = (x / 1000.0).round() as i64;
    format!("${k}k")
}

const CSV_HEADER: &str = "id,label,variant,cost_bps,paths,cagr_median,cagr_p10,sharpe_median,worst_dd,trips_per_sleeve_day,trips_per_blend_day,cost_drag_cagr,growth_100k_median";

pub fn csv(st: &Study) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "# SYNTHETIC prices: generated minute bars from generated daily paths, not market data. bm-lab generate --intraday, {} paths (seeds {} to {}), {} days each.",
        st.paths,
        INTRA_SEED,
        INTRA_SEED + st.seeds - 1,
        DAYS
    );
    let _ = writeln!(s, "{CSV_HEADER}");
    for r in &st.rows {
        let drag = st
            .row(&r.id, r.variant, 0.0)
            .map_or(f64::NAN, |z| cost_drag(z, r));
        let _ = writeln!(
            s,
            "{},\"{}\",{},{},{},{:.4},{:.4},{:.4},{:.4},{:.3},{:.3},{:.4},{:.0}",
            r.id,
            r.label,
            r.variant,
            r.cost_bps,
            r.paths.len(),
            r.cagr_median(),
            r.cagr_p10(),
            r.sharpe_median(),
            r.worst_dd(),
            r.trips_sleeve(),
            r.trips_blend(),
            drag,
            r.end_median()
        );
    }
    s
}

fn table(st: &Study, id: &str, variant: &str, spy_end: f64) -> String {
    let mut s = String::from(
        "| cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / sleeve / day | round trips / day, whole blend | cost drag / yr | $100k after 2 years (median) | vs SPY held |\n|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for c in COSTS_BPS {
        let Some(r) = st.row(id, variant, c) else {
            continue;
        };
        let drag = st
            .row(id, variant, 0.0)
            .map_or(f64::NAN, |z| cost_drag(z, r));
        let _ = writeln!(
            s,
            "| {c} bps | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            pct(r.cagr_median()),
            pct(r.cagr_p10()),
            f2(r.sharpe_median()),
            pct(r.worst_dd()),
            f2(r.trips_sleeve()),
            f2(r.trips_blend()),
            pct(drag),
            dollars(r.end_median()),
            dollars(r.end_median() - spy_end).replace("$-", "-$"),
        );
    }
    s
}

pub fn markdown(st: &Study, command: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Day-trading the survivor blends (SYNTHETIC)\n");
    let _ = writeln!(
        s,
        "> **SYNTHETIC prices: generated minute bars built from generated daily paths, not market data.** Nothing here was measured on real prices; the Aggressive blend's 26.5% a year on real daily prices is a different test and is not comparable.\n"
    );
    let _ = writeln!(
        s,
        "Command: `{command}`. {} paths (seeds {} to {}), {} trading days each, {} one-minute bars a day; run time {:.0} minutes.\n",
        st.paths,
        INTRA_SEED,
        INTRA_SEED + st.seeds - 1,
        DAYS,
        MINUTES,
        st.secs / 60.0
    );
    let _ = writeln!(s, "## Question\n");
    let _ = writeln!(
        s,
        "If the survivor rules were day-traded (about 20 trades a day, flat every night), how would the Workhorse (equal money in the first {POOL_N} survivors) and the Aggressive (each day the {TOP_N} of the {RULES_N} survivors with the best trailing {RANK_DAYS}-day growth) do against SPY?\n"
    );
    let _ = writeln!(s, "## Setup (every setting fixed before the first run)\n");
    let _ = writeln!(
        s,
        "- Paths: chained-regime worlds (`generated_robust::chain`), seeds {INTRA_SEED} and up (no earlier run used them), the first {DAYS} trading days after each world's warm-up. **{} paths, cut from the planned {PLANNED_SEEDS}**: a one-path timing run took 48 s on 4 cores, so 30 would have taken about 24 minutes, over the 20-minute budget (`--intraday-seeds {PLANNED_SEEDS}` runs all of them).",
        st.paths
    );
    let _ = writeln!(
        s,
        "- Rules: the Workhorse holds the first {POOL_N} survivors of `survivors.csv`; the Aggressive picks from the first {RULES_N} less `gen_6318` (2x QQQ with a covered call), left out of every variant: the engine prices options by calendar days and on the minute calendar a minute is a day, so its \"30-day\" call expired in about 21 minutes and collected a month's premium each time (a one-path smoke run before the full run showed 257 times its money in two years; an artifact, not a result)."
    );
    let _ = writeln!(
        s,
        "- Minute bars: {:.0}% of each day's variance is the overnight gap (the open is redrawn given the close); the rest is a Brownian bridge from the open to the close under a U-shaped volatility profile (first and last minutes {:.1}x midday), so the last minute closes exactly on the daily close. Funds share minute shocks through their loadings on SPY and QQQ; the 2x and 3x funds are rebuilt from their index's minutes with the daily reset. `^VIX`, `^VIX3M` and the yields hold the prior close until the last minute (a path toward the day's close would leak it).",
        100.0 * GAP_SHARE,
        U_EDGE / U_MID
    );
    let _ = writeln!(
        s,
        "- Day trading: each minute is one bar to the backtest engine (`bm_backtest::run_strategy`), so every window, weekly check and 21-bar minimum hold counts minutes. Every position is sold at the last minute's open (flat at every close, never overnight); a sleeve makes at most {MAX_TRIPS} entries a day, later ones are ignored. Indicators keep their history across days."
    );
    let _ = writeln!(
        s,
        "- Costs: {} bps per side on traded notional (spread and slippage; commission 0). Minute sleeves are flat at every close, so the blends move cash between them for free; the daily references pay the cost on every dollar moved between sleeves.",
        COSTS_BPS.map(|c| c.to_string()).join(", ")
    );
    let _ = writeln!(
        s,
        "- Faster variant (pre-declared): every window parameter of a rule divided by {FAST_FACTOR}, run if the Workhorse's sleeves average fewer than {FAST_TRIGGER} round trips a day at 0 bps. They averaged {:.2}: {}.",
        st.trigger,
        if st.fast { "it ran" } else { "it did not run" }
    );
    let _ = writeln!(
        s,
        "- References on the same days: SPY bought at the first open and held; SPY bought at every open and sold at the close; and both blends on the daily bars the normal way (positions held overnight), with the same blend arithmetic.\n"
    );
    let spy = st.row("spy-held", "daily", 0.0);
    let spy_end = spy.map_or(f64::NAN, Row::end_median);
    let _ = writeln!(s, "## SPY on the same days\n");
    let _ = writeln!(
        s,
        "| reference | cost per side | CAGR median | CAGR p10 | Sharpe median | worst drawdown | round trips / day | $100k after 2 years (median) |\n|---|---|---|---|---|---|---|---|"
    );
    if let Some(r) = spy {
        let _ = writeln!(
            s,
            "| {} | one buy | {} | {} | {} | {} | 0 | {} |",
            r.label,
            pct(r.cagr_median()),
            pct(r.cagr_p10()),
            f2(r.sharpe_median()),
            pct(r.worst_dd()),
            dollars(r.end_median())
        );
    }
    for c in COSTS_BPS {
        if let Some(r) = st.row("spy-daytrade", "daily", c) {
            let _ = writeln!(
                s,
                "| {} | {c} bps | {} | {} | {} | {} | 1 | {} |",
                r.label,
                pct(r.cagr_median()),
                pct(r.cagr_p10()),
                f2(r.sharpe_median()),
                pct(r.worst_dd()),
                dollars(r.end_median())
            );
        }
    }
    let _ = writeln!(s);
    let mut variants = vec![Variant::Minute];
    if st.fast {
        variants.push(Variant::Fast);
    }
    variants.push(Variant::Daily);
    for id in ["workhorse", "aggressive"] {
        let _ = writeln!(s, "## {}\n", label_of(id));
        for v in &variants {
            let _ = writeln!(s, "**{}**\n", v.label());
            let _ = writeln!(s, "{}", table(st, id, v.id(), spy_end));
        }
    }
    let _ = writeln!(s, "## Growth of $100k over the 2 years (median path)\n");
    let _ = writeln!(
        s,
        "The median of each day's equity over the {} paths; the chart is `docs/lab/report/{CHART}`. SPY held ends at {}, SPY day-traded at {} (0 bps).\n",
        st.paths,
        dollars(spy.map_or(f64::NAN, |r| *r.median_curve().last().unwrap_or(&f64::NAN))),
        dollars(
            st.row("spy-daytrade", "daily", 0.0)
                .map_or(f64::NAN, |r| *r.median_curve().last().unwrap_or(&f64::NAN))
        )
    );
    let mut head = String::from("| blend | trading |");
    let mut rule = String::from("|---|---|");
    for c in COSTS_BPS {
        let _ = write!(head, " {c} bps |");
        rule.push_str("---|");
    }
    let _ = writeln!(s, "{head}\n{rule}");
    for id in ["workhorse", "aggressive"] {
        for v in &variants {
            let mut line = format!("| {} | {} |", id, v.label());
            for c in COSTS_BPS {
                let end = st
                    .row(id, v.id(), c)
                    .map_or(f64::NAN, |r| *r.median_curve().last().unwrap_or(&f64::NAN));
                let _ = write!(line, " {} |", dollars(end));
            }
            let _ = writeln!(s, "{line}");
        }
    }
    let _ = writeln!(s);
    let _ = writeln!(s, "## Caveats\n");
    let _ = writeln!(
        s,
        "- SYNTHETIC: the minute paths are a bridge between generated daily closes. They have no intraday momentum, mean reversion, news jumps or volume, so a rule that reads minute bars finds no edge that the generator did not put there; real minute bars could be better or worse."
    );
    let _ = writeln!(
        s,
        "- The rules were screened on daily bars; on minute bars their windows span minutes, and the vol-target sizing reads minute volatility annualised as if each minute were a day, so it sizes at full weight almost always (3x funds included)."
    );
    let _ = writeln!(
        s,
        "- Fills are at the next minute's open with no partial fills, no market impact and no borrow; costs are per side on notional. Drawdowns are measured on daily closes, not inside the day."
    );
    let _ = writeln!(
        s,
        "- The daily-bar references use the same {DAYS} days and the same blend arithmetic (daily rebalance, {RANK_DAYS}-day ranking), not the app's monthly template or the real-data blend's yearly folds."
    );
    s
}

// ------------------------------------------------------------------ chart

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn nice_step(raw: f64) -> f64 {
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    p * if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    }
}

/// Median growth of $100k: one panel per blend and day-traded variant, each cost a line,
/// against SPY held and day-traded and the blend on daily bars. Transparent background,
/// mid-tone colours (`report_charts`), deterministic.
pub fn chart(st: &Study) -> String {
    let mut variants = vec![Variant::Minute];
    if st.fast {
        variants.push(Variant::Fast);
    }
    let panels: Vec<(&str, Variant)> = variants
        .iter()
        .flat_map(|v| ["workhorse", "aggressive"].map(|id| (id, *v)))
        .collect();
    let curve = |id: &str, v: &str, c: f64| st.row(id, v, c).map(Row::median_curve);
    let spy_held = curve("spy-held", "daily", 0.0).unwrap_or_default();
    let spy_day = curve("spy-daytrade", "daily", 0.0).unwrap_or_default();
    let mut all: Vec<f64> = spy_held.iter().chain(&spy_day).copied().collect();
    for (id, v) in &panels {
        for c in COSTS_BPS {
            all.extend(curve(id, v.id(), c).unwrap_or_default());
        }
        all.extend(curve(id, "daily", 0.0).unwrap_or_default());
    }
    let lo = all.iter().copied().fold(f64::MAX, f64::min);
    let hi = all.iter().copied().fold(f64::MIN, f64::max);
    let step = nice_step((hi - lo) / 5.0);
    let (y0, y1) = ((lo / step).floor() * step, (hi / step).ceil() * step);

    let (pw, ph, left, gap) = (440.0, 230.0, 70.0, 40.0);
    let cols = 2.0;
    let rows = (panels.len() as f64 / cols).ceil();
    let top = 118.0;
    let w = left + cols * (pw + gap) + 10.0;
    let h = top + rows * (ph + 60.0) + 30.0;
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="monospace" font-size="11" fill="{TEXT}">"#
    );
    let title = "Day-trading the survivor blends: median growth of $100k over 2 years";
    let _ = writeln!(s, "<title>{}</title>", esc(title));
    let text = |s: &mut String, x: f64, y: f64, anchor: &str, size: f64, bold: bool, t: &str| {
        let _ = writeln!(
            s,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" font-size="{size}"{}>{}</text>"#,
            if bold { r#" font-weight="bold""# } else { "" },
            esc(t)
        );
    };
    text(&mut s, 16.0, 22.0, "start", 15.0, true, title);
    text(
        &mut s,
        16.0,
        40.0,
        "start",
        11.0,
        true,
        "SYNTHETIC minute bars from generated daily paths, not market data",
    );
    text(
        &mut s,
        16.0,
        55.0,
        "start",
        11.0,
        false,
        &format!(
            "{} paths x {DAYS} days, flat every close, at most {MAX_TRIPS} entries per sleeve per day; median of each day's equity over the paths",
            st.paths
        ),
    );
    // Legend.
    let styles: [(f64, &str, f64); 4] = [
        (2.2, "", 1.0),
        (1.6, "", 0.75),
        (1.6, "6 3", 0.75),
        (1.6, "2 3", 0.6),
    ];
    let mut x = 16.0;
    let ly = 78.0;
    for (k, c) in COSTS_BPS.iter().enumerate() {
        let (wd, dash, op) = styles[k];
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            s,
            r#"<line x1="{x:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{BLUE}" stroke-width="{wd}" stroke-opacity="{op}"{d}/>"#,
            ly - 4.0,
            x + 18.0,
            ly - 4.0
        );
        let l = format!("{c} bps per side");
        text(&mut s, x + 23.0, ly, "start", 11.0, false, &l);
        x += 23.0 + l.len() as f64 * 6.6 + 14.0;
    }
    let refs: [(&str, &str, &str); 3] = [
        (TEXT, "", "SPY held"),
        (TEXT, "5 3", "SPY day-traded, 0 bps"),
        (AQUA, "", "same blend on daily bars, 0 bps"),
    ];
    let mut x = 16.0;
    let ly2 = 96.0;
    for (color, dash, l) in refs {
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            s,
            r#"<line x1="{x:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{color}" stroke-width="1.6"{d}/>"#,
            ly2 - 4.0,
            x + 18.0,
            ly2 - 4.0
        );
        text(&mut s, x + 23.0, ly2, "start", 11.0, false, l);
        x += 23.0 + l.len() as f64 * 6.6 + 14.0;
    }
    let poly = |s: &mut String,
                v: &[f64],
                ox: f64,
                oy: f64,
                color: &str,
                wd: f64,
                dash: &str,
                op: f64| {
        if v.len() < 2 {
            return;
        }
        let n = (v.len() - 1) as f64;
        let pts: Vec<String> = v
            .iter()
            .enumerate()
            .map(|(i, y)| {
                format!(
                    "{:.1},{:.1}",
                    ox + pw * i as f64 / n,
                    oy + ph - ph * (y - y0) / (y1 - y0)
                )
            })
            .collect();
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            s,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="{wd}" stroke-opacity="{op}"{d}/>"#,
            pts.join(" ")
        );
    };
    for (p, (id, v)) in panels.iter().enumerate() {
        let ox = left + (p % 2) as f64 * (pw + gap);
        let oy = top + (p / 2) as f64 * (ph + 60.0) + 18.0;
        let color = if *id == "workhorse" { BLUE } else { ORANGE };
        let name = if *id == "workhorse" {
            "Workhorse (top 30, equal weight)"
        } else {
            "Aggressive (top 5 by trailing 20-day growth)"
        };
        let sub = if *v == Variant::Fast {
            ", windows / 5"
        } else {
            ""
        };
        text(
            &mut s,
            ox,
            oy - 8.0,
            "start",
            12.0,
            true,
            &format!("{name}, day-traded{sub}"),
        );
        let mut y = y0;
        while y <= y1 + 1e-9 {
            let py = oy + ph - ph * (y - y0) / (y1 - y0);
            let _ = writeln!(
                s,
                r#"<line x1="{ox:.1}" y1="{py:.1}" x2="{:.1}" y2="{py:.1}" stroke="{TEXT}" stroke-opacity="0.25" stroke-width="1"/>"#,
                ox + pw
            );
            text(
                &mut s,
                ox - 6.0,
                py + 4.0,
                "end",
                10.0,
                false,
                &format!("${:.0}k", y / 1000.0),
            );
            y += step;
        }
        for (m, lab) in [
            (0, "0"),
            (126, "6 mo"),
            (252, "1 yr"),
            (378, "18 mo"),
            (504, "2 yr"),
        ] {
            let px = ox + pw * m as f64 / DAYS as f64;
            text(&mut s, px, oy + ph + 14.0, "middle", 10.0, false, lab);
        }
        poly(&mut s, &spy_held, ox, oy, TEXT, 1.6, "", 1.0);
        poly(&mut s, &spy_day, ox, oy, TEXT, 1.6, "5 3", 1.0);
        if let Some(c) = curve(id, "daily", 0.0) {
            poly(&mut s, &c, ox, oy, AQUA, 1.6, "", 1.0);
        }
        for (k, c) in COSTS_BPS.iter().enumerate() {
            let (wd, dash, op) = styles[k];
            if let Some(cv) = curve(id, v.id(), *c) {
                poly(&mut s, &cv, ox, oy, color, wd, dash, op);
            }
        }
    }
    text(
        &mut s,
        16.0,
        h - 10.0,
        "start",
        10.0,
        false,
        "source: docs/lab/generated/intraday.csv (bm-lab generate --intraday)",
    );
    s.push_str("</svg>\n");
    s
}

// ------------------------------------------------------------------ entry point

pub fn main(
    out: &Path,
    chart_path: &Path,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    if seeds == 0 || seeds > PLANNED_SEEDS {
        return Err(format!(
            "--intraday runs 1 to {PLANNED_SEEDS} of its fixed seeds (got {seeds})"
        ));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let st = study(seeds, threads)?;
    write(&out.join(CSV_FILE), &csv(&st))?;
    write(&out.join(MD_FILE), &markdown(&st, command))?;
    if let Some(dir) = chart_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart_path, &chart(&st))?;
    eprintln!(
        "intraday: wrote {}, {} and {} in {:.0} s",
        out.join(CSV_FILE).display(),
        out.join(MD_FILE).display(),
        chart_path.display(),
        st.secs
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small world and market: the first chained world, a few days of `minutes` bars.
    fn small(days: usize, minutes: usize) -> Market {
        let (_, need) = universe().unwrap();
        let c = chain(INTRA_SEED);
        let w = generate(&c.scenario, INTRA_SEED, &need);
        build_market(&w, WARMUP, days, WARM_DAYS, minutes, INTRA_SEED).unwrap()
    }

    #[test]
    fn minute_bars_reproduce_the_daily_open_and_close() {
        let (_, need) = universe().unwrap();
        let c = chain(INTRA_SEED);
        let w = generate(&c.scenario, INTRA_SEED, &need);
        let m = build_market(&w, WARMUP, 4, WARM_DAYS, 60, INTRA_SEED).unwrap();
        for sym in ["SPY", "QQQ", "TQQQ", "UPRO", "QLD", "IEF", "HYG", "^VIX"] {
            let (mins, day) = (&m.minute[sym], &m.daily[sym]);
            assert_eq!(mins.len(), (4 + WARM_DAYS) * 60, "{sym}");
            for j in 0..4 + WARM_DAYS {
                let g = WARMUP - WARM_DAYS + j;
                let b = &mins[j * 60..(j + 1) * 60];
                // The close is the world's, bit for bit; the open is the rebuilt daily open.
                assert_eq!(b[59].close, w.bars[sym][g].close, "{sym} close day {j}");
                assert_eq!(day[g].close, w.bars[sym][g].close, "{sym}");
                if !sym.starts_with('^') {
                    assert_eq!(b[0].open, day[g].open, "{sym} open day {j}");
                    let hi = b.iter().map(|x| x.high).fold(f64::MIN, f64::max);
                    let lo = b.iter().map(|x| x.low).fold(f64::MAX, f64::min);
                    assert_eq!(day[g].high, hi, "{sym}");
                    assert_eq!(day[g].low, lo, "{sym}");
                }
                for (k, x) in b.iter().enumerate() {
                    assert!(x.high >= x.open.max(x.close) && x.low <= x.open.min(x.close));
                    assert!(x.low > 0.0, "{sym}");
                    if k > 0 {
                        assert_eq!(x.open, b[k - 1].close, "{sym} minute {k}");
                    }
                }
            }
        }
        // Deterministic from the seed.
        let m2 = build_market(&w, WARMUP, 4, WARM_DAYS, 60, INTRA_SEED).unwrap();
        assert_eq!(m.minute["SPY"][77].close, m2.minute["SPY"][77].close);
        let m3 = build_market(&w, WARMUP, 4, WARM_DAYS, 60, INTRA_SEED + 1).unwrap();
        assert_ne!(m.minute["SPY"][77].close, m3.minute["SPY"][77].close);
        // The 3x fund moves with its index inside the day.
        let (q, t) = (&m.minute["QQQ"], &m.minute["TQQQ"]);
        let rq = q[150].close / q[149].close - 1.0;
        let rt = t[150].close / t[149].close - 1.0;
        assert!(rq.abs() < 1e-12 || (rt / rq - 3.0).abs() < 0.2, "{rq} {rt}");
    }

    #[test]
    fn profile_is_u_shaped_and_sums_to_one() {
        let p = profile(MINUTES);
        assert!((p.iter().map(|x| x * x).sum::<f64>() - 1.0).abs() < 1e-12);
        assert!(p[0] > 3.0 * p[MINUTES / 2] && p[MINUTES - 1] > 3.0 * p[MINUTES / 2]);
    }

    /// Wants full weight in the first symbol on every bar.
    struct AlwaysIn;
    /// Alternates full weight and flat every bar (about half as many entries as bars).
    struct Flipper(bool);

    fn info() -> StrategyInfo {
        let (info, _) = bm_backtest::strategy("buy_hold", &HashMap::new()).unwrap();
        StrategyInfo {
            required_symbols: vec!["SPY".into()],
            ..info
        }
    }

    impl Strategy for AlwaysIn {
        fn info(&self) -> StrategyInfo {
            info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            ctx.set_weight("SPY", 1.0);
        }
    }

    impl Strategy for Flipper {
        fn info(&self) -> StrategyInfo {
            info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            self.0 = !self.0;
            ctx.set_weight("SPY", if self.0 { 1.0 } else { 0.0 });
        }
    }

    /// Minute index of every long trade's entry and exit.
    fn trades(strat: Box<dyn Strategy>, m: &Market, cost: f64) -> Vec<(usize, usize)> {
        let info = strat.info();
        let mut dt = DayTrader::new(strat, m.minutes, MAX_TRIPS);
        let req = BacktestRequest {
            strategy: info.id.clone(),
            start: Some(m.mt[m.start()]),
            commission_bps: 0.0,
            slippage_bps: cost,
            ..BacktestRequest::default()
        };
        let res =
            bm_backtest::run_strategy(&req, &mut dt, &info.required_symbols, &m.minute).unwrap();
        let index: HashMap<i64, usize> = m.mt.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        res.trades
            .iter()
            .filter(|t| t.label == "long")
            .map(|t| {
                assert!(!t.open, "a position was still open at the end");
                (index[&t.entry_t], index[&t.exit_t])
            })
            .collect()
    }

    #[test]
    fn positions_are_flat_at_every_close() {
        let m = small(5, 40);
        for strat in [
            Box::new(AlwaysIn) as Box<dyn Strategy>,
            Box::new(Flipper(false)),
            rule("gen_4957", false).unwrap(),
            rule("gen_5157", true).unwrap(),
        ] {
            for (a, b) in trades(strat, &m, 1.0) {
                assert_eq!(a / 40, b / 40, "held overnight: minutes {a} to {b}");
                assert!(b % 40 <= 39 && a % 40 < 39);
            }
        }
        // Always in: one round trip a day, in at the open, out at the last minute's open.
        let t = trades(Box::new(AlwaysIn), &m, 0.0);
        assert_eq!(t.len(), 5);
        for (a, b) in t {
            assert_eq!(a % 40, 0);
            assert_eq!(b % 40, 39);
        }
    }

    #[test]
    fn the_trade_cap_holds() {
        let m = small(3, 120);
        let t = trades(Box::new(Flipper(false)), &m, 0.0);
        let mut per_day = [0; 3 + WARM_DAYS];
        for (a, _) in &t {
            per_day[a / 120] += 1;
        }
        // Without the cap the flipper would enter about 60 times a day.
        assert_eq!(&per_day[WARM_DAYS..], &[MAX_TRIPS; 3]);
        let (s, dt) = run_minute(Box::new(Flipper(false)), &m, 0.0, MAX_TRIPS).unwrap();
        assert_eq!(s.trips, vec![MAX_TRIPS as u32; 3]);
        assert!(dt.blocked > 0);
        let (s, _) = run_minute(Box::new(Flipper(false)), &m, 0.0, 1000).unwrap();
        assert!(s.trips.iter().all(|x| *x > 50));
    }

    #[test]
    fn cost_drag_grows_with_the_cost() {
        let m = small(6, 60);
        let rf = vec![0.02; 6];
        let mut rows: Vec<Row> = Vec::new();
        for c in COSTS_BPS {
            let a = run_minute(Box::new(Flipper(false)), &m, c, MAX_TRIPS)
                .unwrap()
                .0;
            let b = run_minute(rule("gen_4957", true).unwrap(), &m, c, MAX_TRIPS)
                .unwrap()
                .0;
            let bp = workhorse(&[&a, &b], 0.0, false);
            rows.push(Row {
                id: "t".into(),
                label: String::new(),
                variant: "minute",
                cost_bps: c,
                stats: vec![path_stats(&bp.eq, &rf)],
                paths: vec![bp],
            });
        }
        let drag: Vec<f64> = rows.iter().map(|r| cost_drag(&rows[0], r)).collect();
        assert_eq!(drag[0], 0.0);
        assert!(drag.windows(2).all(|x| x[1] > x[0]), "{drag:?}");
        let (_, d0) = spy_refs(&m, 0.0);
        let (_, d2) = spy_refs(&m, 2e-4);
        assert!(d2.eq.last() < d0.eq.last());
    }

    #[test]
    fn blends_follow_their_rules() {
        let s = |r: f64, t: u32| Sleeve {
            ret: vec![r; 30],
            trips: vec![t; 30],
        };
        let v: Vec<Sleeve> = (0..8).map(|k| s(0.001 * k as f64, k)).collect();
        let refs: Vec<&Sleeve> = v.iter().collect();
        assert_eq!(picks(&refs, 0, 5, 20), vec![0, 1, 2, 3, 4]);
        assert_eq!(picks(&refs, 3, 5, 20), vec![3, 4, 5, 6, 7]);
        let a = aggressive(&refs, 0.0, false);
        // Day 0 holds sleeves 0 to 4 (10 trips), every later day 3 to 7 (25 trips).
        assert!((a.trips_sleeve - (10.0 + 29.0 * 25.0) / 150.0).abs() < 1e-12);
        let w = workhorse(&refs, 0.0, false);
        assert!((w.trips_blend - 28.0).abs() < 1e-12);
        assert!(*a.eq.last().unwrap() > *w.eq.last().unwrap());
    }

    #[test]
    fn seeds_do_not_overlap() {
        use crate::generated::{FULL_SEEDS, SCREEN_SEEDS};
        // (first, count) of every earlier seed range of the synthetic studies.
        let earlier: [(u64, u64); 11] = [
            (1, FULL_SEEDS.max(SCREEN_SEEDS).max(10)),
            (
                crate::stress_unseen::UNSEEN_SEED,
                crate::stress_unseen::UNSEEN_SEEDS.max(FULL_SEEDS),
            ),
            (
                crate::generated_robust::CHAIN_SEED,
                crate::generated_robust::CHAIN_SEEDS,
            ),
            (crate::generated_wf::WF_SEED, crate::generated_wf::WF_SEEDS),
            (
                crate::generated_costs::COST_SEED,
                crate::generated_costs::COST_SEEDS,
            ),
            (
                crate::generated_holdout::HOLDOUT_SEED,
                crate::generated_holdout::HOLDOUT_SEEDS,
            ),
            (
                crate::generated_holdout::NEW_SEED,
                crate::generated_holdout::HOLDOUT_SEEDS,
            ),
            (
                crate::holdout_fresh::FRESH_SEED,
                crate::holdout_fresh::FRESH_SEEDS,
            ),
            (
                crate::holdout_fresh::FRESH_NEW_SEED,
                crate::holdout_fresh::FRESH_SEEDS,
            ),
            (
                crate::wf_fresh::WF_FRESH_SEED,
                crate::wf_fresh::WF_FRESH_SEEDS,
            ),
            // The default `--seeds` of the screen and `bm-lab stress`.
            (1, 100),
        ];
        let mine = INTRA_SEED..INTRA_SEED + PLANNED_SEEDS;
        const { assert!(INTRA_SEEDS <= PLANNED_SEEDS) };
        for (a, n) in earlier {
            assert!(
                a + n <= mine.start || a >= mine.end,
                "seeds {a}..{} overlap {mine:?}",
                a + n
            );
            // Leave a wide gap, as the earlier ranges do.
            assert!(a + n + 1000 <= mine.start, "seeds {a}..{} too close", a + n);
        }
    }

    #[test]
    fn markdown_and_chart_carry_the_synthetic_label() {
        let bp = |x: f64| BlendPath {
            eq: vec![START_CASH, START_CASH * x],
            trips_sleeve: 1.0,
            trips_blend: 1.0,
        };
        let mut rows = Vec::new();
        for id in ["workhorse", "aggressive", "spy-held", "spy-daytrade"] {
            for v in ["minute", "daily"] {
                for c in COSTS_BPS {
                    let p = bp(1.1 - c / 100.0);
                    rows.push(Row {
                        id: id.into(),
                        label: label_of(id).into(),
                        variant: v,
                        cost_bps: c,
                        stats: vec![path_stats(&p.eq, &[0.0])],
                        paths: vec![p],
                    });
                }
            }
        }
        let st = Study {
            rows,
            paths: 1,
            trigger: 3.0,
            fast: false,
            secs: 1.0,
            seeds: 1,
        };
        let md = markdown(&st, "bm-lab generate --intraday");
        assert!(md.contains("**SYNTHETIC prices"));
        let svg = chart(&st);
        assert!(svg.contains("SYNTHETIC"));
        assert!(!svg.contains("background"));
        assert_eq!(svg, chart(&st));
        assert!(csv(&st).starts_with("# SYNTHETIC"));
    }
}
