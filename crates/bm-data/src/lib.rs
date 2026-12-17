//! Keyless Yahoo Finance client: history, quotes and option chains as `bm_core` types.
//! Daily history falls back to other keyless or free-key sources (Cboe, FRED, Tiingo,
//! Stooq; see [`sources`]) when Yahoo fails or cannot serve a symbol, and every series
//! remembers which source it came from ([`Yahoo::source_of`]). [`membership`] loads
//! point-in-time S&P 500 membership for survivorship-aware universes.
//!
//! Auth follows yfinance: a cookie from `fc.yahoo.com`, then a crumb from
//! `getcrumb`. Both are fetched lazily and refreshed once on a 401/403.

mod cache;
pub mod membership;
pub mod news;
mod parse;
pub mod sources;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use bm_core::{Bar, OptionChain, Quote};
use serde_json::Value;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
(KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";
const HOST1: &str = "https://query1.finance.yahoo.com";
const HOST2: &str = "https://query2.finance.yahoo.com";
const QUOTE_TTL: Duration = Duration::from_secs(15);
/// After a transport failure (blocked, offline, rate-limited) Yahoo is skipped this long, so
/// a long lab run on the fallbacks does not wait on Yahoo's timeout for every symbol.
const YAHOO_COOLDOWN: Duration = Duration::from_secs(300);
/// A fallback's cached series younger than this serves requests that end after its last bar.
const FALLBACK_TTL: i64 = 6 * 3600;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("http: {0}")]
    Http(String),
    #[error("yahoo: {0}")]
    Api(String),
    #[error("parse: {0}")]
    Parse(String),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone)]
struct Auth {
    cookie: String,
    crumb: String,
}

/// One step of the daily-history chain.
enum Step {
    Yahoo,
    Other(Box<dyn sources::DailySource>),
}

impl Step {
    fn id(&self) -> &'static str {
        match self {
            Step::Yahoo => "yahoo",
            Step::Other(s) => s.id(),
        }
    }
}

pub struct Yahoo {
    agent: ureq::Agent,
    cache_dir: PathBuf,
    auth: Mutex<Option<Auth>>,
    quote_cache: Mutex<HashMap<String, (Instant, Quote)>>,
    chain: Vec<Step>,
    yahoo_down_until: Mutex<Option<Instant>>,
    provenance: Mutex<HashMap<String, &'static str>>,
    /// Sources left out at construction (a missing key), with why.
    left_out: Vec<(&'static str, String)>,
    /// Sources taken out while running ([`sources::DailySource::unavailable`]), with why.
    disabled: Mutex<HashMap<&'static str, String>>,
}

impl Yahoo {
    /// Client with the daily chain from the environment: `BEEFMASTER_DATA_SOURCES` for the
    /// order, `TIINGO_API_KEY` for Tiingo and `STOOQ_API_KEY` for Stooq (each left out of the
    /// chain without its key; see [`Yahoo::skipped_sources`]).
    pub fn new(cache_dir: PathBuf) -> Self {
        let order = std::env::var(sources::ORDER_ENV).ok();
        Self::with_sources(
            cache_dir,
            &sources::order_from(order.as_deref()),
            sources::Keys::from_env(),
        )
    }

