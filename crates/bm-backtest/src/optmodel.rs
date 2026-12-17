//! Synthetic option pricing for backtests (no free historical chains exist).
//!
//! ATM vol is 0.9 x `^VIX` for SPY when the VIX series is supplied, otherwise
//! 1.1 x trailing 20-day realised vol. A quadratic skew in standardised moneyness
//! is applied per strike. Prices are European BSM from `bm-options`. With
//! `BacktestRequest::realistic_option_costs` on, SPY's ATM vol follows the VIX term structure
//! by tenor and spreads come from `optcost`.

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
    /// Cash yield known at bar `i`: `^IRX` (percent) or a 2% default. `^IRX` is a discount
    /// rate; with realistic option costs on it is converted to a bond-equivalent yield.
    pub(crate) fn rate(&self, i: usize) -> f64 {
        match self.aux.get("^IRX").map(|v| v[i]) {
            Some(y) if y.is_finite() => {
                let d = (y / 100.0).clamp(0.0, 0.25);
                if self.realistic_options {
                    crate::optcost::bill_bey(d)
                } else {
                    d
                }
            }
            _ => DEFAULT_RATE,
        }
    }

    /// At-the-money implied vol model for `sym` and an option `t_years` from expiry, using
    /// data up to and including bar `i`. The tenor matters only with realistic option costs
    /// on, for SPY, where the VIX term structure is interpolated in total variance.
    pub(crate) fn atm_vol(&self, sym: &str, i: usize, t_years: f64) -> f64 {
        if sym == "SPY" {
            // In VIX points, as the index prints.
            let vix = if self.realistic_options {
                crate::optcost::term_vol(&self.aux, i, t_years).map(|v| v * 100.0)
            } else {
                None
            };
            let vix = vix.or_else(|| self.aux.get("^VIX").map(|v| v[i]).filter(|v| v.is_finite()));
            if let Some(v) = vix {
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

/// Standardised moneyness beyond which the smile stops steepening. The quadratic is only a
/// sensible fit near the money; unclamped, a strike far out of the money on a short expiry
/// (x of -10 or worse) gets a vol of several hundred percent, which makes delta non-monotonic
/// in strike, so `strike_for_delta` picks absurd strikes (a "15-delta" put at 65% of spot).
const SKEW_X_MAX: f64 = 3.0;

/// ATM vol below which the smile is scaled down in proportion. At low vol a given dollar move
/// is many standardised units, so the full smile is steep enough per dollar of strike that
/// option prices stop being monotonic in strike: a call spread could be marked above its width
/// (up to ~40% above at 6% vol and 60 days). Scaling the smile by `atm / SKEW_FULL_VOL` below
/// this level removes the arbitrage (worst slope excess 0.4%, checked by a test), at the cost
/// of a flatter smile for quiet underlyings.
const SKEW_FULL_VOL: f64 = 0.2;

/// Vol at `strike` given the ATM vol.
pub(crate) fn skew_vol(spot: f64, strike: f64, t_years: f64, atm: f64, rate: f64) -> f64 {
    if t_years <= 0.0 {
        return atm;
    }
    let fwd = spot * ((rate - DIV_YIELD) * t_years).exp();
    let x = ((strike / fwd).ln() / (atm * t_years.sqrt())).clamp(-SKEW_X_MAX, SKEW_X_MAX);
    let scale = (atm / SKEW_FULL_VOL).min(1.0);
    (atm + scale * (SKEW_SLOPE * x + SKEW_CURVE * x * x)).clamp(0.05, 3.0)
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

/// Model delta of one option (calls 0 to 1, puts -1 to 0).
pub(crate) fn delta(
    right: OptionRight,
    spot: f64,
    strike: f64,
    t: f64,
    atm: f64,
    rate: f64,
) -> f64 {
    price(&input(right, spot, strike, t, atm, rate)).delta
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

#[cfg(test)]
mod tests {
    use super::*;
    use OptionRight::{Call, Put};

    const GRID: usize = 400;

    fn delta_at(right: OptionRight, spot: f64, k: f64, t: f64, atm: f64) -> f64 {
        price(&input(right, spot, k, t, atm, 0.02)).delta.abs()
    }

    /// |delta| must fall as the strike moves away from the money, or the bisection in
    /// `strike_for_delta` is meaningless.
    #[test]
    fn delta_is_monotonic_in_strike_for_every_vol_and_expiry() {
        let spot = 100.0;
        for atm in [0.08, 0.12, 0.2, 0.5, 1.0] {
            for days in [7.0, 14.0, 30.0, 90.0] {
                let t = days / 365.0;
                let (mut prev_c, mut prev_p) = (f64::INFINITY, 0.0);
                for i in 0..=GRID {
                    let k = spot * (0.3 + 1.7 * i as f64 / GRID as f64);
                    let (dc, dp) = (
                        delta_at(Call, spot, k, t, atm),
                        delta_at(Put, spot, k, t, atm),
                    );
                    assert!(
                        dc <= prev_c + 1e-9,
                        "call delta rose at K={k} atm={atm} {days}d"
                    );
                    assert!(
                        dp >= prev_p - 1e-9,
                        "put delta fell at K={k} atm={atm} {days}d"
                    );
                    (prev_c, prev_p) = (dc, dp);
                }
            }
        }
    }

    /// A vertical spread can never be worth more than its width (discounted): call price must
    /// fall and put price rise with strike, at every vol and expiry the model produces.
    #[test]
    fn vertical_spreads_never_exceed_their_width() {
        let spot = 100.0;
        for atm in [0.06, 0.08, 0.12, 0.2, 0.35, 0.6, 1.0] {
            for days in [3.0, 7.0, 14.0, 30.0, 60.0, 120.0, 200.0] {
                let t = days / 365.0;
                let df = (-0.02f64 * t).exp();
                let px = |right, i: usize| {
                    let k = spot * (0.3 + 1.7 * i as f64 / 3000.0);
                    (k, price(&input(right, spot, k, t, atm, 0.02)).price)
                };
                for i in 1..=3000 {
                    let ((k0, c0), (k1, c1)) = (px(Call, i - 1), px(Call, i));
                    let ((_, p0), (_, p1)) = (px(Put, i - 1), px(Put, i));
                    let dk = k1 - k0;
                    assert!(
                        (c0 - c1) / dk <= df + 0.01 && (p1 - p0) / dk <= df + 0.01,
                        "vertical spread over its width at K={k1:.1} atm={atm} {days}d"
                    );
                }
            }
        }
    }

    #[test]
    fn short_dated_low_delta_strikes_stay_near_the_money() {
        // Before the clamp: a 14-day 15-delta put on a 12% vol underlying landed at 65% of spot.
        for (right, target, lo, hi) in [(Put, 0.15, 0.80, 0.995), (Call, 0.15, 1.005, 1.20)] {
            for days in [14.0, 30.0, 45.0] {
                let k = strike_for_delta(right, 100.0, days / 365.0, 0.12, 0.02, target);
                assert!(
                    (lo * 100.0..=hi * 100.0).contains(&k),
                    "{right:?} {target} delta {days}d struck at {k}"
                );
            }
        }
    }
}
