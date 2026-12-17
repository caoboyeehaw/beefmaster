//! Daily-bar sources behind [`crate::Yahoo::history`], tried in order when Yahoo fails or
//! cannot serve a symbol, so a blocked or rate-limited Yahoo no longer means "no real data".
//!
//! | id | serves | key |
//! |---|---|---|
//! | `cboe` | `^VIX ^VIX9D ^VIX3M ^VIX6M ^VVIX ^SKEW`, Cboe's own index history CSVs | none |
//! | `fred` | `^TNX ^IRX ^FVX ^TYX` (as FRED yields) and any `FRED:<SERIES>` | none |
//! | `tiingo` | US stocks and ETFs, delisted tickers included, with adjusted closes | `TIINGO_API_KEY` |
//! | `stooq` | US stocks and ETFs (`<ticker>.us`), prices as Stooq adjusts them | `STOOQ_API_KEY` |
//!
//! The order is `yahoo,cboe,fred,tiingo,stooq`; `BEEFMASTER_DATA_SOURCES` (comma list of ids)
//! overrides it, for example `tiingo,yahoo` to prefer a survivor-free source. Keys come from
//! the environment only ([`Keys::from_env`]): they are never written to the cache, the logs or
//! an error. A source whose key is missing is left out of the chain, and [`skip_reason`] says
//! why, so status views can show it.
//!
//! Stooq has required an API key for its `q/d/l` CSV downloads since March 2026 (reported in
//! pandas-datareader issue 1012); without one it answers with an HTML page. So Stooq joins the
//! chain only with `STOOQ_API_KEY`, and an HTML answer even with a key takes it out of the chain
//! for the rest of the process ([`DailySource::unavailable`]) instead of failing every symbol.
//!
//! Every parser is pure and tested on fixtures; nothing here runs in a test without network.
//! Each fallback keeps its own disk cache under `<cache>/<id>/`.

use bm_core::Bar;
use serde_json::Value;

use crate::{Error, Result};

/// Bars from date-only sources are stamped at 14:30 UTC, the same time of day the engine's
/// calendar uses for a session, so they line up day by day with Yahoo's bars.
pub const SESSION_SECS: i64 = 14 * 3600 + 1800;

/// Environment variable that reorders (or trims) the source chain.
pub const ORDER_ENV: &str = "BEEFMASTER_DATA_SOURCES";
/// Environment variable holding the Tiingo API token (free account).
pub const TIINGO_ENV: &str = "TIINGO_API_KEY";
/// Environment variable holding a Stooq API key.
pub const STOOQ_ENV: &str = "STOOQ_API_KEY";
/// Query parameter that carries the Stooq key. UNCONFIRMED: Stooq's key scheme could not be
/// checked from here (no account, and Stooq's own pages are not reachable from the build
/// sandbox). Change it here, in one place, once the real name is known.
pub const STOOQ_KEY_PARAM: &str = "apikey";
/// Start of the error a Stooq HTML answer produces (its "get an API key" page, a sign-in wall).
pub const STOOQ_HTML: &str = "stooq sent an HTML page instead of CSV";
/// The default chain, best first.
pub const DEFAULT_ORDER: [&str; 5] = ["yahoo", "cboe", "fred", "tiingo", "stooq"];

/// One keyless or free-key daily source.
pub trait DailySource: Send + Sync {
    /// Short id, used in `BEEFMASTER_DATA_SOURCES`, cache folders and provenance.
    fn id(&self) -> &'static str;
    /// Whether this source can serve `symbol` at all (no network).
    fn supports(&self, symbol: &str) -> bool;
    /// Every bar from `start` to `end` (Unix seconds), oldest first.
    fn fetch(&self, agent: &ureq::Agent, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>>;
    /// When `err` (from [`DailySource::fetch`]) means the whole source is unusable, not just
    /// this symbol, the reason; the chain then skips this source for the rest of the process.
    fn unavailable(&self, _err: &Error) -> Option<String> {
        None
    }
}

/// API keys for the sources that need one. Blank values count as unset.
#[derive(Clone, Default)]
pub struct Keys {
    pub tiingo: Option<String>,
    pub stooq: Option<String>,
}

impl std::fmt::Debug for Keys {
    // Never print a key, only whether it is set.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keys")
            .field("tiingo", &self.tiingo.is_some())
            .field("stooq", &self.stooq.is_some())
            .finish()
    }
}

