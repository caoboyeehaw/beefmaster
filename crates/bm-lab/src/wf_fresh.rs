//! `bm-lab generate --walk-forward --fresh` (round 25): the walk-forward pools on fresh
//! **SYNTHETIC** paths (generated prices, not market data).
//!
//! # Why
//!
//! Round 24 tried five no-hindsight pools on the walk-forward paths of `generated_wf` (seeds
//! 7001 and up), the same paths round 23 reported on, and `wf-shrunk-5y-cap-pool-30` came out
//! best. The best of five tries on one set of paths is flattered by the choice, and the two
//! round-25 pools were chosen after seeing those numbers. This run replays the same walk-forward
//! machinery (`generated_wf::study_with`: the same generator, rules, years, refits and costs) on
//! [`WF_FRESH_SEEDS`] chained paths from [`WF_FRESH_SEED`], a range no earlier run used, and
//! reads only the checks fixed below before any number was seen.
//!
//! # What runs
//!
//! Only what the checks and the round-25 follow-ups read ([`fresh_methods`]): the round-23,
//! round-24 and round-25 pools, `static-50` and `static-top-10` (picked with hindsight on other
//! paths), `all-rules`, `hold-spy` and `hold-qqq`. The round-17 and round-18 top-k families and
//! the consensus rules are not scored here, so nothing else can be read off these paths.
//!
//! # The checks that count
//!
//! [`PREREGISTERED`], written into the markdown before any result. Nothing else in this run
//! counts as evidence; the per-pool paired margins against the round-23 pool are descriptive.
//!
//! Writes `walkforward_fresh.csv` and `walkforward_fresh.md` next to `survivors.csv` (the main
//! walk-forward's files are left alone) and the chart `gen_walkforward_fresh.svg`
//! (`wf_charts::fresh_chart`).

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use crate::cli::write;
use crate::generated::f4;
use crate::generated_blends::read_survivors;
use crate::generated_costs::{COST_SEED, COST_SEEDS};
use crate::generated_holdout::{
    paired_bootstrap, Boot, BOOT, BOOT_SEED, HOLDOUT_SEED, HOLDOUT_SEEDS, NEW_SEED,
};
use crate::generated_robust::{CHAIN_SEED, CHAIN_SEEDS};
use crate::generated_wf::{
    methods, pool_round, rules, study_with, survivor_columns, survivor_share, Method, MethodAgg,
    PickKind, Rule, WfStudy, COST, LONG_LOOKBACK_YEARS, POOL_TOP, RULE_COST, STATIC_TOP,
    TURNOVER_CAP, WF_SEED, WF_SEEDS,
};
use crate::holdout_fresh::{FRESH_NEW_SEED, FRESH_SEED, FRESH_SEEDS};
use crate::stress::pct;
use crate::stress_unseen::{UNSEEN_SEED, UNSEEN_SEEDS};

// ------------------------------------------------------------------ settings (fixed first)

/// First seed of the fresh walk-forward paths: 31001 and up, past every range an earlier run
/// used (the asserts below and `tests`). Fixed before the first run.
pub const WF_FRESH_SEED: u64 = 31001;
/// Paths of the fresh run: as many as the main walk-forward. Fixed before the first run.
pub const WF_FRESH_SEEDS: u64 = WF_SEEDS;
/// Bootstrap seed of check (a). Fixed before the first run.
pub const SEED_A: u64 = BOOT_SEED ^ 0x2500_000A;
/// Bootstrap seed of the descriptive margins (one more per pool). Fixed before the first run.
pub const SEED_DESC: u64 = BOOT_SEED ^ 0x2500_00DE;
/// Check (a)'s pool: round 24's best no-hindsight pool. Fixed before the first run.
pub const SHRUNK_ID: &str = "wf-shrunk-5y-cap-pool-30";
/// The round-23 pool every pool is set against. Fixed before the first run.
pub const BASE_ID: &str = "wf-net-sharpe-5y-cap-pool-30";
/// The pool check (b) leaves out (round 24's growth pool, which already failed there). Fixed
/// before the first run.
pub const GROWTH_ID: &str = "wf-growth-5y-cap-pool-30";
/// The references of check (b). Fixed before the first run.
pub const ALL_ID: &str = "all-rules";
pub const SPY_ID: &str = "hold-spy";
/// Survivors in `static-<n>`, the hindsight pool of check (c). Fixed before the first run.
pub const STATIC_N: usize = 50;

/// Output files, next to `survivors.csv`, and the chart's file name.
pub const CSV_FILE: &str = "walkforward_fresh.csv";
pub const MD_FILE: &str = "walkforward_fresh.md";
pub const CHART: &str = "gen_walkforward_fresh.svg";

// The fresh seeds must stay clear of every earlier range (see `tests` for the full check).
const _: () = assert!(WF_FRESH_SEED > FRESH_NEW_SEED + FRESH_SEEDS);
const _: () = assert!(WF_FRESH_SEED > FRESH_SEED + FRESH_SEEDS);
const _: () = assert!(WF_FRESH_SEED > NEW_SEED + HOLDOUT_SEEDS);
const _: () = assert!(WF_FRESH_SEED > WF_SEED + WF_SEEDS);
const _: () = assert!(WF_FRESH_SEED > CHAIN_SEED + CHAIN_SEEDS);
const _: () = assert!(WF_FRESH_SEED > COST_SEED + COST_SEEDS);
const _: () = assert!(WF_FRESH_SEED > HOLDOUT_SEED + HOLDOUT_SEEDS);
const _: () = assert!(WF_FRESH_SEED > UNSEEN_SEED + UNSEEN_SEEDS);

