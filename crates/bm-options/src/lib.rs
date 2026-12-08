//! Option pricing and risk analytics.
//!
//! * European: Black-Scholes-Merton with continuous dividend yield `q`.
//! * American: Cox-Ross-Rubinstein binomial tree (300/301 steps averaged to damp
//!   odd/even oscillation); an American call with `q == 0` is priced as European.
//! * Greeks: `theta` per calendar day, `vega` per 1 vol point, `rho` per 1% rate.
//!   European Greeks are analytic; American Greeks are central finite differences.
//! * [`risk_profile`] values a multi-leg position at expiry and at a forward date.

mod pricing;
mod risk;

pub use bm_core::OptionRight;
pub use pricing::{implied_vol, norm_cdf, price};
pub use risk::risk_profile;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Calendar days per year used to convert `expiry_days` to years.
pub const DAYS_PER_YEAR: f64 = 365.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Style {
    European,
    American,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PricingInput {
    pub spot: f64,
    pub strike: f64,
    /// Time to expiry in years.
    pub t_years: f64,
    /// Continuously compounded risk-free rate (decimal).
    pub rate: f64,
    /// Continuous dividend yield (decimal).
    pub div_yield: f64,
    /// Annualised volatility (decimal).
    pub vol: f64,
    pub right: OptionRight,
    pub style: Style,
}

/// Option value and sensitivities per one share/unit of the option.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Greeks {
    pub price: f64,
    pub delta: f64,
    pub gamma: f64,
    /// Per calendar day.
    pub theta: f64,
    /// Per 1 vol point (0.01 of vol).
    pub vega: f64,
    /// Per 1% (0.01) change in the rate.
    pub rho: f64,
}

/// One leg of a strategy.
///
/// * Option leg: `right = Some(..)`, `qty` is signed **contracts** (x100 multiplier),
///   `premium` is the per-share price paid (long) or received (short) at entry.
/// * Stock leg: `right = None`, `qty` is signed **shares**, `premium` is the entry
///   price per share; `strike`, `expiry_days` and `vol` are ignored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Leg {
    pub right: Option<OptionRight>,
    pub strike: f64,
    /// Calendar days until the option expires.
    pub expiry_days: f64,
    pub qty: f64,
    pub premium: f64,
    /// Volatility used to value the leg before expiry (decimal).
    pub vol: f64,
}

/// P&L in dollars. `max_loss` is the worst P&L over all terminal prices (negative
/// for a loss). `None` for `max_profit`/`max_loss` means unbounded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RiskProfile {
    pub spots: Vec<f64>,
    /// P&L when the nearest expiry is reached (later legs valued with BSM).
    pub pl_expiry: Vec<f64>,
    /// P&L after `days_forward` days (BSM European valuation).
    pub pl_today: Vec<f64>,
    pub max_profit: Option<f64>,
    pub max_loss: Option<f64>,
    pub breakevens: Vec<f64>,
    /// Probability of profit at the nearest expiry under a lognormal terminal price.
    pub pop: f64,
    /// Position totals in dollars (price = current position value, delta in shares, ...).
    pub net_greeks: Greeks,
}

#[cfg(test)]
mod tests;
