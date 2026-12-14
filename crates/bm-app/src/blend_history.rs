//! Backtest history of every blend: one [`BlendRun`] JSON per run under
//! `<home>/blends/history/<blend id>/runs/<run id>.json`, with an `index.json` of summaries
//! (no curves) beside them so listing never reads the curves.
//!
//! Runs are recorded by the Blend tab's backtests (`App`), the blend search (`Search`, one run
//! per top candidate), research rounds (`Research`, through [`record`]) and lab imports
//! (`LabDaily` / `LabFolds`, through `import_lab_blends`). Each blend keeps its newest
//! [`MAX_RUNS`] runs. Deleting a blend keeps its history; `delete_blend_history` drops it.
//!
//! Unsaved blends are keyed until they are saved: a draft by its name ([`draft_key`]), a search
//! candidate by its content ([`search_key`], stable across ranks). Saving the blend moves those
//! runs to its real id ([`adopt`]).

use crate::blends::{load_blends, slug, write_blends, LOCK as BLENDS_LOCK};
use crate::{now, AppService};
use bm_backtest::{BacktestRequest, BacktestResult, Metrics};
use bm_blend::history::{BlendRun, RunSource};
use bm_blend::search::{Candidate, SleeveStat};
use bm_blend::Blend;
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use ts_rs::TS;

/// Runs kept per blend; older ones are dropped.
pub const MAX_RUNS: usize = 200;
/// Search candidates recorded per search (each is backtested once more for its curve).
pub const SEARCH_RUNS: usize = 10;
/// Serializes every change to the history files.
static LOCK: Mutex<()> = Mutex::new(());

/// One run without its curves, for lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct RunSummary {
    pub id: String,
    pub blend_id: String,
    pub blend_name: String,
    #[ts(type = "number")]
    pub at: i64,
    pub source: RunSource,
    /// "daily" or "yearly".
    pub bars: String,
    pub benchmark_symbol: String,
    #[ts(type = "number | null")]
    pub split_t: Option<i64>,
    #[ts(type = "number | null")]
    pub start_t: Option<i64>,
    #[ts(type = "number | null")]
    pub end_t: Option<i64>,
    pub metrics: Metrics,
    pub benchmark_metrics: Metrics,
    pub is_metrics: Option<Metrics>,
    pub oos_metrics: Option<Metrics>,
    pub synthetic_option_prices: bool,
    pub synthetic_data: bool,
    pub sleeves: u32,
}

/// One blend's history at a glance.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendRuns {
    pub blend_id: String,
    pub blend_name: String,
    /// The blend is among the saved blends (false: deleted, an unsaved draft or a search
    /// candidate).
    pub saved: bool,
    pub runs: u32,
    pub latest: Option<RunSummary>,
    /// Highest full-window Sharpe, test-data runs left out unless there is nothing else.
    pub best: Option<RunSummary>,
}

/// `blend_history`: every blend (saved ones first) and the runs asked for, newest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendHistory {
    pub blends: Vec<BlendRuns>,
    pub runs: Vec<RunSummary>,
}

/// A blend copied in by `import_lab_blends`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ImportedBlend {
    pub id: String,
    pub name: String,
    /// Its id in the lab's file (differs when a user blend already had it).
    pub from_id: String,
}

/// What `import_lab_blends` did.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LabImport {
    pub dir: String,
    pub added: Vec<ImportedBlend>,
    /// Already saved with the same content: left as they were.
    pub unchanged: Vec<String>,
    /// Replaced because `overwrite` was asked.
    pub replaced: Vec<String>,
    /// Files that were not valid blends, with why.
    pub skipped: Vec<String>,
    pub runs: u32,
    pub runs_skipped: Vec<String>,
}

// ------------------------------------------------------------------------------ paths and keys

fn root(home: &Path) -> PathBuf {
    home.join("blends").join("history")
}

/// A file-name-safe form of an id.
pub(crate) fn safe(id: &str) -> String {
    let s: String = id
        .trim()
        .chars()
        .take(120)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() || s.starts_with('.') {
        format!("x{s}")
    } else {
        s
    }
}

fn blend_dir(home: &Path, blend_id: &str) -> PathBuf {
    root(home).join(safe(blend_id))
}

