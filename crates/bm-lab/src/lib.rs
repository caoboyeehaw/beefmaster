//! Strategy research lab: walk-forward grid search of the `bm-backtest` catalog across
//! universes, with honest out-of-sample numbers next to buy-and-hold.
//!
//! Run it with `cargo run --release -p bm-app --bin bm-lab -- --universe tech`; results land in
//! `docs/lab/` and are discussed in `docs/STRATEGY-LAB.md`. `bm-lab target` runs the
//! 5%-a-day search over the last six months (see `target`). `bm-lab fold-blend` and
//! `bm-lab blend` write the blend-mode proof-of-profit reports (see `foldblend`, `daily`);
//! `bm-lab zoo` ranks and blends every strategy x symbol the lab has tested (see `zoo`,
//! `zoo_daily`). `bm-lab stress` runs every no-put strategy through synthetic crash
//! scenarios (see `stress`; generated prices, not market data), and the allocating blends
//! with it (see `stress_blends`) and each crash-guarded strategy at guard 0 to 4 (see
//! `stress_guard`). `bm-lab generate` screens the generated rules on the same synthetic worlds
//! (see `generated`), `--blend` blends its survivors (see `generated_blends`) and `--robust`
//! tests them on parameter neighbours and chained-regime paths (see `generated_robust`, chart in
//! `robust_charts`) and `--walk-forward` picks rules each year from the trailing two years only
//! on fresh chained paths (see `generated_wf`, chart in `wf_charts`) and `--costs` reruns the
//! survivors, blends and templates with added trading costs and late fills (see
//! `generated_costs`, chart in `cost_charts`) and `--holdout` scores the survivors, their blends,
//! the templates and a random control on new holdout shapes and seeds nothing may select on (see
//! `generated_holdout`, its pool-size study in `holdout_pools`, charts in `holdout_charts`), and
//! `--holdout --fresh` replays that holdout on fresh sealed seeds with pre-registered comparisons
//! (see `holdout_fresh`), and `--walk-forward --fresh` replays the walk-forward pools on fresh
//! chained paths with pre-registered checks (see `wf_fresh`, chart in `wf_charts`), and
//! `--intraday` day-trades the survivor blends on SYNTHETIC minute bars (see `intraday`). `bm-lab
//! fetch` fills the daily cache from the source chain and records which source served what
//! (see `fetch`). `bm-lab dump add` files a research report in the app's Research dump (see
//! `dump`). `bm-lab survivorship` compares the S&P 500 members on a start date with today's
//! and `--universe sp500pit` runs the factor baskets on the start-date members (see
//! `survivorship`).

pub mod caps;
pub mod check;
pub mod ci;
pub mod cli;
pub mod cost_charts;
pub mod daily;
pub mod dump;
pub mod fetch;
pub mod foldblend;
pub mod generated;
pub mod generated_blends;
pub mod generated_costs;
pub mod generated_holdout;
pub mod generated_robust;
pub mod generated_wf;
pub mod grid;
pub mod holdout_capture;
pub mod holdout_charts;
pub mod holdout_fresh;
pub mod holdout_pools;
pub mod intraday;
pub mod lab;
pub mod proof;
pub mod report;
pub mod report_charts;
pub mod research_report;
pub mod robust;
pub mod robust_charts;
pub mod stats;
pub mod stress;
pub mod stress_blends;
pub mod stress_guard;
pub mod stress_unseen;
pub mod study;
pub mod survivorship;
pub mod target;
pub mod universe;
pub mod wf;
pub mod wf_charts;
pub mod wf_fresh;
pub mod zoo;
pub mod zoo_daily;
