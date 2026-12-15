//! `bm-lab stress`, blends: allocating blends through the same synthetic crash worlds as the
//! single strategies (see [`crate::stress`]; generated prices, not market data).
//!
//! Three sets, all run with `bm_blend::alloc::run` (the app's allocating-blend backtest):
//!
//! * the app's allocator templates, from `bm_blend::templates` (the same list `bm-app` serves);
//! * the zoo's exported blends (`docs/lab/zoo/blends/*.json`): each published zoo construction
//!   and fold-blend proof recipe as an always-on allocating blend of its last-year picks;
//! * the study's family-balanced method, which has no daily export: its typical members, the top
//!   two no-put rows by CAGR in each family of the zoo leaderboard, equal money per family,
//!   uncapped and capped (two rows per symbol, 25% per underlying, 40% per sector).
//!
//! Each blend's members are its sleeves, run alone on the same world by the same engine call.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::BacktestRequest;
use bm_blend::alloc::RegimeSpec;
use bm_blend::{Blend, Cadence, Caps, SleeveSpec, WeightMode, Weighting};

use crate::stress::{
    agg, analyse, median, on_calendar, or_none, pct, protected, Agg, Crash, RunStats, Scenario,
    World, BLOWUP_DD,
};

/// Shapes, for grouping the conclusions.
pub const LEVERED_SWITCH: &str = "regime switch, leveraged risk-on";
pub const CALLS_SWITCH: &str = "regime switch, calls";
pub const FAMILY_SWITCH: &str = "regime switch, family-balanced";
pub const DIVERSIFIED_OFF: &str = "regime switch, diversified risk-off";
pub const CORE_SATELLITE: &str = "core and satellite";
pub const ZOO_ALWAYS_ON: &str = "always on, zoo picks";
pub const FAMILY_ALWAYS_ON: &str = "always on, family-balanced picks";
pub const SURVIVOR_POOL: &str = "always on, survivor pool";
pub const POOL_PLUS_SPY: &str = "always on, survivor pool plus SPY";
/// Round 23: SPY shares timed by the survivors' breadth (the survivors only signal).
pub const POOL_TIMED_INDEX: &str = "index timed by survivor breadth";
const SHAPES: [&str; 10] = [
    LEVERED_SWITCH,
    CALLS_SWITCH,
    FAMILY_SWITCH,
    DIVERSIFIED_OFF,
    CORE_SATELLITE,
    ZOO_ALWAYS_ON,
    FAMILY_ALWAYS_ON,
    SURVIVOR_POOL,
    POOL_PLUS_SPY,
    POOL_TIMED_INDEX,
];

/// One blend of the report.
#[derive(Debug, Clone)]
pub struct BlendDef {
    pub id: String,
    /// `template`, `zoo` or `study`.
    pub source: &'static str,
    pub shape: &'static str,
    pub blend: Blend,
}

fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    s.trim_matches('-').to_string()
}

fn def(source: &'static str, shape: &'static str, spec: &RegimeSpec) -> Result<BlendDef, String> {
    let mut blend = spec.blend()?;
    blend.id = slug(&spec.name);
    Ok(BlendDef {
        id: blend.id.clone(),
        source,
        shape,
        blend,
    })
}

fn monthly(mode: WeightMode) -> Weighting {
    Weighting {
        mode,
        lookback: 63,
        rebalance: Cadence::Monthly,
        ..Default::default()
    }
}

/// Each app template's shape, by name. A template missing here is labelled [`UNMAPPED`] (a test
/// fails on it) and still runs.
const TEMPLATE_SHAPES: [(&str, &str); 26] = [
    ("Levered trend rider", LEVERED_SWITCH),
    ("Call overwriter", CALLS_SWITCH),
    ("Momentum basket", LEVERED_SWITCH),
    ("Risk-balanced momentum", LEVERED_SWITCH),
    ("Three-state market regime", LEVERED_SWITCH),
    ("Credit-confirmed trend", LEVERED_SWITCH),
    ("Family-balanced aggressive", FAMILY_SWITCH),
    ("Capped family-balanced", FAMILY_SWITCH),
    ("Core and satellite (60/40)", CORE_SATELLITE),
    ("Aggressive with diversified risk-off", DIVERSIFIED_OFF),
    ("Guarded aggressive", DIVERSIFIED_OFF),
    ("Guarded core and satellite (60/40)", CORE_SATELLITE),
    ("Crash-aware leverage", DIVERSIFIED_OFF),
    ("Crash-aware core and satellite (60/40)", CORE_SATELLITE),
    ("Crash-aware capped", DIVERSIFIED_OFF),
    (
        "Generated survivors core and satellite (60/40)",
        CORE_SATELLITE,
    ),
    ("Slow levered trend rider", LEVERED_SWITCH),
    ("Slow family-balanced aggressive", FAMILY_SWITCH),
    (
        "Slow generated survivors core and satellite",
        CORE_SATELLITE,
    ),
    ("Survivor pool (top 30, equal weight)", SURVIVOR_POOL),
    ("Survivor pool with SPY core (40/60)", POOL_PLUS_SPY),
    (
        "Survivor pool, idle cash in SPY trend (top 30)",
        POOL_PLUS_SPY,
    ),
    ("Levered survivor pool (braked)", SURVIVOR_POOL),
    (
        "Survivor pool with covered-call core (40/60)",
        POOL_PLUS_SPY,
    ),
    (
        "Survivor pool, concentrated (top 30, cap 2x)",
        SURVIVOR_POOL,
    ),
    ("Survivor breadth-timed SPY (top 30)", POOL_TIMED_INDEX),
];
/// Shape of a template [`TEMPLATE_SHAPES`] does not name.
pub const UNMAPPED: &str = "unmapped template";

