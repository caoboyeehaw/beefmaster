//! `bm-lab target`: search for strategies that average more than a target gain per day over
//! the most recent months, then check the pick on data the search never saw.
//!
//! Periods (bars of the SPY calendar, newest last):
//! * **window**: the last `--window` bars (default 126, about 6 months), split into
//!   **search** (first `window - holdout` bars) and **holdout** (last `--holdout` bars).
//! * **prior**: the `--window` bars before the window (out-of-period check).
//! * **walk-forward**: inside the window, pick on 63 bars, trade the next 21, roll by 21.
//!
//! Every config runs once, continuously, from the prior period's first bar to the last bar
//! (signals at the close, fills at the next open, costs on), and its daily returns are sliced
//! into the periods. Selection only ever looks at search (or walk-forward in-sample) days.
//! The "movers" basket is picked by volatility and dollar volume on bars before the prior
//! period, so no evaluated day leaks into it. Results: `target-5pct.md`, `target_configs.csv`,
//! `target_wf.csv`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::{run, BacktestRequest};
use bm_core::Bar;
use bm_data::Yahoo;

use crate::cli::{adv, cache_dir, fetch, write};
use crate::report::ymd;
use crate::stats::{rf_series, stats};
use crate::universe::{
    basket_costs, costs, BIOTECH, COMMISSION_BPS, HIGHRISK, HIGHVOL_POOL, LEVERED_INDEX,
    LEVERED_PAIRS, LEVERED_SINGLE, MOVERS_N, OPTION_COMMISSION,
};

const USAGE: &str = "usage: bm-lab target [--window 126] [--holdout 42] [--target-daily 0.05] \
[--out docs/lab] [--threads N]";
const WF_IS: usize = 63;
const WF_OOS: usize = 21;
/// Bars of history a mover needs before the prior period starts (warm-up for the signals).
const WARMUP_BARS: usize = 120;
/// Minimum 60-day average dollar volume for a mover.
const MOVER_MIN_ADV: f64 = 1e8;

struct Opts {
    window: usize,
    holdout: usize,
    target: f64,
    out: PathBuf,
    threads: usize,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        window: 126,
        holdout: 42,
        target: 0.05,
        out: PathBuf::from("docs/lab"),
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--window" => o.window = val()?.parse().map_err(|_| "bad --window")?,
            "--holdout" => o.holdout = val()?.parse().map_err(|_| "bad --holdout")?,
            "--target-daily" => o.target = val()?.parse().map_err(|_| "bad --target-daily")?,
            "--out" => o.out = PathBuf::from(val()?),
            "--threads" => o.threads = val()?.parse().map_err(|_| "bad --threads")?,
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    if o.window < WF_IS + WF_OOS || o.holdout == 0 || o.holdout >= o.window {
        return Err("need --window >= 84 and 0 < --holdout < --window".into());
    }
    Ok(o)
}

// ------------------------------------------------------------------ statistics

/// What the target is judged on, for one period.
#[derive(Debug, Clone, Copy, Default)]
pub struct Seg {
    pub days: usize,
    /// Arithmetic mean daily return.
    pub arith: f64,
    /// Geometric (compounded) mean daily return.
    pub geo: f64,
    pub total: f64,
    /// Annualised, excess over the cash yield.
    pub sharpe: f64,
    pub max_dd: f64,
    /// Share of days that beat cash (a flat day earning interest does not count as up).
    pub pos: f64,
    pub trades: usize,
}

pub fn seg(r: &[f64], rf: &[f64], trades: usize) -> Seg {
    if r.is_empty() {
        return Seg::default();
    }
    let n = r.len() as f64;
    let s = stats(r, rf, n * 365.25 / 252.0);
    let growth = (1.0 + s.total).max(0.0);
    Seg {
        days: r.len(),
        arith: r.iter().sum::<f64>() / n,
        geo: growth.powf(1.0 / n) - 1.0,
        total: s.total,
        sharpe: s.sharpe,
        max_dd: s.max_dd,
        pos: r
            .iter()
            .zip(rf)
            .filter(|(x, f)| **x > **f / 252.0 + 1e-7)
            .count() as f64
            / n,
        trades,
    }
}

/// Standard normal CDF (Abramowitz & Stegun 7.1.26, error < 1.5e-7).
pub fn norm_cdf(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-z * z).exp();
    if x >= 0.0 {
        0.5 * (1.0 + y)
    } else {
        0.5 * (1.0 - y)
    }
}

