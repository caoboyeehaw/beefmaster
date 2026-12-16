//! Realistic option costs (`BacktestRequest::realistic_option_costs`, off by default).
//!
//! Three pieces, each anchored to published figures (see the research notes in
//! `docs/research-dump` and the README's backtesting section):
//!
//! - **Spreads.** The full bid-ask width as a share of mid depends on |delta| and days to
//!   expiry (Christoffersen, Goyenko, Jacobs & Karoui, RFS 2018, Table 2, tightened toward the
//!   2020 CFA Institute figures), on the underlying (index ETFs quote far tighter than single
//!   names) and on the VIX level (spreads widen in stress). It never falls below one tick:
//!   $0.01 under $3 and $0.05 from $3 (Penny Interval Program), $0.01 at every price for SPY,
//!   QQQ and IWM. A fill pays `k` of the width measured from the favourable side of the quote,
//!   i.e. `(k - 0.5) x width` past mid, with `k` from ORATS's backtest rule by leg count.
//! - **ATM vol by tenor.** Cboe's 9-, 30-, 93- and 182-day vol indices interpolated linearly
//!   in total variance (`sigma^2 x T`), flat outside 9 to 182 days.
//! - **Cash yield.** `^IRX` is the 13-week bill discount rate; the bond-equivalent yield is
//!   `365 d / (360 - 91 d)` (TreasuryDirect).

use crate::engine::Market;
use crate::types::{BacktestError, BacktestRequest, Result};
use std::collections::HashMap;

/// Vol indices of the VIX term structure and their tenors in calendar days.
pub const VIX_TERM: [(&str, f64); 4] = [
    ("^VIX9D", 9.0),
    ("^VIX", 30.0),
    ("^VIX3M", 93.0),
    ("^VIX6M", 182.0),
];

/// Underlyings whose options quote in pennies at every price and trade with index-ETF
/// liquidity. Anything else is priced as a liquid large-cap single name.
const INDEX_CLASS: [&str; 7] = ["SPY", "QQQ", "IWM", "DIA", "SPX", "XSP", "^SPX"];
/// Of those, the classes that trade in $0.01 at all prices.
const PENNY_ALL: [&str; 3] = ["SPY", "QQQ", "IWM"];

/// Spread multiplier for index ETFs relative to a large-cap single name.
const INDEX_FACTOR: f64 = 0.25;
/// VIX level at which the regime multiplier is 1, and its clamp.
const VIX_NORMAL: f64 = 18.0;
const REGIME_MIN: f64 = 0.8;
const REGIME_MAX: f64 = 2.0;

/// Full spread over mid for a large-cap single name by |delta| bucket, at 21 to 70 days.
fn delta_base(abs_delta: f64) -> f64 {
    match abs_delta {
        d if d >= 0.625 => 0.025,
        d if d >= 0.375 => 0.06,
        d if d >= 0.125 => 0.15,
        _ => 0.30,
    }
}

/// Days-to-expiry multiplier: short-dated quotes are wider relative to their premium.
fn dte_factor(days: f64) -> f64 {
    match days {
        d if d <= 7.0 => 1.5,
        d if d <= 20.0 => 1.25,
        d if d <= 70.0 => 1.0,
        d if d <= 180.0 => 0.7,
        _ => 0.6,
    }
}

/// Spreads widen with the VIX: `clamp(VIX / 18, 0.8, 2.0)`, or 1 with no VIX.
fn regime_factor(vix: Option<f64>) -> f64 {
    match vix {
        Some(v) if v.is_finite() && v > 0.0 => (v / VIX_NORMAL).clamp(REGIME_MIN, REGIME_MAX),
        _ => 1.0,
    }
}

/// Minimum quote increment for an option on `sym` quoted at `mid`.
pub(crate) fn tick(sym: &str, mid: f64) -> f64 {
    if PENNY_ALL.contains(&sym) || mid < 3.0 {
        0.01
    } else {
        0.05
    }
}

/// Full bid-ask width in dollars per share for one option leg.
pub(crate) fn full_spread(sym: &str, mid: f64, abs_delta: f64, days: f64, vix: Option<f64>) -> f64 {
    let class = if INDEX_CLASS.contains(&sym) {
        INDEX_FACTOR
    } else {
        1.0
    };
    let rel = delta_base(abs_delta) * dte_factor(days) * class * regime_factor(vix);
    (rel * mid.max(0.0)).max(tick(sym, mid))
}

/// ORATS's share of the width paid by a combo of `legs` legs: 0.75 for one, 0.53 for four
/// or more (2 and 3 interpolated).
pub(crate) fn orats_fraction(legs: usize) -> f64 {
    match legs {
        0 | 1 => 0.75,
        2 => 0.65,
        3 => 0.58,
        _ => 0.53,
    }
}

/// Dollars past mid that one leg's fill pays: `(k - 0.5) x full spread`.
pub(crate) fn leg_cost(full: f64, k: f64) -> f64 {
    (k - 0.5).max(0.0) * full
}

