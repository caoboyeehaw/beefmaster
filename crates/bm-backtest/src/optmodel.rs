//! Synthetic option pricing for backtests (no free historical chains exist).
//!
//! ATM vol is 0.9 x `^VIX` for SPY when the VIX series is supplied, otherwise
//! 1.1 x trailing 20-day realised vol. A quadratic skew in standardised moneyness
//! is applied per strike. Prices are European BSM from `bm-options`.

use crate::engine::Market;
use crate::indicators::stdev_sample;
use bm_core::OptionRight;
use bm_options::{price, PricingInput, Style};

pub(crate) const DIV_YIELD: f64 = 0.015;
const SKEW_SLOPE: f64 = -0.06;
const SKEW_CURVE: f64 = 0.01;
const DEFAULT_RATE: f64 = 0.02;
const VIX_TO_ATM: f64 = 0.9;
const RV_MULT: f64 = 1.1;
const RV_WINDOW: usize = 20;

impl Market {
    /// Cash yield known at bar `i`: `^IRX` (percent) or a 2% default.
    pub(crate) fn rate(&self, i: usize) -> f64 {
        match self.aux.get("^IRX").map(|v| v[i]) {
            Some(y) if y.is_finite() => (y / 100.0).clamp(0.0, 0.25),
            _ => DEFAULT_RATE,
        }
    }

    /// At-the-money implied vol model for `sym` using data up to and including bar `i`.
    pub(crate) fn atm_vol(&self, sym: &str, i: usize) -> f64 {
        if sym == "SPY" {
            if let Some(v) = self.aux.get("^VIX").map(|v| v[i]).filter(|v| v.is_finite()) {
                return (VIX_TO_ATM * v / 100.0).clamp(0.05, 2.0);
            }
        }
        let Some(s) = self.series.get(sym) else {
            return 0.2;
        };
        if i < RV_WINDOW {
            return 0.2;
        }
        let logs: Vec<f64> = s.c[i - RV_WINDOW..=i]
            .windows(2)
            .map(|w| (w[1] / w[0]).ln())
            .collect();
        (RV_MULT * stdev_sample(&logs) * 252f64.sqrt()).clamp(0.05, 2.0)
    }
}

/// Vol at `strike` given the ATM vol.
pub(crate) fn skew_vol(spot: f64, strike: f64, t_years: f64, atm: f64, rate: f64) -> f64 {
    if t_years <= 0.0 {
        return atm;
    }
    let fwd = spot * ((rate - DIV_YIELD) * t_years).exp();
    let x = (strike / fwd).ln() / (atm * t_years.sqrt());
    (atm + SKEW_SLOPE * x + SKEW_CURVE * x * x).clamp(0.05, 3.0)
}

fn input(right: OptionRight, spot: f64, strike: f64, t: f64, atm: f64, rate: f64) -> PricingInput {
    PricingInput {
        spot,
        strike,
        t_years: t,
        rate,
        div_yield: DIV_YIELD,
        vol: skew_vol(spot, strike, t, atm, rate),
        right,
        style: Style::European,
    }
}

pub(crate) fn mid_price(
    right: OptionRight,
    spot: f64,
    strike: f64,
    t: f64,
    atm: f64,
    rate: f64,
) -> f64 {
    price(&input(right, spot, strike, t, atm, rate)).price
}

/// Unrounded strike whose absolute delta is `target`.
pub(crate) fn strike_for_delta(
    right: OptionRight,
    spot: f64,
    t: f64,
    atm: f64,
    rate: f64,
    target: f64,
) -> f64 {
    let (mut lo, mut hi) = (spot * 0.3, spot * 2.0);
    for _ in 0..60 {
        let k = 0.5 * (lo + hi);
        let d = price(&input(right, spot, k, t, atm, rate)).delta.abs();
        // |delta| falls with strike for calls and rises with strike for puts.
        let too_high = match right {
            OptionRight::Call => d > target,
            OptionRight::Put => d < target,
        };
        if too_high {
            lo = k;
        } else {
            hi = k;
        }
    }
    0.5 * (lo + hi)
}

/// Round to the listed strike grid.
pub(crate) fn round_strike(k: f64) -> f64 {
    let step = if k < 25.0 { 0.5 } else { 1.0 };
    ((k / step).round() * step).max(step)
}

pub(crate) fn intrinsic(right: OptionRight, spot: f64, strike: f64) -> f64 {
    match right {
        OptionRight::Call => (spot - strike).max(0.0),
        OptionRight::Put => (strike - spot).max(0.0),
    }
}
