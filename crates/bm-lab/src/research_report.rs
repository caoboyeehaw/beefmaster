//! `bm-lab report`: drafts a research-report issue body (the sections of
//! `.github/ISSUE_TEMPLATE/research-report.md`) from the lab's latest CSV outputs, so a report
//! is built from the files and not from memory.
//!
//! Read-only: it reads `docs/lab/**.csv` and the strategy catalog and writes one markdown file.
//! No network, no GitHub call. Every number is computed by a fixed rule from a named file; a
//! missing file or column is reported as missing in the text rather than failing the run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::study::{DEV_LAST, HOLD_FIRST};

const USAGE: &str = "usage: bm-lab report [--lab docs/lab] [--out docs/lab/REPORT.md] \
[--pr \"text\"] [--next \"text\"] [--image-base URL] [--issue-out PATH]
  Writes a draft research-report issue body from the lab CSVs (zoo, study, stress, unseen),
  and draws its charts as SVG in <lab>/report/ (embedded under Charts).
  --pr          text for the Code section (the PR and commits)
  --next        text for the Next section (otherwise drafted by fixed rules)
  --image-base  e.g. https://raw.githubusercontent.com/OWNER/REPO/COMMIT: chart links become
                URL/docs/lab/report/FILE.svg?sanitize=true so the markdown renders in an issue
  --issue-out   write that URL variant to PATH and keep relative links in --out
                (needs --image-base)";

/// The standard caveat that ends every report (the issue template's last line).
pub const CAVEAT: &str =
    "Backtests, synthetic tests and paper results don't guarantee live returns. Paper money only.";

const LEADERBOARD: &str = "zoo/leaderboard.csv";
pub(crate) const HOLDOUT: &str = "study/holdout_configs.csv";
pub(crate) const HOLDOUT_YEARS: &str = "study/holdout_years.csv";
pub(crate) const LEAVEOUT: &str = "study/robust_leaveout.csv";
const CAPS_LEAVEOUT: &str = "study/caps_leaveout.csv";
const CAPS: &str = "study/caps_configs.csv";
const STRESS: &str = "stress/stress.csv";
pub(crate) const STRESS_BLENDS: &str = "stress/stress_blends.csv";
pub(crate) const STRESS_GUARD: &str = "stress/stress_guard.csv";
/// Optional: the generated rules (`bm-lab generate`) and their survivor blends (`--blend`).
pub(crate) const GENERATED: &str = "generated/generated.csv";
pub(crate) const GENERATED_BLENDS: &str = "generated/blends.csv";
/// Optional: the first of these that exists is read.
pub(crate) const UNSEEN: [&str; 4] = [
    "unseen.csv",
    "zoo/unseen.csv",
    "study/unseen.csv",
    "stress/unseen.csv",
];
/// Chart folder under the lab folder.
pub(crate) const CHART_DIR: &str = "report";
/// How many rows a list shows before "and N more".
const LIST_MAX: usize = 40;

struct Opts {
    lab: PathBuf,
    out: Option<PathBuf>,
    pr: Option<String>,
    next: Option<String>,
    image_base: Option<String>,
    issue_out: Option<PathBuf>,
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        lab: PathBuf::from("docs/lab"),
        out: None,
        pr: None,
        next: None,
        image_base: None,
        issue_out: None,
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--lab" => o.lab = PathBuf::from(val()?),
            "--out" => o.out = Some(PathBuf::from(val()?)),
            "--pr" => o.pr = Some(val()?.clone()),
            "--next" => o.next = Some(val()?.clone()),
            "--image-base" => o.image_base = Some(val()?.clone()),
            "--issue-out" => o.issue_out = Some(PathBuf::from(val()?)),
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    if o.issue_out.is_some() && o.image_base.is_none() {
        return Err("--issue-out needs --image-base".into());
    }
    if let Some(b) = &o.image_base {
        if !(b.starts_with("https://") || b.starts_with("http://")) {
            return Err(format!("--image-base must be an http(s) URL, got '{b}'"));
        }
    }
    Ok(o)
}

/// Where the report's chart images point.
pub enum Images<'a> {
    /// Relative to the report file: `prefix` + file name.
    Relative(String),
    /// `base`/`dir`/file`?sanitize=true`, which GitHub renders from raw.githubusercontent.com.
    Url { base: &'a str, dir: String },
}

impl Images<'_> {
    pub fn link(&self, file: &str) -> String {
        match self {
            Images::Relative(prefix) => format!("{prefix}{file}"),
            Images::Url { base, dir } => format!(
                "{}/{}/{file}?sanitize=true",
                base.trim_end_matches('/'),
                dir.trim_matches('/')
            ),
        }
    }
}

/// The chart folder as a repo path for URLs: `charts` itself when relative (`docs/lab/report`
/// from the repo root), else the default `docs/lab/report`.
fn url_dir(charts: &Path) -> String {
    if charts.is_relative() {
        let s = charts.display().to_string().replace('\\', "/");
        s.trim_start_matches("./").to_string()
    } else {
        "docs/lab/report".into()
    }
}

/// `to` relative to the folder `from` (both relative to the same place, or both absolute),
/// with `/` separators and a trailing `/`.
fn relative_dir(from: &Path, to: &Path) -> String {
    use std::path::Component;
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (f, t) = (parts(from), parts(to));
    if from.is_absolute() != to.is_absolute() {
        return format!("{}/", to.display());
    }
    let common = f.iter().zip(&t).take_while(|(a, b)| a == b).count();
    let mut out: Vec<String> = vec!["..".into(); f.len() - common];
    out.extend(t[common..].iter().cloned());
    if out.is_empty() {
        String::new()
    } else {
        format!("{}/", out.join("/"))
    }
}

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        x => x?,
    };
    let ids: Vec<String> = bm_backtest::catalog().into_iter().map(|i| i.id).collect();
    run(&o, &ids)
}

fn mkdir_for(path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    Ok(())
}

/// Draws the charts into `<lab>/report/` and writes the report (and the issue variant).
fn run(o: &Opts, catalog: &[String]) -> Result<(), String> {
    let charts_dir = o.lab.join(CHART_DIR);
    std::fs::create_dir_all(&charts_dir)
        .map_err(|e| format!("create {}: {e}", charts_dir.display()))?;
    let charts = crate::report_charts::draw(&o.lab);
    for c in &charts {
        let p = charts_dir.join(c.file);
        match &c.svg {
            Ok(svg) => crate::cli::write(&p, svg)?,
            // A chart whose data is gone must not linger from an earlier run.
            Err(_) if p.exists() => std::fs::remove_file(&p)
                .map_err(|e| format!("remove stale {}: {e}", p.display()))?,
            Err(_) => {}
        }
    }
    let drawn = charts.iter().filter(|c| c.svg.is_ok()).count();
    eprintln!(
        "charts -> {} ({drawn} of {})",
        charts_dir.display(),
        charts.len()
    );
    let out = o.out.clone().unwrap_or_else(|| o.lab.join("REPORT.md"));
    let url = o.image_base.as_deref().map(|base| Images::Url {
        base,
        dir: url_dir(&charts_dir),
    });
    let rel = Images::Relative(relative_dir(
        out.parent().unwrap_or(Path::new("")),
        &charts_dir,
    ));
    let main_images = match (&url, &o.issue_out) {
        (Some(u), None) => u,
        _ => &rel,
    };
    let (pr, next) = (o.pr.as_deref(), o.next.as_deref());
    mkdir_for(&out)?;
    crate::cli::write(
        &out,
        &build(&o.lab, catalog, pr, next, &charts, main_images),
    )?;
    eprintln!("report -> {}", out.display());
    if let (Some(u), Some(issue)) = (&url, &o.issue_out) {
        mkdir_for(issue)?;
        crate::cli::write(issue, &build(&o.lab, catalog, pr, next, &charts, u))?;
        eprintln!("issue body -> {}", issue.display());
    }
    Ok(())
}

// ---------------------------------------------------------------- CSV

/// A parsed CSV file: header and rows (quote-aware, no type inference).
pub struct Table {
    pub(crate) header: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
}

fn split_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

impl Table {
    /// Blank lines and `#` comment lines (the caveat line atop `generated.csv`) are skipped.
    pub fn parse(text: &str) -> Table {
        let mut lines = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
        let header = lines.next().map(split_line).unwrap_or_default();
        let rows = lines.map(split_line).collect();
        Table { header, rows }
    }
    pub(crate) fn col(&self, name: &str) -> Option<usize> {
        self.header.iter().position(|h| h.trim() == name)
    }
    pub(crate) fn get<'a>(&self, row: &'a [String], name: &str) -> &'a str {
        self.col(name)
            .and_then(|i| row.get(i))
            .map_or("", |s| s.trim())
    }
    pub(crate) fn num(&self, row: &[String], name: &str) -> Option<f64> {
        self.get(row, name)
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
    }
    pub(crate) fn flag(&self, row: &[String], name: &str) -> bool {
        self.get(row, name) == "true"
    }
    /// The required columns this file lacks.
    fn lacks(&self, cols: &[&str]) -> Vec<String> {
        cols.iter()
            .filter(|c| self.col(c).is_none())
            .map(|c| c.to_string())
            .collect()
    }
}

/// One input file: where it is and, if it could be read, its table.
pub(crate) struct Input {
    pub(crate) path: String,
    pub(crate) table: Option<Table>,
}

