//! This crate's own source, compiled in, so the app can show the code behind every backtest
//! (read-only). A new source file must be added to `FILES` (a test enforces it).
//!
//! Convention: each catalog strategy sits in its own section of a `strategies/*.rs` file,
//! opened by a `// ---` rule line; `strategy_span` returns that section.

use serde::Serialize;
use ts_rs::TS;

/// One compiled-in source file.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SourceFile {
    /// Repo-relative path, e.g. `crates/bm-backtest/src/engine.rs`.
    pub path: String,
    pub text: String,
}

/// Where a strategy's code is: 1-based inclusive line range in `path`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct StrategySpan {
    pub path: String,
    pub start_line: u32,
    pub end_line: u32,
}

macro_rules! files {
    ($($rel:literal),* $(,)?) => {
        &[$((concat!("crates/bm-backtest/src/", $rel), include_str!($rel))),*]
    };
}

/// Every `.rs` file of this crate, in reading order.
pub const FILES: &[(&str, &str)] = files![
    "lib.rs",
    "types.rs",
    "engine.rs",
    "strategies/mod.rs",
    "strategies/equity.rs",
    "strategies/timing.rs",
    "strategies/rotation.rs",
    "strategies/spreads.rs",
    "strategies/options.rs",
    "strategies/aggressive.rs",
    "strategies/riskmanaged.rs",
    "strategies/diversifiers.rs",
    "strategies/crashaware.rs",
    "strategies/consensus.rs",
    "strategies/allocation.rs",
    "strategies/volcarry.rs",
    "strategies/momentum.rs",
    "strategies/ensemble.rs",
    "strategies/reversion.rs",
    "strategies/optaggr.rs",
    "strategies/guard.rs",
    "strategies/leverage.rs",
    "strategies/generated.rs",
    "indicators.rs",
    "metrics.rs",
    "analytics.rs",
    "risk.rs",
    "stats.rs",
    "walkforward.rs",
    "grid.rs",
    "montecarlo.rs",
    "robust.rs",
    "optmodel.rs",
    "optcost.rs",
    "source.rs",
    "tests.rs",
];

/// All compiled-in files.
pub fn source_files() -> Vec<SourceFile> {
    FILES
        .iter()
        .map(|(p, t)| SourceFile {
            path: (*p).into(),
            text: (*t).into(),
        })
        .collect()
}

/// The section of code that defines catalog strategy `id`, if any.
pub fn strategy_span(id: &str) -> Option<StrategySpan> {
    let needle = format!("id: \"{id}\"");
    for (path, text) in FILES.iter().filter(|(p, _)| p.contains("/strategies/")) {
        let lines: Vec<&str> = text.lines().collect();
        let Some(hit) = lines
            .iter()
            .position(|l| l.trim_start().starts_with(&needle))
        else {
            continue;
        };
        let is_rule = |l: &str| l.trim_start().starts_with("// ---");
        let start = (0..hit).rev().find(|&i| is_rule(lines[i])).unwrap_or(0);
        let end = (hit + 1..lines.len())
            .find(|&i| is_rule(lines[i]))
            .unwrap_or(lines.len());
        // Trim blank lines at the end of the section.
        let mut end = end;
        while end > start + 1 && lines[end - 1].trim().is_empty() {
            end -= 1;
        }
        return Some(StrategySpan {
            path: (*path).into(),
            start_line: start as u32 + 1,
            end_line: end as u32,
        });
    }
    None
}
