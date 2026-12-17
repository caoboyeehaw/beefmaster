//! Forward paper track of every saved blend: out-of-sample evidence built close by close from
//! the day a blend is saved, which no later edit can touch.
//!
//! After each US close (the `blend_track` feed, data only, no Claude calls) every tracked blend
//! decides from bars up to that close exactly as the live check (`blend_eval`) does: a tree blend
//! walks each symbol, an allocating blend reads its regime symbol (and, when it re-weights or
//! guards its drawdown, simulates the last two years as `alloc::live` does). At the next close
//! the ledger books that decision's return over the day: target weights times each symbol's
//! adjusted close-to-close return (tree blends) or each strategy's own return from a short
//! trailing backtest of it (allocating blends), cash at the engine's T-bill yield, minus
//! `slippage + commission` basis points on every weight change. Weights drift with returns
//! between changes, as in the backtests.
//!
//! The ledger is `<home>/blends/track/<blend id>.jsonl`, append-only: a `start` line (the blend's
//! JSON as saved), one `day` line per close, an `end` line when the blend is edited, deleted or
//! tracking is turned off. Past lines are never rewritten. A track is keyed by a hash of the
//! blend's symbols and tree, so every line belongs to one exact blend; an edit ends it and starts
//! a new one (a rename keeps it). This is a ledger, not orders: nothing here calls the broker.

use crate::blends::{
    backtest_symbols, decision_text, live_traces, LIVE_DAYS, LIVE_SIM_DAYS, WARMUP_DAYS,
};
use crate::{clock, feeds, now, to_value, AppService};
use bm_backtest::{BacktestRequest, Metrics};
use bm_blend::alloc::{self, Frame};
use bm_blend::history::{BlendRun, RunSource};
use bm_blend::{Blend, SleeveSpec};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use ts_rs::TS;

/// Days a track needs before its metrics are shown.
pub const MIN_DAYS: usize = 20;
/// Wait this long after the 16:00 New York close before booking it (quotes are delayed).
pub const CLOSE_DELAY_SECS: i64 = 30 * 60;
/// Trailing window (calendar days) of the backtest each strategy's daily return is read from.
pub const RETURN_WINDOW_DAYS: i64 = 150;
/// Prefix of a track's run id in the backtest history (`paper:<blend id>:<track>`).
pub const RUN_PREFIX: &str = "paper:";
const BENCH: &str = "SPY";
const DAY: i64 = 86_400;

/// Serializes every change to the track files.
static LOCK: Mutex<()> = Mutex::new(());
/// Homes whose feed run is in progress (one at a time per home).
static RUNNING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

// ------------------------------------------------------------------------------ types

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum TrackLineKind {
    /// Tracking began: the blend as saved.
    #[default]
    Start,
    /// One close booked.
    Day,
    /// The track ended (edit, delete, turned off).
    End,
}

/// One holding: a symbol (tree blends) or a strategy (allocating blends).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct TrackWeight {
    /// The symbol, or the strategy's `SleeveSpec::key`.
    pub key: String,
    pub label: String,
    /// Share of the blend's equity after this close (drifted, or just set).
    pub weight: f64,
    /// Share last set by a decision (allocating blends trade only when it changes).
    pub target: f64,
}

/// One line of the ledger.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct TrackLine {
    pub kind: TrackLineKind,
    /// Track id: a hash of the blend's symbols and tree (`-2`, `-3` when the same content is
    /// tracked again).
    pub track: String,
    pub blend_id: String,
    pub blend_name: String,
    /// When the line was written (unix seconds).
    #[ts(type = "number")]
    pub at: i64,
    /// Close date `YYYY-MM-DD` (day lines).
    pub date: String,
    /// Bar time of the close (day lines).
    #[ts(type = "number")]
    pub t: i64,
    /// What the blend decided at this close.
    pub decision: String,
    pub weights: Vec<TrackWeight>,
    /// Return since the previous close, after this close's costs.
    pub day_return: f64,
    /// Cost paid at this close, as a fraction of equity.
    pub cost: f64,
    /// Weight moved at this close (sum of absolute changes).
    pub turnover: f64,
    /// Growth of 1 since the track's first close.
    pub equity: f64,
    /// SPY's growth of 1 over the same closes.
    pub benchmark: f64,
    /// Annual cash yield used for the day (as the engine reads `^IRX`).
    pub rf: f64,
    pub note: String,
    /// The blend as saved (start lines).
    pub blend_json: String,
}

