//! The generated rules in the app (the Blend tab's Zoo view, "Generated" section).
//! `bm_backtest::generated_specs()` composes each rule from five blocks
//! (`entry | filter | sizing | exit | vehicle`); `bm-lab generate` screened them on SYNTHETIC
//! scenarios (generated prices, not market data) and wrote `docs/lab/generated/generated.csv`.
//!
//! Commands:
//! * `generated_list {dir?, filter?}`: every rule with its blocks, plus the lab's synthetic
//!   screen metrics when that CSV is readable (otherwise the metrics are empty and `lab_error`
//!   says why; never a failure), filtered by block, text and survivors, and sorted.
//! * `generated_run {id, request?}`: backtests one rule on the app's own daily-data feed exactly
//!   as a catalog strategy is backtested (`bm_backtest::run`: equity, benchmark, drawdown,
//!   yearly returns, trades). A clear error when the feed has no data for the rule's symbols.
//! * `generated_blend {ids, weighting?, regime_sma?, vix_max?, name?}`: an unsaved allocating
//!   blend of picked rules (one sleeve each), built by the zoo's blend builder; it opens in
//!   the editor like a zoo pick. Generated ids resolve as blend sleeves in `bm-blend`.
//!
//! Backtests only: nothing here trades or reaches a broker.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::path::PathBuf;

use bm_backtest::{BacktestRequest, BacktestResult, GenSpec};
use bm_blend::WeightMode;
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::zoo::{ZooBlendSpec, ZooPick};
use crate::AppService;

/// What the lab's metrics are (shown next to them in the view).
pub const LAB_NOTE: &str = "SYNTHETIC scenarios, not market data";

/// The lab's screen of one rule (`generated.csv`), on synthetic scenarios.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct GenLab {
    /// Scenario paths in the screen.
    pub screen_paths: u32,
    pub is_sharpe: f64,
    pub is_cagr: f64,
    /// Out-of-sample (second half of each path's window) Sharpe and growth.
    pub oos_sharpe: f64,
    pub oos_cagr: f64,
    pub oos_worst_dd: f64,
    /// Worst drawdown over every path, in and out of sample.
    pub worst_dd: f64,
    /// Paths where the rule lost (nearly) everything.
    pub blowups: u32,
    pub exposure: f64,
    /// Deflated Sharpe of the out-of-sample daily Sharpe (None: not computed).
    pub dsr: Option<f64>,
    pub beats_spy_oos: bool,
    /// Passed the screen, made the finals (full seeds), survived the finals.
    pub screen_survivor: bool,
    pub finalist: bool,
    pub survivor: bool,
    /// Full-seed out-of-sample Sharpe, growth and worst drawdown (finalists only).
    pub full_oos_sharpe: Option<f64>,
    pub full_oos_cagr: Option<f64>,
    pub full_worst_dd: Option<f64>,
}

/// One generated rule.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GenRow {
    /// `gen_0001`...
    pub id: String,
    /// `entry | filter | sizing | exit | vehicle`.
    pub label: String,
    pub entry: String,
    pub filter: String,
    pub sizing: String,
    pub exit: String,
    pub vehicle: String,
    /// Symbols the rule reads or trades.
    pub symbols: Vec<String>,
    /// Option vehicle (synthetic Black-Scholes prices in a backtest).
    pub options: bool,
    /// Trades a 2x or 3x fund.
    pub levered: bool,
    /// The lab's synthetic screen (None: CSV not found, or no row for this rule).
    pub lab: Option<GenLab>,
}

/// What to sort by. Metrics sort best first; rules without lab metrics go last.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum GenSort {
    #[default]
    Id,
    Label,
    Entry,
    Filter,
    Sizing,
    Exit,
    Vehicle,
    OosSharpe,
    OosCagr,
    /// Smallest worst drawdown first.
    WorstDd,
    /// Fewest blow-ups first.
    Blowups,
    Dsr,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct GenFilter {
    /// Words that must all appear in the id, label or symbols (any case).
    pub text: String,
    /// Block labels to keep ("" = any).
    pub entry: String,
    pub filter: String,
    pub sizing: String,
    pub exit: String,
    pub vehicle: String,
    /// Only rules that survived the lab's finals.
    pub only_survivors: bool,
    pub sort: GenSort,
    /// Flip the sort's natural order.
    pub reverse: bool,
    /// Rows returned (0 = all that match).
    pub limit: u32,
}

