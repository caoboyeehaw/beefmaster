//! `bm-lab stress --unseen`: an out-of-sample check of the synthetic crash stress test.
//!
//! **Generated prices, not market data** (see [`crate::stress`]). The round-eleven rules
//! (S99-S105, `crates/bm-backtest/src/strategies/crashaware.rs`) had their defaults picked on
//! synthetic seeds 1 to 32, and every rule in the catalog has been read against the six
//! hand-made shapes of `stress.md` (seeds 1 to 10) for several rounds, so those numbers flatter
//! whatever was tuned or chosen on them. This mode runs three sets through the same generator
//! and the same scoring:
//!
//! * `in_sample`: the six original scenarios, seeds 1 to 10 (the published `stress.md` worlds);
//! * `fresh_seeds`: the same six scenarios on seeds 1001 to 1020, never used before (isolates
//!   luck in the seeds from the shapes);
//! * `unseen`: six perturbed shapes, one per original, on seeds 1001 to 1020 (see
//!   [`scenarios`] and [`PAIRS`]). The perturbations were fixed and written down before the
//!   first run and were not changed after it.
//!
//! It runs every no-put catalog strategy at default parameters, the buy-and-hold references,
//! the equal-weight blend of every strategy and the app's allocator templates
//! (`bm_blend::templates`), and writes `unseen.md` and `unseen.csv`. The original outputs
//! (`stress.md`, `stress.csv` and the rest) are not touched.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use bm_backtest::catalog;

use crate::cli::write;
use crate::stress::{
    agg, crash_window, generate, median, or_none, pct, ph, protected, Agg, Phase, RunStats,
    Scenario, BLEND, BLOWUP_DD,
};
use crate::stress_blends::BlendDef;

/// First seed of the fresh and unseen sets.
pub const UNSEEN_SEED: u64 = 1001;
/// Seeds per scenario in the fresh and unseen sets.
pub const UNSEEN_SEEDS: u64 = 20;
/// Seeds per scenario of the in-sample set (the published `stress.md` runs: 1 to 10).
pub const IN_SAMPLE_SEEDS: u64 = 10;
/// Seeds 1 to this were used to pick the round-eleven defaults; fresh seeds start above it.
pub const TUNED_SEEDS: u64 = 32;
/// The round-eleven crash-aware rules, by research number.
pub const ROUND11: [(&str, &str); 7] = [
    ("S99", "lev_sector_momentum"),
    ("S100", "lev_trend_atr"),
    ("S101", "lev_dip_contango"),
    ("S102", "lev_dual_speed"),
    ("S103", "lev_risk_parity"),
    ("S104", "beta_momentum_brake"),
    ("S105", "itm_leaps_trend"),
];
/// Each perturbed shape and the original scenario it varies.
pub const PAIRS: [(&str, &str); 6] = [
    ("bumpy_bull", "steady_bull"),
    ("fast_crash_2008", "slow_crash_2008"),
    ("slow_deep_v", "v_crash_2020"),
    ("rates_shock_2022", "rates_2022"),
    ("volatile_chop", "sideways_chop"),
    ("tech_contagion", "tech_crash"),
];
/// A median drawdown this much deeper than in-sample, in a paired shape, is "fell apart".
const WORSE_DD: f64 = 0.10;

/// The original scenario an unseen one varies, or the unseen one an original is varied by.
pub fn pair_of(id: &str) -> &'static str {
    PAIRS
        .iter()
        .find_map(|(u, o)| {
            if *u == id {
                Some(*o)
            } else if *o == id {
                Some(*u)
            } else {
                None
            }
        })
        .unwrap_or("")
}