impl Input {
    pub(crate) fn load(lab: &Path, rel: &str) -> Input {
        let p = lab.join(rel);
        Input {
            path: p.display().to_string(),
            table: std::fs::read_to_string(&p).ok().map(|t| Table::parse(&t)),
        }
    }
    /// The table if present and holding `cols`; otherwise a line saying what is missing.
    pub(crate) fn need(&self, cols: &[&str]) -> Result<&Table, String> {
        let Some(t) = &self.table else {
            return Err(format!("`{}`: missing, not read", self.path));
        };
        let lacks = t.lacks(cols);
        if lacks.is_empty() {
            Ok(t)
        } else {
            Err(format!(
                "`{}`: missing column(s) {}, not read",
                self.path,
                lacks.join(", ")
            ))
        }
    }
}

// ---------------------------------------------------------------- formatting

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn opt_pct(x: Option<f64>) -> String {
    x.map_or_else(|| "n/a".into(), pct)
}

fn opt2(x: Option<f64>) -> String {
    x.map_or_else(|| "n/a".into(), |v| format!("{v:.2}"))
}

fn yes(b: bool) -> &'static str {
    if b {
        "yes"
    } else {
        "no"
    }
}

/// `a`, `b`, `c` with at most [`LIST_MAX`] shown.
fn list(items: &[String]) -> String {
    let ticked: Vec<String> = items.iter().map(|s| format!("`{s}`")).collect();
    join_max(&ticked)
}

/// Items joined by commas, at most [`LIST_MAX`] shown, or "none".
fn join_max(items: &[String]) -> String {
    let mut s = items
        .iter()
        .take(LIST_MAX)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > LIST_MAX {
        let _ = write!(s, " and {} more", items.len() - LIST_MAX);
    }
    if s.is_empty() {
        s.push_str("none");
    }
    s
}

/// Groups rows by a key, keeping first-seen order.
fn group<'a>(t: &'a Table, key: &str) -> Vec<(String, Vec<&'a Vec<String>>)> {
    let mut order: Vec<(String, Vec<&Vec<String>>)> = Vec::new();
    for r in &t.rows {
        let k = t.get(r, key).to_string();
        match order.iter_mut().find(|(g, _)| *g == k) {
            Some((_, v)) => v.push(r),
            None => order.push((k, vec![r])),
        }
    }
    order
}

// ---------------------------------------------------------------- sections

/// Lines for each template section, filled by the per-file analyses.
#[derive(Default)]
struct Draft {
    summary: Vec<String>,
    worked: Vec<String>,
    didnt: Vec<String>,
    missing: Vec<String>,
    next: Vec<String>,
}

fn zoo(lb: &Input, catalog: &[String], d: &mut Draft) {
    let cols = [
        "rank",
        "ranked",
        "strategy",
        "symbols",
        "puts",
        "options_synthetic",
        "full_folds",
        "cagr",
        "sharpe_annual",
        "max_dd_year_end",
        "bh_cagr",
        "bh_sharpe_annual",
        "bh_max_dd_year_end",
        "dsr",
        "survives_dsr",
    ];
    let t = match lb.need(&cols) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let src = &lb.path;
    let n = t.rows.len();
    let tested = t
        .rows
        .iter()
        .filter(|r| t.num(r, "full_folds").is_some_and(|f| f >= 5.0))
        .count();
    let pass: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| t.flag(r, "survives_dsr"))
        .collect();
    let describe = |r: &Vec<String>| {
        format!(
            "`{}` on {}{}",
            t.get(r, "strategy"),
            t.get(r, "symbols"),
            if t.flag(r, "options_synthetic") {
                " (synthetic option prices)"
            } else {
                ""
            }
        )
    };
    let strategies: BTreeSet<&str> = t.rows.iter().map(|r| t.get(r, "strategy")).collect();
    d.summary.push(format!(
        "The real-data zoo leaderboard holds {n} strategy x symbol rows ({} strategies); {} pass the deflated Sharpe test.",
        strategies.len(),
        pass.len()
    ));

    if pass.is_empty() {
        d.didnt.push(format!(
            "**Deflated Sharpe** (real-data walk-forward, `{src}`): 0 of {n} rows pass (DSR at least 0.95; {tested} rows have the 5 full folds needed to test)."
        ));
    } else {
        let mut s = format!(
            "**Deflated Sharpe** (real-data walk-forward, `{src}`): {} of {n} rows pass (DSR at least 0.95; {tested} rows have the 5 full folds needed to test):",
            pass.len()
        );
        for r in &pass {
            let _ = write!(
                s,
                "\n  - {}: Sharpe {}, DSR {}, CAGR {}{}",
                describe(r),
                opt2(t.num(r, "sharpe_annual")),
                opt2(t.num(r, "dsr")),
                opt_pct(t.num(r, "cagr")),
                if t.flag(r, "puts") {
                    "; trades puts, so it stays out of the blends"
                } else {
                    ""
                }
            );
        }
        d.worked.push(s);
        d.didnt.push(format!(
            "**Deflated Sharpe** (`{src}`): {} of {n} rows do not pass (marked `luck?`: DSR below 0.95 or too few folds).",
            n - pass.len()
        ));
    }

    // Top rows without puts, by the leaderboard's own rank.
    let mut noput: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| t.flag(r, "ranked") && !t.flag(r, "puts"))
        .collect();
    noput.sort_by(|a, b| {
        t.num(a, "rank")
            .unwrap_or(f64::MAX)
            .total_cmp(&t.num(b, "rank").unwrap_or(f64::MAX))
    });
    if !noput.is_empty() {
        let top: Vec<&&Vec<String>> = noput.iter().take(5).collect();
        let pass_top = top.iter().filter(|r| t.flag(r, "survives_dsr")).count();
        let mut s = format!(
            "**Top {} leaderboard rows without puts** (real-data walk-forward, `{src}`, by rank; {pass_top} of them pass the deflated Sharpe test). Strategy vs buy-and-hold of the same symbols:",
            top.len()
        );
        for r in top {
            let _ = write!(
                s,
                "\n  - #{} {}: CAGR {} vs {}, Sharpe {} vs {}, max drawdown (year-end) {} vs {}, DSR {}",
                t.get(r, "rank"),
                describe(r),
                opt_pct(t.num(r, "cagr")),
                opt_pct(t.num(r, "bh_cagr")),
                opt2(t.num(r, "sharpe_annual")),
                opt2(t.num(r, "bh_sharpe_annual")),
                opt_pct(t.num(r, "max_dd_year_end")),
                opt_pct(t.num(r, "bh_max_dd_year_end")),
                opt2(t.num(r, "dsr")),
            );
        }
        d.worked.push(s);
    }

    // Catalog coverage.
    let absent: Vec<String> = catalog
        .iter()
        .filter(|id| !strategies.contains(id.as_str()))
        .cloned()
        .collect();
    d.summary.push(format!(
        "{} of the catalog's {} strategies have no real-data row yet.",
        absent.len(),
        catalog.len()
    ));
    if !absent.is_empty() {
        d.didnt.push(format!(
            "**Not yet run on real data**: {} of {} catalog strategies (`bm_backtest::catalog()`) have no row in `{src}`: {}.",
            absent.len(),
            catalog.len(),
            list(&absent)
        ));
        d.next.push(format!(
            "Run the {} catalog strategies with no real-data row through the walk-forward lab and the zoo.",
            absent.len()
        ));
    }
}

fn holdout(h: &Input, years: &Input, d: &mut Draft) {
    let cols = [
        "id",
        "published",
        "hold_cagr",
        "hold_sharpe",
        "hold_max_dd",
        "hold_total",
        "beat_spy_cagr",
        "beat_spy_sharpe",
        "chosen_by",
    ];
    let t = match h.need(&cols) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let src = &h.path;
    // SPY over the holdout years, compounded from the yearly returns.
    let spy = match years.need(&["year", "spy"]) {
        Ok(y) => {
            let held: Vec<(f64, f64)> = y
                .rows
                .iter()
                .filter_map(|r| Some((y.num(r, "year")?, y.num(r, "spy")?)))
                .filter(|(yr, _)| *yr >= HOLD_FIRST as f64)
                .collect();
            (!held.is_empty()).then(|| {
                let first = held.iter().map(|x| x.0).fold(f64::MAX, f64::min);
                let last = held.iter().map(|x| x.0).fold(f64::MIN, f64::max);
                let total = held.iter().map(|x| 1.0 + x.1).product::<f64>() - 1.0;
                format!(
                    "SPY's total return over {first:.0}-{last:.0} was {} (compounded from `{}`, last year possibly partial)",
                    pct(total),
                    years.path
                )
            })
        }
        Err(e) => {
            d.missing.push(e);
            None
        }
    };
    let spy_txt = spy.map_or_else(String::new, |s| format!(" {s}."));
    let publ: Vec<&Vec<String>> = t.rows.iter().filter(|r| t.flag(r, "published")).collect();
    let n = publ.len();
    let bc = publ.iter().filter(|r| t.flag(r, "beat_spy_cagr")).count();
    let bs = publ.iter().filter(|r| t.flag(r, "beat_spy_sharpe")).count();
    let line = |r: &Vec<String>| {
        format!(
            "`{}`: CAGR {}, Sharpe {}, max drawdown (year-end) {}, total {}; beat SPY on CAGR {}, on Sharpe {}",
            t.get(r, "id"),
            opt_pct(t.num(r, "hold_cagr")),
            opt2(t.num(r, "hold_sharpe")),
            opt_pct(t.num(r, "hold_max_dd")),
            opt_pct(t.num(r, "hold_total")),
            yes(t.flag(r, "beat_spy_cagr")),
            yes(t.flag(r, "beat_spy_sharpe")),
        )
    };
    d.summary.push(format!(
        "In the real-data holdout (chosen on data through {DEV_LAST}, scored from {HOLD_FIRST}), {bc} of {n} published blend methods beat SPY's CAGR and {bs} beat its Sharpe."
    ));
    let mut winners: Vec<&&Vec<String>> =
        publ.iter().filter(|r| t.flag(r, "beat_spy_cagr")).collect();
    winners.sort_by(|a, b| {
        t.num(b, "hold_cagr")
            .unwrap_or(f64::MIN)
            .total_cmp(&t.num(a, "hold_cagr").unwrap_or(f64::MIN))
    });
    let mut s = format!(
        "**Holdout {HOLD_FIRST} on** (real data, `{src}`): {bc} of {n} published methods beat SPY's CAGR, {bs} beat its Sharpe.{spy_txt}"
    );
    for r in winners.iter().take(5) {
        let _ = write!(s, "\n  - {}", line(r));
    }
    if bc > 0 || bs > 0 {
        d.worked.push(s);
    } else {
        d.didnt.push(s);
    }
    let chosen: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| !t.get(r, "chosen_by").is_empty())
        .collect();
    if !chosen.is_empty() {
        let mut s = format!(
            "**The pre-declared {DEV_LAST} choices** (`{src}`, column `chosen_by`), scored from {HOLD_FIRST}:"
        );
        for r in &chosen {
            let _ = write!(
                s,
                "\n  - {} (chosen by: {})",
                line(r),
                t.get(r, "chosen_by")
            );
        }
        d.worked.push(s);
    }
    let losers: Vec<String> = publ
        .iter()
        .filter(|r| !t.flag(r, "beat_spy_cagr") && !t.flag(r, "beat_spy_sharpe"))
        .map(|r| t.get(r, "id").to_string())
        .collect();
    d.didnt.push(format!(
        "**Holdout** (`{src}`): {} of {n} published methods beat SPY on neither CAGR nor Sharpe after {DEV_LAST}: {}. {} of {n} lost SPY's Sharpe.",
        losers.len(),
        list(&losers),
        n - bs
    ));
}

