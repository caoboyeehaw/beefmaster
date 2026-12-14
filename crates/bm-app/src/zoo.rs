//! The strategy zoo's leaderboard in the app (the Blend tab's Zoo view). `bm-lab zoo` writes
//! `docs/lab/zoo/leaderboard.csv`: every strategy x symbol row the lab tested, ranked on its
//! yearly out-of-sample folds, with bootstrap intervals, PSR and the deflated Sharpe ratio. This
//! module reads it (`zoo_leaderboard`: filter, sort) and turns picked rows into an unsaved
//! allocating blend for the editor (`zoo_blend`). Backtest-only: nothing here trades.
//!
//! The app's own catalog sweep (`sweep.rs`, "Run every strategy") saves rows of the same shape
//! under `<home>/zoo/sweep/`; the leaderboard merges the newest sweep with the lab's rows and
//! labels each row's `source` ("lab folds" or "app sweep, <date>") so the view can filter.
//!
//! Commands: `zoo_leaderboard {dir?, filter?}`, `zoo_blend {rows, weighting?, regime_sma?,
//! vix_max?, regime?, allow_puts?, name?}`.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use bm_blend::alloc::regime_nodes_with;
use bm_blend::{Blend, SleeveSpec, WeightMode, Weighting, MAX_PERIOD, MAX_SLEEVES};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// Where lab rows come from (`ZooRow::source`).
pub const LAB_SOURCE: &str = "lab folds";

/// One leaderboard row (one strategy on one symbol or basket, over all its folds).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ZooRow {
    /// Position on the lab's leaderboard (1 = best).
    pub rank: u32,
    /// At least five full folds: ranked ahead of the rest.
    pub ranked: bool,
    pub strategy: String,
    pub symbols: Vec<String>,
    /// The lab result file the row came from (`tech`, `wheel/custom`, ...).
    pub group: String,
    /// Trades puts: never in a blend unless asked.
    pub puts: bool,
    /// Option strategy (synthetic Black-Scholes prices).
    pub options: bool,
    /// Speculative or small-cap names (the lab's widest cost tier).
    pub high_beta: bool,
    /// Every fold starts in early January (the strict blend pool).
    pub aligned: bool,
    /// Today's catalog can run it as a blend sleeve.
    pub runnable: bool,
    pub folds: u32,
    pub full_folds: u32,
    pub first: String,
    pub last: String,
    pub years: f64,
    pub cagr: f64,
    /// Mean over stdev of the full yearly folds.
    pub sharpe: f64,
    /// Drawdown at fold ends.
    pub max_dd: f64,
    /// Buy-and-hold of the same symbols over the same folds.
    pub bh_cagr: f64,
    /// Share of folds that beat buy-and-hold.
    pub hit_rate: f64,
    /// 90% bootstrap intervals of CAGR and Sharpe (None: fewer than five full folds).
    pub cagr_lo: Option<f64>,
    pub cagr_hi: Option<f64>,
    pub sharpe_lo: Option<f64>,
    pub sharpe_hi: Option<f64>,
    /// Probabilistic Sharpe ratio against 0 (as if it were the only strategy tried).
    pub psr: Option<f64>,
    /// Deflated Sharpe ratio (corrected for every row tested).
    pub dsr: Option<f64>,
    /// DSR at least 0.95: not explained by luck alone.
    pub survives: bool,
    /// The configuration the lab chose for the last fold.
    pub last_cfg: String,
    /// "lab folds" (the shipped leaderboard) or "app sweep, <date>" (this machine's sweep).
    pub source: String,
}

impl ZooRow {
    /// From the app's own catalog sweep, not the lab.
    pub fn from_sweep(&self) -> bool {
        self.source != LAB_SOURCE
    }
}

/// Which rows the leaderboard shows, by where they came from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ZooSource {
    #[default]
    All,
    /// The shipped lab leaderboard only.
    Lab,
    /// The newest app sweep only.
    Sweep,
}