fn clean(k: Option<String>) -> Option<String> {
    k.map(|k| k.trim().to_owned()).filter(|k| !k.is_empty())
}

impl Keys {
    pub fn new(tiingo: Option<String>, stooq: Option<String>) -> Self {
        Self {
            tiingo: clean(tiingo),
            stooq: clean(stooq),
        }
    }

    /// `TIINGO_API_KEY` and `STOOQ_API_KEY` from the environment.
    pub fn from_env() -> Self {
        Self::new(
            std::env::var(TIINGO_ENV).ok(),
            std::env::var(STOOQ_ENV).ok(),
        )
    }
}

/// Why a known source is left out of the chain with these keys, or `None` when it joins.
pub fn skip_reason(id: &str, keys: &Keys) -> Option<String> {
    match id {
        "tiingo" if keys.tiingo.is_none() => Some(format!("no {TIINGO_ENV} set")),
        "stooq" if keys.stooq.is_none() => Some(format!(
            "no {STOOQ_ENV} set (Stooq needs a key since March 2026)"
        )),
        _ => None,
    }
}

/// Ids with an implementation, whether or not they are usable right now.
pub fn known(id: &str) -> bool {
    DEFAULT_ORDER.contains(&id)
}

/// The chain order: `BEEFMASTER_DATA_SOURCES` when set and valid, else [`DEFAULT_ORDER`].
pub fn order_from(env: Option<&str>) -> Vec<&'static str> {
    let picked: Vec<&'static str> = env
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter_map(|s| {
            DEFAULT_ORDER
                .iter()
                .copied()
                .find(|k| k.eq_ignore_ascii_case(s))
        })
        .fold(Vec::new(), |mut v, k| {
            if !v.contains(&k) {
                v.push(k);
            }
            v
        });
    if picked.is_empty() {
        DEFAULT_ORDER.to_vec()
    } else {
        picked
    }
}

/// The fallback source for `id` (not `yahoo`), or `None` when it is unknown or needs a key
/// that is not set ([`skip_reason`] says which).
pub fn build(id: &str, keys: &Keys) -> Option<Box<dyn DailySource>> {
    match id {
        "cboe" => Some(Box::new(Cboe)),
        "fred" => Some(Box::new(Fred)),
        "stooq" => clean(keys.stooq.clone()).map(|key| Box::new(Stooq { key }) as _),
        "tiingo" => clean(keys.tiingo.clone()).map(|key| Box::new(Tiingo { key }) as _),
        _ => None,
    }
}

// ------------------------------------------------------------------- dates

/// Days since 1970-01-01 of a civil date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// `YYYY-MM-DD` (ignoring anything after the day, like `T00:00:00Z`) or `MM/DD/YYYY` ->
/// Unix seconds at [`SESSION_SECS`].
pub fn session_time(s: &str) -> Option<i64> {
    let s = s.trim().trim_matches('"');
    let (y, m, d) = if s.contains('/') {
        let mut p = s.split('/');
        let m: i64 = p.next()?.trim().parse().ok()?;
        let d: i64 = p.next()?.trim().parse().ok()?;
        let y: i64 = p.next()?.trim().parse().ok()?;
        (y, m, d)
    } else {
        let date = s.get(..10)?;
        let mut p = date.split('-');
        let y: i64 = p.next()?.parse().ok()?;
        let m: i64 = p.next()?.parse().ok()?;
        let d: i64 = p.next()?.parse().ok()?;
        (y, m, d)
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1800..=9999).contains(&y) {
        return None;
    }
    Some(days_from_civil(y, m, d) * 86_400 + SESSION_SECS)
}

