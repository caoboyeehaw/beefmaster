//! Robustness tools over the single-run engine: parameter sweeps and walk-forward optimisation.
//! Both just call `run`; the selection and stitching logic is `walkforward` / `stats` / `grid`
//! (shared with the `bm-lab` CLI).

use crate::grid::{axes, configs, Config, GridCtx};
use crate::run;
use crate::stats::{dsr, pbo, pbo_blocks, returns, rf_series_for, sharpe_variance, Score, Stats};
use crate::types::{BacktestError, BacktestRequest, BacktestResult, Metrics, Result};
use crate::walkforward::{folds, walk_forward, Curve};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

const MAX_AXIS: usize = 40;
const MAX_RUNS: usize = 400;
const MAX_WF_CONFIGS: usize = 600;

/// One swept parameter. `key` is a strategy parameter, or `risk.<field>` for a numeric
/// `RiskControls` field (`risk.stop_loss_pct`, `risk.trailing_stop_pct`, `risk.take_profit_pct`,
/// `risk.max_position_pct`, `risk.target_vol_pct`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepAxis {
    pub key: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepSpec {
    pub request: BacktestRequest,
    pub x: SweepAxis,
    pub y: Option<SweepAxis>,
    /// A `Metrics` field name: sharpe, cagr, total_return, calmar, sortino, max_drawdown, ...
    pub metric: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepBest {
    pub x: f64,
    pub y: Option<f64>,
    pub value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepResult {
    pub metric: String,
    /// False for drawdown and volatility, where smaller is better.
    pub higher_is_better: bool,
    pub x_key: String,
    pub y_key: Option<String>,
    pub x_values: Vec<f64>,
    /// Empty for a one-parameter sweep (one row).
    pub y_values: Vec<f64>,
    /// `cells[row][col]`: row = y value (one row without y), col = x value. `None` = run failed.
    pub cells: Vec<Vec<Option<f64>>>,
    pub best: Option<SweepBest>,
    pub runs: u32,
    pub failed: u32,
    /// Settings that produced a result: the N the best one is deflated against.
    #[serde(default)]
    pub trials: u32,
    /// Deflated Sharpe ratio of the best cell's run (Bailey & Lopez de Prado 2014): the chance
    /// its true Sharpe is above what the best of `trials` would show by luck, given the spread
    /// of Sharpes across the grid. None when the best run's returns have no spread.
    #[serde(default)]
    pub deflated_sharpe: Option<f64>,
    /// Probability of backtest overfitting (CSCV, 8 or 16 blocks): over every half/half split
    /// of the dates, the share where the setting with the best Sharpe on one half ranks at or
    /// below the median on the other. Near 0.5 or above: the grid's winner is luck. None with
    /// fewer than two settings on the same calendar or too little history.
    #[serde(default)]
    pub pbo: Option<f64>,
}

fn metric_of(m: &Metrics, name: &str) -> Result<(Option<f64>, bool)> {
    Ok(match name {
        "total_return" => (Some(m.total_return), true),
        "cagr" => (Some(m.cagr), true),
        "vol" => (Some(m.vol), false),
        "sharpe" => (Some(m.sharpe), true),
        "sortino" => (Some(m.sortino), true),
        "max_drawdown" => (Some(m.max_drawdown), false),
        "calmar" => (Some(m.calmar), true),
        "win_rate" => (m.win_rate, true),
        "profit_factor" => (m.profit_factor, true),
        "exposure" => (Some(m.exposure), true),
        "trades" => (Some(f64::from(m.trades)), true),
        other => {
            return Err(BacktestError::Invalid(format!("unknown metric '{other}'")));
        }
    })
}

/// Set one swept value on a request.
fn apply(req: &mut BacktestRequest, key: &str, v: f64) -> Result<()> {
    match key.strip_prefix("risk.") {
        None => {
            req.params.insert(key.to_string(), v);
        }
        Some("stop_loss_pct") => req.risk.stop_loss_pct = Some(v),
        Some("take_profit_pct") => req.risk.take_profit_pct = Some(v),
        Some("trailing_stop_pct") => req.risk.trailing_stop_pct = Some(v),
        Some("max_position_pct") => req.risk.max_position_pct = v,
        Some("target_vol_pct") => req.risk.target_vol_pct = v,
        Some(other) => {
            return Err(BacktestError::InvalidParam {
                key: key.into(),
                reason: format!("'{other}' cannot be swept"),
            });
        }
    }
    Ok(())
}

/// `f` over `items` on all cores, order kept.
fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = items.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|c| s.spawn(|| c.iter().map(&f).collect::<Vec<R>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("backtest worker panicked"))
            .collect()
    })
}