fn template_shape(name: &str) -> &'static str {
    TEMPLATE_SHAPES
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(UNMAPPED, |(_, s)| s)
}

/// The app's allocator templates (`bm_blend::templates`, the list `bm-app` serves), in its
/// order, each with its shape and its name's slug as id.
pub fn templates() -> Vec<BlendDef> {
    bm_blend::templates::allocator_specs()
        .iter()
        .filter_map(
            |spec| match def("template", template_shape(&spec.name), spec) {
                Ok(d) => Some(d),
                Err(e) => {
                    eprintln!("stress: template {} skipped: {e}", spec.name);
                    None
                }
            },
        )
        .collect()
}

/// Equal money per family, split evenly inside it, to 0.01% (`round`, as the app's template
/// does, or rounded down so the shares never sum past 100%).
fn family_weights(sleeves: &mut [SleeveSpec], round: fn(f64) -> f64) {
    let ids: Vec<String> = sleeves.iter().map(|x| x.strategy.clone()).collect();
    let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
    for (x, w) in sleeves.iter_mut().zip(bm_blend::family_shares(&ids)) {
        x.weight = round(w * 10_000.0) / 10_000.0;
    }
}

/// The zoo's exported blends (`<dir>/*.json`): allocating, no puts. Unreadable files are noted.
pub fn zoo_blends(dir: &Path) -> (Vec<BlendDef>, Vec<String>) {
    let mut notes = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else {
        notes.push(format!("no zoo blends: {} not found", dir.display()));
        return (Vec::new(), notes);
    };
    let mut files: Vec<_> = rd
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let parsed = std::fs::read_to_string(&f)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Blend>(&t).map_err(|e| e.to_string()))
            .and_then(|mut b| b.validate().map(|_| b));
        match parsed {
            Ok(b) if b.is_allocator() && !b.uses_puts() => {
                let mut b = b;
                if b.id.is_empty() {
                    b.id = f
                        .file_stem()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                }
                out.push(BlendDef {
                    id: b.id.clone(),
                    source: "zoo",
                    shape: ZOO_ALWAYS_ON,
                    blend: b,
                });
            }
            Ok(_) => notes.push(format!(
                "{} skipped: not an allocating blend, or holds puts",
                f.display()
            )),
            Err(e) => notes.push(format!("{} skipped: {e}", f.display())),
        }
    }
    (out, notes)
}

/// One leaderboard row: strategy, symbols, CAGR.
type Row = (String, Vec<String>, f64);

/// The study's family-balanced method as typical members: the top two no-put, app-runnable,
/// calendar-aligned, not high-beta rows by CAGR in each family of the zoo leaderboard, equal
/// money per family, always on, rebalanced monthly; and the same capped (at most two rows per
/// symbol set, 25% per underlying, 40% per sector). Inside a family the weighting's default
/// momentum tilt ([`STUDY_TILT`], 63-day trailing return) applies, as it has since these sets
/// were first published; the app's family-balanced templates and the study's holdout split a
/// family evenly (tilt 0). [`study_sets_tilt0`] gives the same sets at tilt 0.
pub fn study_sets(leaderboard: &Path) -> (Vec<BlendDef>, Vec<String>) {
    study_sets_at(leaderboard, STUDY_TILT, "")
}

/// The tilt inside a family of the stress report's family-balanced sets (the weighting
/// default).
pub const STUDY_TILT: f64 = 2.0;
/// Id suffix of the tilt-0 copies.
pub const TILT0: &str = "-tilt-0";

/// [`study_sets`] with tilt 0 inside each family (as the app's templates), ids suffixed
/// [`TILT0`]: a sensitivity check, kept out of the blend tables and CSV.
pub fn study_sets_tilt0(leaderboard: &Path) -> Vec<BlendDef> {
    study_sets_at(leaderboard, 0.0, TILT0).0
}