/// One track at a glance.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct TrackSummary {
    pub blend_id: String,
    pub blend_name: String,
    pub track: String,
    /// Its id in the backtest history (`blend_run`).
    pub run_id: String,
    /// Tracking is on for the blend.
    pub on: bool,
    /// Still recording (not ended).
    pub open: bool,
    #[ts(type = "number")]
    pub started_at: i64,
    /// New York date tracking began.
    pub start_date: String,
    /// Closes booked.
    pub days: u32,
    pub first_date: String,
    pub last_date: String,
    pub equity: f64,
    pub total_return: f64,
    pub benchmark_return: f64,
    pub last_decision: String,
    #[ts(type = "number | null")]
    pub ended_at: Option<i64>,
    pub end_reason: String,
}

/// `blend_track {blend_id}`: every track of a blend and the whole ledger.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackLedger {
    pub blend_id: String,
    pub on: bool,
    pub tracks: Vec<TrackSummary>,
    pub lines: Vec<TrackLine>,
}

/// Last run of the feed (`<home>/blends/track/feed.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct FeedStatus {
    #[ts(type = "number | null")]
    pub last_run: Option<i64>,
    pub last_error: Option<String>,
    /// Lines the last run wrote.
    pub lines: u32,
    /// Tracks open after it.
    pub open: u32,
}

/// One track read back from the ledger.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Track {
    pub id: String,
    pub start: TrackLine,
    pub days: Vec<TrackLine>,
    pub end: Option<TrackLine>,
}

impl Track {
    fn blend(&self) -> Result<Blend, String> {
        serde_json::from_str(&self.start.blend_json)
            .map_err(|e| format!("track {}: stored blend unreadable: {e}", self.id))
    }
}

/// Loads daily bars: `(symbols, required, from, end)`.
pub type Loader<'a> =
    dyn Fn(&[String], &[String], i64, i64) -> Result<HashMap<String, Vec<Bar>>, String> + 'a;

// ------------------------------------------------------------------------------ files

fn dir(home: &Path) -> PathBuf {
    home.join("blends").join("track")
}

fn safe(id: &str) -> String {
    let s: String = id
        .trim()
        .chars()
        .take(120)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() {
        "x".into()
    } else {
        s
    }
}

pub fn ledger_path(home: &Path, blend_id: &str) -> PathBuf {
    dir(home).join(format!("{}.jsonl", safe(blend_id)))
}

fn settings_path(home: &Path) -> PathBuf {
    dir(home).join("settings.json")
}

fn feed_path(home: &Path) -> PathBuf {
    dir(home).join("feed.json")
}