/// Leave-out reruns: a config survives when it beats SPY's CAGR in every cut.
fn leaveout(lo: &Input, what: &str, d: &mut Draft) {
    let t = match lo.need(&["config", "cut", "beat_spy_cagr"]) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let src = &lo.path;
    let groups = group(t, "config");
    let mut surv = Vec::new();
    let mut fail = Vec::new();
    for (cfg, rows) in &groups {
        let beat = rows.iter().filter(|r| t.flag(r, "beat_spy_cagr")).count();
        if beat == rows.len() {
            surv.push(format!("`{cfg}` ({beat} of {} cuts)", rows.len()));
        } else {
            let lost: Vec<&str> = rows
                .iter()
                .filter(|r| !t.flag(r, "beat_spy_cagr"))
                .map(|r| t.get(r, "cut"))
                .collect();
            let shown = lost.iter().take(3).copied().collect::<Vec<_>>().join(" / ");
            let more = if lost.len() > 3 {
                format!(" / and {} more", lost.len() - 3)
            } else {
                String::new()
            };
            fail.push((
                beat as f64 / rows.len() as f64,
                format!(
                    "`{cfg}`: {beat} of {} cuts (lost the lead: {shown}{more})",
                    rows.len()
                ),
            ));
        }
    }
    d.summary.push(format!(
        "{} of {} {what} configs kept SPY's CAGR lead in every leave-out cut.",
        surv.len(),
        groups.len()
    ));
    if !surv.is_empty() {
        d.worked.push(format!(
            "**Leave-out survivors, {what}** (real-data holdout reruns with names taken out, `{src}`): {} of {} configs beat SPY's CAGR in every cut: {}.",
            surv.len(),
            groups.len(),
            join_max(&surv)
        ));
    }
    if !fail.is_empty() {
        fail.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut s = format!(
            "**Leave-out, {what}** (`{src}`): {} of {} configs lost SPY's CAGR lead in at least one cut (fewest cuts beaten first):",
            fail.len(),
            groups.len()
        );
        for (_, l) in fail.iter().take(10) {
            let _ = write!(s, "\n  - {l}");
        }
        if fail.len() > 10 {
            let _ = write!(s, "\n  - and {} more", fail.len() - 10);
        }
        d.didnt.push(s);
    }
}

/// Concentration caps: mean change in holdout CAGR against the uncapped twin, over every capped
/// config (`caps_configs.csv`) and over the capped variants of the leave-out set
/// (`caps_leaveout.csv`, cut "as run"), which is the set the study's own text averages.
fn caps(c: &Input, clo: &Input, d: &mut Draft) {
    let t = match c.need(&[
        "rows_per_symbol",
        "hold_cagr",
        "uncapped_hold_cagr",
        "beat_spy_cagr",
    ]) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let diffs: Vec<f64> = t
        .rows
        .iter()
        .filter_map(|r| Some(t.num(r, "hold_cagr")? - t.num(r, "uncapped_hold_cagr")?))
        .collect();
    if diffs.is_empty() {
        return;
    }
    let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
    let mut by: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for r in &t.rows {
        let e = by
            .entry(t.get(r, "rows_per_symbol").to_string())
            .or_default();
        e.1 += 1;
        e.0 += usize::from(t.flag(r, "beat_spy_cagr"));
    }
    let per: Vec<String> = by
        .iter()
        .map(|(k, (b, n))| format!("{k} row(s) per symbol {b} of {n}"))
        .collect();
    let mut s = format!(
        "**Concentration caps** (real-data holdout, `{}`): holdout CAGR changed by {:+.1} points a year on average against the uncapped twin over all {} capped configs",
        c.path,
        mean * 100.0,
        diffs.len()
    );
    let mut means = vec![mean];
    if let Some(lt) = clo.table.as_ref().filter(|lt| {
        lt.lacks(&["config", "uncapped_id", "cut", "hold_cagr"])
            .is_empty()
    }) {
        let asrun: Vec<&Vec<String>> = lt
            .rows
            .iter()
            .filter(|r| lt.get(r, "cut") == "as run")
            .collect();
        let of = |id: &str| {
            asrun
                .iter()
                .find(|r| lt.get(r, "config") == id)
                .and_then(|r| lt.num(r, "hold_cagr"))
        };
        let ld: Vec<f64> = asrun
            .iter()
            .filter(|r| lt.get(r, "config") != lt.get(r, "uncapped_id"))
            .filter_map(|r| Some(lt.num(r, "hold_cagr")? - of(lt.get(r, "uncapped_id"))?))
            .collect();
        if !ld.is_empty() {
            let m = ld.iter().sum::<f64>() / ld.len() as f64;
            means.push(m);
            let _ = write!(
                s,
                ", and by {:+.1} over the {} capped variants of the leave-out set (`{}`, cut \"as run\")",
                m * 100.0,
                ld.len(),
                clo.path
            );
        }
    }
    let _ = write!(s, "; beat SPY's CAGR: {}.", per.join(", "));
    if means.iter().all(|m| *m > 0.0) {
        d.worked.push(s);
    } else {
        d.didnt.push(s);
    }
}

/// The distinct values of the `data` column, so the label comes from the file.
fn data_label(t: &Table) -> String {
    let v: BTreeSet<&str> = t
        .rows
        .iter()
        .map(|r| t.get(r, "data"))
        .filter(|s| !s.is_empty())
        .collect();
    if v.is_empty() {
        "data kind not stated".into()
    } else {
        v.into_iter()
            .map(|s| s.to_uppercase())
            .collect::<Vec<_>>()
            .join("/")
    }
}

fn errors(t: &Table) -> usize {
    t.rows
        .iter()
        .filter(|r| !t.get(r, "error").is_empty())
        .count()
}

fn stress(st: &Input, d: &mut Draft) {
    let t = match st.need(&["scenario", "row", "kind", "seeds", "blowup_seeds"]) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let src = &st.path;
    let label = data_label(t);
    let strat = Table {
        header: t.header.clone(),
        rows: t
            .rows
            .iter()
            .filter(|r| t.get(r, "kind") == "strategy" && t.get(r, "error").is_empty())
            .cloned()
            .collect(),
    };
    let groups = group(&strat, "row");
    let scen: BTreeSet<&str> = strat
        .rows
        .iter()
        .map(|r| strat.get(r, "scenario"))
        .collect();
    let mut zero = Vec::new();
    let mut blown = Vec::new();
    for (name, rows) in &groups {
        let b: f64 = rows
            .iter()
            .filter_map(|r| strat.num(r, "blowup_seeds"))
            .sum();
        let seeds: f64 = rows.iter().filter_map(|r| strat.num(r, "seeds")).sum();
        if b == 0.0 {
            zero.push(name.clone());
        } else {
            let at: Vec<String> = rows
                .iter()
                .filter(|r| strat.num(r, "blowup_seeds").is_some_and(|x| x > 0.0))
                .map(|r| {
                    format!(
                        "{} {}",
                        strat.get(r, "scenario"),
                        strat.get(r, "blowup_seeds")
                    )
                })
                .collect();
            blown.push((
                b,
                format!("`{name}` {b:.0} of {seeds:.0} ({})", at.join(", ")),
            ));
        }
    }
    d.summary.push(format!(
        "In the {label} crash scenarios, {} of {} strategies never blew up (drawdown of 75% or more in any seed).",
        zero.len(),
        groups.len()
    ));
    d.worked.push(format!(
        "**No blow-ups** ({label} crash scenarios, not market data; `{src}`): {} of {} strategies had zero blow-up seeds across all {} scenarios: {}.",
        zero.len(),
        groups.len(),
        scen.len(),
        list(&zero)
    ));
    if !blown.is_empty() {
        blown.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut s = format!(
            "**Blow-ups** ({label}, `{src}`; seeds with a drawdown of 75% or more, of all seeds across the scenarios): {} strategies:",
            blown.len()
        );
        for (_, l) in &blown {
            let _ = write!(s, "\n  - {l}");
        }
        d.didnt.push(s);
        d.next.push(format!(
            "Guard, resize or drop the {} strategies that blew up in the {label} scenarios before any of them goes in a blend.",
            blown.len()
        ));
    }
    let e = errors(t);
    if e > 0 {
        d.didnt
            .push(format!("`{src}`: {e} rows ended in an error."));
    }
}

