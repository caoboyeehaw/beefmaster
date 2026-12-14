//! Confidence intervals for short samples (5 to 22 yearly folds).
//!
//! The plain percentile bootstrap leans high on the Sharpe of a short yearly series: a
//! resample repeats years, which narrows its spread and lifts its mean/stdev, so the median of
//! the bootstrap Sharpe sits above the estimate. Two fixes are offered:
//!
//! - **BCa** (bias-corrected and accelerated, Efron 1987; Efron & Tibshirani 1993, ch. 14):
//!   the same bootstrap draws, with the percentiles moved by the draws' median bias (`z0`) and
//!   by the skew of the statistic that a jackknife measures (the acceleration `a`).
//! - **Jackknife**: the bias-corrected leave-one-out estimate plus or minus Student's t times
//!   the jackknife standard error (no resampling at all).

use crate::target::{norm_cdf, norm_inv};
use crate::zoo::{quantile_sorted, Interval};

/// Two-sided coverage of every interval in the zoo and the study.
pub const CI_LEVEL: f64 = 0.90;

/// How an interval is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CiMethod {
    /// 5th to 95th percentile of the bootstrap draws (the zoo's first version).
    Percentile,
    /// Bias-corrected and accelerated bootstrap (the default).
    Bca,
    /// Bias-corrected jackknife estimate +- t(n-1) x jackknife standard error.
    Jackknife,
}

/// The method the zoo uses unless `--ci` says otherwise.
pub const CI_DEFAULT: CiMethod = CiMethod::Bca;

impl CiMethod {
    pub fn parse(s: &str) -> Option<CiMethod> {
        match s {
            "percentile" => Some(CiMethod::Percentile),
            "bca" => Some(CiMethod::Bca),
            "jackknife" => Some(CiMethod::Jackknife),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            CiMethod::Percentile => "percentile",
            CiMethod::Bca => "bca",
            CiMethod::Jackknife => "jackknife",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CiMethod::Percentile => "percentile bootstrap",
            CiMethod::Bca => "BCa bootstrap",
            CiMethod::Jackknife => "jackknife",
        }
    }
}

/// Leave-one-out values of `stat` on `data`; None when any of them is undefined or the
/// sample has fewer than three points.
pub fn jackknife<T: Copy>(data: &[T], stat: impl Fn(&[T]) -> Option<f64>) -> Option<Vec<f64>> {
    if data.len() < 3 {
        return None;
    }
    let mut buf: Vec<T> = Vec::with_capacity(data.len() - 1);
    let mut out = Vec::with_capacity(data.len());
    for i in 0..data.len() {
        buf.clear();
        buf.extend(
            data.iter()
                .enumerate()
                .filter(|(j, _)| *j != i)
                .map(|(_, x)| *x),
        );
        out.push(stat(&buf)?);
    }
    Some(out)
}

/// The BCa acceleration from jackknife values: sum(d^3) / (6 (sum d^2)^1.5), d = mean - value.
/// Zero when the values do not vary.
pub fn acceleration(jack: &[f64]) -> f64 {
    if jack.is_empty() {
        return 0.0;
    }
    let m = jack.iter().sum::<f64>() / jack.len() as f64;
    let (s2, s3) = jack.iter().fold((0.0, 0.0), |(a, b), x| {
        let d = m - x;
        (a + d * d, b + d * d * d)
    });
    if s2 <= 1e-300 {
        0.0
    } else {
        s3 / (6.0 * s2.powf(1.5))
    }
}

/// The BCa bias correction: the normal quantile of the share of draws below the estimate
/// (ties count half), the share kept inside [0.5/B, 1 - 0.5/B].
pub fn bias_z0(sorted: &[f64], theta: f64) -> f64 {
    let b = sorted.len() as f64;
    if sorted.is_empty() {
        return 0.0;
    }
    let below = sorted.iter().filter(|x| **x < theta).count() as f64;
    let ties = sorted.iter().filter(|x| **x == theta).count() as f64;
    norm_inv(((below + 0.5 * ties) / b).clamp(0.5 / b, 1.0 - 0.5 / b))
}

/// The percentile of the draws that BCa reads in place of `q` (Efron & Tibshirani 14.10).
pub fn bca_level(q: f64, z0: f64, a: f64) -> f64 {
    let z = z0 + norm_inv(q);
    let den = 1.0 - a * z;
    if den <= 1e-12 {
        // The acceleration pushes this end past the last draw.
        return if z > 0.0 { 1.0 } else { 0.0 };
    }
    norm_cdf(z0 + z / den)
}

