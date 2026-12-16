//! Point-in-time S&P 500 membership, so a backtest can start from the names that were in the
//! index on its first day instead of today's survivors.
//!
//! The data is fja05680/sp500 (<https://github.com/fja05680/sp500>, MIT licence, (c) Farrell
//! J. Aultman): `S&P 500 Historical Components & Changes (Updated).csv`, one row per change date
//! from 1996-01-02, each listing every member on that date as a quoted comma list. Its notes:
//! - Tickers are the ones used at the time; a later company can reuse one.
//! - Rows hold 487 to 507 names; the 1996-2000 rows may miss a few.
//! - The author updates it every couple of months, so it lags S&P announcements.
//! - Membership only: no prices. Yahoo has no history for most delisted names.
//!
//! [`load_sp500`] downloads it from `raw.githubusercontent.com` once a week and keeps the
//! parsed table under `<cache>/membership/`. A failed download falls back to the cached copy,
//! however old. The parser is pure and tested on a fixture; no test touches the network.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::sources::{session_time, ymd};
use crate::{Error, Result};

/// The history file on the repo's default branch (`master`), URL-encoded (`&` and spaces).
pub const SP500_HISTORY_URL: &str = "https://raw.githubusercontent.com/fja05680/sp500/master/\
S%26P%20500%20Historical%20Components%20%26%20Changes%20%28Updated%29.csv";
/// Attribution shown next to anything built from the file.
pub const SP500_ATTRIBUTION: &str =
    "S&P 500 membership: github.com/fja05680/sp500 (MIT licence, (c) Farrell J. Aultman)";
/// A cached table younger than this is used without a download.
pub const SP500_TTL: i64 = 7 * 86_400;
/// Fewer rows than this means a truncated or wrong file, not the history.
const MIN_ROWS: usize = 2;

/// Index membership by change date: on any day, the members are those of the last row on or
/// before that day.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Membership {
    /// `(day, sorted tickers)`, oldest first; `day` is Unix seconds at
    /// [`crate::sources::SESSION_SECS`].
    rows: Vec<(i64, Vec<String>)>,
}

impl Membership {
    /// Build from `(date, tickers)` rows in any order. Tickers are upper-cased, sorted and
    /// de-duplicated; a later row on the same day replaces an earlier one.
    pub fn from_rows(mut rows: Vec<(i64, Vec<String>)>) -> Self {
        for (_, t) in &mut rows {
            for s in t.iter_mut() {
                *s = s.trim().to_ascii_uppercase();
            }
            t.retain(|s| !s.is_empty());
            t.sort();
            t.dedup();
        }
        rows.sort_by_key(|r| r.0);
        let mut out: Vec<(i64, Vec<String>)> = Vec::with_capacity(rows.len());
        for r in rows {
            match out.last_mut() {
                Some(last) if last.0 == r.0 => *last = r,
                _ => out.push(r),
            }
        }
        Self { rows: out }
    }

    /// Members on `t` (Unix seconds, any time of that day), sorted. Empty before the first row.
    pub fn members_on(&self, t: i64) -> Vec<String> {
        let day = t.div_euclid(86_400);
        let i = self.rows.partition_point(|r| r.0.div_euclid(86_400) <= day);
        i.checked_sub(1)
            .map(|i| self.rows[i].1.clone())
            .unwrap_or_default()
    }

    /// Members on a `YYYY-MM-DD` date.
    pub fn members_on_ymd(&self, date: &str) -> Result<Vec<String>> {
        let t = session_time(date).ok_or_else(|| Error::Parse(format!("bad date {date}")))?;
        Ok(self.members_on(t))
    }

    /// The latest list in the file (the file's "today").
    pub fn latest(&self) -> Vec<String> {
        self.rows.last().map(|r| r.1.clone()).unwrap_or_default()
    }

    /// First and last change dates, `YYYY-MM-DD`.
    pub fn span(&self) -> Option<(String, String)> {
        Some((ymd(self.rows.first()?.0), ymd(self.rows.last()?.0)))
    }

    /// First and last change dates as Unix seconds.
    pub fn span_secs(&self) -> Option<(i64, i64)> {
        Some((self.rows.first()?.0, self.rows.last()?.0))
    }

    /// Number of change dates.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
}

/// The file's ticker form (`BRK.B`, `BF.B`) as Yahoo spells it (`BRK-B`).
pub fn yahoo_symbol(ticker: &str) -> String {
    ticker.trim().to_ascii_uppercase().replace('.', "-")
}