/// One pre-registered check: the round-24 claim it tests, what is measured and when it holds.
pub struct Check {
    pub id: &'static str,
    pub claim: &'static str,
    pub measure: &'static str,
    pub holds_if: &'static str,
}

/// The only checks that count, fixed before the first fresh run.
pub const PREREGISTERED: [Check; 3] = [
    Check {
        id: "a",
        claim: "Round 24's best no-hindsight pool, `wf-shrunk-5y-cap-pool-30`, beats round 23's `wf-net-sharpe-5y-cap-pool-30` (round 24 on seeds 7001-7050: median held-year Sharpe 0.23 vs 0.19, the best of five pools tried there).",
        measure: "The median over paths of the held years' Sharpe over cash of each pool at the engine's costs, and the difference of the medians; and per path the shrunk pool's Sharpe minus round 23's, the mean over paths with a 95% paired bootstrap interval (10,000 resamples of the paths) and a one-sided p-value.",
        holds_if: "the shrunk pool's median Sharpe is above round 23's and the 95% interval of the mean per-path difference is above zero.",
    },
    Check {
        id: "b",
        claim: "Without hindsight a pool still beats holding every rule and SPY (round 24: the pools other than growth 0.13 to 0.23, all-rules 0.06, SPY 0.02).",
        measure: "The median held-year Sharpe at the engine's costs of the eight no-hindsight pools other than `wf-growth-5y-cap-pool-30` (the two round-23 pools, `persist`, `shrunk`, `net-sharpe-exp-cap`, the pool of 60, and the two round-25 pools) against `all-rules` and `hold-spy`.",
        holds_if: "every one of the eight pools has a median Sharpe above both `all-rules` and `hold-spy`.",
    },
    Check {
        id: "c",
        claim: "The survivor pool picked with hindsight on other paths stays ahead of every pool picked without it (round 24: `static-50` 0.34, the best no-hindsight pool 0.23).",
        measure: "The median held-year Sharpe at the engine's costs of `static-50` against the highest median of the nine no-hindsight pools (growth included).",
        holds_if: "`static-50`'s median Sharpe is above the best no-hindsight pool's.",
    },
];

/// The methods of the fresh run, from [`methods`] so their definitions are the main run's:
/// every pool (rounds 23, 24 and 25), `hold-spy`, `hold-qqq`, the two static survivor rows and
/// `all-rules`. No round-17 or round-18 top-k family and no consensus rule (`consensus` is
/// ignored).
pub fn fresh_methods(
    spy: usize,
    qqq: usize,
    static_top: &[usize],
    static_all: &[usize],
    _consensus: &[usize],
) -> Vec<Method> {
    methods(spy, qqq, static_top, static_all, &[])
        .into_iter()
        .filter(|m| match &m.rule {
            Rule::Pick(_, PickKind::Pool(_)) => true,
            Rule::Pick(..) => false,
            Rule::Fixed(_) | Rule::All => true,
        })
        .collect()
}

/// Every seed the fresh run uses, in run order.
pub fn fresh_seeds(seeds: u64) -> Vec<u64> {
    (WF_FRESH_SEED..WF_FRESH_SEED + seeds).collect()
}

/// The id of the hindsight pool of check (c).
pub fn static_id() -> String {
    format!("static-{STATIC_N}")
}

// ------------------------------------------------------------------ results

/// One method over all paths, at the engine's costs and at +[`RULE_COST`] per side.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: String,
    pub kind: String,
    pub about: String,
    /// The pool's round (23, 24 or 25); `None` for the references.
    pub round: Option<u32>,
    pub sharpe: f64,
    pub sharpe_net: f64,
    pub cagr: f64,
    pub cagr_p10: f64,
    pub cagr_net: f64,
    pub worst_dd: f64,
    pub worst_dd_net: f64,
    pub dd_median: f64,
    pub rule_turnover: f64,
    pub survivor_share: f64,
    /// Per path: (seed, Sharpe, Sharpe at +10 bps, CAGR, max drawdown).
    pub paths: Vec<(u64, f64, f64, f64, f64)>,
}

impl Row {
    fn of(st: &WfStudy, k: usize) -> Row {
        let (a, n): (&MethodAgg, &MethodAgg) = (&st.aggs[k], &st.net[k]);
        let m = &st.methods[k];
        Row {
            id: m.id.clone(),
            kind: m.kind.to_string(),
            about: m.about.clone(),
            round: match &m.rule {
                Rule::Pick(s, PickKind::Pool(p)) => Some(pool_round(s, *p)),
                _ => None,
            },
            sharpe: a.sharpe_median(),
            sharpe_net: n.sharpe_median(),
            cagr: a.cagr_median(),
            cagr_p10: a.cagr_p10(),
            cagr_net: n.cagr_median(),
            worst_dd: a.worst_dd(),
            worst_dd_net: n.worst_dd(),
            dd_median: a.dd_median(),
            rule_turnover: a.rule_turnover(),
            survivor_share: survivor_share(st, k),
            paths: a
                .runs
                .iter()
                .zip(&n.runs)
                .map(|(x, y)| (x.0, x.1.sharpe, y.1.sharpe, x.1.cagr, x.1.max_dd))
                .collect(),
        }
    }
    /// The no-hindsight pools (every walk-forward method of the fresh run).
    pub fn is_pool(&self) -> bool {
        self.kind == "walk-forward"
    }
}