/// BCa interval at `level` from sorted bootstrap draws, the estimate on the full sample and
/// its jackknife values (no jackknife: acceleration 0, a bias-corrected percentile interval).
pub fn bca(sorted: &[f64], theta: f64, jack: Option<&[f64]>, level: f64) -> Option<Interval> {
    if sorted.is_empty() || !theta.is_finite() {
        return None;
    }
    let z0 = bias_z0(sorted, theta);
    let a = jack.map_or(0.0, acceleration);
    let t = (1.0 - level) / 2.0;
    let (lo, hi) = (bca_level(t, z0, a), bca_level(1.0 - t, z0, a));
    Some(Interval {
        lo: quantile_sorted(sorted, lo.min(hi)),
        hi: quantile_sorted(sorted, hi.max(lo)),
    })
}

/// Percentile interval at `level` from sorted draws.
pub fn percentile(sorted: &[f64], level: f64) -> Option<Interval> {
    if sorted.is_empty() {
        return None;
    }
    let t = (1.0 - level) / 2.0;
    Some(Interval {
        lo: quantile_sorted(sorted, t),
        hi: quantile_sorted(sorted, 1.0 - t),
    })
}

/// Jackknife estimate of bias and standard error: (bias, se).
pub fn jackknife_bias_se(theta: f64, jack: &[f64]) -> (f64, f64) {
    let n = jack.len() as f64;
    let m = jack.iter().sum::<f64>() / n;
    let ss: f64 = jack.iter().map(|x| (x - m).powi(2)).sum();
    ((n - 1.0) * (m - theta), ((n - 1.0) / n * ss).sqrt())
}

/// Jackknife interval: (estimate - bias) +- t(n-1) x se.
pub fn jackknife_interval(theta: f64, jack: &[f64], level: f64) -> Option<Interval> {
    if jack.len() < 3 || !theta.is_finite() {
        return None;
    }
    let (bias, se) = jackknife_bias_se(theta, jack);
    let c = theta - bias;
    let t = t_inv(1.0 - (1.0 - level) / 2.0, (jack.len() - 1) as f64);
    Some(Interval {
        lo: c - t * se,
        hi: c + t * se,
    })
}

/// Student's t quantile by the Cornish-Fisher expansion (Abramowitz & Stegun 26.7.5): within
/// about 0.001 of the table for 4 or more degrees of freedom.
pub fn t_inv(p: f64, df: f64) -> f64 {
    let x = norm_inv(p);
    if !df.is_finite() || df <= 0.0 {
        return x;
    }
    let (x3, x5, x7, x9) = (x.powi(3), x.powi(5), x.powi(7), x.powi(9));
    let g1 = (x3 + x) / 4.0;
    let g2 = (5.0 * x5 + 16.0 * x3 + 3.0 * x) / 96.0;
    let g3 = (3.0 * x7 + 19.0 * x5 + 17.0 * x3 - 15.0 * x) / 384.0;
    let g4 = (79.0 * x9 + 776.0 * x7 + 1482.0 * x5 - 1920.0 * x3 - 945.0 * x) / 92_160.0;
    x + g1 / df + g2 / df.powi(2) + g3 / df.powi(3) + g4 / df.powi(4)
}