/// Unix seconds -> `YYYY-MM-DD` (UTC).
pub fn ymd(t: i64) -> String {
    let (y, m, d) = civil_from_days(t.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

// --------------------------------------------------------------- CSV helpers

fn flat(t: i64, v: f64) -> Bar {
    Bar {
        t,
        open: v,
        high: v,
        low: v,
        close: v,
        adj_close: v,
        volume: 0.0,
    }
}

/// Finite number, or `None` for blanks and FRED's `.` for a missing day.
fn cell(s: Option<&str>) -> Option<f64> {
    s?.trim()
        .trim_matches('"')
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
}

fn finish(mut bars: Vec<Bar>, start: i64, end: i64) -> Vec<Bar> {
    bars.retain(|b| b.t >= start && b.t <= end);
    bars.sort_by_key(|b| b.t);
    bars.dedup_by_key(|b| b.t);
    bars
}

/// A body that is not a CSV with the expected first header cell is an API error (a sign-in
/// wall, a rate-limit page, `No data`), reported with its first characters.
fn csv_rows<'a>(
    body: &'a str,
    first_header: &[&str],
) -> Result<std::iter::Skip<std::str::Lines<'a>>> {
    let head = body
        .trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap_or_default();
    let first = head
        .split(',')
        .next()
        .unwrap_or_default()
        .trim()
        .trim_matches('"');
    if !first_header.iter().any(|h| first.eq_ignore_ascii_case(h)) {
        let snippet: String = body.trim().chars().take(80).collect();
        return Err(Error::Api(format!("not a CSV: {snippet}")));
    }
    Ok(body.trim_start_matches('\u{feff}').lines().skip(1))
}

fn get_text(agent: &ureq::Agent, url: &str) -> Result<String> {
    match agent.get(url).call() {
        Ok(r) => r
            .into_string()
            .map_err(|e| Error::Http(format!("read body: {e}"))),
        Err(ureq::Error::Status(404, _)) => Err(Error::Api("not found".into())),
        Err(ureq::Error::Status(code, _)) => Err(Error::Http(format!("status {code}"))),
        Err(e) => Err(Error::Http(e.to_string())),
    }
}

// --------------------------------------------------------------------- Cboe

/// Cboe's free index history files (`cdn.cboe.com`), the source of truth for the VIX family.
pub struct Cboe;

/// Yahoo symbol -> Cboe file stem.
pub const CBOE_SYMBOLS: [(&str, &str); 6] = [
    ("^VIX", "VIX"),
    ("^VIX9D", "VIX9D"),
    ("^VIX3M", "VIX3M"),
    ("^VIX6M", "VIX6M"),
    ("^VVIX", "VVIX"),
    ("^SKEW", "SKEW"),
];

fn cboe_stem(symbol: &str) -> Option<&'static str> {
    CBOE_SYMBOLS
        .iter()
        .find(|(y, _)| y.eq_ignore_ascii_case(symbol))
        .map(|(_, c)| *c)
}

/// Parse a Cboe history CSV: `DATE,OPEN,HIGH,LOW,CLOSE` or `DATE,<VALUE>` (VVIX, SKEW),
/// dates `MM/DD/YYYY`. Bad rows are skipped.
pub fn parse_cboe(body: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
    let mut bars = Vec::new();
    for line in csv_rows(body, &["DATE"])? {
        let f: Vec<&str> = line.split(',').collect();
        let Some(t) = f.first().and_then(|d| session_time(d)) else {
            continue;
        };
        if f.len() >= 5 {
            let (Some(o), Some(h), Some(l), Some(c)) = (
                cell(f.get(1).copied()),
                cell(f.get(2).copied()),
                cell(f.get(3).copied()),
                cell(f.get(4).copied()),
            ) else {
                continue;
            };
            // Early VIX rows carry 0 for a missing open/high/low; fall back to the close.
            let fix = |x: f64| if x > 0.0 { x } else { c };
            bars.push(Bar {
                t,
                open: fix(o),
                high: fix(h).max(c),
                low: fix(l).min(c),
                close: c,
                adj_close: c,
                volume: 0.0,
            });
        } else if let Some(v) = cell(f.get(1).copied()) {
            bars.push(flat(t, v));
        }
    }
    Ok(finish(bars, start, end))
}

impl DailySource for Cboe {
    fn id(&self) -> &'static str {
        "cboe"
    }
    fn supports(&self, symbol: &str) -> bool {
        cboe_stem(symbol).is_some()
    }
    fn fetch(&self, agent: &ureq::Agent, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
        let stem = cboe_stem(symbol).ok_or_else(|| Error::Api(format!("cboe has no {symbol}")))?;
        let url =
            format!("https://cdn.cboe.com/api/global/us_indices/daily_prices/{stem}_History.csv");
        parse_cboe(&get_text(agent, &url)?, start, end)
    }
}