/// What to sort the leaderboard by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ZooSort {
    /// The lab's own order (rank 1 first).
    #[default]
    Rank,
    Sharpe,
    Cagr,
    Dsr,
    Psr,
    /// Smallest drawdown first.
    MaxDd,
    HitRate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ZooFilter {
    /// Words that must all appear in the strategy, symbols or group (any case).
    pub text: String,
    pub hide_puts: bool,
    pub hide_options: bool,
    pub hide_high_beta: bool,
    /// Only rows that pass the deflated Sharpe test.
    pub only_survivors: bool,
    /// Only rows today's catalog can run as a sleeve.
    pub only_runnable: bool,
    pub sort: ZooSort,
    /// Flip the sort's natural order (best first; rank 1 first).
    pub reverse: bool,
    /// Rows returned (0 = all that match).
    pub limit: u32,
    /// Lab rows, sweep rows or both.
    pub source: ZooSource,
}

impl Default for ZooFilter {
    fn default() -> Self {
        Self {
            text: String::new(),
            hide_puts: true,
            hide_options: false,
            hide_high_beta: false,
            only_survivors: false,
            only_runnable: false,
            sort: ZooSort::Rank,
            reverse: false,
            limit: 300,
            source: ZooSource::All,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZooLeaderboard {
    /// The folder read.
    pub dir: String,
    /// Rows on the leaderboard (strategies tested).
    pub total: u32,
    /// Rows passing the deflated Sharpe test, of all.
    pub survivors: u32,
    /// Rows matching the filter (before the limit).
    pub matched: u32,
    pub rows: Vec<ZooRow>,
    /// False for a leaderboard written before the luck columns: no intervals, PSR or DSR.
    pub has_luck: bool,
    /// Rows from the lab and from the app sweep (of `total`).
    pub lab_rows: u32,
    pub sweep_rows: u32,
    /// The newest app sweep merged in (None: never run here).
    pub sweep: Option<crate::sweep::SweepSummary>,
    /// Why the lab leaderboard could not be read, when sweep rows are shown without it.
    pub lab_error: Option<String>,
}

/// A row to put in a blend (a [`ZooRow`] works as is: extra fields are ignored).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ZooPick {
    pub strategy: String,
    pub symbols: Vec<String>,
}

/// `zoo_blend`'s arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ZooBlendSpec {
    /// At most 12 rows (one sleeve each, catalog default parameters, equal shares).
    pub rows: Vec<ZooPick>,
    /// How the ALLOCATE re-weights over time (`fixed` = the equal shares as written).
    pub weighting: WeightMode,
    /// Risk on only while the regime symbol closes above its N-day SMA (0 = no trend filter).
    pub regime_sma: u32,
    /// Risk on only while VIX is below this (0 = no VIX filter).
    pub vix_max: f64,
    /// The regime symbol the conditions read.
    pub regime: String,
    /// Put strategies are refused unless this is set.
    pub allow_puts: bool,
    /// Blend name (empty = made from the picks).
    pub name: String,
}

impl Default for ZooBlendSpec {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            weighting: WeightMode::Equal,
            regime_sma: 0,
            vix_max: 0.0,
            regime: "SPY".into(),
            allow_puts: false,
            name: String::new(),
        }
    }
}

// ------------------------------------------------------------------ reading

