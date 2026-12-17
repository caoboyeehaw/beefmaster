//! Monte Carlo on a finished backtest: resample its daily returns or its trades with replacement
//! to see how much of the result was path luck.
//!
//! Resampling destroys serial dependence (trends, volatility clusters), so the bands describe
//! "this return stream in a different order", not a forecast.

use crate::types::{BacktestError, BacktestResult, Result};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const MAX_PATHS: u32 = 5_000;
/// Cap on `paths x steps` so memory stays bounded (f64 each).
const MAX_CELLS: usize = 8_000_000;
const MIN_TRADES: usize = 5;
const STANDARD_DD: [f64; 5] = [10.0, 20.0, 30.0, 40.0, 50.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum McMode {
    /// Bootstrap the daily returns of the equity curve.
    Daily,
    /// Bootstrap the dollar P&L of the trades, added one after another.
    Trades,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct McSpec {
    pub mode: McMode,
    /// Simulated paths (max 5000).
    pub paths: u32,
    /// Steps per path: bars for `daily`, trades for `trades`. Default: as many as the real run.
    pub horizon: Option<u32>,
    pub seed: u64,
    /// Drawdown (percent) whose probability is reported on its own.
    pub dd_threshold_pct: f64,
}

impl Default for McSpec {
    fn default() -> Self {
        Self {
            mode: McMode::Daily,
            paths: 1_000,
            horizon: None,
            seed: 42,
            dd_threshold_pct: 20.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DdProb {
    pub threshold_pct: f64,
    /// Share of paths whose max drawdown reached the threshold.
    pub prob: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct McResult {
    pub mode: McMode,
    pub paths: u32,
    /// Points per band (steps + 1, the first is the starting equity).
    pub steps: u32,
    pub initial: f64,
    pub p05: Vec<f64>,
    pub p25: Vec<f64>,
    pub p50: Vec<f64>,
    pub p75: Vec<f64>,
    pub p95: Vec<f64>,
    /// The real run on the same step axis (daily: its equity; trades: start + running P&L).
    pub actual: Vec<f64>,
    /// Share of paths that end below the starting equity.
    pub prob_loss: f64,
    pub dd_threshold_pct: f64,
    pub prob_dd_threshold: f64,
    pub dd_probs: Vec<DdProb>,
    pub median_max_dd: f64,
    pub p95_max_dd: f64,
    pub median_final: f64,
    pub p05_final: f64,
    pub p95_final: f64,
    pub actual_final: f64,
    pub actual_max_dd: f64,
    /// Share of paths ending below the real run's final equity (luck rank of the real result).
    pub actual_percentile: f64,
    pub notes: Vec<String>,
}

/// SplitMix64: small, seedable, good enough for resampling.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        ((u128::from(self.next()) * n as u128) >> 64) as usize
    }
}

/// Nearest-rank percentile of an unsorted slice (`q` in 0..=1).
fn quantile(v: &mut [f64], q: f64) -> f64 {
    let k = ((v.len() - 1) as f64 * q).round() as usize;
    *v.select_nth_unstable_by(k, f64::total_cmp).1
}

fn max_dd(path: impl Iterator<Item = f64>) -> f64 {
    let (mut peak, mut dd) = (f64::MIN, 0.0f64);
    for e in path {
        peak = peak.max(e);
        if peak > 0.0 {
            dd = dd.max(1.0 - e / peak);
        }
    }
    dd
}

pub fn monte_carlo(res: &BacktestResult, spec: &McSpec) -> Result<McResult> {
    let initial = res.equity[0];
    let (steps_src, actual): (Vec<f64>, Vec<f64>) = match spec.mode {
        McMode::Daily => (
            res.equity.windows(2).map(|w| w[1] / w[0] - 1.0).collect(),
            res.equity.clone(),
        ),
        McMode::Trades => {
            let mut tr: Vec<_> = res.trades.iter().collect();
            tr.sort_by_key(|t| t.exit_t);
            if tr.len() < MIN_TRADES {
                return Err(BacktestError::Invalid(format!(
                    "Monte Carlo on trades needs at least {MIN_TRADES} trades, this run has {}",
                    tr.len()
                )));
            }
            let pnl: Vec<f64> = tr.iter().map(|t| t.pnl).collect();
            let mut run = initial;
            let actual = std::iter::once(initial)
                .chain(pnl.iter().map(|p| {
                    run += p;
                    run
                }))
                .collect();
            (pnl, actual)
        }
    };
    if steps_src.len() < 2 {
        return Err(BacktestError::Invalid("not enough data to resample".into()));
    }
    if !(spec.dd_threshold_pct.is_finite()
        && spec.dd_threshold_pct > 0.0
        && spec.dd_threshold_pct < 100.0)
    {
        return Err(BacktestError::Invalid(
            "dd_threshold_pct must be in (0, 100)".into(),
        ));
    }
    let horizon = spec
        .horizon
        .map_or(steps_src.len(), |h| (h as usize).clamp(2, 20_000));
    let mut paths = spec.paths.clamp(10, MAX_PATHS) as usize;
    let mut notes = Vec::new();
    if paths * horizon > MAX_CELLS {
        paths = (MAX_CELLS / horizon).max(10);
        notes.push(format!("paths reduced to {paths} to bound memory"));
    }

    let mut rng = Rng(spec.seed ^ 0xA5A5_5A5A_1234_4321);
    // Step-major matrix: column `s` holds every path's equity at step `s`.
    let mut mat = vec![0.0f64; (horizon + 1) * paths];
    let mut dds = Vec::with_capacity(paths);
    for p in 0..paths {
        let mut e = initial;
        mat[p] = e;
        let (mut peak, mut dd) = (e, 0.0f64);
        for s in 1..=horizon {
            let x = steps_src[rng.below(steps_src.len())];
            e = match spec.mode {
                McMode::Daily => e * (1.0 + x),
                McMode::Trades => e + x,
            };
            mat[s * paths + p] = e;
            peak = peak.max(e);
            if peak > 0.0 {
                dd = dd.max(1.0 - e / peak);
            }
        }
        dds.push(dd);
    }

    let mut bands: [Vec<f64>; 5] = Default::default();
    for s in 0..=horizon {
        let col = &mut mat[s * paths..(s + 1) * paths];
        for (b, q) in bands.iter_mut().zip([0.05, 0.25, 0.5, 0.75, 0.95]) {
            b.push(quantile(col, q));
        }
    }
    let finals: Vec<f64> = (0..paths).map(|p| mat[horizon * paths + p]).collect();
    let n = paths as f64;
    let share = |f: &dyn Fn(f64) -> bool| finals.iter().filter(|x| f(**x)).count() as f64 / n;
    let dd_share = |th: f64| dds.iter().filter(|d| **d >= th / 100.0).count() as f64 / n;

    let mut thresholds: Vec<f64> = STANDARD_DD.to_vec();
    if !thresholds.contains(&spec.dd_threshold_pct) {
        thresholds.push(spec.dd_threshold_pct);
        thresholds.sort_by(f64::total_cmp);
    }
    let actual_final = *actual.last().unwrap_or(&initial);
    let mut f_sorted = finals.clone();
    let mut dd_sorted = dds.clone();
    let [p05, p25, p50, p75, p95] = bands;
    Ok(McResult {
        mode: spec.mode,
        paths: paths as u32,
        steps: horizon as u32 + 1,
        initial,
        p05,
        p25,
        p50,
        p75,
        p95,
        prob_loss: share(&|x| x < initial),
        dd_threshold_pct: spec.dd_threshold_pct,
        prob_dd_threshold: dd_share(spec.dd_threshold_pct),
        dd_probs: thresholds
            .iter()
            .map(|t| DdProb {
                threshold_pct: *t,
                prob: dd_share(*t),
            })
            .collect(),
        median_max_dd: quantile(&mut dd_sorted, 0.5),
        p95_max_dd: quantile(&mut dd_sorted, 0.95),
        median_final: quantile(&mut f_sorted, 0.5),
        p05_final: quantile(&mut f_sorted, 0.05),
        p95_final: quantile(&mut f_sorted, 0.95),
        actual_max_dd: max_dd(actual.iter().copied()),
        actual_percentile: share(&|x| x < actual_final),
        actual_final,
        actual,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::Analytics;
    use crate::types::{Metrics, TradeRecord};

    fn result(equity: Vec<f64>, trades: Vec<TradeRecord>) -> BacktestResult {
        let n = equity.len();
        BacktestResult {
            strategy: "x".into(),
            name: "x".into(),
            symbols: vec![],
            benchmark_symbol: "SPY".into(),
            synthetic_option_prices: false,
            t: (0..n as i64).map(|k| k * 86_400).collect(),
            benchmark: equity.clone(),
            hold: Vec::new(),
            drawdown: vec![0.0; n],
            equity,
            metrics: Metrics::default(),
            benchmark_metrics: Metrics::default(),
            trades,
            notes: vec![],
            analytics: Analytics::default(),
            effective_bets: None,
        }
    }

    fn trade(pnl: f64, k: i64) -> TradeRecord {
        TradeRecord {
            symbol: "X".into(),
            label: "long".into(),
            entry_t: k,
            exit_t: k + 1,
            pnl,
            ret: pnl / 1000.0,
            open: false,
        }
    }

    #[test]
    fn seeded_runs_repeat_and_bands_are_ordered() {
        let eq: Vec<f64> = (0..300)
            .scan(100.0, |e, k| {
                *e *= 1.0 + if k % 3 == 0 { -0.01 } else { 0.006 };
                Some(*e)
            })
            .collect();
        let r = result(eq, vec![]);
        let a = monte_carlo(&r, &McSpec::default()).unwrap();
        let b = monte_carlo(&r, &McSpec::default()).unwrap();
        assert_eq!(a, b, "same seed, same answer");
        let c = monte_carlo(
            &r,
            &McSpec {
                seed: 7,
                ..McSpec::default()
            },
        )
        .unwrap();
        assert_ne!(a.p50, c.p50);
        assert_eq!(a.steps, 300);
        for s in 0..a.steps as usize {
            assert!(a.p05[s] <= a.p25[s] && a.p25[s] <= a.p50[s]);
            assert!(a.p50[s] <= a.p75[s] && a.p75[s] <= a.p95[s]);
        }
        assert_eq!(a.p05[0], a.initial);
        assert!(a.dd_probs.windows(2).all(|w| w[0].prob >= w[1].prob));
        assert!(a.p95_max_dd >= a.median_max_dd);
    }

    #[test]
    fn a_constant_loser_always_breaches_the_drawdown_and_loses() {
        let eq: Vec<f64> = (0..101).map(|k| 100.0 * 0.99f64.powi(k)).collect();
        let r = result(eq, vec![]);
        let m = monte_carlo(&r, &McSpec::default()).unwrap();
        assert_eq!(m.prob_loss, 1.0);
        assert_eq!(m.prob_dd_threshold, 1.0, "0.99^100 is a 63% drawdown");
        assert!((m.median_final - 100.0 * 0.99f64.powi(100)).abs() < 1e-9);
        assert!(m.p05.iter().zip(&m.p95).all(|(a, b)| (a - b).abs() < 1e-9));
    }

    #[test]
    fn trade_bootstrap_adds_pnl_and_needs_enough_trades() {
        let r = result(vec![1000.0, 1000.0], vec![trade(10.0, 0), trade(10.0, 2)]);
        let err = monte_carlo(
            &r,
            &McSpec {
                mode: McMode::Trades,
                ..McSpec::default()
            },
        );
        assert!(err.is_err());

        let trades: Vec<_> = (0..20)
            .map(|k| trade(if k % 4 == 0 { -30.0 } else { 20.0 }, k * 2))
            .collect();
        let r = result(vec![1000.0, 1000.0], trades);
        let m = monte_carlo(
            &r,
            &McSpec {
                mode: McMode::Trades,
                paths: 500,
                ..McSpec::default()
            },
        )
        .unwrap();
        assert_eq!(m.steps, 21);
        // Real run: 5 losers (-150) and 15 winners (+300).
        assert!((m.actual_final - 1150.0).abs() < 1e-9);
        // Every path stays within the extremes of the trade outcomes.
        assert!(m.p95.iter().all(|x| *x <= 1000.0 + 20.0 * 20.0 + 1e-9));
        assert!(m.median_final > 1000.0 && m.prob_loss < 0.2);
    }

    #[test]
    fn rejects_bad_threshold_and_bounds_memory() {
        let eq: Vec<f64> = (0..50).map(|k| 100.0 + k as f64).collect();
        let r = result(eq, vec![]);
        let bad = McSpec {
            dd_threshold_pct: 0.0,
            ..McSpec::default()
        };
        assert!(monte_carlo(&r, &bad).is_err());
        let big = McSpec {
            paths: 5_000,
            horizon: Some(5_000),
            ..McSpec::default()
        };
        let m = monte_carlo(&r, &big).unwrap();
        assert!(m.paths < 5_000 && m.notes.len() == 1);
    }
}