fn check_axis(a: &SweepAxis) -> Result<()> {
    if a.values.is_empty() || a.values.len() > MAX_AXIS || a.values.iter().any(|v| !v.is_finite()) {
        return Err(BacktestError::InvalidParam {
            key: a.key.clone(),
            reason: format!("needs 1..={MAX_AXIS} finite values"),
        });
    }
    Ok(())
}

pub fn sweep(spec: &SweepSpec, data: &HashMap<String, Vec<Bar>>) -> Result<SweepResult> {
    let (_, higher) = metric_of(&Metrics::default(), &spec.metric)?;
    check_axis(&spec.x)?;
    if let Some(y) = &spec.y {
        check_axis(y)?;
        if y.key == spec.x.key {
            return Err(BacktestError::Invalid("x and y must be different".into()));
        }
    }
    let ys: Vec<Option<f64>> = match &spec.y {
        Some(y) => y.values.iter().map(|v| Some(*v)).collect(),
        None => vec![None],
    };
    if ys.len() * spec.x.values.len() > MAX_RUNS {
        return Err(BacktestError::Invalid(format!(
            "sweep is limited to {MAX_RUNS} runs"
        )));
    }
    let mut jobs = Vec::new();
    for y in &ys {
        for x in &spec.x.values {
            let mut req = spec.request.clone();
            apply(&mut req, &spec.x.key, *x)?;
            if let (Some(a), Some(v)) = (&spec.y, y) {
                apply(&mut req, &a.key, *v)?;
            }
            jobs.push(req);
        }
    }
    // A bad key or an unrunnable base request fails the whole sweep up front, not cell by cell.
    run(&jobs[0], data)?;
    let ran = par_map(&jobs, |req| {
        run(req, data).ok().and_then(|r| {
            let v = metric_of(&r.metrics, &spec.metric).ok()?.0?;
            v.is_finite().then(|| (v, r.t, returns(&r.equity)))
        })
    });
    let outcome: Vec<Option<f64>> = ran.iter().map(|o| o.as_ref().map(|x| x.0)).collect();
    let cols = spec.x.values.len();
    let cells: Vec<Vec<Option<f64>>> = outcome.chunks(cols).map(<[_]>::to_vec).collect();
    let mut best: Option<SweepBest> = None;
    let mut best_job = None;
    for (r, row) in cells.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            let Some(v) = *v else { continue };
            let better = best
                .as_ref()
                .is_none_or(|b| if higher { v > b.value } else { v < b.value });
            if better {
                best = Some(SweepBest {
                    x: spec.x.values[c],
                    y: ys[r],
                    value: v,
                });
                best_job = Some(r * cols + c);
            }
        }
    }
    let luck = best_job
        .map(|j| luck(&ran, j, &spec.request, data))
        .unwrap_or_default();
    Ok(SweepResult {
        metric: spec.metric.clone(),
        higher_is_better: higher,
        x_key: spec.x.key.clone(),
        y_key: spec.y.as_ref().map(|a| a.key.clone()),
        x_values: spec.x.values.clone(),
        y_values: spec
            .y
            .as_ref()
            .map(|a| a.values.clone())
            .unwrap_or_default(),
        failed: outcome.iter().filter(|v| v.is_none()).count() as u32,
        runs: outcome.len() as u32,
        trials: outcome.iter().flatten().count() as u32,
        deflated_sharpe: luck.0,
        pbo: luck.1,
        cells,
        best,
    })
}

