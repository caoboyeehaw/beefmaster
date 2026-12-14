//! One lab job = one catalog strategy on one symbol (or basket): grid search, walk-forward,
//! out-of-sample statistics next to buy-and-hold.

use std::collections::HashMap;

use bm_backtest::{run, BacktestRequest, StrategyCategory, StrategyInfo};
use bm_core::Bar;

use crate::grid::{axes, configs, Config, GridCtx};
use crate::stats::{returns, rf_series, Score};
use crate::universe::{basket_costs, COMMISSION_BPS, OPTION_COMMISSION};
use crate::wf::{folds, walk_forward, Curve, YEAR};

#[derive(Debug, Clone)]
pub struct Settings {
    pub is_years: f64,
    pub oos_years: f64,
    /// Options are only traded once the underlying's price is at least this (listed strikes
    /// in the engine are $0.50/$1 apart, too coarse for delta selection below it).
    pub min_option_price: f64,
    pub scores: Vec<Score>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            is_years: 3.0,
            oos_years: 1.0,
            min_option_price: 15.0,
            scores: vec![Score::Sharpe, Score::Calmar],
        }
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    /// Universe the job belongs to for multi-asset baskets; empty for single symbols.
    pub group: String,
    pub basket: String,
    pub strategy: StrategyInfo,
    pub symbols: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub group: String,
    pub basket: String,
    pub strategy: String,
    pub options: bool,
    pub symbols: String,
    pub score: String,
    pub configs: usize,
    pub folds: usize,
    pub is_years: f64,
    pub trade_start: i64,
    pub oos_start: i64,
    pub oos_end: i64,
    pub oos_years: f64,
    pub oos_trades: usize,
    pub oos: [f64; 7],
    pub bench: [f64; 7],
    pub default: [f64; 7],
    pub is_score_mean: f64,
    pub oos_score_mean: f64,
    pub folds_beat_bench: f64,
    pub folds_profitable: f64,
    pub distinct: usize,
    pub modal: String,
    pub modal_share: f64,
}

/// `[total, cagr, vol, sharpe, sortino, max_dd, calmar]`
pub const STAT_NAMES: [&str; 7] = [
    "total", "cagr", "vol", "sharpe", "sortino", "maxdd", "calmar",
];

fn arr(s: &crate::stats::Stats) -> [f64; 7] {
    [
        s.total, s.cagr, s.vol, s.sharpe, s.sortino, s.max_dd, s.calmar,
    ]
}

#[derive(Debug, Clone)]
pub struct FoldRow {
    pub group: String,
    pub strategy: String,
    pub symbols: String,
    pub score: String,
    pub fold: usize,
    pub oos_start: i64,
    pub oos_end: i64,
    pub chosen: String,
    pub is_score: f64,
    pub oos_score: f64,
    pub oos_ret: f64,
    pub bench_ret: f64,
    pub default_ret: f64,
    pub oos_trades: usize,
}

pub struct Output {
    pub rows: Vec<Row>,
    pub folds: Vec<FoldRow>,
}

pub fn cfg_string(c: &Config) -> String {
    if c.is_empty() {
        return "default".into();
    }
    let mut v: Vec<_> = c.iter().collect();
    v.sort_by(|a, b| a.0.cmp(b.0));
    v.iter()
        .map(|(k, x)| format!("{k}={x}"))
        .collect::<Vec<_>>()
        .join(";")
}

struct Run {
    t: Vec<i64>,
    r: Vec<f64>,
    entries: Vec<i64>,
    bench_equity: Vec<f64>,
}

fn base_request(job: &Job, start: i64) -> BacktestRequest {
    let c = basket_costs(&job.symbols);
    BacktestRequest {
        strategy: job.strategy.id.clone(),
        symbols: job.symbols.clone(),
        start: Some(start),
        commission_bps: COMMISSION_BPS,
        slippage_bps: c.slippage_bps,
        option_commission: OPTION_COMMISSION,
        option_half_spread_pct: c.option_half_spread_pct,
        benchmark: (job.symbols.len() == 1).then(|| job.symbols[0].clone()),
        ..BacktestRequest::default()
    }
}