/// Parse `leaderboard.csv` by its header (columns may move; the luck columns may be missing).
pub fn parse(text: &str) -> Result<(Vec<ZooRow>, bool), String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let head: Vec<&str> = lines
        .next()
        .ok_or("leaderboard.csv is empty")?
        .split(',')
        .map(str::trim)
        .collect();
    let col = |name: &str| head.iter().position(|h| *h == name);
    for need in ["strategy", "symbols", "sharpe_annual", "cagr"] {
        if col(need).is_none() {
            return Err(format!("leaderboard.csv has no `{need}` column"));
        }
    }
    let has_luck = col("dsr").is_some();
    let mut out = Vec::new();
    for (k, line) in lines.enumerate() {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != head.len() {
            return Err(format!(
                "leaderboard.csv line {}: {} fields, expected {}",
                k + 2,
                f.len(),
                head.len()
            ));
        }
        let s = |name: &str| col(name).map_or("", |i| f[i].trim());
        let num = |name: &str| s(name).parse::<f64>().ok().filter(|x| x.is_finite());
        let int = |name: &str| s(name).parse::<u32>().unwrap_or(0);
        let flag = |name: &str| s(name) == "true";
        let strategy = s("strategy").to_string();
        if strategy.is_empty() {
            return Err(format!("leaderboard.csv line {}: no strategy", k + 2));
        }
        out.push(ZooRow {
            rank: col("rank")
                .and_then(|i| f[i].trim().parse().ok())
                .unwrap_or(k as u32 + 1),
            ranked: flag("ranked"),
            strategy,
            symbols: s("symbols")
                .split('+')
                .filter(|x| !x.is_empty())
                .map(str::to_string)
                .collect(),
            group: s("source").to_string(),
            puts: flag("puts") || bm_blend::uses_puts(s("strategy")),
            options: flag("options_synthetic"),
            high_beta: flag("high_beta"),
            aligned: flag("calendar_aligned"),
            runnable: flag("app_runnable"),
            folds: int("folds"),
            full_folds: int("full_folds"),
            first: s("first_start").to_string(),
            last: s("last_end").to_string(),
            years: num("years").unwrap_or(0.0),
            cagr: num("cagr").unwrap_or(0.0),
            sharpe: num("sharpe_annual").unwrap_or(0.0),
            max_dd: num("max_dd_year_end").unwrap_or(0.0),
            bh_cagr: num("bh_cagr").unwrap_or(0.0),
            hit_rate: num("hit_rate_vs_bh").unwrap_or(0.0),
            cagr_lo: num("cagr_lo90"),
            cagr_hi: num("cagr_hi90"),
            sharpe_lo: num("sharpe_lo90"),
            sharpe_hi: num("sharpe_hi90"),
            psr: num("psr"),
            dsr: num("dsr"),
            survives: flag("survives_dsr"),
            last_cfg: s("last_cfg").to_string(),
            source: LAB_SOURCE.to_string(),
        });
    }
    Ok((out, has_luck))
}

/// Does the row pass `f` (sorting and the limit aside)?
pub fn matches(r: &ZooRow, f: &ZooFilter) -> bool {
    if (f.source == ZooSource::Lab && r.from_sweep())
        || (f.source == ZooSource::Sweep && !r.from_sweep())
        || (f.hide_puts && r.puts)
        || (f.hide_options && r.options)
        || (f.hide_high_beta && r.high_beta)
        || (f.only_survivors && !r.survives)
        || (f.only_runnable && !r.runnable)
    {
        return false;
    }
    let hay = format!(
        "{} {} {} {}",
        r.strategy,
        r.symbols.join("+"),
        r.group,
        r.source
    )
    .to_lowercase();
    f.text
        .split_whitespace()
        .all(|w| hay.contains(&w.to_lowercase()))
}

/// Order rows: the sort's natural order (rank ascending, metrics best first, drawdown smallest
/// first), `reverse` flips it; missing values last either way; ties by rank.
pub fn sort_rows(rows: &mut [ZooRow], sort: ZooSort, reverse: bool) {
    let key = |r: &ZooRow| -> Option<f64> {
        match sort {
            ZooSort::Rank => Some(-f64::from(r.rank)),
            ZooSort::Sharpe => Some(r.sharpe),
            ZooSort::Cagr => Some(r.cagr),
            ZooSort::Dsr => r.dsr,
            ZooSort::Psr => r.psr,
            ZooSort::MaxDd => Some(-r.max_dd),
            ZooSort::HitRate => Some(r.hit_rate),
        }
    };
    rows.sort_by(|a, b| {
        let o = match (key(a), key(b)) {
            (Some(x), Some(y)) => {
                let o = y.total_cmp(&x);
                if reverse {
                    o.reverse()
                } else {
                    o
                }
            }
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        o.then(a.rank.cmp(&b.rank))
    });
}

/// Filter, sort and cut the parsed rows.
pub fn select(rows: Vec<ZooRow>, f: &ZooFilter) -> (u32, Vec<ZooRow>) {
    let mut v: Vec<ZooRow> = rows.into_iter().filter(|r| matches(r, f)).collect();
    sort_rows(&mut v, f.sort, f.reverse);
    let matched = v.len() as u32;
    if f.limit > 0 {
        v.truncate(f.limit as usize);
    }
    (matched, v)
}

fn zoo_dir(dir: Option<PathBuf>) -> Result<PathBuf, String> {
    match dir {
        Some(d) => Ok(d),
        None => crate::blend_history::find_zoo().ok_or_else(|| {
            "docs/lab/zoo was not found next to the app; pass `dir` (the folder with leaderboard.csv)"
                .to_string()
        }),
    }
}

/// Read and filter `<dir>/leaderboard.csv` (`dir` defaults to the repository's docs/lab/zoo).
pub fn leaderboard(dir: Option<PathBuf>, f: &ZooFilter) -> Result<ZooLeaderboard, String> {
    leaderboard_with(dir, f, None)
}

fn read_lab(dir: Option<PathBuf>) -> Result<(PathBuf, Vec<ZooRow>, bool), String> {
    let dir = zoo_dir(dir)?;
    let path = dir.join("leaderboard.csv");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("read {}: {e} (run `bm-lab zoo` first)", path.display()))?;
    let (rows, luck) = parse(&text)?;
    Ok((dir, rows, luck))
}

