//! Backtest history: one [`BlendRun`] per backtest of a blend, wherever it ran (the Blend tab,
//! the blend search, a research round or the strategy lab). The app keeps them on disk so every
//! blend's past results can be looked at again; the lab writes them for the blends it builds.

use bm_backtest::{BacktestResult, Metrics};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most points kept for a curve; longer curves are thinned evenly (first and last kept).
pub const MAX_POINTS: usize = 1500;

/// Where a run came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RunSource {
    /// A backtest started from the Blend tab.
    #[default]
    App,
    /// A candidate from the blend search.
    Search,
    /// A research round's blend test.
    Research,
    /// The strategy lab on daily bars (`bm-lab`).
    LabDaily,
    /// The strategy lab's yearly walk-forward folds (`bm-lab fold-blend` / `zoo`).
    LabFolds,
    /// A forward paper track: recorded close by close after the blend was saved, never a
    /// backtest (`bm-app` `blend_track`).
    Paper,
    /// A crash test on `bm-lab`'s synthetic stress scenarios (generated prices, not market
    /// data; `bm-app` `blend_stress`). No curve; the per-scenario table is stored beside it.
    Stress,
}

/// One strategy's share of a run.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct SleeveContribution {
    pub label: String,
    /// Average share of capital, 0..1.
    pub weight: f64,
    /// Profit it added, as a fraction of starting capital.
    pub contribution: f64,
    /// The strategy alone over the same window, when known.
    pub alone: Option<Metrics>,
}

/// One backtest of one blend.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BlendRun {
    /// Unique per run (`<blend id>-<unix ms>` by convention).
    pub id: String,
    pub blend_id: String,
    pub blend_name: String,
    /// When it ran (unix seconds).
    #[ts(type = "number")]
    pub at: i64,
    pub source: RunSource,
    /// Bar times (unix seconds), equity and benchmark on the same times, both starting at 1.
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub benchmark: Vec<f64>,
    pub benchmark_symbol: String,
    /// Start of the out-of-sample part, when the run had one.
    #[ts(type = "number | null")]
    pub split_t: Option<i64>,
    pub metrics: Metrics,
    pub benchmark_metrics: Metrics,
    pub is_metrics: Option<Metrics>,
    pub oos_metrics: Option<Metrics>,
    pub sleeves: Vec<SleeveContribution>,
    /// "daily" or "yearly".
    pub bars: String,
    /// Option legs priced with a model.
    pub synthetic_option_prices: bool,
    /// Ran on made-up test data, never real prices: hide from rankings.
    pub synthetic_data: bool,
    pub notes: Vec<String>,
    /// The blend as it was when it ran (JSON), so later edits don't rewrite history.
    pub blend_json: String,
    /// Effective number of independent bets the split held (allocating blends; absent on
    /// older runs and elsewhere). See `BacktestResult::effective_bets`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub effective_bets: Option<f64>,
}

/// Thin a curve to at most `max` points, keeping the first and last.
pub fn thin_index(n: usize, max: usize) -> Vec<usize> {
    if n <= max || max < 2 {
        return (0..n).collect();
    }
    let mut out: Vec<usize> = (0..max)
        .map(|k| ((k as f64) * (n - 1) as f64 / (max - 1) as f64).round() as usize)
        .collect();
    out.dedup();
    out
}

impl BlendRun {
    /// A run from a daily backtest result. Curves are rescaled to start at 1 and thinned.
    pub fn from_result(
        blend: &crate::Blend,
        r: &BacktestResult,
        source: RunSource,
        at: i64,
    ) -> Self {
        let keep = thin_index(r.t.len(), MAX_POINTS);
        let norm = |v: &[f64]| -> Vec<f64> {
            let b = v.first().copied().filter(|x| *x > 0.0).unwrap_or(1.0);
            keep.iter()
                .map(|&k| v.get(k).map_or(f64::NAN, |x| x / b))
                .collect()
        };
        let mut sleeves: Vec<SleeveContribution> = Vec::new();
        let cap = r
            .equity
            .first()
            .copied()
            .filter(|x| *x > 0.0)
            .unwrap_or(1.0);
        for tr in &r.trades {
            let label = tr.symbol.clone();
            if label.is_empty() {
                continue;
            }
            match sleeves.iter_mut().find(|s| s.label == label) {
                Some(s) => s.contribution += tr.pnl / cap,
                None => sleeves.push(SleeveContribution {
                    label,
                    contribution: tr.pnl / cap,
                    ..Default::default()
                }),
            }
        }
        Self {
            id: format!("{}-{}", blend.id, at * 1000),
            blend_id: blend.id.clone(),
            blend_name: blend.name.clone(),
            at,
            source,
            t: keep.iter().map(|&k| r.t[k]).collect(),
            equity: norm(&r.equity),
            benchmark: norm(&r.benchmark),
            benchmark_symbol: r.benchmark_symbol.clone(),
            split_t: None,
            metrics: r.metrics.clone(),
            benchmark_metrics: r.benchmark_metrics.clone(),
            is_metrics: None,
            oos_metrics: None,
            sleeves,
            bars: "daily".into(),
            synthetic_option_prices: r.synthetic_option_prices,
            synthetic_data: false,
            notes: r.notes.clone(),
            blend_json: serde_json::to_string(blend).unwrap_or_default(),
            effective_bets: r.effective_bets,
        }
    }
}