/// Every block label, in the grammar's order (for the filters).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GenBlocks {
    pub entry: Vec<String>,
    pub filter: Vec<String>,
    pub sizing: Vec<String>,
    pub exit: Vec<String>,
    pub vehicle: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GenList {
    /// Generated rules (all of them).
    pub total: u32,
    /// Rules matching the filter (before the limit).
    pub matched: u32,
    pub rows: Vec<GenRow>,
    pub blocks: GenBlocks,
    /// The lab file read ("" when none).
    pub lab_path: String,
    /// Rules with lab metrics, and those that survived the finals.
    pub lab_rows: u32,
    pub survivors: u32,
    /// What the lab metrics are: SYNTHETIC scenarios, not market data.
    pub lab_note: String,
    /// Why there are no lab metrics (file missing or unreadable), or which rows were stale.
    pub lab_error: Option<String>,
}

/// `generated_blend`'s arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct GenBlendSpec {
    /// Generated ids, one sleeve each (at most 12).
    pub ids: Vec<String>,
    pub weighting: WeightMode,
    pub regime_sma: u32,
    pub vix_max: f64,
    pub name: String,
}

impl Default for GenBlendSpec {
    fn default() -> Self {
        Self {
            ids: Vec::new(),
            weighting: WeightMode::Equal,
            regime_sma: 0,
            vix_max: 0.0,
            name: String::new(),
        }
    }
}

// ------------------------------------------------------------------ rows

fn row_of(s: &GenSpec) -> GenRow {
    GenRow {
        id: s.id(),
        label: s.label(),
        entry: s.entry.label().into(),
        filter: s.filter.label().into(),
        sizing: s.sizing.label().into(),
        exit: s.exit.label().into(),
        vehicle: s.vehicle.label().into(),
        symbols: s.symbols(),
        options: s.uses_options(),
        // The 2x and 3x funds are the only vehicles traded under another symbol than the index.
        levered: s.vehicle.traded() != s.vehicle.base(),
        lab: None,
    }
}

/// Distinct labels of one block, in the block's own order.
fn labels<T: Ord + Copy>(
    specs: &[GenSpec],
    get: impl Fn(&GenSpec) -> T,
    label: impl Fn(T) -> &'static str,
) -> Vec<String> {
    let mut v: Vec<T> = specs.iter().map(get).collect();
    v.sort();
    v.dedup();
    v.into_iter().map(|b| label(b).to_string()).collect()
}

fn blocks(specs: &[GenSpec]) -> GenBlocks {
    GenBlocks {
        entry: labels(specs, |s| s.entry, |b| b.label()),
        filter: labels(specs, |s| s.filter, |b| b.label()),
        sizing: labels(specs, |s| s.sizing, |b| b.label()),
        exit: labels(specs, |s| s.exit, |b| b.label()),
        vehicle: labels(specs, |s| s.vehicle, |b| b.label()),
    }
}

// ------------------------------------------------------------------ the lab file

/// `docs/lab/generated` next to the working directory or the executable, or above either.
pub(crate) fn find_lab() -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(d) = std::env::current_dir() {
        starts.push(d);
    }
    if let Ok(e) = std::env::current_exe() {
        if let Some(p) = e.parent() {
            starts.push(p.to_path_buf());
        }
    }
    starts.iter().find_map(|s| {
        s.ancestors()
            .map(|a| a.join("docs").join("lab").join("generated"))
            .find(|p| p.join("generated.csv").is_file())
    })
}