// --------------------------------------------------------------------- FRED

/// FRED's keyless CSV download (`fredgraph.csv`): rates, spreads and other macro series.
pub struct Fred;

/// Yahoo yield symbols -> the FRED series quoting the same yield in percent.
pub const FRED_ALIASES: [(&str, &str); 4] = [
    ("^TNX", "DGS10"),
    ("^IRX", "DTB3"),
    ("^FVX", "DGS5"),
    ("^TYX", "DGS30"),
];

/// Prefix that names any FRED series, e.g. `FRED:BAMLH0A0HYM2` (high-yield spread).
pub const FRED_PREFIX: &str = "FRED:";

/// The FRED series id behind `symbol`, if any (letters, digits and `_` only).
pub fn fred_series(symbol: &str) -> Option<String> {
    if let Some((_, id)) = FRED_ALIASES
        .iter()
        .find(|(y, _)| y.eq_ignore_ascii_case(symbol))
    {
        return Some((*id).to_owned());
    }
    let upper = symbol.trim().to_ascii_uppercase();
    let id = upper.strip_prefix(FRED_PREFIX)?;
    let ok = !id.is_empty()
        && id.len() <= 40
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    ok.then(|| id.to_owned())
}

/// Parse `observation_date,<ID>` (or the older `DATE,<ID>`) rows; `.` marks a missing day.
pub fn parse_fred(body: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
    let mut bars = Vec::new();
    for line in csv_rows(body, &["observation_date", "DATE"])? {
        let mut f = line.split(',');
        let Some(t) = f.next().and_then(session_time) else {
            continue;
        };
        if let Some(v) = cell(f.next()) {
            bars.push(flat(t, v));
        }
    }
    Ok(finish(bars, start, end))
}

impl DailySource for Fred {
    fn id(&self) -> &'static str {
        "fred"
    }
    fn supports(&self, symbol: &str) -> bool {
        fred_series(symbol).is_some()
    }
    fn fetch(&self, agent: &ureq::Agent, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
        let id = fred_series(symbol).ok_or_else(|| Error::Api(format!("fred has no {symbol}")))?;
        let url = format!(
            "https://fred.stlouisfed.org/graph/fredgraph.csv?id={id}&cosd={}&coed={}",
            ymd(start),
            ymd(end)
        );
        parse_fred(&get_text(agent, &url)?, start, end)
    }
}

// ------------------------------------------------------------ stock tickers

/// A plain US stock or ETF ticker (`AAPL`, `BRK-B`, `BF.B`): no `^` index, `=` currency or
/// FRED series. Returned lower-case with `.` as `-`, the form Stooq and Tiingo use.
pub fn us_ticker(symbol: &str) -> Option<String> {
    let s = symbol.trim();
    let ok = !s.is_empty()
        && s.len() <= 10
        && s.as_bytes()[0].is_ascii_alphabetic()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
    ok.then(|| s.to_ascii_lowercase().replace('.', "-"))
}

// -------------------------------------------------------------------- Stooq

/// Stooq's daily CSV (`stooq.com/q/d/l`), with the key in `STOOQ_API_KEY`. Stooq publishes
/// prices already adjusted for splits and dividends, so `adj_close` is the close.
pub struct Stooq {
    key: String,
}

/// Whether a body is an HTML page rather than data.
fn looks_like_html(body: &str) -> bool {
    let head: String = body
        .trim_start_matches('\u{feff}')
        .trim_start()
        .chars()
        .take(512)
        .collect::<String>()
        .to_ascii_lowercase();
    head.starts_with('<') || head.contains("<html") || head.contains("<!doctype")
}

