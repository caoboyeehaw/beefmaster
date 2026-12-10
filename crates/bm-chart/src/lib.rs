//! Charts tab math: indicator series aligned to the bars they were computed from, and the
//! statistics panel. Pure functions over `bm_core::Bar`; no I/O (the app fetches the data).

pub mod indicators;
pub mod stats;

pub use indicators::{
    catalog, compute, compute_all, IndSeries, IndicatorInfo, IndicatorResult, IndicatorSpec,
    ParamInfo,
};
pub use stats::{compute as compute_stats, ChartStats, Level};
