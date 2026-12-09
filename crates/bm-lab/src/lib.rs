//! Strategy research lab: walk-forward grid search of the `bm-backtest` catalog across
//! universes, with honest out-of-sample numbers next to buy-and-hold.
//!
//! Run it with `cargo run --release -p bm-app --bin bm-lab -- --universe tech`; results land in
//! `docs/lab/` and are discussed in `docs/STRATEGY-LAB.md`. `bm-lab target` runs the
//! 5%-a-day search over the last six months (see `target`).

pub mod check;
pub mod cli;
pub mod grid;
pub mod lab;
pub mod report;
pub mod stats;
pub mod target;
pub mod universe;
pub mod wf;
