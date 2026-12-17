use crate::analytics::Analytics;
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

/// How stock weights asked for by a strategy are turned into positions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SizingMode {
    /// The strategy's own weight, capped by `max_position_pct`.
    #[default]
    Fixed,
    /// Weight scaled by `target_vol_pct` over the symbol's trailing realised vol (never above
    /// the strategy's weight: no leverage), then capped.
    VolTarget,
}

/// How often the stock orders a strategy queues are allowed to reach the market.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Rebalance {
    #[default]
    Daily,
    /// Last bar of each week.
    Weekly,
    /// Last bar of each month.
    Monthly,
}

/// Position sizing and exit overrides applied by the engine on top of any strategy. The defaults
/// change nothing. Percent fields are in percent (10 = 10%). Option combos are not affected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct RiskControls {
    pub sizing: SizingMode,
    /// Annualised vol target for `VolTarget`.
    pub target_vol_pct: f64,
    /// Trailing bars of realised vol for `VolTarget`.
    pub vol_window: u32,
    /// Cap on any one stock position, percent of equity.
    pub max_position_pct: f64,
    /// Exit when the close is this far below the average entry price.
    pub stop_loss_pct: Option<f64>,
    /// Exit when the close is this far above the average entry price.
    pub take_profit_pct: Option<f64>,
    /// Exit when the close is this far below the highest close since entry.
    pub trailing_stop_pct: Option<f64>,
    pub rebalance: Rebalance,
}

impl Default for RiskControls {
    fn default() -> Self {
        Self {
            sizing: SizingMode::Fixed,
            target_vol_pct: 15.0,
            vol_window: 20,
            max_position_pct: 100.0,
            stop_loss_pct: None,
            take_profit_pct: None,
            trailing_stop_pct: None,
            rebalance: Rebalance::Daily,
        }
    }
}

impl RiskControls {
    pub(crate) fn validate(&self) -> Result<()> {
        let bad = |key: &str, reason: &str| {
            Err(BacktestError::InvalidParam {
                key: key.into(),
                reason: reason.into(),
            })
        };
        if !(self.max_position_pct.is_finite()
            && self.max_position_pct > 0.0
            && self.max_position_pct <= 100.0)
        {
            return bad("max_position_pct", "must be in (0, 100]");
        }
        if !(self.target_vol_pct.is_finite() && self.target_vol_pct > 0.0) {
            return bad("target_vol_pct", "must be positive");
        }
        if !(2..=504).contains(&self.vol_window) {
            return bad("vol_window", "must be 2..=504 bars");
        }
        for (key, v, max) in [
            ("stop_loss_pct", self.stop_loss_pct, 99.9),
            ("trailing_stop_pct", self.trailing_stop_pct, 99.9),
            ("take_profit_pct", self.take_profit_pct, 1000.0),
        ] {
            if v.is_some_and(|x| !(x.is_finite() && x > 0.0 && x <= max)) {
                return bad(key, &format!("must be above 0 and at most {max}"));
            }
        }
        Ok(())
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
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
    /// Square-root market impact per stock fill, on top of `slippage_bps`: the fill pays
    /// `impact x daily sigma x sqrt(order dollars / average daily dollar volume)`, both from
    /// the 20 bars before the fill (capped at 10% of price). 0 = off (the default, so earlier
    /// results are unchanged); 1.0 is a common conservative setting. Big orders in thin names
    /// cost more than the flat slippage says; no volume history means no impact is charged.
    pub impact: f64,
    /// Option commission per contract.
    pub option_commission: f64,
    /// Option half-spread: max($0.025, this fraction of mid).
    pub option_half_spread_pct: f64,
    /// Benchmark symbol for the buy-and-hold curve (default SPY if present, else first symbol).
    pub benchmark: Option<String>,
    /// Sizing, stops and rebalance frequency (defaults change nothing).
    pub risk: RiskControls,
    /// Realistic option costs (off by default, so earlier results are unchanged). On, each
    /// option fill pays a share of a full bid-ask spread that depends on |delta|, days to
    /// expiry and the VIX level (index ETFs at a quarter of a single name's spread, never below
    /// one tick), instead of `option_half_spread_pct`; SPY's ATM vol follows the VIX term
    /// structure (`^VIX9D` / `^VIX` / `^VIX3M` / `^VIX6M`, whichever are loaded) by tenor; and
    /// cash earns `^IRX` converted from a discount rate to a bond-equivalent yield.
    pub realistic_option_costs: bool,
    /// With `realistic_option_costs`: the share of the full spread paid, measured from the
    /// favourable side of the quote (0.5 = mid, 1.0 = the far side). None = by leg count, after
    /// ORATS's backtests: 0.75 for one leg, 0.65 for two, 0.58 for three, 0.53 for four or more.
    pub option_fill_fraction: Option<f64>,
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
            impact: 0.0,
            option_commission: 0.65,
            option_half_spread_pct: 0.025,
            benchmark: None,
            risk: RiskControls::default(),
            realistic_option_costs: false,
            option_fill_fraction: None,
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
    /// Standard error of `sharpe`, annualised, allowing for skew and fat tails (Mertens 2002).
    /// None when the Sharpe is undefined (fewer than two days or no spread).
    #[serde(default)]
    pub sharpe_se: Option<f64>,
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
    /// Buy-and-hold of the traded symbols (equal weight), as if bought at the start; empty
    /// when the symbols are just the benchmark.
    #[serde(default)]
    pub hold: Vec<f64>,
    /// Drawdown from the running peak, positive fractions.
    pub drawdown: Vec<f64>,
    pub metrics: Metrics,
    pub benchmark_metrics: Metrics,
    pub trades: Vec<TradeRecord>,
    pub notes: Vec<String>,
    pub analytics: Analytics,
    /// Allocating blends only: the effective number of independent bets the split held
    /// (bm-blend `cluster::effective_bets`, averaged over the invested closes); absent elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub effective_bets: Option<f64>,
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
