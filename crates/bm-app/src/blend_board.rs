//! Leaderboard of every saved blend (`blend_board {sort?, include_deleted?}`): one row per blend
//! with its latest backtest against the benchmark, the out-of-sample Sharpe, the latest crash test
//! (synthetic scenarios, not market data), the forward paper track, the report's flags and its
//! one-line verdict, so blends compare at a glance.
//!
//! Each row is the blend's report (`blend_report::build`) cut down, so flags and verdicts read
//! exactly as on the report. It only reads stored runs, crash tables and track ledgers: the
//! history and the walk-forward runs are read once for the whole board, nothing is backtested and
//! nothing is written. Missing evidence is `null`, never zero.

use crate::blend_history::{self, RunSummary};
use crate::blend_report::{self, BlendReport, ReportFlag};
use crate::{blend_track, now, AppService};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use ts_rs::TS;

/// What the board is sorted by (best first; rows without that evidence go last).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum BoardSort {
    /// Latest backtest's CAGR.
    Cagr,
    /// Latest backtest's Sharpe.
    #[default]
    Sharpe,
    /// Out-of-sample Sharpe of the backtest's split.
    OosSharpe,
    /// Fewest crash-test blow-ups, then the shallowest worst-scenario median drawdown.
    CrashSafety,
    /// Forward paper track's return.
    ForwardReturn,
}

/// The latest backtest against its benchmark.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BoardBacktest {
    pub run_id: String,
    pub years: f64,
    pub end_date: String,
    /// Ran on made-up test prices, not market history.
    pub synthetic_data: bool,
    pub benchmark_symbol: String,
    pub cagr: Option<f64>,
    pub sharpe: Option<f64>,
    pub max_drawdown: Option<f64>,
    pub benchmark_cagr: Option<f64>,
    pub benchmark_sharpe: Option<f64>,
    pub benchmark_max_drawdown: Option<f64>,
}

/// The latest crash test. **Synthetic scenarios, not market data.**
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BoardCrash {
    pub run_id: String,
    /// "Synthetic scenarios, not market data".
    pub label: String,
    pub seeds: u32,
    /// Title of the scenario with the deepest median drawdown.
    pub worst_scenario: String,
    /// Its median max drawdown.
    pub worst_dd: Option<f64>,
    /// Seeds that lost `BLOWUP_DD` or more, over every scenario.
    pub blowups: u32,
    pub blowup_dd: f64,
}

/// The forward paper track (open one, else the newest).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BoardForward {
    pub run_id: String,
    pub open: bool,
    pub start_date: String,
    /// Closes booked.
    pub days: u32,
    /// At least `MIN_DAYS` closes.
    pub enough: bool,
    /// `null` before the first close.
    pub total_return: Option<f64>,
    /// SPY over the same closes.
    pub benchmark_return: Option<f64>,
    /// Return minus SPY's.
    pub vs_benchmark: Option<f64>,
}

/// One blend on the board.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BoardRow {
    pub blend_id: String,
    pub blend_name: String,
    /// Among the saved blends (false: deleted, listed with `include_deleted`).
    pub saved: bool,
    /// "allocating" or "tree".
    pub kind: String,
    /// Strategies of an allocating blend (0 for a tree blend).
    pub sleeves: u32,
    pub symbols: Vec<String>,
    /// Backtest runs in the history.
    pub backtests: u32,
    pub backtest: Option<BoardBacktest>,
    pub oos_sharpe: Option<f64>,
    pub crash: Option<BoardCrash>,
    pub forward: Option<BoardForward>,
    pub flags: Vec<ReportFlag>,
    /// The report's one-line verdict.
    pub headline: String,
}

/// `blend_board`: every blend's evidence, one row each.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BlendBoard {
    pub sort: BoardSort,
    pub include_deleted: bool,
    #[ts(type = "number")]
    pub generated_at: i64,
    pub rows: Vec<BoardRow>,
    /// Deleted blends with stored evidence (listed only with `include_deleted`).
    pub deleted: u32,
    /// Blends whose evidence could not be read, with why.
    pub skipped: Vec<String>,
}

fn val(x: f64) -> Option<f64> {
    x.is_finite().then_some(x)
}

/// A history key that is a real blend (saved or deleted), not an unsaved draft, a search
/// candidate or a walk-forward search.
fn is_blend_key(id: &str) -> bool {
    !(id.starts_with("wf-") || id.starts_with("unsaved-") || id.starts_with("search-"))
}