/// Inverse standard normal CDF (Acklam's rational approximation, relative error < 1.2e-9).
pub fn norm_inv(p: f64) -> f64 {
    let p = p.clamp(1e-300, 1.0 - 1e-16);
    let a = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    let b = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    let c = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    let d = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    let lo = 0.02425;
    if p < lo {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= 1.0 - lo {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        -norm_inv(1.0 - p)
    }
}

/// Mean, sample stdev, skewness and (non-excess) kurtosis.
fn moments(r: &[f64]) -> (f64, f64, f64, f64) {
    let n = r.len() as f64;
    if n < 3.0 {
        return (0.0, 0.0, 0.0, 3.0);
    }
    let m = r.iter().sum::<f64>() / n;
    let var = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let sd = var.sqrt();
    if sd < 1e-12 {
        return (m, 0.0, 0.0, 3.0);
    }
    let skew = r.iter().map(|x| ((x - m) / sd).powi(3)).sum::<f64>() / n;
    let kurt = r.iter().map(|x| ((x - m) / sd).powi(4)).sum::<f64>() / n;
    (m, sd * (n / (n - 1.0)).sqrt(), skew, kurt)
}

/// Deflated Sharpe ratio (Bailey & Lopez de Prado 2014): probability that the true Sharpe of
/// the best of `trials` configs is above zero, given the spread of Sharpes across them.
/// Returns (DSR, expected max per-day Sharpe under the null).
pub fn deflated_sharpe(r: &[f64], trial_sr_var: f64, trials: usize) -> (f64, f64) {
    let (m, sd, skew, kurt) = moments(r);
    if sd <= 0.0 || trials < 2 {
        return (f64::NAN, 0.0);
    }
    let sr = m / sd;
    let g = std::f64::consts::EULER_GAMMA;
    let n = trials as f64;
    let sr0 = trial_sr_var.max(0.0).sqrt()
        * ((1.0 - g) * norm_inv(1.0 - 1.0 / n)
            + g * norm_inv(1.0 - 1.0 / (n * std::f64::consts::E)));
    let t = r.len() as f64;
    let den = (1.0 - skew * sr + (kurt - 1.0) / 4.0 * sr * sr)
        .max(1e-12)
        .sqrt();
    (norm_cdf((sr - sr0) * (t - 1.0).sqrt() / den), sr0)
}

/// Per-day Sharpe of excess returns; 0 for a flat (cash-like) series instead of noise / noise.
pub fn daily_sr(ex: &[f64]) -> f64 {
    let (m, sd, _, _) = moments(ex);
    if sd > 1e-7 {
        m / sd
    } else {
        0.0
    }
}

/// One-sided p-value of "mean daily return > target" (t-test on the daily returns).
pub fn p_above(r: &[f64], target: f64) -> f64 {
    let (m, sd, _, _) = moments(r);
    if sd <= 0.0 {
        return if m > target { 0.0 } else { 1.0 };
    }
    1.0 - norm_cdf((m - target) / (sd / (r.len() as f64).sqrt()))
}

// ------------------------------------------------------------------ configs

type Grid = Vec<(&'static str, Vec<f64>)>;

fn grids() -> Vec<(&'static str, Grid)> {
    vec![
        (
            "daily_momentum",
            vec![
                ("lookback", vec![1.0, 2.0, 3.0, 5.0, 10.0, 20.0]),
                ("top_k", vec![1.0, 2.0, 3.0]),
                ("min_ret", vec![0.0, 0.03]),
                ("sma", vec![0.0, 20.0]),
                ("hold", vec![1.0, 5.0]),
            ],
        ),
        (
            "daily_reversal",
            vec![
                ("lookback", vec![1.0, 2.0, 3.0, 5.0]),
                ("top_k", vec![1.0, 3.0]),
                ("min_drop", vec![0.03, 0.07, 0.12, 0.2]),
                ("hold", vec![1.0, 2.0, 5.0]),
                ("sma", vec![0.0, 50.0]),
            ],
        ),
        (
            "breakout_runner",
            vec![
                ("window", vec![5.0, 10.0, 20.0, 55.0]),
                ("min_ret", vec![0.0, 0.03, 0.06]),
                ("exit_window", vec![3.0, 5.0, 10.0]),
                ("max_hold", vec![5.0, 20.0]),
                ("top_k", vec![1.0, 3.0]),
            ],
        ),
        (
            "gap_go",
            vec![
                ("direction", vec![1.0, -1.0]),
                ("min_gap", vec![0.01, 0.03, 0.06, 0.1]),
                ("hold", vec![1.0, 2.0, 5.0]),
                ("top_k", vec![1.0, 3.0]),
            ],
        ),
        (
            "levered_trend",
            vec![
                ("sma", vec![5.0, 10.0, 20.0, 50.0, 100.0]),
                ("lookback", vec![1.0, 5.0, 20.0]),
                ("target_vol", vec![0.3, 0.6, 1.0, 5.0]),
            ],
        ),
        (
            "momentum_calls",
            vec![
                ("lookback", vec![1.0, 5.0, 20.0]),
                ("sma", vec![0.0, 20.0]),
                ("delta", vec![0.5, 0.3, 0.15]),
                ("dte", vec![7.0, 14.0, 30.0]),
                ("risk_pct", vec![0.1, 0.3, 1.0]),
                ("profit_take", vec![0.5, 1.0, 3.0]),
                ("stop", vec![0.5, 1.0]),
                ("hold", vec![3.0, 10.0]),
            ],
        ),
        (
            "breakdown_puts",
            vec![
                ("lookback", vec![5.0, 20.0]),
                ("delta", vec![0.5, 0.3]),
                ("dte", vec![7.0, 30.0]),
                ("risk_pct", vec![0.1, 0.3, 1.0]),
                ("profit_take", vec![1.0, 3.0]),
                ("stop", vec![0.5, 1.0]),
                ("hold", vec![3.0, 10.0]),
            ],
        ),
        (
            "long_straddle",
            vec![
                ("dte", vec![14.0, 30.0]),
                ("risk_pct", vec![0.05, 0.2]),
                ("profit_take", vec![0.5, 1.0, 3.0]),
                ("stop_mult", vec![0.5, 1.0]),
            ],
        ),
        (
            "rsi2",
            vec![
                ("rsi_entry", vec![5.0, 10.0, 20.0]),
                ("trend", vec![50.0, 100.0]),
                ("exit_sma", vec![3.0, 5.0]),
            ],
        ),
    ]
}

/// Existing catalog strategies run on each symbol of the `all` basket on its own.
const PER_SYMBOL: [&str; 2] = ["long_straddle", "rsi2"];

fn expand(g: &Grid) -> Vec<BTreeMap<String, f64>> {
    let mut out = vec![BTreeMap::new()];
    for (k, vals) in g {
        out = out
            .into_iter()
            .flat_map(|c| {
                vals.iter().map(move |v| {
                    let mut c = c.clone();
                    c.insert((*k).to_string(), *v);
                    c
                })
            })
            .collect();
    }
    out
}

fn cfg_text(c: &BTreeMap<String, f64>) -> String {
    c.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(";")
}

#[derive(Clone)]
struct Job {
    family: String,
    basket: String,
    symbols: Vec<String>,
    cfg: BTreeMap<String, f64>,
}

/// One config's daily returns on the global calendar plus its trade entry times.
struct Res {
    job: Job,
    r: Vec<f64>,
    entries: Vec<i64>,
}

fn run_job(job: &Job, all: &HashMap<String, Vec<Bar>>, cal: &[i64]) -> Result<Res, String> {
    let c = basket_costs(&job.symbols);
    let (r, entries) = if job.family == "buy_hold" {
        // Bought at the first window close, no further trades: the hindsight reference.
        let bars = &all[&job.symbols[0]];
        let px: HashMap<i64, f64> = bars.iter().map(|b| (b.t, b.adj_close)).collect();
        let mut r = vec![0.0; cal.len()];
        for k in 1..cal.len() {
            if let (Some(a), Some(b)) = (px.get(&cal[k - 1]), px.get(&cal[k])) {
                r[k] = b / a - 1.0;
            }
        }
        (r, vec![cal[0]])
    } else {
        let req = BacktestRequest {
            strategy: job.family.clone(),
            symbols: job.symbols.clone(),
            params: job.cfg.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            start: Some(cal[0]),
            commission_bps: COMMISSION_BPS,
            slippage_bps: c.slippage_bps,
            option_commission: OPTION_COMMISSION,
            option_half_spread_pct: c.option_half_spread_pct,
            benchmark: Some("SPY".into()),
            ..BacktestRequest::default()
        };
        let res = run(&req, all).map_err(|e| e.to_string())?;
        let ret: HashMap<i64, f64> = res
            .t
            .iter()
            .skip(1)
            .zip(res.equity.windows(2))
            // A ruined account (equity at or below zero) stays at -100%: no ratio of dust.
            .map(|(t, w)| {
                let r = if w[0] > 0.0 {
                    w[1].max(0.0) / w[0] - 1.0
                } else {
                    0.0
                };
                (*t, r)
            })
            .collect();
        let r = cal
            .iter()
            .map(|t| ret.get(t).copied().unwrap_or(0.0))
            .collect();
        (r, res.trades.iter().map(|t| t.entry_t).collect())
    };
    Ok(Res {
        job: job.clone(),
        r,
        entries,
    })
}

// ------------------------------------------------------------------ periods

#[derive(Clone, Copy)]
struct Span {
    name: &'static str,
    a: usize,
    /// Exclusive.
    b: usize,
}

struct Periods {
    prior: Span,
    search: Span,
    holdout: Span,
    window: Span,
    /// (in-sample, out-of-sample) walk-forward folds inside the window.
    folds: Vec<(Span, Span)>,
}

fn periods(n: usize, window: usize, holdout: usize) -> Periods {
    let w0 = n - window;
    let mut folds = Vec::new();
    let mut a = w0;
    while a + WF_IS + WF_OOS <= n {
        folds.push((
            Span {
                name: "wf_is",
                a,
                b: a + WF_IS,
            },
            Span {
                name: "wf_oos",
                a: a + WF_IS,
                b: a + WF_IS + WF_OOS,
            },
        ));
        a += WF_OOS;
    }
    Periods {
        prior: Span {
            name: "prior",
            a: 1,
            b: w0,
        },
        search: Span {
            name: "search",
            a: w0,
            b: n - holdout,
        },
        holdout: Span {
            name: "holdout",
            a: n - holdout,
            b: n,
        },
        window: Span {
            name: "window",
            a: w0,
            b: n,
        },
        folds,
    }
}

struct Ctx<'a> {
    cal: &'a [i64],
    rf: &'a [f64],
}

impl Ctx<'_> {
    fn seg(&self, res: &Res, s: Span) -> Seg {
        let (t0, t1) = (self.cal[s.a], self.cal[s.b - 1]);
        // A trade entered on the first fill of the span was signalled the bar before it.
        let trades = res
            .entries
            .iter()
            .filter(|t| **t >= t0 && **t <= t1)
            .count();
        seg(&res.r[s.a..s.b], &self.rf[s.a..s.b], trades)
    }
}

