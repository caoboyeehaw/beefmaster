//! Daily-history disk cache: one JSON file per symbol, only the missing tail is refetched.

use std::path::{Path, PathBuf};

use bm_core::Bar;
use serde::{Deserialize, Serialize};

/// Start dates within this many seconds of the first cached bar count as covered
/// (weekends and holidays make `start` land before the first trading day).
const START_SLACK: i64 = 7 * 86_400;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Cached {
    /// Earliest `start` ever requested; bars before the first cached bar do not exist.
    pub covered_from: i64,
    pub bars: Vec<Bar>,
    /// When this series was last fetched (Unix seconds); 0 in caches written before it existed.
    #[serde(default)]
    pub fetched_at: i64,
}

pub enum Plan {
    /// Cache covers the request.
    Hit,
    /// Fetch `[from, end]` and merge.
    Tail { from: i64 },
    /// Cache missing or does not reach back far enough: fetch everything.
    Full,
}

impl Cached {
    pub fn plan(&self, start: i64, end: i64) -> Plan {
        let Some(last) = self.bars.last() else {
            return Plan::Full;
        };
        if start < self.covered_from.min(self.bars[0].t - START_SLACK) {
            return Plan::Full;
        }
        if end <= last.t {
            Plan::Hit
        } else {
            Plan::Tail { from: last.t }
        }
    }

    /// Whether a cache that cannot be refreshed right now is still worth serving: it reaches
    /// back to `start` and its last bar is within four days of `end` (a long weekend).
    pub fn serves_stale(&self, start: i64, end: i64) -> bool {
        match self.plan(start, end) {
            Plan::Hit => true,
            Plan::Tail { from } => from >= end - 4 * 86_400,
            Plan::Full => false,
        }
    }

    /// Merge freshly fetched bars (starting at the last cached bar). Returns `false`
    /// when the overlapping bar's adjustment ratio moved (a dividend or split restated
    /// history), in which case the caller must refetch everything.
    pub fn merge_tail(&mut self, fresh: Vec<Bar>) -> bool {
        if let Some(old) = self.bars.last() {
            if let Some(new) = fresh.iter().find(|b| b.t == old.t) {
                if (ratio(old) - ratio(new)).abs() > 1e-6 {
                    return false;
                }
            }
        }
        let from = fresh.first().map_or(i64::MAX, |b| b.t);
        self.bars.retain(|b| b.t < from);
        self.bars.extend(fresh);
        true
    }

    pub fn slice(&self, start: i64, end: i64) -> Vec<Bar> {
        self.bars
            .iter()
            .filter(|b| b.t >= start && b.t <= end)
            .cloned()
            .collect()
    }
}

fn ratio(b: &Bar) -> f64 {
    if b.close > 0.0 {
        b.adj_close / b.close
    } else {
        1.0
    }
}

pub fn path(dir: &Path, symbol: &str) -> PathBuf {
    let safe: String = symbol
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    dir.join(format!("hist_{safe}_1d.json"))
}

/// Missing or corrupt files are a cache miss, never an error.
pub fn load(dir: &Path, symbol: &str) -> Option<Cached> {
    serde_json::from_slice(&std::fs::read(path(dir, symbol)).ok()?).ok()
}

/// Best effort: a failed write only costs a refetch next time.
pub fn store(dir: &Path, symbol: &str, cached: &Cached) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let p = path(dir, symbol);
    let tmp = p.with_extension("json.tmp");
    if let Ok(bytes) = serde_json::to_vec(cached) {
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(t: i64, close: f64, adj: f64) -> Bar {
        Bar {
            t,
            open: close,
            high: close,
            low: close,
            close,
            adj_close: adj,
            volume: 1.0,
        }
    }
    const D: i64 = 86_400;

    fn cached() -> Cached {
        Cached {
            covered_from: 10 * D,
            bars: (10..20).map(|d| bar(d * D, 100.0, 100.0)).collect(),
            fetched_at: 0,
        }
    }

    #[test]
    fn plans() {
        let c = cached();
        assert!(matches!(c.plan(10 * D, 19 * D), Plan::Hit));
        assert!(matches!(c.plan(12 * D, 25 * D), Plan::Tail { from } if from == 19 * D));
        assert!(matches!(c.plan(0, 25 * D), Plan::Full));
        assert!(matches!(Cached::default().plan(0, 1), Plan::Full));
    }

    #[test]
    fn merge_replaces_overlap() {
        let mut c = cached();
        let fresh = vec![bar(19 * D, 101.0, 101.0), bar(20 * D, 102.0, 102.0)];
        assert!(c.merge_tail(fresh));
        assert_eq!(c.bars.len(), 11);
        assert_eq!(c.bars[9].close, 101.0);
        assert_eq!(c.slice(19 * D, 30 * D).len(), 2);
    }

    #[test]
    fn merge_detects_restated_adjustment() {
        let mut c = cached();
        assert!(!c.merge_tail(vec![bar(19 * D, 100.0, 99.0)]));
        assert_eq!(c.bars.len(), 10);
    }

    #[test]
    fn disk_roundtrip_and_corrupt() {
        let dir = std::env::temp_dir().join(format!("bm-data-test-{}", std::process::id()));
        assert!(load(&dir, "X").is_none());
        store(&dir, "^VIX", &cached());
        assert_eq!(load(&dir, "^VIX").unwrap().bars.len(), 10);
        std::fs::write(path(&dir, "^VIX"), b"garbage").unwrap();
        assert!(load(&dir, "^VIX").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