fn run_path(dir: &Path, run_id: &str) -> PathBuf {
    dir.join("runs").join(format!("{}.json", safe(run_id)))
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn name_slug(name: &str) -> String {
    slug(name, &[]).chars().take(30).collect::<String>()
}

/// Where an unsaved draft's runs are kept until it is saved.
pub fn draft_key(name: &str) -> String {
    format!("unsaved-{}", name_slug(name.trim()))
}

fn content_hash(b: &Blend) -> String {
    let mut v = b.clone();
    let _ = v.validate();
    let s = serde_json::to_string(&(&v.symbols, &v.nodes)).unwrap_or_default();
    format!("{:012x}", fnv(&s) & 0xffff_ffff_ffff)
}

/// Where a search candidate's runs are kept: its name without the rank, and its content, so the
/// same candidate found again at another rank lands in the same place.
pub fn search_key(b: &Blend) -> String {
    let name = b.name.trim();
    let name = match name.split_once(": ") {
        Some((head, rest)) if head.starts_with("Search #") => rest,
        _ => name,
    };
    format!("search-{}-{}", name_slug(name), content_hash(b))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// A fresh run id: `<blend id>-<unix ms>`, made unique within the blend's directory.
fn new_run_id(home: &Path, blend_id: &str) -> String {
    let dir = blend_dir(home, blend_id);
    let base = format!("{}-{}", safe(blend_id), now_ms());
    let mut id = base.clone();
    let mut k = 2;
    while run_path(&dir, &id).exists() {
        id = format!("{base}-{k}");
        k += 1;
    }
    id
}

// ------------------------------------------------------------------------------ files

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write_json<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let s = serde_json::to_string(v).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn summary(r: &BlendRun) -> RunSummary {
    RunSummary {
        id: r.id.clone(),
        blend_id: r.blend_id.clone(),
        blend_name: r.blend_name.clone(),
        at: r.at,
        source: r.source,
        bars: r.bars.clone(),
        benchmark_symbol: r.benchmark_symbol.clone(),
        split_t: r.split_t,
        start_t: r.t.first().copied(),
        end_t: r.t.last().copied(),
        metrics: r.metrics.clone(),
        benchmark_metrics: r.benchmark_metrics.clone(),
        is_metrics: r.is_metrics.clone(),
        oos_metrics: r.oos_metrics.clone(),
        synthetic_option_prices: r.synthetic_option_prices,
        synthetic_data: r.synthetic_data,
        sleeves: r.sleeves.len() as u32,
    }
}

fn sort_newest(v: &mut [RunSummary]) {
    v.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.id.cmp(&a.id)));
}

/// Summaries of one blend directory: its index, rebuilt from the run files when missing.
fn load_index(dir: &Path) -> Vec<RunSummary> {
    if let Some(v) = read_json::<Vec<RunSummary>>(&dir.join("index.json")) {
        return v;
    }
    let mut v: Vec<RunSummary> = std::fs::read_dir(dir.join("runs"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| read_json::<BlendRun>(&e.path()))
        .map(|r| summary(&r))
        .collect();
    sort_newest(&mut v);
    v
}

fn blend_dirs(home: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    v.sort();
    v
}

/// JSON has no NaN: a non-finite number would make the file unreadable, so carry the last
/// point forward on curves and zero (or drop) metrics.
fn clean(run: &mut BlendRun) {
    for v in [&mut run.equity, &mut run.benchmark] {
        let mut last = 1.0;
        for x in v.iter_mut() {
            if x.is_finite() {
                last = *x;
            } else {
                *x = last;
            }
        }
    }
    let fix = |m: &mut Metrics| {
        for x in [
            &mut m.total_return,
            &mut m.cagr,
            &mut m.vol,
            &mut m.sharpe,
            &mut m.sortino,
            &mut m.max_drawdown,
            &mut m.calmar,
            &mut m.exposure,
        ] {
            if !x.is_finite() {
                *x = 0.0;
            }
        }
        m.win_rate = m.win_rate.filter(|x| x.is_finite());
        m.profit_factor = m.profit_factor.filter(|x| x.is_finite());
    };
    fix(&mut run.metrics);
    fix(&mut run.benchmark_metrics);
    for m in [&mut run.is_metrics, &mut run.oos_metrics]
        .into_iter()
        .flatten()
    {
        fix(m);
    }
    for s in run.sleeves.iter_mut() {
        if !s.weight.is_finite() {
            s.weight = 0.0;
        }
        if !s.contribution.is_finite() {
            s.contribution = 0.0;
        }
        if let Some(m) = s.alone.as_mut() {
            fix(m);
        }
    }
}

/// Save one run and trim its blend to [`MAX_RUNS`]. Caller holds [`LOCK`].
fn put(home: &Path, mut run: BlendRun) -> Result<String, String> {
    clean(&mut run);
    if run.blend_id.trim().is_empty() {
        return Err("a run needs a blend id".into());
    }
    if run.id.trim().is_empty() {
        run.id = new_run_id(home, &run.blend_id);
    }
    if run.blend_name.trim().is_empty() {
        run.blend_name = run.blend_id.clone();
    }
    if run.bars.is_empty() {
        run.bars = "daily".into();
    }
    let dir = blend_dir(home, &run.blend_id);
    // A run id lives in one blend only: a run moved to another blend leaves the old one.
    if let Some((other, _)) = find(home, &run.id) {
        if other != dir {
            remove_from(&other, &run.id)?;
        }
    }
    write_json(&run_path(&dir, &run.id), &run)?;
    let mut idx = load_index(&dir);
    idx.retain(|s| s.id != run.id);
    idx.push(summary(&run));
    sort_newest(&mut idx);
    for gone in idx.iter().skip(MAX_RUNS) {
        let _ = std::fs::remove_file(run_path(&dir, &gone.id));
    }
    idx.truncate(MAX_RUNS);
    write_json(&dir.join("index.json"), &idx)?;
    Ok(run.id)
}

// ------------------------------------------------------------------------------ public API

/// Save a run (for example a research round's blend test). An empty `id` gets
/// `<blend id>-<unix ms>`; a run with an id already saved is replaced.
pub fn record(home: &Path, run: &BlendRun) -> Result<(), String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    put(home, run.clone()).map(|_| ())
}