// ------------------------------------------------------------------ data

fn load(y: &Yahoo, syms: &[String], from: i64, to: i64) -> HashMap<String, Vec<Bar>> {
    let mut all = HashMap::new();
    for s in syms {
        match fetch(y, s, from, to) {
            Ok(b) => {
                all.insert(s.clone(), b);
            }
            Err(e) => eprintln!("  {s}: {e}"),
        }
    }
    all
}

/// Most volatile liquid names on bars strictly before `before`, with history back to `since`.
fn pick_movers(all: &HashMap<String, Vec<Bar>>, before: i64, since: i64) -> Vec<(String, f64)> {
    let mut pool: Vec<&str> = HIGHVOL_POOL
        .iter()
        .chain(HIGHRISK)
        .chain(BIOTECH)
        .copied()
        .collect();
    pool.sort();
    pool.dedup();
    let mut scored: Vec<(String, f64)> = pool
        .iter()
        .filter_map(|s| {
            let b = all.get(*s)?;
            if b.first()?.t > since {
                return None;
            }
            let past: Vec<Bar> = b.iter().filter(|x| x.t < before).cloned().collect();
            if past.len() < 61 || adv(&past) < MOVER_MIN_ADV || past.last()?.close < 5.0 {
                return None;
            }
            let c: Vec<f64> = past[past.len() - 61..]
                .iter()
                .map(|x| x.adj_close)
                .collect();
            let r: Vec<f64> = c.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
            let (_, sd, _, _) = moments(&r);
            Some((s.to_string(), sd * 252f64.sqrt()))
        })
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.truncate(MOVERS_N);
    scored
}

