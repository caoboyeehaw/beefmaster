//! One-click catalog sweep (the Blend tab's Zoo view, "Run every strategy"). Every catalog
//! strategy (or a chosen subset) runs on its default symbols over this machine's daily data:
//! a small sample of its parameter grid (the defaults first, capped per strategy) is
//! backtested once over the whole window, and a rolling walk-forward (3 years in-sample, 1 year
//! out-of-sample, best in-sample Sharpe picked per fold, `bm_backtest::walkforward`) stitches
//! the out-of-sample years. A row then gets the zoo leaderboard's metrics: CAGR, the Sharpe of
//! the full yearly folds, drawdown at fold ends, buy-and-hold CAGR and hit rate, and from five
//! full folds on the lab's bootstrap intervals, PSR and the deflated Sharpe ratio (DSR against
//! every row of the sweep). Put strategies run too and are flagged.
//!
//! Rows are saved as one JSON per sweep under `<home>/zoo/sweep/sweep-<unix>.json`;
//! `zoo_leaderboard` merges the newest one with rows into the lab's (`source` "app sweep,
//! <date>").
//! A symbol without data skips its strategy and records why. Backtest-only: nothing here
//! trades or calls the broker.
//!
//! Commands: `catalog_sweep {from?, strategies?, max_configs?}` (blocks until done, like
//! `run_research`; one sweep per home at a time), `catalog_sweep_status` (live progress and
//! the last sweep, for polling), `catalog_sweep_cancel` (stops after the running backtest; the
//! rows so far are saved, marked cancelled).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::grid::{axes, configs, GridCtx};
use bm_backtest::stats::{returns, rf_series_for, Score};
use bm_backtest::walkforward::{folds, walk_forward, Curve, Fold, YEAR};
use bm_backtest::{catalog, BacktestRequest, StrategyInfo};
use bm_core::Bar;
use bm_lab::zoo::{bootstrap_ci, dsr, psr, seed_of, sharpe_of, BOOT_DRAWS, DSR_PASS};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::blend_track::Loader;
use crate::zoo::ZooRow;
use crate::{clock, market, AppService};

/// Grid points per strategy by default, and the most a sweep may ask for.
pub const DEFAULT_CONFIGS: u32 = 6;
pub const MAX_CONFIGS: u32 = 24;
/// Rolling folds: years in-sample, years out-of-sample (the step).
pub const IS_YEARS: f64 = 3.0;
pub const OOS_YEARS: f64 = 1.0;
/// Fewest full folds for a ranked row and for intervals, PSR and DSR (the lab's bar).
pub const MIN_FULL_FOLDS: usize = bm_lab::zoo::MIN_LUCK_FOLDS;
/// Sweeps kept on disk (oldest removed first).
const KEEP: usize = 20;
/// Default first day of the window.
const DEFAULT_FROM: &str = "2012-01-01";

/// `catalog_sweep`'s arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct CatalogSweepSpec {
    /// First trading day, `YYYY-MM-DD` (empty = 2012-01-01); a year of warm-up loads before it.
    pub from: String,
    /// Catalog ids to run (empty = every strategy).
    pub strategies: Vec<String>,
    /// Grid points per strategy, the defaults first (1 to 24).
    pub max_configs: u32,
}

impl Default for CatalogSweepSpec {
    fn default() -> Self {
        Self {
            from: String::new(),
            strategies: Vec::new(),
            max_configs: DEFAULT_CONFIGS,
        }
    }
}

/// A strategy the sweep could not run, and why.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepSkip {
    pub strategy: String,
    pub symbols: Vec<String>,
    pub reason: String,
}

/// One sweep, as saved.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct CatalogSweep {
    /// File stem (`sweep-<unix>`).
    pub id: String,
    #[ts(type = "number")]
    pub started: i64,
    #[ts(type = "number")]
    pub finished: i64,
    /// New York date of the run (`YYYY-MM-DD`).
    pub date: String,
    /// The leaderboard's label for these rows.
    pub source: String,
    pub spec: CatalogSweepSpec,
    /// Strategies asked for.
    pub strategies: u32,
    /// Backtests run (every grid point of every strategy).
    pub backtests: u32,
    /// Stopped early: rows are those finished before the stop.
    pub cancelled: bool,
    pub rows: Vec<ZooRow>,
    pub skipped: Vec<SweepSkip>,
    pub notes: Vec<String>,
}