/// Every blend with history plus the `saved` ones, and the runs of `blend_id` (all runs when
/// `None`), newest first.
pub fn list(home: &Path, blend_id: Option<&str>, saved: &[Blend]) -> BlendHistory {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut groups: BTreeMap<String, Vec<RunSummary>> = BTreeMap::new();
    for dir in blend_dirs(home) {
        let idx = load_index(&dir);
        if let Some(first) = idx.first() {
            groups
                .entry(first.blend_id.clone())
                .or_default()
                .extend(idx);
        }
    }
    let mut blends = Vec::new();
    let mut seen = Vec::new();
    let entry = |id: &str, name: &str, saved: bool, runs: &[RunSummary]| {
        // Crash tests have no Sharpe to rank by: never the best run.
        let runs_ranked: Vec<&RunSummary> = runs
            .iter()
            .filter(|r| r.source != RunSource::Stress)
            .collect();
        let real: Vec<&RunSummary> = runs_ranked
            .iter()
            .copied()
            .filter(|r| !r.synthetic_data)
            .collect();
        let pool = if real.is_empty() { runs_ranked } else { real };
        let best = pool
            .into_iter()
            .filter(|r| r.metrics.sharpe.is_finite())
            .max_by(|a, b| a.metrics.sharpe.total_cmp(&b.metrics.sharpe))
            .cloned();
        BlendRuns {
            blend_id: id.to_string(),
            blend_name: name.to_string(),
            saved,
            runs: runs.len() as u32,
            latest: runs.first().cloned(),
            best,
        }
    };
    for b in saved {
        let runs = groups.get(&b.id).map(Vec::as_slice).unwrap_or(&[]);
        blends.push(entry(&b.id, &b.name, true, runs));
        seen.push(b.id.clone());
    }
    let mut others: Vec<BlendRuns> = groups
        .iter()
        .filter(|(id, _)| !seen.contains(id))
        .map(|(id, runs)| {
            let name = runs.first().map(|r| r.blend_name.as_str()).unwrap_or(id);
            entry(id, name, false, runs)
        })
        .collect();
    others.sort_by(|a, b| {
        let at = |x: &BlendRuns| x.latest.as_ref().map_or(0, |r| r.at);
        at(b).cmp(&at(a))
    });
    blends.extend(others);
    let mut runs: Vec<RunSummary> = match blend_id {
        Some(id) => groups.remove(id).unwrap_or_default(),
        None => groups.into_values().flatten().collect(),
    };
    sort_newest(&mut runs);
    BlendHistory { blends, runs }
}

fn find(home: &Path, id: &str) -> Option<(PathBuf, BlendRun)> {
    blend_dirs(home).into_iter().find_map(|dir| {
        let r: BlendRun = read_json(&run_path(&dir, id))?;
        (r.id == id).then_some((dir, r))
    })
}

/// One full run.
pub fn get(home: &Path, id: &str) -> Result<BlendRun, String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    find(home, id)
        .map(|(_, r)| r)
        .ok_or_else(|| format!("no run `{id}`"))
}

/// Delete one run.
pub fn delete_run(home: &Path, id: &str) -> Result<Value, String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, _) = find(home, id).ok_or_else(|| format!("no run `{id}`"))?;
    remove_from(&dir, id)?;
    Ok(json!({ "deleted": id }))
}

/// Remove run `id` from one blend directory (the directory goes when it empties).
fn remove_from(dir: &Path, id: &str) -> Result<(), String> {
    let mut idx = load_index(dir);
    std::fs::remove_file(run_path(dir, id)).map_err(|e| e.to_string())?;
    idx.retain(|s| s.id != id);
    if idx.is_empty() {
        let _ = std::fs::remove_dir_all(dir);
        Ok(())
    } else {
        write_json(&dir.join("index.json"), &idx)
    }
}