// ------------------------------------------------------------------ main

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(e) => return Err(format!("{e}\n{USAGE}")),
    };
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let yahoo = Yahoo::new(cache_dir());
    let now = bm_data::now();
    // Two windows plus warm-up, in calendar days, with room for holidays.
    let from = now - ((2 * o.window + WARMUP_BARS) as i64 * 7 / 5 + 60) * 86_400;

    let mut want: Vec<String> = ["SPY", "^IRX", "^VIX"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    want.extend(LEVERED_INDEX.iter().map(|s| s.to_string()));
    want.extend(LEVERED_SINGLE.iter().map(|s| s.to_string()));
    for (a, b) in LEVERED_PAIRS {
        want.push(a.to_string());
        want.push(b.to_string());
    }
    want.extend(HIGHVOL_POOL.iter().map(|s| s.to_string()));
    want.extend(HIGHRISK.iter().map(|s| s.to_string()));
    want.extend(BIOTECH.iter().map(|s| s.to_string()));
    want.sort();
    want.dedup();
    eprintln!(
        "loading {} symbols (cache: {})",
        want.len(),
        cache_dir().display()
    );
    let all = load(&yahoo, &want, from, now);

    // ---- calendar: the last 2 x window bars of SPY (plus one bar so day 1 has a return)
    let spy = all.get("SPY").ok_or("no SPY data")?;
    let need = 2 * o.window + 1;
    if spy.len() < need + WARMUP_BARS {
        return Err(format!(
            "SPY has {} bars, need {}",
            spy.len(),
            need + WARMUP_BARS
        ));
    }
    let cal: Vec<i64> = spy[spy.len() - need..].iter().map(|b| b.t).collect();
    let rf = rf_series(&cal, all.get("^IRX").map(Vec::as_slice));
    let per = periods(cal.len(), o.window, o.holdout);
    let ctx = Ctx { cal: &cal, rf: &rf };
    let warm_since = spy[spy.len() - need - WARMUP_BARS].t;
    let covers = |s: &str| {
        all.get(s).is_some_and(|b| {
            b.first().is_some_and(|f| f.t <= warm_since)
                && b.last().is_some_and(|l| l.t >= cal[cal.len() - 1])
        })
    };

    // ---- baskets
    let lev: Vec<String> = LEVERED_INDEX
        .iter()
        .filter(|s| covers(s))
        .map(|s| s.to_string())
        .collect();
    let movers_scored = pick_movers(&all, cal[0], warm_since);
    let movers: Vec<String> = movers_scored
        .iter()
        .map(|x| x.0.clone())
        .filter(|s| covers(s))
        .collect();
    let mut every: Vec<String> = lev.clone();
    every.extend(
        LEVERED_SINGLE
            .iter()
            .filter(|s| covers(s))
            .map(|s| s.to_string()),
    );
    every.extend(movers.iter().cloned());
    every.sort();
    every.dedup();
    let baskets = [
        ("levered", lev.clone()),
        ("movers", movers.clone()),
        ("all", every.clone()),
    ];
    eprintln!("levered: {}", lev.join(" "));
    eprintln!("movers:  {}", movers.join(" "));

    // ---- jobs
    let mut jobs: Vec<Job> = Vec::new();
    for (fam, grid) in grids() {
        let cfgs = expand(&grid);
        if PER_SYMBOL.contains(&fam) {
            for sym in &every {
                for c in &cfgs {
                    jobs.push(Job {
                        family: fam.into(),
                        basket: sym.clone(),
                        symbols: vec![sym.clone()],
                        cfg: c.clone(),
                    });
                }
            }
            continue;
        }
        if fam == "levered_trend" {
            for (a, b) in LEVERED_PAIRS.iter().filter(|(a, b)| covers(a) && covers(b)) {
                for c in &cfgs {
                    jobs.push(Job {
                        family: fam.into(),
                        basket: format!("{a}>{b}"),
                        symbols: vec![a.to_string(), b.to_string()],
                        cfg: c.clone(),
                    });
                }
            }
            continue;
        }
        for (bname, syms) in &baskets {
            if syms.is_empty() {
                continue;
            }
            for c in &cfgs {
                jobs.push(Job {
                    family: fam.into(),
                    basket: (*bname).into(),
                    symbols: syms.clone(),
                    cfg: c.clone(),
                });
            }
        }
    }
    for s in &every {
        jobs.push(Job {
            family: "buy_hold".into(),
            basket: s.clone(),
            symbols: vec![s.clone()],
            cfg: BTreeMap::new(),
        });
    }
    eprintln!("{} configs on {} threads", jobs.len(), o.threads);

    // ---- run
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out: Mutex<Vec<Res>> = Mutex::new(Vec::new());
    let errs: Mutex<Vec<String>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..o.threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(i) else { break };
                match run_job(job, &all, &cal) {
                    Ok(r) => out.lock().unwrap_or_else(|e| e.into_inner()).push(r),
                    Err(e) => errs.lock().unwrap_or_else(|e| e.into_inner()).push(format!(
                        "{} {} {}: {e}",
                        job.family,
                        job.basket,
                        cfg_text(&job.cfg)
                    )),
                }
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                if d.is_multiple_of(500) || d == jobs.len() {
                    eprintln!("  {d}/{}", jobs.len());
                }
            });
        }
    });
    let mut res = out.into_inner().unwrap_or_else(|e| e.into_inner());
    let errs = errs.into_inner().unwrap_or_else(|e| e.into_inner());
    res.sort_by(|a, b| {
        (&a.job.family, &a.job.basket, cfg_text(&a.job.cfg)).cmp(&(
            &b.job.family,
            &b.job.basket,
            cfg_text(&b.job.cfg),
        ))
    });

    let report = Report {
        o: &o,
        ctx: &ctx,
        per: &per,
        res: &res,
        all: &all,
        every: &every,
        movers: &movers_scored,
        lev: &lev,
        errs: &errs,
    };
    write(&o.out.join("target_configs.csv"), &report.configs_csv())?;
    let (md, wf_csv) = report.markdown();
    write(&o.out.join("target_wf.csv"), &wf_csv)?;
    write(&o.out.join("target-5pct.md"), &md)?;
    eprintln!("wrote {}", o.out.join("target-5pct.md").display());
    Ok(())
}