fn study_sets_at(leaderboard: &Path, tilt: f64, suffix: &str) -> (Vec<BlendDef>, Vec<String>) {
    let Ok(text) = std::fs::read_to_string(leaderboard) else {
        return (
            Vec::new(),
            vec![format!(
                "no family-balanced sets: {} not found",
                leaderboard.display()
            )],
        );
    };
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap_or_default().split(',').collect();
    let col = |name: &str| head.iter().position(|h| *h == name);
    let (Some(st), Some(sy), Some(pu), Some(ar), Some(ca), Some(hb), Some(cg)) = (
        col("strategy"),
        col("symbols"),
        col("puts"),
        col("app_runnable"),
        col("calendar_aligned"),
        col("high_beta"),
        col("cagr"),
    ) else {
        return (
            Vec::new(),
            vec!["leaderboard has unexpected columns".into()],
        );
    };
    let mut rows: Vec<Row> = lines
        .map(|l| l.split(',').collect::<Vec<&str>>())
        .filter(|c| c.len() == head.len())
        .filter(|c| c[pu] == "false" && c[ar] == "true" && c[ca] == "true" && c[hb] == "false")
        .filter_map(|c| {
            let cagr: f64 = c[cg].parse().ok()?;
            let syms = c[sy].split('+').map(str::to_string).collect();
            Some((c[st].to_string(), syms, cagr))
        })
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2));
    let pick = |per_symbol: usize| -> Vec<SleeveSpec> {
        let mut out: Vec<SleeveSpec> = Vec::new();
        let mut per_fam: HashMap<&str, usize> = HashMap::new();
        let mut per_sym: HashMap<String, usize> = HashMap::new();
        for (strategy, syms, _) in &rows {
            let fam = bm_blend::family(strategy);
            if fam == "other" || fam == "puts" || per_fam.get(fam).copied().unwrap_or(0) >= 2 {
                continue;
            }
            let key = syms.join("+");
            if per_sym.get(&key).copied().unwrap_or(0) >= per_symbol {
                continue;
            }
            let sy: Vec<&str> = syms.iter().map(String::as_str).collect();
            let sleeve = SleeveSpec::new(strategy, &sy, &[], 1.0);
            if out.iter().any(|x| x.key() == sleeve.key()) {
                continue;
            }
            *per_fam.entry(fam).or_default() += 1;
            *per_sym.entry(key).or_default() += 1;
            out.push(sleeve);
        }
        family_weights(&mut out, f64::floor);
        out
    };
    let mut notes = Vec::new();
    let mut out = Vec::new();
    for (name, per_symbol, caps) in [
        ("Study family-balanced, top 2 per family", usize::MAX, None),
        (
            "Study family-balanced, capped",
            2,
            Some(Caps {
                max_per_symbol: 0.25,
                max_per_sector: 0.40,
            }),
        ),
    ] {
        let spec = RegimeSpec {
            name: name.into(),
            regime: "SPY".into(),
            risk_on: pick(per_symbol),
            weighting: Some(Weighting {
                tilt,
                ..monthly(WeightMode::Family)
            }),
            caps,
            ..Default::default()
        };
        match def("study", FAMILY_ALWAYS_ON, &spec) {
            Ok(mut d) => {
                if !suffix.is_empty() {
                    d.id.push_str(suffix);
                    d.blend.id.clone_from(&d.id);
                }
                out.push(d);
            }
            Err(e) => notes.push(format!("{name} skipped: {e}")),
        }
    }
    (out, notes)
}

/// Symbols the blends name (sleeves with explicit symbols, and market-signal series) that the
/// world must generate, beyond the catalog's own defaults.
pub fn symbols(defs: &[BlendDef]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for d in defs {
        let sleeves = d.blend.sleeves();
        let iter = sleeves
            .iter()
            .flat_map(|s| s.symbols.iter().cloned())
            .chain(d.blend.symbols.iter().cloned())
            .chain(d.blend.signal_symbols());
        for s in iter {
            if !v.contains(&s) {
                v.push(s);
            }
        }
    }
    v
}

// ------------------------------------------------------------------ the run

/// One blend on one world: its own stats and each member's, run alone.
#[derive(Debug, Clone)]
pub struct BlendRun {
    pub blend: RunStats,
    pub members: Vec<(String, RunStats)>,
}

/// Every blend on one world (results in `defs` order) and SPY held for comparison.
#[derive(Debug, Clone)]
pub struct BlendWorld {
    pub spy: RunStats,
    pub runs: Vec<Result<BlendRun, String>>,
}

/// One blend on one world, with the app's engine.
pub fn run_one(
    d: &BlendDef,
    w: &World,
    crash: Option<(&str, Crash)>,
    index: &HashMap<i64, usize>,
) -> Result<BlendRun, String> {
    let req = BacktestRequest {
        start: Some(w.t[w.start]),
        ..BacktestRequest::default()
    };
    let run = bm_blend::alloc::run(&d.blend, &req, &w.bars)?;
    let mut eq = vec![f64::NAN; w.t.len()];
    for (k, e) in run
        .sim
        .combined
        .equity
        .iter()
        .enumerate()
        .take(run.frame.len())
    {
        if let Some(&i) = index.get(&run.frame.t(k)) {
            eq[i] = *e;
        }
    }
    let members = run
        .sleeves
        .iter()
        .zip(&run.runs)
        .map(|(s, r)| {
            let m = on_calendar(r, w, index);
            (s.label(), analyse(&m, r.metrics.exposure, w, crash))
        })
        .collect();
    Ok(BlendRun {
        blend: analyse(&eq, run.sim.combined.exposure, w, crash),
        members,
    })
}

/// Every blend on one world, `threads` at a time; the result does not depend on `threads`.
pub fn run_world(sc: &Scenario, w: &World, defs: &[BlendDef], threads: usize) -> BlendWorld {
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let crash = sc
        .crash
        .and_then(|a| crate::stress::crash_window(w, a).map(|c| (a, c)));
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(d) = defs.get(i) else { break };
                let r = run_one(d, w, crash, &index);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
            });
        }
    });
    let mut done = out.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|x| x.0);
    let spy: Vec<f64> = w.bars["SPY"].iter().map(|b| b.close).collect();
    BlendWorld {
        spy: analyse(&spy, 1.0, w, crash),
        runs: done.into_iter().map(|x| x.1).collect(),
    }
}