/// Delete every run of a blend; returns how many there were.
pub fn delete_blend_history(home: &Path, blend_id: &str) -> Result<u32, String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = blend_dir(home, blend_id);
    if !dir.is_dir() {
        return Ok(0);
    }
    let n = load_index(&dir).len() as u32;
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Move every run of `from` to `to` (caller holds [`LOCK`]).
fn rekey_locked(home: &Path, from: &str, to: &Blend) -> u32 {
    let dir = blend_dir(home, from);
    if from == to.id || !dir.is_dir() {
        return 0;
    }
    let mut n = 0;
    for s in load_index(&dir) {
        if let Some(mut r) = read_json::<BlendRun>(&run_path(&dir, &s.id)) {
            r.blend_id = to.id.clone();
            r.blend_name = to.name.clone();
            if put(home, r).is_ok() {
                n += 1;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    n
}

/// A blend was just saved under a new id: bring over the runs it had as an unsaved draft of the
/// same name and as a search candidate with the same content. Returns how many moved.
pub fn adopt(home: &Path, b: &Blend) -> u32 {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut n = rekey_locked(home, &draft_key(&b.name), b);
    let suffix = format!("-{}", content_hash(b));
    for dir in blend_dirs(home) {
        let name = dir
            .file_name()
            .map(|x| x.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.starts_with("search-") && name.ends_with(&suffix) {
            let from = load_index(&dir)
                .first()
                .map(|s| s.blend_id.clone())
                .unwrap_or(name);
            n += rekey_locked(home, &from, b);
        }
    }
    n
}

/// Runs of the blend search's top candidates, each backtested on the search's data for its
/// curve. `split_t` is the search's out-of-sample start.
pub(crate) fn record_search_runs(
    home: &Path,
    req: &BacktestRequest,
    candidates: &[Candidate],
    sleeves: &[SleeveStat],
    split_t: Option<i64>,
    data: &HashMap<String, Vec<Bar>>,
    at: i64,
) -> u32 {
    let mut n = 0;
    for c in candidates.iter().take(SEARCH_RUNS) {
        let mut b = c.blend.clone();
        b.id = search_key(&c.blend);
        let mut run = match bm_blend::backtest(&b, req, data) {
            Ok(r) => BlendRun::from_result(&b, &r, RunSource::Search, at),
            Err(e) => BlendRun {
                blend_id: b.id.clone(),
                blend_name: b.name.clone(),
                at,
                source: RunSource::Search,
                metrics: c.full.clone(),
                bars: "daily".into(),
                notes: vec![format!("No curve: the backtest failed ({e}).")],
                blend_json: serde_json::to_string(&b).unwrap_or_default(),
                ..Default::default()
            },
        };
        run.id = new_run_id(home, &b.id);
        run.split_t = split_t;
        run.is_metrics = Some(c.is.clone());
        run.oos_metrics = Some(c.oos.clone());
        for s in run.sleeves.iter_mut() {
            s.alone = sleeves
                .iter()
                .find(|x| x.sleeve.label() == s.label)
                .map(|x| x.full.clone());
        }
        run.notes.insert(
            0,
            format!(
                "Blend search rank #{}: in-sample score {:.2}, out-of-sample {:.2}{}.",
                c.rank,
                c.is_score,
                c.oos_score,
                if c.held_up { ", held up" } else { "" }
            ),
        );
        if record(home, &run).is_ok() {
            n += 1;
        }
    }
    n
}

/// `docs/lab/zoo` next to the working directory or the executable, or above either.
pub(crate) fn find_zoo() -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(d) = std::env::current_dir() {
        starts.push(d);
    }
    if let Ok(e) = std::env::current_exe() {
        if let Some(p) = e.parent() {
            starts.push(p.to_path_buf());
        }
    }
    starts.iter().find_map(|s| {
        s.ancestors()
            .map(|a| a.join("docs").join("lab").join("zoo"))
            .find(|p| p.is_dir())
    })
}

/// `.json` files under `dir`, one level of subdirectories included, sorted.
fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            for f in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                let f = f.path();
                if f.is_file() && f.extension().is_some_and(|x| x == "json") {
                    out.push(f);
                }
            }
        } else if p.extension().is_some_and(|x| x == "json") {
            out.push(p);
        }
    }
    out.sort();
    out
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|x| x.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn same_blend(a: &Blend, b: &Blend) -> bool {
    a.name == b.name
        && a.description == b.description
        && a.symbols == b.symbols
        && a.nodes == b.nodes
}

impl AppService {
    /// Record a backtest of `b` started by the user (source `App`). An unsaved blend's runs
    /// wait under its [`draft_key`]. Failing to record never fails the backtest.
    pub(crate) fn record_blend_backtest(&self, b: &Blend, r: &BacktestResult) {
        let mut keyed = b.clone();
        if keyed.id.trim().is_empty() {
            keyed.id = draft_key(&keyed.name);
        }
        let mut run = BlendRun::from_result(&keyed, r, RunSource::App, now());
        run.id = new_run_id(&self.home, &keyed.id);
        if b.id.trim().is_empty() {
            run.notes.push(
                "Unsaved draft when it ran; saving it under this name keeps this run.".into(),
            );
        }
        if let Err(e) = record(&self.home, &run) {
            eprintln!("blend history: {e}");
        }
    }

    /// Record the top candidates of a search in the background (each needs one more backtest
    /// for its curve), so the search returns at once.
    pub(crate) fn record_search(
        &self,
        req: &BacktestRequest,
        res: &bm_blend::search::SearchResult,
        data: HashMap<String, Vec<Bar>>,
    ) {
        let home = self.home.clone();
        let req = req.clone();
        let cands: Vec<Candidate> = res.candidates.iter().take(SEARCH_RUNS).cloned().collect();
        let sleeves = res.sleeves.clone();
        let split_t = res.split_date.parse::<i64>().ok();
        let at = now();
        std::thread::spawn(move || {
            record_search_runs(&home, &req, &cands, &sleeves, split_t, &data, at);
        });
    }

    /// The history with each blend's forward paper tracks (`blend_track`) first in its runs.
    /// A blend's `runs` count stays its backtests (the tracks are listed by `blend_tracks`).
    pub fn blend_history(&self, blend_id: Option<&str>) -> BlendHistory {
        let mut h = list(&self.home, blend_id, &self.blends());
        let mut runs: Vec<RunSummary> = crate::blend_track::runs(&self.home, blend_id)
            .iter()
            .map(summary)
            .collect();
        runs.append(&mut h.runs);
        h.runs = runs;
        h
    }

    pub fn blend_run(&self, id: &str) -> Result<BlendRun, String> {
        if id.starts_with(crate::blend_track::RUN_PREFIX) {
            return crate::blend_track::run_by_id(&self.home, id)
                .ok_or_else(|| format!("no run `{id}`"));
        }
        get(&self.home, id)
    }