// ------------------------------------------------------------------ report

struct Report<'a> {
    o: &'a Opts,
    ctx: &'a Ctx<'a>,
    per: &'a Periods,
    res: &'a [Res],
    all: &'a HashMap<String, Vec<Bar>>,
    every: &'a [String],
    movers: &'a [(String, f64)],
    lev: &'a [String],
    errs: &'a [String],
}

fn pct(x: f64) -> String {
    format!("{:.2}%", 100.0 * x)
}

fn seg_cells(s: &Seg) -> String {
    format!(
        "{} | {} | {} | {:.2} | {} | {:.0}% | {}",
        pct(s.arith),
        pct(s.geo),
        pct(s.total),
        s.sharpe,
        pct(s.max_dd),
        100.0 * s.pos,
        s.trades
    )
}

const SEG_HEAD: &str = "arith/day | geo/day | total | Sharpe | max DD | days up | trades";

impl Report<'_> {
    fn span_label(&self, s: Span) -> String {
        format!(
            "{} {} to {} ({} days)",
            s.name,
            ymd(self.ctx.cal[s.a]),
            ymd(self.ctx.cal[s.b - 1]),
            s.b - s.a
        )
    }

    fn configs_csv(&self) -> String {
        let mut s = String::from("family,basket,config");
        for p in ["search", "holdout", "prior", "window"] {
            for m in ["arith", "geo", "total", "sharpe", "maxdd", "pos", "trades"] {
                let _ = write!(s, ",{p}_{m}");
            }
        }
        s.push('\n');
        for r in self.res {
            let _ = write!(
                s,
                "{},{},{}",
                r.job.family,
                r.job.basket,
                cfg_text(&r.job.cfg)
            );
            for sp in [
                self.per.search,
                self.per.holdout,
                self.per.prior,
                self.per.window,
            ] {
                let g = self.ctx.seg(r, sp);
                let _ = write!(
                    s,
                    ",{:.5},{:.5},{:.4},{:.2},{:.3},{:.2},{}",
                    g.arith, g.geo, g.total, g.sharpe, g.max_dd, g.pos, g.trades
                );
            }
            s.push('\n');
        }
        s
    }

    /// Daily returns over `span` minus the cash yield.
    fn excess(&self, r: &Res, span: Span) -> Vec<f64> {
        r.r[span.a..span.b]
            .iter()
            .zip(&self.ctx.rf[span.a..span.b])
            .map(|(x, f)| x - f / 252.0)
            .collect()
    }

    /// Index into `res` of the best config among `idx` on `span` by `key`.
    fn best(&self, idx: &[usize], span: Span, key: fn(&Seg) -> f64) -> Option<usize> {
        idx.iter().copied().max_by(|a, b| {
            key(&self.ctx.seg(&self.res[*a], span))
                .total_cmp(&key(&self.ctx.seg(&self.res[*b], span)))
        })
    }

    /// Walk-forward: per fold pick the best of `idx` in-sample, stitch its out-of-sample days.
    fn walk_forward(
        &self,
        label: &str,
        idx: &[usize],
        key: fn(&Seg) -> f64,
        csv: &mut String,
    ) -> Seg {
        let (mut r, mut rf, mut trades) = (Vec::new(), Vec::new(), 0);
        for (f, (is, oos)) in self.per.folds.iter().enumerate() {
            let Some(b) = self.best(idx, *is, key) else {
                continue;
            };
            let res = &self.res[b];
            let (gi, go) = (self.ctx.seg(res, *is), self.ctx.seg(res, *oos));
            r.extend_from_slice(&res.r[oos.a..oos.b]);
            rf.extend_from_slice(&self.ctx.rf[oos.a..oos.b]);
            trades += go.trades;
            let _ = writeln!(
                csv,
                "{label},{f},{},{},{},{},{:.6},{:.6},{:.6},{:.6}",
                ymd(self.ctx.cal[oos.a]),
                ymd(self.ctx.cal[oos.b - 1]),
                res.job.basket,
                cfg_text(&res.job.cfg),
                gi.arith,
                go.arith,
                gi.geo,
                go.geo
            );
        }
        seg(&r, &rf, trades)
    }

    fn markdown(&self) -> (String, String) {
        let (o, per, ctx) = (self.o, self.per, self.ctx);
        let arith: fn(&Seg) -> f64 = |s| s.arith;
        let geo: fn(&Seg) -> f64 = |s| s.geo;
        let mut wf_csv = String::from(
            "selection,fold,oos_start,oos_end,basket,config,is_arith,oos_arith,is_geo,oos_geo\n",
        );
        let mut md = String::new();
        let n_cfg = self.res.len();
        let _ = writeln!(
            md,
            "# Target: more than {} a day\n\nGenerated by `cargo run --release -p bm-app --bin bm-lab -- target --window {} --holdout {} --target-daily {}`. \
             Daily bars from Yahoo; signals at the close, fills at the next open; costs on (stock slippage 2-10 bps a side by liquidity tier, \
             0.5 bp fees, options $0.65/contract and a 2.5-8% half-spread). Options are long single calls or puts **priced by the synthetic vol \
             model** (`crates/bm-backtest/src/optmodel.rs`, realised vol x a premium plus a smile), not quotes: short-dated out-of-the-money \
             option P&L is the most model-sensitive number here. Discussion and caveats: `docs/STRATEGY-LAB.md`, round four.\n",
            pct(o.target),
            o.window,
            o.holdout,
            o.target
        );
        let _ = writeln!(
            md,
            "## Periods\n\n- {}\n- {} (selection only looks here)\n- {} (untouched by the search)\n- {} (out-of-period check)\n- walk-forward: {} folds inside the window, pick on {WF_IS} bars, trade the next {WF_OOS}\n",
            self.span_label(per.window),
            self.span_label(per.search),
            self.span_label(per.holdout),
            self.span_label(per.prior),
            per.folds.len()
        );
        let _ = writeln!(
            md,
            "## Baskets\n\n- levered (3x ETFs, 3 bps): {}\n- movers (picked on bars before {}: the {MOVERS_N} most volatile names with $100M+ daily volume; 10 bps where listed as wide): {}\n- all (levered + 2x single-stock ETFs + movers, costed at the widest tier): {}\n- levered_trend runs on (index, leveraged ETF) pairs.\n",
            self.lev.join(", "),
            ymd(ctx.cal[0]),
            self.movers
                .iter()
                .map(|(s, v)| format!("{s} ({:.0}% vol)", 100.0 * v))
                .collect::<Vec<_>>()
                .join(", "),
            self.every.join(", ")
        );

        // ---- what 5% a day means
        let days = per.window.b - per.window.a;
        let _ = writeln!(
            md,
            "## What the target means\n\n{} a day compounded over {days} trading days is {:.0}x the money; arithmetic and geometric means differ by about half the daily variance (vol drag), so a strategy can average {} a day arithmetically and still lose money. Both are reported for every period.\n",
            pct(o.target),
            (1.0 + o.target).powi(days as i32),
            pct(o.target)
        );

        // ---- ceiling: perfect foresight
        let _ = writeln!(md, "## Ceiling: perfect foresight (uses the future, not a strategy)\n\nEach day, hold the one symbol of the `all` basket with the best next open-to-open return, paying 10 bps a side. No real strategy can do better on these symbols with daily stock trades.\n\nperiod | {SEG_HEAD}\n---|---|---|---|---|---|---|---");
        let oracle = self.oracle();
        for sp in [per.search, per.holdout, per.window, per.prior] {
            let g = seg(&oracle[sp.a..sp.b], &ctx.rf[sp.a..sp.b], sp.b - sp.a);
            let _ = writeln!(md, "{} | {}", sp.name, seg_cells(&g));
        }
        md.push('\n');

        // ---- per family
        let mut fams: Vec<&str> = self.res.iter().map(|r| r.job.family.as_str()).collect();
        fams.dedup();
        let _ = writeln!(md, "## Scoreboard by family\n\nFor each family: configs tried, how many averaged at least {} a day in each period (arithmetic mean, then geometric), then the config the search picked (best search-period arithmetic and geometric mean) and how it did on the holdout and the prior period, then walk-forward (re-picked each fold on in-sample days, out-of-sample days stitched).\n", pct(o.target));
        let _ = writeln!(
            md,
            "family | configs | arith >= target: search / holdout / prior | geo >= target: search / holdout / prior | best search arith | its holdout arith (geo) | its prior arith (geo) | walk-forward OOS arith (geo)\n---|---|---|---|---|---|---|---"
        );
        let mut detail = String::new();
        // (label, holdout, prior, walk-forward) of every honest pick, for the verdict.
        let mut picks: Vec<(String, Seg, Seg, Seg)> = Vec::new();
        let all_idx: Vec<usize> = (0..self.res.len()).collect();
        for fam in &fams {
            let idx: Vec<usize> = all_idx
                .iter()
                .copied()
                .filter(|i| self.res[*i].job.family == *fam)
                .collect();
            let hits = |key: fn(&Seg) -> f64| {
                [per.search, per.holdout, per.prior]
                    .iter()
                    .map(|sp| {
                        idx.iter()
                            .filter(|i| key(&ctx.seg(&self.res[**i], *sp)) >= o.target)
                            .count()
                            .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            let Some(b) = self.best(&idx, per.search, arith) else {
                continue;
            };
            let br = &self.res[b];
            let wf = self.walk_forward(&format!("{fam}:arith"), &idx, arith, &mut wf_csv);
            let _ = self.walk_forward(&format!("{fam}:geo"), &idx, geo, &mut wf_csv);
            let _ = writeln!(
                md,
                "{fam} | {} | {} | {} | {} | {} ({}) | {} ({}) | {} ({})",
                idx.len(),
                hits(arith),
                hits(geo),
                pct(ctx.seg(br, per.search).arith),
                pct(ctx.seg(br, per.holdout).arith),
                pct(ctx.seg(br, per.holdout).geo),
                pct(ctx.seg(br, per.prior).arith),
                pct(ctx.seg(br, per.prior).geo),
                pct(wf.arith),
                pct(wf.geo)
            );
            let _ = writeln!(detail, "### {fam}\n");
            for (label, key) in [("arithmetic", arith), ("geometric", geo)] {
                let Some(b) = self.best(&idx, per.search, key) else {
                    continue;
                };
                let r = &self.res[b];
                let _ = writeln!(
                    detail,
                    "Picked on search-period {label} mean: `{}` on `{}`\n\nperiod | {SEG_HEAD}\n---|---|---|---|---|---|---|---",
                    cfg_text(&r.job.cfg),
                    r.job.basket
                );
                for sp in [per.search, per.holdout, per.prior] {
                    let _ = writeln!(detail, "{} | {}", sp.name, seg_cells(&ctx.seg(r, sp)));
                }
                let wf = self.walk_forward("", &idx, key, &mut String::new());
                let _ = writeln!(detail, "walk-forward OOS | {}\n", seg_cells(&wf));
                picks.push((
                    format!("{fam} (picked on {label} mean)"),
                    ctx.seg(r, per.holdout),
                    ctx.seg(r, per.prior),
                    wf,
                ));
            }
            // Hindsight: the best holdout config, never selectable.
            if let Some(h) = self.best(&idx, per.holdout, arith) {
                let r = &self.res[h];
                let _ = writeln!(
                    detail,
                    "Hindsight only (best holdout arithmetic mean of all {} configs, picked by looking at the answer): `{}` on `{}`: holdout {} arith, {} geo; its search period {} arith.\n",
                    idx.len(),
                    cfg_text(&r.job.cfg),
                    r.job.basket,
                    pct(ctx.seg(r, per.holdout).arith),
                    pct(ctx.seg(r, per.holdout).geo),
                    pct(ctx.seg(r, per.search).arith)
                );
            }
        }
        md.push('\n');

        // ---- global selection over every config
        let _ = writeln!(md, "## Overall pick across all {n_cfg} configs\n");
        let mut overall = String::new();
        let srs: Vec<f64> = self
            .res
            .iter()
            .map(|r| daily_sr(&self.excess(r, per.search)))
            .collect();
        let (_, sr_sd, _, _) = moments(&srs);
        for (label, key) in [
            ("arithmetic", arith),
            ("geometric", geo),
            ("Sharpe", |s: &Seg| s.sharpe),
        ] {
            let Some(b) = self.best(&all_idx, per.search, key) else {
                continue;
            };
            let r = &self.res[b];
            let _ = writeln!(
                overall,
                "### Best search-period {label}: {} `{}` on `{}`\n\nperiod | {SEG_HEAD}\n---|---|---|---|---|---|---|---",
                r.job.family,
                cfg_text(&r.job.cfg),
                r.job.basket
            );
            for sp in [per.search, per.holdout, per.prior] {
                let _ = writeln!(overall, "{} | {}", sp.name, seg_cells(&ctx.seg(r, sp)));
            }
            let wf = self.walk_forward(&format!("ALL:{label}"), &all_idx, key, &mut wf_csv);
            let _ = writeln!(overall, "walk-forward OOS | {}\n", seg_cells(&wf));
            picks.push((
                format!("overall {} (picked on {label})", r.job.family),
                ctx.seg(r, per.holdout),
                ctx.seg(r, per.prior),
                wf,
            ));
            let sr = &r.r[per.search.a..per.search.b];
            let ex = self.excess(r, per.search);
            let (dsr, sr0) = deflated_sharpe(&ex, sr_sd * sr_sd, n_cfg);
            let ho = &r.r[per.holdout.a..per.holdout.b];
            let _ = writeln!(
                overall,
                "Multiple testing: {n_cfg} configs tried. Deflated Sharpe of the search-period pick: {:.3} (expected best daily Sharpe from luck alone {:.3} vs its {:.3}). \
                 One-sided p-value that its true mean beats {} a day: search {:.3}, holdout {:.3}; Bonferroni x{n_cfg} on the search: {:.3}.\n",
                dsr,
                sr0,
                daily_sr(&ex),
                pct(o.target),
                p_above(sr, o.target),
                p_above(ho, o.target),
                (p_above(sr, o.target) * n_cfg as f64).min(1.0)
            );
        }
        md.push_str(&overall);

        // ---- verdict
        let max_hold = all_idx
            .iter()
            .map(|i| ctx.seg(&self.res[*i], per.holdout).arith)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_prior = all_idx
            .iter()
            .map(|i| ctx.seg(&self.res[*i], per.prior).arith)
            .fold(f64::NEG_INFINITY, f64::max);
        let max_search = all_idx
            .iter()
            .map(|i| ctx.seg(&self.res[*i], per.search).arith)
            .fold(f64::NEG_INFINITY, f64::max);
        let all_three = |k: fn(&Seg) -> f64, h: &Seg, p: &Seg, w: &Seg| {
            k(h) >= o.target && k(p) >= o.target && k(w) >= o.target
        };
        let mut v = String::from("## Verdict (computed)\n\n");
        for (label, k) in [("arithmetic", arith), ("geometric", geo)] {
            let won: Vec<&str> = picks
                .iter()
                .filter(|(_, h, p, w)| all_three(k, h, p, w))
                .map(|x| x.0.as_str())
                .collect();
            let _ = writeln!(
                v,
                "- {label} mean >= {} a day on the holdout, the prior period and walk-forward, for a config picked only on search data: {}",
                pct(o.target),
                if won.is_empty() {
                    "none of the picks. Not proven.".to_string()
                } else {
                    won.join(", ")
                }
            );
        }
        let partial: Vec<String> = picks
            .iter()
            .filter(|(_, h, p, w)| [h, p, w].iter().any(|s| s.arith >= o.target))
            .map(|(l, h, p, w)| {
                format!(
                    "{l}: holdout {} arith / {} geo, prior {} / {}, walk-forward {} / {}",
                    pct(h.arith),
                    pct(h.geo),
                    pct(p.arith),
                    pct(p.geo),
                    pct(w.arith),
                    pct(w.geo)
                )
            })
            .collect();
        if !partial.is_empty() {
            let _ = writeln!(
                v,
                "- Picks that cleared {} arithmetic in at least one out-of-sample test (not all three):\n  - {}",
                pct(o.target),
                partial.join("\n  - ")
            );
        }
        let _ = writeln!(
            v,
            "\nHighest arithmetic mean of any single config, by period (each a separate hindsight max over {n_cfg} configs, not a strategy): search {}, holdout {}, prior {}.\n",
            pct(max_search),
            pct(max_hold),
            pct(max_prior)
        );
        md.push_str(&v);

        md.push_str("## Details by family\n\n");
        md.push_str(&detail);
        if !self.errs.is_empty() {
            let _ = writeln!(
                md,
                "## Skipped configs\n\n{} configs failed to run; first: {}\n",
                self.errs.len(),
                self.errs[0]
            );
        }
        (md, wf_csv)
    }

    /// Perfect-foresight daily return on the global calendar: day k holds the symbol with the
    /// best open(k) -> open(k+1) move, so return k is realised by the open of k+1. Placed on
    /// day k for a like-for-like daily series.
    fn oracle(&self) -> Vec<f64> {
        let cal = self.ctx.cal;
        let opens: Vec<HashMap<i64, f64>> = self
            .every
            .iter()
            .filter_map(|s| self.all.get(s))
            .map(|b| {
                b.iter()
                    .map(|x| (x.t, x.open * x.adj_close / x.close))
                    .collect()
            })
            .collect();
        let slip = costs("COIN").slippage_bps / 1e4;
        (0..cal.len())
            .map(|k| {
                if k + 1 >= cal.len() {
                    return 0.0;
                }
                let best = opens
                    .iter()
                    .filter_map(|m| Some(m.get(&cal[k + 1])? / m.get(&cal[k])? - 1.0))
                    .fold(f64::NEG_INFINITY, f64::max);
                // Stay in cash on a day when nothing clears the round-trip cost.
                (best - 2.0 * slip).max(0.0)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_helpers_round_trip() {
        for p in [0.001, 0.025, 0.3, 0.5, 0.9, 0.999] {
            assert!((norm_cdf(norm_inv(p)) - p).abs() < 1e-6, "{p}");
        }
        assert!((norm_cdf(1.96) - 0.975).abs() < 1e-3);
    }

    #[test]
    fn arithmetic_and_geometric_means_differ_by_vol_drag() {
        // +10% then -10% forever: arithmetic mean 0, geometric mean negative.
        let r: Vec<f64> = (0..100)
            .map(|i| if i % 2 == 0 { 0.1 } else { -0.1 })
            .collect();
        let s = seg(&r, &vec![0.0; 100], 0);
        assert!(s.arith.abs() < 1e-12);
        assert!(s.geo < -0.004 && s.geo > -0.006, "{}", s.geo);
        assert!((s.pos - 0.5).abs() < 1e-12);
    }

    #[test]
    fn deflation_grows_with_trials() {
        let r: Vec<f64> = (0..80)
            .map(|i| 0.002 + 0.01 * ((i * 7 % 13) as f64 - 6.0) / 6.0)
            .collect();
        let (few, _) = deflated_sharpe(&r, 0.01, 10);
        let (many, _) = deflated_sharpe(&r, 0.01, 10_000);
        assert!(few > many, "{few} vs {many}");
        assert!(p_above(&r, 0.05) > 0.99);
    }

    #[test]
    fn periods_do_not_overlap() {
        let p = periods(253, 126, 42);
        assert_eq!(p.search.b, p.holdout.a);
        assert_eq!(p.prior.b, p.search.a);
        assert_eq!(p.holdout.b, 253);
        assert_eq!(p.folds.len(), 3);
        for (is, oos) in &p.folds {
            assert_eq!(is.b, oos.a);
            assert!(oos.b <= 253 && is.a >= p.window.a);
        }
    }
}