/// The six perturbed shapes, in the order of the originals they vary. Fixed before the first
/// run: each changes the speed, depth, vol or reach of one original and keeps the rest.
pub fn scenarios() -> Vec<Scenario> {
    let chop: Vec<Phase> = (0..12)
        .map(|i| {
            let (m, t) = if i % 2 == 0 {
                (0.15, 0.05)
            } else {
                (1.0 / 1.15 - 1.0, 1.0 / 1.05 - 1.0)
            };
            ph("swing", 63, m, t, 0.0, 3.0, 2.0, 3.5, 0.30, 0.14)
        })
        .collect();
    vec![
        Scenario {
            id: "bumpy_bull",
            title: "Bumpy bull (steady bull, more vol and a correction)",
            about: "The steady bull's +45% over 756 bars, but at 16% vol (13% in-sample) and with \
                    a 30-bar -14% correction at 35% vol after 300 bars (spread to 4.6%).",
            levels: (3.0, 2.0, 3.5),
            phases: vec![
                ph("bull", 300, 0.22, 0.06, 0.03, 3.2, 2.1, 3.3, 0.16, 0.09),
                ph(
                    "correction",
                    30,
                    -0.14,
                    -0.03,
                    -0.04,
                    2.9,
                    2.0,
                    4.6,
                    0.35,
                    0.12,
                ),
                ph(
                    "bull_again",
                    426,
                    0.38,
                    0.06,
                    0.04,
                    3.3,
                    2.2,
                    3.3,
                    0.16,
                    0.09,
                ),
            ],
            crash: None,
        },
        Scenario {
            id: "fast_crash_2008",
            title: "Faster 2008 (same fall in half the bars)",
            about: "The 2008 shape's four falling phases at half their length (rollover 60, \
                    decline 100, crash 55, final leg 30 bars; 245 bars to the trough instead of \
                    490), same moves, vols, yields and spread; same 250-bar recovery.",
            levels: (5.0, 4.8, 3.0),
            phases: vec![
                ph("rollover", 60, -0.05, 0.0, 0.10, 4.6, 3.5, 5.0, 0.17, 0.08),
                ph(
                    "decline", 100, -0.18, -0.03, 0.25, 4.0, 1.6, 8.0, 0.22, 0.09,
                ),
                ph(
                    "crash", 55, -0.38, -0.05, -0.50, 2.3, 0.05, 17.0, 0.55, 0.15,
                ),
                ph(
                    "final_leg",
                    30,
                    -0.12,
                    0.0,
                    -0.10,
                    2.8,
                    0.10,
                    16.0,
                    0.40,
                    0.12,
                ),
                ph(
                    "recovery", 250, 0.55, 0.08, 0.25, 3.6, 0.10, 7.0, 0.24, 0.10,
                ),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "slow_deep_v",
            title: "Slower, deeper V (-45% in 60 bars)",
            about: "The 2020 shape with a deeper, slower fall: market -45% over 60 bars at 65% \
                    vol (in-sample -34% in 23 at 85%), spread to 10%, yields to 0.6%; a 90-bar \
                    +35% rebound, then recovery; same total length.",
            levels: (1.8, 1.55, 3.5),
            phases: vec![
                ph("melt_up", 40, 0.05, 0.03, 0.02, 1.6, 1.55, 3.3, 0.12, 0.08),
                ph("crash", 60, -0.45, 0.02, -0.35, 0.6, 0.05, 10.0, 0.65, 0.15),
                ph("rebound", 90, 0.35, 0.08, 0.05, 0.65, 0.10, 7.0, 0.40, 0.12),
                ph(
                    "recovery", 200, 0.25, 0.08, 0.25, 0.95, 0.08, 4.0, 0.20, 0.10,
                ),
                ph("bull", 113, 0.08, 0.03, 0.10, 1.4, 0.05, 3.3, 0.14, 0.08),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "rates_shock_2022",
            title: "Sharper 2022 rates shock",
            about: "The 2022 shape with the rate rise front-loaded and larger: the 10-year yield \
                    1.5% to 3.5% in the first 30 bars while stocks fall 15% at 32% vol, then on \
                    to 5.0% (in-sample 4.2%) with bills at 5%; stocks about -35% peak to trough \
                    in three legs, same total length.",
            levels: (1.5, 0.05, 3.0),
            phases: vec![
                ph("shock", 30, -0.15, -0.08, 0.25, 3.5, 1.5, 4.5, 0.32, 0.14),
                ph("grind", 120, -0.12, -0.08, 0.05, 4.0, 3.5, 5.5, 0.26, 0.12),
                ph(
                    "bear_rally",
                    40,
                    0.10,
                    0.05,
                    -0.05,
                    3.6,
                    3.7,
                    4.6,
                    0.20,
                    0.10,
                ),
                ph(
                    "third_leg",
                    60,
                    -0.15,
                    -0.08,
                    -0.12,
                    5.0,
                    5.0,
                    6.0,
                    0.30,
                    0.12,
                ),
                ph(
                    "recovery", 255, 0.22, 0.15, -0.05, 4.5, 5.25, 4.2, 0.17, 0.10,
                ),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "volatile_chop",
            title: "Volatile chop (faster, wider swings)",
            about: "Twelve +15% / -13% market swings of 63 bars at 30% vol (in-sample eight \
                    +10% / -9.1% swings of 95 bars at 20%); ends where it started; rates flat.",
            levels: (3.0, 2.0, 3.5),
            phases: chop,
            crash: None,
        },
        Scenario {
            id: "tech_contagion",
            title: "Tech crash that spreads to the market",
            about: "The tech run-up, then tech -35% over 150 bars (market -5%), then contagion: \
                    market -30% over 120 bars at 45% vol, spread to 9%, bills to 0.3%, \
                    commodities -20%; then a 280-bar recovery. QQQ about -50%, SPY about -40%.",
            levels: (3.0, 2.0, 3.5),
            phases: vec![
                ph(
                    "tech_bubble",
                    150,
                    0.10,
                    0.22,
                    0.03,
                    3.3,
                    2.3,
                    3.2,
                    0.17,
                    0.14,
                ),
                ph(
                    "tech_crash",
                    150,
                    -0.05,
                    -0.35,
                    0.05,
                    2.8,
                    1.8,
                    4.5,
                    0.26,
                    0.32,
                ),
                ph(
                    "contagion",
                    120,
                    -0.30,
                    -0.10,
                    -0.20,
                    2.0,
                    0.3,
                    9.0,
                    0.45,
                    0.20,
                ),
                ph("recovery", 280, 0.40, 0.05, 0.10, 2.8, 0.5, 4.0, 0.20, 0.12),
            ],
            crash: Some("QQQ"),
        },
    ]
}

// ------------------------------------------------------------------ options

struct Opts {
    out: PathBuf,
    seed: u64,
    seeds: u64,
    in_sample_seeds: u64,
    threads: usize,
    only: Option<Vec<String>>,
    templates: bool,
}

const USAGE: &str = "usage: bm-lab stress --unseen [--out docs/lab/stress] [--seed 1001] \
[--seeds 20] [--in-sample-seeds 10] [--threads N] [--strategies a,b] [--no-templates]
Out-of-sample check of the SYNTHETIC stress test (generated prices, not market data): every
no-put strategy, the buy-and-hold references and the app's allocator templates on the six
original scenarios (seeds 1 to 10, the published worlds), the same scenarios on fresh seeds
(1001 upward), and six perturbed shapes on the fresh seeds. Writes unseen.md and unseen.csv;
stress.md and the other stress outputs are not touched.";

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        out: PathBuf::from("docs/lab/stress"),
        seed: UNSEEN_SEED,
        seeds: UNSEEN_SEEDS,
        in_sample_seeds: IN_SAMPLE_SEEDS,
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        only: None,
        templates: true,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--out" => o.out = PathBuf::from(val()?),
            "--seed" => o.seed = val()?.parse().map_err(|_| "bad --seed")?,
            "--seeds" => o.seeds = val()?.parse().map_err(|_| "bad --seeds")?,
            "--in-sample-seeds" => {
                o.in_sample_seeds = val()?.parse().map_err(|_| "bad --in-sample-seeds")?
            }
            "--threads" => o.threads = val()?.parse().map_err(|_| "bad --threads")?,
            "--strategies" => {
                o.only = Some(val()?.split(',').map(|x| x.trim().to_string()).collect())
            }
            "--no-templates" => o.templates = false,
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}' (with --unseen)")),
        }
    }
    if o.seeds == 0 || o.in_sample_seeds == 0 {
        return Err("--seeds and --in-sample-seeds must be at least 1".into());
    }
    if o.seed <= TUNED_SEEDS {
        return Err(format!(
            "--seed must be above {TUNED_SEEDS}: seeds 1 to {TUNED_SEEDS} were used for tuning"
        ));
    }
    Ok(o)
}

// ------------------------------------------------------------------ the run

/// One row of the report.
struct Row {
    id: String,
    kind: &'static str,
    family: &'static str,
    levered: bool,
}