/// Parse `Date,Open,High,Low,Close,Volume` rows (ISO dates). `No data` is an API error for
/// that symbol; an HTML page (Stooq's answer without a valid key) is an error that starts
/// with [`STOOQ_HTML`].
pub fn parse_stooq(body: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
    if looks_like_html(body) {
        return Err(Error::Api(format!("{STOOQ_HTML} (check {STOOQ_ENV})")));
    }
    let mut bars = Vec::new();
    for line in csv_rows(body, &["Date"])? {
        let f: Vec<&str> = line.split(',').collect();
        let Some(t) = f.first().and_then(|d| session_time(d)) else {
            continue;
        };
        let (Some(o), Some(h), Some(l), Some(c)) = (
            cell(f.get(1).copied()),
            cell(f.get(2).copied()),
            cell(f.get(3).copied()),
            cell(f.get(4).copied()),
        ) else {
            continue;
        };
        if c <= 0.0 {
            continue;
        }
        bars.push(Bar {
            t,
            open: o,
            high: h,
            low: l,
            close: c,
            adj_close: c,
            volume: cell(f.get(5).copied()).unwrap_or(0.0),
        });
    }
    Ok(finish(bars, start, end))
}

impl DailySource for Stooq {
    fn id(&self) -> &'static str {
        "stooq"
    }
    fn supports(&self, symbol: &str) -> bool {
        us_ticker(symbol).is_some()
    }
    fn fetch(&self, agent: &ureq::Agent, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
        let t = us_ticker(symbol).ok_or_else(|| Error::Api(format!("stooq has no {symbol}")))?;
        // The key rides in the query string, so no error below may include the URL: ureq's
        // transport errors print it, hence only their kind is kept.
        let resp = agent
            .get("https://stooq.com/q/d/l/")
            .query("s", &format!("{t}.us"))
            .query("i", "d")
            .query("d1", &ymd(start).replace('-', ""))
            .query("d2", &ymd(end).replace('-', ""))
            .query(STOOQ_KEY_PARAM, &self.key)
            .call();
        let body = match resp {
            Ok(r) => r
                .into_string()
                .map_err(|_| Error::Http("stooq: could not read the body".into()))?,
            Err(ureq::Error::Status(404, _)) => return Err(Error::Api("not found".into())),
            Err(ureq::Error::Status(code @ (401 | 403), _)) => {
                return Err(Error::Api(format!(
                    "{STOOQ_HTML}: status {code} (check {STOOQ_ENV})"
                )))
            }
            Err(ureq::Error::Status(code, _)) => return Err(Error::Http(format!("status {code}"))),
            Err(ureq::Error::Transport(e)) => {
                return Err(Error::Http(format!("stooq: {}", e.kind())))
            }
        };
        parse_stooq(&body, start, end)
    }
    fn unavailable(&self, err: &Error) -> Option<String> {
        match err {
            Error::Api(m) if m.starts_with(STOOQ_HTML) => Some(format!(
                "Stooq sent an HTML page instead of CSV: check {STOOQ_ENV}"
            )),
            _ => None,
        }
    }
}

// ------------------------------------------------------------------- Tiingo

/// Tiingo end-of-day prices (free account key in `TIINGO_API_KEY`). Its ticker list keeps
/// delisted companies, which is what a survivor-free universe needs.
pub struct Tiingo {
    key: String,
}

/// Parse Tiingo's `/tiingo/daily/<t>/prices` JSON array. Raw OHLC, `adjClose` as
/// `adj_close`, like Yahoo. A non-array body (an error object) is an API error.
pub fn parse_tiingo(v: &Value, start: i64, end: i64) -> Result<Vec<Bar>> {
    let Some(rows) = v.as_array() else {
        let detail = v
            .get("detail")
            .and_then(Value::as_str)
            .unwrap_or("unexpected response");
        return Err(Error::Api(format!("tiingo: {detail:.120}")));
    };
    let num = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    let mut bars = Vec::with_capacity(rows.len());
    for r in rows {
        let Some(t) = r.get("date").and_then(Value::as_str).and_then(session_time) else {
            continue;
        };
        let (Some(o), Some(h), Some(l), Some(c)) = (
            num(r, "open"),
            num(r, "high"),
            num(r, "low"),
            num(r, "close"),
        ) else {
            continue;
        };
        if c <= 0.0 {
            continue;
        }
        bars.push(Bar {
            t,
            open: o,
            high: h,
            low: l,
            close: c,
            adj_close: num(r, "adjClose").filter(|x| *x > 0.0).unwrap_or(c),
            volume: num(r, "volume").unwrap_or(0.0),
        });
    }
    Ok(finish(bars, start, end))
}

