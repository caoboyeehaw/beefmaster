//! How much a backtest on today's S&P 500 list flatters itself: `bm-lab survivorship`.
//!
//! It compares the members on a start date (point-in-time, from fja05680/sp500 via
//! `bm_data::membership`) with the latest list in the file, and checks which start-date members
//! the price chain can still serve. The `sp500pit` universe in `cli` uses the same pieces to run
//! the factor baskets on the start-date members instead of today's.
//!
//! The engine still intersects every symbol's calendar (`bm-backtest` `Market::build`), so a
//! member that delisted mid-window, or whose history starts late, cannot sit in a basket. Those
//! members are counted and listed, never dropped silently, and every table built on the rest is
//! still an upper bound: the names that died are exactly the ones missing.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use bm_core::Bar;
use bm_data::membership::{yahoo_symbol, Membership, SP500_ATTRIBUTION};
use bm_data::Yahoo;

use crate::cli::{cache_dir, parse_date, write};
use crate::report::ymd;

/// A first bar this close to the start, or a last bar this close to the end, counts as covering
/// it (weekends, holidays, a late fill on the last day).
pub const COVER_SLACK: i64 = 10 * 86_400;

/// What the price chain has for one member over the window.
#[derive(Debug, Clone, PartialEq)]
pub enum PriceStatus {
    /// Bars cover the whole window: the member can sit in a basket.
    Full,
    /// Bars exist but start late or stop early (delisted, renamed, a reused ticker): the engine
    /// cannot hold it for the whole window, so it is left out of baskets and counted.
    Partial { first: i64, last: i64 },
    /// No source served it (most delisted names on the keyless chain).
    NoData(String),
    /// Not checked (only `--all` checks members that are still in the index).
    Unchecked,
}

impl PriceStatus {
    pub fn label(&self) -> &'static str {
        match self {
            PriceStatus::Full => "full",
            PriceStatus::Partial { .. } => "partial",
            PriceStatus::NoData(_) => "no_data",
            PriceStatus::Unchecked => "unchecked",
        }
    }
}

/// Classify a series against the window `[start, end]`.
pub fn classify(bars: &[Bar], start: i64, end: i64) -> PriceStatus {
    match (bars.first(), bars.last()) {
        (Some(f), Some(l)) if f.t <= start + COVER_SLACK && l.t >= end - COVER_SLACK => {
            PriceStatus::Full
        }
        (Some(f), Some(l)) => PriceStatus::Partial {
            first: f.t,
            last: l.t,
        },
        _ => PriceStatus::NoData("no bars".into()),
    }
}

/// The survivorship comparison for one start date.
#[derive(Debug, Clone)]
pub struct Report {
    /// The start date asked for (Unix seconds).
    pub date: i64,
    /// The file's first and last change dates.
    pub span: (i64, i64),
    pub start_members: Vec<String>,
    pub today_members: Vec<String>,
    /// Today's members that were not members on the start date: a today's-list backtest
    /// holds them from the start, with hindsight.
    pub joined_since: Vec<String>,
    /// Start-date members no longer in the index: a today's-list backtest never holds them.
    pub left_since: Vec<String>,
    /// Price status of each start-date member, in `start_members` order.
    pub prices: Vec<(String, PriceStatus)>,
}

impl Report {
    pub fn count(&self, label: &str) -> usize {
        self.prices
            .iter()
            .filter(|(_, p)| p.label() == label)
            .count()
    }

    /// Start-date members a basket can use (full history over the window).
    pub fn usable(&self) -> Vec<String> {
        self.prices
            .iter()
            .filter(|(_, p)| *p == PriceStatus::Full)
            .map(|(s, _)| s.clone())
            .collect()
    }

    /// Share of today's list that a today's-list backtest holds with hindsight.
    pub fn joined_share(&self) -> f64 {
        share(self.joined_since.len(), self.today_members.len())
    }

    /// Share of the start-date list that a today's-list backtest never holds.
    pub fn left_share(&self) -> f64 {
        share(self.left_since.len(), self.start_members.len())
    }
}

fn share(n: usize, d: usize) -> f64 {
    if d == 0 {
        0.0
    } else {
        n as f64 / d as f64
    }
}