/// Parse `generated.csv` by its header (comment lines start with `#`): id -> (label, metrics).
pub fn parse_lab(text: &str) -> Result<HashMap<String, (String, GenLab)>, String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let head: Vec<&str> = lines
        .next()
        .ok_or("generated.csv is empty")?
        .split(',')
        .map(str::trim)
        .collect();
    let col = |name: &str| head.iter().position(|h| *h == name);
    for need in ["id", "label", "oos_sharpe"] {
        if col(need).is_none() {
            return Err(format!("generated.csv has no `{need}` column"));
        }
    }
    let mut out = HashMap::new();
    for (k, line) in lines.enumerate() {
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != head.len() {
            return Err(format!(
                "generated.csv data row {}: {} fields, expected {}",
                k + 1,
                f.len(),
                head.len()
            ));
        }
        let s = |name: &str| col(name).map_or("", |i| f[i].trim());
        let num = |name: &str| s(name).parse::<f64>().ok().filter(|x| x.is_finite());
        let int = |name: &str| s(name).parse::<u32>().unwrap_or(0);
        let flag = |name: &str| s(name) == "true";
        let lab = GenLab {
            screen_paths: int("screen_paths"),
            is_sharpe: num("is_sharpe").unwrap_or(0.0),
            is_cagr: num("is_cagr").unwrap_or(0.0),
            oos_sharpe: num("oos_sharpe").unwrap_or(0.0),
            oos_cagr: num("oos_cagr").unwrap_or(0.0),
            oos_worst_dd: num("oos_worst_dd").unwrap_or(0.0),
            worst_dd: num("worst_dd").unwrap_or(0.0),
            blowups: int("blowups"),
            exposure: num("exposure").unwrap_or(0.0),
            dsr: num("dsr"),
            beats_spy_oos: flag("beats_spy_oos"),
            screen_survivor: flag("screen_survivor"),
            finalist: flag("finalist"),
            survivor: flag("survivor"),
            full_oos_sharpe: num("full_oos_sharpe"),
            full_oos_cagr: num("full_oos_cagr"),
            full_worst_dd: num("full_worst_dd"),
        };
        out.insert(s("id").to_string(), (s("label").to_string(), lab));
    }
    Ok(out)
}

/// Every rule with the lab's metrics attached where the CSV has the same rule under its id.
/// Never fails: a missing or unreadable file leaves the metrics empty and says why.
fn all_rows(dir: Option<PathBuf>) -> (Vec<(GenSpec, GenRow)>, String, Option<String>) {
    let specs = bm_backtest::generated_specs();
    let mut rows: Vec<(GenSpec, GenRow)> = specs.iter().map(|s| (*s, row_of(s))).collect();
    let Some(dir) = dir.or_else(find_lab) else {
        return (
            rows,
            String::new(),
            Some("docs/lab/generated/generated.csv was not found next to the app (run `bm-lab generate`)".into()),
        );
    };
    let path = dir.join("generated.csv");
    let lab = match std::fs::read_to_string(&path)
        .map_err(|e| format!("read {}: {e}", path.display()))
        .and_then(|t| parse_lab(&t))
    {
        Ok(l) => l,
        Err(e) => return (rows, path.display().to_string(), Some(e)),
    };
    let mut stale = 0;
    for (_, r) in &mut rows {
        if let Some((label, m)) = lab.get(&r.id) {
            if *label == r.label {
                r.lab = Some(m.clone());
            } else {
                stale += 1;
            }
        }
    }
    let err = (stale > 0).then(|| {
        format!("{stale} rows of the lab file name another rule than today's grammar: their metrics are left out (rerun `bm-lab generate`)")
    });
    (rows, path.display().to_string(), err)
}