fn stress_blends(sb: &Input, d: &mut Draft) {
    let t = match sb.need(&["blend", "source", "blowup_seeds"]) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let src = &sb.path;
    let label = data_label(t);
    let ok = Table {
        header: t.header.clone(),
        rows: t
            .rows
            .iter()
            .filter(|r| t.get(r, "error").is_empty())
            .cloned()
            .collect(),
    };
    let groups = group(&ok, "blend");
    let total = |rows: &[&Vec<String>]| -> f64 {
        rows.iter()
            .filter_map(|r| ok.num(r, "blowup_seeds"))
            .sum::<f64>()
    };
    let templates: Vec<&(String, Vec<&Vec<String>>)> = groups
        .iter()
        .filter(|(_, rows)| {
            rows.first()
                .is_some_and(|r| ok.get(r, "source") == "template")
        })
        .collect();
    let safe: Vec<String> = templates
        .iter()
        .filter(|(_, rows)| total(rows) == 0.0)
        .map(|(n, _)| n.clone())
        .collect();
    d.worked.push(format!(
        "**Blend templates with no blow-ups** ({label}, `{src}`): {} of {} templates: {}. All blends: {} of {} with none.",
        safe.len(),
        templates.len(),
        list(&safe),
        groups.iter().filter(|(_, r)| total(r) == 0.0).count(),
        groups.len()
    ));
    let blown: Vec<String> = groups
        .iter()
        .filter(|(_, r)| total(r) > 0.0)
        .map(|(n, r)| {
            format!(
                "`{n}` ({}, blow-up seeds {:.0})",
                r.first().map_or("", |x| ok.get(x, "source")),
                total(r)
            )
        })
        .collect();
    if !blown.is_empty() {
        d.didnt.push(format!(
            "**Blends that blew up** ({label}, `{src}`): {}.",
            join_max(&blown)
        ));
    }
    let e = errors(t);
    if e > 0 {
        d.didnt
            .push(format!("`{src}`: {e} rows ended in an error."));
    }
}

fn stress_guard(sg: &Input, d: &mut Draft) {
    let t = match sg.need(&["strategy", "guard", "seeds", "blowup_seeds"]) {
        Ok(t) => t,
        Err(e) => {
            d.missing.push(e);
            return;
        }
    };
    let label = data_label(t);
    let mut by: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for r in t.rows.iter().filter(|r| t.get(r, "error").is_empty()) {
        let e = by.entry(t.get(r, "guard").to_string()).or_default();
        e.0 += t.num(r, "blowup_seeds").unwrap_or(0.0);
        e.1 += t.num(r, "seeds").unwrap_or(0.0);
    }
    if by.is_empty() {
        return;
    }
    let strategies: BTreeSet<&str> = t.rows.iter().map(|r| t.get(r, "strategy")).collect();
    let parts: Vec<String> = by
        .iter()
        .map(|(g, (b, n))| format!("guard {g} {b:.0} of {n:.0}"))
        .collect();
    let base = by.get("0").map(|x| x.0);
    let best = by
        .iter()
        .min_by(|a, b| a.1 .0.total_cmp(&b.1 .0))
        .map(|(g, (b, _))| (g.clone(), *b));
    let s = format!(
        "**Crash guard** ({label}, `{}`): blow-up seeds across the {} guarded strategies: {}.",
        sg.path,
        strategies.len(),
        parts.join(", ")
    );
    match (base, best) {
        (Some(b0), Some((g, b))) if b < b0 => {
            d.worked.push(format!(
                "{s} Fewest at guard {g} ({b:.0} against {b0:.0} unguarded)."
            ));
        }
        _ => d.didnt.push(s),
    }
    let e = errors(t);
    if e > 0 {
        d.didnt
            .push(format!("`{}`: {e} rows ended in an error.", sg.path));
    }
}

fn unseen(u: Option<&Input>, d: &mut Draft) {
    let Some(u) = u else { return };
    let Some(t) = &u.table else { return };
    let label = if t.col("data").is_some() {
        format!("{}, ", data_label(t))
    } else {
        String::new()
    };
    let mut s = format!(
        "**Unseen data** ({label}`{}`): {} rows; columns: {}.",
        u.path,
        t.rows.len(),
        t.header.join(", ")
    );
    if t.col("strategy").is_some() {
        let n: BTreeSet<&str> = t.rows.iter().map(|r| t.get(r, "strategy")).collect();
        let _ = write!(s, " {} distinct strategies.", n.len());
    }
    for flag in [
        "beat_spy_cagr",
        "beat_spy_sharpe",
        "beat_bh_cagr",
        "beat_bh_sharpe",
    ] {
        if t.col(flag).is_some() {
            let b = t.rows.iter().filter(|r| t.flag(r, flag)).count();
            let _ = write!(s, " `{flag}` true in {b} of {}.", t.rows.len());
        }
    }
    d.worked.push(s);
}

/// The generated rules and their survivor blends (both optional, both SYNTHETIC).
fn generated(gen: &Input, bl: &Input, d: &mut Draft) {
    if gen.table.is_none() {
        return;
    }
    let t = match gen.need(&[
        "id",
        "is_sharpe",
        "oos_sharpe",
        "blowups",
        "dsr",
        "dsr_pass",
        "survivor",
    ]) {
        Ok(t) => t,
        Err(e) => return d.missing.push(e),
    };
    let n = t.rows.len();
    let zero = t
        .rows
        .iter()
        .filter(|r| t.num(r, "blowups") == Some(0.0))
        .count();
    let dsr = t.rows.iter().filter(|r| t.flag(r, "dsr_pass")).count();
    let surv = t.rows.iter().filter(|r| t.flag(r, "survivor")).count();
    let (is_v, oos_v): (Vec<f64>, Vec<f64>) = t
        .rows
        .iter()
        .filter_map(|r| Some((t.num(r, "is_sharpe")?, t.num(r, "oos_sharpe")?)))
        .unzip();
    let rho = crate::zoo_daily::spearman(&is_v, &oos_v);
    let mut worked = format!(
        "**Generated rules** (SYNTHETIC scenarios, `{}`): {zero} of {n} rules had no blow-up on the screening paths; {surv} survivors (no blow-up, out-of-sample Sharpe above SPY's).",
        gen.path
    );
    let mut didnt = format!(
        "**Generated rules** (SYNTHETIC scenarios, `{}`): {dsr} of {n} pass the deflated Sharpe test (N = {n}); the Spearman rank correlation of in-sample and out-of-sample Sharpe is {rho:.2}, so the in-sample ranking says little.",
        gen.path
    );
    let blends = bl.table.is_some().then(|| {
        bl.need(&[
            "row",
            "kind",
            "scenario",
            "oos_sharpe",
            "oos_cagr",
            "worst_dd",
            "blowups",
            "dsr",
        ])
        .map(|t| (bl, t))
    });
    match blends {
        Some(Ok((bl, b))) => {
            let all: Vec<&Vec<String>> = b
                .rows
                .iter()
                .filter(|r| b.get(r, "scenario") == "all" && b.num(r, "oos_sharpe").is_some())
                .collect();
            let fmt = |r: &Vec<String>| {
                format!(
                    "`{}` OOS Sharpe {:.2}, CAGR {}, worst DD -{}, {} blow-ups",
                    b.get(r, "row"),
                    b.num(r, "oos_sharpe").unwrap_or(f64::NAN),
                    opt_pct(b.num(r, "oos_cagr")),
                    opt_pct(b.num(r, "worst_dd")),
                    b.get(r, "blowups")
                )
            };
            let sharpe = |r: &&Vec<String>| b.num(r, "oos_sharpe").unwrap_or(f64::NAN);
            let best_of = |kind: &str| {
                all.iter()
                    .filter(|r| b.get(r, "kind") == kind)
                    .max_by(|x, y| sharpe(x).total_cmp(&sharpe(y)))
                    .copied()
            };
            let row = |id: &str| all.iter().find(|r| b.get(r, "row") == id).copied();
            let refs: Vec<String> = ["hold-spy", "hold-qqq"]
                .iter()
                .filter_map(|id| row(id))
                .chain(best_of("survivor"))
                .chain(best_of("template"))
                .map(fmt)
                .collect();
            let blends: Vec<&&Vec<String>> =
                all.iter().filter(|r| b.get(r, "kind") == "blend").collect();
            if let Some(best) = best_of("blend") {
                let _ = write!(
                    worked,
                    " Best of {} survivor blends (`{}`): {}; vs {}.",
                    blends.len(),
                    bl.path,
                    fmt(best),
                    refs.join("; ")
                );
            }
            let single = best_of("survivor").map(|r| sharpe(&r));
            let below: Vec<String> = blends
                .iter()
                .filter(|r| single.is_some_and(|s| sharpe(r) < s))
                .map(|r| format!("`{}` {:.3}", b.get(r, "row"), sharpe(r)))
                .collect();
            if let Some(s) = single.filter(|_| !below.is_empty()) {
                let _ = write!(
                    didnt,
                    " Blends below the best single survivor's OOS Sharpe ({s:.3}): {}.",
                    below.join(", ")
                );
            }
            let top_dsr = blends
                .iter()
                .filter_map(|r| Some((b.num(r, "dsr")?, b.get(r, "row"))))
                .max_by(|x, y| x.0.total_cmp(&y.0));
            if let Some((v, id)) = top_dsr.filter(|x| x.0 < 0.95) {
                let _ = write!(didnt, " No blend reaches DSR 0.95 (best `{id}` {v:.2}).");
            }
        }
        Some(Err(e)) => d.missing.push(e),
        None => {}
    }
    d.worked.push(worked);
    d.didnt.push(didnt);
}