/// The newest sweep without its rows (the Zoo view's status line).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepSummary {
    pub id: String,
    #[ts(type = "number")]
    pub finished: i64,
    pub date: String,
    pub source: String,
    pub rows: u32,
    pub backtests: u32,
    pub cancelled: bool,
    pub skipped: Vec<SweepSkip>,
}

impl CatalogSweep {
    pub fn summary(&self) -> SweepSummary {
        SweepSummary {
            id: self.id.clone(),
            finished: self.finished,
            date: self.date.clone(),
            source: self.source.clone(),
            rows: self.rows.len() as u32,
            backtests: self.backtests,
            cancelled: self.cancelled,
            skipped: self.skipped.clone(),
        }
    }
}

/// `catalog_sweep_status`: the running sweep (if any) and the newest saved one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SweepStatus {
    pub running: bool,
    pub cancelling: bool,
    #[ts(type = "number | null")]
    pub started: Option<i64>,
    /// Strategies finished (run or skipped) of `total`.
    pub done: u32,
    pub total: u32,
    /// The strategy running now.
    pub current: String,
    /// The last sweep's error (it never started or could not be saved).
    pub error: Option<String>,
    pub last: Option<SweepSummary>,
}

// ------------------------------------------------------------------ files

pub fn dir(home: &Path) -> PathBuf {
    home.join("zoo").join("sweep")
}

fn files(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("sweep-"))
        })
        .collect();
    // `sweep-<unix>`: fixed-width seconds, so the name orders by time.
    v.sort();
    v
}

fn newest(home: &Path, keep: impl Fn(&CatalogSweep) -> bool) -> Option<CatalogSweep> {
    files(home).iter().rev().find_map(|p| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str::<CatalogSweep>(&t).ok())
            .filter(&keep)
    })
}

/// The newest saved sweep, if any is readable.
pub fn latest(home: &Path) -> Option<CatalogSweep> {
    newest(home, |_| true)
}

/// The newest sweep with rows: what the leaderboard merges, so a run that found no data (say,
/// offline) does not hide the last good one.
pub fn latest_with_rows(home: &Path) -> Option<CatalogSweep> {
    newest(home, |s| !s.rows.is_empty())
}

/// Write the sweep as `<home>/zoo/sweep/<id>.json` (through a temp file), keep the newest few.
pub fn save(home: &Path, s: &CatalogSweep) -> Result<PathBuf, String> {
    let d = dir(home);
    std::fs::create_dir_all(&d).map_err(|e| format!("create {}: {e}", d.display()))?;
    let path = d.join(format!("{}.json", s.id));
    let tmp = d.join(format!("{}.json.tmp", s.id));
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("save {}: {e}", path.display()))?;
    let all = files(home);
    for old in all.iter().take(all.len().saturating_sub(KEEP)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(path)
}

// ------------------------------------------------------------------ the sweep

/// Up to `n` grid points of a strategy: the defaults (`{}`) first, then evenly spaced points
/// of the rest of its grid (as the lab's daily zoo samples a cell).
pub fn sample(id: &str, ctx: GridCtx, n: usize) -> Vec<HashMap<String, f64>> {
    let all = configs(id, &axes(id, ctx));
    let rest = &all[1..];
    let mut out = vec![HashMap::new()];
    let k = n.saturating_sub(1).min(rest.len());
    for i in 0..k {
        let j = if k == 1 {
            rest.len() / 2
        } else {
            i * (rest.len() - 1) / (k - 1)
        };
        if !out.contains(&rest[j]) {
            out.push(rest[j].clone());
        }
    }
    out
}