// ------------------------------------------------------------------ summaries

/// Seed summary of one blend in one scenario, against SPY and its own members.
#[derive(Debug, Clone, Default)]
pub(crate) struct BlendAgg {
    pub(crate) g: Agg,
    pub(crate) spy: Agg,
    /// Seeds where the blend's return beat SPY's, and its max drawdown was shallower.
    pub(crate) beat_spy: usize,
    pub(crate) shallower_than_spy: usize,
    /// Medians across seeds of the members' median return, drawdown and crash-window return;
    /// shallowest and deepest member drawdown; members blown up.
    pub(crate) m_ret: f64,
    pub(crate) m_dd: f64,
    pub(crate) m_dd_best: f64,
    pub(crate) m_dd_worst: f64,
    pub(crate) m_crash: Option<f64>,
    pub(crate) m_blowups: f64,
    /// Seeds where the blend's drawdown was below its members' median drawdown.
    pub(crate) below_members: usize,
    /// Median crash-window return of each member, by label.
    pub(crate) member_crash: Vec<(String, f64)>,
    pub(crate) error: Option<String>,
}

pub(crate) fn blend_agg(worlds: &[BlendWorld], k: usize) -> BlendAgg {
    let mut runs: Vec<(&RunStats, &BlendRun)> = Vec::new();
    let mut error = None;
    for w in worlds {
        match &w.runs[k] {
            Ok(r) => runs.push((&w.spy, r)),
            Err(e) => error = error.or_else(|| Some(e.clone())),
        }
    }
    let blend: Vec<RunStats> = runs.iter().map(|x| x.1.blend.clone()).collect();
    let spy: Vec<RunStats> = runs.iter().map(|x| x.0.clone()).collect();
    let per_seed = |f: &dyn Fn(&[f64]) -> f64, g: &dyn Fn(&RunStats) -> f64| -> Vec<f64> {
        runs.iter()
            .map(|(_, r)| {
                let v: Vec<f64> = r.members.iter().map(|m| g(&m.1)).collect();
                f(&v)
            })
            .collect()
    };
    let med = |v: &[f64]| median(&mut v.to_vec());
    let min = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let max = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    let m_dd = per_seed(&med, &|s| s.max_dd);
    let mut crash: Vec<f64> = runs
        .iter()
        .filter_map(|(_, r)| {
            let v: Vec<f64> = r.members.iter().filter_map(|m| m.1.crash_ret).collect();
            (!v.is_empty()).then(|| med(&v))
        })
        .collect();
    let labels: Vec<String> = runs
        .first()
        .map(|r| r.1.members.iter().map(|m| m.0.clone()).collect())
        .unwrap_or_default();
    let member_crash = labels
        .iter()
        .enumerate()
        .filter_map(|(j, l)| {
            let mut v: Vec<f64> = runs
                .iter()
                .filter_map(|(_, r)| r.members.get(j).and_then(|m| m.1.crash_ret))
                .collect();
            (!v.is_empty()).then(|| (l.clone(), median(&mut v)))
        })
        .collect();
    BlendAgg {
        g: agg(&blend),
        spy: agg(&spy),
        beat_spy: runs.iter().filter(|(s, r)| r.blend.ret > s.ret).count(),
        shallower_than_spy: runs
            .iter()
            .filter(|(s, r)| r.blend.max_dd < s.max_dd)
            .count(),
        m_ret: median(&mut per_seed(&med, &|s| s.ret)),
        m_dd: median(&mut m_dd.clone()),
        m_dd_best: median(&mut per_seed(&min, &|s| s.max_dd)),
        m_dd_worst: max(&per_seed(&max, &|s| s.max_dd)),
        m_crash: (!crash.is_empty()).then(|| median(&mut crash)),
        m_blowups: median(&mut per_seed(
            &|v| v.iter().filter(|x| **x >= BLOWUP_DD).count() as f64,
            &|s| s.max_dd,
        )),
        below_members: runs
            .iter()
            .zip(&m_dd)
            .filter(|((_, r), m)| r.blend.max_dd < **m)
            .count(),
        member_crash,
        error,
    }
}

/// `stress_blends.csv`: one row per scenario and blend.
pub fn csv(scs: &[Scenario], defs: &[BlendDef], res: &[Vec<BlendWorld>]) -> String {
    let mut s = String::from(
        "data,scenario,blend,source,shape,sleeves,seeds,ret_median,ret_worst,max_dd_median,\
         max_dd_worst,crash_ret_median,time_in_market,blowup_seeds,spy_ret_median,\
         spy_max_dd_median,beat_spy_seeds,dd_below_spy_seeds,members_ret_median,\
         members_max_dd_median,members_max_dd_best,members_max_dd_worst,members_crash_ret_median,\
         members_blowup_median,dd_below_members_seeds,error\n",
    );
    let f = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.4}"));
    for (sc, worlds) in scs.iter().zip(res) {
        for (k, d) in defs.iter().enumerate() {
            let a = blend_agg(worlds, k);
            let some = |x: f64| f((a.g.n > 0).then_some(x));
            let err = a
                .error
                .as_deref()
                .map_or(String::new(), |e| e.replace([',', '\n'], ";"));
            let _ = writeln!(
                s,
                "synthetic,{},{},{},\"{}\",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{err}",
                sc.id,
                d.id,
                d.source,
                d.shape,
                d.blend.sleeves().len(),
                a.g.n,
                some(a.g.ret),
                some(a.g.ret_worst),
                some(a.g.dd),
                some(a.g.dd_worst),
                f(a.g.crash_ret),
                some(a.g.exposure),
                a.g.blowups,
                some(a.spy.ret),
                some(a.spy.dd),
                a.beat_spy,
                a.shallower_than_spy,
                some(a.m_ret),
                some(a.m_dd),
                some(a.m_dd_best),
                some(a.m_dd_worst),
                f(a.m_crash),
                some(a.m_blowups),
                a.below_members,
            );
        }
    }
    s
}

