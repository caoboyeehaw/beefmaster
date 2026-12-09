//! Research documents: a strategy performance sheet as JSON (what the UI renders) plus a
//! generated PDF, both stored under `<home>/research/docs/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Backtest metrics for one equity curve (same fields as `bm_backtest::Metrics`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct DocMetrics {
    pub total_return: f64,
    pub cagr: f64,
    pub vol: f64,
    pub sharpe: f64,
    pub sortino: f64,
    /// Positive fraction, 0.23 = -23%.
    pub max_drawdown: f64,
    pub calmar: f64,
    pub win_rate: Option<f64>,
    pub profit_factor: Option<f64>,
    pub exposure: f64,
    pub trades: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct ResearchDoc {
    pub id: String,
    pub title: String,
    /// Research agent id, e.g. `research-2`.
    pub author: String,
    pub author_name: String,
    /// `model/effort` the author ran with.
    pub author_model: String,
    #[ts(type = "number")]
    pub created_at: i64,
    /// The goal the user gave the round.
    pub goal: String,
    pub strategy: String,
    pub strategy_name: String,
    pub params: BTreeMap<String, f64>,
    pub symbols: Vec<String>,
    pub benchmark_symbol: String,
    /// `YYYY-MM-DD`.
    pub start: String,
    pub end: String,
    pub metrics: DocMetrics,
    pub benchmark_metrics: DocMetrics,
    /// In-sample / out-of-sample metrics when the sheet has a sub-period split.
    pub is_metrics: Option<DocMetrics>,
    pub oos_metrics: Option<DocMetrics>,
    pub split_date: Option<String>,
    /// Equity curves (downsampled), unix seconds / account value.
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub benchmark: Vec<f64>,
    /// The agent's write-up.
    pub writeup: String,
    pub caveats: Vec<String>,
    /// The lead's review note.
    pub review: Option<String>,
    pub synthetic_options: bool,
}

/// One row of the Library list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DocSummary {
    pub id: String,
    pub title: String,
    pub author: String,
    pub author_name: String,
    #[ts(type = "number")]
    pub created_at: i64,
    pub strategy: String,
    pub strategy_name: String,
    pub symbols: Vec<String>,
    pub start: String,
    pub end: String,
    pub cagr: f64,
    pub benchmark_cagr: f64,
    pub sharpe: f64,
    pub max_drawdown: f64,
    pub trades: u32,
    /// Viability as a trading strategy, 0-100, relative to the best sheet in the Library:
    /// the best scores 100 and every other is scaled against it, so ratings move whenever
    /// a better (or the best) sheet is added or removed. See [`viability`].
    pub rating: u32,
}

/// Raw viability score (>= 0) of one sheet; [`ratings`] scales it to 0-100.
///
/// Quality is Sharpe, weighted 60% out-of-sample when the sheet has a split, plus half the
/// Sharpe edge over buy-and-hold. It is then discounted for few trades (full credit from 20),
/// drawdown beyond 20%, out-of-sample Sharpe falling below in-sample, and model-priced options.
pub fn viability(d: &ResearchDoc) -> f64 {
    let m = &d.metrics;
    let oos = d.oos_metrics.as_ref().map_or(m.sharpe, |o| o.sharpe);
    let quality = 0.4 * m.sharpe.clamp(-1.0, 3.0) + 0.6 * oos.clamp(-1.0, 3.0);
    let edge = (m.sharpe - d.benchmark_metrics.sharpe).clamp(-1.5, 1.5);
    let base = quality + 0.5 * edge;
    if !base.is_finite() || base <= 0.0 {
        return 0.0;
    }
    let sample = (f64::from(m.trades) / 20.0).min(1.0).sqrt();
    let drawdown = 1.0 / (1.0 + 2.0 * (m.max_drawdown - 0.2).max(0.0));
    let consistency = match (&d.is_metrics, &d.oos_metrics) {
        (Some(i), Some(o)) if i.sharpe > 0.0 => 0.7 + 0.3 * (o.sharpe / i.sharpe).clamp(0.0, 1.0),
        (Some(_), Some(o)) if o.sharpe > 0.0 => 1.0,
        (Some(_), Some(_)) => 0.7,
        _ => 0.85,
    };
    let model = if d.synthetic_options { 0.9 } else { 1.0 };
    base * sample * drawdown * consistency * model
}

/// Scale raw scores so the best is 100 (all 0 when nothing scores above 0).
pub fn ratings(raw: &[f64]) -> Vec<u32> {
    let best = raw.iter().copied().fold(0.0_f64, f64::max);
    raw.iter()
        .map(|r| {
            if best > 0.0 {
                (100.0 * r.max(0.0) / best).round() as u32
            } else {
                0
            }
        })
        .collect()
}

impl ResearchDoc {
    pub fn summary(&self) -> DocSummary {
        DocSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            author: self.author.clone(),
            author_name: self.author_name.clone(),
            created_at: self.created_at,
            strategy: self.strategy.clone(),
            strategy_name: self.strategy_name.clone(),
            symbols: self.symbols.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            cagr: self.metrics.cagr,
            benchmark_cagr: self.benchmark_metrics.cagr,
            sharpe: self.metrics.sharpe,
            max_drawdown: self.metrics.max_drawdown,
            trades: self.metrics.trades,
            rating: 0,
        }
    }
}

/// Ids are `[a-z0-9-]` only, so they can never escape the docs directory.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Directory of stored documents.
#[derive(Debug, Clone)]
pub struct Library {
    dir: PathBuf,
}

impl Library {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Write `<id>.json` and `<id>.pdf`.
    pub fn save(&self, doc: &ResearchDoc) -> Result<(), String> {
        if !valid_id(&doc.id) {
            return Err(format!("bad document id `{}`", doc.id));
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
        std::fs::write(self.dir.join(format!("{}.json", doc.id)), json)
            .map_err(|e| e.to_string())?;
        std::fs::write(self.pdf_path(&doc.id), crate::sheet::render_pdf(doc))
            .map_err(|e| e.to_string())
    }

    pub fn get(&self, id: &str) -> Result<ResearchDoc, String> {
        if !valid_id(id) {
            return Err(format!("bad document id `{id}`"));
        }
        let s = std::fs::read_to_string(self.dir.join(format!("{id}.json")))
            .map_err(|_| format!("no document `{id}`"))?;
        serde_json::from_str(&s).map_err(|e| format!("document `{id}`: {e}"))
    }

    pub fn pdf_path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.pdf"))
    }

    /// All documents, newest first, each rated against the whole Library.
    pub fn list(&self) -> Vec<DocSummary> {
        let docs: Vec<ResearchDoc> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| std::fs::read_to_string(e.path()).ok())
            .filter_map(|s| serde_json::from_str::<ResearchDoc>(&s).ok())
            .collect();
        let raw: Vec<f64> = docs.iter().map(viability).collect();
        let mut v: Vec<DocSummary> = docs
            .iter()
            .zip(ratings(&raw))
            .map(|(d, r)| DocSummary {
                rating: r,
                ..d.summary()
            })
            .collect();
        v.sort_by_key(|d| std::cmp::Reverse(d.created_at));
        v
    }
}
