//! `bm-lab fetch`: fill the daily cache from the source chain (`bm_data::sources`) and write
//! which source served each symbol, so a lab run on real prices can say where every series
//! came from. Run it on a machine that can reach the data hosts (the cloud sandbox cannot);
//! later lab runs then read the cache.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use bm_data::Yahoo;

use crate::cli::{cache_dir, parse_date, universe_symbols, write, UNIVERSES};
use crate::universe::HIGHVOL_POOL;

/// Market-signal and macro series every lab run can use: the VIX term structure (Cboe),
/// Treasury yields, credit and curve series (FRED), and the ETFs the blend signals read.
pub const SIGNALS: &[&str] = &[
    "^VIX",
    "^VIX9D",
    "^VIX3M",
    "^VIX6M",
    "^VVIX",
    "^SKEW",
    "^IRX",
    "^TNX",
    "FRED:DGS2",
    "FRED:T10Y2Y",
    "FRED:BAMLH0A0HYM2",
    "FRED:BAMLC0A0CM",
    "FRED:DFF",
    "SPY",
    "AGG",
    "HYG",
    "IEF",
    "RSP",
];

const USAGE: &str = "usage: bm-lab fetch [--universe signals|index|tech|highrisk|biotech|highvol|assets|largecap|pairs|all[,..]] \
[--symbols A,B] [--from 2000-01-01] [--source yahoo|cboe|fred|tiingo|stooq] [--out docs/lab/data_sources.csv]
  Fills the daily cache (BEEFMASTER_HOME/cache) from the source chain and writes one row per
  symbol: the source that served it, its first and last bar, the bar count, or the error.
  The chain order is yahoo,cboe,fred,tiingo,stooq; BEEFMASTER_DATA_SOURCES reorders it, and
  Tiingo joins only when TIINGO_API_KEY is set, Stooq only when STOOQ_API_KEY is set (it has
  needed a key since March 2026). FRED:<SERIES> names any FRED series.";

struct Opts {
    symbols: BTreeSet<String>,
    from: i64,
    source: Option<String>,
    out: PathBuf,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        symbols: BTreeSet::new(),
        from: parse_date("2000-01-01")?,
        source: None,
        out: PathBuf::from("docs/lab/data_sources.csv"),
    };
    let mut universes: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || {
            it.next()
                .map(String::as_str)
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--help" | "-h" => return Err(String::new()),
            "--universe" => universes.extend(val()?.split(',').map(|s| s.trim().to_owned())),
            "--symbols" => o.symbols.extend(
                val()?
                    .split(',')
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty()),
            ),
            "--from" => o.from = parse_date(val()?)?,
            "--source" => {
                let s = val()?.to_ascii_lowercase();
                if !bm_data::sources::known(&s) {
                    return Err(format!("unknown source '{s}'"));
                }
                o.source = Some(s);
            }
            "--out" => o.out = PathBuf::from(val()?),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if universes.is_empty() && o.symbols.is_empty() {
        universes.push("signals".into());
    }
    for u in universes {
        let names: Vec<String> = if u == "all" {
            std::iter::once("signals".to_owned())
                .chain(UNIVERSES.iter().map(|s| s.to_string()))
                .collect()
        } else {
            vec![u]
        };
        for n in names {
            match n.as_str() {
                "signals" => o.symbols.extend(SIGNALS.iter().map(|s| s.to_string())),
                "highvol" => o.symbols.extend(HIGHVOL_POOL.iter().map(|s| s.to_string())),
                other => {
                    let syms = universe_symbols(other, &[], None);
                    if syms.is_empty() {
                        return Err(format!("unknown universe '{other}'"));
                    }
                    o.symbols.extend(syms);
                }
            }
        }
    }
    Ok(o)
}

/// One output row.
pub struct Row {
    pub symbol: String,
    pub source: String,
    pub first: String,
    pub last: String,
    pub bars: usize,
    pub error: String,
}

/// The CSV for `rows` (commas in errors become semicolons).
pub fn csv(rows: &[Row]) -> String {
    let mut out = String::from("symbol,source,first_bar,last_bar,bars,error\n");
    for r in rows {
        let _ = writeln!(
            out,
            "{},{},{},{},{},{}",
            r.symbol,
            r.source,
            r.first,
            r.last,
            r.bars,
            r.error.replace([',', '\n'], ";")
        );
    }
    out
}

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Ok(o) => o,
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        Err(e) => return Err(e),
    };
    let y = Yahoo::new(cache_dir());
    let to = bm_data::now();
    eprintln!(
        "fetching {} symbols from {} (cache: {})",
        o.symbols.len(),
        o.source
            .clone()
            .unwrap_or_else(|| y.source_ids().join(", ")),
        cache_dir().display()
    );
    let mut rows = Vec::with_capacity(o.symbols.len());
    let (mut ok, mut failed) = (0usize, 0usize);
    for s in &o.symbols {
        let res = match &o.source {
            Some(src) => y.history_from(src, s, o.from, to),
            None => y.history(s, o.from, to, "1d"),
        };
        let row = match res {
            Ok(b) if !b.is_empty() => {
                ok += 1;
                Row {
                    symbol: s.clone(),
                    source: y.source_of(s).unwrap_or("unknown").to_owned(),
                    first: bm_data::sources::ymd(b[0].t),
                    last: bm_data::sources::ymd(b[b.len() - 1].t),
                    bars: b.len(),
                    error: String::new(),
                }
            }
            other => {
                failed += 1;
                let error = match other {
                    Err(e) => e.to_string(),
                    Ok(_) => "no bars".into(),
                };
                eprintln!("  {s}: {error}");
                Row {
                    symbol: s.clone(),
                    source: String::new(),
                    first: String::new(),
                    last: String::new(),
                    bars: 0,
                    error,
                }
            }
        };
        rows.push(row);
    }
    if let Some(dir) = o.out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    write(&o.out, &csv(&rows))?;
    eprintln!("{ok} fetched, {failed} failed -> {}", o.out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn defaults_to_signals() {
        let o = parse(&[]).unwrap();
        assert!(o.symbols.contains("^VIX3M") && o.symbols.contains("FRED:BAMLH0A0HYM2"));
        assert!(o.source.is_none());
    }

    #[test]
    fn universes_symbols_and_source() {
        let o = parse(&args("--universe index --symbols NVDA,MU --source Tiingo")).unwrap();
        for s in ["SPY", "QQQ", "NVDA", "MU"] {
            assert!(o.symbols.contains(s), "{s}");
        }
        assert!(
            !o.symbols.contains("^VIX"),
            "signals only by default or by name"
        );
        assert_eq!(o.source.as_deref(), Some("tiingo"));
        assert!(parse(&args("--universe all")).unwrap().symbols.len() > 50);
        assert!(parse(&args("--universe nope")).is_err());
        assert!(parse(&args("--source polygon")).is_err());
        assert_eq!(parse(&args("--help")).err().as_deref(), Some(""));
    }

    #[test]
    fn csv_escapes_errors() {
        let r = Row {
            symbol: "ZZZZ".into(),
            source: String::new(),
            first: String::new(),
            last: String::new(),
            bars: 0,
            error: "yahoo: not found, stooq: No data".into(),
        };
        assert_eq!(
            csv(&[r]),
            "symbol,source,first_bar,last_bar,bars,error\nZZZZ,,,,0,yahoo: not found; stooq: No data\n"
        );
    }
}