/// The tilt note at the end of the "Blends" section: each study set (`defs`, `res`) against its
/// tilt-0 copy (`zdefs`, `zres`, ids suffixed [`TILT0`]), median return and max drawdown per
/// scenario. Empty when no copy ran.
pub fn tilt_note(
    scs: &[Scenario],
    defs: &[BlendDef],
    res: &[Vec<BlendWorld>],
    zdefs: &[BlendDef],
    zres: &[Vec<BlendWorld>],
) -> String {
    let pairs: Vec<(usize, usize)> = defs
        .iter()
        .enumerate()
        .filter(|(_, d)| d.source == "study")
        .filter_map(|(k, d)| {
            let id = format!("{}{TILT0}", d.id);
            zdefs.iter().position(|z| z.id == id).map(|j| (k, j))
        })
        .collect();
    if pairs.is_empty() || zres.len() != scs.len() {
        return String::new();
    }
    let mut md = format!(
        "**Tilt inside a family.** The {} family-balanced sets above weight inside each family \
         with a momentum tilt of {STUDY_TILT} (the weighting's default: each member's share times \
         1 + {STUDY_TILT} x its 63-day trailing return, rebalanced monthly), as they have since \
         they were first published; the app's family-balanced templates and the study's holdout \
         split each family evenly (tilt 0). The same sets were run again at tilt 0 on the same \
         worlds (a sensitivity check, not in the tables or `stress_blends.csv`). Median return / \
         max drawdown, tilt {STUDY_TILT} then tilt 0:\n\n",
        pairs.len()
    );
    let mut gap: f64 = 0.0;
    for (k, j) in &pairs {
        let cells: Vec<String> = scs
            .iter()
            .enumerate()
            .map(|(si, sc)| {
                let (a, b) = (blend_agg(&res[si], *k).g, blend_agg(&zres[si], *j).g);
                if a.n > 0 && b.n > 0 {
                    gap = gap.max((a.ret - b.ret).abs()).max((a.dd - b.dd).abs());
                }
                format!(
                    "{} {} / {} then {} / {}",
                    sc.id,
                    pct(a.ret),
                    pct(-a.dd),
                    pct(b.ret),
                    pct(-b.dd)
                )
            })
            .collect();
        let _ = writeln!(md, "- `{}`: {}.", defs[*k].id, cells.join("; "));
    }
    let _ = writeln!(
        md,
        "\nLargest gap in a median return or drawdown: {:.1} points.\n",
        100.0 * gap
    );
    md
}