/// Bond-equivalent yield of a 13-week bill bought at discount rate `d` (a fraction).
pub(crate) fn bill_bey(d: f64) -> f64 {
    365.0 * d / (360.0 - 91.0 * d)
}

/// Variance-swap vol (a fraction) at `t_years`, interpolated linearly in total variance
/// between the term-structure indices that have a value at bar `i`, flat outside the first
/// and last. None when none of them does.
pub(crate) fn term_vol(aux: &HashMap<String, Vec<f64>>, i: usize, t_years: f64) -> Option<f64> {
    let pts: Vec<(f64, f64)> = VIX_TERM
        .iter()
        .filter_map(|(name, days)| {
            let v = *aux.get(*name)?.get(i)?;
            (v.is_finite() && v > 0.0).then_some((days / 365.0, v / 100.0))
        })
        .collect();
    interpolate(&pts, t_years)
}

/// Total-variance interpolation over `(tenor in years, vol)` points sorted by tenor.
pub(crate) fn interpolate(pts: &[(f64, f64)], t: f64) -> Option<f64> {
    let (first, last) = (pts.first()?, pts.last()?);
    if t <= first.0 {
        return Some(first.1);
    }
    if t >= last.0 {
        return Some(last.1);
    }
    let k = pts.iter().position(|p| p.0 >= t)?;
    let ((ta, va), (tb, vb)) = (pts[k - 1], pts[k]);
    let (wa, wb) = (va * va * ta, vb * vb * tb);
    let w = (wa + (wb - wa) * (t - ta) / (tb - ta)).max(0.0);
    Some((w / t).sqrt())
}

pub(crate) fn validate(req: &BacktestRequest) -> Result<()> {
    match req.option_fill_fraction {
        Some(k) if !(k.is_finite() && (0.5..=1.0).contains(&k)) => {
            Err(BacktestError::InvalidParam {
                key: "option_fill_fraction".into(),
                reason: "must be in [0.5, 1] (0.5 = mid, 1 = the far side of the quote)".into(),
            })
        }
        _ => Ok(()),
    }
}