    pub fn delete_blend_run(&self, id: &str) -> Result<Value, String> {
        if id.starts_with(crate::blend_track::RUN_PREFIX) {
            return Err("a forward paper track is append-only: turn tracking off to end it".into());
        }
        let out = delete_run(&self.home, id)?;
        crate::blend_stress::forget(&self.home, id);
        Ok(out)
    }

    /// Drop a blend's history (the blend itself, if saved, stays).
    pub fn delete_blend_history(&self, blend_id: &str) -> Result<Value, String> {
        let n = delete_blend_history(&self.home, blend_id)?;
        crate::blend_stress::forget_blend(&self.home, blend_id);
        Ok(json!({ "deleted": n, "blend_id": blend_id }))
    }

    /// Copy the lab's ready-made blends (`<dir>/blends/*.json`) into the user's blends and their
    /// runs (`<dir>/history/*.json`, one run or a list per file) into the history. Every blend is
    /// validated; invalid ones and their runs are skipped and reported. A user blend with the
    /// same id is kept (the lab's gets a suffixed id) unless `overwrite`; one with the same
    /// content is left alone. `dir` defaults to the repository's `docs/lab/zoo`.
    pub fn import_lab_blends(
        &self,
        dir: Option<PathBuf>,
        overwrite: bool,
    ) -> Result<LabImport, String> {
        let dir = match dir {
            Some(d) => d,
            None => find_zoo().ok_or(
                "docs/lab/zoo was not found next to the app; pass `dir` (the folder with blends/ and history/)",
            )?,
        };
        if !dir.is_dir() {
            return Err(format!("{} is not a folder", dir.display()));
        }
        let mut out = LabImport {
            dir: dir.display().to_string(),
            ..Default::default()
        };
        // Blend id in the lab's files -> id saved (None: skipped as invalid).
        let mut ids: HashMap<String, Option<String>> = HashMap::new();
        {
            let _g = BLENDS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut all = load_blends(&self.home);
            let mut changed = false;
            for f in json_files(&dir.join("blends")) {
                let name = file_name(&f);
                let mut b: Blend = match std::fs::read_to_string(&f)
                    .map_err(|e| e.to_string())
                    .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
                {
                    Ok(b) => b,
                    Err(e) => {
                        out.skipped.push(format!("{name}: {e}"));
                        continue;
                    }
                };
                let from = if b.id.trim().is_empty() {
                    f.file_stem()
                        .map(|x| x.to_string_lossy().to_string())
                        .unwrap_or_default()
                } else {
                    b.id.trim().to_string()
                };
                if let Err(e) = b.validate() {
                    out.skipped.push(format!("{name}: {e}"));
                    ids.insert(from, None);
                    continue;
                }
                b.updated = now();
                let base = safe(&from);
                match all.iter().position(|x| x.id == base) {
                    Some(i) if same_blend(&all[i], &b) => {
                        out.unchanged.push(base.clone());
                        ids.insert(from, Some(base));
                    }
                    Some(i) if overwrite => {
                        b.id = base.clone();
                        all[i] = b;
                        out.replaced.push(base.clone());
                        ids.insert(from, Some(base));
                        changed = true;
                    }
                    _ => {
                        // A user blend holds the id: reuse an earlier import with the same
                        // content, else take the first free `<id>-lab[-n]`.
                        let mut id = base.clone();
                        let mut k = 1;
                        let mut dup = false;
                        while let Some(x) = all.iter().find(|x| x.id == id) {
                            if id != base && same_blend(x, &b) {
                                dup = true;
                                break;
                            }
                            id = if k == 1 {
                                format!("{base}-lab")
                            } else {
                                format!("{base}-lab-{k}")
                            };
                            k += 1;
                        }
                        if dup {
                            out.unchanged.push(id.clone());
                        } else {
                            b.id = id.clone();
                            out.added.push(ImportedBlend {
                                id: id.clone(),
                                name: b.name.clone(),
                                from_id: from.clone(),
                            });
                            all.push(b);
                            changed = true;
                        }
                        ids.insert(from, Some(id));
                    }
                }
            }
            if changed {
                write_blends(&self.home, &all)?;
            }
        }
        let names: HashMap<String, String> = self
            .blends()
            .into_iter()
            .map(|b| (b.id.clone(), b.name.clone()))
            .collect();
        for f in json_files(&dir.join("history")) {
            let name = file_name(&f);
            let v: Value = match read_json(&f) {
                Some(v) => v,
                None => {
                    out.runs_skipped.push(format!("{name}: not JSON"));
                    continue;
                }
            };
            let items = match v {
                Value::Array(a) => a,
                v => vec![v],
            };
            for (k, item) in items.into_iter().enumerate() {
                let label = if k == 0 {
                    name.clone()
                } else {
                    format!("{name}[{k}]")
                };
                let mut run: BlendRun = match serde_json::from_value(item) {
                    Ok(r) => r,
                    Err(e) => {
                        out.runs_skipped.push(format!("{label}: {e}"));
                        continue;
                    }
                };
                match ids.get(&run.blend_id) {
                    Some(None) => {
                        out.runs_skipped
                            .push(format!("{label}: its blend `{}` is invalid", run.blend_id));
                        continue;
                    }
                    Some(Some(id)) => run.blend_id = id.clone(),
                    None => {}
                }
                if run.blend_id.trim().is_empty() {
                    out.runs_skipped.push(format!("{label}: no blend id"));
                    continue;
                }
                if run.t.len() != run.equity.len()
                    || (!run.benchmark.is_empty() && run.benchmark.len() != run.t.len())
                {
                    out.runs_skipped
                        .push(format!("{label}: curves and times differ in length"));
                    continue;
                }
                if let Some(n) = names.get(&run.blend_id) {
                    run.blend_name = n.clone();
                }
                if run.id.trim().is_empty() {
                    run.id = format!("{}-lab-{}", safe(&run.blend_id), k);
                }
                match record(&self.home, &run) {
                    Ok(()) => out.runs += 1,
                    Err(e) => out.runs_skipped.push(format!("{label}: {e}")),
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Backtest runs only: saved blends also list their forward paper track (`blend_track`).
    fn backtests(v: Vec<RunSummary>) -> Vec<RunSummary> {
        v.into_iter()
            .filter(|r| r.source != RunSource::Paper)
            .collect()
    }
    use bm_blend::alloc::RegimeSpec;
    use bm_blend::SleeveSpec;

    fn home(tag: &str) -> PathBuf {
        let h = std::env::temp_dir().join(format!("bm-hist-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        h
    }

    /// Daily bars: a rise, a fall and a recovery with a wiggle.
    fn series(n: usize, scale: f64, phase: f64) -> Vec<Bar> {
        (0..n)
            .map(|k| {
                let x = k as f64 / n as f64;
                let base = if x < 0.5 {
                    100.0 + 200.0 * x
                } else if x < 0.75 {
                    200.0 - 300.0 * (x - 0.5)
                } else {
                    125.0 + 400.0 * (x - 0.75)
                };
                let p = scale * base * (1.0 + 0.015 * (k as f64 * 0.7 + phase).sin());
                Bar {
                    t: 1_600_000_000 + k as i64 * 86_400,
                    open: p,
                    high: p * 1.005,
                    low: p * 0.995,
                    close: p,
                    adj_close: p,
                    volume: 1e6,
                }
            })
            .collect()
    }

    fn data(symbols: &[&str], n: usize) -> HashMap<String, Vec<Bar>> {
        symbols
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let bars = if *s == "^VIX" {
                    series(n, 0.1, 0.0)
                } else {
                    series(n, 1.0 + 0.1 * i as f64, i as f64)
                };
                (s.to_string(), bars)
            })
            .collect()
    }

    fn regime_blend(name: &str) -> Blend {
        RegimeSpec {
            name: name.into(),
            regime: "SPY".into(),
            sma: 50,
            vix_max: 0.0,
            risk_on: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
            risk_off: vec![],
            ..Default::default()
        }
        .blend()
        .unwrap()
    }

    fn run_of(blend_id: &str, id: &str, at: i64) -> BlendRun {
        BlendRun {
            id: id.into(),
            blend_id: blend_id.into(),
            blend_name: blend_id.into(),
            at,
            t: vec![1, 2],
            equity: vec![1.0, 1.1],
            benchmark: vec![1.0, 1.05],
            ..Default::default()
        }
    }

    #[test]
    fn a_backtest_is_recorded_and_moves_to_the_saved_id() {
        let h = home("bt");
        let app = AppService::open(&h).unwrap();
        let mut b = regime_blend("Trend QQQ");
        b.validate().unwrap();
        let bars = data(&["SPY", "QQQ"], 400);
        let req = BacktestRequest {
            initial_cash: 100_000.0,
            benchmark: Some("SPY".into()),
            ..Default::default()
        };
        let r = bm_blend::backtest(&b, &req, &bars).unwrap();
        // Unsaved: kept under the draft key.
        app.record_blend_backtest(&b, &r);
        let hist = app.blend_history(Some(&draft_key("Trend QQQ")));
        assert_eq!(hist.runs.len(), 1);
        let s = &hist.runs[0];
        assert_eq!(s.source, RunSource::App);
        assert!(s.split_t.is_none() && s.is_metrics.is_none() && s.oos_metrics.is_none());
        let full = app.blend_run(&s.id).unwrap();
        assert_eq!(full.t.len(), full.equity.len());
        assert!((full.equity[0] - 1.0).abs() < 1e-9 && (full.benchmark[0] - 1.0).abs() < 1e-9);
        assert!(
            !full.sleeves.is_empty(),
            "allocating runs list their strategies"
        );
        let entry = hist
            .blends
            .iter()
            .find(|x| x.blend_id == draft_key("Trend QQQ"))
            .unwrap();
        assert!(!entry.saved && entry.runs == 1 && entry.best.is_some());

        // Saving adopts the draft's runs; a second backtest goes straight to the real id.
        let saved = app.save_blend(b.clone()).unwrap();
        assert!(!saved.id.is_empty());
        app.record_blend_backtest(&saved, &r);
        let hist = app.blend_history(Some(&saved.id));
        assert_eq!(backtests(hist.runs.clone()).len(), 2);
        assert!(hist.runs.iter().all(|x| x.blend_id == saved.id));
        assert!(app
            .blend_history(Some(&draft_key("Trend QQQ")))
            .runs
            .is_empty());
        // The general history lists it once, saved.
        let all = app.dispatch("blend_history", json!({})).unwrap();
        let mine: Vec<&Value> = all["blends"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["blend_id"] == saved.id.as_str())
            .collect();
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0]["runs"], 2);
        assert_eq!(mine[0]["saved"], true);
        // Fetch and delete one run through dispatch.
        let id = backtests(hist.runs.clone())[0].id.clone();
        let one = app.dispatch("blend_run", json!({ "id": id })).unwrap();
        assert_eq!(one["id"], id.as_str());
        app.dispatch("delete_blend_run", json!({ "id": id }))
            .unwrap();
        assert_eq!(backtests(app.blend_history(Some(&saved.id)).runs).len(), 1);
        assert!(app.dispatch("blend_run", json!({ "id": id })).is_err());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn search_runs_carry_split_and_in_and_out_of_sample_metrics() {
        let h = home("search");
        let spec = bm_blend::search::SearchSpec {
            candidates: vec![
                SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
                SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
            ],
            defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
            max_sleeves: 2,
            smas: vec![0, 50],
            vix_max: vec![0.0],
            top: 3,
            request: BacktestRequest {
                initial_cash: 100_000.0,
                benchmark: Some("SPY".into()),
                ..Default::default()
            },
            ..Default::default()
        };
        let bars = data(&["SPY", "QQQ", "IWM", "TLT", "^VIX"], 400);
        let res = bm_blend::search::run(&spec, &bars).unwrap();
        assert!(!res.candidates.is_empty());
        let split = res.split_date.parse::<i64>().ok();
        let n = record_search_runs(
            &h,
            &spec.request,
            &res.candidates,
            &res.sleeves,
            split,
            &bars,
            1_700_000_000,
        );
        assert_eq!(n as usize, res.candidates.len().min(SEARCH_RUNS));
        let c = &res.candidates[0];
        let key = search_key(&c.blend);
        // Stable across ranks: renumbering the candidate keeps the key.
        let mut renamed = c.blend.clone();
        renamed.name = renamed.name.replacen("Search #1", "Search #7", 1);
        assert_eq!(search_key(&renamed), key);
        let hist = list(&h, Some(&key), &[]);
        assert_eq!(hist.runs.len(), 1);
        let s = &hist.runs[0];
        assert_eq!(s.source, RunSource::Search);
        assert_eq!(s.split_t, split);
        // Same numbers (JSON may move the last digit).
        let close = |a: &Option<Metrics>, b: &Metrics| {
            let a = a.as_ref().unwrap();
            (a.sharpe - b.sharpe).abs() < 1e-9 && (a.cagr - b.cagr).abs() < 1e-9
        };
        assert!(close(&s.is_metrics, &c.is) && close(&s.oos_metrics, &c.oos));
        let full = get(&h, &s.id).unwrap();
        assert!(full.equity.len() > 100);
        // Saving the candidate re-keys its runs to the saved id.
        let app = AppService::open(&h).unwrap();
        let saved = app.save_blend(c.blend.clone()).unwrap();
        let runs = backtests(app.blend_history(Some(&saved.id)).runs);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].split_t, split);
        assert!(list(&h, Some(&key), &[]).runs.is_empty());
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn each_blend_keeps_its_newest_runs_only() {
        let h = home("cap");
        for k in 0..(MAX_RUNS + 5) {
            record(&h, &run_of("capped", &format!("r{k:03}"), 1_000 + k as i64)).unwrap();
        }
        record(&h, &run_of("other", "o1", 5)).unwrap();
        let hist = list(&h, Some("capped"), &[]);
        assert_eq!(hist.runs.len(), MAX_RUNS);
        assert_eq!(hist.runs[0].id, format!("r{:03}", MAX_RUNS + 4));
        assert!(hist.runs.iter().all(|r| r.id.as_str() >= "r005"));
        assert!(get(&h, "r000").is_err(), "the oldest file is gone too");
        let files = std::fs::read_dir(blend_dir(&h, "capped").join("runs"))
            .unwrap()
            .count();
        assert_eq!(files, MAX_RUNS);
        // Recording the same id again replaces it.
        let mut again = run_of("other", "o1", 6);
        again.notes = vec!["second".into()];
        record(&h, &again).unwrap();
        assert_eq!(list(&h, Some("other"), &[]).runs.len(), 1);
        assert_eq!(get(&h, "o1").unwrap().notes, ["second"]);
        // A lost index is rebuilt from the run files.
        std::fs::remove_file(blend_dir(&h, "other").join("index.json")).unwrap();
        assert_eq!(list(&h, Some("other"), &[]).runs.len(), 1);
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn history_outlives_a_deleted_blend_until_it_is_deleted_too() {
        let h = home("del");
        let app = AppService::open(&h).unwrap();
        let saved = app.save_blend(regime_blend("Short lived")).unwrap();
        let mut r = run_of(&saved.id, "", 100);
        r.blend_name = saved.name.clone();
        record(&h, &r).unwrap();
        app.delete_blend(&saved.id).unwrap();
        let v = app.dispatch("blend_history", json!({})).unwrap();
        let e = v["blends"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["blend_id"] == saved.id.as_str())
            .expect("a deleted blend's history is still listed");
        assert_eq!(e["saved"], false);
        assert_eq!(e["blend_name"], "Short lived");
        assert_eq!(e["runs"], 1);
        let listed = v["runs"].as_array().unwrap();
        assert_eq!(listed.iter().filter(|r| r["source"] != "paper").count(), 1);
        let gone = app
            .dispatch("delete_blend_history", json!({ "blend_id": saved.id }))
            .unwrap();
        assert_eq!(gone["deleted"], 1);
        let v = app.dispatch("blend_history", json!({})).unwrap();
        // The forward paper track is append-only: it outlives both (ended).
        let left = v["runs"].as_array().unwrap();
        assert!(left.iter().all(|r| r["source"] == "paper"), "{left:?}");
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn lab_import_validates_suffixes_clashes_and_is_idempotent() {
        let h = home("lab");
        let zoo = h.join("zoo");
        std::fs::create_dir_all(zoo.join("blends")).unwrap();
        std::fs::create_dir_all(zoo.join("history")).unwrap();
        let app = AppService::open(&h).unwrap();
        // The user already has a blend with the lab's id `trend-qqq`.
        let mine = app.save_blend(regime_blend("Trend QQQ")).unwrap();
        assert_eq!(mine.id, "trend-qqq");
        let mut lab = regime_blend("Lab trend QQQ");
        lab.id = "trend-qqq".into();
        lab.description = "From the zoo".into();
        let mut fresh = regime_blend("Zoo fresh");
        fresh.id = "zoo-fresh".into();
        let mut bad = regime_blend("Bad");
        bad.id = "zoo-bad".into();
        bad.symbols = vec![];
        for (f, b) in [
            ("trend-qqq", &lab),
            ("zoo-fresh", &fresh),
            ("zoo-bad", &bad),
        ] {
            std::fs::write(
                zoo.join("blends").join(format!("{f}.json")),
                serde_json::to_string(b).unwrap(),
            )
            .unwrap();
        }
        std::fs::write(zoo.join("blends").join("broken.json"), "{not json").unwrap();
        let mut r1 = run_of("trend-qqq", "trend-qqq-folds", 10);
        r1.source = RunSource::LabFolds;
        r1.bars = "yearly".into();
        let mut r2 = run_of("zoo-fresh", "zoo-fresh-daily", 11);
        r2.source = RunSource::LabDaily;
        r2.synthetic_data = true;
        let r3 = run_of("zoo-bad", "zoo-bad-1", 12);
        std::fs::write(
            zoo.join("history").join("runs.json"),
            serde_json::to_string(&vec![r1, r2]).unwrap(),
        )
        .unwrap();
        std::fs::write(
            zoo.join("history").join("bad.json"),
            serde_json::to_string(&r3).unwrap(),
        )
        .unwrap();

        let v = app
            .dispatch(
                "import_lab_blends",
                json!({ "dir": zoo.display().to_string() }),
            )
            .unwrap();
        let out: LabImport = serde_json::from_value(v).unwrap();
        let added: Vec<(&str, &str)> = out
            .added
            .iter()
            .map(|a| (a.id.as_str(), a.from_id.as_str()))
            .collect();
        assert_eq!(
            added,
            [("trend-qqq-lab", "trend-qqq"), ("zoo-fresh", "zoo-fresh")]
        );
        assert_eq!(out.skipped.len(), 2, "{:?}", out.skipped);
        assert!(out.skipped.iter().any(|s| s.starts_with("zoo-bad.json")));
        assert!(out.skipped.iter().any(|s| s.starts_with("broken.json")));
        assert_eq!(out.runs, 2);
        assert_eq!(out.runs_skipped.len(), 1, "{:?}", out.runs_skipped);
        // The user's blend is untouched; the lab's run went to the suffixed copy.
        assert_eq!(app.blend("trend-qqq").unwrap().name, "Trend QQQ");
        assert_eq!(app.blend("trend-qqq-lab").unwrap().name, "Lab trend QQQ");
        assert!(app.blend("zoo-bad").is_err());
        let runs = app.blend_history(Some("trend-qqq-lab")).runs;
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].source, RunSource::LabFolds);
        assert_eq!(runs[0].bars, "yearly");
        assert_eq!(runs[0].blend_name, "Lab trend QQQ");
        assert!(backtests(app.blend_history(Some("trend-qqq")).runs).is_empty());
        let fresh_runs = app.blend_history(Some("zoo-fresh"));
        assert!(fresh_runs.runs[0].synthetic_data);

        // Importing again adds nothing new.
        let n = app.blends().len();
        let again = app.import_lab_blends(Some(zoo.clone()), false).unwrap();
        assert!(again.added.is_empty(), "{:?}", again.added);
        assert_eq!(again.unchanged.len(), 2);
        assert_eq!(app.blends().len(), n);
        assert_eq!(app.blend_history(Some("trend-qqq-lab")).runs.len(), 1);
        // Overwrite replaces the user's blend when asked.
        let o = app.import_lab_blends(Some(zoo.clone()), true).unwrap();
        assert_eq!(o.replaced, ["trend-qqq"]);
        assert_eq!(app.blend("trend-qqq").unwrap().name, "Lab trend QQQ");
        let _ = std::fs::remove_dir_all(&h);
    }
}
