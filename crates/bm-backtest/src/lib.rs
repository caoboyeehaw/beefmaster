//! Event-driven daily backtester and strategy catalog.
//!
//! * Signals are computed at the close of bar `t` from bars `0..=t` only and fill at the
//!   open of bar `t+1` (adjusted OHLC, commission + slippage). See `engine`.
//! * Options strategies price legs with `bm-options` from a vol model and mark results
//!   `synthetic_option_prices`.
//! * Every result carries a buy-and-hold benchmark curve.

mod analytics;
mod engine;
pub mod grid;
pub mod indicators;
mod metrics;
mod montecarlo;
mod optcost;
mod optmodel;
mod risk;
mod robust;
mod source;
pub mod stats;
mod strategies;
mod types;
pub mod walkforward;

pub use analytics::{
    Analytics, BenchmarkStats, Distribution, DrawdownPeriod, MonthlyReturn, TradeStats,
    YearlyReturn,
};
pub use engine::{BarContext, Bars, ComboView, LegSpec, OpenCombo, Params, Sizing, Strategy};
pub use montecarlo::{monte_carlo, DdProb, McMode, McResult, McSpec};
pub use optcost::VIX_TERM;
pub use robust::{
    sweep, walk_forward_run, SweepAxis, SweepBest, SweepResult, SweepSpec, WalkForwardFold,
    WalkForwardResult, WalkForwardSpec,
};
pub use source::{source_files, strategy_span, SourceFile, StrategySpan};
pub use strategies::catalog;
/// The generated rules (`gen_0001`...): not in [`catalog`], resolved by [`strategy`] after it.
pub use strategies::generated::{
    generated_specs, spec_by_id as generated_spec, Entry as GenEntry, GenSpec,
};
pub use types::{
    BacktestError, BacktestRequest, BacktestResult, Metrics, ParamSpec, Rebalance, Result,
    RiskControls, SizingMode, StrategyCategory, StrategyInfo, TradeRecord,
};

use bm_core::Bar;
use std::collections::HashMap;

/// Metrics of an equity curve: `rf` is the annual cash yield at each bar (daily excess return
/// uses the prior bar's yield), `exposure` the fraction of bars holding a position.
pub fn compute_metrics(
    equity: &[f64],
    rf: &[f64],
    t: &[i64],
    trades: &[TradeRecord],
    exposure: f64,
) -> Metrics {
    metrics::compute(equity, rf, t, trades, exposure)
}

/// `base` with its equity curve replaced (same dates, same benchmark): metrics, drawdown and
/// analytics are recomputed. Used by blends that move capital between whole strategies.
pub fn with_equity(
    base: &BacktestResult,
    equity: Vec<f64>,
    rf: &[f64],
    trades: Vec<TradeRecord>,
    exposure: f64,
) -> Result<BacktestResult> {
    if equity.len() != base.t.len() || rf.len() != base.t.len() || equity.is_empty() {
        return Err(BacktestError::Invalid(
            "equity, cash yield and dates differ in length".into(),
        ));
    }
    let mut r = base.clone();
    r.metrics = metrics::compute(&equity, rf, &base.t, &trades, exposure);
    r.drawdown = metrics::drawdown(&equity);
    r.analytics = analytics::compute(&equity, &base.benchmark, rf, &base.t, &trades);
    r.equity = equity;
    r.trades = trades;
    Ok(r)
}

/// Run a catalog strategy over daily bars keyed by symbol.
pub fn run(req: &BacktestRequest, data: &HashMap<String, Vec<Bar>>) -> Result<BacktestResult> {
    let (info, mut strat) = strategies::resolve(&req.strategy, &req.params)?;
    let universe = universe_for(req, &info)?;
    let params = engine_params(&info, &req.params);
    engine::execute(req, &info, strat.as_mut(), &params, &universe, data)
}

/// A catalog strategy object with validated parameters, for callers that drive the engine
/// themselves through [`run_strategy`] (blends and pool sleeves).
pub fn strategy(
    id: &str,
    overrides: &HashMap<String, f64>,
) -> Result<(StrategyInfo, Box<dyn Strategy>)> {
    strategies::resolve(id, overrides)
}

/// Symbols to trade: the request's (within the strategy's limits) or the defaults.
fn universe_for(req: &BacktestRequest, info: &StrategyInfo) -> Result<Vec<String>> {
    if req.symbols.is_empty() {
        return Ok(info.required_symbols.clone());
    }
    let (min, max) = (info.min_symbols as usize, info.max_symbols as usize);
    if req.symbols.len() < min {
        return Err(BacktestError::Invalid(format!(
            "'{}' needs at least {min} symbols",
            info.id
        )));
    }
    let mut seen = Vec::new();
    for s in req.symbols.iter().take(max) {
        if !seen.contains(s) {
            seen.push(s.clone());
        }
    }
    Ok(seen)
}

fn engine_params(info: &StrategyInfo, overrides: &HashMap<String, f64>) -> Params {
    Params(
        info.params
            .iter()
            .map(|p| {
                (
                    p.key.clone(),
                    overrides.get(&p.key).copied().unwrap_or(p.default),
                )
            })
            .collect(),
    )
}

/// Run an arbitrary strategy object (used by tests and by callers with custom strategies).
pub fn run_strategy(
    req: &BacktestRequest,
    strat: &mut dyn Strategy,
    universe: &[String],
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult> {
    let info = strat.info();
    let params = engine_params(&info, &req.params);
    engine::execute(req, &info, strat, &params, universe, data)
}

#[cfg(test)]
mod tests;