/// Daily excess returns over the cash yield (`rf[k]` known at the start of day k).
fn excess(r: &[f64], rf: &[f64]) -> Vec<f64> {
    r.iter().zip(rf).map(|(x, f)| x - f / 252.0).collect()
}

/// A successful sweep run: (metric value, calendar, daily returns).
type Ran = Option<(f64, Vec<i64>, Vec<f64>)>;

/// (deflated Sharpe of run `best`, PBO) over the sweep's successful runs. The deflation uses
/// every successful run; PBO only those on the best run's calendar, ranked by Sharpe.
fn luck(
    ran: &[Ran],
    best: usize,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> (Option<f64>, Option<f64>) {
    let irx = data.get("^IRX").map(Vec::as_slice);
    let Some((_, t, _)) = &ran[best] else {
        return (None, None);
    };
    // (job, same calendar as the best run, excess returns)
    let ex: Vec<(usize, bool, Vec<f64>)> = ran
        .iter()
        .enumerate()
        .filter_map(|(j, o)| {
            let (_, tj, r) = o.as_ref()?;
            Some((j, tj == t, excess(r, &rf_series_for(req, tj, irx))))
        })
        .collect();
    let all: Vec<&[f64]> = ex.iter().map(|(_, _, r)| r.as_slice()).collect();
    let mine = &ex.iter().find(|(j, _, _)| *j == best).expect("best ran").2;
    let d = dsr(mine, sharpe_variance(&all), all.len());
    let aligned: Vec<&[f64]> = ex
        .iter()
        .filter(|(_, same, _)| *same)
        .map(|(_, _, r)| r.as_slice())
        .collect();
    let p = pbo(&aligned, pbo_blocks(mine.len()));
    (d, p)
}

// ------------------------------------------------------------------ walk-forward

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct WalkForwardSpec {
    pub request: BacktestRequest,
    pub is_years: f64,
    pub oos_years: f64,
    /// "sharpe" or "calmar", maximised in-sample.
    pub score: String,
    /// Parameters to optimise. Empty: the strategy's standard grid from `bm_backtest::grid`.
    pub axes: Vec<SweepAxis>,
}

impl Default for WalkForwardSpec {
    fn default() -> Self {
        Self {
            request: BacktestRequest::default(),
            is_years: 2.0,
            oos_years: 0.5,
            score: "sharpe".into(),
            axes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WalkForwardFold {
    #[ts(type = "number")]
    pub is_start: i64,
    #[ts(type = "number")]
    pub oos_start: i64,
    #[ts(type = "number")]
    pub oos_end: i64,
    /// Swept parameters picked in-sample (empty = the request's own values).
    #[ts(type = "Record<string, number>")]
    pub chosen: Config,
    pub is_score: f64,
    pub oos_score: f64,
    pub oos_ret: f64,
    pub bench_ret: f64,
    pub default_ret: f64,
    pub oos_trades: u32,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct WalkForwardResult {
    pub score: String,
    pub configs: u32,
    pub folds: Vec<WalkForwardFold>,
    /// Stitched out-of-sample curves, all starting at the initial cash.
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub benchmark: Vec<f64>,
    /// The request's own parameters over the same out-of-sample windows.
    pub default_equity: Vec<f64>,
    pub oos: Stats,
    pub bench: Stats,
    pub default: Stats,
    /// Mean out-of-sample score over mean in-sample score (near 1 = the optimum held up).
    pub efficiency: Option<f64>,
    /// Deflated Sharpe ratio of the stitched out-of-sample run: the chance its true Sharpe beats
    /// what the luckiest of the `configs` tried in each window would show on the same days, the
    /// spread of Sharpes taken across every config over those days. None without spread.
    pub deflated_sharpe: Option<f64>,
    pub folds_profitable: f64,
    pub folds_beat_bench: f64,
    pub notes: Vec<String>,
}

fn grow(start: f64, r: &[f64]) -> Vec<f64> {
    let mut e = start;
    std::iter::once(start)
        .chain(r.iter().map(|x| {
            e *= 1.0 + x;
            e
        }))
        .collect()
}

fn median_price(data: &HashMap<String, Vec<Bar>>, sym: &str, t0: i64, t1: i64) -> f64 {
    let mut px: Vec<f64> = data
        .get(sym)
        .map(|b| {
            b.iter()
                .filter(|x| x.t >= t0 && x.t <= t1)
                .map(|x| x.adj_close)
                .collect()
        })
        .unwrap_or_default();
    px.sort_by(f64::total_cmp);
    px.get(px.len() / 2).copied().unwrap_or(100.0)
}

pub fn walk_forward_run(
    spec: &WalkForwardSpec,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<WalkForwardResult> {
    let score = match spec.score.as_str() {
        "sharpe" => Score::Sharpe,
        "calmar" => Score::Calmar,
        other => return Err(BacktestError::Invalid(format!("unknown score '{other}'"))),
    };
    if !(spec.is_years > 0.0 && spec.oos_years > 0.0) {
        return Err(BacktestError::Invalid(
            "is_years and oos_years must be positive".into(),
        ));
    }
    let base: BacktestResult = run(&spec.request, data)?;
    let t = base.t.clone();
    let id = &spec.request.strategy;
    // The catalog or a generated rule (`gen_0001`...), as `run` resolves it.
    let (info, _) = crate::strategy(id, &HashMap::new())?;

    let cfgs: Vec<Config> = if spec.axes.is_empty() {
        let ctx = GridCtx {
            median_price: median_price(data, &base.symbols[0], t[0], t[t.len() - 1]),
            n_symbols: base.symbols.len(),
        };
        configs(id, &axes(id, ctx))
    } else {
        spec.axes.iter().try_for_each(check_axis)?;
        let ax: Vec<(&str, Vec<f64>)> = spec
            .axes
            .iter()
            .map(|a| (a.key.as_str(), a.values.clone()))
            .collect();
        configs(id, &ax)
    };
    // A rule with no parameters (a generated rule, buy-and-hold) has nothing to refit: its
    // walk-forward is the rule as it is, fold by fold.
    let fixed = info.params.is_empty() && spec.axes.is_empty();
    if cfgs.len() < 2 && !fixed {
        return Err(BacktestError::Invalid(format!(
            "'{id}' has no standard parameter grid: choose parameters to optimise"
        )));
    }
    if cfgs.len() > MAX_WF_CONFIGS {
        return Err(BacktestError::Invalid(format!(
            "{} configurations; the limit is {MAX_WF_CONFIGS}",
            cfgs.len()
        )));
    }
    let fs = folds(&t, spec.is_years, spec.oos_years);
    if fs.is_empty() {
        return Err(BacktestError::Invalid(format!(
            "history too short for {} y in-sample + {} y out-of-sample windows",
            spec.is_years, spec.oos_years
        )));
    }

    // Config 0 is the request itself; the rest override its parameters.
    let mut kept: Vec<&Config> = vec![&cfgs[0]];
    let mut curves = vec![Curve {
        r: returns(&base.equity),
        entries: base.trades.iter().map(|x| x.entry_t).collect(),
    }];
    let runs = par_map(&cfgs[1..], |c| {
        let mut req = spec.request.clone();
        req.params.extend(c.iter().map(|(k, v)| (k.clone(), *v)));
        run(&req, data).ok()
    });
    for (c, res) in cfgs[1..].iter().zip(runs) {
        if let Some(r) = res.filter(|r| r.t.len() == t.len()) {
            curves.push(Curve {
                r: returns(&r.equity),
                entries: r.trades.iter().map(|x| x.entry_t).collect(),
            });
            kept.push(c);
        }
    }

    let rf = rf_series_for(&spec.request, &t, data.get("^IRX").map(Vec::as_slice));
    let rf = &rf[..t.len() - 1];
    let bench = returns(&base.benchmark);
    let wf = walk_forward(&curves, &bench, rf, &t, &fs, score);

    let (mut st, mut rc, mut rb, mut rd) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for f in &fs {
        let (a, b) = f.oos;
        st.extend_from_slice(&t[a + 1..=b]);
        rb.extend_from_slice(&bench[a..b]);
        rd.extend_from_slice(&curves[0].r[a..b]);
    }
    for (f, rec) in fs.iter().zip(&wf.folds) {
        rc.extend_from_slice(&curves[rec.chosen].r[f.oos.0..f.oos.1]);
    }
    let cash = spec.request.initial_cash;
    let first = t[fs[0].oos.0];
    st.insert(0, first);

    // Every config over the same stitched out-of-sample days sets the luck bar for the pick.
    let oos_ex = |r: &[f64]| -> Vec<f64> {
        fs.iter()
            .flat_map(|f| excess(&r[f.oos.0..f.oos.1], &rf[f.oos.0..f.oos.1]))
            .collect()
    };
    let all_ex: Vec<Vec<f64>> = curves.iter().map(|c| oos_ex(&c.r)).collect();
    let all_ref: Vec<&[f64]> = all_ex.iter().map(Vec::as_slice).collect();
    let deflated_sharpe = dsr(
        &excess(&wf.chosen.r, &wf.chosen.rf),
        sharpe_variance(&all_ref),
        curves.len(),
    );

    let nf = wf.folds.len() as f64;
    let mean = |f: &dyn Fn(&crate::walkforward::FoldRecord) -> f64| {
        wf.folds.iter().map(f).sum::<f64>() / nf
    };
    let (is_mean, oos_mean) = (mean(&|f| f.is_score), mean(&|f| f.oos_score));
    let mut notes = vec![format!(
        "{} configurations, {} folds ({} y in-sample, {} y out-of-sample); each fold picks the best {} \
         in-sample and only its out-of-sample returns are kept. Strategy '{}' state at fold edges is \
         the one it would have had running continuously, so switching costs are not charged.",
        kept.len(),
        wf.folds.len(),
        spec.is_years,
        spec.oos_years,
        spec.score,
        info.name
    )];
    if fixed {
        notes.push(format!(
            "'{}' has no parameters, so nothing is refitted: each out-of-sample window is the rule as it is.",
            info.name
        ));
    }
    if kept.len() < cfgs.len() {
        notes.push(format!(
            "{} configurations failed or had a different calendar and were skipped.",
            cfgs.len() - kept.len()
        ));
    }
    Ok(WalkForwardResult {
        score: spec.score.clone(),
        configs: kept.len() as u32,
        folds: fs
            .iter()
            .zip(&wf.folds)
            .map(|(f, r)| WalkForwardFold {
                is_start: t[f.is.0],
                oos_start: t[f.oos.0],
                oos_end: t[f.oos.1],
                chosen: kept[r.chosen].clone(),
                is_score: r.is_score,
                oos_score: r.oos_score,
                oos_ret: r.oos_ret,
                bench_ret: r.bench_ret,
                default_ret: r.default_ret,
                oos_trades: r.oos_trades as u32,
            })
            .collect(),
        t: st,
        equity: grow(cash, &rc),
        benchmark: grow(cash, &rb),
        default_equity: grow(cash, &rd),
        oos: wf.chosen.stats(),
        bench: wf.bench.stats(),
        default: wf.default.stats(),
        efficiency: (is_mean.abs() > 1e-9).then(|| oos_mean / is_mean),
        deflated_sharpe,
        folds_profitable: mean(&|f| f64::from(f.oos_ret > 0.0)),
        folds_beat_bench: mean(&|f| f64::from(f.oos_ret > f.bench_ret)),
        notes,
    })
}