/// Shape of one world: the crash asset's peak-to-trough return and length in bars, the ^VIX
/// peak.
#[derive(Clone, Copy)]
struct WorldShape {
    crash: Option<(f64, usize)>,
    vix_max: f64,
}

/// One scenario of one set: per row id, one entry per seed that ran.
#[derive(Default)]
struct Cell {
    stats: HashMap<String, Vec<RunStats>>,
    errors: HashMap<String, String>,
    shapes: Vec<WorldShape>,
}

impl Cell {
    fn agg(&self, id: &str) -> Option<Agg> {
        self.stats.get(id).filter(|v| !v.is_empty()).map(|v| agg(v))
    }
}

struct Set {
    key: &'static str,
    title: String,
    scs: Vec<Scenario>,
    cells: Vec<Cell>,
}

fn shape_of(sc: &Scenario, w: &crate::stress::World) -> WorldShape {
    let crash = sc
        .crash
        .and_then(|a| crash_window(w, a))
        .map(|c| (c.ret, c.trough - c.peak));
    WorldShape {
        crash,
        vix_max: w.bars["^VIX"][w.start..]
            .iter()
            .map(|b| b.close)
            .fold(0.0, f64::max),
    }
}

fn run_set(
    scs: &[Scenario],
    seeds: std::ops::Range<u64>,
    defs: &[crate::stress::RowDef],
    tdefs: &[BlendDef],
    need: &[String],
    threads: usize,
    key: &str,
) -> Vec<Cell> {
    let mut cells = Vec::new();
    for sc in scs {
        let mut cell = Cell::default();
        for seed in seeds.clone() {
            let w = generate(sc, seed, need);
            cell.shapes.push(shape_of(sc, &w));
            let (rows, _) = crate::stress::run_world(sc, &w, defs, threads);
            for (id, r) in rows {
                match r {
                    Ok(s) => cell.stats.entry(id).or_default().push(s),
                    Err(e) => {
                        cell.errors.entry(id).or_insert(e);
                    }
                }
            }
            if !tdefs.is_empty() {
                let bw = crate::stress_blends::run_world(sc, &w, tdefs, threads);
                for (d, r) in tdefs.iter().zip(bw.runs) {
                    match r {
                        Ok(r) => cell.stats.entry(d.id.clone()).or_default().push(r.blend),
                        Err(e) => {
                            cell.errors.entry(d.id.clone()).or_insert(e);
                        }
                    }
                }
            }
            eprintln!("stress --unseen: {key} {} seed {seed} done", sc.id);
        }
        cells.push(cell);
    }
    cells
}

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        x => x?,
    };
    let defs = crate::stress::rows(o.only.as_deref());
    let tdefs = if o.templates {
        crate::stress_blends::templates()
    } else {
        Vec::new()
    };
    let mut need: Vec<String> = Vec::new();
    for i in catalog() {
        for s in i.required_symbols.iter().chain(&i.optional_symbols) {
            if !need.contains(s) {
                need.push(s.clone());
            }
        }
    }
    for s in crate::stress_blends::symbols(&tdefs) {
        if !need.contains(&s) {
            need.push(s);
        }
    }
    let mut rows: Vec<Row> = defs
        .iter()
        .map(|d| Row {
            id: d.id.clone(),
            kind: d.kind,
            family: d.family,
            levered: d.levered,
        })
        .collect();
    rows.push(Row {
        id: BLEND.into(),
        kind: "blend",
        family: "blend",
        levered: false,
    });
    rows.extend(tdefs.iter().map(|d| Row {
        id: d.id.clone(),
        kind: "template",
        family: d.shape,
        levered: false,
    }));

    let (is_end, u_end) = (1 + o.in_sample_seeds, o.seed + o.seeds);
    let mut sets = Vec::new();
    for (key, title, scs, range) in [
        (
            "in_sample",
            format!("original shapes, seeds 1 to {}", o.in_sample_seeds),
            crate::stress::scenarios(),
            1..is_end,
        ),
        (
            "fresh_seeds",
            format!("original shapes, seeds {} to {}", o.seed, u_end - 1),
            crate::stress::scenarios(),
            o.seed..u_end,
        ),
        (
            "unseen",
            format!("perturbed shapes, seeds {} to {}", o.seed, u_end - 1),
            scenarios(),
            o.seed..u_end,
        ),
    ] {
        let cells = run_set(&scs, range, &defs, &tdefs, &need, o.threads, key);
        sets.push(Set {
            key,
            title,
            scs,
            cells,
        });
    }
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    write(&o.out.join("unseen.csv"), &csv(&sets, &rows))?;
    write(&o.out.join("unseen.md"), &markdown(&sets, &rows, &o))?;
    eprintln!("wrote {}", o.out.join("unseen.md").display());
    Ok(())
}

// ------------------------------------------------------------------ summaries

fn csv(sets: &[Set], rows: &[Row]) -> String {
    let mut s = String::from(
        "data,set,scenario,paired_with,row,kind,family,leveraged,seeds,ret_median,ret_worst,\
         max_dd_median,max_dd_worst,time_in_market,crash_ret_median,cut_before_trough,\
         exposed_seeds,blowup_seeds,error\n",
    );
    let f = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.4}"));
    for set in sets {
        for (sc, cell) in set.scs.iter().zip(&set.cells) {
            for r in rows {
                let a = cell.agg(&r.id).unwrap_or_default();
                let some = |x: f64| f((a.n > 0).then_some(x));
                let err = cell
                    .errors
                    .get(&r.id)
                    .map_or(String::new(), |e| e.replace([',', '\n'], ";"));
                let _ = writeln!(
                    s,
                    "synthetic,{},{},{},{},{},\"{}\",{},{},{},{},{},{},{},{},{},{},{},{err}",
                    set.key,
                    sc.id,
                    pair_of(sc.id),
                    r.id,
                    r.kind,
                    r.family,
                    r.levered,
                    a.n,
                    some(a.ret),
                    some(a.ret_worst),
                    some(a.dd),
                    some(a.dd_worst),
                    some(a.exposure),
                    f(a.crash_ret),
                    a.cut,
                    a.exposed,
                    a.blowups,
                );
            }
        }
    }
    s
}