/// The "Blends" section of `stress.md`: plain conclusions, then the tables.
pub fn markdown(
    scs: &[Scenario],
    defs: &[BlendDef],
    res: &[Vec<BlendWorld>],
    notes: &[String],
) -> String {
    let all: Vec<Vec<BlendAgg>> = res
        .iter()
        .map(|w| (0..defs.len()).map(|k| blend_agg(w, k)).collect())
        .collect();
    let name = |k: usize| format!("`{}`", defs[k].id);
    let mut md = String::from("## Blends\n\n");
    let _ = writeln!(
        md,
        "{} allocating blends through the same worlds: the app's {} allocator templates \
         (`bm_blend::templates`, the list the app serves), the zoo's \
         {} exported blends (each published zoo construction and fold-blend proof recipe as an \
         always-on blend of its last-year picks, `docs/lab/zoo/blends`) and {} family-balanced \
         sets standing in for the study's method (no daily export: the top two no-put rows by \
         CAGR in each family of the zoo leaderboard, equal money per family with a momentum \
         tilt of 2 inside each family, uncapped and capped; see the tilt note at the end of this \
         section). Each runs with the app's allocating-blend engine (`bm_blend::alloc::run`); its \
         members are its own sleeves run alone on the same world. A blend **protected** in a \
         crash when its median crash-window loss was under half of the crash asset's; it **blew \
         up** when a seed's drawdown reached {:.0}%. Single stocks outside the profile table \
         (most zoo and study picks) get the generic high-beta stock profile, so those blends are \
         tested on stand-ins, not their names.\n",
        defs.len(),
        defs.iter().filter(|d| d.source == "template").count(),
        defs.iter().filter(|d| d.source == "zoo").count(),
        defs.iter().filter(|d| d.source == "study").count(),
        100.0 * BLOWUP_DD
    );

    // ---- conclusions
    md.push_str("**Conclusions**\n\n");
    for (si, sc) in scs.iter().enumerate() {
        let a = &all[si];
        let ok: Vec<usize> = (0..defs.len()).filter(|&k| a[k].g.n > 0).collect();
        if ok.is_empty() {
            continue;
        }
        let spy = &a[ok[0]].spy;
        let blew: Vec<String> = ok
            .iter()
            .filter(|&&k| a[k].g.blowups > 0)
            .map(|&k| format!("{} ({}/{})", name(k), a[k].g.blowups, a[k].g.n))
            .collect();
        let spy_crash = spy.crash_ret.filter(|_| sc.crash == Some("SPY"));
        if let Some(base) = spy_crash {
            let mut prot: Vec<usize> = ok
                .iter()
                .copied()
                .filter(|&k| protected(&a[k].g, base) && a[k].g.blowups == 0)
                .collect();
            prot.sort_by(|x, y| {
                let c = |k: usize| a[k].g.crash_ret.unwrap_or(f64::NEG_INFINITY);
                c(*y).total_cmp(&c(*x))
            });
            let p: Vec<String> = prot
                .iter()
                .map(|&k| {
                    format!(
                        "{} ({})",
                        name(k),
                        pct(a[k].g.crash_ret.unwrap_or(f64::NAN))
                    )
                })
                .collect();
            let _ = writeln!(
                md,
                "- **{}** (SPY {} over the crash window, max drawdown {}): {} of {} blends \
                 protected without a blow-up: {}. Blew up: {}.",
                sc.title,
                pct(base),
                pct(-spy.dd),
                prot.len(),
                ok.len(),
                or_none(&p),
                or_none(&blew)
            );
        } else if let Some(asset) = sc.crash {
            // A crash in another asset (QQQ): read the blends against SPY's drawdown.
            let calmer: Vec<String> = ok
                .iter()
                .filter(|&&k| a[k].g.dd < spy.dd && a[k].g.blowups == 0)
                .map(|&k| name(k))
                .collect();
            let _ = writeln!(
                md,
                "- **{}** ({asset} crash; SPY {} return, {} max drawdown): {} of {} blends had a \
                 shallower median drawdown than SPY and no blow-up: {}. Blew up: {}.",
                sc.title,
                pct(spy.ret),
                pct(-spy.dd),
                calmer.len(),
                ok.len(),
                or_none(&calmer),
                or_none(&blew)
            );
        } else {
            let mut by: Vec<usize> = ok.clone();
            by.sort_by(|x, y| a[*y].g.ret.total_cmp(&a[*x].g.ret));
            let show = |v: &[usize]| -> Vec<String> {
                v.iter()
                    .map(|&k| format!("{} ({})", name(k), pct(a[k].g.ret)))
                    .collect()
            };
            let beat = ok.iter().filter(|&&k| a[k].g.ret > spy.ret).count();
            let _ = writeln!(
                md,
                "- **{}** (SPY {}): {} of {} blends beat SPY's median return; best {}; worst {}. \
                 Blew up: {}.",
                sc.title,
                pct(spy.ret),
                beat,
                ok.len(),
                show(&by[..by.len().min(3)]).join(", "),
                show(&by[by.len().saturating_sub(3)..]).join(", "),
                or_none(&blew)
            );
        }
    }
    // By shape: the crash-window (or full-run) return across a shape's blends.
    let mut line = String::from(
        "- **By shape** (median across the shape's blends of their median crash-window return; \
         full-run return where there is no crash; blew up = blends with a blow-up seed):",
    );
    for shape in SHAPES {
        let ks: Vec<usize> = (0..defs.len())
            .filter(|&k| defs[k].shape == shape)
            .collect();
        if ks.is_empty() {
            continue;
        }
        let cells: Vec<String> = scs
            .iter()
            .enumerate()
            .map(|(si, sc)| {
                let a = &all[si];
                let mut v: Vec<f64> = ks
                    .iter()
                    .filter(|&&k| a[k].g.n > 0)
                    .map(|&k| a[k].g.crash_ret.unwrap_or(a[k].g.ret))
                    .collect();
                let b = ks.iter().filter(|&&k| a[k].g.blowups > 0).count();
                format!(
                    "{} {}{}",
                    sc.id,
                    pct(median(&mut v)),
                    if b > 0 {
                        format!(" ({b} blew up)")
                    } else {
                        String::new()
                    }
                )
            })
            .collect();
        let _ = write!(line, " *{shape}* ({}): {};", ks.len(), cells.join(", "));
    }
    line.pop();
    md.push_str(&line);
    md.push_str(".\n");
    // Diversification: blend drawdown against its members'.
    let (mut below, mut cells, mut beat_best) = (0, 0, 0);
    for a in &all {
        for b in a.iter().filter(|b| b.g.n > 0) {
            cells += 1;
            below += usize::from(b.g.dd < b.m_dd);
            beat_best += usize::from(b.g.dd < b.m_dd_best);
        }
    }
    let _ = writeln!(
        md,
        "- **Against their own members**: a blend's median max drawdown was below the median of \
         its members' in {below} of {cells} blend-scenario cells, and below its shallowest \
         member's in {beat_best}. Mixing helps most when the members fall at different times; \
         members that all hold the same crash asset fall together."
    );
    // The V crash: does the core or the diversified risk-off help when monthly rules are slow?
    if let Some(si) = scs.iter().position(|s| s.id == "v_crash_2020") {
        let a = &all[si];
        let spy = a.iter().find(|b| b.g.n > 0).map(|b| b.spy.clone());
        let mut parts: Vec<String> = Vec::new();
        for (k, d) in defs.iter().enumerate() {
            if !matches!(d.shape, CORE_SATELLITE | DIVERSIFIED_OFF) || a[k].g.n == 0 {
                continue;
            }
            let mut m = a[k].member_crash.clone();
            m.sort_by(|x, y| x.1.total_cmp(&y.1));
            let slow: Vec<String> = m
                .iter()
                .take(3)
                .map(|(l, c)| format!("{l} {}", pct(*c)))
                .collect();
            parts.push(format!(
                "{} {} over the crash window, {} max drawdown, {} blow-ups (members' median {}; \
                 weakest members {})",
                name(k),
                a[k].g.crash_ret.map_or("-".into(), pct),
                pct(-a[k].g.dd),
                a[k].g.blowups,
                a[k].m_crash.map_or("-".into(), pct),
                slow.join(", ")
            ));
        }
        let lev: Vec<f64> = (0..defs.len())
            .filter(|&k| defs[k].shape == LEVERED_SWITCH && a[k].g.n > 0)
            .filter_map(|k| a[k].g.crash_ret)
            .collect();
        if !parts.is_empty() {
            let _ = writeln!(
                md,
                "- **2020-like V crash, defensive shapes**: SPY {} over the crash window. {}. \
                 The leveraged regime switches: median {}.",
                spy.and_then(|s| s.crash_ret).map_or("-".into(), pct),
                parts.join("; "),
                pct(median(&mut lev.clone()))
            );
        }
    }
    for n in notes {
        let _ = writeln!(md, "- Note: {n}");
    }
    md.push('\n');

    // ---- per blend
    md.push_str(
        "**Return / max drawdown, crash-window return in brackets** (median of seeds; `!` = a \
         blow-up in some seed)\n\n| blend | shape | sleeves |",
    );
    for sc in scs {
        let _ = write!(md, " {} |", sc.id);
    }
    md.push_str("\n|---|---|---|");
    for _ in scs {
        md.push_str("---|");
    }
    md.push('\n');
    for (k, d) in defs.iter().enumerate() {
        let _ = write!(
            md,
            "| {} | {} | {} |",
            name(k),
            d.shape,
            d.blend.sleeves().len()
        );
        for a in &all {
            let b = &a[k];
            if b.g.n == 0 {
                md.push_str(" error |");
                continue;
            }
            let c =
                b.g.crash_ret
                    .map_or(String::new(), |c| format!(" ({})", pct(c)));
            let _ = write!(
                md,
                " {} / {}{c}{} |",
                pct(b.g.ret),
                pct(-b.g.dd),
                if b.g.blowups > 0 { " !" } else { "" }
            );
        }
        md.push('\n');
    }

    // ---- against SPY and members, per scenario
    for (si, sc) in scs.iter().enumerate() {
        let a = &all[si];
        let spy = a
            .iter()
            .find(|b| b.g.n > 0)
            .map(|b| b.spy.clone())
            .unwrap_or_default();
        let _ = write!(
            md,
            "\n**{}: against SPY ({} / {}) and own members** (`beat SPY`: seeds with a higher \
             return / a shallower drawdown; members: median of the members' medians, the \
             shallowest and the deepest member drawdown, members blown up; `below members`: \
             seeds with a drawdown under the members' median)\n\n\
             | blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest \
             member DD | members blown up | below members |\n|---|---|---|---|---|---|---|\n",
            sc.title,
            pct(spy.ret),
            pct(-spy.dd)
        );
        for (k, _) in defs.iter().enumerate() {
            let b = &a[k];
            if b.g.n == 0 {
                let _ = writeln!(md, "| {} | error | | | | | |", name(k));
                continue;
            }
            let _ = writeln!(
                md,
                "| {} | {} / {}{} | {}/{} ret, {}/{} DD | {} / {} | {} / {} | {:.0} | {}/{} |",
                name(k),
                pct(b.g.ret),
                pct(-b.g.dd),
                if b.g.blowups > 0 { " !" } else { "" },
                b.beat_spy,
                b.g.n,
                b.shallower_than_spy,
                b.g.n,
                pct(b.m_ret),
                pct(-b.m_dd),
                pct(-b.m_dd_best),
                pct(-b.m_dd_worst),
                b.m_blowups,
                b.below_members,
                b.g.n
            );
        }
    }
    md.push('\n');
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stress::{generate, scenarios};

    #[test]
    fn templates_build_hold_no_puts_and_each_has_a_shape() {
        let t = templates();
        let specs = bm_blend::templates::allocator_specs();
        assert_eq!(
            t.len(),
            specs.len(),
            "{:?}",
            t.iter().map(|d| &d.id).collect::<Vec<_>>()
        );
        for d in &t {
            assert!(d.blend.is_allocator() && !d.blend.uses_puts(), "{}", d.id);
            assert!(
                SHAPES.contains(&d.shape),
                "{}: add it to TEMPLATE_SHAPES",
                d.id
            );
        }
        // No stale rows in the shape table either.
        for (name, _) in TEMPLATE_SHAPES {
            assert!(specs.iter().any(|s| s.name == name), "{name}");
        }
        let ids: Vec<&str> = t.iter().map(|d| d.id.as_str()).collect();
        assert!(ids.contains(&"core-and-satellite-60-40"), "{ids:?}");
        assert!(ids.contains(&"guarded-aggressive"), "{ids:?}");
    }

    #[test]
    fn a_blend_run_is_deterministic_and_does_not_depend_on_threads() {
        let sc = scenarios()
            .into_iter()
            .find(|s| s.id == "v_crash_2020")
            .unwrap();
        let defs: Vec<BlendDef> = templates()
            .into_iter()
            .filter(|d| {
                d.id == "core-and-satellite-60-40" || d.id == "aggressive-with-diversified-risk-off"
            })
            .collect();
        assert_eq!(defs.len(), 2);
        let need = symbols(&defs);
        let w = generate(&sc, 2, &need);
        let a = run_world(&sc, &w, &defs, 1);
        let b = run_world(&sc, &generate(&sc, 2, &need), &defs, 3);
        let c = run_world(&sc, &generate(&sc, 3, &need), &defs, 2);
        for (k, def) in defs.iter().enumerate() {
            let (x, y, z) = (
                a.runs[k].as_ref().unwrap(),
                b.runs[k].as_ref().unwrap(),
                c.runs[k].as_ref().unwrap(),
            );
            assert_eq!(x.blend.ret.to_bits(), y.blend.ret.to_bits(), "{}", def.id);
            assert_eq!(x.blend.max_dd.to_bits(), y.blend.max_dd.to_bits());
            assert_eq!(x.members.len(), y.members.len());
            assert!(!x.members.is_empty());
            for (m, n) in x.members.iter().zip(&y.members) {
                assert_eq!(m.0, n.0);
                assert_eq!(m.1.ret.to_bits(), n.1.ret.to_bits(), "{}", m.0);
            }
            assert_ne!(x.blend.ret.to_bits(), z.blend.ret.to_bits(), "seeds differ");
            assert!(x.blend.crash_ret.is_some() && x.blend.max_dd > 0.0);
        }
        // The summary reads the same numbers.
        let g = blend_agg(&[a.clone(), b], 0);
        assert_eq!(g.g.n, 2);
        assert_eq!(
            g.g.ret.to_bits(),
            a.runs[0].as_ref().unwrap().blend.ret.to_bits()
        );
    }

    #[test]
    fn study_sets_take_two_per_family_and_cap_rows_per_symbol() {
        let dir = std::env::temp_dir().join(format!("bm-stress-blends-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("leaderboard.csv");
        let mut s = String::from(
            "rank,strategy,symbols,puts,app_runnable,calendar_aligned,high_beta,cagr\n",
        );
        for (i, (st, sy, cagr)) in [
            ("golden_cross", "NVDA", 0.30),
            ("kama_trend", "NVDA", 0.25),
            ("donchian", "AAPL", 0.20),
            ("rsi2", "NVDA", 0.19),
            ("ibs_reversion", "AAPL", 0.18),
            ("bollinger", "SPY", 0.10),
            ("sell_in_may", "MU", 0.15),
        ]
        .iter()
        .enumerate()
        {
            let _ = writeln!(s, "{i},{st},{sy},false,true,true,false,{cagr}");
        }
        s.push_str("9,wheel,TSLA,true,true,true,false,0.9\n");
        std::fs::write(&p, s).unwrap();
        let (sets, notes) = study_sets(&p);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(sets.len(), 2);
        let ids =
            |d: &BlendDef| -> Vec<String> { d.blend.sleeves().iter().map(|x| x.label()).collect() };
        let plain = ids(&sets[0]);
        assert_eq!(
            plain,
            [
                "golden_cross on NVDA",
                "kama_trend on NVDA",
                "rsi2 on NVDA",
                "ibs_reversion on AAPL",
                "sell_in_may on MU"
            ]
        );
        // Capped: NVDA already has two rows when rsi2 comes up, so bollinger takes its place.
        let capped = ids(&sets[1]);
        assert!(!capped.contains(&"rsi2 on NVDA".to_string()), "{capped:?}");
        assert!(
            capped.contains(&"bollinger on SPY".to_string()),
            "{capped:?}"
        );
        // The published sets tilt 2 inside a family; the tilt-0 copies differ only in the
        // tilt and the id.
        fn tilts(nodes: &[bm_blend::Node], out: &mut Vec<f64>) {
            for n in nodes {
                match n {
                    bm_blend::Node::If {
                        then, otherwise, ..
                    } => {
                        tilts(then, out);
                        tilts(otherwise, out);
                    }
                    bm_blend::Node::Prompt { children, .. } => tilts(children, out),
                    bm_blend::Node::Allocate { weighting, .. } => {
                        out.extend(weighting.as_ref().map(|w| w.tilt));
                    }
                    bm_blend::Node::Action { .. } => {}
                }
            }
        }
        let zero = study_sets_tilt0(&p);
        assert_eq!(zero.len(), 2);
        for (a, z) in sets.iter().zip(&zero) {
            assert_eq!(z.id, format!("{}{TILT0}", a.id));
            assert_eq!(z.blend.id, z.id);
            assert_eq!(ids(a), ids(z));
            let (mut ta, mut tz) = (Vec::new(), Vec::new());
            tilts(&a.blend.nodes, &mut ta);
            tilts(&z.blend.nodes, &mut tz);
            assert!(
                !ta.is_empty() && ta.iter().all(|t| *t == STUDY_TILT),
                "{ta:?}"
            );
            assert!(
                tz.len() == ta.len() && tz.iter().all(|t| *t == 0.0),
                "{tz:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