/// The numbers of the pre-registered checks.
pub struct FreshWf {
    pub first: u64,
    pub seeds: u64,
    pub rules: usize,
    pub survivors: usize,
    pub errors: usize,
    pub first_error: Option<String>,
    pub years_held: usize,
    pub rows: Vec<Row>,
    /// (a): median shrunk Sharpe minus median round-23 Sharpe, and the paired per-path mean.
    pub a_median_diff: f64,
    pub a: Boot,
    /// Descriptive: every other pool minus the round-23 pool, per path.
    pub desc: Vec<(String, Boot)>,
}

impl FreshWf {
    pub fn row(&self, id: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.id == id)
    }
    fn sharpe(&self, id: &str) -> f64 {
        self.row(id).map_or(f64::NAN, |r| r.sharpe)
    }
    /// The pools of check (b): every no-hindsight pool but growth.
    pub fn b_pools(&self) -> Vec<&Row> {
        self.rows
            .iter()
            .filter(|r| r.is_pool() && r.id != GROWTH_ID)
            .collect()
    }
    /// The best no-hindsight pool by median Sharpe (check c), ties to the first.
    pub fn best_pool(&self) -> Option<&Row> {
        self.rows
            .iter()
            .filter(|r| r.is_pool())
            .fold(None, |best: Option<&Row>, r| match best {
                Some(b) if b.sharpe >= r.sharpe => Some(b),
                _ if r.sharpe.is_finite() => Some(r),
                _ => best,
            })
    }
    pub fn holds_a(&self) -> bool {
        self.a_median_diff > 0.0 && self.a.lo > 0.0
    }
    pub fn holds_b(&self) -> bool {
        let (all, spy) = (self.sharpe(ALL_ID), self.sharpe(SPY_ID));
        let pools = self.b_pools();
        !pools.is_empty()
            && all.is_finite()
            && spy.is_finite()
            && pools.iter().all(|r| r.sharpe > all && r.sharpe > spy)
    }
    pub fn holds_c(&self) -> bool {
        match self.best_pool() {
            Some(b) => self.sharpe(&static_id()) > b.sharpe,
            None => false,
        }
    }
    pub fn verdicts(&self) -> [(&'static str, bool); 3] {
        [
            ("a", self.holds_a()),
            ("b", self.holds_b()),
            ("c", self.holds_c()),
        ]
    }
}

/// Per path, `x` minus `y` in Sharpe (paths matched by seed; NaN where either is missing).
fn paired(x: &Row, y: &Row) -> Vec<f64> {
    x.paths
        .iter()
        .map(|(seed, s, ..)| {
            y.paths
                .iter()
                .find(|p| p.0 == *seed)
                .map_or(f64::NAN, |p| s - p.1)
        })
        .collect()
}

/// The checks from a fresh study (methods [`fresh_methods`]).
pub fn derive(st: &WfStudy) -> Result<FreshWf, String> {
    let rows: Vec<Row> = (0..st.methods.len()).map(|k| Row::of(st, k)).collect();
    let need = |id: &str| -> Result<&Row, String> {
        rows.iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("walk-forward --fresh: no `{id}` row"))
    };
    let sid = static_id();
    for id in [SHRUNK_ID, BASE_ID, GROWTH_ID, ALL_ID, SPY_ID, sid.as_str()] {
        need(id)?;
    }
    let (shrunk, base) = (need(SHRUNK_ID)?, need(BASE_ID)?);
    let one = |d: &[f64]| vec![0usize; d.len()];
    let d = paired(shrunk, base);
    let a = paired_bootstrap(&d, &one(&d), BOOT, SEED_A);
    let a_median_diff = shrunk.sharpe - base.sharpe;
    let mut desc = Vec::new();
    for (i, r) in rows
        .iter()
        .filter(|r| r.is_pool() && r.id != BASE_ID)
        .enumerate()
    {
        let d = paired(r, base);
        desc.push((
            r.id.clone(),
            paired_bootstrap(&d, &one(&d), BOOT, SEED_DESC ^ i as u64),
        ));
    }
    Ok(FreshWf {
        first: st.first,
        seeds: st.seeds,
        rules: st.rules.len(),
        survivors: st.survivors.len(),
        errors: st.errors,
        first_error: st.first_error.clone(),
        years_held: st.years_held,
        rows,
        a_median_diff,
        a,
        desc,
    })
}

// ------------------------------------------------------------------ outputs

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn sg(x: f64) -> String {
    if x.is_finite() {
        format!("{x:+.2}")
    } else {
        "n/a".into()
    }
}

fn sg3(x: f64) -> String {
    if x.is_finite() {
        format!("{x:+.3}")
    } else {
        "n/a".into()
    }
}