fn median_close(bars: &[Bar], t0: i64) -> f64 {
    let mut v: Vec<f64> = bars
        .iter()
        .filter(|b| b.t >= t0)
        .map(|b| b.adj_close)
        .filter(|x| x.is_finite() && *x > 0.0)
        .collect();
    if v.is_empty() {
        return 100.0;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn cfg_text(c: &HashMap<String, f64>) -> String {
    if c.is_empty() {
        return "default".into();
    }
    let sorted: BTreeMap<&String, &f64> = c.iter().collect();
    sorted
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// A strategy's row before the trial-wide statistics, with its full yearly fold returns.
struct Ran {
    row: ZooRow,
    yearly: Vec<f64>,
    backtests: u32,
}

/// What the progress callback hears: strategies finished, the one starting now.
pub type Progress<'a> = dyn Fn(usize, &str) + Sync + 'a;

/// Run one strategy on its default symbols. Err = skip, with the reason.
fn run_strategy(
    info: &StrategyInfo,
    start: i64,
    end: i64,
    max_configs: usize,
    load: &Loader,
    cancel: &AtomicBool,
    source: &str,
) -> Result<Ran, String> {
    let symbols = info.required_symbols.clone();
    if symbols.is_empty() {
        return Err("the catalog gives no default symbols".into());
    }
    // Single-symbol strategies are measured against holding that symbol, baskets against SPY.
    let benchmark = if symbols.len() == 1 {
        symbols[0].clone()
    } else {
        "SPY".to_string()
    };
    let mut want = symbols.clone();
    want.extend(info.optional_symbols.iter().cloned());
    for x in ["SPY", "^IRX"] {
        if !want.iter().any(|w| w == x) {
            want.push(x.to_string());
        }
    }
    let data = load(&want, &symbols, start - 400 * 86_400, end)?;
    if let Some(s) = symbols.iter().find(|s| !data.contains_key(*s)) {
        return Err(format!("no history for {s}"));
    }
    let base_req = BacktestRequest {
        strategy: info.id.clone(),
        symbols: symbols.clone(),
        start: Some(start),
        end: Some(end),
        benchmark: data.contains_key(&benchmark).then(|| benchmark.clone()),
        ..Default::default()
    };
    let base = bm_backtest::run(&base_req, &data).map_err(|e| format!("backtest: {e}"))?;
    let t = base.t.clone();
    if t.len() < 3 {
        return Err("fewer than three trading days in the window".into());
    }
    let mut fs = folds(&t, IS_YEARS, OOS_YEARS);
    let mut notes = "walk-forward 3y/1y";
    if fs.is_empty() {
        // Too short for one rolling fold: a single 70/30 train/test split, if a year is there.
        if ((t[t.len() - 1] - t[0]) as f64) < YEAR {
            return Err(format!(
                "history too short: {} trading days from {} (needs a year)",
                t.len(),
                clock::ny_date(t[0])
            ));
        }
        let split = (t.len() - 1) * 7 / 10;
        fs = vec![Fold {
            is: (0, split),
            oos: (split, t.len() - 1),
        }];
        notes = "train/test 70/30";
    }
    let ctx = GridCtx {
        median_price: data
            .get(&symbols[0])
            .map_or(100.0, |b| median_close(b, t[0])),
        n_symbols: symbols.len(),
    };
    let cfgs = sample(&info.id, ctx, max_configs);
    let mut kept: Vec<HashMap<String, f64>> = vec![cfgs[0].clone()];
    let mut curves = vec![Curve {
        r: returns(&base.equity),
        entries: base.trades.iter().map(|x| x.entry_t).collect(),
    }];
    let rest = &cfgs[1..];
    let results: Mutex<Vec<(usize, Curve)>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .saturating_sub(1)
        .clamp(1, 8)
        .min(rest.len().max(1));
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = rest.get(i) else { break };
                let mut req = base_req.clone();
                req.params.extend(c.iter().map(|(k, v)| (k.clone(), *v)));
                if let Ok(r) = bm_backtest::run(&req, &data) {
                    if r.t.len() == t.len() {
                        let curve = Curve {
                            r: returns(&r.equity),
                            entries: r.trades.iter().map(|x| x.entry_t).collect(),
                        };
                        results
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push((i, curve));
                    }
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap_or_else(|e| e.into_inner());
    results.sort_by_key(|x| x.0);
    let backtests = 1 + results.len() as u32;
    for (i, c) in results {
        kept.push(rest[i].clone());
        curves.push(c);
    }
    let rf = rf_series_for(&base_req, &t, data.get("^IRX").map(Vec::as_slice));
    let rf = &rf[..t.len() - 1];
    let bench = returns(&base.benchmark);
    let wf = walk_forward(&curves, &bench, rf, &t, &fs, Score::Sharpe);

    // Full folds are about a year long (a short last fold is reported, not scored).
    let full: Vec<bool> = fs
        .iter()
        .map(|f| (t[f.oos.1] - t[f.oos.0]) as f64 >= 0.9 * OOS_YEARS * YEAR)
        .collect();
    let yearly: Vec<f64> = wf
        .folds
        .iter()
        .zip(&full)
        .filter(|(_, f)| **f)
        .map(|(r, _)| r.oos_ret)
        .collect();
    let all_ret: Vec<f64> = wf.folds.iter().map(|r| r.oos_ret).collect();
    let bh_ret: Vec<f64> = wf.folds.iter().map(|r| r.bench_ret).collect();
    let days = wf.chosen.days.max(1.0);
    let years = days / 365.25;
    let grow = |r: &[f64]| r.iter().map(|x| 1.0 + x).product::<f64>();
    let cagr_of = |g: f64| {
        if g > 0.0 && years > 0.0 {
            g.powf(1.0 / years) - 1.0
        } else {
            -1.0
        }
    };
    // Drawdown at fold ends.
    let (mut eq, mut peak, mut max_dd) = (1.0f64, 1.0f64, 0.0f64);
    for r in &all_ret {
        eq *= 1.0 + r;
        peak = peak.max(eq);
        max_dd = max_dd.max(1.0 - eq / peak);
    }
    let first = fs.first().map_or(t[0], |f| t[f.oos.0]);
    let last = fs.last().map_or(t[t.len() - 1], |f| t[f.oos.1]);
    let last_cfg = wf
        .folds
        .last()
        .map_or_else(|| "default".into(), |r| cfg_text(&kept[r.chosen]));
    let nf = wf.folds.len().max(1) as f64;
    let row = ZooRow {
        rank: 0,
        ranked: yearly.len() >= MIN_FULL_FOLDS,
        strategy: info.id.clone(),
        symbols,
        group: format!("sweep ({notes})"),
        puts: bm_blend::uses_puts(&info.id),
        options: info.synthetic_options,
        high_beta: false,
        aligned: false,
        runnable: true,
        folds: wf.folds.len() as u32,
        full_folds: yearly.len() as u32,
        first: clock::ny_date(first),
        last: clock::ny_date(last),
        years,
        cagr: cagr_of(grow(&all_ret)),
        sharpe: sharpe_of(&yearly).unwrap_or(0.0),
        max_dd,
        bh_cagr: cagr_of(grow(&bh_ret)),
        hit_rate: wf.folds.iter().filter(|r| r.oos_ret > r.bench_ret).count() as f64 / nf,
        last_cfg,
        source: source.to_string(),
        ..ZooRow::default()
    };
    Ok(Ran {
        row,
        yearly,
        backtests,
    })
}

/// Run the sweep over `load`'s data. `progress(done, current)` hears each strategy start;
/// `cancel` stops it between backtests (the finished rows are kept). Never fails: a strategy
/// that cannot run is a [`SweepSkip`].
pub fn run(
    spec: &CatalogSweepSpec,
    load: &Loader,
    now: i64,
    cancel: &AtomicBool,
    progress: &Progress,
) -> Result<CatalogSweep, String> {
    let from_s = match spec.from.trim() {
        "" => DEFAULT_FROM,
        s => s,
    };
    let start = market::parse_date(from_s)
        .ok_or_else(|| format!("catalog_sweep: `from` is YYYY-MM-DD, got `{from_s}`"))?;
    if start >= now - 366 * 86_400 {
        return Err("catalog_sweep: `from` must be at least a year ago".into());
    }
    let max_configs = spec.max_configs.clamp(1, MAX_CONFIGS) as usize;
    let cat = catalog();
    let infos: Vec<StrategyInfo> = if spec.strategies.is_empty() {
        cat
    } else {
        let mut v = Vec::new();
        for id in &spec.strategies {
            let info = cat
                .iter()
                .find(|i| &i.id == id)
                .ok_or_else(|| format!("catalog_sweep: unknown strategy `{id}`"))?;
            if !v.iter().any(|x: &StrategyInfo| x.id == info.id) {
                v.push(info.clone());
            }
        }
        v
    };
    let date = clock::ny_date(now);
    let source = format!("app sweep, {date}");
    let mut out = CatalogSweep {
        id: format!("sweep-{now:010}"),
        started: now,
        date,
        source: source.clone(),
        spec: CatalogSweepSpec {
            from: from_s.to_string(),
            max_configs: max_configs as u32,
            ..spec.clone()
        },
        strategies: infos.len() as u32,
        ..Default::default()
    };
    let mut ran: Vec<Ran> = Vec::new();
    for (k, info) in infos.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            break;
        }
        progress(k, &info.id);
        match run_strategy(info, start, now, max_configs, load, cancel, &source) {
            Ok(r) => {
                out.backtests += r.backtests;
                ran.push(r);
            }
            Err(reason) => out.skipped.push(SweepSkip {
                strategy: info.id.clone(),
                symbols: info.required_symbols.clone(),
                reason,
            }),
        }
        // A cancel during the grid leaves that strategy's walk-forward short of configs.
        if cancel.load(Ordering::Relaxed) {
            out.cancelled = true;
            if let Some(r) = ran.last() {
                if r.row.strategy == info.id {
                    ran.pop();
                }
            }
            break;
        }
    }
    progress(infos.len(), "");
    add_luck(&mut ran);
    let mut rows: Vec<ZooRow> = ran.into_iter().map(|r| r.row).collect();
    // Ranked rows first, then by Sharpe (the lab's order), ties by name.
    rows.sort_by(|a, b| {
        b.ranked
            .cmp(&a.ranked)
            .then(b.sharpe.total_cmp(&a.sharpe))
            .then(a.strategy.cmp(&b.strategy))
    });
    for (i, r) in rows.iter_mut().enumerate() {
        r.rank = i as u32 + 1;
    }
    out.rows = rows;
    out.notes = vec![
        format!(
            "Backtests on this machine's daily data from {from_s}: each strategy on its catalog default symbols, up to {max_configs} grid points (defaults first), rolling {IS_YEARS:.0}-year in-sample / {OOS_YEARS:.0}-year out-of-sample folds picking the best in-sample Sharpe; only out-of-sample years are scored (a train/test 70/30 split where the history is too short)."
        ),
        format!("DSR is deflated against the {} rows of this sweep, not the lab's.", out.rows.len()),
        "Single-symbol strategies are compared with holding that symbol, baskets with SPY.".into(),
        "Backtests do not guarantee live returns.".into(),
    ];
    out.finished = crate::now().max(now);
    Ok(out)
}

/// Intervals, PSR and DSR from each ranked row's full yearly folds; DSR against every row.
fn add_luck(ran: &mut [Ran]) {
    let srs: Vec<f64> = ran
        .iter()
        .filter(|r| r.row.ranked)
        .map(|r| r.row.sharpe)
        .collect();
    let var = if srs.len() > 1 {
        let m = srs.iter().sum::<f64>() / srs.len() as f64;
        srs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (srs.len() - 1) as f64
    } else {
        0.0
    };
    let trials = ran.len();
    for r in ran.iter_mut() {
        if r.yearly.len() < MIN_FULL_FOLDS {
            continue;
        }
        let key = format!("sweep|{}|{}", r.row.strategy, r.row.symbols.join("+"));
        if let Some((c, s)) =
            bootstrap_ci(&r.yearly, BOOT_DRAWS, seed_of(&key), bm_lab::ci::CI_DEFAULT)
        {
            r.row.cagr_lo = Some(c.lo);
            r.row.cagr_hi = Some(c.hi);
            r.row.sharpe_lo = Some(s.lo);
            r.row.sharpe_hi = Some(s.hi);
        }
        r.row.psr = psr(&r.yearly, 0.0);
        r.row.dsr = dsr(&r.yearly, var, trials);
        r.row.survives = r.row.dsr.is_some_and(|d| d >= DSR_PASS);
    }
}

// ------------------------------------------------------------------ live state

#[derive(Default)]
struct Live {
    running: bool,
    cancel: std::sync::Arc<AtomicBool>,
    started: Option<i64>,
    done: u32,
    total: u32,
    current: String,
    error: Option<String>,
}

/// One entry per app home (tests run several apps in one process).
static LIVE: Mutex<BTreeMap<PathBuf, Live>> = Mutex::new(BTreeMap::new());

fn live<R>(home: &Path, f: impl FnOnce(&mut Live) -> R) -> R {
    let mut m = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    f(m.entry(home.to_path_buf()).or_default())
}

pub fn status(home: &Path) -> SweepStatus {
    let last = latest(home).map(|s| s.summary());
    live(home, |l| SweepStatus {
        running: l.running,
        cancelling: l.running && l.cancel.load(Ordering::Relaxed),
        started: l.started,
        done: l.done,
        total: l.total,
        current: l.current.clone(),
        error: l.error.clone(),
        last,
    })
}

/// Ask the running sweep to stop. False when none runs.
pub fn cancel(home: &Path) -> bool {
    live(home, |l| {
        if l.running {
            l.cancel.store(true, Ordering::Relaxed);
        }
        l.running
    })
}

/// Run a sweep for `home` with `load`, tracking it in the live status, and save it.
pub fn run_tracked(
    home: &Path,
    spec: &CatalogSweepSpec,
    load: &Loader,
    now: i64,
) -> Result<CatalogSweep, String> {
    let flag = live(home, |l| {
        if l.running {
            return Err("a catalog sweep is already running: cancel it or wait".to_string());
        }
        *l = Live {
            running: true,
            started: Some(now),
            ..Live::default()
        };
        Ok(std::sync::Arc::clone(&l.cancel))
    })?;
    let total = if spec.strategies.is_empty() {
        catalog().len()
    } else {
        spec.strategies.len()
    } as u32;
    live(home, |l| l.total = total);
    let progress = |done: usize, current: &str| {
        live(home, |l| {
            l.done = done as u32;
            l.current = current.to_string();
        })
    };
    let out = run(spec, load, now, &flag, &progress).and_then(|s| save(home, &s).map(|_| s));
    live(home, |l| {
        l.running = false;
        l.current.clear();
        l.error = out.as_ref().err().cloned();
    });
    out
}

// ------------------------------------------------------------------ app

impl AppService {
    /// `catalog_sweep*` commands.
    pub(crate) fn sweep_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "catalog_sweep" => {
                let spec: CatalogSweepSpec = match a {
                    Value::Null => CatalogSweepSpec::default(),
                    v => serde_json::from_value(v.clone())
                        .map_err(|e| format!("catalog_sweep: {e}"))?,
                };
                let load = |s: &[String], r: &[String], from: i64, end: i64| {
                    self.load_history(s, r, from, end)
                };
                let s = run_tracked(&self.home, &spec, &load, crate::now())?;
                crate::to_value(s.summary())
            }
            "catalog_sweep_status" => crate::to_value(status(&self.home)),
            "catalog_sweep_cancel" => {
                let on = cancel(&self.home);
                Ok(serde_json::json!({ "cancelling": on }))
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zoo::{leaderboard_with, ZooFilter, ZooSource};

    const DAY: i64 = 86_400;

    fn home(tag: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("bm-sweep-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// Weekday bars from 2011-01-03 to `last` (days since epoch): a drifting wave, its phase
    /// and drift set per symbol; `^VIX` hovers near 18, `^IRX` at 2%.
    fn series(sym: &str, last: i64) -> Vec<Bar> {
        let seed = seed_of(sym) % 97;
        let first = clock::days_from_civil(2011, 1, 3);
        (first..=last)
            .filter(|d| (1..=5).contains(&(d + 4).rem_euclid(7)))
            .enumerate()
            .map(|(k, d)| {
                let x = k as f64;
                let p = match sym {
                    "^VIX" => 18.0 + 5.0 * (x * 0.03 + seed as f64).sin(),
                    "^IRX" => 2.0,
                    _ => {
                        (50.0 + seed as f64)
                            * (1.0 + 0.0003 * x)
                            * (1.0 + 0.08 * (x * 0.021 + seed as f64).sin())
                            * (1.0 + 0.01 * (x * 0.7).sin())
                    }
                };
                Bar {
                    t: d * DAY + 14 * 3600 + 30 * 60,
                    open: p,
                    high: p * 1.01,
                    low: p * 0.99,
                    close: p,
                    adj_close: p,
                    volume: 1e6,
                }
            })
            .collect()
    }

    type Data = HashMap<String, Vec<Bar>>;

    /// A loader with every symbol but `missing` (as `AppService::load_history` behaves).
    fn loader(
        missing: Vec<String>,
        last: i64,
    ) -> impl Fn(&[String], &[String], i64, i64) -> Result<Data, String> {
        move |syms: &[String], required: &[String], _from: i64, _end: i64| {
            let mut out = HashMap::new();
            for s in syms {
                if missing.contains(s) {
                    if required.contains(s) {
                        return Err(format!("no history for {s}"));
                    }
                    continue;
                }
                out.insert(s.clone(), series(s, last));
            }
            Ok(out)
        }
    }

    fn info(id: &str) -> StrategyInfo {
        catalog().into_iter().find(|i| i.id == id).unwrap()
    }

    #[test]
    fn samples_start_with_the_defaults_and_stay_capped() {
        let ctx = GridCtx {
            median_price: 400.0,
            n_symbols: 1,
        };
        let s = sample("golden_cross", ctx, 4);
        assert!(s[0].is_empty() && s.len() <= 4 && s.len() >= 2);
        assert_eq!(sample("golden_cross", ctx, 1).len(), 1);
        for i in catalog() {
            let s = sample(&i.id, ctx, MAX_CONFIGS as usize);
            assert!(!s.is_empty() && s.len() <= MAX_CONFIGS as usize, "{}", i.id);
        }
    }

    #[test]
    fn sweep_runs_saves_flags_puts_records_missing_data_and_merges_into_the_leaderboard() {
        let last = clock::days_from_civil(2024, 6, 28);
        let now = last * DAY + 22 * 3600;
        let stock = info("golden_cross");
        let put = info("cash_secured_put");
        assert!(bm_blend::uses_puts(&put.id));
        // A strategy whose first default symbol the others do not need: its data is missing.
        let used: Vec<String> = stock
            .required_symbols
            .iter()
            .chain(&put.required_symbols)
            .cloned()
            .chain(["SPY".into(), "^IRX".into(), "^VIX".into()])
            .collect();
        let gone = catalog()
            .into_iter()
            .find(|i| {
                !i.required_symbols.is_empty()
                    && i.required_symbols.iter().all(|s| !used.contains(s))
            })
            .expect("a strategy on other symbols");
        let missing = gone.required_symbols[0].clone();
        let spec = CatalogSweepSpec {
            from: "2012-01-03".into(),
            strategies: vec![stock.id.clone(), put.id.clone(), gone.id.clone()],
            max_configs: 3,
        };
        let h = home("run");
        let load = loader(vec![missing.clone()], last);
        let s = run_tracked(&h, &spec, &load, now).unwrap();

        // Two rows, one skip with its reason; the put row flagged; luck columns filled.
        assert_eq!(s.strategies, 3);
        assert_eq!(s.rows.len(), 2, "{:?}", s.skipped);
        assert_eq!(s.skipped.len(), 1);
        assert_eq!(s.skipped[0].strategy, gone.id);
        assert!(
            s.skipped[0].reason.contains(&missing),
            "{}",
            s.skipped[0].reason
        );
        assert!(!s.cancelled);
        assert!(s.backtests >= 3);
        assert_eq!(s.source, "app sweep, 2024-06-28");
        let row = |id: &str| s.rows.iter().find(|r| r.strategy == id).unwrap();
        assert!(row(&put.id).puts && !row(&stock.id).puts);
        assert!(row(&put.id).options);
        for r in &s.rows {
            assert_eq!(r.source, s.source);
            assert_eq!(r.symbols, info(&r.strategy).required_symbols);
            assert!(
                r.full_folds >= 5 && r.ranked,
                "{} has {} folds",
                r.strategy,
                r.full_folds
            );
            assert!(r.psr.is_some() && r.dsr.is_some() && r.cagr_lo.is_some());
            assert!(r.cagr.is_finite() && r.sharpe.is_finite() && r.max_dd >= 0.0);
            assert!((0.0..=1.0).contains(&r.hit_rate));
            assert!(r.first.starts_with("2015") && r.last.starts_with("2024"));
        }
        assert_eq!(s.rows.iter().map(|r| r.rank).collect::<Vec<_>>(), [1, 2]);

        // Saved under <home>/zoo/sweep, read back, shown in the status.
        let f = files(&h);
        assert_eq!(f.len(), 1);
        assert!(f[0].starts_with(dir(&h)));
        let back = latest(&h).unwrap();
        assert_eq!((back.id.as_str(), back.rows.len()), (s.id.as_str(), 2));
        assert_eq!(back.skipped, s.skipped);
        assert!(back
            .rows
            .iter()
            .zip(&s.rows)
            .all(|(a, b)| a.strategy == b.strategy
                && a.puts == b.puts
                && (a.sharpe - b.sharpe).abs() < 1e-9));
        let st = status(&h);
        assert!(!st.running && st.error.is_none());
        assert_eq!(st.last.as_ref().unwrap().rows, 2);
        assert_eq!(st.last.unwrap().skipped[0].strategy, gone.id);

        // The leaderboard merges the sweep with the lab's rows, each labelled by source.
        let lab = h.join("lab");
        std::fs::create_dir_all(&lab).unwrap();
        std::fs::write(
            lab.join("leaderboard.csv"),
            "rank,ranked,strategy,symbols,source,sharpe_annual,cagr,survives_dsr,dsr\n\
             1,true,macd,QQQ,index,1.2,0.12,true,0.97\n\
             2,true,rsi2,SPY,index,0.8,0.08,false,0.5\n",
        )
        .unwrap();
        let all = ZooFilter {
            hide_puts: false,
            limit: 0,
            ..ZooFilter::default()
        };
        let lb = leaderboard_with(Some(lab.clone()), &all, Some(&h)).unwrap();
        assert_eq!(
            (lb.total, lb.lab_rows, lb.sweep_rows, lb.matched),
            (4, 2, 2, 4)
        );
        assert_eq!(lb.rows[0].source, crate::zoo::LAB_SOURCE);
        assert_eq!(
            lb.rows.iter().map(|r| r.rank).collect::<Vec<_>>(),
            [1, 2, 3, 4],
            "sweep rows rank after the lab's"
        );
        assert_eq!(lb.sweep.as_ref().unwrap().id, s.id);
        let only = |source| {
            leaderboard_with(
                Some(lab.clone()),
                &ZooFilter {
                    source,
                    ..all.clone()
                },
                Some(&h),
            )
            .unwrap()
            .rows
        };
        assert!(only(ZooSource::Sweep).iter().all(|r| r.from_sweep()));
        assert_eq!(only(ZooSource::Sweep).len(), 2);
        assert!(only(ZooSource::Lab).iter().all(|r| !r.from_sweep()));
        assert_eq!(only(ZooSource::Lab).len(), 2);
        // Puts stay hidden by default, sweep rows included.
        let lb = leaderboard_with(Some(lab.clone()), &ZooFilter::default(), Some(&h)).unwrap();
        assert!(lb.rows.iter().all(|r| !r.puts) && lb.matched == 3);
        // Without the lab file the sweep still shows, and says why the lab rows are missing.
        let lb = leaderboard_with(Some(h.join("nope")), &all, Some(&h)).unwrap();
        assert_eq!((lb.total, lb.lab_rows), (2, 0));
        assert!(lb.lab_error.is_some());
        // A later sweep that found no data shows in the status but does not hide these rows.
        let empty = run(
            &CatalogSweepSpec {
                strategies: vec![gone.id.clone()],
                ..spec.clone()
            },
            &load,
            now + 60,
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert!(empty.rows.is_empty() && empty.skipped.len() == 1);
        save(&h, &empty).unwrap();
        assert_eq!(status(&h).last.unwrap().id, empty.id);
        let lb = leaderboard_with(Some(lab.clone()), &all, Some(&h)).unwrap();
        assert_eq!((lb.sweep_rows, lb.sweep.unwrap().id), (2, s.id.clone()));
        // Through the app's command.
        let app = AppService::open(&h).unwrap();
        let v = app
            .dispatch(
                "zoo_leaderboard",
                serde_json::json!({ "dir": lab.display().to_string(), "filter": { "source": "sweep", "hide_puts": false } }),
            )
            .unwrap();
        assert_eq!(v["matched"], 2);
        let st = app.dispatch("catalog_sweep_status", Value::Null).unwrap();
        assert_eq!(st["running"], false);
        assert_eq!(
            (st["last"]["rows"].as_u64(), &st["last"]["id"]),
            (Some(0), &serde_json::json!(empty.id))
        );
        assert_eq!(
            app.dispatch("catalog_sweep_cancel", Value::Null).unwrap()["cancelling"],
            false
        );
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn a_cancelled_sweep_keeps_what_finished_and_bad_specs_are_refused() {
        let last = clock::days_from_civil(2024, 6, 28);
        let now = last * DAY + 22 * 3600;
        let load = loader(Vec::new(), last);
        let spec = CatalogSweepSpec {
            from: "2012-01-03".into(),
            strategies: vec!["golden_cross".into(), "rsi2".into()],
            max_configs: 2,
        };
        // Cancelled as the second strategy starts: the first row is kept.
        let stop = AtomicBool::new(false);
        let s = run(&spec, &load, now, &stop, &|done, _| {
            if done == 1 {
                stop.store(true, Ordering::Relaxed);
            }
        })
        .unwrap();
        assert!(s.cancelled);
        assert_eq!(s.rows.len(), 1);
        assert_eq!(s.rows[0].strategy, "golden_cross");
        // Unknown strategies, bad dates, a window under a year.
        let no = AtomicBool::new(false);
        let bad = |spec: CatalogSweepSpec| run(&spec, &load, now, &no, &|_, _| {}).unwrap_err();
        assert!(bad(CatalogSweepSpec {
            strategies: vec!["nope".into()],
            ..spec.clone()
        })
        .contains("unknown strategy"));
        assert!(bad(CatalogSweepSpec {
            from: "2024-13-01".into(),
            ..spec.clone()
        })
        .contains("YYYY-MM-DD"));
        assert!(bad(CatalogSweepSpec {
            from: "2024-01-02".into(),
            ..spec.clone()
        })
        .contains("a year ago"));
        // Only one sweep per home at a time; cancel reaches the running one.
        let h = home("busy");
        live(&h, |l| l.running = true);
        assert!(run_tracked(&h, &spec, &load, now)
            .unwrap_err()
            .contains("already running"));
        assert!(cancel(&h));
        assert!(status(&h).cancelling);
        live(&h, |l| *l = Live::default());
        assert!(!cancel(&h));
        let _ = std::fs::remove_dir_all(&h);
    }
}