/// Compare the members on `date` with the file's latest list. `price` gives each start-date
/// member's status (`None` = not checked). Tickers are in Yahoo's form (`BRK-B`).
pub fn build(
    m: &Membership,
    date: i64,
    mut price: impl FnMut(&str) -> Option<PriceStatus>,
) -> Result<Report, String> {
    let span = m.span_secs().ok_or("membership file is empty")?;
    if date < span.0 {
        return Err(format!(
            "{} is before the membership file starts ({})",
            ymd(date),
            ymd(span.0)
        ));
    }
    let start: Vec<String> = yahoo_list(&m.members_on(date));
    let today: Vec<String> = yahoo_list(&m.latest());
    let s: BTreeSet<&String> = start.iter().collect();
    let t: BTreeSet<&String> = today.iter().collect();
    let joined_since = today.iter().filter(|x| !s.contains(x)).cloned().collect();
    let left_since = start.iter().filter(|x| !t.contains(x)).cloned().collect();
    let prices = start
        .iter()
        .map(|x| (x.clone(), price(x).unwrap_or(PriceStatus::Unchecked)))
        .collect();
    Ok(Report {
        date,
        span,
        start_members: start,
        today_members: today,
        joined_since,
        left_since,
        prices,
    })
}

fn yahoo_list(l: &[String]) -> Vec<String> {
    let mut v: Vec<String> = l.iter().map(|x| yahoo_symbol(x)).collect();
    v.sort();
    v.dedup();
    v
}

/// The markdown report.
pub fn render_md(r: &Report) -> String {
    let mut md = String::new();
    let d = ymd(r.date);
    let today = ymd(r.span.1);
    let _ = writeln!(md, "### Survivorship check: S&P 500 on {d} vs {today}\n");
    let _ = writeln!(
        md,
        "| | names | share |\n|---|---:|---:|\n\
         | Members on {d} | {} | |\n\
         | Members on {today} (latest in the file) | {} | |\n\
         | Today's members that were not members on {d} | {} | {:.0}% of today's list |\n\
         | {d} members that have since left | {} | {:.0}% of the {d} list |\n",
        r.start_members.len(),
        r.today_members.len(),
        r.joined_since.len(),
        100.0 * r.joined_share(),
        r.left_since.len(),
        100.0 * r.left_share(),
    );
    let checked = r.prices.len() - r.count("unchecked");
    let _ = writeln!(
        md,
        "Prices for the {d} members ({checked} of {} checked on the source chain):\n\n\
         | status | members |\n|---|---:|\n\
         | full history over the window | {} |\n\
         | partial (starts late or stops early) | {} |\n\
         | no data from any source | {} |\n\
         | not checked (still in the index) | {} |\n",
        r.prices.len(),
        r.count("full"),
        r.count("partial"),
        r.count("no_data"),
        r.count("unchecked"),
    );
    let _ = writeln!(
        md,
        "A backtest on today's list holds the {} names that joined since {d} from day one, \
         picked with hindsight, and never holds the {} that left, which include the failures. \
         Its results are an upper bound. The `sp500pit` universe starts from the {d} list, but \
         the engine still drops members without full history (partial and no-data rows above), \
         so it is an upper bound too, only a smaller one.\n",
        r.joined_since.len(),
        r.left_since.len()
    );
    let _ = writeln!(md, "Left since {d}: {}\n", r.left_since.join(", "));
    let _ = writeln!(md, "Joined since {d}: {}\n", r.joined_since.join(", "));
    let _ = writeln!(
        md,
        "Tickers are as used at the time and can be reused by a later company, and a ticker \
         change (ANTM to ELV) counts as one leave and one join, so both counts include renames; \
         the 1996-2000 lists may miss a few names. {SP500_ATTRIBUTION}."
    );
    md
}

/// One row per start-date member: `symbol,in_index_today,status,first_bar,last_bar,detail`.
pub fn members_csv(r: &Report) -> String {
    let today: BTreeSet<&String> = r.today_members.iter().collect();
    let mut csv = String::from("symbol,in_index_today,status,first_bar,last_bar,detail\n");
    for (s, p) in &r.prices {
        let (f, l, detail) = match p {
            PriceStatus::Partial { first, last } => (ymd(*first), ymd(*last), String::new()),
            PriceStatus::NoData(e) => (String::new(), String::new(), e.replace(',', ";")),
            _ => (String::new(), String::new(), String::new()),
        };
        let _ = writeln!(
            csv,
            "{s},{},{},{f},{l},{detail}",
            today.contains(s),
            p.label()
        );
    }
    csv
}

