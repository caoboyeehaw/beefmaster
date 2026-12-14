//! Information feeds and their schedule: one entry per news source, the quote marks, the
//! trading-crew cycle and auto research, each with its own refresh interval (saved in
//! `schedule.json`). News is cached per source and refetched only when that source is due.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};

use bm_core::{NewsFeed, NewsItem};
use bm_data::news::{merge, FEEDS, YAHOO_SOURCE};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::research::AUTO_ROUNDS_PER_DAY;
use crate::{market::WATCHLIST, now, AppService, CYCLE_MINUTES};

pub const QUOTES: &str = "quotes";
pub const CREW: &str = "crew";
/// Auto research: a research round on its own while the scheduler is on. Off by default.
pub const RESEARCH: &str = "research";
/// Forward paper tracks of saved blends: data only (no Claude calls), so on by default.
pub const TRACK: &str = "blend_track";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedSetting {
    /// "news:<source>", "quotes", "crew", "research" or "blend_track".
    pub id: String,
    pub name: String,
    /// "news", "quotes", "crew", "research" or "track".
    pub kind: String,
    /// One line on what the feed brings in.
    pub detail: String,
    pub enabled: bool,
    pub interval_secs: u64,
    pub min_secs: u64,
    pub max_secs: u64,
    pub last_run: Option<i64>,
    pub last_error: Option<String>,
    /// Items held from this feed (news), rounds started today (research), or open tracks
    /// (blend tracks).
    pub items: u32,
}

/// What `schedule.json` keeps per feed.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Saved {
    enabled: bool,
    interval_secs: u64,
}

/// Per-source news cache.
#[derive(Default)]
pub(crate) struct NewsState {
    by_source: HashMap<String, (i64, Vec<NewsItem>, Option<String>)>,
    /// Last run of the non-news feeds, for the schedule view.
    runs: HashMap<String, i64>,
}

