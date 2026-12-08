use crate::{Greeks, PricingInput, Style, DAYS_PER_YEAR};
use bm_core::OptionRight;

const TREE_STEPS: usize = 300;

/// Standard normal CDF (W. J. West's double-precision Hart algorithm, ~1e-15).
pub fn norm_cdf(x: f64) -> f64 {
    let xabs = x.abs();
    let cum = if xabs > 37.0 {
        0.0
    } else {
        let e = (-xabs * xabs / 2.0).exp();
        if xabs < 7.071_067_811_865_47 {
            let mut b = 3.526_249_659_989_11e-2 * xabs + 0.700_383_064_443_688;
            b = b * xabs + 6.373_962_203_531_65;
            b = b * xabs + 33.912_866_078_383;
            b = b * xabs + 112.079_291_497_871;
            b = b * xabs + 221.213_596_169_931;
            b = b * xabs + 220.206_867_912_376;
            let num = e * b;
            let mut d = 8.838_834_764_831_84e-2 * xabs + 1.755_667_163_182_64;
            d = d * xabs + 16.064_177_579_207;
            d = d * xabs + 86.780_732_202_946_1;
            d = d * xabs + 296.564_248_779_674;
            d = d * xabs + 637.333_633_378_831;
            d = d * xabs + 793.826_512_519_948;
            d = d * xabs + 440.413_735_824_752;
            num / d
        } else {
            let mut b = xabs + 0.65;
            b = xabs + 4.0 / b;
            b = xabs + 3.0 / b;
            b = xabs + 2.0 / b;
            b = xabs + 1.0 / b;
            e / b / 2.506_628_274_631
        }
    };
    if x > 0.0 {
        1.0 - cum
    } else {
        cum
    }
}