/// A report cut down to one row.
pub fn row(r: &BlendReport) -> BoardRow {
    BoardRow {
        blend_id: r.blend_id.clone(),
        blend_name: r.blend_name.clone(),
        saved: r.saved,
        kind: r.kind.clone(),
        sleeves: r.sleeves.len() as u32,
        symbols: r.symbols.clone(),
        backtests: r.backtests,
        backtest: r.backtest.as_ref().map(|b| BoardBacktest {
            run_id: b.run_id.clone(),
            years: b.years,
            end_date: b.end_date.clone(),
            synthetic_data: b.synthetic_data,
            benchmark_symbol: b.benchmark_symbol.clone(),
            cagr: val(b.metrics.cagr),
            sharpe: val(b.metrics.sharpe),
            max_drawdown: val(b.metrics.max_drawdown),
            benchmark_cagr: val(b.benchmark_metrics.cagr),
            benchmark_sharpe: val(b.benchmark_metrics.sharpe),
            benchmark_max_drawdown: val(b.benchmark_metrics.max_drawdown),
        }),
        oos_sharpe: r
            .backtest
            .as_ref()
            .and_then(|b| b.oos_metrics.as_ref())
            .and_then(|m| val(m.sharpe)),
        crash: r.crash.as_ref().map(|c| BoardCrash {
            run_id: c.run_id.clone(),
            label: c.label.clone(),
            seeds: c.seeds,
            worst_scenario: c.worst_title.clone(),
            worst_dd: val(c.worst_dd),
            blowups: c.blowups,
            blowup_dd: c.blowup_dd,
        }),
        forward: r.forward.as_ref().map(|f| {
            let booked = f.days > 0;
            let ret = val(f.total_return).filter(|_| booked);
            let bench = val(f.benchmark_return).filter(|_| booked);
            BoardForward {
                run_id: f.run_id.clone(),
                open: f.open,
                start_date: f.start_date.clone(),
                days: f.days,
                enough: f.enough,
                total_return: ret,
                benchmark_return: bench,
                vs_benchmark: ret.zip(bench).map(|(a, b)| a - b),
            }
        }),
        flags: r.flags.clone(),
        headline: r.headline.clone(),
    }
}

/// Higher is better; `None` last.
fn desc(a: Option<f64>, b: Option<f64>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Sort rows best first by `by`; rows without that evidence go last, ties by name then id.
pub fn sort_rows(rows: &mut [BoardRow], by: BoardSort) {
    let key = |r: &BoardRow| -> Option<f64> {
        match by {
            BoardSort::Cagr => r.backtest.as_ref().and_then(|b| b.cagr),
            BoardSort::Sharpe => r.backtest.as_ref().and_then(|b| b.sharpe),
            BoardSort::OosSharpe => r.oos_sharpe,
            BoardSort::ForwardReturn => r.forward.as_ref().and_then(|f| f.total_return),
            // Fewer blow-ups first, then a shallower worst drawdown (missing drawdown = worst).
            BoardSort::CrashSafety => r
                .crash
                .as_ref()
                .map(|c| -(c.blowups as f64) * 10.0 - c.worst_dd.unwrap_or(9.0)),
        }
    };
    rows.sort_by(|a, b| {
        desc(key(a), key(b))
            .then_with(|| {
                a.blend_name
                    .to_lowercase()
                    .cmp(&b.blend_name.to_lowercase())
            })
            .then_with(|| a.blend_id.cmp(&b.blend_id))
    });
}

impl AppService {
    /// `blend_board {sort?, include_deleted?}`: every saved blend (and deleted ones with stored
    /// evidence when asked), one row each. Read-only, no backtests.
    pub fn blend_board(&self, sort: BoardSort, include_deleted: bool) -> BlendBoard {
        let home = &self.home;
        let saved = self.blends();
        let history = blend_history::list(home, None, &saved);
        let pool = blend_report::wf_pool(home, &history.runs);
        let mut by_blend: HashMap<String, Vec<RunSummary>> = HashMap::new();
        for r in history.runs {
            by_blend.entry(r.blend_id.clone()).or_default().push(r);
        }

        // Deleted blends: history groups and track ledgers that are no saved blend.
        let mut deleted: Vec<String> = Vec::new();
        let mut add = |id: &str| {
            if is_blend_key(id)
                && !saved.iter().any(|b| b.id == id)
                && !deleted.iter().any(|d| d == id)
            {
                deleted.push(id.to_string());
            }
        };
        for b in history.blends.iter().filter(|b| !b.saved) {
            add(&b.blend_id);
        }
        for t in blend_track::summaries(home) {
            add(&t.blend_id);
        }

        let mut ids: Vec<String> = saved.iter().map(|b| b.id.clone()).collect();
        if include_deleted {
            ids.extend(deleted.iter().cloned());
        }
        let at = now();
        let mut rows = Vec::new();
        let mut skipped = Vec::new();
        for id in ids {
            let own = by_blend.remove(&id).unwrap_or_default();
            match self.evidence_from(&id, &saved, own, Some(&pool)) {
                Ok(e) => rows.push(row(&blend_report::build(&e, at))),
                Err(e) => skipped.push(format!("{id}: {e}")),
            }
        }
        sort_rows(&mut rows, sort);
        BlendBoard {
            sort,
            include_deleted,
            generated_at: at,
            rows,
            deleted: deleted.len() as u32,
            skipped,
        }
    }
}

#[cfg(test)]
#[path = "blend_board_tests.rs"]
mod tests;