/// Builds the report from the files under `lab`. `catalog` is the strategy catalog's ids.
pub fn build(
    lab: &Path,
    catalog: &[String],
    pr: Option<&str>,
    next: Option<&str>,
    charts: &[crate::report_charts::Chart],
    images: &Images,
) -> String {
    let lb = Input::load(lab, LEADERBOARD);
    let ho = Input::load(lab, HOLDOUT);
    let hy = Input::load(lab, HOLDOUT_YEARS);
    let lo = Input::load(lab, LEAVEOUT);
    let clo = Input::load(lab, CAPS_LEAVEOUT);
    let cc = Input::load(lab, CAPS);
    let st = Input::load(lab, STRESS);
    let sb = Input::load(lab, STRESS_BLENDS);
    let sg = Input::load(lab, STRESS_GUARD);
    let un = UNSEEN
        .iter()
        .map(|p| Input::load(lab, p))
        .find(|i| i.table.is_some());

    let mut d = Draft::default();
    zoo(&lb, catalog, &mut d);
    holdout(&ho, &hy, &mut d);
    leaveout(&lo, "robustness", &mut d);
    leaveout(&clo, "capped and uncapped", &mut d);
    caps(&cc, &clo, &mut d);
    stress(&st, &mut d);
    stress_blends(&sb, &mut d);
    stress_guard(&sg, &mut d);
    unseen(un.as_ref(), &mut d);
    let gen = Input::load(lab, GENERATED);
    let gbl = Input::load(lab, GENERATED_BLENDS);
    generated(&gen, &gbl, &mut d);

    let inputs: Vec<(&Input, &str)> = vec![
        (&lb, "real-data walk-forward (yearly out-of-sample folds; option rows use synthetic Black-Scholes prices)"),
        (&ho, "real-data holdout"),
        (&hy, "real-data holdout, yearly returns"),
        (&lo, "real-data holdout, leave-out reruns"),
        (&clo, "real-data holdout, capped leave-out reruns"),
        (&cc, "real-data holdout, concentration caps"),
        (&st, "SYNTHETIC crash scenarios, generated prices"),
        (&sb, "SYNTHETIC crash scenarios, blends"),
        (&sg, "SYNTHETIC crash scenarios, crash guard"),
    ];
    let read = inputs.iter().filter(|(i, _)| i.table.is_some()).count();
    let mut md = String::from(
        "<!-- Draft issue body written by `bm-lab report` from the lab files listed under Evidence. \
         Do not edit the numbers by hand; rerun the command. Title: \"Research report: \" -->\n\n",
    );

    md.push_str("## Summary\n");
    let _ = writeln!(
        md,
        "Built by fixed rules from {read} of {} lab files{}{}.",
        inputs.len(),
        if read < inputs.len() {
            format!(" ({} missing, listed under Evidence)", inputs.len() - read)
        } else {
            String::new()
        },
        if un.is_some() {
            " plus the unseen-data file"
        } else {
            ""
        }
    );
    for s in &d.summary {
        let _ = writeln!(md, "{s}");
    }

    let section = |md: &mut String, title: &str, lines: &[String]| {
        let _ = writeln!(md, "\n## {title}");
        if lines.is_empty() {
            md.push_str("- Nothing in the files read.\n");
        }
        for l in lines {
            let _ = writeln!(md, "- {l}");
        }
    };
    section(&mut md, "What worked", &d.worked);
    section(&mut md, "What didn't", &d.didnt);

    md.push_str("\n## Charts\n");
    let drawn: Vec<&crate::report_charts::Chart> =
        charts.iter().filter(|c| c.svg.is_ok()).collect();
    if drawn.is_empty() {
        md.push_str("- No charts drawn.\n");
    } else {
        let _ = writeln!(
            md,
            "Drawn by `bm-lab report` from the files under Evidence ({} of {} charts; SVG in `{}`). Each chart's footer names its source file; synthetic ones say so on the chart.",
            drawn.len(),
            charts.len(),
            lab.join(CHART_DIR).display()
        );
    }
    for c in charts {
        if let Err(e) = &c.svg {
            let _ = writeln!(md, "- Not drawn: `{}`: {e}.", c.file);
        }
    }
    for c in &drawn {
        let _ = writeln!(
            md,
            "\n**{}**\n\n![{}]({})",
            c.caption,
            c.caption,
            images.link(c.file)
        );
    }

    md.push_str("\n## Evidence\n");
    md.push_str("Every number above comes from these files (rows counted without the header):\n");
    for (i, kind) in &inputs {
        match &i.table {
            Some(t) => {
                let _ = writeln!(md, "- `{}`: {} rows; {kind}.", i.path, t.rows.len());
            }
            None => {
                let _ = writeln!(md, "- `{}`: MISSING; {kind}.", i.path);
            }
        }
    }
    match &un {
        Some(u) => {
            let n = u.table.as_ref().map_or(0, |t| t.rows.len());
            let label = u
                .table
                .as_ref()
                .filter(|t| t.col("data").is_some())
                .map_or_else(String::new, |t| format!(", {}", data_label(t)));
            let _ = writeln!(md, "- `{}`: {n} rows; unseen data{label}.", u.path);
        }
        None => {
            let _ = writeln!(
                md,
                "- `unseen.csv`: not present (optional; looked in {}).",
                UNSEEN.join(", ")
            );
        }
    }
    for (i, kind) in [
        (&gen, "SYNTHETIC scenarios, generated rules (optional)"),
        (&gbl, "SYNTHETIC scenarios, survivor blends (optional)"),
    ] {
        if let Some(t) = &i.table {
            let _ = writeln!(md, "- `{}`: {} rows; {kind}.", i.path, t.rows.len());
        }
    }
    let _ = writeln!(
        md,
        "- `bm_backtest::catalog()` at this commit: {} strategies.",
        catalog.len()
    );
    for m in &d.missing {
        let _ = writeln!(md, "- Not read: {m}.");
    }
    md.push_str(
        "\nRerun (paper only, read-only analysis; `zoo` and `study` read earlier lab runs, `stress` generates its prices):\n\
         ```bash\n\
         cargo run --release -p bm-app --bin bm-lab -- zoo\n\
         cargo run --release -p bm-app --bin bm-lab -- study\n\
         cargo run --release -p bm-app --bin bm-lab -- stress\n\
         cargo run --release -p bm-app --bin bm-lab -- generate\n\
         cargo run --release -p bm-app --bin bm-lab -- generate --blend\n\
         cargo run --release -p bm-app --bin bm-lab -- report\n\
         ```\n",
    );

    md.push_str("\n## Code\n");
    let _ = writeln!(
        md,
        "{}",
        pr.filter(|s| !s.trim().is_empty())
            .unwrap_or("Not given: pass `--pr \"...\"` with the PR and commits.")
    );

    md.push_str("\n## Next\n");
    match next.filter(|s| !s.trim().is_empty()) {
        Some(n) => {
            let _ = writeln!(md, "{n}");
        }
        None if d.next.is_empty() => {
            md.push_str("Not given: pass `--next \"...\"`.\n");
        }
        None => {
            md.push_str("Drafted by fixed rules from the files (pass `--next` to replace):\n");
            for n in &d.next {
                let _ = writeln!(md, "- {n}");
            }
        }
    }
    let _ = writeln!(md, "\n{CAVEAT}");
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "bm-lab-report-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["zoo", "study", "stress"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        d
    }

    fn put(d: &Path, rel: &str, text: &str) {
        let p = d.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    const LB: &str = "rank,ranked,strategy,symbols,source,puts,options_synthetic,full_folds,cagr,sharpe_annual,max_dd_year_end,bh_cagr,bh_sharpe_annual,bh_max_dd_year_end,dsr,survives_dsr\n\
1,true,wheel,XLV,x,true,true,22,0.1200,3.400,0.0100,0.1000,0.700,0.2500,0.9990,true\n\
2,true,vol_target,SPY,x,false,false,10,0.0950,1.250,0.1200,0.1100,0.730,0.3300,0.4000,false\n\
3,true,macd,QQQ,x,false,false,3,0.0500,0.500,0.2000,0.1500,0.800,0.3500,,false\n";

    const HO: &str = "id,base,published,baseline,top,lookback,dev_cagr,dev_sharpe,dev_max_dd,hold_cagr,hold_sharpe,hold_max_dd,hold_total,beat_spy_cagr,beat_spy_sharpe,chosen_by\n\
zoo:a,zoo:a,true,false,10,5,0.1,1.0,0.1,0.2500,0.900,0.1500,2.0000,true,true,\n\
zoo:b,zoo:b,true,false,10,5,0.1,1.0,0.1,0.0500,0.400,0.0800,0.3000,false,false,\n\
zoo:a:top5,zoo:a,false,false,5,3,0.1,1.0,0.1,0.3000,0.700,0.2000,3.0000,true,false,Best CAGR\n";

    const HY: &str = "year,partial,spy\n2020,false,0.5\n2021,false,0.1000\n2022,true,0.2000\n";

    const LO: &str =
        "config,role,cut,removed,hold_cagr,hold_sharpe,hold_max_dd,beat_spy_cagr,beat_spy_sharpe\n\
zoo:a,r,as run,,0.25,0.9,0.15,true,true\n\
zoo:a,r,without X,X,0.20,0.9,0.15,true,false\n\
zoo:b,r,as run,,0.20,0.9,0.15,true,false\n\
zoo:b,r,without Y,Y,0.05,0.9,0.15,false,false\n";

    const CC: &str = "id,uncapped_id,rows_per_symbol,hold_cagr,uncapped_hold_cagr,beat_spy_cagr\n\
cap1:zoo:a,zoo:a,1,0.2200,0.2000,true\n\
cap2:zoo:a,zoo:a,2,0.1900,0.2000,false\n";

    const CLO: &str = "config,uncapped_id,role,rows_per_symbol,cut,removed,hold_cagr,hold_sharpe,hold_max_dd,beat_spy_cagr,beat_spy_sharpe\n\
zoo:a,zoo:a,r,,as run,,0.2500,0.9,0.1,true,true\n\
zoo:a,zoo:a,r,,no MU,MU,0.1000,0.9,0.1,false,false\n\
cap1:zoo:a,zoo:a,r,1,as run,,0.2000,0.9,0.1,true,false\n\
cap1:zoo:a,zoo:a,r,1,no MU,MU,0.1800,0.9,0.1,true,false\n";

    const ST: &str = "data,scenario,row,kind,family,leveraged,seeds,ret_median,ret_worst,max_dd_median,max_dd_worst,time_in_market,crash_ret_median,beta_pre_median,beta_late_median,cut_before_trough,exposed_seeds,blowup_seeds,error\n\
synthetic,bull,safe_one,strategy,f,false,10,0,0,0,0,1,,,,0,0,0,\n\
synthetic,crash,safe_one,strategy,f,false,10,0,0,0,0,1,,,,0,0,0,\n\
synthetic,bull,risky,strategy,f,true,10,0,0,0,0,1,,,,0,0,2,\n\
synthetic,crash,risky,strategy,f,true,10,0,0,0,0,1,,,,0,0,7,\n\
synthetic,crash,SPY,reference,f,false,10,0,0,0,0,1,,,,0,0,9,\n";

    const SB: &str = "data,scenario,blend,source,shape,sleeves,seeds,blowup_seeds,error\n\
synthetic,bull,t-one,template,\"regime switch, calls\",3,10,0,\n\
synthetic,crash,t-one,template,\"regime switch, calls\",3,10,0,\n\
synthetic,crash,t-two,template,\"core, satellite\",3,10,4,\n\
synthetic,crash,z-one,zoo,always on,10,10,0,\n";

    const SG: &str = "data,scenario,strategy,guard,family,leveraged,seeds,blowup_seeds,error\n\
synthetic,crash,risky,0,f,true,10,7,\n\
synthetic,crash,risky,1,f,true,10,1,\n\
synthetic,bull,risky,0,f,true,10,2,\n\
synthetic,bull,risky,1,f,true,10,0,\n";

    fn rel() -> Images<'static> {
        Images::Relative("report/".into())
    }

    fn ids() -> Vec<String> {
        ["wheel", "vol_target", "macd", "lev_new", "crash_new"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn full_report_has_sections_and_fixture_numbers() {
        let d = dir("full");
        put(&d, LEADERBOARD, LB);
        put(&d, HOLDOUT, HO);
        put(&d, HOLDOUT_YEARS, HY);
        put(&d, LEAVEOUT, LO);
        put(&d, CAPS, CC);
        put(&d, CAPS_LEAVEOUT, CLO);
        put(&d, STRESS, ST);
        put(&d, STRESS_BLENDS, SB);
        put(&d, STRESS_GUARD, SG);
        let md = build(&d, &ids(), Some("PR #42"), None, &[], &rel());
        let at = |h: &str| md.find(h).unwrap_or_else(|| panic!("no {h} in\n{md}"));
        let order = [
            "## Summary",
            "## What worked",
            "## What didn't",
            "## Evidence",
            "## Code",
            "## Next",
        ];
        for w in order.windows(2) {
            assert!(at(w[0]) < at(w[1]), "{} before {}", w[0], w[1]);
        }
        assert!(md.trim_end().ends_with(CAVEAT));
        // Zoo: 3 rows, 1 passes DSR, 2 catalog ids have no row.
        assert!(md.contains("holds 3 strategy x symbol rows (3 strategies); 1 pass"));
        assert!(md.contains("1 of 3 rows pass (DSR at least 0.95; 2 rows have"));
        assert!(md.contains("`wheel` on XLV (synthetic option prices): Sharpe 3.40, DSR 1.00"));
        assert!(md.contains("#2 `vol_target` on SPY: CAGR 9.5% vs 11.0%, Sharpe 1.25 vs 0.73"));
        assert!(md.contains("2 of 5 catalog strategies"));
        assert!(md.contains("`lev_new`, `crash_new`"));
        // Holdout: 1 of 2 published beat SPY on CAGR; SPY 1.1 x 1.2 - 1 = 32.0% over 2021-2022.
        assert!(md.contains("1 of 2 published methods beat SPY's CAGR, 1 beat its Sharpe"));
        assert!(md.contains("over 2021-2022 was 32.0%"));
        assert!(md.contains("`zoo:a`: CAGR 25.0%, Sharpe 0.90"));
        assert!(md.contains("`zoo:a:top5`: CAGR 30.0%"));
        assert!(md.contains("(chosen by: Best CAGR)"));
        assert!(md.contains("beat SPY on neither CAGR nor Sharpe after 2020: `zoo:b`"));
        // Leave-out: zoo:a survives 2 of 2 cuts, zoo:b fails one.
        assert!(md.contains("1 of 2 configs beat SPY's CAGR in every cut: `zoo:a` (2 of 2 cuts)."));
        assert!(md.contains("`zoo:b`: 1 of 2 cuts (lost the lead: without Y)"));
        // Caps: (+2 - 1) / 2 = +0.5 over all; 20.0 - 25.0 = -5.0 over the leave-out set.
        assert!(md.contains("changed by +0.5 points a year on average against the uncapped twin over all 2 capped configs, and by -5.0 over the 1 capped variants"));
        assert!(
            md.contains("beat SPY's CAGR: 1 row(s) per symbol 1 of 1, 2 row(s) per symbol 0 of 1.")
        );
        let didnt = &md[at("## What didn't")..at("## Evidence")];
        assert!(didnt.contains("**Concentration caps**"));
        assert!(
            md.contains("1 of 2 configs beat SPY's CAGR in every cut: `cap1:zoo:a` (2 of 2 cuts).")
        );
        assert!(md.contains("from 9 of 9 lab files.\n"));
        // Stress: labelled synthetic; reference rows ignored; risky 9 of 20.
        assert!(md.contains("SYNTHETIC crash scenarios, not market data"));
        assert!(md.contains(
            "1 of 2 strategies had zero blow-up seeds across all 2 scenarios: `safe_one`"
        ));
        assert!(md.contains("`risky` 9 of 20 (bull 2, crash 7)"));
        assert!(md.contains("1 of 2 templates: `t-one`"));
        assert!(md.contains("`t-two` (template, blow-up seeds 4)."));
        assert!(md.contains("guard 0 9 of 20, guard 1 1 of 20"));
        assert!(md.contains("Fewest at guard 1 (1 against 9 unguarded)"));
        // Code and drafted Next.
        assert!(md.contains("## Code\nPR #42\n"));
        assert!(md.contains("Run the 2 catalog strategies with no real-data row"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_files_are_reported_not_fatal() {
        let d = dir("missing");
        put(&d, STRESS, "data,scenario\nsynthetic,bull\n");
        let md = build(&d, &ids(), None, Some("Try more seeds."), &[], &rel());
        for h in [
            "## Summary",
            "## What worked",
            "## What didn't",
            "## Evidence",
            "## Code",
            "## Next",
        ] {
            assert!(md.contains(h), "{h}");
        }
        assert!(md.contains("from 1 of 9 lab files (8 missing"));
        assert!(md.contains(&format!("`{}`: MISSING", d.join(LEADERBOARD).display())));
        assert!(md.contains(&format!(
            "Not read: `{}`: missing, not read",
            d.join(HOLDOUT).display()
        )));
        assert!(md.contains("missing column(s) row, kind, seeds, blowup_seeds"));
        assert!(md.contains("`unseen.csv`: not present"));
        assert!(md.contains("Not given: pass `--pr"));
        assert!(md.contains("## Next\nTry more seeds.\n"));
        assert!(md.trim_end().ends_with(CAVEAT));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn unseen_file_is_read_when_present() {
        let d = dir("unseen");
        put(
            &d,
            "study/unseen.csv",
            "strategy,symbols,beat_bh_cagr\na,X,true\na,Y,false\nb,Z,true\n",
        );
        let md = build(&d, &ids(), None, None, &[], &rel());
        assert!(md.contains("3 rows; columns: strategy, symbols, beat_bh_cagr. 2 distinct strategies. `beat_bh_cagr` true in 2 of 3."));
        assert!(md.contains("plus the unseen-data file"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn csv_quotes_and_args() {
        let t = Table::parse("a,b,c\n1,\"x, \"\"y\"\"\",3\n");
        assert_eq!(t.rows[0], vec!["1", "x, \"y\"", "3"]);
        assert!(parse(&["--bogus".into()]).is_err());
        let o = parse(&[
            "--out".into(),
            "/tmp/r.md".into(),
            "--pr".into(),
            "p".into(),
        ])
        .unwrap();
        assert_eq!(o.out, Some(PathBuf::from("/tmp/r.md")));
        assert_eq!(o.pr.as_deref(), Some("p"));
    }

    // ------------------------------------------------------------ charts

    const EQ: &str =
        "year,start,end,partial,spy_return,top_cagr_return,spy_equity,top_cagr_equity\n\
start,2019-01-02,,,,,1.0000,1.0000\n\
2019,2019-01-02,2020-01-02,false,0.3000,0.5000,1.3000,1.5000\n\
2020,2020-01-02,2021-01-04,false,0.1600,0.2000,1.5080,1.8000\n\
2021,2021-01-04,2022-01-03,false,0.1000,0.3000,1.6588,2.3400\n\
2022,2022-01-03,2022-07-04,true,0.2000,0.1000,1.9906,2.5740\n";

    const HIST: &str = r#"{"blend_id":"proof-balanced","source":"lab_folds","synthetic_data":false,
"synthetic_option_prices":true,"t":[1546387200,1577923200,1609718400,1641168000,1656892800],
"equity":[1.0,1.1,1.2,1.3,1.4],"benchmark":[1.0,1.3,1.508,1.6588,1.9906]}"#;

    /// Same blend as the CSV column: must not draw twice.
    const HIST_DUP: &str = r#"{"blend_id":"zoo-top-cagr","source":"lab_folds","synthetic_data":false,
"synthetic_option_prices":false,"t":[1546387200,1577923200],"equity":[1.0,9.0],"benchmark":[1.0,1.0]}"#;

    const LO_CHOICE: &str =
        "config,role,cut,removed,hold_cagr,hold_sharpe,hold_max_dd,beat_spy_cagr,beat_spy_sharpe\n\
zoo:a:top5,2020 return choice (best CAGR),as run,,0.2647,0.7,0.2,true,false\n\
zoo:a:top5,2020 return choice (best CAGR),without top 1 (MU),MU,0.1801,0.7,0.2,true,false\n\
zoo:a:top5,2020 return choice (best CAGR),without top 2 (MU; NVDA),MU+NVDA,0.1243,0.2,0.3,false,false\n\
zoo:a:top5,2020 return choice (best CAGR),without top 3 (MU; NVDA; MSFT),MU+NVDA+MSFT,0.0317,0.1,0.2,false,false\n\
zoo:a:top5,2020 return choice (best CAGR),without semiconductors,NVDA+MU,0.1603,0.5,0.1,true,false\n\
zoo:a:top5,2020 return choice (best CAGR),without AMD,AMD,0.2630,0.7,0.2,true,false\n\
zoo:b,other,as run,,0.0100,0.7,0.2,false,false\n";

    const SB_FULL: &str =
        "data,scenario,blend,source,seeds,max_dd_median,blowup_seeds,spy_max_dd_median,error\n\
synthetic,steady_bull,t-one,template,10,0.1000,0,0.1500,\n\
synthetic,tech_crash,t-one,template,10,0.3000,1,0.4500,\n\
synthetic,steady_bull,t-two,template,10,0.2000,0,0.1500,\n\
synthetic,tech_crash,t-two,template,10,0.5500,4,0.4500,\n\
synthetic,tech_crash,z-one,zoo,10,0.9000,9,0.4500,\n";

    const SG_FULL: &str = "data,scenario,strategy,guard,seeds,ret_median,blowup_seeds,error\n\
synthetic,steady_bull,a,0,10,0.2000,0,\n\
synthetic,steady_bull,a,1,10,0.1500,0,\n\
synthetic,steady_bull,b,0,10,0.1000,1,\n\
synthetic,steady_bull,b,1,10,0.0900,0,\n\
synthetic,tech_crash,a,0,10,-0.5000,6,\n\
synthetic,tech_crash,a,1,10,-0.2000,1,\n";

    const UN: &str = "data,set,scenario,row,kind,max_dd_worst,blowup_seeds,error\n\
synthetic,in_sample,steady_bull,lev_trend_atr,strategy,0.6300,0,\n\
synthetic,in_sample,tech_crash,lev_trend_atr,strategy,0.4000,0,\n\
synthetic,fresh_seeds,tech_crash,lev_trend_atr,strategy,0.6310,0,\n\
synthetic,unseen,volatile_chop,lev_trend_atr,strategy,0.5800,0,\n\
synthetic,unseen,volatile_chop,itm_leaps_trend,strategy,0.7700,2,\n";

    fn full_lab(name: &str) -> PathBuf {
        let d = dir(name);
        std::fs::create_dir_all(d.join("zoo/history")).unwrap();
        put(&d, crate::report_charts::EQUITY_CSV, EQ);
        put(&d, "zoo/history/proof-balanced-folds.json", HIST);
        put(&d, "zoo/history/zoo-top-cagr-folds.json", HIST_DUP);
        put(&d, HOLDOUT, HO);
        put(&d, HOLDOUT_YEARS, HY);
        put(&d, LEAVEOUT, LO_CHOICE);
        put(&d, STRESS_BLENDS, SB_FULL);
        put(&d, STRESS_GUARD, SG_FULL);
        put(&d, "stress/unseen.csv", UN);
        put(&d, crate::report_charts::PROGRESS_CSV, PROGRESS);
        put(&d, GENERATED, GEN);
        put(&d, GENERATED_BLENDS, GEN_BLENDS);
        put(
            &d,
            crate::report_charts::GENERATED_ROBUST,
            &crate::robust_charts::tests::csv(),
        );
        put(
            &d,
            crate::report_charts::GENERATED_WF,
            &crate::wf_charts::tests::csv(),
        );
        put(
            &d,
            crate::report_charts::GENERATED_COSTS,
            &crate::cost_charts::tests::csv(),
        );
        put(
            &d,
            crate::report_charts::GENERATED_HOLDOUT,
            &crate::holdout_charts::tests::csv(),
        );
        put(
            &d,
            crate::report_charts::GENERATED_HOLDOUT_FRESH,
            &crate::holdout_fresh::tests::csv_fixture(),
        );
        put(
            &d,
            crate::report_charts::GENERATED_WF_FRESH,
            &crate::wf_fresh::tests::csv_fixture(),
        );
        d
    }

    const GEN: &str = "# SYNTHETIC scenarios: generated rules\n\
source,id,label,is_sharpe,oos_sharpe,blowups,dsr,dsr_pass,survivor\n\
SYNTHETIC,gen_0001,a,0.10,0.20,0,0.10,false,false\n\
SYNTHETIC,gen_0002,b,0.30,0.70,0,0.60,false,true\n\
SYNTHETIC,gen_0003,c,0.50,0.40,1,0.30,false,false\n\
SYNTHETIC,gen_0004,d,0.70,0.80,0,0.97,true,true\n";

    const GEN_BLENDS: &str = "# SYNTHETIC scenarios: survivor blends\n\
data,row,name,kind,scenario,is_sharpe,oos_sharpe,oos_cagr,worst_dd,blowups,dsr\n\
synthetic,hold-spy,hold SPY,reference,all,-0.04,0.41,0.04,0.68,0,0.0\n\
synthetic,hold-spy,hold SPY,reference,crash,-0.5,0.1,0.01,0.68,0,\n\
synthetic,hold-qqq,hold QQQ,reference,all,-0.03,0.43,0.06,0.70,0,0.0\n\
synthetic,gen_0004,gen_0004,survivor,all,0.7,0.61,0.08,0.21,0,0.81\n\
synthetic,crash-aware,Crash-aware,template,all,-0.16,0.16,0.05,0.39,0,0.1\n\
synthetic,gen-top-2,top 2,blend,all,0.5,0.64,0.09,0.27,0,0.85\n\
synthetic,gen-risk-off,risk-off,blend,all,0.2,0.26,0.04,0.36,0,0.2\n";

    const PROGRESS: &str = "round,strategies_in_catalog,strategy_rows_tested,templates,notes\n\
1,,,,\n\
2,,,7,\n\
3,94,1564,15,\"current, from the catalog\"\n";

    /// Balanced tags: every opened element is closed in order (self-closing allowed).
    fn well_formed(svg: &str) -> Result<(), String> {
        if !svg.starts_with("<svg") || !svg.trim_end().ends_with("</svg>") {
            return Err("not an <svg> document".into());
        }
        let mut stack: Vec<String> = Vec::new();
        let mut rest = svg;
        while let Some(i) = rest.find('<') {
            let j = rest[i..].find('>').ok_or("unclosed <")? + i;
            let tag = &rest[i + 1..j];
            let text = &rest[..i];
            if text.contains('<') || text.contains('>') {
                return Err(format!("raw angle bracket in text {text:?}"));
            }
            rest = &rest[j + 1..];
            if tag.starts_with('?') || tag.starts_with('!') {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                match stack.pop() {
                    Some(open) if open == name.trim() => {}
                    other => return Err(format!("</{name}> closes {other:?}")),
                }
            } else if !tag.ends_with('/') {
                let name = tag.split_whitespace().next().unwrap_or("").to_string();
                stack.push(name);
            }
        }
        if stack.is_empty() {
            Ok(())
        } else {
            Err(format!("unclosed {stack:?}"))
        }
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn charts_are_drawn_well_formed_and_embedded() {
        let d = full_lab("charts");
        main(&args(&["--lab", d.to_str().unwrap()])).unwrap();
        let synthetic = [
            "stress_templates.svg",
            "guard.svg",
            "unseen.svg",
            "generated.svg",
        ];
        for f in [
            "generated.svg",
            "equity.svg",
            "holdout.svg",
            "leaveout.svg",
            "stress_templates.svg",
            "guard.svg",
            "unseen.svg",
        ] {
            let svg = std::fs::read_to_string(d.join("report").join(f))
                .unwrap_or_else(|e| panic!("{f}: {e}"));
            well_formed(&svg).unwrap_or_else(|e| panic!("{f}: {e}"));
            assert!(svg.contains("<title>"), "{f}");
            assert!(svg.contains("Source: "), "{f}");
            assert!(!svg.contains("<rect width="), "{f}: no background rect");
            let label = if synthetic.contains(&f) {
                crate::report_charts::SYNTH
            } else {
                crate::report_charts::REAL
            };
            assert!(svg.contains(label), "{f}: {label}");
            // Deterministic: drawing again gives the same bytes.
            let again = crate::report_charts::draw(&d);
            let c = again.iter().find(|c| c.file == f).unwrap();
            assert_eq!(c.svg.as_ref().unwrap(), &svg, "{f}");
        }
        let eq = std::fs::read_to_string(d.join("report/equity.svg")).unwrap();
        assert!(eq.contains("zoo:top_cagr") && eq.contains("proof:balanced\u{2020}"));
        assert_eq!(eq.matches(">zoo:top_cagr<").count(), 1, "deduplicated");
        assert!(eq.contains("2.6x vs SPY 2.0x"));
        let ho = std::fs::read_to_string(d.join("report/holdout.svg")).unwrap();
        // SPY over 2021-2022: 1.1 x 1.2 over 2021-01-04..2022-07-04; Sharpe needs 2 full years.
        assert!(ho.contains("zoo:a") && ho.contains(">25.0%<") && !ho.contains("zoo:a:top5"));
        let lo = std::fs::read_to_string(d.join("report/leaveout.svg")).unwrap();
        for cut in [
            "as run",
            "without top 1 (MU)",
            "without top 2 (MU; NVDA)",
            "without top 3 (MU; NVDA; MSFT)",
            "without semiconductors",
            ">12.4%<",
        ] {
            assert!(lo.contains(cut), "{cut}");
        }
        assert!(!lo.contains("without AMD"));
        let st = std::fs::read_to_string(d.join("report/stress_templates.svg")).unwrap();
        assert!(st.contains("55% (tech_crash)") && st.contains("4 of 20") && !st.contains("z-one"));
        let gu = std::fs::read_to_string(d.join("report/guard.svg")).unwrap();
        // Guard 1: blow-ups 1 of 30; bull cost median of (-5, -1) = -3.0 points.
        assert!(gu.contains("1 of 30") && gu.contains("-3.0 pts") && gu.contains("7 of 30"));
        let un = std::fs::read_to_string(d.join("report/unseen.svg")).unwrap();
        assert!(un.contains("S100 lev_trend_atr") && un.contains("-63%") && un.contains("-77%"));
        assert!(!un.contains("S99 "), "rule without rows is left out");
        let pg = std::fs::read_to_string(d.join("report/progress.svg")).unwrap();
        well_formed(&pg).unwrap();
        assert!(pg.contains("Source: ") && pg.contains("progress.csv"));
        assert!(pg.contains(">1564<") && pg.contains(">94<") && pg.contains(">7<"));
        assert!(pg.contains(">R1<") && pg.contains("round 3: current, from the catalog"));
        // Empty cells are skipped: 1 catalog bar, 1 rows bar, 2 template bars.
        assert_eq!(pg.matches("<rect ").count(), 4);

        let ge = std::fs::read_to_string(d.join("report/generated.svg")).unwrap();
        // Spearman of (0.1, 0.3, 0.5, 0.7) vs (0.2, 0.7, 0.4, 0.8) = 0.8; 2 survivors.
        assert!(
            ge.contains("Spearman rank correlation 0.80") && ge.contains("4 rules, 2 survivors")
        );
        assert_eq!(
            ge.matches("<circle ").count(),
            4 + 6 + 4,
            "rules, blends, legend dots"
        );
        assert!(ge.contains(&format!(r#"fill="{}""#, crate::report_charts::BLUE)));
        assert!(ge.contains("SPY OOS 0.41") && ge.contains("SPY IS -0.04"));
        assert!(ge.contains("5 gen-top-2 (blend): OOS Sharpe 0.64, worst DD -27%, 0 blow-ups"));
        assert_eq!(
            ge.matches(" blow-ups</text>").count(),
            6,
            "only the pooled rows"
        );

        let md = std::fs::read_to_string(d.join("REPORT.md")).unwrap();
        let at = |h: &str| md.find(h).unwrap_or_else(|| panic!("no {h}"));
        assert!(at("## What didn't") < at("## Charts") && at("## Charts") < at("## Evidence"));
        let worked = &md[at("## What worked")..at("## What didn't")];
        assert!(worked.contains("**Generated rules** (SYNTHETIC scenarios"));
        assert!(worked.contains("3 of 4 rules had no blow-up on the screening paths; 2 survivors"));
        assert!(worked.contains("Best of 2 survivor blends"));
        assert!(worked.contains("`gen-top-2` OOS Sharpe 0.64, CAGR 9.0%, worst DD -27.0%, 0 blow-ups; vs `hold-spy` OOS Sharpe 0.41"));
        assert!(worked.contains("`crash-aware` OOS Sharpe 0.16"));
        let didnt = &md[at("## What didn't")..at("## Charts")];
        assert!(didnt.contains("1 of 4 pass the deflated Sharpe test (N = 4)"));
        assert!(didnt.contains("in-sample and out-of-sample Sharpe is 0.80"));
        assert!(didnt.contains("OOS Sharpe (0.610): `gen-risk-off` 0.260."));
        assert!(didnt.contains("No blend reaches DSR 0.95 (best `gen-top-2` 0.85)."));
        assert!(md.contains("4 rows; SYNTHETIC scenarios, generated rules (optional)."));
        for f in [
            "progress",
            "equity",
            "holdout",
            "leaveout",
            "stress_templates",
            "guard",
            "unseen",
            "generated",
            "robust",
            "walkforward",
            "costs",
            "gen_holdout",
            "gen_holdout_pools",
            "gen_holdout_fresh",
            "gen_walkforward_fresh",
        ] {
            assert!(md.contains(&format!("](report/{f}.svg)")), "{f}");
        }
        assert!(md.contains("(15 of 15 charts;"));
        assert!(
            at("](report/progress.svg)") < at("](report/equity.svg)"),
            "progress first"
        );
        assert!(!md.contains("Not drawn"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_chart_data_is_noted_and_stale_charts_removed() {
        let d = dir("charts-missing");
        std::fs::create_dir_all(d.join("report")).unwrap();
        std::fs::write(d.join("report/guard.svg"), "<svg></svg>").unwrap();
        put(&d, STRESS_BLENDS, SB_FULL);
        main(&args(&["--lab", d.to_str().unwrap()])).unwrap();
        assert!(d.join("report/stress_templates.svg").exists());
        assert!(!d.join("report/guard.svg").exists(), "stale chart removed");
        assert!(!d.join("report/equity.svg").exists());
        let md = std::fs::read_to_string(d.join("REPORT.md")).unwrap();
        assert!(md.contains("(1 of 15 charts;"));
        assert!(md.contains("- Not drawn: `robust.svg`:"));
        assert!(md.contains(&format!(
            "- Not drawn: `generated.svg`: `{}`: missing, not read.",
            d.join(GENERATED).display()
        )));
        assert!(!md.contains("**Generated rules**"), "optional and absent");
        assert!(md.contains("- Not drawn: `progress.svg`:"));
        assert!(!d.join("report/progress.svg").exists());
        assert!(md.contains("](report/stress_templates.svg)"));
        assert!(md.contains(&format!(
            "- Not drawn: `guard.svg`: `{}`: missing, not read.",
            d.join(STRESS_GUARD).display()
        )));
        assert!(md.contains("- Not drawn: `equity.svg`:"));
        assert!(md.contains("- Not drawn: `holdout.svg`:"));
        assert!(md.contains("- Not drawn: `unseen.svg`: `unseen.csv`: not present"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn image_base_urls() {
        let base = "https://raw.githubusercontent.com/caoboyeehaw/beefmaster/abc123";
        let u = Images::Url {
            base: "https://raw.githubusercontent.com/o/r/abc123/",
            dir: url_dir(Path::new("./docs/lab/report")),
        };
        assert_eq!(
            u.link("equity.svg"),
            "https://raw.githubusercontent.com/o/r/abc123/docs/lab/report/equity.svg?sanitize=true"
        );
        assert_eq!(url_dir(Path::new("/abs/lab/report")), "docs/lab/report");
        assert_eq!(
            relative_dir(Path::new("docs/lab"), Path::new("docs/lab/report")),
            "report/"
        );
        assert_eq!(
            relative_dir(Path::new("out"), Path::new("docs/lab/report")),
            "../docs/lab/report/"
        );
        assert_eq!(
            relative_dir(Path::new(""), Path::new("docs/lab/report")),
            "docs/lab/report/"
        );
        assert!(parse(&args(&["--issue-out", "x.md"])).is_err());
        assert!(parse(&args(&["--image-base", "raw/x"])).is_err());

        // --image-base alone: REPORT.md links to the URL.
        let d = full_lab("charts-url");
        main(&args(&["--lab", d.to_str().unwrap(), "--image-base", base])).unwrap();
        let md = std::fs::read_to_string(d.join("REPORT.md")).unwrap();
        let want = format!("]({base}/docs/lab/report/equity.svg?sanitize=true)");
        assert!(md.contains(&want), "{want}");
        assert!(!md.contains("](report/"));

        // With --issue-out: REPORT.md keeps relative links, the issue file gets the URLs.
        let issue = d.join("issue/ISSUE.md");
        main(&args(&[
            "--lab",
            d.to_str().unwrap(),
            "--image-base",
            &format!("{base}/"),
            "--issue-out",
            issue.to_str().unwrap(),
        ]))
        .unwrap();
        let md = std::fs::read_to_string(d.join("REPORT.md")).unwrap();
        let is = std::fs::read_to_string(&issue).unwrap();
        assert!(md.contains("](report/unseen.svg)") && !md.contains("raw.githubusercontent"));
        assert!(is.contains(&format!(
            "]({base}/docs/lab/report/unseen.svg?sanitize=true)"
        )));
        let back = is
            .replace(&format!("]({base}/docs/lab/report/"), "](report/")
            .replace(".svg?sanitize=true)", ".svg)");
        assert_eq!(
            back, md,
            "the issue variant differs only in its image links"
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