/// The lab's rows merged with the newest app sweep with rows under `home` (if any), then filtered. Sweep
/// rows rank after the lab's (their own order, offset by the lab's row count). Without a
/// readable lab leaderboard the sweep's rows still show (`lab_error` says why); with neither,
/// the lab's error.
pub fn leaderboard_with(
    dir: Option<PathBuf>,
    f: &ZooFilter,
    home: Option<&Path>,
) -> Result<ZooLeaderboard, String> {
    let sweep = home.and_then(crate::sweep::latest_with_rows);
    let (dir, lab, has_luck, lab_error) = match (read_lab(dir), &sweep) {
        (Ok((d, rows, luck)), _) => (d.display().to_string(), rows, luck, None),
        (Err(e), Some(_)) => (String::new(), Vec::new(), true, Some(e)),
        (Err(e), None) => return Err(e),
    };
    Ok(merge(dir, lab, has_luck, sweep, lab_error, f))
}

fn merge(
    dir: String,
    lab: Vec<ZooRow>,
    has_luck: bool,
    sweep: Option<crate::sweep::CatalogSweep>,
    lab_error: Option<String>,
    f: &ZooFilter,
) -> ZooLeaderboard {
    let lab_rows = lab.len() as u32;
    let offset = lab.iter().map(|r| r.rank).max().unwrap_or(0);
    let mut rows = lab;
    let summary = sweep.as_ref().map(crate::sweep::CatalogSweep::summary);
    let mut sweep_rows = 0;
    if let Some(s) = sweep {
        sweep_rows = s.rows.len() as u32;
        rows.extend(s.rows.into_iter().map(|mut r| {
            r.rank += offset;
            if r.source.is_empty() || r.source == LAB_SOURCE {
                r.source = s.source.clone();
            }
            r
        }));
    }
    let total = rows.len() as u32;
    let survivors = rows.iter().filter(|r| r.survives).count() as u32;
    let (matched, rows) = select(rows, f);
    ZooLeaderboard {
        dir,
        total,
        survivors,
        matched,
        rows,
        has_luck,
        lab_rows,
        sweep_rows,
        sweep: summary,
        lab_error,
    }
}

// ------------------------------------------------------------------ blend

fn pct0(x: f64) -> String {
    let p = x * 100.0;
    if (p - p.round()).abs() < 0.05 {
        format!("{p:.0}%")
    } else {
        format!("{p:.2}%")
    }
}