/// One feed before the saved settings: (id, name, kind, detail, default interval, min, max,
/// enabled until the user says otherwise).
type FeedDefault = (String, String, &'static str, String, u64, u64, u64, bool);

fn defaults() -> Vec<FeedDefault> {
    let mut v: Vec<_> = FEEDS
        .iter()
        .map(|(source, url, kind)| {
            (
                format!("news:{source}"),
                (*source).to_string(),
                "news",
                format!(
                    "{} headlines (RSS, {})",
                    if *kind == "world" { "World" } else { "Market" },
                    url.split('/').nth(2).unwrap_or(url)
                ),
                300,
                60,
                86_400,
                true,
            )
        })
        .collect();
    v.push((
        format!("news:{YAHOO_SOURCE}"),
        "Yahoo Finance".into(),
        "news",
        format!(
            "News for the watchlist ({} symbols) with related tickers",
            symbols().len()
        ),
        300,
        120,
        86_400,
        true,
    ));
    v.push((
        QUOTES.into(),
        "Quotes and paper marks".into(),
        "quotes",
        "Re-marks open paper positions at the latest Yahoo quotes".into(),
        60,
        20,
        3_600,
        true,
    ));
    v.push((
        CREW.into(),
        "Trading crew cycle".into(),
        "crew",
        "Runs the five Haiku agents during US market hours (scheduler on)".into(),
        CYCLE_MINUTES as u64 * 60,
        300,
        86_400,
        true,
    ));
    v.push((
        RESEARCH.into(),
        "Auto research".into(),
        "research",
        format!(
            "Starts a research round on its own (scheduler on): aggressive no-put goals in rotation, \
             carrying the best out-of-sample results forward; at most {AUTO_ROUNDS_PER_DAY} rounds a day, \
             each uses your Claude plan"
        ),
        3 * 3_600,
        30 * 60,
        86_400,
        false,
    ));
    v.push((
        TRACK.into(),
        "Blend paper tracks".into(),
        "track",
        "After each US close, books every saved blend's decision and the next day's return in its \
         append-only forward ledger (data only, no orders, no Claude calls)"
            .into(),
        3_600,
        15 * 60,
        86_400,
        true,
    ));
    v
}

fn symbols() -> Vec<String> {
    WATCHLIST
        .iter()
        .filter(|s| !s.starts_with('^'))
        .map(|s| s.to_string())
        .collect()
}

impl AppService {
    fn saved_schedule(&self) -> BTreeMap<String, Saved> {
        std::fs::read_to_string(self.home.join("schedule.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn news_state(&self) -> MutexGuard<'_, NewsState> {
        self.news.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Every feed with its interval, enabled flag and last run.
    pub fn schedule(&self) -> Vec<FeedSetting> {
        let saved = self.saved_schedule();
        let last_cycle = self.sched_last_cycle();
        let auto = self.auto_state();
        let track = crate::blend_track::feed_status(&self.home);
        let st = self.news_state();
        defaults()
            .into_iter()
            .map(|(id, name, kind, detail, def, min, max, on)| {
                let s = saved.get(&id);
                let (last_run, last_error, items) = match kind {
                    "news" => st
                        .by_source
                        .get(id.trim_start_matches("news:"))
                        .map_or((None, None, 0), |(t, v, e)| {
                            (Some(*t), e.clone(), v.len() as u32)
                        }),
                    "crew" => (last_cycle, None, 0),
                    "research" => (
                        auto.last_start,
                        auto.last_error.clone(),
                        auto.rounds_on(&crate::clock::ny_date(now())),
                    ),
                    "track" => (track.last_run, track.last_error.clone(), track.open),
                    _ => (st.runs.get(&id).copied(), None, 0),
                };
                FeedSetting {
                    enabled: s.map_or(on, |s| s.enabled),
                    interval_secs: s.map_or(def, |s| s.interval_secs.clamp(min, max)),
                    id,
                    name,
                    kind: kind.into(),
                    detail,
                    min_secs: min,
                    max_secs: max,
                    last_run,
                    last_error,
                    items,
                }
            })
            .collect()
    }

    /// Change one feed's interval and/or enabled flag (interval clamped to the feed's range).
    pub fn set_schedule(
        &self,
        id: &str,
        enabled: Option<bool>,
        interval_secs: Option<u64>,
    ) -> Result<Vec<FeedSetting>, String> {
        let current = self
            .schedule()
            .into_iter()
            .find(|f| f.id == id)
            .ok_or_else(|| format!("set_schedule: unknown feed `{id}`"))?;
        let mut saved = self.saved_schedule();
        saved.insert(
            id.to_string(),
            Saved {
                enabled: enabled.unwrap_or(current.enabled),
                interval_secs: interval_secs
                    .unwrap_or(current.interval_secs)
                    .clamp(current.min_secs, current.max_secs),
            },
        );
        let text = serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?;
        std::fs::write(self.home.join("schedule.json"), text).map_err(|e| e.to_string())?;
        Ok(self.schedule())
    }

    /// (enabled, interval) of one feed.
    pub(crate) fn feed(&self, id: &str) -> (bool, i64) {
        self.schedule()
            .into_iter()
            .find(|f| f.id == id)
            .map_or((true, 60), |f| (f.enabled, f.interval_secs as i64))
    }

    pub(crate) fn note_run(&self, id: &str, t: i64) {
        self.news_state().runs.insert(id.to_string(), t);
    }

    /// Refetch the news sources that are due (in parallel), then return every enabled
    /// source's cached headlines merged newest first.
    pub fn news(&self) -> NewsFeed {
        let _one_fetch_at_a_time = self.news_fetch.lock().unwrap_or_else(|p| p.into_inner());
        let t = now();
        let sched = self.schedule();
        let due: Vec<&FeedSetting> = sched
            .iter()
            .filter(|f| f.kind == "news" && f.enabled)
            .filter(|f| f.last_run.is_none_or(|r| t - r >= f.interval_secs as i64))
            .collect();
        let fetched: Vec<(String, Result<Vec<NewsItem>, String>)> = std::thread::scope(|s| {
            let handles: Vec<_> = due
                .iter()
                .map(|f| {
                    let source = f.id.trim_start_matches("news:").to_string();
                    s.spawn(move || {
                        let r = if source == YAHOO_SOURCE {
                            self.yahoo.fetch_symbol_news(&symbols())
                        } else {
                            let (_, url, kind) = FEEDS
                                .iter()
                                .find(|(n, _, _)| *n == source)
                                .copied()
                                .unwrap_or_default();
                            self.yahoo.fetch_rss(&source, url, kind)
                        };
                        (source, r)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        let mut st = self.news_state();
        for (source, r) in fetched {
            let entry = st.by_source.entry(source).or_insert((0, Vec::new(), None));
            entry.0 = t;
            match r {
                // Keep the last good headlines when a refresh fails.
                Ok(v) => {
                    entry.1 = v;
                    entry.2 = None;
                }
                Err(e) => entry.2 = Some(e),
            }
        }
        let enabled: Vec<String> = sched
            .iter()
            .filter(|f| f.kind == "news" && f.enabled)
            .map(|f| f.id.trim_start_matches("news:").to_string())
            .collect();
        let mut items = Vec::new();
        let mut errors = Vec::new();
        let mut fetched_at = 0;
        for name in &enabled {
            if let Some((at, v, e)) = st.by_source.get(name) {
                items.extend(v.iter().cloned());
                fetched_at = fetched_at.max(*at);
                if let Some(e) = e {
                    errors.push(format!("{name}: {e}"));
                }
            }
        }
        NewsFeed {
            items: merge(items),
            fetched_at,
            errors,
        }
    }

    /// Links of every cached headline (the only news URLs `open_url` opens).
    pub(crate) fn is_news_link(&self, url: &str) -> bool {
        self.news_state()
            .by_source
            .values()
            .any(|(_, v, _)| v.iter().any(|i| i.link == url))
    }
}

pub(crate) fn new_state() -> (Mutex<NewsState>, Mutex<()>) {
    (Mutex::new(NewsState::default()), Mutex::new(()))
}