/// One row's numbers in one set, across its scenarios.
#[derive(Default, Clone)]
struct Summary {
    runs: usize,
    blowups: usize,
    /// (scenario, blow-ups) where any.
    blew: Vec<(&'static str, usize)>,
    /// Deepest drawdown of any run.
    dd_worst: f64,
    /// Median across scenarios of the per-scenario median drawdown.
    dd_median: f64,
    /// Median across crash scenarios of the median crash-window return.
    crash: Option<f64>,
    /// Crash scenarios where the row protected, and how many there were.
    protected: usize,
    crashes: usize,
    /// Crash scenarios where it did not protect.
    unprotected: Vec<&'static str>,
    /// Per scenario, in set order: median drawdown and median return.
    dd: Vec<Option<f64>>,
    ret: Vec<Option<f64>>,
}

fn crash_base(sc: &Scenario, cell: &Cell) -> Option<f64> {
    cell.agg(&format!("hold {}", sc.crash?))?.crash_ret
}

fn summarise(set: &Set, id: &str) -> Summary {
    let mut s = Summary::default();
    let mut dds = Vec::new();
    let mut crash = Vec::new();
    for (sc, cell) in set.scs.iter().zip(&set.cells) {
        let g = cell.agg(id);
        s.dd.push(g.as_ref().map(|g| g.dd));
        s.ret.push(g.as_ref().map(|g| g.ret));
        let Some(g) = g else { continue };
        s.runs += g.n;
        s.blowups += g.blowups;
        if g.blowups > 0 {
            s.blew.push((sc.id, g.blowups));
        }
        s.dd_worst = s.dd_worst.max(g.dd_worst);
        dds.push(g.dd);
        if let Some(base) = crash_base(sc, cell) {
            s.crashes += 1;
            if let Some(c) = g.crash_ret {
                crash.push(c);
            }
            if protected(&g, base) {
                s.protected += 1;
            } else {
                s.unprotected.push(sc.id);
            }
        }
    }
    s.dd_median = median(&mut dds);
    s.crash = (!crash.is_empty()).then(|| median(&mut crash));
    s
}

/// Unseen median drawdown minus in-sample, per paired shape (in unseen order), when both ran.
fn dd_change(is: &Summary, u: &Summary) -> Vec<Option<f64>> {
    is.dd
        .iter()
        .zip(&u.dd)
        .map(|(a, b)| Some((*b)? - (*a)?))
        .collect()
}

fn blew_list(s: &Summary) -> String {
    s.blew
        .iter()
        .map(|(sc, k)| format!("{sc} {k}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn name(r: &Row) -> String {
    format!("`{}`{}", r.id, if r.levered { " (lev)" } else { "" })
}

fn largest(v: &[Option<f64>], ids: &[&'static str]) -> Option<(f64, &'static str)> {
    v.iter()
        .zip(ids)
        .filter_map(|(x, id)| x.map(|x| (x, *id)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

fn markdown(sets: &[Set], rows: &[Row], o: &Opts) -> String {
    let [is, fs, us] = [&sets[0], &sets[1], &sets[2]];
    let sum: HashMap<&str, [Summary; 3]> = rows
        .iter()
        .map(|r| {
            (
                r.id.as_str(),
                [
                    summarise(is, &r.id),
                    summarise(fs, &r.id),
                    summarise(us, &r.id),
                ],
            )
        })
        .collect();
    let u_ids: Vec<&'static str> = us.scs.iter().map(|s| s.id).collect();
    let n_crash_u = us.scs.iter().filter(|s| s.crash.is_some()).count();
    let n_crash_is = is.scs.iter().filter(|s| s.crash.is_some()).count();
    let bull_u = us.scs.iter().position(|s| s.id == "bumpy_bull");
    let bull_is = is.scs.iter().position(|s| s.id == "steady_bull");
    let mut md = String::new();
    let _ = write!(
        md,
        "# Out-of-sample stress check on SYNTHETIC worlds (`bm-lab stress --unseen`)\n\n\
         **Not market data.** Every price here comes from the same seeded five-factor generator \
         as `stress.md` (`crates/bm-lab/src/stress.rs`). The round-eleven rules S99-S105 had \
         their defaults picked on synthetic seeds 1 to {TUNED_SEEDS}, and every rule has been \
         read against the six original shapes on seeds 1 to 10 for several rounds, so \
         `stress.md` flatters them. This report reruns the same rows on worlds nobody has \
         looked at: **fresh seeds** ({fs_t}) and **unseen shapes** ({us_t}), next to the \
         **in-sample** runs ({is_t}). The perturbations below were fixed before the first run \
         and not changed after it. Default parameters, 2 bps slippage, trading from 126 bars \
         before each scenario starts. A **blow-up** is a run with a drawdown of {bd:.0}% or \
         more; a row **protected** in a crash when its median loss from the crash asset's peak \
         to its trough was under half the crash asset's own. The fresh and unseen sets have \
         {n} seeds per scenario against {m} in-sample, so their worst-of-run numbers get twice \
         the draws: compare blow-up counts as rates and lean on the medians.\n\n",
        fs_t = fs.title,
        us_t = us.title,
        is_t = is.title,
        bd = 100.0 * BLOWUP_DD,
        n = o.seeds,
        m = o.in_sample_seeds,
    );

    // ---- conclusions
    md.push_str("## Conclusions\n\n");
    let refs: Vec<String> = ["hold SPY", "hold QQQ", "hold UPRO", "hold TQQQ", BLEND]
        .iter()
        .filter_map(|id| {
            let s = sum.get(id)?;
            let cells: Vec<String> = PAIRS
                .iter()
                .filter_map(|(u, o)| {
                    let a = s[0].dd[is.scs.iter().position(|x| x.id == *o)?]?;
                    let b = s[2].dd[us.scs.iter().position(|x| x.id == *u)?]?;
                    Some(format!("{} then {}", pct(-a), pct(-b)))
                })
                .collect();
            Some(format!(
                "`{id}` {} (blow-ups {} / {} / {})",
                cells.join(", "),
                s[0].blowups,
                s[1].blowups,
                s[2].blowups
            ))
        })
        .collect();
    let _ = writeln!(
        md,
        "**The unseen shapes are harsher on buy and hold** (median max drawdown, in-sample \
         original then unseen shape, in the order {}; blow-ups in-sample / fresh / unseen): {}.\n",
        PAIRS
            .iter()
            .map(|(u, o)| format!("{o} / {u}"))
            .collect::<Vec<_>>()
            .join(", "),
        refs.join("; ")
    );
    let by_id = |id: &str| rows.iter().find(|r| r.id == id);
    // S99-S105.
    let r11: Vec<(&str, &Row, &[Summary; 3])> = ROUND11
        .iter()
        .filter_map(|(n, id)| Some((*n, by_id(id)?, sum.get(id)?)))
        .collect();
    if !r11.is_empty() {
        let tot = |k: usize| -> (usize, usize) {
            r11.iter()
                .fold((0, 0), |a, x| (a.0 + x.2[k].blowups, a.1 + x.2[k].runs))
        };
        let (b0, n0) = tot(0);
        let (b1, n1) = tot(1);
        let (b2, n2) = tot(2);
        let worst = |k: usize| {
            r11.iter()
                .map(|x| (x.2[k].dd_worst, x.1.id.as_str()))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, ""))
        };
        let (w0, w1, w2) = (worst(0), worst(1), worst(2));
        let mut ch: Vec<f64> = r11
            .iter()
            .flat_map(|x| dd_change(&x.2[0], &x.2[2]).into_iter().flatten())
            .collect();
        let top = r11
            .iter()
            .filter_map(|x| {
                largest(&dd_change(&x.2[0], &x.2[2]), &u_ids)
                    .map(|(d, sc)| (d, sc, x.1.id.as_str()))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let mut mc: Vec<f64> = r11
            .iter()
            .map(|x| x.2[2].dd_median - x.2[0].dd_median)
            .collect();
        let _ = writeln!(
            md,
            "**S99-S105** (the crash-aware rules tuned on seeds 1 to {TUNED_SEEDS}):\n\n\
             - Blow-ups: {b0} of {n0} runs in-sample, {b1} of {n1} on fresh seeds, {b2} of {n2} \
             on the unseen shapes. Deepest drawdown of any run: {} (`{}`) in-sample, {} (`{}`) \
             on fresh seeds, {} (`{}`) unseen.\n\
             - Median drawdown, unseen shape minus its in-sample original (points, positive = \
             deeper): {} at the median of the {} rule x shape pairs, {} at the largest ({}); \
             each rule's median across the six shapes moved by a median of {}.",
            pct(-w0.0),
            w0.1,
            pct(-w1.0),
            w1.1,
            pct(-w2.0),
            w2.1,
            signed(median(&mut ch.clone())),
            ch.len(),
            top.map_or("-".into(), |t| signed(t.0)),
            top.map_or("-".into(), |t| format!("`{}` in {}", t.2, t.1)),
            signed(median(&mut mc)),
        );
        ch.clear();
        md.push_str(
            "\n| rule | blow-ups in-sample / fresh / unseen | deepest drawdown in-sample / fresh \
             / unseen | median drawdown in-sample / unseen | crash-window loss in-sample / unseen \
             | protected in-sample / unseen | worst unseen shape (median drawdown) | bull return \
             in-sample / unseen |\n|---|---|---|---|---|---|---|---|\n",
        );
        for (n, r, s) in &r11 {
            let wu = largest(&s[2].dd, &u_ids);
            let bull =
                |k: usize, b: Option<usize>| b.and_then(|b| s[k].ret[b]).map_or("-".into(), pct);
            let _ = writeln!(
                md,
                "| {n} {} | {}/{} / {}/{} / {}/{} | {} / {} / {} | {} / {} | {} / {} | {}/{} / \
                 {}/{} | {} | {} / {} |",
                name(r),
                s[0].blowups,
                s[0].runs,
                s[1].blowups,
                s[1].runs,
                s[2].blowups,
                s[2].runs,
                pct(-s[0].dd_worst),
                pct(-s[1].dd_worst),
                pct(-s[2].dd_worst),
                pct(-s[0].dd_median),
                pct(-s[2].dd_median),
                s[0].crash.map_or("-".into(), pct),
                s[2].crash.map_or("-".into(), pct),
                s[0].protected,
                s[0].crashes,
                s[2].protected,
                s[2].crashes,
                wu.map_or("-".into(), |(d, id)| format!("{id} {}", pct(-d))),
                bull(0, bull_is),
                bull(2, bull_u),
            );
        }
        let _ = writeln!(
            md,
            "\n- Reading: {b2} blow-ups in {n2} unseen runs ({:.1}%) and {b1} in {n1} on fresh \
             seeds, against {b0} in {n0} in-sample. Out of sample here means new seeds and new \
             shapes from the same generator (normal days, no gaps, a modelled VIX), the \
             assumptions these rules were built against: it rules out tuning to particular \
             paths or shapes, not tuning to the model.",
            100.0 * b2 as f64 / n2.max(1) as f64
        );
        let blew: Vec<String> = r11
            .iter()
            .filter(|x| x.2[1].blowups + x.2[2].blowups > 0)
            .map(|(n, r, s)| {
                let mut w = Vec::new();
                if s[1].blowups > 0 {
                    w.push(format!("fresh seeds: {}", blew_list(&s[1])));
                }
                if s[2].blowups > 0 {
                    w.push(format!("unseen: {}", blew_list(&s[2])));
                }
                format!("{n} {} ({})", name(r), w.join("; "))
            })
            .collect();
        let lost: Vec<String> = r11
            .iter()
            .filter(|x| !x.2[2].unprotected.is_empty())
            .map(|(n, r, s)| format!("{n} {} ({})", name(r), s[2].unprotected.join(", ")))
            .collect();
        let _ = writeln!(
            md,
            "- Blew up out of sample: {}.\n- Did not protect in an unseen crash shape: {}.\n",
            or_none(&blew),
            or_none(&lost)
        );
    }

    // Robust rows and rows that fell apart.
    let robust = |kind: &str| -> Vec<String> {
        rows.iter()
            .filter(|r| r.kind == kind)
            .filter_map(|r| {
                let s = sum.get(r.id.as_str())?;
                let ok = s.iter().all(|x| x.runs > 0 && x.blowups == 0)
                    && s[2].protected == n_crash_u
                    && s[0].protected == n_crash_is
                    && dd_change(&s[0], &s[2])
                        .iter()
                        .flatten()
                        .all(|d| *d <= WORSE_DD);
                ok.then(|| {
                    format!(
                        "{} (deepest unseen drawdown {}, bumpy bull {})",
                        name(r),
                        pct(-s[2].dd_worst),
                        bull_u.and_then(|b| s[2].ret[b]).map_or("-".into(), pct)
                    )
                })
            })
            .collect()
    };
    let rs = robust("strategy");
    let rt = robust("template");
    let _ = writeln!(
        md,
        "**Robust across shapes** (no blow-up in any run of the three sets, protected in all {} \
         crash shapes in-sample and all {} unseen, and no unseen shape with a median drawdown \
         more than {:.0} points deeper than its in-sample original):\n\n\
         - Strategies ({} of {}): {}.\n- Templates ({} of {}): {}.\n",
        n_crash_is,
        n_crash_u,
        100.0 * WORSE_DD,
        rs.len(),
        rows.iter().filter(|r| r.kind == "strategy").count(),
        or_none(&rs),
        rt.len(),
        rows.iter().filter(|r| r.kind == "template").count(),
        or_none(&rt),
    );

    md.push_str("**Where it falls apart**\n\n");
    let new_blow: Vec<String> = rows
        .iter()
        .filter(|r| r.kind != "reference")
        .filter_map(|r| {
            let s = sum.get(r.id.as_str())?;
            (s[0].runs > 0 && s[0].blowups == 0 && s[1].blowups + s[2].blowups > 0).then(|| {
                let mut w = Vec::new();
                if s[1].blowups > 0 {
                    w.push(format!("fresh: {}", blew_list(&s[1])));
                }
                if s[2].blowups > 0 {
                    w.push(format!("unseen: {}", blew_list(&s[2])));
                }
                format!("{} ({})", name(r), w.join("; "))
            })
        })
        .collect();
    let lost: Vec<String> = rows
        .iter()
        .filter(|r| r.kind != "reference")
        .filter_map(|r| {
            let s = sum.get(r.id.as_str())?;
            (s[0].protected == n_crash_is && !s[2].unprotected.is_empty()).then(|| {
                let cells: Vec<String> = s[2]
                    .unprotected
                    .iter()
                    .map(|id| {
                        let k = u_ids.iter().position(|x| x == id).unwrap_or(0);
                        let c = us.cells[k].agg(&r.id).and_then(|g| g.crash_ret);
                        let base = crash_base(&us.scs[k], &us.cells[k]);
                        format!(
                            "{id} {} vs {}",
                            c.map_or("-".into(), pct),
                            base.map_or("-".into(), pct)
                        )
                    })
                    .collect();
                format!("{} ({})", name(r), cells.join(", "))
            })
        })
        .collect();
    let mut worse: Vec<(f64, &'static str, &Row)> = rows
        .iter()
        .filter(|r| r.kind != "reference")
        .filter_map(|r| {
            let s = sum.get(r.id.as_str())?;
            let (d, id) = largest(&dd_change(&s[0], &s[2]), &u_ids)?;
            (d > WORSE_DD).then_some((d, id, r))
        })
        .collect();
    worse.sort_by(|a, b| b.0.total_cmp(&a.0));
    let worse_n = worse.len();
    let worse_s: Vec<String> = worse
        .iter()
        .take(15)
        .map(|(d, id, r)| format!("{} ({id} {})", name(r), signed(*d)))
        .collect();
    let _ = writeln!(
        md,
        "- No blow-up in-sample, blow-ups out of sample (set: scenario and seeds): {}.\n\
         - Protected in all {} in-sample crash shapes, not in an unseen one (unseen shape: \
         median crash-window return vs the crash asset's): {}.\n\
         - Median drawdown more than {:.0} points deeper in an unseen shape than in its \
         in-sample original ({} rows; the {} largest, by points): {}.\n",
        or_none(&new_blow),
        n_crash_is,
        or_none(&lost),
        100.0 * WORSE_DD,
        worse_n,
        worse_n.min(15),
        or_none(&worse_s),
    );
    // Templates in one table.
    let trows: Vec<&Row> = rows.iter().filter(|r| r.kind == "template").collect();
    if !trows.is_empty() {
        md.push_str(
            "**Allocator templates** (the app's list, `bm_blend::templates`; median drawdown \
             per unseen shape, `!` = a blow-up in some seed; protected = crash shapes where the \
             median crash-window loss was under half the crash asset's; largest change = the \
             unseen shape whose median drawdown grew most against its original, in points)\n\n\
             | template | shape | blow-ups in-sample / fresh / unseen | deepest drawdown \
             in-sample / unseen | protected in-sample / unseen | largest change |",
        );
        for id in &u_ids {
            let _ = write!(md, " {id} |");
        }
        md.push_str("\n|---|---|---|---|---|---|");
        for _ in &u_ids {
            md.push_str("---|");
        }
        md.push('\n');
        for r in &trows {
            let Some(s) = sum.get(r.id.as_str()) else {
                continue;
            };
            let _ = write!(
                md,
                "| `{}` | {} | {}/{} / {}/{} / {}/{} | {} / {} | {}/{} / {}/{} | {} |",
                r.id,
                r.family,
                s[0].blowups,
                s[0].runs,
                s[1].blowups,
                s[1].runs,
                s[2].blowups,
                s[2].runs,
                pct(-s[0].dd_worst),
                pct(-s[2].dd_worst),
                s[0].protected,
                s[0].crashes,
                s[2].protected,
                s[2].crashes,
                largest(&dd_change(&s[0], &s[2]), &u_ids)
                    .map_or("-".into(), |(d, id)| format!("{id} {}", signed(d))),
            );
            for cell in &us.cells {
                match cell.agg(&r.id) {
                    Some(g) => {
                        let _ = write!(
                            md,
                            " {}{} |",
                            pct(-g.dd),
                            if g.blowups > 0 { " !" } else { "" }
                        );
                    }
                    None => md.push_str(" error |"),
                }
            }
            md.push('\n');
        }
        md.push('\n');
    }

    // ---- perturbations
    md.push_str(
        "## Perturbed shapes (fixed before the first run)\n\n\
         Each varies one original scenario of `stress.md` and keeps its starting yields and \
         the rest of its phases. Medians across seeds; `bars` is the crash asset's peak to \
         trough.\n\n\
         | unseen shape | varies | what changed | crash asset peak to trough (bars), unseen vs \
         in-sample | SPY | QQQ | TLT | TQQQ | VIX peak |\n|---|---|---|---|---|---|---|---|---|\n",
    );
    for (k, sc) in us.scs.iter().enumerate() {
        let cell = &us.cells[k];
        let orig = is.scs.iter().position(|s| s.id == pair_of(sc.id));
        let crash = |c: &Cell| -> String {
            let mut r: Vec<f64> = c
                .shapes
                .iter()
                .filter_map(|s| s.crash.map(|x| x.0))
                .collect();
            let mut b: Vec<f64> = c
                .shapes
                .iter()
                .filter_map(|s| s.crash.map(|x| x.1 as f64))
                .collect();
            if r.is_empty() {
                "-".into()
            } else {
                format!("{} ({:.0})", pct(median(&mut r)), median(&mut b))
            }
        };
        let h = |c: &Cell, s: &str| {
            c.agg(&format!("hold {s}"))
                .map_or("-".into(), |g| pct(g.ret))
        };
        let mut vix: Vec<f64> = cell.shapes.iter().map(|s| s.vix_max).collect();
        let _ = writeln!(
            md,
            "| `{}` | `{}` | {} | {} vs {} | {} | {} | {} | {} | {:.0} |",
            sc.id,
            pair_of(sc.id),
            sc.about,
            crash(cell),
            orig.map_or("-".into(), |i| crash(&is.cells[i])),
            h(cell, "SPY"),
            h(cell, "QQQ"),
            h(cell, "TLT"),
            h(cell, "TQQQ"),
            median(&mut vix),
        );
    }

    // ---- matrix
    md.push_str(
        "\n## Every row: median max drawdown, in-sample original then unseen shape\n\n\
         `!` = a blow-up in some seed of that unseen shape. Blow-ups are counted over all runs \
         of a set.\n\n| row | family | blow-ups in-sample / fresh / unseen |",
    );
    for (u, o) in PAIRS {
        let _ = write!(md, " {o} then {u} |");
    }
    md.push_str("\n|---|---|---|");
    for _ in PAIRS {
        md.push_str("---|");
    }
    md.push('\n');
    for r in rows {
        let Some(s) = sum.get(r.id.as_str()) else {
            continue;
        };
        let _ = write!(
            md,
            "| {} | {} | {} / {} / {} |",
            name(r),
            r.family,
            s[0].blowups,
            s[1].blowups,
            s[2].blowups
        );
        for (u, o) in PAIRS {
            let ui = us.scs.iter().position(|x| x.id == u);
            let oi = is.scs.iter().position(|x| x.id == o);
            let a = oi.and_then(|i| s[0].dd[i]);
            let b = ui.and_then(|i| s[2].dd[i]);
            let bang = ui
                .and_then(|i| us.cells[i].agg(&r.id))
                .is_some_and(|g| g.blowups > 0);
            let _ = write!(
                md,
                " {} then {}{} |",
                a.map_or("-".into(), |x| pct(-x)),
                b.map_or("-".into(), |x| pct(-x)),
                if bang { " !" } else { "" }
            );
        }
        md.push('\n');
    }

    let errs: Vec<String> = sets
        .iter()
        .flat_map(|set| {
            set.scs.iter().zip(&set.cells).flat_map(move |(sc, c)| {
                c.errors
                    .iter()
                    .map(move |(k, e)| format!("{} {} {k}: {e}", set.key, sc.id))
            })
        })
        .collect();
    if !errs.is_empty() {
        let mut errs = errs;
        errs.sort();
        md.push_str("\nErrors:\n\n");
        for e in errs {
            let _ = writeln!(md, "- {e}");
        }
    }
    let _ = writeln!(
        md,
        "\n## Method\n\n\
         - Same generator, rows, engine and scoring as `stress.md`; only the seeds and the \
         phase tables differ (`crates/bm-lab/src/stress_unseen.rs`). The in-sample set \
         regenerates the published worlds, so its numbers match `stress.csv` and \
         `stress_blends.csv`.\n\
         - Medians are across seeds; \"median drawdown across shapes\" is the median of the \
         six per-shape medians; \"crash-window loss\" is the median over the crash shapes of \
         the median return from the crash asset's peak to its trough.\n\
         - Every limit of `stress.md` holds: normal returns inside a phase, no gaps, a VIX \
         modelled from the synthetic SPY's own vol, hand-made shapes. Passing here means a rule \
         is not tuned to ten particular paths or six particular shapes; it says nothing about \
         real markets.\n\
         - Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress --unseen` (under a \
         minute)."
    );
    md
}

fn signed(x: f64) -> String {
    if x.is_finite() {
        format!("{:+.0}", (100.0 * x).round() + 0.0)
    } else {
        "-".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stress::World;

    fn sc(v: Vec<Scenario>, id: &str) -> Scenario {
        v.into_iter().find(|s| s.id == id).unwrap()
    }

    fn closes(w: &World, s: &str) -> Vec<f64> {
        w.bars[s].iter().map(|b| b.close).collect()
    }

    fn max_dd(c: &[f64]) -> f64 {
        let mut peak = f64::MIN;
        c.iter().fold(0.0, |dd: f64, &x| {
            peak = peak.max(x);
            dd.max(1.0 - x / peak)
        })
    }

    #[test]
    fn unseen_worlds_are_deterministic_and_seed_dependent() {
        for s in scenarios() {
            let (a, b) = (
                generate(&s, UNSEEN_SEED, &[]),
                generate(&s, UNSEEN_SEED, &[]),
            );
            let c = generate(&s, UNSEEN_SEED + 1, &[]);
            assert_eq!(a.t, b.t, "{}", s.id);
            for (sym, bars) in &a.bars {
                assert_eq!(bars, &b.bars[sym], "{} {sym}", s.id);
                for x in bars {
                    assert!(x.close.is_finite() && x.close > 0.0, "{} {sym}", s.id);
                }
            }
            assert_ne!(a.bars["SPY"], c.bars["SPY"], "{}", s.id);
        }
    }

    #[test]
    fn unseen_set_is_distinct_from_the_in_sample_one() {
        let orig = crate::stress::scenarios();
        let new = scenarios();
        assert_eq!(new.len(), orig.len());
        assert_eq!(PAIRS.len(), orig.len());
        for (u, o) in PAIRS {
            assert!(new.iter().any(|s| s.id == u), "{u}");
            assert!(orig.iter().any(|s| s.id == o), "{o}");
            assert!(orig.iter().all(|s| s.id != u), "{u} reuses an original id");
            assert_eq!(pair_of(u), o);
            assert_eq!(pair_of(o), u);
        }
        // Fresh seeds start above every seed used for tuning or the published report, and the
        // default options keep them there.
        let o = parse(&[]).unwrap();
        assert!(o.seed > TUNED_SEEDS && UNSEEN_SEED > TUNED_SEEDS);
        assert_eq!((o.seed, o.seeds, o.in_sample_seeds), (1001, 20, 10));
        assert!(parse(&["--seed".into(), "5".into()]).is_err());
        // An original shape on a fresh seed is a different world from every tuning seed.
        let s = sc(orig, "slow_crash_2008");
        let fresh = closes(&generate(&s, UNSEEN_SEED, &[]), "SPY");
        for k in 1..=TUNED_SEEDS {
            assert_ne!(fresh, closes(&generate(&s, k, &[]), "SPY"), "seed {k}");
        }
    }

    #[test]
    fn perturbations_are_applied() {
        let orig = crate::stress::scenarios();
        let new = scenarios();
        let both = |u: &str| {
            (
                sc(crate::stress::scenarios(), pair_of(u)),
                sc(scenarios(), u),
            )
        };
        // Same total length where the shape only moves the timing.
        for (u, o) in PAIRS {
            let (a, b) = (sc(scenarios(), u), sc(crate::stress::scenarios(), o));
            let len = |s: &Scenario| s.phases.iter().map(|p| p.days).sum::<usize>();
            if u != "fast_crash_2008" {
                assert!(
                    len(&a).abs_diff(len(&b)) <= 4,
                    "{u}: {} vs {}",
                    len(&a),
                    len(&b)
                );
            }
        }
        assert_eq!((orig.len(), new.len()), (6, 6));
        for seed in UNSEEN_SEED..UNSEEN_SEED + 5 {
            // The faster 2008 reaches its trough in about half the bars (under 70%: SPY's own
            // noise can move a flat bottom a little), about as deep.
            let (o, u) = both("fast_crash_2008");
            let (wo, wu) = (generate(&o, seed, &[]), generate(&u, seed, &[]));
            let (co, cu) = (
                crash_window(&wo, "SPY").unwrap(),
                crash_window(&wu, "SPY").unwrap(),
            );
            // Bars from the scenario's first bar to the trough (the peak can fall in the lead-in).
            let s0 = crate::stress::WARMUP;
            let (lo, lu) = (co.trough - s0, cu.trough - s0);
            assert!(lu * 10 < lo * 7, "seed {seed}: fast {lu} bars vs {lo}");
            assert!((cu.ret - co.ret).abs() < 0.1, "{} vs {}", cu.ret, co.ret);

            // The slower V is deeper and takes longer to its trough.
            let (o, u) = both("slow_deep_v");
            let (wo, wu) = (generate(&o, seed, &[]), generate(&u, seed, &[]));
            // SPY over the crash phase itself (its market move is fixed; its own noise is small).
            let fall = |w: &World| {
                let p = w.phases.iter().find(|p| p.0 == "crash").unwrap();
                let c = closes(w, "SPY");
                (c[p.2] / c[p.1 - 1] - 1.0, p.2 + 1 - p.1)
            };
            let ((fo, no), (fu, nu)) = (fall(&wo), fall(&wu));
            assert!(fu < fo - 0.08, "{fu} vs {fo}");
            assert!(nu > 2 * no);

            // The sharper rates shock moves the 10-year yield more in the first 30 bars and
            // ends higher.
            let (o, u) = both("rates_shock_2022");
            let (wo, wu) = (generate(&o, seed, &[]), generate(&u, seed, &[]));
            let rise = |w: &World| {
                let t = closes(w, "^TNX");
                (t[s0 + 29] - t[s0 - 1], t[t.len() - 1])
            };
            let ((ro, eo), (ru, eu)) = (rise(&wo), rise(&wu));
            assert!(ru > 1.8 && ru > 3.0 * ro, "{ru} vs {ro}");
            assert!(eu > eo + 0.5);
            let tlt = |w: &World| max_dd(&closes(w, "TLT")[s0..]);
            assert!(tlt(&wu) > tlt(&wo), "TLT drawdown");

            // The volatile chop is more volatile, and still ends near where it started.
            let (o, u) = both("volatile_chop");
            let vol = |w: &World| {
                let c = &closes(w, "SPY")[s0..];
                let r: Vec<f64> = c.windows(2).map(|x| (x[1] / x[0]).ln()).collect();
                let m = r.iter().sum::<f64>() / r.len() as f64;
                (r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / r.len() as f64).sqrt()
            };
            let (wo, wu) = (generate(&o, seed, &[]), generate(&u, seed, &[]));
            assert!(vol(&wu) > 1.3 * vol(&wo));
            let spy = closes(&wu, "SPY");
            assert!((spy[spy.len() - 1] / spy[s0 - 1] - 1.0).abs() < 0.2);

            // The tech crash spreads: SPY falls further than in the original, over 25% in the
            // contagion phase alone.
            let (o, u) = both("tech_contagion");
            let dd = |s: &Scenario| max_dd(&closes(&generate(s, seed, &[]), "SPY")[s0..]);
            assert!(dd(&u) > dd(&o) + 0.05, "{} vs {}", dd(&u), dd(&o));
            let w = generate(&u, seed, &[]);
            let p = w.phases.iter().find(|p| p.0 == "contagion").unwrap();
            let spy = closes(&w, "SPY");
            assert!(
                spy[p.2] / spy[p.1 - 1] < 0.75,
                "SPY over the contagion phase"
            );

            // The bumpy bull has a real correction and ends about where the steady one does.
            let (o, u) = both("bumpy_bull");
            let (wo, wu) = (generate(&o, seed, &[]), generate(&u, seed, &[]));
            let (so, su) = (closes(&wo, "SPY"), closes(&wu, "SPY"));
            assert!(max_dd(&su[s0..]) > 0.12 && max_dd(&su[s0..]) > max_dd(&so[s0..]));
            let end = |c: &[f64]| c[c.len() - 1] / c[s0 - 1];
            assert!((end(&su) / end(&so) - 1.0).abs() < 0.15);
        }
    }
}
