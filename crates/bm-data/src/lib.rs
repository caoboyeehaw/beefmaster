//! Keyless Yahoo Finance client: history, quotes and option chains as `bm_core` types.
//!
//! Auth follows yfinance: a cookie from `fc.yahoo.com`, then a crumb from
//! `getcrumb`. Both are fetched lazily and refreshed once on a 401/403.

mod cache;
pub mod news;
mod parse;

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

pub struct Yahoo {
    agent: ureq::Agent,
    cache_dir: PathBuf,
    auth: Mutex<Option<Auth>>,
    quote_cache: Mutex<HashMap<String, (Instant, Quote)>>,
}

impl Yahoo {
    pub fn new(cache_dir: PathBuf) -> Self {
        Self {
            agent: ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(20))
                .user_agent(UA)
                .build(),
            cache_dir,
            auth: Mutex::new(None),
            quote_cache: Mutex::new(HashMap::new()),
        }
    }

    /// Bars with `start <= t <= end` (Unix seconds). Interval is "1d", "1h", "5m", ...
    /// Daily bars are cached on disk and only the missing tail is refetched.
    pub fn history(&self, symbol: &str, start: i64, end: i64, interval: &str) -> Result<Vec<Bar>> {
        if interval != "1d" {
            return self.fetch_chart(symbol, start, end, interval);
        }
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
    use super::encode;

    #[test]
    fn encodes_symbols() {
        assert_eq!(encode("^VIX"), "%5EVIX");
        assert_eq!(encode("BRK-B"), "BRK-B");
        assert_eq!(encode("EURUSD=X"), "EURUSD=X");
    }
}
