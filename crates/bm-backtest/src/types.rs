use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum StrategyCategory {
    Equity,
    Options,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParamSpec {
    pub key: String,
    pub label: String,
    pub default: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StrategyInfo {
    pub id: String,
    pub name: String,
    pub category: StrategyCategory,
    /// Academic or practitioner source.
    pub citation: String,
    pub description: String,
    pub params: Vec<ParamSpec>,
    /// Default symbols; a request may substitute its own (see `min_symbols`/`max_symbols`).
    pub required_symbols: Vec<String>,
    /// Index series used when present in the data (`^VIX` for option vol, `^IRX` for cash yield).
    pub optional_symbols: Vec<String>,
    pub min_symbols: u32,
    pub max_symbols: u32,
    /// True when option prices are model prices (no free historical chains exist).
    pub synthetic_options: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct BacktestRequest {
    /// Catalog id.
    pub strategy: String,
    /// Overrides the strategy's default symbols when non-empty.
    pub symbols: Vec<String>,
    /// Overrides of the strategy's parameter defaults.
    #[ts(type = "Record<string, number>")]
    pub params: HashMap<String, f64>,
    /// First trading time (unix s); earlier bars are warm-up history only.
    #[ts(type = "number | null")]
    pub start: Option<i64>,
    #[ts(type = "number | null")]
    pub end: Option<i64>,
    pub initial_cash: f64,
    /// Stock commission, basis points of notional.
    pub commission_bps: f64,
    /// Stock slippage per side, basis points.
    pub slippage_bps: f64,
    /// Option commission per contract.
    pub option_commission: f64,
    /// Option half-spread: max($0.025, this fraction of mid).
    pub option_half_spread_pct: f64,
    /// Benchmark symbol for the buy-and-hold curve (default SPY if present, else first symbol).
    pub benchmark: Option<String>,
}

impl Default for BacktestRequest {
    fn default() -> Self {
        Self {
            strategy: String::new(),
            symbols: Vec::new(),
            params: HashMap::new(),
            start: None,
            end: None,
            initial_cash: 100_000.0,
            commission_bps: 0.0,
            slippage_bps: 2.0,
            option_commission: 0.65,
            option_half_spread_pct: 0.025,
            benchmark: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Metrics {
    pub total_return: f64,
    /// Annualised over calendar days.
    pub cagr: f64,
    /// Annualised stdev of daily returns.
    pub vol: f64,
    /// Excess over the cash yield, annualised (252 days).
    pub sharpe: f64,
    pub sortino: f64,
    /// Positive fraction, e.g. 0.23 = -23%.
    pub max_drawdown: f64,
    pub calmar: f64,
    /// None when there are no trades.
    pub win_rate: Option<f64>,
    /// None when there are no losing trades.
    pub profit_factor: Option<f64>,
    /// Fraction of bars holding any position.
    pub exposure: f64,
    pub trades: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeRecord {
    pub symbol: String,
    /// "long" for stock, the option combo tag otherwise.
    pub label: String,
    #[ts(type = "number")]
    pub entry_t: i64,
    #[ts(type = "number")]
    pub exit_t: i64,
    pub pnl: f64,
    /// pnl over capital at risk.
    pub ret: f64,
    /// Still open at the end of the data (marked at the last close).
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BacktestResult {
    pub strategy: String,
    pub name: String,
    pub symbols: Vec<String>,
    pub benchmark_symbol: String,
    /// Option legs were priced with a model, not historical quotes.
    pub synthetic_option_prices: bool,
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub benchmark: Vec<f64>,
    /// Drawdown from the running peak, positive fractions.
    pub drawdown: Vec<f64>,
    pub metrics: Metrics,
    pub benchmark_metrics: Metrics,
    pub trades: Vec<TradeRecord>,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum BacktestError {
    #[error("unknown strategy '{0}'")]
    UnknownStrategy(String),
    #[error("missing price data for '{0}'")]
    MissingData(String),
    #[error("invalid parameter '{key}': {reason}")]
    InvalidParam { key: String, reason: String },
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, BacktestError>;