/// An unsaved allocating blend from picked rows: one sleeve per row (catalog defaults), equal
/// shares rounded down to 0.01% (so they never sum above 100%), an optional trend / VIX regime
/// filter on the regime symbol (cash while risk is off). Validated.
pub fn build_blend(spec: &ZooBlendSpec, now: i64) -> Result<Blend, String> {
    let mut picks: Vec<SleeveSpec> = Vec::new();
    for r in &spec.rows {
        let strategy = r.strategy.trim().to_string();
        if strategy.is_empty() {
            return Err("a picked row has no strategy".into());
        }
        let symbols: Vec<String> = r
            .symbols
            .iter()
            .map(|s| s.trim().to_uppercase())
            .filter(|s| !s.is_empty())
            .collect();
        let s = SleeveSpec {
            strategy,
            symbols,
            params: Default::default(),
            weight: 0.0,
        };
        if !picks.iter().any(|p| p.key() == s.key()) {
            picks.push(s);
        }
    }
    if picks.is_empty() {
        return Err("pick at least one row".into());
    }
    if picks.len() > MAX_SLEEVES {
        return Err(format!(
            "a blend holds at most {MAX_SLEEVES} strategies ({} picked)",
            picks.len()
        ));
    }
    if !spec.allow_puts {
        let puts: Vec<String> = picks
            .iter()
            .filter(|p| bm_blend::uses_puts(&p.strategy))
            .map(SleeveSpec::label)
            .collect();
        if !puts.is_empty() {
            return Err(format!(
                "these rows trade puts: {} (unpick them, or allow put strategies)",
                puts.join(", ")
            ));
        }
    }
    if spec.regime_sma != 0 && !(2..=MAX_PERIOD).contains(&spec.regime_sma) {
        return Err(format!(
            "the trend filter's SMA is 2 to {MAX_PERIOD} days (0 = off)"
        ));
    }
    if !spec.vix_max.is_finite() || !(0.0..=200.0).contains(&spec.vix_max) {
        return Err("the VIX ceiling is 0 (off) to 200".into());
    }
    let n = picks.len();
    let w = (10_000.0 / n as f64).floor() / 10_000.0;
    for p in &mut picks {
        p.weight = w;
    }
    let weighting = (spec.weighting != WeightMode::Fixed).then(|| Weighting {
        mode: spec.weighting,
        ..Weighting::default()
    });
    let regime = match spec.regime.trim() {
        "" => "SPY".to_string(),
        r => r.to_uppercase(),
    };
    let nodes = regime_nodes_with(
        spec.regime_sma,
        spec.vix_max,
        &picks,
        &[],
        weighting.clone(),
        None,
    );
    let name = match spec.name.trim() {
        "" if n == 1 => format!("Zoo: {}", picks[0].label()),
        "" => format!("Zoo: {} and {} more", picks[0].strategy, n - 1),
        x => x.to_string(),
    };
    let mut filters = Vec::new();
    if spec.regime_sma > 0 {
        filters.push(format!(
            "while {regime} closes above its {}-day SMA",
            spec.regime_sma
        ));
    }
    if spec.vix_max > 0.0 {
        filters.push(format!("while VIX is below {}", spec.vix_max));
    }
    let mut desc = format!(
        "Picked from the strategy zoo leaderboard: {n} strateg{} at {} each, {}{}. Sleeves run with catalog defaults, not the configs the lab tuned each year, so a backtest here will differ from the leaderboard. Backtests do not guarantee live returns.",
        if n == 1 { "y" } else { "ies" },
        pct0(w),
        weighting.as_ref().map_or_else(|| "fixed shares".to_string(), Weighting::text),
        if filters.is_empty() {
            ", always invested".to_string()
        } else {
            format!("; risk on {} (cash otherwise)", filters.join(" and "))
        }
    );
    if desc.chars().count() > 500 {
        desc = desc.chars().take(500).collect();
    }
    let mut b = Blend {
        id: String::new(),
        name: name.chars().take(60).collect(),
        description: desc,
        symbols: vec![regime],
        nodes,
        updated: now,
    };
    b.validate()?;
    Ok(b)
}