/// Parse the history CSV: header `date,tickers`, then `YYYY-MM-DD,"A,AAPL,..."` rows. Rows
/// with a bad date are skipped; a body that is not this CSV (an HTML error page, a
/// rate-limit notice) or holds fewer than two rows is an error.
pub fn parse_sp500_history(body: &str) -> Result<Membership> {
    let body = body.trim_start_matches('\u{feff}');
    let mut lines = body.lines();
    let head = lines.next().unwrap_or_default().trim();
    let cols: Vec<String> = head
        .split(',')
        .map(|c| c.trim().trim_matches('"').to_ascii_lowercase())
        .collect();
    if cols.first().map(String::as_str) != Some("date")
        || cols.get(1).map(String::as_str) != Some("tickers")
    {
        let snippet: String = body.trim().chars().take(80).collect();
        return Err(Error::Api(format!(
            "sp500 history: not the expected CSV: {snippet}"
        )));
    }
    let mut rows = Vec::new();
    for line in lines {
        let line = line.trim();
        let Some((date, rest)) = line.split_once(',') else {
            continue;
        };
        let Some(t) = session_time(date) else {
            continue;
        };
        let tickers: Vec<String> = rest
            .trim()
            .trim_matches('"')
            .split(',')
            .map(str::to_owned)
            .collect();
        rows.push((t, tickers));
    }
    let m = Membership::from_rows(rows);
    if m.len() < MIN_ROWS {
        return Err(Error::Parse(format!(
            "sp500 history: only {} rows",
            m.len()
        )));
    }
    Ok(m)
}

#[derive(Serialize, Deserialize)]
struct CachedMembership {
    fetched_at: i64,
    url: String,
    membership: Membership,
}

/// Where the parsed table is cached.
pub fn cache_path(cache_dir: &Path) -> PathBuf {
    cache_dir.join("membership").join("sp500_history.json")
}

fn load_cached(cache_dir: &Path) -> Option<CachedMembership> {
    serde_json::from_slice(&std::fs::read(cache_path(cache_dir)).ok()?).ok()
}