/// Price status of `sym` over `[from, to]` on the chain (one attempt; the cache makes reruns
/// cheap).
pub fn check_prices(y: &Yahoo, sym: &str, from: i64, to: i64) -> PriceStatus {
    match y.history(sym, from, to, "1d") {
        Ok(b) => classify(&b, from, to),
        Err(e) => PriceStatus::NoData(e.to_string().chars().take(160).collect()),
    }
}

/// Default start date when none is given: the lab's usual 20-year window.
pub const DEFAULT_DATE: &str = "2005-01-03";

/// The app's survivorship card: membership from the cache or a download, prices from the disk
/// cache only (no price downloads, so it answers in a moment). Members with nothing cached
/// count as not checked; `bm-lab survivorship` checks them on the source chain.
pub fn summary(y: &Yahoo, date: Option<&str>) -> Result<bm_core::SurvivorshipSummary, String> {
    let date = date
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .unwrap_or(DEFAULT_DATE);
    let t = parse_date(date)?;
    let (m, origin) = y.sp500_membership().map_err(|e| e.to_string())?;
    let now = bm_data::now();
    // A cache ends at its last fetch, so "full" allows the cache's age as well.
    let r = build(&m, t, |s| {
        y.cached_daily(s).map(|b| match classify(&b, t, now) {
            PriceStatus::Partial { first, last } if first <= t + COVER_SLACK => {
                if last >= now - 30 * 86_400 {
                    PriceStatus::Full
                } else {
                    PriceStatus::Partial { first, last }
                }
            }
            p => p,
        })
    })?;
    Ok(to_summary(&r, origin))
}

/// The bindings type for a report.
pub fn to_summary(r: &Report, origin: bm_data::membership::Origin) -> bm_core::SurvivorshipSummary {
    use bm_data::membership::Origin;
    let n = |l: &str| r.count(l) as u32;
    bm_core::SurvivorshipSummary {
        date: ymd(r.date),
        file_first: ymd(r.span.0),
        file_last: ymd(r.span.1),
        start_count: r.start_members.len() as u32,
        today_count: r.today_members.len() as u32,
        joined_since: r.joined_since.clone(),
        left_since: r.left_since.clone(),
        prices_full: n("full"),
        prices_partial: n("partial"),
        prices_no_data: n("no_data"),
        prices_unchecked: n("unchecked"),
        prices_checked: "disk cache only (run bm-lab survivorship --all to check every member)"
            .into(),
        origin: match origin {
            Origin::Cache => "cache",
            Origin::Download => "download",
            Origin::StaleCache => "stale cache",
        }
        .into(),
        attribution: SP500_ATTRIBUTION.into(),
    }
}

const USAGE: &str = "usage: bm-lab survivorship [--date 2005-01-03] [--all] [--out docs/lab]
  Compares the S&P 500 members on --date (point-in-time, from github.com/fja05680/sp500) with
  the latest list, and checks which start-date members the price chain can serve from --date
  to today. By default only the members that have since left are checked (today's members are
  assumed to have data); --all checks every start-date member. Writes survivorship.md and
  survivorship_members.csv to --out.";