/// Result notes for realistic option costs (when on) and for the cash yield's fallback.
pub(crate) fn notes(
    req: &BacktestRequest,
    m: &Market,
    options: bool,
    universe: &[String],
    start: usize,
) -> Vec<String> {
    let mut out = Vec::new();
    if req.realistic_option_costs && options {
        let k = match req.option_fill_fraction {
            Some(k) => format!("{k:.2}"),
            None => "0.75 (one leg) to 0.53 (four legs)".to_string(),
        };
        out.push(format!(
            "Realistic option costs: each fill pays {k} of a full bid-ask spread set by |delta|, days to \
             expiry and ^VIX (index ETFs at a quarter of a single name's width, other names priced as liquid \
             large caps, never below one tick), instead of the flat half-spread."
        ));
        if !m.aux.contains_key("^VIX") {
            out.push("^VIX not supplied: option spreads assume a normal VIX level.".to_string());
        }
        if universe.iter().any(|s| s == "SPY") {
            let loaded: Vec<&str> = VIX_TERM
                .iter()
                .map(|(n, _)| *n)
                .filter(|n| m.aux.contains_key(*n))
                .collect();
            out.push(if loaded.len() > 1 {
                format!(
                    "SPY's ATM vol follows the VIX term structure by tenor ({}).",
                    loaded.join(", ")
                )
            } else {
                "SPY's ATM vol is flat across tenors: only ^VIX of the VIX term structure was loaded."
                    .to_string()
            });
        }
    }
    match m.aux.get("^IRX") {
        None => out.push(
            "^IRX not supplied: cash earned an assumed 2% a year (also the Sharpe's risk-free rate)."
                .to_string(),
        ),
        Some(v) => {
            let total = m.cal.len() - start;
            let missing = v[start..].iter().filter(|x| !x.is_finite()).count();
            if missing > 0 {
                out.push(format!(
                    "^IRX had no value for the first {missing} of {total} bars: cash earned an assumed 2% a \
                     year on those bars."
                ));
            }
            if req.realistic_option_costs {
                out.push(
                    "Cash earns ^IRX converted from a T-bill discount rate to a bond-equivalent yield."
                        .to_string(),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otm_short_dated_legs_cost_more_than_atm_and_high_vix_costs_more() {
        let (mid, vix) = (2.0, Some(18.0));
        let atm = full_spread("AAPL", mid, 0.5, 30.0, vix) / mid;
        let otm_short = full_spread("AAPL", mid, 0.15, 5.0, vix) / mid;
        assert!(otm_short > 3.0 * atm, "otm {otm_short} atm {atm}");
        let calm = full_spread("AAPL", mid, 0.5, 30.0, Some(14.0));
        let stress = full_spread("AAPL", mid, 0.5, 30.0, Some(40.0));
        assert!(stress > 2.0 * calm, "stress {stress} calm {calm}");
        // Index ETFs quote at a quarter of a single name's width.
        let spy = full_spread("SPY", mid, 0.5, 30.0, vix);
        assert!((spy * 4.0 - atm * mid).abs() < 1e-12);
    }

    #[test]
    fn spread_never_falls_below_one_tick() {
        assert_eq!(full_spread("AAPL", 0.05, 0.9, 120.0, Some(10.0)), 0.01);
        assert_eq!(full_spread("AAPL", 3.5, 0.9, 400.0, Some(10.0)), 0.05);
        // SPY quotes in pennies at every price.
        assert_eq!(full_spread("SPY", 3.2, 0.9, 400.0, Some(10.0)), 0.01);
        assert_eq!(full_spread("SPY", 0.0, 0.05, 3.0, None), 0.01);
    }

    #[test]
    fn fill_fraction_falls_with_legs_and_mid_costs_nothing() {
        let k: Vec<f64> = (1..=5).map(orats_fraction).collect();
        assert!(k.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!((k[0], k[3]), (0.75, 0.53));
        assert_eq!(leg_cost(0.4, 0.5), 0.0);
        assert!((leg_cost(0.4, 0.75) - 0.1).abs() < 1e-12);
    }

    /// The spread model on the option model's own prices: per dollar of premium, a short-dated
    /// out-of-the-money leg on a volatile single name costs far more than an ATM 45-day leg,
    /// and SPY ATM costs less than the flat 2.5% half-spread used when the option is off.
    #[test]
    fn otm_short_dated_costs_more_per_premium_dollar_than_atm() {
        use crate::optmodel::{delta, mid_price, strike_for_delta};
        use bm_core::OptionRight::Call;
        let (spot, r, vix) = (250.0, 0.04, Some(18.0));
        let cost = |sym: &str, atm: f64, target: f64, days: f64, legs: usize| {
            let t = days / 365.0;
            let k = strike_for_delta(Call, spot, t, atm, r, target);
            let mid = mid_price(Call, spot, k, t, atm, r);
            let d = delta(Call, spot, k, t, atm, r).abs();
            leg_cost(full_spread(sym, mid, d, days, vix), orats_fraction(legs)) / mid
        };
        let (wing, core) = (
            cost("TSLA", 0.5, 0.15, 7.0, 1),
            cost("TSLA", 0.5, 0.5, 45.0, 1),
        );
        assert!(wing > 3.0 * core, "wing {wing} core {core}");
        assert!(
            wing > 0.025,
            "wing {wing} is above the old flat half-spread"
        );
        let spy = cost("SPY", 0.16, 0.5, 30.0, 1);
        assert!(spy < 0.025, "SPY ATM {spy}");
        // A four-leg combo crosses less of each quote than one leg.
        assert!(cost("SPY", 0.16, 0.5, 30.0, 4) < spy);
    }

    #[test]
    fn bey_is_above_the_discount_rate() {
        // TreasuryDirect: a 5% discount is about a 5.13% bond-equivalent yield.
        assert!((bill_bey(0.05) - 0.05131).abs() < 1e-4);
        assert_eq!(bill_bey(0.0), 0.0);
    }

    #[test]
    fn tenor_interpolation_is_linear_in_total_variance() {
        let mut aux = HashMap::new();
        for (name, v) in [
            ("^VIX9D", 30.0),
            ("^VIX", 25.0),
            ("^VIX3M", 22.0),
            ("^VIX6M", 21.0),
        ] {
            aux.insert(name.to_string(), vec![v]);
        }
        let y = |d: f64| d / 365.0;
        // At a tenor the index itself; outside 9 to 182 days flat.
        assert!((term_vol(&aux, 0, y(30.0)).unwrap() - 0.25).abs() < 1e-12);
        assert!((term_vol(&aux, 0, y(2.0)).unwrap() - 0.30).abs() < 1e-12);
        assert!((term_vol(&aux, 0, y(400.0)).unwrap() - 0.21).abs() < 1e-12);
        // Halfway between 30 and 93 days in time is halfway in total variance.
        let t = y(61.5);
        let w = 0.5 * (0.25f64.powi(2) * y(30.0) + 0.22f64.powi(2) * y(93.0));
        assert!((term_vol(&aux, 0, t).unwrap() - (w / t).sqrt()).abs() < 1e-12);
        // Backwardation: a 14-day option sits between VIX9D and VIX.
        let v14 = term_vol(&aux, 0, y(14.0)).unwrap();
        assert!(v14 < 0.30 && v14 > 0.25, "{v14}");
        // Missing tenors drop out; with only ^VIX the curve is flat.
        aux.retain(|k, _| k == "^VIX");
        assert_eq!(term_vol(&aux, 0, y(7.0)), Some(0.25));
        assert_eq!(term_vol(&aux, 0, y(150.0)), Some(0.25));
        // NaN (before the first print) counts as missing.
        aux.insert("^VIX".into(), vec![f64::NAN]);
        assert_eq!(term_vol(&aux, 0, y(30.0)), None);
    }
}