fn to<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// `zoo_*` commands. `home` (the app's state folder) adds its newest catalog sweep to the
/// leaderboard.
pub fn dispatch(cmd: &str, a: &Value, home: Option<&Path>) -> Result<Value, String> {
    match cmd {
        "zoo_leaderboard" => {
            let dir = a
                .get("dir")
                .and_then(Value::as_str)
                .filter(|d| !d.trim().is_empty())
                .map(PathBuf::from);
            let f: ZooFilter = match a.get("filter") {
                None | Some(Value::Null) => ZooFilter::default(),
                Some(v) => serde_json::from_value(v.clone())
                    .map_err(|e| format!("argument `filter`: {e}"))?,
            };
            to(leaderboard_with(dir, &f, home)?)
        }
        "zoo_blend" => {
            let spec: ZooBlendSpec =
                serde_json::from_value(a.clone()).map_err(|e| format!("zoo_blend: {e}"))?;
            to(build_blend(&spec, crate::now())?)
        }
        _ => Err(format!("unknown command: {cmd}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HEAD: &str = "rank,ranked,strategy,symbols,source,puts,options_synthetic,high_beta,calendar_aligned,app_runnable,folds,full_folds,first_start,last_end,years,total_return,cagr,sharpe_annual,rank_score,vol_annual,max_dd_year_end,best_fold,worst_fold,bh_total_return,bh_cagr,bh_sharpe_annual,bh_max_dd_year_end,hit_rate_vs_bh,cagr_lo90,cagr_hi90,sharpe_lo90,sharpe_hi90,psr,dsr,survives_dsr,last_cfg";

    /// Five rows: a put row on top, a surviving stock row, an option row, a high-beta row and
    /// a row with too few folds for the luck columns.
    fn csv() -> String {
        [
            HEAD,
            "1,true,wheel,TSLA,highvol,true,true,false,false,true,10,9,2017-02-27,2026-12-08,9.78,10.75,0.2866,2.421,2.421,0.12,0.0000,0.52,0.13,21.2,0.3732,0.587,0.2614,0.600,0.1500,0.4100,1.200,4.500,0.9990,0.7000,false,dte=45;put_delta=0.15",
            "2,true,low_vol_stocks,AAPL+MSFT+NVDA,tech,false,false,false,false,true,10,9,2017-05-19,2026-12-08,9.56,7.50,0.2510,2.332,2.332,0.11,0.0000,0.46,0.02,15.5,0.3410,1.619,0.0752,0.300,0.1800,0.3200,1.400,5.100,0.9995,0.9700,true,top_frac=0.3",
            "3,true,covered_call,AVGO,highvol,false,true,false,false,true,7,7,2020-01-27,2026-12-08,6.86,3.25,0.2360,1.540,1.540,0.15,0.0000,0.40,0.05,10.8,0.4330,1.057,0.0341,0.286,0.1100,0.3600,0.900,3.100,0.9900,0.4000,false,default",
            "4,true,macd,MSTR,highrisk,false,false,true,true,true,8,7,2018-01-04,2026-12-08,8.90,9.00,0.3200,0.910,0.900,0.60,0.5500,2.10,-0.55,30.0,0.5000,0.700,0.7000,0.500,-0.0500,0.7000,0.100,1.900,0.9500,0.1000,false,fast=12",
            "5,false,rsi2,SPY,index,false,false,false,true,true,2,2,2024-01-04,2026-12-08,2.90,0.30,0.0950,1.100,1.100,0.05,0.0100,0.12,0.07,0.31,0.1000,1.200,0.0200,0.500,,,,,,,false,default",
        ]
        .join("\n")
            + "\n"
    }

    fn all() -> ZooFilter {
        ZooFilter {
            hide_puts: false,
            limit: 0,
            ..ZooFilter::default()
        }
    }

    #[test]
    fn parses_a_tiny_leaderboard() {
        let (rows, luck) = parse(&csv()).unwrap();
        assert!(luck);
        assert_eq!(rows.len(), 5);
        let r = &rows[1];
        assert_eq!(r.rank, 2);
        assert_eq!(r.symbols, ["AAPL", "MSFT", "NVDA"]);
        assert_eq!(r.group, "tech");
        assert!(r.survives && !r.puts && r.ranked && r.runnable);
        assert_eq!((r.cagr, r.sharpe, r.max_dd), (0.2510, 2.332, 0.0));
        assert_eq!(
            (r.cagr_lo, r.sharpe_hi, r.dsr),
            (Some(0.18), Some(5.1), Some(0.97))
        );
        assert!(rows[0].puts && rows[0].options);
        assert!(rows[3].high_beta);
        assert_eq!(
            (rows[4].psr, rows[4].dsr, rows[4].survives),
            (None, None, false)
        );
        assert_eq!(rows[0].last_cfg, "dte=45;put_delta=0.15");
        // An older file without the luck columns still reads.
        let old: String = csv()
            .lines()
            .map(|l| {
                let f: Vec<&str> = l.split(',').collect();
                [&f[..28], &f[35..]].concat().join(",")
            })
            .collect::<Vec<_>>()
            .join("\n");
        let (rows, luck) = parse(&old).unwrap();
        assert!(!luck && rows.len() == 5 && rows.iter().all(|r| r.dsr.is_none()));
        // Broken files say why.
        assert!(parse("").is_err());
        assert!(parse("rank,strategy\n1,macd").is_err());
        assert!(parse(&format!("{HEAD}\n1,true,macd")).is_err());
    }

    #[test]
    fn filters_and_sorts() {
        let (rows, _) = parse(&csv()).unwrap();
        // Puts are hidden by default.
        let (n, v) = select(rows.clone(), &ZooFilter::default());
        assert_eq!(n, 4);
        assert!(v.iter().all(|r| !r.puts));
        assert_eq!(v[0].rank, 2);
        let f = |g: ZooFilter| {
            select(rows.clone(), &g)
                .1
                .iter()
                .map(|r| r.rank)
                .collect::<Vec<_>>()
        };
        assert_eq!(f(all()), [1, 2, 3, 4, 5]);
        assert_eq!(
            f(ZooFilter {
                hide_options: true,
                ..all()
            }),
            [2, 4, 5]
        );
        assert_eq!(
            f(ZooFilter {
                hide_high_beta: true,
                ..all()
            }),
            [1, 2, 3, 5]
        );
        assert_eq!(
            f(ZooFilter {
                only_survivors: true,
                ..all()
            }),
            [2]
        );
        assert_eq!(
            f(ZooFilter {
                text: "aapl".into(),
                ..all()
            }),
            [2]
        );
        assert_eq!(
            f(ZooFilter {
                text: "highvol AVGO".into(),
                ..all()
            }),
            [3]
        );
        assert_eq!(
            f(ZooFilter {
                text: "nothing".into(),
                ..all()
            }),
            Vec::<u32>::new()
        );
        // Metrics best first; missing DSR last either way; drawdown smallest first.
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::Sharpe,
                ..all()
            }),
            [1, 2, 3, 5, 4]
        );
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::Cagr,
                ..all()
            }),
            [4, 1, 2, 3, 5]
        );
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::Dsr,
                ..all()
            }),
            [2, 1, 3, 4, 5]
        );
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::Dsr,
                reverse: true,
                ..all()
            }),
            [4, 3, 1, 2, 5]
        );
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::MaxDd,
                ..all()
            }),
            [1, 2, 3, 5, 4]
        );
        assert_eq!(
            f(ZooFilter {
                sort: ZooSort::Rank,
                reverse: true,
                ..all()
            }),
            [5, 4, 3, 2, 1]
        );
        // The limit cuts after sorting; matched counts before it.
        let (n, v) = select(
            rows.clone(),
            &ZooFilter {
                limit: 2,
                sort: ZooSort::Cagr,
                ..all()
            },
        );
        assert_eq!((n, v.len(), v[0].rank), (5, 2, 4));
        // Through the command, from a folder.
        let dir = std::env::temp_dir().join(format!("bm-zoo-lb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("leaderboard.csv"), csv()).unwrap();
        let v = dispatch(
            "zoo_leaderboard",
            &json!({ "dir": dir.display().to_string(), "filter": { "sort": "dsr", "hide_puts": false } }),
            None,
        )
        .unwrap();
        let lb: ZooLeaderboard = serde_json::from_value(v).unwrap();
        assert_eq!((lb.total, lb.survivors, lb.matched), (5, 1, 5));
        assert_eq!(lb.rows[0].strategy, "low_vol_stocks");
        let v = dispatch(
            "zoo_leaderboard",
            &json!({ "dir": dir.display().to_string() }),
            None,
        )
        .unwrap();
        assert_eq!(v["matched"], 4);
        assert!(dispatch("zoo_leaderboard", &json!({ "dir": "/no/such/zoo" }), None).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn pick(strategy: &str, symbols: &[&str]) -> ZooPick {
        ZooPick {
            strategy: strategy.into(),
            symbols: symbols.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn zoo_blend_builds_valid_allocators() {
        let spec = ZooBlendSpec {
            rows: vec![
                pick("macd", &["QQQ"]),
                pick("rsi2", &["spy"]),
                pick("donchian", &["IWM"]),
                pick("macd", &["QQQ"]),
            ],
            ..ZooBlendSpec::default()
        };
        let mut b = build_blend(&spec, 100).unwrap();
        assert!(b.id.is_empty() && b.is_allocator() && !b.uses_puts());
        assert_eq!(b.symbols, ["SPY"]);
        let s = b.sleeves();
        // The duplicate counts once; equal shares, at most 100%.
        assert_eq!(s.len(), 3);
        assert!(s.iter().all(|x| x.weight == 0.3333 && x.params.is_empty()));
        assert_eq!(s[1].symbols, ["SPY"]);
        let total: f64 = s.iter().map(|x| x.weight).sum();
        assert!(total <= 1.0 && total > 0.99);
        b.validate().unwrap();
        assert_eq!(b.name, "Zoo: macd and 2 more");
        assert!(b.description.contains("do not guarantee live returns"));
        assert!(b.is_dynamic(), "equal weighting rebalances");

        // Twelve rows are fine and stay at or under 100%; thirteen are refused.
        let syms = [
            "SPY", "QQQ", "IWM", "DIA", "XLK", "XLF", "XLE", "XLV", "XLU", "XLP", "XLB", "XLI",
            "XLY",
        ];
        let rows: Vec<ZooPick> = syms.iter().map(|s| pick("rsi2", &[s])).collect();
        let twelve = build_blend(
            &ZooBlendSpec {
                rows: rows[..12].to_vec(),
                ..ZooBlendSpec::default()
            },
            0,
        )
        .unwrap();
        let total: f64 = twelve.sleeves().iter().map(|x| x.weight).sum();
        assert!(twelve.sleeves().len() == 12 && total <= 1.0 && total > 0.99);
        let e = build_blend(
            &ZooBlendSpec {
                rows,
                ..ZooBlendSpec::default()
            },
            0,
        )
        .unwrap_err();
        assert!(e.contains("at most 12"), "{e}");

        // Put rows are refused unless allowed.
        let puts = ZooBlendSpec {
            rows: vec![pick("macd", &["QQQ"]), pick("cash_secured_put", &["QQQ"])],
            ..ZooBlendSpec::default()
        };
        let e = build_blend(&puts, 0).unwrap_err();
        assert!(e.contains("puts") && e.contains("cash_secured_put"), "{e}");
        let ok = build_blend(
            &ZooBlendSpec {
                allow_puts: true,
                ..puts
            },
            0,
        )
        .unwrap();
        assert!(ok.uses_puts());

        // A regime filter: trend and VIX, fixed shares, on another regime symbol.
        let v = dispatch(
            "zoo_blend",
            &json!({ "rows": [{ "strategy": "macd", "symbols": ["QQQ"], "rank": 4, "dsr": 0.2 }],
                     "weighting": "fixed", "regime_sma": 200, "vix_max": 30, "regime": "qqq" }),
            None,
        )
        .unwrap();
        let mut b: Blend = serde_json::from_value(v).unwrap();
        b.validate().unwrap();
        assert_eq!(b.symbols, ["QQQ"]);
        assert!(!b.is_dynamic());
        assert_eq!(b.sleeves()[0].weight, 1.0);
        assert!(b.description.contains("200-day SMA") && b.description.contains("VIX"));
        assert!(b.uses_vix());

        // Nothing picked, an unknown strategy, a bad filter.
        assert!(build_blend(&ZooBlendSpec::default(), 0).is_err());
        assert!(build_blend(
            &ZooBlendSpec {
                rows: vec![pick("no_such", &["SPY"])],
                ..ZooBlendSpec::default()
            },
            0
        )
        .is_err());
        assert!(build_blend(
            &ZooBlendSpec {
                rows: vec![pick("macd", &["QQQ"])],
                regime_sma: 1,
                ..ZooBlendSpec::default()
            },
            0
        )
        .is_err());
        assert!(build_blend(
            &ZooBlendSpec {
                rows: vec![pick("macd", &["QQQ"])],
                vix_max: -1.0,
                ..ZooBlendSpec::default()
            },
            0
        )
        .is_err());
    }
}