struct Opts {
    date: i64,
    all: bool,
    out: PathBuf,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        date: parse_date("2005-01-03")?,
        all: false,
        out: PathBuf::from("docs/lab"),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--date" | "--from" => o.date = parse_date(val()?)?,
            "--all" => o.all = true,
            "--out" => o.out = PathBuf::from(val()?),
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    Ok(o)
}

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(e) => return Err(format!("{e}\n{USAGE}")),
    };
    let y = Yahoo::new(cache_dir());
    let (m, origin) = y.sp500_membership().map_err(|e| e.to_string())?;
    eprintln!("S&P 500 membership: {} change dates ({origin:?})", m.len());
    let latest: BTreeSet<String> = m.latest().iter().map(|s| yahoo_symbol(s)).collect();
    let now = bm_data::now();
    let report = build(&m, o.date, |s| {
        (o.all || !latest.contains(s)).then(|| check_prices(&y, s, o.date, now))
    })?;
    for (id, why) in y.skipped_sources() {
        eprintln!("  source {id} skipped: {why}");
    }
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let md = render_md(&report);
    write(&o.out.join("survivorship.md"), &md)?;
    write(
        &o.out.join("survivorship_members.csv"),
        &members_csv(&report),
    )?;
    println!("{md}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bm_data::membership::parse_sp500_history;
    use bm_data::sources::session_time;

    const FIXTURE: &str = "date,tickers\n\
2000-01-03,\"AAPL,ENRNQ,BRK.B,GONE\"\n\
2008-06-02,\"AAPL,BRK.B,GONE,NEW\"\n\
2020-03-02,\"AAPL,BRK.B,NEW,LATE\"\n";

    fn day(s: &str) -> i64 {
        session_time(s).unwrap()
    }

    fn bars(from: i64, to: i64) -> Vec<Bar> {
        (0..)
            .map(|i| from + i * 86_400)
            .take_while(|t| *t <= to)
            .map(|t| Bar {
                t,
                open: 1.0,
                high: 1.0,
                low: 1.0,
                close: 1.0,
                adj_close: 1.0,
                volume: 1.0,
            })
            .collect()
    }

    #[test]
    fn classify_windows() {
        let (s, e) = (day("2005-01-03"), day("2006-01-03"));
        assert_eq!(classify(&bars(s + 3 * 86_400, e), s, e), PriceStatus::Full);
        assert!(matches!(
            classify(&bars(s, e - 60 * 86_400), s, e),
            PriceStatus::Partial { .. }
        ));
        assert!(matches!(
            classify(&bars(s + 60 * 86_400, e), s, e),
            PriceStatus::Partial { .. }
        ));
        assert!(matches!(classify(&[], s, e), PriceStatus::NoData(_)));
    }

    #[test]
    fn report_counts_joined_left_and_missing_prices() {
        let m = parse_sp500_history(FIXTURE).unwrap();
        let r = build(&m, day("2001-05-01"), |s| match s {
            "AAPL" => Some(PriceStatus::Full),
            "ENRNQ" => Some(PriceStatus::NoData("not found".into())),
            "GONE" => Some(PriceStatus::Partial {
                first: day("2000-01-03"),
                last: day("2012-01-03"),
            }),
            _ => None,
        })
        .unwrap();
        assert_eq!(r.start_members, vec!["AAPL", "BRK-B", "ENRNQ", "GONE"]);
        assert_eq!(r.today_members, vec!["AAPL", "BRK-B", "LATE", "NEW"]);
        assert_eq!(r.joined_since, vec!["LATE", "NEW"]);
        assert_eq!(r.left_since, vec!["ENRNQ", "GONE"]);
        assert_eq!((r.joined_share(), r.left_share()), (0.5, 0.5));
        assert_eq!(
            (
                r.count("full"),
                r.count("partial"),
                r.count("no_data"),
                r.count("unchecked")
            ),
            (1, 1, 1, 1)
        );
        assert_eq!(r.usable(), vec!["AAPL"]);
        let md = render_md(&r);
        assert!(md.contains("| no data from any source | 1 |"), "{md}");
        assert!(md.contains("Left since 2001-05-01: ENRNQ, GONE"), "{md}");
        assert!(md.contains("fja05680/sp500"));
        let csv = members_csv(&r);
        assert!(
            csv.contains("GONE,false,partial,2000-01-03,2012-01-03,"),
            "{csv}"
        );
        assert!(csv.contains("ENRNQ,false,no_data,,,not found"), "{csv}");
        assert!(csv.contains("BRK-B,true,unchecked"), "{csv}");
        assert!(build(&m, day("1990-01-02"), |_| None).is_err());
    }

    #[test]
    fn summary_from_cache_without_network() {
        let dir = std::env::temp_dir().join(format!("bm-lab-surv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let m = parse_sp500_history(FIXTURE).unwrap();
        bm_data::membership::store_sp500(&dir, &m, bm_data::now());
        let y = Yahoo::with_sources(dir.clone(), &["cboe"], Default::default());
        let s = summary(&y, Some("2001-05-01")).unwrap();
        assert_eq!((s.start_count, s.today_count), (4, 4));
        assert_eq!(s.left_since, vec!["ENRNQ", "GONE"]);
        assert_eq!(s.joined_since, vec!["LATE", "NEW"]);
        assert_eq!(s.prices_unchecked, 4, "nothing cached");
        assert_eq!(s.origin, "cache");
        assert_eq!(s.file_last, "2020-03-02");
        assert!(summary(&y, Some("garbage")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn args() {
        let a = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let o = parse(&a("--date 2010-01-04 --all --out /tmp/x")).unwrap();
        assert_eq!(o.date, parse_date("2010-01-04").unwrap());
        assert!(o.all);
        assert!(parse(&a("--bogus")).is_err());
        assert!(matches!(parse(&a("--help")), Err(e) if e.is_empty()));
    }
}