impl DailySource for Tiingo {
    fn id(&self) -> &'static str {
        "tiingo"
    }
    fn supports(&self, symbol: &str) -> bool {
        us_ticker(symbol).is_some()
    }
    fn fetch(&self, agent: &ureq::Agent, symbol: &str, start: i64, end: i64) -> Result<Vec<Bar>> {
        let t = us_ticker(symbol).ok_or_else(|| Error::Api(format!("tiingo has no {symbol}")))?;
        let url = format!("https://api.tiingo.com/tiingo/daily/{t}/prices");
        // The token goes in a header, so it never appears in a URL, a log or an error.
        let resp = agent
            .get(&url)
            .query("startDate", &ymd(start))
            .query("endDate", &ymd(end))
            .set("Authorization", &format!("Token {}", self.key))
            .set("Accept", "application/json")
            .call();
        let v: Value = match resp {
            Ok(r) => r
                .into_json()
                .map_err(|e| Error::Parse(format!("tiingo json: {e}")))?,
            Err(ureq::Error::Status(404, _)) => return Err(Error::Api("not found".into())),
            Err(ureq::Error::Status(code @ (401 | 403), _)) => {
                return Err(Error::Http(format!("status {code} (check {TIINGO_ENV})")))
            }
            Err(ureq::Error::Status(code, _)) => return Err(Error::Http(format!("status {code}"))),
            Err(e) => return Err(Error::Http(e.to_string())),
        };
        parse_tiingo(&v, start, end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: i64 = 86_400;

    fn day(s: &str) -> i64 {
        session_time(s).unwrap()
    }

    #[test]
    fn dates() {
        assert_eq!(day("1970-01-02"), D + SESSION_SECS);
        assert_eq!(day("01/02/1970"), D + SESSION_SECS);
        assert_eq!(day("2024-03-01T00:00:00.000Z"), day("03/01/2024"));
        assert_eq!(ymd(day("2024-02-29")), "2024-02-29");
        assert!(session_time("13/01/2024").is_none());
        assert!(session_time("garbage").is_none());
        assert!(session_time("").is_none());
    }

    #[test]
    fn order_env() {
        assert_eq!(order_from(None), DEFAULT_ORDER.to_vec());
        assert_eq!(order_from(Some("")), DEFAULT_ORDER.to_vec());
        assert_eq!(
            order_from(Some("Tiingo, yahoo,tiingo,bogus")),
            vec!["tiingo", "yahoo"]
        );
        assert_eq!(order_from(Some("bogus")), DEFAULT_ORDER.to_vec());
        assert!(known("stooq") && !known("polygon"));
    }

    #[test]
    fn keyed_sources_need_a_key() {
        let none = Keys::default();
        assert!(build("tiingo", &none).is_none());
        assert!(build("tiingo", &Keys::new(Some("  ".into()), None)).is_none());
        assert_eq!(
            build("tiingo", &Keys::new(Some("k".into()), None))
                .unwrap()
                .id(),
            "tiingo"
        );
        assert!(build("yahoo", &none).is_none());
        assert_eq!(build("cboe", &none).unwrap().id(), "cboe");
        // Stooq: left out without a key, with a reason a status view can show.
        assert!(build("stooq", &none).is_none());
        assert!(skip_reason("stooq", &none).unwrap().contains(STOOQ_ENV));
        assert!(skip_reason("tiingo", &none).unwrap().contains(TIINGO_ENV));
        assert!(skip_reason("cboe", &none).is_none());
        let k = Keys::new(None, Some(" s ".into()));
        assert_eq!(build("stooq", &k).unwrap().id(), "stooq");
        assert!(skip_reason("stooq", &k).is_none());
        let dbg = format!(
            "{:?}",
            Keys::new(Some("secret-t".into()), Some("secret-s".into()))
        );
        assert!(!dbg.contains("secret"), "{dbg}");
    }

    #[test]
    fn stooq_html_takes_the_source_out() {
        let page = "<!DOCTYPE html>\n<html><body>Get your API key</body></html>";
        let err = parse_stooq(page, 0, 1).unwrap_err();
        assert!(
            matches!(&err, Error::Api(m) if m.starts_with(STOOQ_HTML)),
            "{err}"
        );
        let s = Stooq { key: "k".into() };
        assert!(s.unavailable(&err).unwrap().contains(STOOQ_ENV));
        // "No data" is about one symbol, not the source.
        let nodata = parse_stooq("No data", 0, 1).unwrap_err();
        assert!(s.unavailable(&nodata).is_none());
        assert!(s.unavailable(&Error::Http("status 500".into())).is_none());
        assert!(looks_like_html("  \u{feff}<html>") && !looks_like_html("Date,Open\n"));
    }

    #[test]
    fn symbol_routing() {
        assert!(Cboe.supports("^VIX3M") && Cboe.supports("^vvix") && !Cboe.supports("SPY"));
        assert_eq!(fred_series("^TNX").as_deref(), Some("DGS10"));
        assert_eq!(
            fred_series("fred:bamlh0a0hym2").as_deref(),
            Some("BAMLH0A0HYM2")
        );
        assert!(fred_series("FRED:").is_none());
        assert!(fred_series("FRED:A&B").is_none());
        assert!(fred_series("SPY").is_none());
        assert_eq!(us_ticker("BRK.B").as_deref(), Some("brk-b"));
        assert_eq!(us_ticker("SPY").as_deref(), Some("spy"));
        for bad in ["^VIX", "EURUSD=X", "FRED:DGS10", "", "1ABC", "A/B"] {
            assert!(us_ticker(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn cboe_ohlc_and_single_value() {
        let vix = "DATE,OPEN,HIGH,LOW,CLOSE\n01/02/1990,0,0,0,17.24\n01/03/1990,17.5,18.3,17.0,18.19\nbad,row\n01/04/1990,,,,\n";
        let b = parse_cboe(vix, 0, i64::MAX).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(
            (b[0].open, b[0].high, b[0].low, b[0].close),
            (17.24, 17.24, 17.24, 17.24)
        );
        assert_eq!(b[1].high, 18.3);
        assert_eq!(ymd(b[1].t), "1990-01-03");

        let skew = "\u{feff}DATE,SKEW\n01/02/1990,126.09\n01/03/1990,123.34\n";
        let s = parse_cboe(skew, day("1990-01-03"), i64::MAX).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].close, 123.34);
        assert_eq!(s[0].adj_close, 123.34);
    }

    #[test]
    fn fred_skips_missing_days() {
        let body = "observation_date,DGS10\n2024-01-01,.\n2024-01-02,3.95\n2024-01-03,3.91\n";
        let b = parse_fred(body, 0, i64::MAX).unwrap();
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].close, 3.95);
        let old = "DATE,DTB3\n2024-01-02,5.2\n";
        assert_eq!(parse_fred(old, 0, i64::MAX).unwrap().len(), 1);
        assert!(matches!(parse_fred("<html>", 0, 1), Err(Error::Api(_))));
    }

    #[test]
    fn stooq_rows_and_no_data() {
        let body = "Date,Open,High,Low,Close,Volume\n2024-01-03,470.0,472.0,468.0,471.0,1000\n2024-01-02,472.2,473.7,470.5,472.65,123456\n2024-01-04,0,0,0,0,0\n";
        let b = parse_stooq(body, 0, i64::MAX).unwrap();
        assert_eq!(b.len(), 2);
        assert!(b[0].t < b[1].t, "sorted oldest first");
        assert_eq!(b[0].volume, 123456.0);
        assert_eq!(b[0].adj_close, b[0].close);
        assert!(
            matches!(parse_stooq("No data", 0, 1), Err(Error::Api(m)) if m.contains("No data"))
        );
    }

    #[test]
    fn tiingo_json_and_error_object() {
        let v: Value = serde_json::from_str(
            r#"[{"date":"2024-01-02T00:00:00.000Z","open":472.2,"high":473.7,"low":470.5,
                 "close":472.65,"volume":123456,"adjClose":465.1},
                {"date":"2024-01-03T00:00:00.000Z","open":null,"high":1,"low":1,"close":1}]"#,
        )
        .unwrap();
        let b = parse_tiingo(&v, 0, i64::MAX).unwrap();
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].close, b[0].adj_close), (472.65, 465.1));
        let err: Value =
            serde_json::from_str(r#"{"detail":"Error: Ticker 'ZZZZ' not found"}"#).unwrap();
        assert!(matches!(parse_tiingo(&err, 0, 1), Err(Error::Api(m)) if m.contains("ZZZZ")));
    }
}