    /// Client with an explicit chain (ids from [`sources::DEFAULT_ORDER`]; unknown ids and
    /// keyed sources without a key are skipped).
    pub fn with_sources(cache_dir: PathBuf, order: &[&str], keys: sources::Keys) -> Self {
        let mut left_out = Vec::new();
        let chain = order
            .iter()
            .filter_map(|id| match *id {
                "yahoo" => Some(Step::Yahoo),
                other => {
                    let built = sources::build(other, &keys);
                    if built.is_none() {
                        if let (Some(k), Some(why)) = (
                            sources::DEFAULT_ORDER.iter().find(|k| **k == other),
                            sources::skip_reason(other, &keys),
                        ) {
                            left_out.push((*k, why));
                        }
                    }
                    built.map(Step::Other)
                }
            })
            .collect();
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(20))
                .user_agent(UA)
                .build(),
            cache_dir,
            auth: Mutex::new(None),
            quote_cache: Mutex::new(HashMap::new()),
            chain,
            yahoo_down_until: Mutex::new(None),
            provenance: Mutex::new(HashMap::new()),
            left_out,
            disabled: Mutex::new(HashMap::new()),
        }
    }

    /// Sources that are not being tried, with why: left out for a missing key, or taken out
    /// after answering with something that is not data (Stooq's HTML key page). In chain
    /// order where known.
    pub fn skipped_sources(&self) -> Vec<(&'static str, String)> {
        let mut out = self.left_out.clone();
        let disabled = lock(&self.disabled);
        for step in &self.chain {
            if let Some(why) = disabled.get(step.id()) {
                out.push((step.id(), why.clone()));
            }
        }
        out
    }

    /// The point-in-time S&P 500 membership table (see [`membership`]): cached for a week
    /// under `<cache>/membership/`, else downloaded from raw GitHub.
    pub fn sp500_membership(&self) -> Result<(membership::Membership, membership::Origin)> {
        membership::load_sp500(&self.agent, &self.cache_dir, now())
    }

    /// Daily bars for `symbol` from the disk cache only (Yahoo's, then each fallback's in
    /// chain order), never the network; `None` when nothing is cached.
    pub fn cached_daily(&self, symbol: &str) -> Option<Vec<Bar>> {
        self.chain
            .iter()
            .filter_map(|step| match step {
                Step::Yahoo => cache::load(&self.cache_dir, symbol),
                Step::Other(src) => cache::load(&self.cache_dir.join(src.id()), symbol),
            })
            .map(|c| c.bars)
            .find(|b| !b.is_empty())
    }

    /// The disk cache folder this client uses.
    pub fn cache_dir(&self) -> &std::path::Path {
        &self.cache_dir
    }

    /// The daily chain in the order it is tried, e.g. `["yahoo", "cboe", "fred", "stooq"]`,
    /// without sources taken out while running.
    pub fn source_ids(&self) -> Vec<&'static str> {
        let disabled = lock(&self.disabled);
        self.chain
            .iter()
            .map(Step::id)
            .filter(|id| !disabled.contains_key(id))
            .collect()
    }

    /// Which source served the last daily history of `symbol` in this process, if any.
    pub fn source_of(&self, symbol: &str) -> Option<&'static str> {
        lock(&self.provenance).get(symbol).copied()
    }

    /// Bars with `start <= t <= end` (Unix seconds). Interval is "1d", "1h", "5m", ...
    /// Daily bars walk the source chain: the first source that supports the symbol and
    /// returns bars wins, and its id is recorded for [`Yahoo::source_of`]. Intraday bars come
    /// from Yahoo only.
    pub fn history(&self, symbol: &str, start: i64, end: i64, interval: &str) -> Result<Vec<Bar>> {
        if interval != "1d" {
            return self.fetch_chart(symbol, start, end, interval);
        }
        let mut errors: Vec<(&'static str, Error)> = Vec::new();
        for step in &self.chain {
            let res = match step {
                Step::Yahoo if !yahoo_supports(symbol) => continue,
                Step::Yahoo if self.yahoo_cooling() => {
                    // Still serve what Yahoo cached before it went down.
                    match cache::load(&self.cache_dir, symbol)
                        .filter(|c| c.serves_stale(start, end))
                    {
                        Some(c) => Ok(c.slice(start, end)),
                        None => continue,
                    }
                }
                Step::Yahoo => {
                    let r = self.yahoo_daily(symbol, start, end);
                    if matches!(r, Err(Error::Http(_))) {
                        *lock(&self.yahoo_down_until) = Some(Instant::now() + YAHOO_COOLDOWN);
                    }
                    r
                }
                Step::Other(src) if !src.supports(symbol) => continue,
                Step::Other(src) if lock(&self.disabled).contains_key(src.id()) => continue,
                Step::Other(src) => {
                    let r = self.fallback_daily(src.as_ref(), symbol, start, end);
                    if let Err(e) = &r {
                        if let Some(why) = src.unavailable(e) {
                            lock(&self.disabled).insert(src.id(), why);
                        }
                    }
                    r
                }
            };
            match res {
                Ok(bars) if !bars.is_empty() => {
                    lock(&self.provenance).insert(symbol.to_owned(), step.id());
                    return Ok(bars);
                }
                Ok(_) => errors.push((step.id(), Error::Api("no bars in range".into()))),
                Err(e) => errors.push((step.id(), e)),
            }
        }
        Err(chain_error(symbol, errors))
    }

    /// Daily history from one named source only (`yahoo` or a fallback id), for tools that
    /// must know or pick the source, like `bm-lab fetch --source tiingo`.
    pub fn history_from(
        &self,
        source: &str,
        symbol: &str,
        start: i64,
        end: i64,
    ) -> Result<Vec<Bar>> {
        let step = self
            .chain
            .iter()
            .find(|s| s.id() == source)
            .ok_or_else(|| {
                Error::Api(format!(
                    "source {source} is not in the chain {:?}",
                    self.source_ids()
                ))
            })?;
        let bars = match step {
            Step::Yahoo => self.yahoo_daily(symbol, start, end)?,
            Step::Other(src) if !src.supports(symbol) => {
                return Err(Error::Api(format!("{source} does not serve {symbol}")))
            }
            Step::Other(src) => self.fallback_daily(src.as_ref(), symbol, start, end)?,
        };
        lock(&self.provenance).insert(symbol.to_owned(), step.id());
        Ok(bars)
    }

    fn yahoo_cooling(&self) -> bool {
        lock(&self.yahoo_down_until).is_some_and(|until| Instant::now() < until)
    }

    /// A fallback source's series, served from `<cache>/<id>/` when it covers the request
    /// (or was fetched within `FALLBACK_TTL`), else fetched whole and stored.
    fn fallback_daily(
        &self,
        src: &dyn sources::DailySource,
        symbol: &str,
        start: i64,
        end: i64,
    ) -> Result<Vec<Bar>> {
        let dir = self.cache_dir.join(src.id());
        let now = now();
        if let Some(c) = cache::load(&dir, symbol) {
            let fresh = now - c.fetched_at < FALLBACK_TTL;
            match c.plan(start, end) {
                cache::Plan::Hit => return Ok(c.slice(start, end)),
                cache::Plan::Tail { .. } if fresh => return Ok(c.slice(start, end)),
                _ => {}
            }
        }
        let from = cache::load(&dir, symbol)
            .and_then(|c| c.bars.first().map(|b| b.t.min(start)))
            .unwrap_or(start);
        let bars = src.fetch(&self.agent, symbol, from, end)?;
        let cached = cache::Cached {
            covered_from: from,
            bars,
            fetched_at: now,
        };
        cache::store(&dir, symbol, &cached);
        Ok(cached.slice(start, end))
    }

    /// Yahoo's own daily history, cached on disk; only the missing tail is refetched.
    fn yahoo_daily(&self, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
        let mut cached = cache::load(&self.cache_dir, symbol).unwrap_or_default();
        match cached.plan(start, end) {
            cache::Plan::Hit => {}
            cache::Plan::Tail { from } => {
                let fresh = self.fetch_chart(symbol, from, end, "1d")?;
                if !cached.merge_tail(fresh) {
                    cached = self.full_fetch(symbol, start, end)?;
                }
                cache::store(&self.cache_dir, symbol, &cached);
            }
            cache::Plan::Full => {
                // Widen so later, longer requests need no refetch of the head.
                let keep = cached.bars.first().map_or(start, |b| b.t.min(start));
                cached = self.full_fetch(symbol, keep, end)?;
                cache::store(&self.cache_dir, symbol, &cached);
            }
        }
        Ok(cached.slice(start, end))
    }

    fn full_fetch(&self, symbol: &str, start: i64, end: i64) -> Result<cache::Cached> {
        Ok(cache::Cached {
            covered_from: start,
            bars: self.fetch_chart(symbol, start, end, "1d")?,
            fetched_at: now(),
        })
    }

    fn fetch_chart(&self, symbol: &str, start: i64, end: i64, interval: &str) -> Result<Vec<Bar>> {
        let (p1, p2) = (start.to_string(), end.to_string());
        let path = format!("/v8/finance/chart/{}", encode(symbol));
        let v = self.get(
            HOST1,
            &path,
            &[
                ("period1", &p1),
                ("period2", &p2),
                ("interval", interval),
                ("events", "div,splits"),
            ],
            false,
        )?;
        parse::chart(&v)
    }

    /// Latest quotes in request order. Unknown symbols are omitted. Cached for ~15 s.
    pub fn quotes(&self, symbols: &[&str]) -> Result<Vec<Quote>> {
        let mut missing: Vec<&str> = Vec::new();
        {
            let cache = self.quote_cache.lock().unwrap_or_else(|e| e.into_inner());
            for s in symbols {
                let fresh = cache
                    .get(*s)
                    .is_some_and(|(at, _)| at.elapsed() < QUOTE_TTL);
                if !fresh && !missing.contains(s) {
                    missing.push(s);
                }
            }
        }
        if !missing.is_empty() {
            let joined = missing.join(",");
            let v = self.get(HOST2, "/v7/finance/quote", &[("symbols", &joined)], true)?;
            let fetched = parse::quotes(&v)?;
            let mut cache = self.quote_cache.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            for q in fetched {
                // Yahoo may normalise the case of a symbol; index both ways.
                for want in missing.iter().filter(|m| m.eq_ignore_ascii_case(&q.symbol)) {
                    cache.insert((*want).to_owned(), (now, q.clone()));
                }
            }
        }
        let cache = self.quote_cache.lock().unwrap_or_else(|e| e.into_inner());
        Ok(symbols
            .iter()
            .filter_map(|s| cache.get(*s).map(|(_, q)| q.clone()))
            .collect())
    }

    /// Option chain for one expiry (Unix seconds, as listed in `expiries`); `None` = nearest.
    pub fn option_chain(&self, symbol: &str, expiry: Option<i64>) -> Result<OptionChain> {
        let path = format!("/v7/finance/options/{}", encode(symbol));
        let date = expiry.map(|e| e.to_string());
        let mut params: Vec<(&str, &str)> = Vec::new();
        if let Some(d) = &date {
            params.push(("date", d));
        }
        parse::option_chain(&self.get(HOST2, &path, &params, true)?)
    }

    // ------------------------------------------------------------ transport

    /// GET JSON, refreshing cookie+crumb once on 401/403.
    fn get(&self, host: &str, path: &str, params: &[(&str, &str)], crumb: bool) -> Result<Value> {
        let mut last = Error::Http("no attempt".into());
        for attempt in 0..2 {
            let auth = self.auth(attempt > 0)?;
            let mut req = self
                .agent
                .get(&format!("{host}{path}"))
                .set("Cookie", &auth.cookie)
                .set("Accept", "application/json");
            for (k, v) in params {
                req = req.query(k, v);
            }
            if crumb {
                req = req.query("crumb", &auth.crumb);
            }
            match req.call() {
                Ok(resp) => {
                    return resp
                        .into_json()
                        .map_err(|e| Error::Parse(format!("invalid json: {e}")));
                }
                Err(ureq::Error::Status(code @ (401 | 403), _)) => {
                    last = Error::Http(format!("status {code} (auth)"));
                }
                Err(ureq::Error::Status(code, resp)) => {
                    return Err(status_error(code, resp));
                }
                Err(e) => return Err(Error::Http(e.to_string())),
            }
        }
        Err(last)
    }

    fn auth(&self, refresh: bool) -> Result<Auth> {
        let mut guard = self.auth.lock().unwrap_or_else(|e| e.into_inner());
        if refresh {
            *guard = None;
        }
        if let Some(a) = guard.as_ref() {
            return Ok(a.clone());
        }
        let a = self.fetch_auth()?;
        *guard = Some(a.clone());
        Ok(a)
    }

    fn fetch_auth(&self) -> Result<Auth> {
        // fc.yahoo.com answers 404 but still sets the A3 cookie.
        let resp = match self.agent.get("https://fc.yahoo.com").call() {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(Error::Http(e.to_string())),
        };
        let cookie = resp
            .all("set-cookie")
            .into_iter()
            .find_map(|c| c.split(';').next().filter(|kv| kv.starts_with("A3=")))
            .ok_or_else(|| Error::Http("no A3 cookie from fc.yahoo.com".into()))?
            .to_owned();
        let crumb = self
            .agent
            .get(&format!("{HOST1}/v1/test/getcrumb"))
            .set("Cookie", &cookie)
            .call()
            .map_err(|e| Error::Http(format!("getcrumb: {e}")))?
            .into_string()
            .map_err(|e| Error::Http(format!("getcrumb: {e}")))?;
        let crumb = crumb.trim().to_owned();
        if crumb.is_empty() || crumb.contains(['<', ' ']) {
            return Err(Error::Http(format!("bad crumb: {crumb:.40}")));
        }
        Ok(Auth { cookie, crumb })
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Yahoo has no FRED series; every other symbol is worth asking it for.
fn yahoo_supports(symbol: &str) -> bool {
    !symbol
        .trim()
        .to_ascii_uppercase()
        .starts_with(sources::FRED_PREFIX)
}

/// One error for a symbol no source could serve, naming every source tried. All "not
/// found" answers make an `Api` error (the symbol does not exist); anything else is `Http`.
fn chain_error(symbol: &str, errors: Vec<(&'static str, Error)>) -> Error {
    if errors.is_empty() {
        return Error::Api(format!("no source serves {symbol}"));
    }
    let all_api = errors.iter().all(|(_, e)| matches!(e, Error::Api(_)));
    let text = errors
        .iter()
        .map(|(id, e)| format!("{id}: {e}"))
        .collect::<Vec<_>>()
        .join("; ");
    if all_api {
        Error::Api(text)
    } else {
        Error::Http(text)
    }
}

fn status_error(code: u16, resp: ureq::Response) -> Error {
    let body = resp.into_string().unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| parse::api_error(&v))
        .unwrap_or_else(|| body.chars().take(120).collect());
    if code == 404 {
        Error::Api(detail)
    } else {
        Error::Http(format!("status {code}: {detail}"))
    }
}

/// Percent-encode a symbol for use as a URL path segment (`^VIX` -> `%5EVIX`).
fn encode(symbol: &str) -> String {
    let mut out = String::new();
    for b in symbol.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'=') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Current Unix time in seconds.
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_symbols() {
        assert_eq!(encode("^VIX"), "%5EVIX");
        assert_eq!(encode("BRK-B"), "BRK-B");
        assert_eq!(encode("EURUSD=X"), "EURUSD=X");
    }

    #[test]
    fn chain_from_order() {
        let dir = std::env::temp_dir();
        let y = Yahoo::with_sources(dir.clone(), &sources::DEFAULT_ORDER, Default::default());
        assert_eq!(
            y.source_ids(),
            vec!["yahoo", "cboe", "fred"],
            "no keys: no tiingo, no stooq"
        );
        let skipped = y.skipped_sources();
        assert_eq!(
            skipped.iter().map(|s| s.0).collect::<Vec<_>>(),
            vec!["tiingo", "stooq"]
        );
        assert!(skipped[1].1.contains(sources::STOOQ_ENV));
        let keys = sources::Keys::new(Some("k".into()), Some("s".into()));
        let y = Yahoo::with_sources(dir.clone(), &sources::DEFAULT_ORDER, keys);
        assert_eq!(
            y.source_ids(),
            vec!["yahoo", "cboe", "fred", "tiingo", "stooq"]
        );
        assert!(y.skipped_sources().is_empty());
        let keys = sources::Keys::new(Some("k".into()), None);
        let y = Yahoo::with_sources(dir, &["tiingo", "yahoo"], keys);
        assert_eq!(y.source_ids(), vec!["tiingo", "yahoo"]);
        assert!(y.skipped_sources().is_empty(), "stooq was not asked for");
        assert!(y.source_of("SPY").is_none());
    }

    #[test]
    fn routing() {
        assert!(yahoo_supports("SPY") && yahoo_supports("^TNX"));
        assert!(!yahoo_supports("FRED:DGS10") && !yahoo_supports("fred:dgs10"));
    }

    /// A source that answers with a page instead of data (Stooq without a valid key) is taken
    /// out after the first failure, says why, and the chain moves on to the next source.
    #[test]
    fn unavailable_source_is_skipped_cleanly() {
        struct HtmlOnly(std::sync::atomic::AtomicUsize);
        impl sources::DailySource for HtmlOnly {
            fn id(&self) -> &'static str {
                "stooq"
            }
            fn supports(&self, _: &str) -> bool {
                true
            }
            fn fetch(&self, _: &ureq::Agent, _: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
                self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                sources::parse_stooq("<html>get a key</html>", start, end)
            }
            fn unavailable(&self, e: &Error) -> Option<String> {
                matches!(e, Error::Api(m) if m.starts_with(sources::STOOQ_HTML))
                    .then(|| "html".to_owned())
            }
        }
        let dir = std::env::temp_dir().join(format!("bm-data-skip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t0 = sources::session_time("2024-01-02").unwrap();
        let bar = Bar {
            t: t0,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            adj_close: 1.0,
            volume: 0.0,
        };
        let c = cache::Cached {
            covered_from: t0,
            bars: vec![bar],
            fetched_at: now(),
        };
        cache::store(&dir.join("cboe"), "^VIX", &c);
        let mut y = Yahoo::with_sources(dir.clone(), &["cboe"], Default::default());
        let html = std::sync::Arc::new(HtmlOnly(Default::default()));
        struct Shared(std::sync::Arc<HtmlOnly>);
        impl sources::DailySource for Shared {
            fn id(&self) -> &'static str {
                self.0.id()
            }
            fn supports(&self, s: &str) -> bool {
                self.0.supports(s)
            }
            fn fetch(&self, a: &ureq::Agent, s: &str, f: i64, t: i64) -> Result<Vec<Bar>> {
                self.0.fetch(a, s, f, t)
            }
            fn unavailable(&self, e: &Error) -> Option<String> {
                self.0.unavailable(e)
            }
        }
        y.chain
            .insert(0, Step::Other(Box::new(Shared(html.clone()))));
        assert_eq!(y.source_ids(), vec!["stooq", "cboe"]);
        assert_eq!(y.history("^VIX", t0, t0, "1d").unwrap().len(), 1);
        assert_eq!(
            y.source_of("^VIX"),
            Some("cboe"),
            "moved on to the next source"
        );
        assert_eq!(y.history("^VIX", t0, t0, "1d").unwrap().len(), 1);
        assert_eq!(
            html.0.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "asked once, then skipped"
        );
        assert_eq!(y.source_ids(), vec!["cboe"]);
        assert_eq!(y.skipped_sources(), vec![("stooq", "html".to_owned())]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A fallback's fresh disk cache serves without network; a source that does not serve
    /// the symbol is skipped, and the error names what was tried.
    #[test]
    fn fallback_cache_and_errors() {
        let dir = std::env::temp_dir().join(format!("bm-data-chain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t0 = sources::session_time("2024-01-02").unwrap();
        let bar = |t: i64| Bar {
            t,
            open: 1.0,
            high: 1.0,
            low: 1.0,
            close: 1.0,
            adj_close: 1.0,
            volume: 0.0,
        };
        let c = cache::Cached {
            covered_from: t0,
            bars: vec![bar(t0), bar(t0 + 86_400)],
            fetched_at: now(),
        };
        cache::store(&dir.join("cboe"), "^SKEW", &c);
        let y = Yahoo::with_sources(dir.clone(), &["cboe"], Default::default());
        let got = y.history("^SKEW", t0, now(), "1d").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(y.source_of("^SKEW"), Some("cboe"));
        assert_eq!(y.history_from("cboe", "^SKEW", t0, now()).unwrap().len(), 2);
        assert_eq!(y.cached_daily("^SKEW").map(|b| b.len()), Some(2));
        assert!(y.cached_daily("SPY").is_none());
        match y.history("SPY", t0, now(), "1d") {
            Err(Error::Api(m)) => assert!(m.contains("no source serves SPY"), "{m}"),
            other => panic!("{other:?}"),
        }
        assert!(
            y.history_from("stooq", "SPY", t0, now()).is_err(),
            "not in the chain"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