fn store_cached(cache_dir: &Path, c: &CachedMembership) {
    let p = cache_path(cache_dir);
    let Some(dir) = p.parent() else { return };
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let tmp = p.with_extension("json.tmp");
    if let Ok(bytes) = serde_json::to_vec(c) {
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

/// How [`load_sp500`] got the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Cached copy younger than [`SP500_TTL`].
    Cache,
    /// Downloaded just now.
    Download,
    /// The download failed; an older cached copy was used.
    StaleCache,
}

/// The S&P 500 history: the cached table when fresh, else downloaded, parsed and cached. A
/// failed download serves any cached copy before it returns the error.
pub fn load_sp500(agent: &ureq::Agent, cache_dir: &Path, now: i64) -> Result<(Membership, Origin)> {
    let cached = load_cached(cache_dir).filter(|c| !c.membership.is_empty());
    if let Some(c) = cached.as_ref() {
        if now - c.fetched_at < SP500_TTL {
            return Ok((c.membership.clone(), Origin::Cache));
        }
    }
    let fetched = download(agent).and_then(|body| parse_sp500_history(&body));
    match (fetched, cached) {
        (Ok(m), _) => {
            store_cached(
                cache_dir,
                &CachedMembership {
                    fetched_at: now,
                    url: SP500_HISTORY_URL.to_owned(),
                    membership: m.clone(),
                },
            );
            Ok((m, Origin::Download))
        }
        (Err(_), Some(c)) => Ok((c.membership, Origin::StaleCache)),
        (Err(e), None) => Err(e),
    }
}

/// Write `m` to the cache as if downloaded at `fetched_at` (tests and offline seeding).
pub fn store_sp500(cache_dir: &Path, m: &Membership, fetched_at: i64) {
    store_cached(
        cache_dir,
        &CachedMembership {
            fetched_at,
            url: SP500_HISTORY_URL.to_owned(),
            membership: m.clone(),
        },
    );
}

/// Read only the cache, never the network (for status views that must not block).
pub fn cached_sp500(cache_dir: &Path) -> Option<Membership> {
    load_cached(cache_dir)
        .map(|c| c.membership)
        .filter(|m| !m.is_empty())
}

fn download(agent: &ureq::Agent) -> Result<String> {
    match agent.get(SP500_HISTORY_URL).call() {
        Ok(r) => r
            .into_string()
            .map_err(|e| Error::Http(format!("sp500 history body: {e}"))),
        Err(ureq::Error::Status(code, _)) => {
            Err(Error::Http(format!("sp500 history: status {code}")))
        }
        Err(e) => Err(Error::Http(format!("sp500 history: {e}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Same layout as the real file: header, quoted lists, a ticker that leaves (OLD), one that
    /// joins (NEW), one that leaves and comes back (BACK), and the `BF.B` class-share form.
    const FIXTURE: &str = "date,tickers\n\
1996-01-02,\"AAPL,OLD,BACK,BF.B\"\n\
2001-06-25,\"AAPL,BACK,BF.B,OLD,NEW\"\n\
not-a-date,\"ZZZ\"\n\
2010-03-01,\"NEW,AAPL,BF.B\"\n\
2015-01-05,\"AAPL,BACK,BF.B,NEW\"\n";

    fn day(s: &str) -> i64 {
        session_time(s).unwrap()
    }

    #[test]
    fn members_on_dates() {
        let m = parse_sp500_history(FIXTURE).unwrap();
        assert_eq!(m.len(), 4, "the bad-date row is skipped");
        assert!(
            m.members_on(day("1995-12-29")).is_empty(),
            "before the file"
        );
        assert_eq!(
            m.members_on(day("1996-01-02")),
            vec!["AAPL", "BACK", "BF.B", "OLD"],
            "sorted"
        );
        // Any time of the change day counts as that day, and days between rows carry over.
        assert_eq!(m.members_on(day("2001-06-25") - 14 * 3600).len(), 5);
        assert_eq!(m.members_on(day("2001-06-24")).len(), 4);
        assert_eq!(
            m.members_on_ymd("2012-07-04").unwrap(),
            vec!["AAPL", "BF.B", "NEW"]
        );
        assert_eq!(m.latest(), vec!["AAPL", "BACK", "BF.B", "NEW"]);
        assert_eq!(m.members_on(day("2030-01-01")), m.latest());
        assert_eq!(
            m.span(),
            Some(("1996-01-02".to_owned(), "2015-01-05".to_owned()))
        );
        assert!(m.members_on_ymd("2012-13-01").is_err());
    }

    #[test]
    fn rejects_html_and_short_files() {
        assert!(matches!(
            parse_sp500_history("<!DOCTYPE html><html>404</html>"),
            Err(Error::Api(m)) if m.contains("not the expected CSV")
        ));
        assert!(parse_sp500_history("date,tickers\n2001-01-02,\"A\"\n").is_err());
        let crlf = FIXTURE.replace('\n', "\r\n");
        assert_eq!(parse_sp500_history(&crlf).unwrap().len(), 4);
    }

    #[test]
    fn same_day_rows_and_case() {
        let m = Membership::from_rows(vec![
            (
                day("2000-01-03"),
                vec!["b".into(), " a ".into(), "B".into()],
            ),
            (day("1999-01-04"), vec!["X".into()]),
            (day("2000-01-03"), vec!["C".into()]),
        ]);
        assert_eq!(m.len(), 2);
        assert_eq!(m.members_on(day("2000-01-03")), vec!["C"]);
        assert_eq!(yahoo_symbol("brk.b"), "BRK-B");
    }

    #[test]
    fn cache_roundtrip_without_network() {
        let dir = std::env::temp_dir().join(format!("bm-data-pit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(cached_sp500(&dir).is_none());
        let m = parse_sp500_history(FIXTURE).unwrap();
        store_cached(
            &dir,
            &CachedMembership {
                fetched_at: 1_000,
                url: SP500_HISTORY_URL.into(),
                membership: m.clone(),
            },
        );
        assert_eq!(cached_sp500(&dir).as_ref(), Some(&m));
        // Fresh: served from the cache, so the agent is never used.
        let agent = ureq::AgentBuilder::new().build();
        let (got, origin) = load_sp500(&agent, &dir, 1_000 + 60).unwrap();
        assert_eq!((got, origin), (m, Origin::Cache));
        std::fs::write(cache_path(&dir), b"garbage").unwrap();
        assert!(cached_sp500(&dir).is_none(), "corrupt cache is a miss");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn url_is_encoded() {
        assert!(SP500_HISTORY_URL.starts_with("https://raw.githubusercontent.com/fja05680/sp500/"));
        assert!(!SP500_HISTORY_URL.contains(' ') && !SP500_HISTORY_URL.contains('&'));
    }
}
