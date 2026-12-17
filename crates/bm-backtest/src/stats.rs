//! Performance statistics from daily return slices (after costs: the curves already include them).

use bm_core::Bar;
use serde::Serialize;
use ts_rs::TS;

const ANN: f64 = 252.0;
/// Daily excess-return stdev below this means "flat": Sharpe is reported as 0, not noise / noise.
const FLAT_SD: f64 = 1e-7;
/// Max drawdown floor used only when a score divides by it, so near-cash configs do not win on 0/0.
const SCORE_DD_FLOOR: f64 = 0.05;

#[derive(Debug, Clone, Copy, Default, Serialize, TS)]
#[ts(export)]
pub struct Stats {
    pub total: f64,
    pub cagr: f64,
    pub vol: f64,
    pub sharpe: f64,
    pub sortino: f64,
    pub max_dd: f64,
    pub calmar: f64,
}

/// What the grid search maximises in-sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Score {
    Sharpe,
    Calmar,
}

impl Score {
    pub fn name(self) -> &'static str {
        match self {
            Score::Sharpe => "sharpe",
            Score::Calmar => "calmar",
        }
    }
    pub fn of(self, s: &Stats) -> f64 {
        match self {
            Score::Sharpe => s.sharpe,
            Score::Calmar => s.cagr / s.max_dd.max(SCORE_DD_FLOOR),
        }
    }
}

pub fn returns(eq: &[f64]) -> Vec<f64> {
    eq.windows(2).map(|w| w[1] / w[0] - 1.0).collect()
}

/// Annual cash yield (decimal) at each bar, forward-filled from `^IRX` exactly like the engine
/// (percent, clamped 0..25%), 2% when the series has not printed yet.
pub fn rf_series(t: &[i64], irx: Option<&[Bar]>) -> Vec<f64> {
    cash_rf(t, irx, false)
}

/// [`rf_series`] as the engine credits it for `req`: with
/// `BacktestRequest::realistic_option_costs` on, `^IRX` (a discount rate) becomes the
/// bill's bond-equivalent yield, so excess returns match the cash the engine paid.
pub fn rf_series_for(req: &crate::BacktestRequest, t: &[i64], irx: Option<&[Bar]>) -> Vec<f64> {
    cash_rf(t, irx, req.realistic_option_costs)
}

fn cash_rf(t: &[i64], irx: Option<&[Bar]>, bey: bool) -> Vec<f64> {
    let mut v: Vec<(i64, f64)> = irx
        .unwrap_or(&[])
        .iter()
        .filter(|b| b.close.is_finite() && b.close > 0.0)
        .map(|b| (b.t.div_euclid(86_400), b.close))
        .collect();
    v.sort_by_key(|x| x.0);
    let (mut p, mut last) = (0, f64::NAN);
    t.iter()
        .map(|ts| {
            let d = ts.div_euclid(86_400);
            while p < v.len() && v[p].0 <= d {
                last = v[p].1;
                p += 1;
            }
            if last.is_finite() {
                let d = (last / 100.0).clamp(0.0, 0.25);
                if bey {
                    crate::optcost::bill_bey(d)
                } else {
                    d
                }
            } else {
                0.02
            }
        })
        .collect()
}

/// `r[k]` is the return of day k, `rf[k]` the annual yield known at its start, `days` the
/// calendar span the returns cover.
pub fn stats(r: &[f64], rf: &[f64], days: f64) -> Stats {
    if r.is_empty() {
        return Stats::default();
    }
    let n = r.len() as f64;
    let (mut eq, mut peak, mut max_dd) = (1.0f64, 1.0f64, 0.0f64);
    for x in r {
        eq *= 1.0 + x;
        peak = peak.max(eq);
        max_dd = max_dd.max(1.0 - eq / peak);
    }
    let total = eq - 1.0;
    let cagr = if days >= 30.0 && eq > 0.0 {
        eq.powf(365.25 / days) - 1.0
    } else {
        total
    };
    let mean = r.iter().sum::<f64>() / n;
    let vol = sd(r, mean) * ANN.sqrt();
    let ex: Vec<f64> = r.iter().zip(rf).map(|(x, f)| x - f / ANN).collect();
    let mex = ex.iter().sum::<f64>() / n;
    let sd_ex = sd(&ex, mex);
    let sharpe = if sd_ex > FLAT_SD {
        mex / sd_ex * ANN.sqrt()
    } else {
        0.0
    };
    let down = (ex.iter().map(|x| x.min(0.0).powi(2)).sum::<f64>() / n).sqrt();
    let sortino = if down > FLAT_SD {
        mex / down * ANN.sqrt()
    } else {
        0.0
    };
    let calmar = if max_dd > 1e-6 { cagr / max_dd } else { 0.0 };
    Stats {
        total,
        cagr,
        vol,
        sharpe,
        sortino,
        max_dd,
        calmar,
    }
}

