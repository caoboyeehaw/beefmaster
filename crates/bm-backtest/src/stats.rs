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
                (last / 100.0).clamp(0.0, 0.25)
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
    fn calmar_score_floors_drawdown() {
        let s = Stats {
            cagr: 0.03,
            max_dd: 0.0,
            ..Stats::default()
        };
        assert!((Score::Calmar.of(&s) - 0.6).abs() < 1e-12);
    }
}
