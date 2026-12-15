//! `bm-lab generate --holdout --fresh` (round 23): a fresh, sealed holdout on **SYNTHETIC**
//! prices (generated, not market data).
//!
//! # Why
//!
//! Rounds 19 to 22 scored the survivors on the holdout of `generated_holdout` (seeds 13001 and
//! 17001 up) and then looked at it again while choosing what to build next: the pool size
//! (20 to 50), the survivor pool template, its variants. That holdout is no longer untouched,
//! so its best rows (the equal-weight survivor pool) are flattered by the choice. This run
//! replays the same design on seeds no earlier step used and reads only the comparisons fixed
//! below, before any number was seen.
//!
//! # Paths
//!
//! The 12 shapes of the main holdout with the same treatment (`generated_holdout::main_shapes`):
//! the 7 round-19 shapes with the per-seed jitter (seeds from [`FRESH_SEED`]) and the 5 round-20
//! shapes with the jitter and the in-phase noise (seeds from [`FRESH_SEED`] +
//! `generated_holdout::NEW_OFFSET`), [`FRESH_SEEDS`] seeds each: 144 paths. No noise check.
//!
//! # What runs
//!
//! Only what the pre-registered comparisons read: hold SPY, the template
//! [`POOL_TEMPLATE`], the 50 survivors and the same 50 random rules as the main holdout
//! (`generated_holdout::RANDOM_SEED`, drawn from every generated rule) as rules and as
//! equal-weight portfolios, and equal-weight pools of the top [`POOL_SIZES`] survivors. No other
//! row or rule is computed, so nothing else can be read off these paths.
//!
//! # The comparisons that count
//!
//! [`PREREGISTERED`], written into the markdown before any result. Nothing else in this run
//! counts as evidence, and nothing may be picked, tuned or dropped by these numbers; once a
//! later round does, this holdout is spent too.
//!
//! Writes `holdout_fresh.csv` and `holdout_fresh.md` next to `survivors.csv` (the main
//! holdout's files are left alone) and the chart `gen_holdout_fresh.svg`
//! (`holdout_charts::fresh_chart`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use crate::cli::write;
use crate::generated::f4;
use crate::generated_blends::{read_survivors, RowDef};
use crate::generated_holdout::{
    base_rows, draw, main_shapes, paired_bootstrap, run, sum_on, Boot, Study, Sum, BOOT, BOOT_SEED,
    HOLDOUT_SEED, HOLDOUT_SEEDS, NEW_OFFSET, NEW_SEED, RANDOM_N, RANDOM_SEED,
};
use crate::generated_robust::{decor_from_blends, CHAIN_SEED, CHAIN_SEEDS};
use crate::generated_wf::{rules, survivor_columns, WF_SEED, WF_SEEDS};
use crate::holdout_pools::Pool;

// ------------------------------------------------------------------ settings (fixed first)

/// First fresh seed of the round-19 shapes: 23001 and up. The round-20 shapes run from
/// `FRESH_SEED + NEW_OFFSET` (27001 and up), as in the main holdout.
pub const FRESH_SEED: u64 = 23001;
/// Seeds per shape: the main holdout's 12.
pub const FRESH_SEEDS: u64 = HOLDOUT_SEEDS;
/// First fresh seed of the round-20 shapes.
pub const FRESH_NEW_SEED: u64 = FRESH_SEED + NEW_OFFSET;
/// The template of comparison (b), by its name in `bm_blend::templates`.
pub const POOL_TEMPLATE: &str = "Survivor pool (top 30, equal weight)";
/// The reference of comparison (b).
pub const SPY_ROW: &str = "hold-spy";
/// Pool sizes of comparison (c): equal money in the first k survivors of `survivors.csv`.
pub const POOL_SIZES: [usize; 3] = [5, 20, 50];
/// The paired margins of comparison (c): (stat, larger pool, smaller pool).
pub const POOL_MARGINS: [(&str, usize, usize); 3] = [
    ("c_top20_minus_top5", 20, 5),
    ("c_top50_minus_top5", 50, 5),
    ("c_top50_minus_top20", 50, 20),
];
/// Bootstrap seeds: (a) is the main holdout's equal-weight test seed; (b) and (c) are new.
pub const SEED_A: u64 = BOOT_SEED ^ 1;
pub const SEED_B: u64 = BOOT_SEED ^ 0x2300_000B;
pub const SEED_C: u64 = BOOT_SEED ^ 0x2300_000C;