// ------------------------------------------------------------------ Sharpe inference
//
// Per-period Sharpe SR = mean / sample sd of excess returns over T periods, g3 the skewness and
// g4 the (non-excess) kurtosis, both on the population sd as in Bailey & Lopez de Prado.

/// Standard normal CDF (Abramowitz & Stegun 7.1.26, error < 1.5e-7).
pub fn norm_cdf(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t
            + 0.254_829_592)
            * t
            * (-z * z).exp();
    if x >= 0.0 {
        0.5 * (1.0 + y)
    } else {
        0.5 * (1.0 - y)
    }
}

/// Inverse standard normal CDF (Acklam's rational approximation, relative error < 1.2e-9).
pub fn norm_inv(p: f64) -> f64 {
    let p = p.clamp(1e-300, 1.0 - 1e-16);
    let a = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    let b = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    let c = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    let d = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    let lo = 0.02425;
    if p < lo {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= 1.0 - lo {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        -norm_inv(1.0 - p)
    }
}

/// Mean, sample stdev, skewness and (non-excess) kurtosis; skew and kurtosis use the population
/// stdev, as in Bailey & Lopez de Prado. A series without spread gives (mean, 0, 0, 3).
pub fn moments(r: &[f64]) -> (f64, f64, f64, f64) {
    let n = r.len() as f64;
    if r.is_empty() {
        return (0.0, 0.0, 0.0, 3.0);
    }
    let m = r.iter().sum::<f64>() / n;
    let var = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let sd = var.sqrt();
    if sd < 1e-12 || r.len() < 2 {
        return (m, 0.0, 0.0, 3.0);
    }
    let skew = r.iter().map(|x| ((x - m) / sd).powi(3)).sum::<f64>() / n;
    let kurt = r.iter().map(|x| ((x - m) / sd).powi(4)).sum::<f64>() / n;
    (m, sd * (n / (n - 1.0)).sqrt(), skew, kurt)
}

/// `1 - g3 SR + (g4 - 1)/4 SR^2`: T - 1 times the variance of a Sharpe estimate (Mertens 2002;
/// it reduces to Lo's `1 + SR^2 / 2` for normal returns). Floored above zero.
fn sr_var_factor(sr: f64, skew: f64, kurt: f64) -> f64 {
    (1.0 - skew * sr + (kurt - 1.0) / 4.0 * sr * sr).max(1e-12)
}

/// Standard error of a per-period Sharpe estimate `sr` from `n` periods with skewness `skew`
/// and kurtosis `kurt` (Mertens 2002, Opdyke 2007). Multiply by sqrt(252) for daily data.
pub fn sharpe_se(sr: f64, skew: f64, kurt: f64, n: usize) -> f64 {
    if n < 2 {
        return f64::NAN;
    }
    (sr_var_factor(sr, skew, kurt) / (n - 1) as f64).sqrt()
}

/// Probabilistic Sharpe ratio from its parts: P(true per-period Sharpe > `benchmark`).
pub fn psr_of(sr: f64, benchmark: f64, skew: f64, kurt: f64, n: usize) -> f64 {
    let den = sr_var_factor(sr, skew, kurt).sqrt();
    norm_cdf((sr - benchmark) * ((n.max(2) - 1) as f64).sqrt() / den)
}

/// Probabilistic Sharpe ratio (Bailey & Lopez de Prado 2012): the probability that the true
/// per-period Sharpe is above `benchmark`, given the estimate from `rets` (n periods), its
/// skewness and kurtosis. None without spread or with fewer than two periods.
pub fn psr(rets: &[f64], benchmark: f64) -> Option<f64> {
    let (m, sd, skew, kurt) = moments(rets);
    if sd <= 0.0 || rets.len() < 2 {
        return None;
    }
    Some(psr_of(m / sd, benchmark, skew, kurt, rets.len()))
}

/// The Sharpe the best of `trials` skill-less strategies is expected to show by luck alone,
/// when the trials' Sharpe estimates vary with `sr_var` (Bailey & Lopez de Prado 2014):
/// sqrt(V) x ((1 - g) Z(1 - 1/N) + g Z(1 - 1/(N e))), g the Euler-Mascheroni constant.
pub fn expected_max_sharpe(sr_var: f64, trials: usize) -> f64 {
    if trials < 2 {
        return 0.0;
    }
    let g = std::f64::consts::EULER_GAMMA;
    let n = trials as f64;
    sr_var.max(0.0).sqrt()
        * ((1.0 - g) * norm_inv(1.0 - 1.0 / n)
            + g * norm_inv(1.0 - 1.0 / (n * std::f64::consts::E)))
}

/// Deflated Sharpe ratio (Bailey & Lopez de Prado 2014): the PSR of `rets` against the Sharpe
/// the best of `trials` is expected to show by luck, `sr_var` being the variance of the trials'
/// per-period Sharpe estimates. Near 1: the pick beats luck; 0.95 is the usual pass mark.
pub fn dsr(rets: &[f64], sr_var: f64, trials: usize) -> Option<f64> {
    psr(rets, expected_max_sharpe(sr_var, trials))
}

/// Per-period Sharpe of each series and the (sample) variance of those estimates: the V that
/// [`dsr`] takes. A flat series counts as Sharpe 0.
pub fn sharpe_variance(series: &[&[f64]]) -> f64 {
    let s: Vec<f64> = series
        .iter()
        .map(|r| {
            let (m, sd, _, _) = moments(r);
            if sd > FLAT_SD {
                m / sd
            } else {
                0.0
            }
        })
        .collect();
    if s.len() < 2 {
        return 0.0;
    }
    let mean = s.iter().sum::<f64>() / s.len() as f64;
    s.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (s.len() - 1) as f64
}

/// Probability of backtest overfitting by combinatorially symmetric cross-validation (Bailey,
/// Borwein, Lopez de Prado & Zhu 2017). `trials[n]` is config n's per-period returns, all on
/// the same dates. The dates are cut into `blocks` equal blocks (even, 2..=20; a remainder at
/// the start is dropped). For every way of choosing half the blocks as in-sample, the config
/// with the best in-sample Sharpe is ranked by its Sharpe on the other half; PBO is the share
/// of splits where it lands at or below the median (logit of its relative rank <= 0).
/// None with fewer than two trials, unequal lengths or blocks under two periods.
pub fn pbo(trials: &[&[f64]], blocks: usize) -> Option<f64> {
    let n = trials.len();
    if n < 2 || !(2..=20).contains(&blocks) || !blocks.is_multiple_of(2) {
        return None;
    }
    let t = trials[0].len();
    if trials.iter().any(|r| r.len() != t) || t / blocks < 2 {
        return None;
    }
    let len = t / blocks;
    let skip = t - len * blocks;
    // Per (trial, block): count, sum and sum of squares.
    let sums: Vec<Vec<(f64, f64)>> = trials
        .iter()
        .map(|r| {
            (0..blocks)
                .map(|b| {
                    let w = &r[skip + b * len..skip + (b + 1) * len];
                    (w.iter().sum(), w.iter().map(|x| x * x).sum())
                })
                .collect()
        })
        .collect();
    let sharpe = |k: usize, mask: u32| {
        let (mut s, mut q, mut c) = (0.0, 0.0, 0.0);
        for (b, (bs, bq)) in sums[k].iter().enumerate() {
            if (mask >> b) & 1 == 1 {
                s += bs;
                q += bq;
                c += len as f64;
            }
        }
        let m = s / c;
        let var = (q - c * m * m) / (c - 1.0);
        let sd = var.max(0.0).sqrt();
        if sd > FLAT_SD {
            m / sd
        } else {
            0.0
        }
    };
    let all = (1u32 << blocks) - 1;
    let half = (blocks / 2) as u32;
    let (mut splits, mut overfit) = (0u32, 0u32);
    for mask in 0..=all {
        if mask.count_ones() != half {
            continue;
        }
        let mut best = (0usize, f64::NEG_INFINITY);
        for k in 0..n {
            let s = sharpe(k, mask);
            if s > best.1 {
                best = (k, s);
            }
        }
        let oos: Vec<f64> = (0..n).map(|k| sharpe(k, all ^ mask)).collect();
        let me = oos[best.0];
        let below = oos.iter().filter(|x| **x < me).count() as f64;
        let ties = oos.iter().filter(|x| **x == me).count() as f64 - 1.0;
        // Rank 1..=N (ties share the middle rank); w = rank / (N + 1), logit <= 0 iff w <= 1/2.
        let w = (below + 1.0 + ties / 2.0) / (n as f64 + 1.0);
        splits += 1;
        if w <= 0.5 {
            overfit += 1;
        }
    }
    Some(f64::from(overfit) / f64::from(splits))
}

/// Blocks for [`pbo`]: 16 when every block gets at least a month of trading days, else 8.
pub fn pbo_blocks(periods: usize) -> usize {
    if periods >= 16 * 21 {
        16
    } else {
        8
    }
}

fn sd(x: &[f64], mean: f64) -> f64 {
    if x.len() < 2 {
        return 0.0;
    }
    (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (x.len() - 1) as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_growth_has_no_drawdown_and_matches_cagr() {
        let r = vec![0.001; 252];
        let s = stats(&r, &vec![0.0; 252], 365.25);
        assert!((s.cagr - (1.001f64.powi(252) - 1.0)).abs() < 1e-9);
        assert_eq!(s.max_dd, 0.0);
        assert_eq!(s.sharpe, 0.0, "zero variance is flat, not infinite");
    }

    #[test]
    fn drawdown_and_calmar() {
        let r = [0.10, -0.20, 0.05];
        let s = stats(&r, &[0.0; 3], 365.25);
        assert!((s.max_dd - 0.2).abs() < 1e-12);
        assert!((s.calmar - s.cagr / 0.2).abs() < 1e-12);
    }

    #[test]
    fn normal_quantiles_round_trip() {
        for p in [1e-6, 0.01, 0.025, 0.3, 0.5, 0.9, 0.975, 0.999_99] {
            assert!((norm_cdf(norm_inv(p)) - p).abs() < 1e-6, "{p}");
        }
        assert!((norm_cdf(1.96) - 0.975).abs() < 1e-4);
        assert!((norm_inv(0.975) - 1.959_964).abs() < 1e-6);
    }

    #[test]
    fn sharpe_standard_error_matches_hand_values() {
        // Mean 10%, sample sd 7.07%: Sharpe sqrt(2), skew 0, kurtosis 2.5.
        // Var = (1 - 0 + 1.5 / 4 x 2) / 4 = 0.4375, SE = 0.661438.
        let r = [0.1, 0.2, 0.0, 0.1, 0.1];
        let (m, sd, sk, ku) = moments(&r);
        assert!((sharpe_se(m / sd, sk, ku, r.len()) - 0.661_438).abs() < 1e-6);
        // Normal returns reduce to Lo's (1 + SR^2 / 2) / (T - 1): annual Sharpe 0.5 over 20
        // years of days has an annual SE of 0.2237 (the research note's "about 0.22").
        let sr = 0.5 / ANN.sqrt();
        let se = sharpe_se(sr, 0.0, 3.0, 5040) * ANN.sqrt();
        assert!((se - ((1.0 + sr * sr / 2.0) / 5039.0).sqrt() * ANN.sqrt()).abs() < 1e-12);
        assert!((se - 0.2237).abs() < 1e-4, "{se}");
        // Negative skew and fat tails widen it.
        assert!(sharpe_se(0.1, -1.0, 8.0, 500) > sharpe_se(0.1, 0.0, 3.0, 500));
        assert!(sharpe_se(0.1, 0.0, 3.0, 1).is_nan());
    }

    #[test]
    fn psr_and_dsr_match_hand_computed_values() {
        // PSR(0) = N(sqrt(2) x 2 / sqrt(1.75)) = N(2.13809) = 0.983745.
        let r = [0.1, 0.2, 0.0, 0.1, 0.1];
        assert!((psr(&r, 0.0).unwrap() - 0.983_745).abs() < 1e-5);
        // 100 trials whose Sharpes vary with variance 0.25: the luckiest is expected at
        // 0.5 x (0.4228 Z(0.99) + 0.5772 Z(1 - 1/(100 e))) = 1.265301, and DSR = 0.589062.
        assert!((expected_max_sharpe(0.25, 100) - 1.265_301).abs() < 1e-5);
        assert!((dsr(&r, 0.25, 100).unwrap() - 0.589_062).abs() < 1e-4);
        // A skewed series: Sharpe 0.4905, skew -0.5545, kurtosis 2.8879.
        let r2 = [0.3, 0.05, 0.1, -0.2, 0.15, 0.08];
        assert!((psr(&r2, 0.0).unwrap() - 0.824_280).abs() < 1e-5);
        assert!((dsr(&r2, 0.3, 1564).unwrap() - 0.004_865).abs() < 1e-5);
        // More trials, higher bar; no spread, no answer; one trial is no deflation.
        assert!(dsr(&r, 0.25, 10_000).unwrap() < dsr(&r, 0.25, 100).unwrap());
        assert!(psr(&[0.1; 5], 0.0).is_none());
        assert_eq!(expected_max_sharpe(0.25, 1), 0.0);
        assert_eq!(dsr(&r, 0.25, 1), psr(&r, 0.0));
    }

    #[test]
    fn expected_max_sharpe_factors_match_the_research_table() {
        // (1 - g) Z(1 - 1/N) + g Z(1 - 1/(N e)) for unit variance.
        for (n, f) in [(37, 2.16), (600, 3.11), (5_243, 3.70), (121_000, 4.43)] {
            let got = expected_max_sharpe(1.0, n);
            assert!((got - f).abs() < 0.01, "N={n}: {got}");
        }
        assert!(
            (expected_max_sharpe(4.0, 600) - 2.0 * expected_max_sharpe(1.0, 600)).abs() < 1e-12
        );
    }

    #[test]
    fn sharpe_variance_is_the_sample_variance_of_per_period_sharpes() {
        let a = [0.1, 0.2, 0.0, 0.1, 0.1]; // Sharpe sqrt(2)
        let b = [0.0; 5]; // flat: 0
        let v = sharpe_variance(&[&a, &b]);
        assert!((v - 1.0).abs() < 1e-12, "{v}");
        assert_eq!(sharpe_variance(&[&a]), 0.0);
    }

    /// Deterministic uniform(-0.5, 0.5) noise (splitmix64).
    fn noise(seed: u64, n: usize) -> Vec<f64> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
                let mut z = x;
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                z ^= z >> 31;
                (z >> 11) as f64 / (1u64 << 53) as f64 - 0.5
            })
            .collect()
    }

    #[test]
    fn pbo_hand_cases() {
        // Two blocks of two days. A wins the first block and loses the second; B the reverse.
        // Either way the in-sample winner is last out of sample: PBO = 1.
        let a = [0.02, 0.01, -0.01, -0.02];
        let b = [-0.01, -0.02, 0.02, 0.01];
        assert_eq!(pbo(&[&a, &b], 2), Some(1.0));
        // C beats D in both blocks: the in-sample winner always wins out of sample: PBO = 0.
        let c = [0.02, 0.01, 0.03, 0.01];
        let d = [0.01, -0.01, 0.0, -0.01];
        assert_eq!(pbo(&[&c, &d], 2), Some(0.0));
        // Unusable inputs.
        assert_eq!(pbo(&[&a], 2), None);
        assert_eq!(pbo(&[&a, &b], 3), None);
        assert_eq!(pbo(&[&a, &b[..3]], 2), None);
        assert_eq!(pbo(&[&a, &b], 4), None, "blocks of one day");
    }

    #[test]
    fn pbo_is_near_half_for_noise_and_zero_for_real_skill() {
        // Skill-less configs: the in-sample winner is a coin flip out of sample. One matrix's
        // PBO is noisy (its splits share data), so average 12 independent ones.
        let (n, t) = (20u64, 16 * 30);
        let mean = (0..12u64)
            .map(|m| {
                let rows: Vec<Vec<f64>> = (0..n).map(|k| noise(1_000 * m + k, t)).collect();
                let refs: Vec<&[f64]> = rows.iter().map(Vec::as_slice).collect();
                pbo(&refs, 16).unwrap()
            })
            .sum::<f64>()
            / 12.0;
        assert!((0.4..=0.6).contains(&mean), "pure noise: {mean}");
        // Give config 0 a drift far above the noise: it wins every split, in and out.
        let mut rows: Vec<Vec<f64>> = (0..n).map(|k| noise(k, t)).collect();
        for x in &mut rows[0] {
            *x += 0.3;
        }
        let refs: Vec<&[f64]> = rows.iter().map(Vec::as_slice).collect();
        assert_eq!(pbo(&refs, 8), Some(0.0));
        assert_eq!(pbo_blocks(2_000), 16);
        assert_eq!(pbo_blocks(200), 8);
    }

    #[test]
    fn calmar_score_floors_drawdown() {
        let s = Stats {
            cagr: 0.03,
            max_dd: 0.0,
            ..Stats::default()
        };
        assert!((Score::Calmar.of(&s) - 0.6).abs() < 1e-12);
    }
}