fn share(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn pval(p: f64) -> String {
    if !p.is_finite() {
        "n/a".into()
    } else if p < 0.001 {
        "< 0.001".into()
    } else {
        format!("{p:.3}")
    }
}

pub fn verdict(holds: bool) -> &'static str {
    if holds {
        "holds"
    } else {
        "fails"
    }
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The columns of `walkforward_fresh.csv`.
pub const CSV_COLUMNS: [&str; 21] = [
    "part",
    "id",
    "kind",
    "seed",
    "paths",
    "sharpe_median",
    "sharpe_median_plus10bps",
    "cagr_median",
    "cagr_p10",
    "cagr_median_plus10bps",
    "worst_dd",
    "worst_dd_plus10bps",
    "dd_median",
    "rule_turnover_per_year",
    "survivor_share",
    "value",
    "ci_lo",
    "ci_hi",
    "p_value",
    "verdict",
    "label",
];

/// `walkforward_fresh.csv`: `row` lines (one per method over all paths), `path` lines (one
/// per method and seed), `test` lines (check a's paired margin and difference of medians, then
/// the descriptive margins) and one `verdict` line per check.
pub fn csv(f: &FreshWf) -> String {
    let mut s = format!("# SYNTHETIC scenarios, not market data: the walk-forward pools on fresh paths (bm-lab generate --walk-forward --fresh). {} chained 20-year paths, seeds {}-{}, that no earlier run used; only the pools, static-{STATIC_N}, static-top-{STATIC_TOP}, all-rules, hold-spy and hold-qqq were computed. part=row: over all paths (Sharpe = median held-year Sharpe over cash); part=path: one path (scope = seed); part=test: paired per-path Sharpe margins (value = mean, 95% bootstrap interval) and a_median_diff; part=verdict: whether the pre-registered check holds. _plus10bps: every held rule also pays {} bps per side on its own turnover.\n", f.seeds, f.first, f.first + f.seeds.max(1) - 1, RULE_COST * 10_000.0);
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let col = |name: &str| CSV_COLUMNS.iter().position(|c| *c == name).unwrap_or(0);
    let mut put = |cells: &[(&str, String)]| {
        let mut v = vec![String::new(); CSV_COLUMNS.len()];
        for (c, x) in cells {
            v[col(c)] = x.clone();
        }
        s.push_str(&v.join(","));
        s.push('\n');
    };
    for r in &f.rows {
        put(&[
            ("part", "row".into()),
            ("id", r.id.clone()),
            ("kind", r.kind.clone()),
            ("paths", r.paths.len().to_string()),
            ("sharpe_median", f4(r.sharpe)),
            ("sharpe_median_plus10bps", f4(r.sharpe_net)),
            ("cagr_median", f4(r.cagr)),
            ("cagr_p10", f4(r.cagr_p10)),
            ("cagr_median_plus10bps", f4(r.cagr_net)),
            ("worst_dd", f4(r.worst_dd)),
            ("worst_dd_plus10bps", f4(r.worst_dd_net)),
            ("dd_median", f4(r.dd_median)),
            ("rule_turnover_per_year", f4(r.rule_turnover)),
            ("survivor_share", f4(r.survivor_share)),
            ("label", csv_field(&r.about)),
        ]);
    }
    for r in &f.rows {
        for (seed, x, xn, c, dd) in &r.paths {
            put(&[
                ("part", "path".into()),
                ("id", r.id.clone()),
                ("kind", r.kind.clone()),
                ("seed", seed.to_string()),
                ("paths", "1".into()),
                ("sharpe_median", f4(*x)),
                ("sharpe_median_plus10bps", f4(*xn)),
                ("cagr_median", f4(*c)),
                ("worst_dd", f4(*dd)),
            ]);
        }
    }
    let boot = |id: String, label: String, b: &Boot| -> Vec<(&'static str, String)> {
        vec![
            ("part", "test".into()),
            ("id", id),
            ("paths", b.n.to_string()),
            ("value", f4(b.value)),
            ("ci_lo", f4(b.lo)),
            ("ci_hi", f4(b.hi)),
            ("p_value", f4(b.p)),
            ("label", csv_field(&label)),
        ]
    };
    put(&boot(
        "a_paired".into(),
        format!("(a) {SHRUNK_ID} - {BASE_ID}, per path (pre-registered)"),
        &f.a,
    ));
    put(&[
        ("part", "test".into()),
        ("id", "a_median_diff".into()),
        ("value", f4(f.a_median_diff)),
        (
            "label",
            csv_field(&format!(
                "(a) median Sharpe {SHRUNK_ID} minus median {BASE_ID}"
            )),
        ),
    ]);
    for (id, b) in &f.desc {
        put(&boot(
            format!("desc:{id}"),
            format!("{id} - {BASE_ID}, per path (descriptive)"),
            b,
        ));
    }
    for (c, (id, holds)) in PREREGISTERED.iter().zip(f.verdicts()) {
        put(&[
            ("part", "verdict".into()),
            ("id", id.into()),
            ("verdict", verdict(holds).into()),
            ("label", csv_field(c.holds_if)),
        ]);
    }
    s
}

/// The setup and the pre-registered checks: everything written before any number.
pub fn preregistration(seeds: u64, rules: usize, survivors: usize) -> String {
    let mut md = String::new();
    let bps = RULE_COST * 10_000.0;
    let _ = writeln!(
        md,
        "## Setup (SYNTHETIC scenarios, fixed before the first run)\n"
    );
    let _ = writeln!(md, "- **Paths**: {seeds} chained-regime 20-year paths, seeds {WF_FRESH_SEED}-{}, the generator of `walkforward.md` (`generated_robust::chain`). No earlier run used these seeds: `generate` uses 1 and up and {UNSEEN_SEED} and up, `--robust` {CHAIN_SEED}-{}, `--walk-forward` {WF_SEED}-{}, `--costs` {COST_SEED} and up, `--holdout` {HOLDOUT_SEED} and {NEW_SEED} up, `--holdout --fresh` {FRESH_SEED} and {FRESH_NEW_SEED} up.", WF_FRESH_SEED + seeds.max(1) - 1, CHAIN_SEED + CHAIN_SEEDS - 1, WF_SEED + WF_SEEDS - 1);
    let _ = writeln!(md, "- **Machinery**: the same as `walkforward.md` (`generated_wf`): all {rules} generated rules run once over each whole path; each year from the third, each pool is refit from the trailing window only and held at equal weight for the year at {} bps per unit of turnover; the \"+{bps} bps\" columns charge every held rule {bps} bps per side on its own trading.", COST * 10_000.0);
    let _ = writeln!(md, "- **Computed**: the round-23 pools (`wf-net-sharpe-pool-{POOL_TOP}`, `{BASE_ID}`), the round-24 pools (`wf-persist-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`, `{SHRUNK_ID}`, `wf-net-sharpe-exp-cap-pool-{POOL_TOP}`, `wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-60`, `{GROWTH_ID}`), the round-25 pools (`wf-combo-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`, `wf-shrunk60-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`), `static-{STATIC_N}` and `static-top-{STATIC_TOP}` (the {survivors} survivors of `survivors.csv`, picked with hindsight on other paths), `all-rules`, `hold-spy` and `hold-qqq`. The round-17 and round-18 top-k families and the consensus rules are not scored, so nothing else can be read off these paths.");
    let _ = writeln!(md, "- **Round 25 pools**: `wf-combo-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}` averages each rule's ranks under `shrunk-{LONG_LOOKBACK_YEARS}y-cap` and `net-sharpe-exp-cap` (rules ranked by both, under {:.0}% turnover a year); `wf-shrunk60-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}` is the shrunk pool with d / (d + 60) instead of d / (d + 20), to show how sensitive the shrunk result is to the shrink strength. Both were chosen **after** seeing round 24, which is why they are judged on these paths and not on seeds {WF_SEED} and up.\n", TURNOVER_CAP * 100.0);
    let _ = writeln!(md, "## Pre-registered checks (written before any result)\n");
    let _ = writeln!(md, "Only these three checks count; everything else below is descriptive. Sharpe is the median over paths of the held years' Sharpe over cash, at the engine's costs.\n");
    for c in &PREREGISTERED {
        let _ = writeln!(md, "**({})** {}\n", c.id, c.claim);
        let _ = writeln!(md, "- Measured: {}", c.measure);
        let _ = writeln!(md, "- Holds if {}\n", c.holds_if);
    }
    md
}

pub fn markdown(f: &FreshWf, secs: f64, command: &str) -> String {
    let mut md = String::new();
    let bps = RULE_COST * 10_000.0;
    let _ = writeln!(
        md,
        "# Walk-forward pools on fresh paths (round 25, SYNTHETIC scenarios, not market data)\n"
    );
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths that no earlier run used; none has been checked on real bars. The pools pick from each path's past only; the static survivor rows are the exception, chosen with hindsight on other synthetic paths (`bm-lab generate`).\n");
    if f.seeds != WF_FRESH_SEEDS {
        let _ = writeln!(md, "> **Not the pre-registered run**: {} paths instead of {WF_FRESH_SEEDS}. A smoke test only; its numbers do not count.\n", f.seeds);
    }
    let _ = writeln!(md, "Command: `{command}` ({secs:.0} s)\n");
    md.push_str(&preregistration(f.seeds, f.rules, f.survivors));
    if f.errors > 0 {
        let _ = writeln!(
            md,
            "{} rule runs failed and were never picked or averaged on their path{}.\n",
            f.errors,
            f.first_error
                .as_ref()
                .map_or(String::new(), |e| format!(" (first: {e})"))
        );
    }

    let _ = writeln!(
        md,
        "## Results (SYNTHETIC scenarios, {} paths, {} held years each)\n",
        f.seeds, f.years_held
    );
    let _ = writeln!(md, "| method | round | Sharpe | Sharpe +{bps} bps | CAGR median / p10 | CAGR +{bps} bps | worst DD | worst DD +{bps} bps | median DD | rule turnover / yr | survivors held |");
    let _ = writeln!(
        md,
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for r in &f.rows {
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} | {} / {} | {} | {} | {} | {} | {} | {} |",
            r.id,
            r.round.map_or("-".into(), |x| x.to_string()),
            sh(r.sharpe),
            sh(r.sharpe_net),
            pct(r.cagr),
            pct(r.cagr_p10),
            pct(r.cagr_net),
            pct(-r.worst_dd),
            pct(-r.worst_dd_net),
            pct(-r.dd_median),
            share(r.rule_turnover),
            share(r.survivor_share),
        );
    }
    let _ = writeln!(md, "\n\"Survivors held\" is the share of held rule-years in the {} survivors. Round 25's pools were chosen after round 24; the other pools were declared before round 24's run.\n", f.survivors);

    let _ = writeln!(md, "## Checks\n");
    let s = |id: &str| f.row(id).map_or(f64::NAN, |r| r.sharpe);
    let _ = writeln!(md, "- **(a) {}**: median Sharpe `{SHRUNK_ID}` {} vs `{BASE_ID}` {} (difference of medians {}); per path the shrunk pool minus round 23's averages {} (95% interval {} to {}, one-sided p {}, {} paths).", verdict(f.holds_a()), sh(s(SHRUNK_ID)), sh(s(BASE_ID)), sg(f.a_median_diff), sg3(f.a.value), sg3(f.a.lo), sg3(f.a.hi), pval(f.a.p), f.a.n);
    let (all, spy) = (s(ALL_ID), s(SPY_ID));
    let pools = f.b_pools();
    let below: Vec<String> = pools
        .iter()
        .filter(|r| !(r.sharpe > all && r.sharpe > spy))
        .map(|r| format!("`{}` {}", r.id, sh(r.sharpe)))
        .collect();
    let lo = pools.iter().map(|r| r.sharpe).fold(f64::INFINITY, f64::min);
    let hi = pools
        .iter()
        .map(|r| r.sharpe)
        .fold(f64::NEG_INFINITY, f64::max);
    let _ = writeln!(md, "- **(b) {}**: the {} pools other than growth have median Sharpe {} to {}, against `{ALL_ID}` {} and `{SPY_ID}` {}{}.", verdict(f.holds_b()), pools.len(), sh(lo), sh(hi), sh(all), sh(spy), if below.is_empty() { String::new() } else { format!("; not above both: {}", below.join(", ")) });
    let best = f.best_pool();
    let _ = writeln!(
        md,
        "- **(c) {}**: `{}` (hindsight) {} vs the best no-hindsight pool, {}.\n",
        verdict(f.holds_c()),
        static_id(),
        sh(s(&static_id())),
        best.map_or("n/a".into(), |b| format!("`{}` {}", b.id, sh(b.sharpe)))
    );
    let _ = writeln!(md, "| check | holds if | verdict |");
    let _ = writeln!(md, "|---|---|---|");
    for (c, (id, holds)) in PREREGISTERED.iter().zip(f.verdicts()) {
        let _ = writeln!(md, "| ({id}) | {} | {} |", c.holds_if, verdict(holds));
    }
    let _ = writeln!(md);

    let _ = writeln!(
        md,
        "## Descriptive: every pool against round 23 (not pre-registered)\n"
    );
    let _ = writeln!(md, "Per path, each pool's held-year Sharpe minus `{BASE_ID}`'s, the mean over paths with a 95% paired bootstrap interval. {} intervals, so one may miss zero by luck alone; none of them is a check.\n", f.desc.len());
    let _ = writeln!(
        md,
        "| pool | round | mean per-path difference | 95% interval | one-sided p |"
    );
    let _ = writeln!(md, "|---|---:|---:|---:|---:|");
    for (id, b) in &f.desc {
        let round = f
            .row(id)
            .and_then(|r| r.round)
            .map_or("-".into(), |x| x.to_string());
        let _ = writeln!(
            md,
            "| `{id}` | {round} | {} | {} to {} | {} |",
            sg3(b.value),
            sg3(b.lo),
            sg3(b.hi),
            pval(b.p)
        );
    }
    let _ = writeln!(md);
    let _ = writeln!(md, "## Notes\n");
    let _ = writeln!(md, "- These are SYNTHETIC paths drawn from six regimes in random order, four of them crashes or shocks, so SPY's numbers are harsher than history. Compare rows with each other on the same paths, not with real markets.");
    let _ = writeln!(md, "- Fresh paths, same generator: this tests fresh draws of the same chained-regime model, not a new market model, and it says nothing about real prices.");
    let _ = writeln!(md, "- Once a later round picks, tunes or drops anything by these numbers, these paths are spent too. Per-path rows are in `{CSV_FILE}` (`part` = path).");
    md
}