/// Output files, next to `survivors.csv`, and the chart's file name.
pub const CSV_FILE: &str = "holdout_fresh.csv";
pub const MD_FILE: &str = "holdout_fresh.md";
pub const CHART: &str = "gen_holdout_fresh.svg";

/// One pre-registered comparison: what is measured and when its round-20 claim holds.
pub struct Comparison {
    pub id: &'static str,
    pub claim: &'static str,
    pub measure: &'static str,
    pub holds_if: &'static str,
}

/// The only comparisons that count, fixed before the first fresh run.
pub const PREREGISTERED: [Comparison; 3] = [
    Comparison {
        id: "a",
        claim: "The survivors beat rules drawn at random (the main holdout as round 22 reran it: equal-weight survivors minus equal-weight random 50, +0.32 Sharpe per path, 95% +0.29 to +0.34).",
        measure: "On each path, the Sharpe over the cash yield of the equal-weight survivors (`ew-survivors`: equal money in the 50 survivors, traded back every 21 bars) minus that of the equal-weight random 50 (`ew-random-50`: the main holdout's control draw). Reported: the mean over all paths with a 95% paired bootstrap interval (paths resampled within shape, 10,000 draws) and a one-sided p-value.",
        holds_if: "the 95% interval is above zero.",
    },
    Comparison {
        id: "b",
        claim: "The survivor pool template beats SPY with a far smaller drawdown (the main holdout as round 22 reran it: median Sharpe 0.345 vs 0.138, worst drawdown 34% vs 86%).",
        measure: "\"Survivor pool (top 30, equal weight)\" minus hold SPY over all paths: median Sharpe of each and the difference of the medians; the worst drawdown on any path of each. Also reported: the mean per-path Sharpe difference with a 95% paired bootstrap interval.",
        holds_if: "the pool's median Sharpe is above SPY's and its worst drawdown is below SPY's.",
    },
    Comparison {
        id: "c",
        claim: "Pool 20 to 50 survivors rather than 5 (round 20; the main holdout as round 22 reran it: median Sharpe 0.33 / 0.34 / 0.32 and worst drawdown 45% / 35% / 31% for the top 5 / 20 / 50).",
        measure: "Equal-weight pools of the top 5, top 20 and top 50 survivors by screen order (traded back every 21 bars): median Sharpe and worst drawdown of each over all paths, and the mean per-path Sharpe differences top 20 - top 5, top 50 - top 5 and top 50 - top 20 with 95% paired bootstrap intervals.",
        holds_if: "the top 20 and the top 50 each have a worst drawdown below the top 5's and a mean per-path Sharpe difference over the top 5 at or above zero.",
    },
];

// The fresh seeds must stay clear of every earlier range (see `tests` for the full check).
const _: () = assert!(FRESH_SEED > NEW_SEED + NEW_OFFSET);
const _: () = assert!(FRESH_NEW_SEED > FRESH_SEED + FRESH_SEEDS);
const _: () = assert!(FRESH_SEED > CHAIN_SEED + CHAIN_SEEDS);
const _: () = assert!(FRESH_SEED > WF_SEED + WF_SEEDS);
const _: () = assert!(FRESH_SEED > HOLDOUT_SEED + NEW_OFFSET);

/// Every seed the fresh run uses, in run order.
pub fn fresh_seeds(seeds: u64) -> Vec<u64> {
    main_shapes(FRESH_SEED)
        .iter()
        .flat_map(|s| (0..seeds).map(move |k| s.first + k))
        .collect()
}

// ------------------------------------------------------------------ results