fn matches(r: &GenRow, f: &GenFilter) -> bool {
    let block = |want: &str, have: &str| want.trim().is_empty() || want.trim() == have;
    if !(block(&f.entry, &r.entry)
        && block(&f.filter, &r.filter)
        && block(&f.sizing, &r.sizing)
        && block(&f.exit, &r.exit)
        && block(&f.vehicle, &r.vehicle))
    {
        return false;
    }
    if f.only_survivors && !r.lab.as_ref().is_some_and(|l| l.survivor) {
        return false;
    }
    let hay = format!("{} {} {}", r.id, r.label, r.symbols.join(" ")).to_lowercase();
    f.text
        .split_whitespace()
        .all(|w| hay.contains(&w.to_lowercase()))
}

fn sort_rows(v: &mut [(GenSpec, GenRow)], sort: GenSort, reverse: bool) {
    // A metric, oriented so that larger is better.
    let metric = |r: &GenRow| -> Option<f64> {
        let l = r.lab.as_ref()?;
        match sort {
            GenSort::OosSharpe => Some(l.oos_sharpe),
            GenSort::OosCagr => Some(l.oos_cagr),
            GenSort::WorstDd => Some(-l.worst_dd),
            GenSort::Blowups => Some(-(l.blowups as f64)),
            GenSort::Dsr => l.dsr,
            _ => None,
        }
    };
    let flip = |o: Ordering| if reverse { o.reverse() } else { o };
    v.sort_by(|(sa, a), (sb, b)| {
        let o = match sort {
            GenSort::Id => flip(sa.index.cmp(&sb.index)),
            GenSort::Label => flip(a.label.cmp(&b.label)),
            GenSort::Entry => flip(sa.entry.cmp(&sb.entry)),
            GenSort::Filter => flip(sa.filter.cmp(&sb.filter)),
            GenSort::Sizing => flip(sa.sizing.cmp(&sb.sizing)),
            GenSort::Exit => flip(sa.exit.cmp(&sb.exit)),
            GenSort::Vehicle => flip(sa.vehicle.cmp(&sb.vehicle)),
            _ => match (metric(a), metric(b)) {
                (Some(x), Some(y)) => flip(y.total_cmp(&x)),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                (None, None) => Ordering::Equal,
            },
        };
        o.then(sa.index.cmp(&sb.index))
    });
}

/// The rules, filtered and sorted, with the lab's metrics from `dir` (default: found next to
/// the app).
pub fn list(dir: Option<PathBuf>, f: &GenFilter) -> GenList {
    let (rows, lab_path, lab_error) = all_rows(dir);
    let specs: Vec<GenSpec> = rows.iter().map(|(s, _)| *s).collect();
    let total = rows.len() as u32;
    let lab_rows = rows.iter().filter(|(_, r)| r.lab.is_some()).count() as u32;
    let survivors = rows
        .iter()
        .filter(|(_, r)| r.lab.as_ref().is_some_and(|l| l.survivor))
        .count() as u32;
    let mut v: Vec<(GenSpec, GenRow)> = rows.into_iter().filter(|(_, r)| matches(r, f)).collect();
    sort_rows(&mut v, f.sort, f.reverse);
    let matched = v.len() as u32;
    if f.limit > 0 {
        v.truncate(f.limit as usize);
    }
    GenList {
        total,
        matched,
        rows: v.into_iter().map(|(_, r)| r).collect(),
        blocks: blocks(&specs),
        lab_path,
        lab_rows,
        survivors,
        lab_note: LAB_NOTE.into(),
        lab_error,
    }
}

// ------------------------------------------------------------------ backtest

/// Loads daily bars: (symbols, required symbols, from, to) -> bars per symbol.
pub type Loader<'a> =
    dyn Fn(&[String], &[String], i64, i64) -> Result<HashMap<String, Vec<Bar>>, String> + 'a;