fn norm_pdf(x: f64) -> f64 {
    (-x * x / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

fn intrinsic(spot: f64, strike: f64, right: OptionRight) -> f64 {
    match right {
        OptionRight::Call => (spot - strike).max(0.0),
        OptionRight::Put => (strike - spot).max(0.0),
    }
}

/// Greeks at (or past) expiry, or with zero vol: intrinsic value, step delta.
fn degenerate(i: &PricingInput) -> Greeks {
    let p = intrinsic(i.spot, i.strike, i.right);
    let itm = p > 0.0;
    let delta = match (i.right, itm) {
        (OptionRight::Call, true) => 1.0,
        (OptionRight::Put, true) => -1.0,
        _ => 0.0,
    };
    Greeks {
        price: p,
        delta,
        ..Greeks::default()
    }
}

/// Analytic BSM price and Greeks.
fn bsm(i: &PricingInput) -> Greeks {
    let (s, k, t, r, q, v) = (i.spot, i.strike, i.t_years, i.rate, i.div_yield, i.vol);
    if !(t > 0.0 && v > 0.0 && s > 0.0 && k > 0.0) {
        if s <= 0.0 && k > 0.0 && t > 0.0 {
            // Worthless stock: put pays the discounted strike, call is dead.
            let p = if i.right == OptionRight::Put {
                k * (-r * t).exp()
            } else {
                0.0
            };
            return Greeks {
                price: p,
                ..Greeks::default()
            };
        }
        return degenerate(i);
    }
    let sqt = t.sqrt();
    let d1 = ((s / k).ln() + (r - q + 0.5 * v * v) * t) / (v * sqt);
    let d2 = d1 - v * sqt;
    let (eq, er) = ((-q * t).exp(), (-r * t).exp());
    let pdf = norm_pdf(d1);
    let gamma = eq * pdf / (s * v * sqt);
    let vega = s * eq * pdf * sqt / 100.0;
    let decay = -s * eq * pdf * v / (2.0 * sqt);
    match i.right {
        OptionRight::Call => Greeks {
            price: s * eq * norm_cdf(d1) - k * er * norm_cdf(d2),
            delta: eq * norm_cdf(d1),
            gamma,
            theta: (decay - r * k * er * norm_cdf(d2) + q * s * eq * norm_cdf(d1)) / DAYS_PER_YEAR,
            vega,
            rho: k * t * er * norm_cdf(d2) / 100.0,
        },
        OptionRight::Put => Greeks {
            price: k * er * norm_cdf(-d2) - s * eq * norm_cdf(-d1),
            delta: -eq * norm_cdf(-d1),
            gamma,
            theta: (decay + r * k * er * norm_cdf(-d2) - q * s * eq * norm_cdf(-d1))
                / DAYS_PER_YEAR,
            vega,
            rho: -k * t * er * norm_cdf(-d2) / 100.0,
        },
    }
}

/// CRR American price with `n` steps.
fn crr(i: &PricingInput, n: usize) -> f64 {
    let (s, k, t, r, q, v) = (i.spot, i.strike, i.t_years, i.rate, i.div_yield, i.vol);
    let dt = t / n as f64;
    let up = (v * dt.sqrt()).exp();
    let disc = (-r * dt).exp();
    let p = (((r - q) * dt).exp() - 1.0 / up) / (up - 1.0 / up);
    let p = p.clamp(0.0, 1.0);
    let node = |step: usize, j: usize| s * (v * dt.sqrt() * (2.0 * j as f64 - step as f64)).exp();
    let mut vals: Vec<f64> = (0..=n).map(|j| intrinsic(node(n, j), k, i.right)).collect();
    for step in (0..n).rev() {
        for j in 0..=step {
            let cont = disc * (p * vals[j + 1] + (1.0 - p) * vals[j]);
            vals[j] = cont.max(intrinsic(node(step, j), k, i.right));
        }
    }
    vals[0]
}

fn american_price(i: &PricingInput) -> f64 {
    if !(i.t_years > 0.0 && i.vol > 0.0 && i.spot > 0.0 && i.strike > 0.0) {
        return degenerate(i).price;
    }
    0.5 * (crr(i, TREE_STEPS) + crr(i, TREE_STEPS + 1))
}

fn american(i: &PricingInput) -> Greeks {
    if i.right == OptionRight::Call && i.div_yield <= 0.0 {
        return bsm(i); // never optimal to exercise early
    }
    if !(i.t_years > 0.0 && i.vol > 0.0 && i.spot > 0.0 && i.strike > 0.0) {
        return degenerate(i);
    }
    let p0 = american_price(i);
    let h = 0.02 * i.spot;
    let (up, dn) = (
        american_price(&PricingInput {
            spot: i.spot + h,
            ..*i
        }),
        american_price(&PricingInput {
            spot: i.spot - h,
            ..*i
        }),
    );
    let dv = 0.005;
    let vega = american_price(&PricingInput {
        vol: i.vol + dv,
        ..*i
    }) - american_price(&PricingInput {
        vol: (i.vol - dv).max(1e-4),
        ..*i
    });
    let dr = 0.005;
    let rho = american_price(&PricingInput {
        rate: i.rate + dr,
        ..*i
    }) - american_price(&PricingInput {
        rate: i.rate - dr,
        ..*i
    });
    let day = 1.0 / DAYS_PER_YEAR;
    let theta = if i.t_years > day {
        american_price(&PricingInput {
            t_years: i.t_years - day,
            ..*i
        }) - p0
    } else {
        intrinsic(i.spot, i.strike, i.right) - p0
    };
    Greeks {
        price: p0,
        delta: (up - dn) / (2.0 * h),
        gamma: (up - 2.0 * p0 + dn) / (h * h),
        theta,
        vega,
        rho,
    }
}

/// Price and Greeks of one option (per share).
pub fn price(i: &PricingInput) -> Greeks {
    match i.style {
        Style::European => bsm(i),
        Style::American => american(i),
    }
}

/// Implied volatility that reproduces `target_price`, or `None` if no vol does.
/// Newton on vega with a bisection fallback.
pub fn implied_vol(target_price: f64, i: &PricingInput) -> Option<f64> {
    if !target_price.is_finite()
        || target_price <= 0.0
        || i.t_years.is_nan()
        || i.t_years <= 0.0
        || i.spot.is_nan()
        || i.spot <= 0.0
        || i.strike.is_nan()
        || i.strike <= 0.0
    {
        return None;
    }
    let at = |vol: f64| price(&PricingInput { vol, ..*i });
    let tol = 1e-8;

    let mut vol = 0.3;
    for _ in 0..50 {
        let g = at(vol);
        let diff = g.price - target_price;
        if diff.abs() < tol {
            return Some(vol);
        }
        let vega = g.vega * 100.0;
        if vega < 1e-8 {
            break;
        }
        vol -= diff / vega;
        if !(1e-4..=10.0).contains(&vol) {
            break;
        }
    }

    let (mut lo, mut hi) = (1e-4, 10.0);
    if at(lo).price > target_price + tol || at(hi).price < target_price - tol {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        let diff = at(mid).price - target_price;
        if diff.abs() < tol {
            return Some(mid);
        }
        if diff > 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    let mid = 0.5 * (lo + hi);
    ((at(mid).price - target_price).abs() < 1e-6).then_some(mid)
}