/// The numbers of the pre-registered comparisons.
pub struct Fresh {
    pub paths: usize,
    /// (id, label, summary over all paths) for SPY, the pool template, the two equal-weight
    /// portfolios and the top-k pools.
    pub rows: Vec<(String, String, Sum)>,
    pub a: Boot,
    /// Median pool Sharpe minus median SPY Sharpe, and the paired per-path mean.
    pub b_median_diff: f64,
    pub b_paired: Boot,
    /// (stat, paired margin) for [`POOL_MARGINS`].
    pub c: Vec<(&'static str, Boot)>,
}

impl Fresh {
    pub fn row(&self, id: &str) -> Option<&Sum> {
        self.rows.iter().find(|r| r.0 == id).map(|r| &r.2)
    }
    pub fn holds_a(&self) -> bool {
        self.a.lo > 0.0
    }
    pub fn holds_b(&self) -> bool {
        match (self.row(SPY_ROW), self.row(&pool_id())) {
            (Some(s), Some(p)) => self.b_median_diff > 0.0 && p.worst_dd < s.worst_dd,
            _ => false,
        }
    }
    pub fn holds_c(&self) -> bool {
        let dd = |k: usize| self.row(&top_id(k)).map_or(f64::NAN, |s| s.worst_dd);
        let m = |stat: &str| {
            self.c
                .iter()
                .find(|x| x.0 == stat)
                .map_or(f64::NAN, |x| x.1.value)
        };
        dd(20) < dd(5)
            && dd(50) < dd(5)
            && m("c_top20_minus_top5") >= 0.0
            && m("c_top50_minus_top5") >= 0.0
    }
}

/// Row id of the pool template in the fresh files.
pub fn pool_id() -> String {
    "survivor-pool-top-30".into()
}

/// Row id of the top-k pool.
pub fn top_id(k: usize) -> String {
    format!("top-{k}")
}

/// Per path: the Sharpe of `runs` (NaN where it did not run).
fn sharpes(runs: &[Option<crate::generated_robust::ChainStats>]) -> Vec<f64> {
    runs.iter()
        .map(|r| r.map_or(f64::NAN, |s| s.sharpe))
        .collect()
}

/// The comparisons from a study run with rows `[SPY, pool template]` and pools of
/// [`POOL_SIZES`] in that order.
pub fn derive(st: &Study) -> Result<Fresh, String> {
    let spy = st
        .rows
        .iter()
        .position(|r| r.id == SPY_ROW)
        .ok_or("fresh holdout: no hold-spy row")?;
    let pool = st
        .rows
        .iter()
        .position(|r| r.name == POOL_TEMPLATE)
        .ok_or_else(|| format!("fresh holdout: no template named {POOL_TEMPLATE}"))?;
    let all = |runs: &[Option<_>]| sum_on(runs, &st.paths, |_| true);
    let shape: Vec<usize> = st.paths.iter().map(|p| p.shape).collect();
    let mut rows = vec![
        (
            SPY_ROW.to_string(),
            "hold SPY".to_string(),
            all(&st.row_runs[spy]),
        ),
        (
            pool_id(),
            POOL_TEMPLATE.to_string(),
            all(&st.row_runs[pool]),
        ),
        (
            "ew-survivors".into(),
            "survivors, equal weight".into(),
            all(&st.ew[0]),
        ),
        (
            "ew-random-50".into(),
            "random 50, equal weight".into(),
            all(&st.ew[1]),
        ),
    ];
    let pool_of = |k: usize| st.pools.iter().position(|p| p.kind == "top" && p.k == k);
    for k in POOL_SIZES {
        let q = pool_of(k).ok_or_else(|| format!("fresh holdout: no top-{k} pool"))?;
        rows.push((
            top_id(k),
            format!("top {k} survivors, equal weight"),
            all(&st.pool_runs[q]),
        ));
    }
    let diff = |x: &[f64], y: &[f64]| -> Vec<f64> { x.iter().zip(y).map(|(a, b)| a - b).collect() };
    let a = paired_bootstrap(
        &diff(&sharpes(&st.ew[0]), &sharpes(&st.ew[1])),
        &shape,
        BOOT,
        SEED_A,
    );
    let b_paired = paired_bootstrap(
        &diff(&sharpes(&st.row_runs[pool]), &sharpes(&st.row_runs[spy])),
        &shape,
        BOOT,
        SEED_B,
    );
    let b_median_diff = rows[1].2.sharpe_median - rows[0].2.sharpe_median;
    let mut c = Vec::new();
    for (i, (stat, big, small)) in POOL_MARGINS.iter().enumerate() {
        let (x, y) = (pool_of(*big).unwrap_or(0), pool_of(*small).unwrap_or(0));
        let d = diff(&sharpes(&st.pool_runs[x]), &sharpes(&st.pool_runs[y]));
        c.push((*stat, paired_bootstrap(&d, &shape, BOOT, SEED_C ^ i as u64)));
    }
    Ok(Fresh {
        paths: st.paths.len(),
        rows,
        a,
        b_median_diff,
        b_paired,
        c,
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

fn pc(x: f64) -> String {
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

fn verdict(holds: bool) -> &'static str {
    if holds {
        "holds"
    } else {
        "fails"
    }
}

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The columns of `holdout_fresh.csv`.
pub const CSV_COLUMNS: [&str; 17] = [
    "part",
    "id",
    "label",
    "paths",
    "sharpe_median",
    "sharpe_p10",
    "sharpe_p90",
    "cagr_median",
    "cagr_p10",
    "worst_dd",
    "dd_median",
    "blowups",
    "value",
    "ci_lo",
    "ci_hi",
    "p_value",
    "verdict",
];

/// `holdout_fresh.csv`: `row` lines (over all paths), `test` lines (the margins) and one
/// `verdict` line per comparison.
pub fn csv(f: &Fresh, seeds: u64) -> String {
    let mut s = format!("# SYNTHETIC scenarios, not market data: the fresh sealed holdout (bm-lab generate --holdout --fresh). 12 shapes x {seeds} seeds (round-19 shapes from seed {FRESH_SEED}, round-20 shapes with in-phase noise from {FRESH_NEW_SEED}) that no earlier step used; only the pre-registered comparisons a, b and c of holdout_fresh.md were computed. part=row: over all paths; part=test: paired per-path margins (value = mean, 95% bootstrap interval within shape) and the difference of medians (b_median_diff); part=verdict: whether the comparison's claim holds.\n");
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let line = |s: &mut String, cells: Vec<String>| {
        s.push_str(&cells.join(","));
        s.push('\n');
    };
    let blank = || String::new();
    for (id, label, m) in &f.rows {
        line(
            &mut s,
            vec![
                "row".into(),
                id.clone(),
                csv_field(label),
                m.paths.to_string(),
                f4(m.sharpe_median),
                f4(m.sharpe_p10),
                f4(m.sharpe_p90),
                f4(m.cagr_median),
                f4(m.cagr_p10),
                f4(m.worst_dd),
                f4(m.dd_median),
                m.blowups.to_string(),
                blank(),
                blank(),
                blank(),
                blank(),
                blank(),
            ],
        );
    }
    let test = |s: &mut String, id: &str, label: &str, b: &Boot| {
        line(
            s,
            [
                vec!["test".into(), id.into(), csv_field(label), b.n.to_string()],
                vec![blank(); 8],
                vec![f4(b.value), f4(b.lo), f4(b.hi), f4(b.p), blank()],
            ]
            .concat(),
        );
    };
    test(
        &mut s,
        "a_ew_survivors_minus_ew_random",
        "equal-weight survivors - equal-weight random 50, Sharpe per path",
        &f.a,
    );
    line(
        &mut s,
        [
            vec![
                "test".into(),
                "b_median_diff".into(),
                csv_field("median Sharpe: Survivor pool (top 30) - hold SPY"),
                f.paths.to_string(),
            ],
            vec![blank(); 8],
            vec![f4(f.b_median_diff), blank(), blank(), blank(), blank()],
        ]
        .concat(),
    );
    test(
        &mut s,
        "b_pool_minus_spy",
        "Survivor pool (top 30) - hold SPY, Sharpe per path",
        &f.b_paired,
    );
    for (stat, b) in &f.c {
        let (_, big, small) = POOL_MARGINS
            .iter()
            .find(|m| m.0 == *stat)
            .copied()
            .unwrap_or((stat, 0, 0));
        test(
            &mut s,
            stat,
            &format!("top {big} - top {small}, Sharpe per path"),
            b,
        );
    }
    for (c, holds) in PREREGISTERED
        .iter()
        .zip([f.holds_a(), f.holds_b(), f.holds_c()])
    {
        line(
            &mut s,
            [
                vec![
                    "verdict".into(),
                    c.id.into(),
                    csv_field(c.holds_if),
                    f.paths.to_string(),
                ],
                vec![blank(); 12],
                vec![verdict(holds).into()],
            ]
            .concat(),
        );
    }
    s
}

/// The pre-registration block: written from [`PREREGISTERED`] and the settings alone, so it
/// reads the same before and after the run.
pub fn preregistration(seeds: u64) -> String {
    let mut md = String::new();
    let _ = writeln!(
        md,
        "## Pre-registered comparisons (fixed in code before the first run)\n"
    );
    let _ = writeln!(md, "- **Paths**: the 12 shapes of `holdout.md` with the same treatment, {seeds} seeds each that no earlier step used: the 7 round-19 shapes with the per-seed jitter on seeds {FRESH_SEED}-{}, the 5 round-20 shapes with the jitter and the in-phase noise on seeds {FRESH_NEW_SEED}-{} ({} paths). No noise check.", FRESH_SEED + seeds - 1, FRESH_NEW_SEED + seeds - 1, 12 * seeds);
    let _ = writeln!(md, "- **Computed**: hold SPY, the template \"{POOL_TEMPLATE}\", the 50 survivors of `survivors.csv` and the main holdout's {RANDOM_N} random rules (seed `{RANDOM_SEED:#x}`) as equal-weight portfolios, and equal-weight pools of the top {:?} survivors. Nothing else runs on these paths, so nothing else can be read off them.", POOL_SIZES);
    let _ = writeln!(md, "- **Only these three comparisons count.** Everything is over all paths; Sharpe is over the cash yield per path; intervals resample paths within shape ({BOOT} draws).");
    for c in &PREREGISTERED {
        let _ = writeln!(
            md,
            "  - **({})** Claim: {} Measure: {} The claim holds if {}",
            c.id, c.claim, c.measure, c.holds_if
        );
    }
    let _ = writeln!(md, "- **Sealed**: no rule, blend, template, pool size or setting may be picked, tuned or dropped by these numbers. A round that does spends this holdout too.\n");
    md
}

/// `holdout_fresh.md`: the pre-registration first, then the results.
pub fn markdown(f: &Fresh, seeds: u64, secs: f64, command: &str) -> String {
    let mut md = String::new();
    let _ = writeln!(md, "# Fresh sealed holdout of the generated survivors on SYNTHETIC scenarios (not market data)\n");
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. The main holdout (`holdout.md`, seeds 13001 and 17001 up) was looked at in rounds 19 to 22 while choosing the pool size and the survivor pool template, so it is no longer untouched. This run replays its design on fresh seeds and reads only the comparisons below, fixed before the run.\n");
    let _ = writeln!(md, "Command: `{command}` ({secs:.0} s)\n");
    if seeds != FRESH_SEEDS {
        let _ = writeln!(md, "> **Not the pre-registered run**: {seeds} seeds per shape instead of {FRESH_SEEDS}. A smoke test only; its numbers do not count.\n");
    }
    md.push_str(&preregistration(seeds));
    let _ = writeln!(md, "## Results (SYNTHETIC scenarios, {} paths)\n", f.paths);
    let _ = writeln!(md, "| row | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |");
    let _ = writeln!(md, "|---|---:|---:|---:|---:|---:|---:|");
    for (_, label, s) in &f.rows {
        let _ = writeln!(
            md,
            "| {label} | {} ({} to {}) | {} | {} | {} | {} | {}/{} |",
            sh(s.sharpe_median),
            sh(s.sharpe_p10),
            sh(s.sharpe_p90),
            pc(s.cagr_median),
            pc(s.cagr_p10),
            pc(s.worst_dd),
            pc(s.dd_median),
            s.blowups,
            s.paths
        );
    }
    let boot = |b: &Boot| {
        format!(
            "{} (95% {} to {}), p {}",
            sg(b.value),
            sg(b.lo),
            sg(b.hi),
            pval(b.p)
        )
    };
    let get = |id: &str| f.row(id).copied().unwrap_or_default();
    let (spy, pool) = (get(SPY_ROW), get(&pool_id()));
    let _ = writeln!(md, "\n| comparison | result | claim |");
    let _ = writeln!(md, "|---|---|---|");
    let _ = writeln!(
        md,
        "| (a) EW survivors - EW random 50, mean Sharpe per path | {} | **{}** |",
        boot(&f.a),
        verdict(f.holds_a())
    );
    let _ = writeln!(
        md,
        "| (b) pool (top 30) - SPY: median Sharpe; worst DD | {} vs {} ({}); worst DD {} vs {}; per path {} | **{}** |",
        sh(pool.sharpe_median),
        sh(spy.sharpe_median),
        sg(f.b_median_diff),
        pc(pool.worst_dd),
        pc(spy.worst_dd),
        boot(&f.b_paired),
        verdict(f.holds_b())
    );
    let tops: Vec<String> = POOL_SIZES
        .iter()
        .map(|k| {
            let s = get(&top_id(*k));
            format!("top {k} {} / {}", sh(s.sharpe_median), pc(s.worst_dd))
        })
        .collect();
    let margins: Vec<String> =
        f.c.iter()
            .map(|(stat, b)| {
                let (_, big, small) = POOL_MARGINS
                    .iter()
                    .find(|m| m.0 == *stat)
                    .copied()
                    .unwrap_or((stat, 0, 0));
                format!("{big} - {small} {}", boot(b))
            })
            .collect();
    let _ = writeln!(
        md,
        "| (c) pool size: median Sharpe / worst DD; mean Sharpe margins | {}; {} | **{}** |",
        tops.join(", "),
        margins.join("; "),
        verdict(f.holds_c())
    );
    let _ = writeln!(md, "\nChart: `docs/lab/report/{CHART}`. The CSV (`{CSV_FILE}`) holds the same numbers and nothing more.\n");
    let _ = writeln!(md, "Caveats: the same five-factor generator as the screen and the main holdout, so this tests fresh draws of the same 12 shapes, not a new market model; the bootstrap treats a shape's seeds as independent and says nothing about shapes outside these 12. None of this is market data.");
    md
}

// ------------------------------------------------------------------ main

/// `bm-lab generate --holdout --fresh`: the fresh run, then `holdout_fresh.csv`,
/// `holdout_fresh.md` in `out` and the chart at `chart`. `seeds` below [`FRESH_SEEDS`] is a
/// smoke test, marked as such in the markdown.
pub fn main(
    out: &Path,
    chart: &Path,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    if seeds > FRESH_SEEDS {
        return Err(format!(
            "--fresh runs at most the {FRESH_SEEDS} pre-registered seeds per shape (got {seeds})"
        ));
    }
    let read = |f: &str| {
        std::fs::read_to_string(out.join(f))
            .map_err(|e| format!("read {}: {e}", out.join(f).display()))
    };
    let survivors = read_survivors(&read("survivors.csv")?)?;
    let decor = decor_from_blends(&read("blends.csv")?, &survivors)?;
    let all_rules = rules();
    let surv_all = survivor_columns(&survivors, &all_rules)?;
    let rand_all = draw(all_rules.len(), RANDOM_N, RANDOM_SEED);
    if survivors.len() < POOL_SIZES[POOL_SIZES.len() - 1] {
        return Err(format!(
            "fresh holdout: {} survivors, the top-{} pool needs more",
            survivors.len(),
            POOL_SIZES[POOL_SIZES.len() - 1]
        ));
    }
    // Only the survivors and the random 50 run, re-indexed in rule order.
    let keep: Vec<usize> = surv_all
        .iter()
        .chain(&rand_all)
        .copied()
        .collect::<BTreeSet<usize>>()
        .into_iter()
        .collect();
    let at = |i: usize| keep.iter().position(|k| *k == i).unwrap_or(0);
    let rules: Vec<_> = keep.iter().map(|i| all_rules[*i].clone()).collect();
    let surv: Vec<usize> = surv_all.iter().map(|i| at(*i)).collect();
    let rand: Vec<usize> = rand_all.iter().map(|i| at(*i)).collect();
    let rows: Vec<RowDef> = base_rows(&survivors, &decor)?
        .into_iter()
        .filter(|r| r.id == SPY_ROW || r.name == POOL_TEMPLATE)
        .collect();
    let pools: Vec<Pool> = POOL_SIZES
        .iter()
        .map(|k| Pool {
            kind: "top",
            k: *k,
            draw: 0,
            members: surv[..*k].to_vec(),
        })
        .collect();
    eprintln!(
        "holdout --fresh: {} rows + {} rules + {} pools on 12 shapes x {seeds} seeds (from {FRESH_SEED} and {FRESH_NEW_SEED}), {threads} threads (SYNTHETIC)",
        rows.len(),
        rules.len(),
        pools.len()
    );
    let st = run(
        main_shapes(FRESH_SEED),
        seeds,
        rows,
        rules,
        surv,
        rand,
        pools,
        threads,
    );
    let f = derive(&st)?;
    let secs = clock.elapsed().as_secs_f64();
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&f, seeds);
    write(&out.join(CSV_FILE), &text)?;
    write(&out.join(MD_FILE), &markdown(&f, seeds, secs, command))?;
    let svg = crate::holdout_charts::fresh_chart(&text, &out.join(CSV_FILE).display().to_string())?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    println!(
        "fresh holdout (SYNTHETIC): (a) EW survivors - EW random 50 {:+.3} (95% {:+.3} to {:+.3}) {}; (b) pool - SPY median Sharpe {:+.3} {}; (c) pool size {}",
        f.a.value,
        f.a.lo,
        f.a.hi,
        verdict(f.holds_a()),
        f.b_median_diff,
        verdict(f.holds_b()),
        verdict(f.holds_c())
    );
    eprintln!(
        "wrote {}/{{{CSV_FILE},{MD_FILE}}} and {} in {secs:.0} s",
        out.display(),
        chart.display()
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_costs::{COST_SEED, COST_SEEDS};
    use crate::stress_unseen::{TUNED_SEEDS, UNSEEN_SEED, UNSEEN_SEEDS};

    /// Every seed range an earlier step used, as (step, first, count). Generous: the screen's
    /// and the stress runs' seeds 1 up are covered to the round-11 tuning seeds, and the main
    /// holdout to the most `--holdout-seeds` allows (`NEW_OFFSET` per range).
    fn used() -> Vec<(&'static str, u64, u64)> {
        let full = crate::generated::FULL_SEEDS.max(crate::generated::SCREEN_SEEDS);
        vec![
            ("screen and full seeds, stress shapes", 1, full),
            ("stress and round-11 tuning seeds", 1, TUNED_SEEDS),
            ("screen and full seeds, unseen shapes", UNSEEN_SEED, full),
            ("stress_unseen fresh seeds", UNSEEN_SEED, UNSEEN_SEEDS),
            (
                "costs screen seeds",
                1,
                crate::generated_costs::SCREEN_SEEDS,
            ),
            (
                "costs screen seeds, unseen shapes",
                UNSEEN_SEED,
                crate::generated_costs::SCREEN_SEEDS,
            ),
            ("robust chained paths", CHAIN_SEED, CHAIN_SEEDS),
            ("walk-forward", WF_SEED, WF_SEEDS),
            ("costs chained paths", COST_SEED, COST_SEEDS),
            ("holdout, round-19 shapes", HOLDOUT_SEED, HOLDOUT_SEEDS),
            (
                "holdout, round-20 shapes and noise check",
                NEW_SEED,
                HOLDOUT_SEEDS,
            ),
            ("holdout, any --holdout-seeds", HOLDOUT_SEED, 2 * NEW_OFFSET),
        ]
    }

    #[test]
    fn fresh_seeds_never_overlap_an_earlier_seed() {
        let fresh = fresh_seeds(FRESH_SEEDS);
        assert_eq!(fresh.len(), 144);
        assert_eq!(
            fresh.iter().collect::<BTreeSet<_>>().len(),
            24,
            "two ranges of 12"
        );
        assert_eq!(*fresh.iter().min().unwrap(), 23001);
        assert_eq!(*fresh.iter().max().unwrap(), 27012);
        for (step, first, n) in used() {
            for s in &fresh {
                assert!(
                    !(first..first + n).contains(s),
                    "fresh seed {s} is in the {step} range {first}..{}",
                    first + n
                );
            }
        }
        // The defaults the steps run with are the constants checked above.
        let shapes = main_shapes(HOLDOUT_SEED);
        assert!(shapes
            .iter()
            .all(|s| s.first == HOLDOUT_SEED || s.first == NEW_SEED));
        assert_eq!(
            crate::generated_holdout::noise_shapes(HOLDOUT_SEED)[0].first,
            NEW_SEED
        );
    }

    #[test]
    fn same_design_as_the_main_holdout_on_new_seeds() {
        let (a, b) = (main_shapes(FRESH_SEED), main_shapes(HOLDOUT_SEED));
        assert_eq!(a.len(), 12);
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.sc.id, y.sc.id);
            assert_eq!(x.rough, y.rough);
            assert_eq!(x.set, y.set);
            assert_ne!(x.first, y.first);
        }
    }

    /// A small `Fresh` whose three claims hold (also for the report tests).
    pub(crate) fn fixture() -> Fresh {
        Fresh {
            paths: 144,
            rows: vec![
                (
                    SPY_ROW.into(),
                    "hold SPY".into(),
                    Sum {
                        worst_dd: 0.86,
                        sharpe_median: 0.14,
                        ..Sum::default()
                    },
                ),
                (
                    pool_id(),
                    POOL_TEMPLATE.into(),
                    Sum {
                        worst_dd: 0.30,
                        sharpe_median: 0.31,
                        ..Sum::default()
                    },
                ),
                (
                    top_id(5),
                    "top 5".into(),
                    Sum {
                        worst_dd: 0.41,
                        ..Sum::default()
                    },
                ),
                (
                    top_id(20),
                    "top 20".into(),
                    Sum {
                        worst_dd: 0.32,
                        ..Sum::default()
                    },
                ),
                (
                    top_id(50),
                    "top 50".into(),
                    Sum {
                        worst_dd: 0.29,
                        ..Sum::default()
                    },
                ),
            ],
            a: Boot {
                value: 0.3,
                lo: 0.2,
                hi: 0.4,
                p: 0.0001,
                n: 144,
            },
            b_median_diff: 0.17,
            b_paired: Boot::default(),
            c: POOL_MARGINS
                .iter()
                .map(|m| {
                    (
                        m.0,
                        Boot {
                            value: 0.01,
                            ..Boot::default()
                        },
                    )
                })
                .collect(),
        }
    }

    /// `holdout_fresh.csv` of [`fixture`].
    pub(crate) fn csv_fixture() -> String {
        csv(&fixture(), FRESH_SEEDS)
    }

    #[test]
    fn preregistration_is_fixed_and_comes_before_any_number() {
        assert_eq!(PREREGISTERED.map(|c| c.id), ["a", "b", "c"]);
        let pre = preregistration(FRESH_SEEDS);
        assert!(pre.contains("seeds 23001-23012") && pre.contains("seeds 27001-27012"));
        assert!(pre.contains(POOL_TEMPLATE) && pre.contains("[5, 20, 50]"));
        let f = fixture();
        assert!(f.holds_a() && f.holds_b() && f.holds_c());
        let md = markdown(&f, FRESH_SEEDS, 1.0, "bm-lab generate --holdout --fresh");
        let pre_at = md.find("## Pre-registered comparisons").unwrap();
        let res_at = md.find("## Results").unwrap();
        assert!(pre_at < res_at);
        assert!(
            !md[..pre_at].contains("0.31"),
            "no result before the pre-registration"
        );
        assert!(md.contains("SYNTHETIC") && !md.contains("Not the pre-registered run"));
        assert!(markdown(&f, 1, 1.0, "x").contains("Not the pre-registered run"));
        let text = csv(&f, FRESH_SEEDS);
        assert!(text.starts_with("# SYNTHETIC"));
        assert_eq!(text.matches("\nverdict,").count(), 3);
        assert_eq!(text.matches(",holds\n").count(), 3);
        let svg = crate::holdout_charts::fresh_chart(&text, "x.csv").unwrap();
        assert!(svg.contains("SYNTHETIC") && !svg.contains("<style"));
        // A larger top-5 drawdown is the claim; a smaller one fails (c).
        let mut g = f;
        g.rows[2].2.worst_dd = 0.2;
        assert!(!g.holds_c());
    }
}