/// One interval of `stat` by `method`: `sorted` holds the bootstrap draws (unused by the
/// jackknife), `data` the sample (for the jackknife values).
pub fn interval<T: Copy>(
    method: CiMethod,
    data: &[T],
    sorted: &[f64],
    stat: impl Fn(&[T]) -> Option<f64>,
    level: f64,
) -> Option<Interval> {
    match method {
        CiMethod::Percentile => percentile(sorted, level),
        CiMethod::Bca => {
            let theta = stat(data)?;
            let jack = jackknife(data, &stat);
            bca(sorted, theta, jack.as_deref(), level)
        }
        CiMethod::Jackknife => {
            let theta = stat(data)?;
            jackknife_interval(theta, &jackknife(data, &stat)?, level)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mean(x: &[f64]) -> Option<f64> {
        (!x.is_empty()).then(|| x.iter().sum::<f64>() / x.len() as f64)
    }

    #[test]
    fn jackknife_of_the_mean_is_the_textbook_standard_error() {
        let x = [0.12, -0.04, 0.3, 0.07, 0.15, -0.2, 0.09];
        let n = x.len() as f64;
        let m = mean(&x).unwrap();
        let s = (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
        let jack = jackknife(&x, mean).unwrap();
        let (bias, se) = jackknife_bias_se(m, &jack);
        // The mean is unbiased and its jackknife standard error is exactly s / sqrt(n).
        assert!(bias.abs() < 1e-15, "{bias}");
        assert!((se - s / n.sqrt()).abs() < 1e-14, "{se}");
        // So the jackknife interval is the classic t interval.
        let iv = jackknife_interval(m, &jack, 0.90).unwrap();
        let t = t_inv(0.95, n - 1.0);
        assert!((iv.lo - (m - t * s / n.sqrt())).abs() < 1e-12);
        assert!((iv.hi - (m + t * s / n.sqrt())).abs() < 1e-12);
        assert!(jackknife(&[1.0, 2.0], mean).is_none());
    }

    #[test]
    fn t_quantiles_match_the_table() {
        // Student t, 95th percentile.
        for (df, want) in [(4.0, 2.1318), (6.0, 1.9432), (10.0, 1.8125), (20.0, 1.7247)] {
            assert!(
                (t_inv(0.95, df) - want).abs() < 1e-3,
                "{df}: {}",
                t_inv(0.95, df)
            );
        }
        assert!((t_inv(0.975, 21.0) - 2.0796).abs() < 1e-3);
        assert!((t_inv(0.95, f64::INFINITY) - 1.644_854).abs() < 1e-5);
    }

    #[test]
    fn acceleration_of_the_mean_is_its_skew_over_six() {
        // For the mean, a = sum (x - m)^3 / (6 (sum (x - m)^2)^1.5): devs -3,-2,-1,6.
        let x = [1.0, 2.0, 3.0, 10.0];
        let a = acceleration(&jackknife(&x, mean).unwrap());
        assert!((a - 180.0 / (6.0 * 50f64.powf(1.5))).abs() < 1e-12, "{a}");
        assert_eq!(acceleration(&[1.0, 1.0, 1.0]), 0.0);
    }

    #[test]
    fn bca_reduces_to_percentiles_without_bias_or_skew_and_shifts_with_them() {
        // Draws 0..=100: with the estimate at the median and no acceleration BCa is the
        // percentile interval.
        let d: Vec<f64> = (0..=100).map(f64::from).collect();
        let p = percentile(&d, 0.90).unwrap();
        let b = bca(&d, 50.0, Some(&[1.0, 2.0, 3.0]), 0.90).unwrap();
        assert!((p.lo - 5.0).abs() < 1e-12 && (p.hi - 95.0).abs() < 1e-12);
        // (to the normal CDF's 1.5e-7 accuracy)
        assert!(
            (b.lo - p.lo).abs() < 1e-4 && (b.hi - p.hi).abs() < 1e-4,
            "{b:?}"
        );
        // Estimate at the 15.84th draw percentile: z0 = -1 (ties count half), so the ends
        // move to Phi(-1 - 1.645) and Phi(-1 + 1.645).
        let z0 = bias_z0(&d, 15.5);
        assert!((z0 - norm_inv(16.0 / 101.0)).abs() < 1e-12);
        let b = bca(&d, 15.5, None, 0.90).unwrap();
        let lo = norm_cdf(2.0 * z0 + norm_inv(0.05));
        let hi = norm_cdf(2.0 * z0 + norm_inv(0.95));
        assert!(
            (b.lo - 100.0 * lo).abs() < 1e-6,
            "{} vs {}",
            b.lo,
            100.0 * lo
        );
        assert!(
            (b.hi - 100.0 * hi).abs() < 1e-6,
            "{} vs {}",
            b.hi,
            100.0 * hi
        );
        assert!(b.hi < p.hi && b.lo < p.lo);
        // An acceleration bends both ends by z / (1 - a z) (Efron & Tibshirani 14.10).
        let up = bca(&d, 50.0, Some(&[0.0, 0.0, 0.0, 3.0]), 0.90).unwrap();
        let a = acceleration(&[0.0, 0.0, 0.0, 3.0]);
        assert!(a < 0.0);
        let want_lo = norm_cdf(norm_inv(0.05) / (1.0 - a * norm_inv(0.05)));
        assert!((up.lo - 100.0 * want_lo).abs() < 1e-6);
        assert!(bca(&[], 1.0, None, 0.9).is_none());
    }

    #[test]
    fn methods_parse() {
        for m in [CiMethod::Percentile, CiMethod::Bca, CiMethod::Jackknife] {
            assert_eq!(CiMethod::parse(m.id()), Some(m));
        }
        assert_eq!(CiMethod::parse("x"), None);
    }
}
