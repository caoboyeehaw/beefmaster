use crate::pricing::{norm_cdf, price};
use crate::{Greeks, Leg, PricingInput, RiskProfile, Style, DAYS_PER_YEAR};
use bm_core::OPTION_MULTIPLIER;

const GRID_POINTS: usize = 201;
const EPS: f64 = 1e-9;
/// P&L slope per $1 of spot (in share-equivalents) above which a tail is "unbounded".
const UNBOUNDED_SLOPE: f64 = 1e-3;

/// Shares (stock) or shares-equivalent (contracts x100) represented by a leg.
fn units(leg: &Leg) -> f64 {
    if leg.right.is_some() {
        leg.qty * OPTION_MULTIPLIER
    } else {
        leg.qty
    }
}

fn european(leg: &Leg, spot: f64, rate: f64, div: f64, days: f64) -> Greeks {
    let right = leg.right.expect("option leg");
    price(&PricingInput {
        spot,
        strike: leg.strike,
        t_years: (leg.expiry_days - days) / DAYS_PER_YEAR,
        rate,
        div_yield: div,
        vol: leg.vol,
        right,
        style: Style::European,
    })
}

/// Total P&L in dollars at `spot`, `days` from now.
fn pl(legs: &[Leg], spot: f64, rate: f64, div: f64, days: f64) -> f64 {
    legs.iter()
        .map(|l| {
            let value = if l.right.is_some() {
                european(l, spot, rate, div, days).price
            } else {
                spot
            };
            units(l) * (value - l.premium)
        })
        .sum()
}

fn sign(v: f64) -> i8 {
    if v > EPS {
        1
    } else if v < -EPS {
        -1
    } else {
        0
    }
}

/// Multi-leg risk profile. Prices are European BSM with each leg's own vol.
pub fn risk_profile(
    legs: &[Leg],
    spot: f64,
    rate: f64,
    div: f64,
    days_forward: f64,
) -> RiskProfile {
    let t0 = legs
        .iter()
        .filter(|l| l.right.is_some())
        .map(|l| l.expiry_days.max(0.0))
        .fold(f64::INFINITY, f64::min);
    let t0 = if t0.is_finite() { t0 } else { 0.0 };
    let at_expiry = |s: f64| pl(legs, s, rate, div, t0);

    // Reference prices set the plotted range.
    let mut refs: Vec<f64> = vec![spot];
    refs.extend(
        legs.iter()
            .map(|l| {
                if l.right.is_some() {
                    l.strike
                } else {
                    l.premium
                }
            })
            .filter(|p| *p > 0.0),
    );
    let ref_lo = refs.iter().cloned().fold(f64::INFINITY, f64::min);
    let ref_hi = refs.iter().cloned().fold(0.0, f64::max);
    let (lo, hi) = (0.5 * ref_lo, 1.5 * ref_hi);
    let spots: Vec<f64> = (0..GRID_POINTS)
        .map(|k| lo + (hi - lo) * k as f64 / (GRID_POINTS - 1) as f64)
        .collect();
    let pl_expiry: Vec<f64> = spots.iter().map(|&s| at_expiry(s)).collect();
    let pl_today: Vec<f64> = spots
        .iter()
        .map(|&s| pl(legs, s, rate, div, days_forward))
        .collect();

    // Analysis knots: S = 0, every strike, the spot and the grid. P&L at a single
    // expiry is piecewise linear with kinks at strikes, so extrema and linear
    // interpolation between knots are exact.
    let mut knots: Vec<f64> = vec![0.0];
    knots.extend(&spots);
    knots.extend(legs.iter().filter(|l| l.right.is_some()).map(|l| l.strike));
    knots.push(spot);
    knots.sort_by(|a, b| a.partial_cmp(b).unwrap());
    knots.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
    let vals: Vec<f64> = knots.iter().map(|&s| at_expiry(s)).collect();

    let tail_slope = (at_expiry(3.0 * hi) - at_expiry(2.0 * hi)) / hi;
    let best = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let worst = vals.iter().cloned().fold(f64::INFINITY, f64::min);
    let max_profit = (tail_slope <= UNBOUNDED_SLOPE).then_some(best);
    let max_loss = (tail_slope >= -UNBOUNDED_SLOPE).then_some(worst);

    let mut breakevens: Vec<f64> = Vec::new();
    for k in 0..knots.len() - 1 {
        let (s0, s1) = (sign(vals[k]), sign(vals[k + 1]));
        if s0 * s1 < 0 {
            breakevens
                .push(knots[k] + (knots[k + 1] - knots[k]) * vals[k] / (vals[k] - vals[k + 1]));
        }
    }
    for k in 1..knots.len() - 1 {
        if sign(vals[k]) == 0 && sign(vals[k - 1]) * sign(vals[k + 1]) < 0 {
            breakevens.push(knots[k]);
        }
    }
    breakevens.sort_by(|a, b| a.partial_cmp(b).unwrap());
    breakevens.dedup_by(|a, b| (*a - *b).abs() < 1e-6);

    let pop = prob_profit(
        legs,
        spot,
        rate,
        div,
        t0,
        &knots,
        &breakevens,
        hi,
        &at_expiry,
    );
    let net_greeks = net_greeks(legs, spot, rate, div);

    RiskProfile {
        spots,
        pl_expiry,
        pl_today,
        max_profit,
        max_loss,
        breakevens,
        pop,
        net_greeks,
    }
}

#[allow(clippy::too_many_arguments)]
fn prob_profit(
    legs: &[Leg],
    spot: f64,
    rate: f64,
    div: f64,
    t0_days: f64,
    knots: &[f64],
    breakevens: &[f64],
    hi: f64,
    at_expiry: &dyn Fn(f64) -> f64,
) -> f64 {
    let t = t0_days / DAYS_PER_YEAR;
    let (mut wsum, mut vsum) = (0.0, 0.0);
    for l in legs.iter().filter(|l| l.right.is_some()) {
        wsum += units(l).abs();
        vsum += units(l).abs() * l.vol;
    }
    let vol = if wsum > 0.0 { vsum / wsum } else { 0.2 };
    if t <= 0.0 || vol <= 0.0 || spot <= 0.0 {
        return f64::from(at_expiry(spot) > EPS);
    }
    let sd = vol * t.sqrt();
    let drift = (rate - div - 0.5 * vol * vol) * t;
    let cdf = |x: f64| {
        if x <= 0.0 {
            0.0
        } else {
            norm_cdf(((x / spot).ln() - drift) / sd)
        }
    };

    let mut pts: Vec<f64> = knots.iter().chain(breakevens).copied().collect();
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut p = 0.0;
    for w in pts.windows(2) {
        if w[1] - w[0] > 1e-12 && at_expiry(0.5 * (w[0] + w[1])) > EPS {
            p += cdf(w[1]) - cdf(w[0]);
        }
    }
    if at_expiry(2.0 * hi) > EPS {
        p += 1.0 - cdf(hi);
    }
    p.clamp(0.0, 1.0)
}

/// Position totals today (days = 0), in dollars / share-equivalents.
fn net_greeks(legs: &[Leg], spot: f64, rate: f64, div: f64) -> Greeks {
    let mut n = Greeks::default();
    for l in legs {
        let u = units(l);
        if l.right.is_some() {
            let g = european(l, spot, rate, div, 0.0);
            n.price += u * g.price;
            n.delta += u * g.delta;
            n.gamma += u * g.gamma;
            n.theta += u * g.theta;
            n.vega += u * g.vega;
            n.rho += u * g.rho;
        } else {
            n.price += u * spot;
            n.delta += u;
        }
    }
    n
}