fn one_run(req: &BacktestRequest, data: &HashMap<String, Vec<Bar>>) -> Option<Run> {
    let res = run(req, data).ok()?;
    Some(Run {
        r: returns(&res.equity),
        entries: res.trades.iter().map(|t| t.entry_t).collect(),
        bench_equity: res.benchmark,
        t: res.t,
    })
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// Grid-search and walk-forward one job. `Err` carries the reason the job was skipped.
pub fn evaluate(
    job: &Job,
    all: &HashMap<String, Vec<Bar>>,
    set: &Settings,
) -> Result<Output, String> {
    let mut data: HashMap<String, Vec<Bar>> = HashMap::new();
    for s in job
        .symbols
        .iter()
        .map(String::as_str)
        .chain(["^VIX", "^VIX3M", "^IRX", "^TNX"])
    {
        if let Some(b) = all.get(s) {
            data.insert(s.to_string(), b.clone());
        } else if !s.starts_with('^') {
            return Err(format!("no data for {s}"));
        }
    }
    let first = job
        .symbols
        .iter()
        .map(|s| data[s].first().map_or(i64::MAX, |b| b.t))
        .max()
        .unwrap_or(i64::MAX);
    let last = job
        .symbols
        .iter()
        .map(|s| data[s].last().map_or(0, |b| b.t))
        .min()
        .unwrap_or(0);
    let hist_years = (last - first) as f64 / YEAR;
    // Short histories get a shorter indicator warm-up and a shorter in-sample window.
    let warm = if hist_years < 6.5 { 0.5 } else { 2.0 };
    let is_years = if hist_years - warm < 7.0 {
        set.is_years.min(2.0)
    } else {
        set.is_years
    };
    let mut start = first + (warm * YEAR) as i64;
    let options = job.strategy.category == StrategyCategory::Options;
    let sym0 = &job.symbols[0];
    if options {
        let ok = data[sym0]
            .iter()
            .find(|b| b.t >= start && b.adj_close >= set.min_option_price);
        match ok {
            Some(b) => start = b.t,
            None => return Err(format!("price never >= ${}", set.min_option_price)),
        }
    }
    // A strategy that reads ^VIX3M cannot trade before that series exists (Yahoo: July 2006).
    if job.strategy.optional_symbols.iter().any(|s| s == "^VIX3M") {
        match data.get("^VIX3M").and_then(|b| b.first()) {
            Some(b) => start = start.max(b.t + (0.1 * YEAR) as i64),
            None => return Err("no ^VIX3M data".into()),
        }
    }
    let px: Vec<f64> = data[sym0]
        .iter()
        .filter(|b| b.t >= start)
        .map(|b| b.adj_close)
        .collect();
    if px.len() < 300 {
        return Err("fewer than 300 tradable bars".into());
    }
    let median_price = median(px);

    let ctx = GridCtx {
        median_price,
        n_symbols: job.symbols.len(),
    };
    let cfgs = configs(&job.strategy.id, &axes(&job.strategy.id, ctx));
    let mut req = base_request(job, start);
    let Some(def) = one_run(&req, &data) else {
        return Err("default config failed to run".into());
    };
    let t = def.t.clone();

    // Reference curve: buy-and-hold for one symbol, monthly 1/N for a basket.
    let bench_equity = if job.symbols.len() == 1 {
        def.bench_equity.clone()
    } else {
        let mut q = req.clone();
        q.strategy = "equal_weight".into();
        q.params.clear();
        run(&q, &data).map_err(|e| e.to_string())?.equity
    };
    if bench_equity.len() != t.len() {
        return Err("benchmark length mismatch".into());
    }
    let bench = returns(&bench_equity);

    let mut curves = vec![Curve {
        r: def.r,
        entries: def.entries,
    }];
    let mut kept: Vec<&Config> = vec![&cfgs[0]];
    for c in &cfgs[1..] {
        req.params = c.clone();
        if let Some(run) = one_run(&req, &data) {
            if run.t.len() == t.len() {
                curves.push(Curve {
                    r: run.r,
                    entries: run.entries,
                });
                kept.push(c);
            }
        }
    }

    let rf = rf_series(&t, data.get("^IRX").map(Vec::as_slice));
    let rf = &rf[..t.len() - 1];
    let fs = folds(&t, is_years, set.oos_years);
    if fs.len() < 2 {
        return Err(format!(
            "history too short for walk-forward ({} folds)",
            fs.len()
        ));
    }
    let (a0, b1) = (fs[0].oos.0, fs[fs.len() - 1].oos.1);

    let mut out = Output {
        rows: Vec::new(),
        folds: Vec::new(),
    };
    for &score in &set.scores {
        let wf = walk_forward(&curves, &bench, rf, &t, &fs, score);
        let mut counts: HashMap<usize, usize> = HashMap::new();
        for f in &wf.folds {
            *counts.entry(f.chosen).or_default() += 1;
        }
        let (modal_idx, modal_n) = counts
            .iter()
            .max_by_key(|(i, n)| (**n, std::cmp::Reverse(**i)))
            .map(|(i, n)| (*i, *n))
            .unwrap_or((0, 0));
        let nf = wf.folds.len() as f64;
        let mean =
            |f: &dyn Fn(&crate::wf::FoldRecord) -> f64| wf.folds.iter().map(f).sum::<f64>() / nf;
        let symbols = job.symbols.join("+");
        out.rows.push(Row {
            group: job.group.clone(),
            basket: job.basket.clone(),
            strategy: job.strategy.id.clone(),
            options,
            symbols: symbols.clone(),
            score: score.name().into(),
            configs: curves.len(),
            folds: wf.folds.len(),
            is_years,
            trade_start: t[0],
            oos_start: t[a0],
            oos_end: t[b1],
            oos_years: wf.chosen.days / 365.25,
            oos_trades: wf.folds.iter().map(|f| f.oos_trades).sum(),
            oos: arr(&wf.chosen.stats()),
            bench: arr(&wf.bench.stats()),
            default: arr(&wf.default.stats()),
            is_score_mean: mean(&|f| f.is_score),
            oos_score_mean: mean(&|f| f.oos_score),
            folds_beat_bench: mean(&|f| f64::from(f.oos_ret > f.bench_ret)),
            folds_profitable: mean(&|f| f64::from(f.oos_ret > 0.0)),
            distinct: counts.len(),
            modal: cfg_string(kept[modal_idx]),
            modal_share: modal_n as f64 / nf,
        });
        for (k, (f, fr)) in fs.iter().zip(&wf.folds).enumerate() {
            out.folds.push(FoldRow {
                group: job.group.clone(),
                strategy: job.strategy.id.clone(),
                symbols: symbols.clone(),
                score: score.name().into(),
                fold: k + 1,
                oos_start: t[f.oos.0],
                oos_end: t[f.oos.1],
                chosen: cfg_string(kept[fr.chosen]),
                is_score: fr.is_score,
                oos_score: fr.oos_score,
                oos_ret: fr.oos_ret,
                bench_ret: fr.bench_ret,
                default_ret: fr.default_ret,
                oos_trades: fr.oos_trades,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bm_backtest::catalog;

    fn walk(n: usize, seed: u64) -> Vec<Bar> {
        let (mut x, mut px) = (seed, 100.0f64);
        (0..n)
            .map(|k| {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let u = (x >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
                px *= 1.0 + 0.0005 + 0.02 * u;
                Bar {
                    t: 1_000_000_000 + k as i64 * 86_400,
                    open: px,
                    high: px * 1.01,
                    low: px * 0.99,
                    close: px,
                    adj_close: px,
                    volume: 1e6,
                }
            })
            .collect()
    }

    #[test]
    fn evaluates_a_strategy_out_of_sample_only() {
        let info = catalog()
            .into_iter()
            .find(|i| i.id == "golden_cross")
            .unwrap();
        let all = HashMap::from([("XYZ".to_string(), walk(4_000, 7))]);
        let job = Job {
            group: String::new(),
            basket: "single".into(),
            strategy: info,
            symbols: vec!["XYZ".into()],
        };
        let out = evaluate(&job, &all, &Settings::default()).unwrap();
        assert_eq!(out.rows.len(), 2, "one row per scorer");
        let r = &out.rows[0];
        assert!(r.configs > 10 && r.folds >= 4);
        assert!(
            (r.oos_start - r.trade_start) as f64 >= r.is_years * YEAR - 7.0 * 86_400.0,
            "no out-of-sample data inside the first in-sample window"
        );
        assert!(r.oos[1].is_finite() && r.bench[1].is_finite());
        assert!(out.folds.iter().all(|f| f.oos_start >= r.oos_start));
    }

    #[test]
    fn short_history_is_skipped_not_misreported() {
        let info = catalog().into_iter().find(|i| i.id == "rsi2").unwrap();
        let all = HashMap::from([("XYZ".to_string(), walk(900, 3))]);
        let job = Job {
            group: String::new(),
            basket: "single".into(),
            strategy: info,
            symbols: vec!["XYZ".into()],
        };
        assert!(evaluate(&job, &all, &Settings::default()).is_err());
    }
}