/// Backtest one generated rule like a catalog strategy: the request's dates, cash and costs
/// (default: the last ten years), the rule's own symbols plus one year of warm-up history,
/// SPY (or the request's benchmark) as the buy-and-hold benchmark.
pub fn run_rule(
    id: &str,
    base: Option<BacktestRequest>,
    now: i64,
    load: &Loader,
) -> Result<BacktestResult, String> {
    let spec = bm_backtest::generated_spec(id.trim()).ok_or_else(|| {
        format!(
            "generated_run: no generated rule `{id}` (ids run gen_0001 to gen_{:04})",
            bm_backtest::generated_specs().len()
        )
    })?;
    let info = spec.info();
    let mut req = base.unwrap_or_default();
    let end = req.end.unwrap_or(now);
    let start = req.start.unwrap_or(end - 10 * 365 * 86_400);
    if start >= end {
        return Err("generated_run: the start date must be before the end date".into());
    }
    let from = start - 400 * 86_400;
    let required = info.required_symbols.clone();
    let mut symbols = required.clone();
    symbols.extend(info.optional_symbols.iter().cloned());
    symbols.push(req.benchmark.clone().unwrap_or_else(|| "SPY".into()));
    let data = load(&symbols, &required, from, end).map_err(|e| {
        format!(
            "generated_run {}: market data is unavailable for {} ({e}). Backtests read the app's daily-data feed; try again when it can be reached.",
            spec.id(),
            required.join(", ")
        )
    })?;
    req.strategy = spec.id();
    // A generated rule has a fixed universe and no parameters.
    req.symbols = Vec::new();
    req.params = HashMap::new();
    req.start = Some(start);
    req.end = Some(end);
    bm_backtest::run(&req, &data).map_err(|e| format!("generated_run {}: {e}", spec.id()))
}

/// An unsaved allocating blend of the picked rules (the zoo's builder: equal shares, optional
/// trend or VIX filter). Opens in the editor; nothing is saved.
pub fn build_blend(spec: &GenBlendSpec, now: i64) -> Result<bm_blend::Blend, String> {
    let mut rows = Vec::new();
    for id in &spec.ids {
        let g = bm_backtest::generated_spec(id.trim())
            .ok_or_else(|| format!("generated_blend: no generated rule `{id}`"))?;
        rows.push(ZooPick {
            strategy: g.id(),
            symbols: Vec::new(),
        });
    }
    let name = match spec.name.trim() {
        "" if rows.len() == 1 => format!("Generated: {}", rows[0].strategy),
        "" if !rows.is_empty() => format!(
            "Generated: {} and {} more",
            rows[0].strategy,
            rows.len() - 1
        ),
        x => x.to_string(),
    };
    crate::zoo::build_blend(
        &ZooBlendSpec {
            rows,
            weighting: spec.weighting,
            regime_sma: spec.regime_sma,
            vix_max: spec.vix_max,
            regime: "SPY".into(),
            allow_puts: false,
            name,
        },
        now,
    )
}

// ------------------------------------------------------------------ commands

fn dir_arg(a: &Value) -> Option<PathBuf> {
    a.get("dir")
        .and_then(Value::as_str)
        .filter(|d| !d.trim().is_empty())
        .map(PathBuf::from)
}

impl AppService {
    /// `generated_*` commands.
    pub(crate) fn generated_dispatch(&self, cmd: &str, a: &Value) -> Result<Value, String> {
        match cmd {
            "generated_list" => {
                let f: GenFilter = crate::opt_arg(a, "filter")?.unwrap_or_default();
                crate::to_value(list(dir_arg(a), &f))
            }
            "generated_run" => {
                let id: String = crate::arg(a, "id")?;
                let req: Option<BacktestRequest> = crate::opt_arg(a, "request")?;
                let load = |s: &[String], r: &[String], from: i64, end: i64| {
                    self.load_history(s, r, from, end)
                };
                crate::to_value(run_rule(&id, req, crate::now(), &load)?)
            }
            "generated_blend" => {
                let spec: GenBlendSpec = match a {
                    Value::Null => GenBlendSpec::default(),
                    v => serde_json::from_value(v.clone())
                        .map_err(|e| format!("generated_blend: {e}"))?,
                };
                crate::to_value(build_blend(&spec, crate::now())?)
            }
            other => Err(format!("unknown command `{other}`")),
        }
    }
}

#[cfg(test)]
#[path = "generated_tests.rs"]
mod tests;