fn read_settings(home: &Path) -> BTreeMap<String, bool> {
    std::fs::read_to_string(settings_path(home))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Tracking is on unless turned off for this blend.
pub fn is_on(home: &Path, blend_id: &str) -> bool {
    read_settings(home).get(blend_id).copied().unwrap_or(true)
}

fn write_small(path: &Path, text: &str) -> Result<(), String> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn feed_status(home: &Path) -> FeedStatus {
    std::fs::read_to_string(feed_path(home))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn finite(l: &TrackLine) -> bool {
    [
        l.day_return,
        l.cost,
        l.turnover,
        l.equity,
        l.benchmark,
        l.rf,
    ]
    .iter()
    .chain(l.weights.iter().flat_map(|w| [&w.weight, &w.target]))
    .all(|x| x.is_finite())
}

/// Append lines to a blend's ledger. Never rewrites: the file is opened for appending only (a
/// torn last line from a crash is closed with a newline first and then skipped on reading).
fn append(home: &Path, blend_id: &str, lines: &[TrackLine]) -> Result<(), String> {
    if lines.is_empty() {
        return Ok(());
    }
    if let Some(bad) = lines.iter().find(|l| !finite(l)) {
        return Err(format!("not finite on {}: nothing written", bad.date));
    }
    let path = ledger_path(home, blend_id);
    std::fs::create_dir_all(dir(home)).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .read(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    let mut text = String::new();
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    if len > 0 {
        let mut last = [0u8; 1];
        f.seek(SeekFrom::Start(len - 1))
            .and_then(|_| f.read_exact(&mut last))
            .map_err(|e| e.to_string())?;
        if last[0] != b'\n' {
            text.push('\n');
        }
    }
    for l in lines {
        text.push_str(&serde_json::to_string(l).map_err(|e| e.to_string())?);
        text.push('\n');
    }
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    f.sync_data().map_err(|e| e.to_string())
}

/// Every readable line of a blend's ledger, in order.
pub fn read_lines(home: &Path, blend_id: &str) -> Vec<TrackLine> {
    std::fs::read_to_string(ledger_path(home, blend_id))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

/// The ledger grouped into tracks, oldest first.
pub fn tracks(lines: &[TrackLine]) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for l in lines {
        match l.kind {
            TrackLineKind::Start => out.push(Track {
                id: l.track.clone(),
                start: l.clone(),
                ..Default::default()
            }),
            TrackLineKind::Day => {
                if let Some(t) = out
                    .iter_mut()
                    .rev()
                    .find(|t| t.id == l.track && t.end.is_none())
                {
                    t.days.push(l.clone());
                }
            }
            TrackLineKind::End => {
                if let Some(t) = out
                    .iter_mut()
                    .rev()
                    .find(|t| t.id == l.track && t.end.is_none())
                {
                    t.end = Some(l.clone());
                }
            }
        }
    }
    out
}

fn open_track(home: &Path, blend_id: &str) -> Option<Track> {
    tracks(&read_lines(home, blend_id))
        .into_iter()
        .rev()
        .find(|t| t.end.is_none())
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Hash of what decides a blend's trades: its symbols and tree. A rename or a new description
/// keeps the track; any change to symbols, conditions, actions or strategies ends it. Unset
/// (null) fields are left out, so a later version that adds an optional field does not end every
/// track.
pub fn content_hash(b: &Blend) -> String {
    fn strip(v: &mut Value) {
        match v {
            Value::Object(m) => {
                m.retain(|_, x| !x.is_null());
                m.values_mut().for_each(strip);
            }
            Value::Array(a) => a.iter_mut().for_each(strip),
            _ => {}
        }
    }
    let mut v = serde_json::to_value((&b.symbols, &b.nodes)).unwrap_or(Value::Null);
    strip(&mut v);
    // serde_json objects keep keys sorted, so equal content always prints the same.
    format!("{:012x}", fnv(&v.to_string()) & 0xffff_ffff_ffff)
}

/// The hash part of a track id.
fn hash_of(track: &str) -> &str {
    track.split('-').next().unwrap_or(track)
}

fn start_line(b: &Blend, track: String, at: i64) -> TrackLine {
    TrackLine {
        kind: TrackLineKind::Start,
        track,
        blend_id: b.id.clone(),
        blend_name: b.name.clone(),
        at,
        equity: 1.0,
        benchmark: 1.0,
        note: format!(
            "forward paper track started {} (New York); first close booked is the first after this",
            clock::ny_date(at)
        ),
        blend_json: serde_json::to_string(b).unwrap_or_default(),
        ..Default::default()
    }
}

fn end_line(t: &Track, at: i64, why: &str) -> TrackLine {
    let last = t.days.last();
    TrackLine {
        kind: TrackLineKind::End,
        track: t.id.clone(),
        blend_id: t.start.blend_id.clone(),
        blend_name: t.start.blend_name.clone(),
        at,
        equity: last.map_or(1.0, |l| l.equity),
        benchmark: last.map_or(1.0, |l| l.benchmark),
        note: why.to_string(),
        ..Default::default()
    }
}

/// A fresh track id for `b`: its hash, suffixed when that content was tracked before.
fn new_track_id(b: &Blend, past: &[Track]) -> String {
    let h = content_hash(b);
    let mut id = h.clone();
    let mut n = 2;
    while past.iter().any(|t| t.id == id) {
        id = format!("{h}-{n}");
        n += 1;
    }
    id
}

/// Make the ledger match the blend as saved: end an open track whose content differs and start
/// one when tracking is on and none is open. Caller holds [`LOCK`].
fn ensure(home: &Path, b: &Blend, at: i64) -> Result<(), String> {
    if b.id.trim().is_empty() {
        return Ok(());
    }
    let all = tracks(&read_lines(home, &b.id));
    let open = all.iter().rev().find(|t| t.end.is_none());
    let on = is_on(home, &b.id);
    let hash = content_hash(b);
    let mut out = Vec::new();
    match open {
        Some(t) if hash_of(&t.id) == hash && on => return Ok(()),
        Some(t) if !on => out.push(end_line(t, at, "tracking turned off")),
        Some(t) => out.push(end_line(t, at, "blend edited: a new track started")),
        None => {}
    }
    if on {
        out.push(start_line(b, new_track_id(b, &all), at));
    }
    append(home, &b.id, &out)
}

/// `save_blend` hook: a new blend starts its track (when on); an edit ends the old one and
/// starts a new one. Failing to write never fails the save.
pub fn on_save(home: &Path, b: &Blend, at: i64) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(e) = ensure(home, b, at) {
        eprintln!("blend track: {e}");
    }
}

/// `delete_blend` hook: its open track ends; the ledger stays.
pub fn on_delete(home: &Path, blend_id: &str, at: i64) {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(t) = open_track(home, blend_id) {
        if let Err(e) = append(home, blend_id, &[end_line(&t, at, "blend deleted")]) {
            eprintln!("blend track: {e}");
        }
    }
}

/// Turn tracking of a saved blend on or off. Off ends the open track; on starts a new one now.
pub fn set_on(home: &Path, b: &Blend, on: bool, at: i64) -> Result<(), String> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = read_settings(home);
    s.insert(b.id.clone(), on);
    let text = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    write_small(&settings_path(home), &text)?;
    ensure(home, b, at)
}

// ------------------------------------------------------------------------------ booking

fn day_of(t: i64) -> i64 {
    t.div_euclid(DAY)
}

fn date_of(day: i64) -> String {
    let (y, m, d) = bm_backtest::indicators::civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// 16:00 New York on a trading day, in unix seconds.
pub fn close_time(day: i64) -> i64 {
    let noon = day * DAY + 17 * 3600;
    day * DAY + 16 * 3600 - clock::ny_offset(noon)
}

/// Bars of every series up to the end of `day` (and from `from`, when given).
fn upto(
    data: &HashMap<String, Vec<Bar>>,
    day: i64,
    from: Option<i64>,
) -> HashMap<String, Vec<Bar>> {
    data.iter()
        .map(|(s, v)| {
            let kept: Vec<Bar> = v
                .iter()
                .filter(|b| day_of(b.t) <= day && from.is_none_or(|f| b.t >= f))
                .cloned()
                .collect();
            (s.clone(), kept)
        })
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// Adjusted close of `sym` at its last valid bar on or before `day`.
fn adj_at(data: &HashMap<String, Vec<Bar>>, sym: &str, day: i64) -> Option<f64> {
    data.get(sym)?
        .iter()
        .filter(|b| day_of(b.t) <= day && b.adj_close.is_finite() && b.adj_close > 0.0)
        .max_by_key(|b| b.t)
        .map(|b| b.adj_close)
}

/// Trading closes of the regime symbol (valid adjusted bars), sorted: day -> bar time.
fn calendar(data: &HashMap<String, Vec<Bar>>, regime: &str) -> BTreeMap<i64, i64> {
    data.get(regime)
        .map(|v| {
            v.iter()
                .filter(|b| {
                    [b.high, b.low, b.close, b.adj_close]
                        .iter()
                        .all(|x| x.is_finite() && *x > 0.0)
                })
                .map(|b| (day_of(b.t), b.t))
                .collect()
        })
        .unwrap_or_default()
}

fn request(start: i64, end: i64) -> BacktestRequest {
    BacktestRequest {
        start: Some(start),
        end: Some(end),
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

/// What a blend decided at one close: per holding, the new target share (`None` = keep), and
/// whether an unchanged split is traded back to target (a scheduled rebalance).
struct Decided {
    targets: Vec<Option<f64>>,
    rebalance: bool,
    text: String,
}

/// The holdings of a blend: (key, label) per symbol or strategy.
fn holdings(b: &Blend) -> Vec<(String, String)> {
    if b.is_allocator() {
        b.sleeves().iter().map(|s| (s.key(), s.label())).collect()
    } else {
        b.symbols.iter().map(|s| (s.clone(), s.clone())).collect()
    }
}

/// The blend's decision at the close of `day`, from bars up to it only, as `blend_eval` decides
/// live. `data` already ends at `day`.
fn decide(b: &Blend, data: &HashMap<String, Vec<Bar>>, day: i64) -> Result<Decided, String> {
    let end = day * DAY + DAY - 1;
    if b.is_allocator() && b.is_dynamic() {
        let start = end - LIVE_SIM_DAYS * DAY;
        let run = alloc::run(b, &request(start, end), data)?;
        let last = run.frame.len() - 1;
        if day_of(run.frame.t(last)) != day {
            return Err(format!("{} has no bar on {}", b.symbols[0], date_of(day)));
        }
        let st = &run.sim.state;
        let rebalance = st.last_set == Some(last);
        let (targets, text) = match st.held {
            None => (
                vec![None; run.sleeves.len()],
                "no split decided in the live window yet (keep)".to_string(),
            ),
            Some(node) => {
                let split: Vec<SleeveSpec> = run
                    .sleeves
                    .iter()
                    .zip(&st.target)
                    .filter(|(_, w)| **w > 1e-9)
                    .map(|(s, w)| SleeveSpec {
                        weight: *w,
                        ..s.clone()
                    })
                    .collect();
                let name = node.map_or("cash".to_string(), |i| {
                    format!("`{}`", run.plan.nodes[i].id)
                });
                let mut text = format!("{name}: {}", bm_blend::alloc_text(&split));
                if st.tripped {
                    text.push_str(" (drawdown guard tripped)");
                }
                if rebalance {
                    text.push_str(" (set at this close)");
                }
                (st.target.iter().map(|w| Some(*w)).collect(), text)
            }
        };
        return Ok(Decided {
            targets,
            rebalance,
            text,
        });
    }
    let live = upto(data, day, Some(end - LIVE_DAYS * DAY));
    let traces = live_traces(b, &live);
    if b.is_allocator() {
        let t = traces.first().ok_or("no regime symbol")?;
        let sleeves = b.sleeves();
        let targets = match alloc::decision(t, &sleeves) {
            Some(w) => w.into_iter().map(Some).collect(),
            None => vec![None; sleeves.len()],
        };
        return Ok(Decided {
            targets,
            rebalance: false,
            text: decision_text(t),
        });
    }
    let text = traces
        .iter()
        .map(|t| format!("{}: {}", t.symbol, decision_text(t)))
        .collect::<Vec<_>>()
        .join("; ");
    Ok(Decided {
        targets: traces.iter().map(|t| t.target).collect(),
        rebalance: false,
        text,
    })
}

/// Book the close of `day` after `prev` (or the track's first close when `None`): the return of
/// the weights set at the previous close, then this close's decision and its cost. `data` ends
/// at `day`.
fn book(
    b: &Blend,
    prev: Option<&TrackLine>,
    data: &HashMap<String, Vec<Bar>>,
    day: i64,
    bar_t: i64,
) -> Result<TrackLine, String> {
    let base = BacktestRequest::default();
    let cost_bps = base.slippage_bps + base.commission_bps;
    let keys = holdings(b);
    let lookup = |k: &str| {
        prev.and_then(|p| p.weights.iter().find(|w| w.key == k))
            .map_or((0.0, 0.0), |w| (w.weight, w.target))
    };
    let held: Vec<f64> = keys.iter().map(|(k, _)| lookup(k).0).collect();
    let mut targets: Vec<f64> = keys.iter().map(|(k, _)| lookup(k).1).collect();
    let mut notes: Vec<String> = Vec::new();
    // Growth since the previous close: each holding, cash and the benchmark.
    let (gross, drift, rf, bench) = match prev {
        None => (1.0, held.clone(), 0.0, 1.0),
        Some(p) => {
            let prev_day = day_of(p.t);
            let end = day * DAY + DAY - 1;
            let req = request(end - RETURN_WINDOW_DAYS * DAY, end);
            let f = Frame::new(b, &req, data)?;
            let k = f.len() - 1;
            if k == 0 || day_of(f.t(k)) != day {
                return Err(format!("{} has no bar on {}", b.symbols[0], date_of(day)));
            }
            if day_of(f.t(k - 1)) != prev_day {
                notes.push(format!(
                    "previous close in the data is {}, the ledger's is {}",
                    date_of(day_of(f.t(k - 1))),
                    p.date
                ));
            }
            let rf = f.rf()[k - 1];
            let cash = 1.0 + rf / 252.0;
            let growth: Vec<f64> = if b.is_allocator() {
                let mut g = Vec::new();
                for s in b.sleeves() {
                    let r = bm_backtest::run(&s.request(&req), data)
                        .map_err(|e| format!("{}: {e}", s.label()))?;
                    g.push(f.ratios(&r)[k]);
                }
                g
            } else {
                keys.iter()
                    .map(|(sym, _)| {
                        let fresh = data
                            .get(sym)
                            .is_some_and(|v| v.iter().any(|b| day_of(b.t) == day));
                        if !fresh {
                            notes.push(format!("{sym}: no price on this close, held at its last"));
                        }
                        match (adj_at(data, sym, prev_day), adj_at(data, sym, day)) {
                            (Some(a), Some(z)) => z / a,
                            _ => 1.0,
                        }
                    })
                    .collect()
            };
            let invested: f64 = held.iter().sum();
            let gross =
                held.iter().zip(&growth).map(|(w, g)| w * g).sum::<f64>() + (1.0 - invested) * cash;
            let drift: Vec<f64> = held
                .iter()
                .zip(&growth)
                .map(|(w, g)| if gross > 0.0 { w * g / gross } else { 0.0 })
                .collect();
            let bench = match (adj_at(data, BENCH, prev_day), adj_at(data, BENCH, day)) {
                (Some(a), Some(z)) => p.benchmark * z / a,
                _ => p.benchmark,
            };
            (gross, drift, rf, bench)
        }
    };
    let d = decide(b, data, day)?;
    let mut now_w = drift.clone();
    if b.is_allocator() {
        let split: Option<Vec<f64>> = d
            .targets
            .iter()
            .all(Option::is_some)
            .then(|| d.targets.iter().map(|x| x.unwrap_or(0.0)).collect());
        if let Some(w) = split.filter(|w| w.len() == keys.len()) {
            let changed = w.iter().zip(&targets).any(|(a, b)| (a - b).abs() > 1e-9);
            if changed || d.rebalance {
                now_w = w.clone();
                targets = w;
            }
        }
    } else {
        for (i, t) in d.targets.iter().enumerate().take(keys.len()) {
            if let Some(t) = t {
                now_w[i] = *t;
                targets[i] = *t;
            }
        }
    }
    let turnover: f64 = now_w.iter().zip(&drift).map(|(a, b)| (a - b).abs()).sum();
    let cost = turnover * cost_bps / 10_000.0;
    let net = gross * (1.0 - cost);
    let prev_eq = prev.map_or(1.0, |p| p.equity);
    Ok(TrackLine {
        kind: TrackLineKind::Day,
        track: String::new(),
        blend_id: b.id.clone(),
        blend_name: b.name.clone(),
        at: 0,
        date: date_of(day),
        t: bar_t,
        decision: d.text,
        weights: keys
            .into_iter()
            .zip(now_w.iter().zip(&targets))
            .map(|((key, label), (w, t))| TrackWeight {
                key,
                label,
                weight: *w,
                target: *t,
            })
            .collect(),
        day_return: net - 1.0,
        cost,
        turnover,
        equity: prev_eq * net,
        benchmark: bench,
        rf,
        note: notes.join("; "),
        blend_json: String::new(),
    })
}

/// The lines for every close of `track` that is due by `now` and not yet in its ledger, in
/// order, each from data up to that close only. Data is loaded here, without [`LOCK`]; when a
/// close fails, the lines before it are returned with the error.
fn step(track: &Track, load: &Loader, now: i64) -> (Vec<TrackLine>, Option<String>) {
    let mut out = Vec::new();
    let err = (|| -> Result<(), String> {
        let b = track.blend()?;
        let regime = b.symbols.first().ok_or("a blend needs a symbol")?.clone();
        let last = track.days.last();
        let after = last.map_or(i64::MIN, |l| day_of(l.t));
        let started = track.start.at;
        let due = |day: i64| {
            let weekday = (day + 4).rem_euclid(7);
            (1..=5).contains(&weekday)
                && day > after
                && close_time(day) + CLOSE_DELAY_SECS <= now
                && close_time(day) >= started
        };
        // Nothing is due before the first close after the later of the start and the last line.
        let first = after.max(day_of(started) - 1) + 1;
        if !(first..=day_of(now)).any(due) {
            return Ok(());
        }
        let back = if b.is_dynamic() {
            LIVE_SIM_DAYS + WARMUP_DAYS
        } else {
            LIVE_DAYS.max(WARMUP_DAYS + RETURN_WINDOW_DAYS)
        } + 10;
        let (syms, required) = backtest_symbols(&b, BENCH);
        let data = load(&syms, &required, (first - back) * DAY, now)?;
        let mut prev = last.cloned();
        for (day, bar_t) in calendar(&data, &regime) {
            if !due(day) {
                continue;
            }
            let mut line = book(&b, prev.as_ref(), &upto(&data, day, None), day, bar_t)?;
            line.track = track.id.clone();
            line.at = now;
            prev = Some(line.clone());
            out.push(line);
        }
        Ok(())
    })()
    .err();
    (out, err)
}

/// One feed run over the saved `blends`: start, end or renew tracks so each matches its blend,
/// then book every due close of every open track. Errors are per blend; others still run. The
/// ledger lock is not held while data loads, so saving a blend never waits on the network.
pub fn run_all(home: &Path, blends: &[Blend], load: &Loader, now: i64) -> FeedStatus {
    let mut errors = Vec::new();
    let (mut lines, mut open) = (0u32, 0u32);
    for b in blends {
        let snapshot = {
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            if let Err(e) = ensure(home, b, now) {
                errors.push(format!("{}: {e}", b.name));
                continue;
            }
            open_track(home, &b.id)
        };
        let Some(t) = snapshot else {
            continue;
        };
        open += 1;
        let (new, err) = step(&t, load, now);
        if let Some(e) = err {
            errors.push(format!("{}: {e}", b.name));
        }
        if new.is_empty() {
            continue;
        }
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Written only if the track is still the one booked from (no edit, no other run since).
        let same = open_track(home, &b.id).is_some_and(|now_t| {
            now_t.id == t.id && now_t.days.last().map(|l| l.t) == t.days.last().map(|l| l.t)
        });
        if !same {
            continue;
        }
        match append(home, &b.id, &new) {
            Ok(()) => lines += new.len() as u32,
            Err(e) => errors.push(format!("{}: {e}", b.name)),
        }
    }
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // A track whose blend is gone (deleted outside the app) ends.
    for id in ledger_ids(home) {
        if !blends.iter().any(|b| b.id == id) {
            if let Some(t) = open_track(home, &id) {
                let _ = append(home, &id, &[end_line(&t, now, "blend deleted")]);
            }
        }
    }
    FeedStatus {
        last_run: Some(now),
        last_error: (!errors.is_empty()).then(|| errors.join("; ")),
        lines,
        open,
    }
}

/// Blend ids that have a ledger.
fn ledger_ids(home: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|p| {
            read_lines(home, p.file_stem()?.to_str()?)
                .first()
                .map(|l| l.blend_id.clone())
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

// ------------------------------------------------------------------------------ views

pub fn run_id(blend_id: &str, track: &str) -> String {
    format!("{RUN_PREFIX}{blend_id}:{track}")
}

fn summary(t: &Track, on: bool) -> TrackSummary {
    let last = t.days.last();
    TrackSummary {
        blend_id: t.start.blend_id.clone(),
        blend_name: t.start.blend_name.clone(),
        track: t.id.clone(),
        run_id: run_id(&t.start.blend_id, &t.id),
        on,
        open: t.end.is_none(),
        started_at: t.start.at,
        start_date: clock::ny_date(t.start.at),
        days: t.days.len() as u32,
        first_date: t.days.first().map(|l| l.date.clone()).unwrap_or_default(),
        last_date: last.map(|l| l.date.clone()).unwrap_or_default(),
        equity: last.map_or(1.0, |l| l.equity),
        total_return: last.map_or(0.0, |l| l.equity - 1.0),
        benchmark_return: last.map_or(0.0, |l| l.benchmark - 1.0),
        last_decision: last.map(|l| l.decision.clone()).unwrap_or_default(),
        ended_at: t.end.as_ref().map(|e| e.at),
        end_reason: t.end.as_ref().map(|e| e.note.clone()).unwrap_or_default(),
    }
}

/// Every track of every blend with a ledger: open ones first, then newest first.
pub fn summaries(home: &Path) -> Vec<TrackSummary> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut out: Vec<TrackSummary> = Vec::new();
    for id in ledger_ids(home) {
        let on = is_on(home, &id);
        out.extend(
            tracks(&read_lines(home, &id))
                .iter()
                .map(|t| summary(t, on)),
        );
    }
    out.sort_by(|a, b| {
        b.open
            .cmp(&a.open)
            .then(b.started_at.cmp(&a.started_at))
            .then(a.blend_id.cmp(&b.blend_id))
    });
    out
}

/// One blend's ledger and tracks (newest track first).
pub fn ledger(home: &Path, blend_id: &str) -> TrackLedger {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let lines = read_lines(home, blend_id);
    let on = is_on(home, blend_id);
    let mut ts: Vec<TrackSummary> = tracks(&lines).iter().map(|t| summary(t, on)).collect();
    ts.reverse();
    TrackLedger {
        blend_id: blend_id.to_string(),
        on,
        tracks: ts,
        lines,
    }
}

/// A track as a backtest-history run (source `Paper`): its closes, equity and SPY, with
/// metrics once it has [`MIN_DAYS`] closes.
pub fn as_run(t: &Track) -> BlendRun {
    let days = &t.days;
    let tt: Vec<i64> = days.iter().map(|l| l.t).collect();
    let equity: Vec<f64> = days.iter().map(|l| l.equity).collect();
    let bench: Vec<f64> = days.iter().map(|l| l.benchmark).collect();
    let rf: Vec<f64> = days.iter().map(|l| l.rf).collect();
    let invested = days
        .iter()
        .filter(|l| l.weights.iter().any(|w| w.weight > 1e-9))
        .count();
    let exposure = invested as f64 / days.len().max(1) as f64;
    let (metrics, benchmark_metrics) = if days.len() >= MIN_DAYS {
        // rf[k] is the yield over k-1 -> k; metrics read the prior bar's yield.
        let rf_prior: Vec<f64> = (0..rf.len())
            .map(|k| rf.get(k + 1).copied().unwrap_or(rf[k]))
            .collect();
        (
            bm_backtest::compute_metrics(&equity, &rf_prior, &tt, &[], exposure),
            bm_backtest::compute_metrics(&bench, &rf_prior, &tt, &[], 1.0),
        )
    } else {
        (Metrics::default(), Metrics::default())
    };
    let since = t
        .days
        .first()
        .map_or_else(|| clock::ny_date(t.start.at), |l| l.date.clone());
    let mut notes = vec![format!(
        "forward paper track since {since}, not a backtest: each close decided from data up to it, booked at the next close, never edited"
    )];
    notes.push(format!(
        "{} close{} booked{}",
        days.len(),
        if days.len() == 1 { "" } else { "s" },
        if days.len() < MIN_DAYS {
            format!("; metrics show after {MIN_DAYS}")
        } else {
            String::new()
        }
    ));
    if let Some(e) = &t.end {
        notes.push(format!("ended {}: {}", clock::ny_date(e.at), e.note));
    }
    BlendRun {
        id: run_id(&t.start.blend_id, &t.id),
        blend_id: t.start.blend_id.clone(),
        blend_name: t.start.blend_name.clone(),
        at: t.start.at,
        source: RunSource::Paper,
        t: tt,
        equity,
        benchmark: bench,
        benchmark_symbol: BENCH.into(),
        split_t: None,
        metrics,
        benchmark_metrics,
        is_metrics: None,
        oos_metrics: None,
        sleeves: Vec::new(),
        bars: "daily".into(),
        synthetic_option_prices: false,
        synthetic_data: false,
        notes,
        blend_json: t.start.blend_json.clone(),
        effective_bets: None,
    }
}

/// Every track of a blend (or of all blends) as runs, open tracks first.
pub fn runs(home: &Path, blend_id: Option<&str>) -> Vec<BlendRun> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let ids = match blend_id {
        Some(id) => vec![id.to_string()],
        None => ledger_ids(home),
    };
    let mut out: Vec<(bool, BlendRun)> = Vec::new();
    for id in ids {
        for t in tracks(&read_lines(home, &id)) {
            out.push((t.end.is_none(), as_run(&t)));
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.at.cmp(&a.1.at)));
    out.into_iter().map(|(_, r)| r).collect()
}

/// The run of one track by its history id.
pub fn run_by_id(home: &Path, id: &str) -> Option<BlendRun> {
    let (blend_id, track) = id.strip_prefix(RUN_PREFIX)?.rsplit_once(':')?;
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    tracks(&read_lines(home, blend_id))
        .iter()
        .find(|t| t.id == track)
        .map(as_run)
}

// ------------------------------------------------------------------------------ app

impl AppService {
    pub fn blend_tracks(&self) -> Vec<TrackSummary> {
        summaries(&self.home)
    }

    pub fn blend_track(&self, blend_id: &str) -> TrackLedger {
        ledger(&self.home, blend_id)
    }

    pub fn set_blend_track(&self, blend_id: &str, on: bool) -> Result<TrackLedger, String> {
        let b = self.blend(blend_id)?;
        set_on(&self.home, &b, on, now())?;
        Ok(ledger(&self.home, blend_id))
    }

    /// One feed run now, on this thread (the scheduler calls it from a thread of its own).
    pub fn run_blend_tracks(&self) -> FeedStatus {
        let load =
            |s: &[String], r: &[String], from: i64, end: i64| self.load_history(s, r, from, end);
        let st = run_all(&self.home, &self.blends(), &load, now());
        if let Ok(text) = serde_json::to_string_pretty(&st) {
            let _ = write_small(&feed_path(&self.home), &text);
        }
        st
    }

    /// Scheduler hook: run the `blend_track` feed when due (data only, no Claude calls), in its
    /// own thread so a slow data source never holds up marks.
    pub fn tick_track(self: &Arc<Self>) {
        let (on, every) = self.feed(feeds::TRACK);
        let t = now();
        if !on
            || feed_status(&self.home)
                .last_run
                .is_some_and(|r| t - r < every)
        {
            return;
        }
        {
            let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
            if running.contains(&self.home) {
                return;
            }
            running.push(self.home.clone());
        }
        let app = Arc::clone(self);
        std::thread::spawn(move || {
            app.run_blend_tracks();
            RUNNING
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .retain(|h| *h != app.home);
        });
    }

    pub(crate) fn track_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        let id = || {
            a["blend_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string)
                .ok_or_else(|| format!("{cmd}: missing blend_id"))
        };
        match cmd {
            "blend_tracks" => to_value(self.blend_tracks()),
            "blend_track" => to_value(self.blend_track(&id()?)),
            "set_blend_track" => {
                let on = a["on"]
                    .as_bool()
                    .ok_or("set_blend_track: missing on (true or false)")?;
                to_value(self.set_blend_track(&id()?, on)?)
            }
            // Book due closes now instead of waiting for the feed.
            "run_blend_tracks" => to_value(self.run_blend_tracks()),
            other => Err(format!("unknown command `{other}`")),
        }
    }
}

#[cfg(test)]
#[path = "blend_track_tests.rs"]
mod tests;