// ------------------------------------------------------------------ main

/// Runs the fresh walk-forward and writes `walkforward_fresh.csv` and `walkforward_fresh.md`
/// in `out` (next to `survivors.csv`) and the chart at `chart`. `seeds` below
/// [`WF_FRESH_SEEDS`] is a smoke test, marked as such in the markdown.
pub fn main(
    out: &Path,
    chart: &Path,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    if seeds == 0 || seeds > WF_FRESH_SEEDS {
        return Err(format!(
            "--walk-forward --fresh runs 1 to the {WF_FRESH_SEEDS} pre-registered seeds (got {seeds})"
        ));
    }
    let path = out.join("survivors.csv");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let surv = read_survivors(&text)?;
    if surv.len() != STATIC_N {
        return Err(format!(
            "walk-forward --fresh: {} survivors in {}, check (c) reads static-{STATIC_N}",
            surv.len(),
            path.display()
        ));
    }
    let rules = rules();
    let cols = survivor_columns(&surv, &rules)?;
    eprintln!(
        "generate --walk-forward --fresh: {} rules x {seeds} chained paths from seed {WF_FRESH_SEED}, {threads} threads (SYNTHETIC)",
        rules.len()
    );
    let mut st = study_with(
        rules,
        cols,
        WF_FRESH_SEED,
        seeds,
        threads,
        fresh_methods,
        "generate --walk-forward --fresh",
    )?;
    st.secs = clock.elapsed().as_secs_f64();
    let f = derive(&st)?;
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&f);
    write(&out.join(CSV_FILE), &text)?;
    write(&out.join(MD_FILE), &markdown(&f, st.secs, command))?;
    let svg = crate::wf_charts::fresh_chart(&text, &out.join(CSV_FILE).display().to_string())?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    for r in &f.rows {
        println!(
            "{:<32} Sharpe {:>5} +10 bps {:>5} CAGR median {:>5} worst DD {:>5} (SYNTHETIC)",
            r.id,
            sh(r.sharpe),
            sh(r.sharpe_net),
            pct(r.cagr),
            pct(-r.worst_dd)
        );
    }
    println!(
        "walk-forward --fresh (SYNTHETIC): (a) {} - {} {:+.3} (95% {:+.3} to {:+.3}) {}; (b) {}; (c) {}",
        SHRUNK_ID,
        BASE_ID,
        f.a.value,
        f.a.lo,
        f.a.hi,
        verdict(f.holds_a()),
        verdict(f.holds_b()),
        verdict(f.holds_c())
    );
    eprintln!(
        "wrote {}/{{{CSV_FILE},{MD_FILE}}} and {} in {:.0} s",
        out.display(),
        chart.display(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_wf::{round24_pools, round25_pools, PathResult, Score, WfRule};

    /// A fresh study with made-up per-path results: method `k` on path `j` has Sharpe
    /// `base(k) + noise(j)`, so the paired margins are exact.
    pub(crate) fn study(base: impl Fn(&str) -> f64) -> WfStudy {
        let n = 60;
        let surv: Vec<usize> = (0..STATIC_N).collect();
        let ms = fresh_methods(n, n + 1, &surv[..STATIC_TOP], &surv, &[n + 2]);
        let mut aggs = vec![MethodAgg::default(); ms.len()];
        let mut net = vec![MethodAgg::default(); ms.len()];
        for (k, m) in ms.iter().enumerate() {
            for j in 0..WF_FRESH_SEEDS {
                let noise = ((j * 37 % 11) as f64 - 5.0) * 0.02;
                let s = base(&m.id) + noise;
                let r = PathResult {
                    cagr: s / 10.0,
                    sharpe: s,
                    max_dd: 0.2 + (k as f64) * 0.01,
                    turnover: 1.0,
                    wins: 1,
                    years: 18,
                    excess: 0.0,
                    rule_turnover: 0.5,
                };
                aggs[k].runs.push((WF_FRESH_SEED + j, r));
                net[k].runs.push((
                    WF_FRESH_SEED + j,
                    PathResult {
                        sharpe: s - 0.05,
                        ..r
                    },
                ));
            }
        }
        WfStudy {
            rules: (0..n)
                .map(|i| WfRule {
                    id: format!("gen_{:04}", i + 1),
                    label: format!("rule {i}"),
                    family: "trend",
                })
                .collect(),
            held: vec![Default::default(); ms.len()],
            methods: ms,
            aggs,
            net,
            survivors: surv,
            first: WF_FRESH_SEED,
            seeds: WF_FRESH_SEEDS,
            years_held: 18,
            errors: 0,
            first_error: None,
            secs: 1.0,
        }
    }

    /// Round 24's medians, the round-25 pools a little above round 23.
    pub(crate) fn like_round_24(id: &str) -> f64 {
        match id {
            "wf-shrunk-5y-cap-pool-30" => 0.23,
            "wf-net-sharpe-exp-cap-pool-30" => 0.21,
            "wf-net-sharpe-5y-cap-pool-30" => 0.19,
            "wf-persist-5y-cap-pool-30" => 0.17,
            "wf-net-sharpe-5y-cap-pool-60" => 0.15,
            "wf-net-sharpe-pool-30" => 0.13,
            "wf-growth-5y-cap-pool-30" => 0.04,
            "wf-combo-5y-cap-pool-30" => 0.22,
            "wf-shrunk60-5y-cap-pool-30" => 0.20,
            "static-50" => 0.34,
            "static-top-10" => 0.30,
            "all-rules" => 0.06,
            "hold-spy" => 0.02,
            "hold-qqq" => 0.03,
            _ => f64::NAN,
        }
    }

    /// The CSV of a fixture where every check holds (also for the report tests).
    pub(crate) fn csv_fixture() -> String {
        csv(&derive(&study(like_round_24)).unwrap())
    }

    #[test]
    fn fresh_seeds_do_not_overlap_any_earlier_range() {
        let fresh = fresh_seeds(WF_FRESH_SEEDS);
        assert_eq!(fresh.len(), 50);
        assert_eq!((fresh[0], fresh[49]), (31001, 31050));
        // Every earlier range: generate (screen and full seeds from 1, the unseen shapes from
        // 1001), --robust, --walk-forward, --costs, --holdout (13001 and 17001 up, at most 12
        // seeds per shape) and --holdout --fresh (23001 and 27001 up).
        let mut earlier: Vec<(u64, u64)> = vec![
            (
                1,
                crate::generated::FULL_SEEDS.max(crate::stress_unseen::TUNED_SEEDS),
            ),
            (UNSEEN_SEED, UNSEEN_SEEDS),
            (CHAIN_SEED, CHAIN_SEEDS),
            (WF_SEED, WF_SEEDS),
            (COST_SEED, COST_SEEDS),
            (HOLDOUT_SEED, HOLDOUT_SEEDS),
            (NEW_SEED, HOLDOUT_SEEDS),
        ];
        earlier.extend(
            crate::holdout_fresh::fresh_seeds(FRESH_SEEDS)
                .into_iter()
                .map(|s| (s, 1)),
        );
        for (first, n) in earlier {
            for s in first..first + n {
                assert!(!fresh.contains(&s), "seed {s} reused");
            }
            assert!(first + n <= WF_FRESH_SEED, "{first}+{n}");
        }
        assert_ne!(SEED_A, crate::holdout_fresh::SEED_A);
        assert_ne!(SEED_A, SEED_DESC);
    }

    #[test]
    fn fresh_methods_are_the_pools_and_the_references_only() {
        let ms = fresh_methods(60, 61, &[0, 1], &[0, 1, 2], &[62, 63]);
        let ids: Vec<&str> = ms.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "wf-net-sharpe-pool-30",
                "wf-net-sharpe-5y-cap-pool-30",
                "wf-persist-5y-cap-pool-30",
                "wf-shrunk-5y-cap-pool-30",
                "wf-net-sharpe-exp-cap-pool-30",
                "wf-net-sharpe-5y-cap-pool-60",
                "wf-growth-5y-cap-pool-30",
                "wf-combo-5y-cap-pool-30",
                "wf-shrunk60-5y-cap-pool-30",
                "hold-spy",
                "hold-qqq",
                "static-top-10",
                "static-3",
                "all-rules",
            ]
        );
        // The same definitions as the main run's.
        let all = methods(60, 61, &[0, 1], &[0, 1, 2], &[62, 63]);
        for m in &ms {
            assert!(all.contains(m), "{}", m.id);
        }
        // The ids the checks read are the methods' own.
        let pool = |s: Score| format!("wf-{}-pool-{POOL_TOP}", s.id());
        assert_eq!(pool(round24_pools()[1].0), SHRUNK_ID);
        assert_eq!(pool(round24_pools()[4].0), GROWTH_ID);
        assert_eq!(pool(Score::round23()[1]), BASE_ID);
        assert_eq!(round25_pools().len(), 2);
        assert_eq!(ms.iter().filter(|m| m.kind == "walk-forward").count(), 9);
    }

    #[test]
    fn checks_are_pre_registered_and_the_markdown_has_three_verdicts() {
        assert_eq!(PREREGISTERED.map(|c| c.id), ["a", "b", "c"]);
        let pre = preregistration(WF_FRESH_SEEDS, 60, STATIC_N);
        assert!(pre.contains("seeds 31001-31050"));
        assert!(pre.contains("chosen **after** seeing round 24"));
        let f = derive(&study(like_round_24)).unwrap();
        assert!(f.holds_a() && f.holds_b() && f.holds_c());
        assert_eq!(f.b_pools().len(), 8);
        assert_eq!(f.best_pool().unwrap().id, SHRUNK_ID);
        // Paired margins are exact: the noise cancels.
        assert!((f.a.value - 0.04).abs() < 1e-12 && (f.a.lo - 0.04).abs() < 1e-9);
        assert!((f.a_median_diff - 0.04).abs() < 1e-12);
        assert_eq!(f.desc.len(), 8);
        let md = markdown(&f, 1.0, "bm-lab generate --walk-forward --fresh");
        let pre_at = md.find("## Pre-registered checks").unwrap();
        let res_at = md.find("## Results").unwrap();
        assert!(pre_at < res_at);
        assert!(
            !md[..res_at].contains("| `wf-") && !md[..res_at].contains("holds**"),
            "no fresh result before the checks"
        );
        assert!(res_at < md.find("## Checks").unwrap());
        for id in ["a", "b", "c"] {
            assert!(md.contains(&format!("- **({id}) holds**")), "{id}");
            assert!(md.contains(&format!("| ({id}) |")), "{id}");
        }
        assert!(md.contains("SYNTHETIC") && !md.contains("Not the pre-registered run"));
        assert!(!md.contains("NaN"));
        let text = csv(&f);
        assert!(text.starts_with("# SYNTHETIC"));
        assert_eq!(text.lines().nth(1).unwrap(), CSV_COLUMNS.join(","));
        assert_eq!(text.matches("\nrow,").count(), 14);
        assert_eq!(text.matches("\npath,").count(), 14 * 50);
        assert_eq!(text.matches("\nverdict,").count(), 3);
        assert_eq!(text.matches(",holds,").count(), 3);
        // Each check can fail.
        let g = derive(&study(|id| match id {
            "wf-shrunk-5y-cap-pool-30" => 0.18,
            "wf-net-sharpe-pool-30" => 0.05,
            "wf-combo-5y-cap-pool-30" => 0.40,
            x => like_round_24(x),
        }))
        .unwrap();
        assert!(!g.holds_a() && !g.holds_b() && !g.holds_c());
        let md = markdown(&g, 1.0, "x");
        for id in ["a", "b", "c"] {
            assert!(md.contains(&format!("- **({id}) fails**")), "{id}");
        }
        assert!(md.contains("not above both: `wf-net-sharpe-pool-30` 0.05"));
        // A higher median with an interval that reaches zero still fails (a).
        let mut h = derive(&study(like_round_24)).unwrap();
        h.a.lo = -0.01;
        assert!(!h.holds_a());
        // Growth below everything does not fail (b).
        let k = derive(&study(|id| match id {
            "wf-growth-5y-cap-pool-30" => -0.5,
            x => like_round_24(x),
        }))
        .unwrap();
        assert!(k.holds_b());
        // A smoke run is marked.
        let mut s = study(like_round_24);
        s.seeds = 2;
        let small = derive(&s).unwrap();
        assert!(markdown(&small, 1.0, "x").contains("Not the pre-registered run"));
    }

    #[test]
    fn missing_rows_are_errors() {
        let mut st = study(like_round_24);
        let k = st.methods.iter().position(|m| m.id == SHRUNK_ID).unwrap();
        st.methods[k].id = "other".into();
        assert!(derive(&st).is_err());
    }
}
