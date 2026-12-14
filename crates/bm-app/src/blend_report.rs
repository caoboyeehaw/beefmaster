//! One-page report of a blend (`blend_report {id}`, `blend_report_markdown {id}`): everything the
//! app already knows about it in one place, read-only. It gathers the blend itself, its latest
//! backtest against the benchmark (with the in-sample / out-of-sample split when a run has one),
//! the best walk-forward run whose latest pick is this blend, the latest crash test (synthetic
//! scenarios, not market data), the forward paper track and what each strategy added; then sets
//! flags and writes a short verdict by fixed rules (no model calls).
//!
//! Nothing here runs a backtest, writes a file or touches the broker: it only reads the history
//! (`blend_history`), the crash-test tables (`blend_stress`) and the track ledgers (`blend_track`).

use crate::blend_history::{self, RunSummary};
use crate::blend_stress::{BlendStressReport, BlendStressScenario, LABEL as STRESS_LABEL};
use crate::blend_track::{self, TrackLineKind, TrackSummary, MIN_DAYS};
use crate::{clock, now, AppService};
use bm_backtest::Metrics;
use bm_blend::history::{thin_index, BlendRun, RunSource, SleeveContribution};
use bm_blend::Blend;
use bm_lab::stress::BLOWUP_DD;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use ts_rs::TS;

/// Fewer years of backtest data than this is flagged as a short history.
pub const MIN_YEARS: f64 = 5.0;
/// Out-of-sample Sharpe this far below the in-sample one (absolute) is flagged...
pub const OOS_SHARPE_GAP: f64 = 0.5;
/// ...and so is one below this share of a positive in-sample Sharpe.
pub const OOS_SHARPE_SHARE: f64 = 0.5;
/// Most points of a curve in the report (the full run stays in the history).
pub const REPORT_POINTS: usize = 400;
/// Prefix of the history ids of walk-forward searches (`blend_wf`).
const WF_PREFIX: &str = "wf-";
/// Leveraged and inverse funds that `bm_blend::caps::underlying` does not map to an index.
const LEVERAGED_EXTRA: &[&str] = &[
    "SQQQ", "QID", "SPXU", "SDS", "SPXS", "UDOW", "SDOW", "DDM", "URTY", "SRTY", "TZA", "UWM",
    "SOXS", "TECS", "TMV", "TBT", "UVXY", "LABU", "LABD", "FAS", "FAZ", "NUGT", "DUST", "YINN",
    "FNGU", "BULZ", "ROM", "USD", "UYG", "ERX", "GUSH", "DRN", "CURE", "WEBL", "HIBL", "NAIL",
];

// ------------------------------------------------------------------------------ types

/// What a flag warns about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ReportFlagKind {
    /// Option legs priced with a model (no historical chains).
    SyntheticOptions,
    /// Holds leveraged or inverse funds (or a leveraged strategy).
    LeveragedFunds,
    /// A crash-test seed lost [`BLOWUP_DD`] or more.
    CrashBlowup,
    /// Out-of-sample Sharpe well below in-sample.
    OosDecay,
    /// Fewer than [`MIN_YEARS`] years in the backtest.
    ShortHistory,
    /// Every backtest ran on made-up test data.
    TestDataOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReportFlag {
    pub kind: ReportFlagKind,
    /// Badge text, a few words.
    pub label: String,
    /// One plain sentence.
    pub detail: String,
}

/// A strategy of an allocating blend, as written.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ReportSleeve {
    pub label: String,
    pub strategy: String,
    /// Share as written in its first ALLOCATE (0..1).
    pub weight: f64,
}

/// A curve thinned for the report: equity and benchmark start at 1.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ReportCurve {
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub benchmark: Vec<f64>,
    #[ts(type = "number | null")]
    pub split_t: Option<i64>,
}

/// A backtest (or the stitched walk-forward curve) against its benchmark.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ReportBacktest {
    pub run_id: String,
    pub source: RunSource,
    #[ts(type = "number")]
    pub at: i64,
    pub start_date: String,
    pub end_date: String,
    /// Calendar years from the first bar to the last.
    pub years: f64,
    pub benchmark_symbol: String,
    pub metrics: Metrics,
    pub benchmark_metrics: Metrics,
    pub is_metrics: Option<Metrics>,
    pub oos_metrics: Option<Metrics>,
    /// The run the in-sample / out-of-sample split comes from, when not this one.
    pub split_run_id: Option<String>,
    pub split_date: String,
    pub synthetic_option_prices: bool,
    pub synthetic_data: bool,
    pub curve: ReportCurve,
}

/// The latest crash test. **Synthetic scenarios, not market data.**
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ReportCrash {
    pub run_id: String,
    #[ts(type = "number")]
    pub at: i64,
    /// "Synthetic scenarios, not market data".
    pub label: String,
    pub seeds: u32,
    pub scenarios: Vec<BlendStressScenario>,
    pub worst_scenario: String,
    pub worst_title: String,
    /// Median max drawdown of the worst scenario.
    pub worst_dd: f64,
    pub blowups: u32,
    pub blowup_dd: f64,
    /// Titles of the scenarios with a blow-up.
    pub blowup_scenarios: Vec<String>,
    /// The per-scenario table was missing: only the worst scenario's numbers are known.
    pub table_missing: bool,
}

/// The forward paper track (open one, else the newest).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ReportForward {
    pub run_id: String,
    pub open: bool,
    pub start_date: String,
    pub first_date: String,
    pub last_date: String,
    /// Closes booked.
    pub days: u32,
    pub total_return: f64,
    /// SPY over the same closes.
    pub benchmark_return: f64,
    /// At least `MIN_DAYS` closes: metrics mean something.
    pub enough: bool,
    pub min_days: u32,
    pub metrics: Option<Metrics>,
    pub benchmark_metrics: Option<Metrics>,
    pub last_decision: String,
    pub end_reason: String,
    pub curve: ReportCurve,
}

/// `blend_report {id}`: one blend's evidence on one page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BlendReport {
    pub blend_id: String,
    pub blend_name: String,
    pub description: String,
    /// Among the saved blends (false: a deleted blend, a draft or a search candidate).
    pub saved: bool,
    /// "allocating" or "tree".
    pub kind: String,
    pub symbols: Vec<String>,
    pub sleeves: Vec<ReportSleeve>,
    #[ts(type = "number")]
    pub generated_at: i64,
    /// Backtest runs in the history (forward tracks, crash tests and walk-forwards left out).
    pub backtests: u32,
    pub backtest: Option<ReportBacktest>,
    pub walk_forward: Option<ReportBacktest>,
    pub crash: Option<ReportCrash>,
    pub forward: Option<ReportForward>,
    /// What each strategy (or symbol) added in the latest backtest (else the walk-forward).
    pub contributions: Vec<SleeveContribution>,
    pub contributions_from: String,
    pub flags: Vec<ReportFlag>,
    /// One line: the overall reading.
    pub headline: String,
    /// One plain sentence per section.
    pub verdict: Vec<String>,
}

/// What the report is built from (gathered by [`AppService::blend_report`]).
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub blend: Blend,
    pub saved: bool,
    /// This blend's backtest runs (no forward tracks, crash tests or walk-forwards), any order.
    pub backtests: Vec<RunSummary>,
    /// The full run of [`latest_backtest`] of `backtests`.
    pub latest: Option<BlendRun>,
    /// Best walk-forward run whose pick is this blend.
    pub walk_forward: Option<BlendRun>,
    /// Latest crash-test run and its table (when still stored).
    pub crash: Option<(RunSummary, Option<BlendStressReport>)>,
    /// The track shown and its curve (none before the first close).
    pub track: Option<(TrackSummary, Option<BlendRun>)>,
}

// ------------------------------------------------------------------------------ helpers

fn pct(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn fin(x: f64) -> f64 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

fn date(t: i64) -> String {
    clock::ny_date(t)
}

fn is_backtest(r: &RunSummary) -> bool {
    !matches!(r.source, RunSource::Paper | RunSource::Stress) && !r.blend_id.starts_with(WF_PREFIX)
}

fn years(start: Option<i64>, end: Option<i64>) -> f64 {
    match (start, end) {
        (Some(a), Some(b)) if b > a => (b - a) as f64 / (365.25 * 86_400.0),
        _ => 0.0,
    }
}

fn has_split(r: &RunSummary) -> bool {
    r.is_metrics.is_some() && r.oos_metrics.is_some()
}

/// The backtest the report shows: the newest on market data, else the newest of any.
pub fn latest_backtest(runs: &[RunSummary]) -> Option<&RunSummary> {
    let newest = |real: bool| {
        runs.iter()
            .filter(|r| is_backtest(r) && (!real || !r.synthetic_data))
            .max_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)))
    };
    newest(true).or_else(|| newest(false))
}

fn curve(r: &BlendRun) -> ReportCurve {
    let n = r.t.len().min(r.equity.len());
    let keep = thin_index(n, REPORT_POINTS);
    let pick = |v: &[f64]| -> Vec<f64> {
        keep.iter()
            .map(|&k| fin(v.get(k).copied().unwrap_or(1.0)))
            .collect()
    };
    ReportCurve {
        t: keep.iter().map(|&k| r.t[k]).collect(),
        equity: pick(&r.equity),
        benchmark: if r.benchmark.len() >= n {
            pick(&r.benchmark)
        } else {
            Vec::new()
        },
        split_t: r.split_t,
    }
}

fn backtest_section(r: &BlendRun) -> ReportBacktest {
    let (start, end) = (r.t.first().copied(), r.t.last().copied());
    ReportBacktest {
        run_id: r.id.clone(),
        source: r.source,
        at: r.at,
        start_date: start.map(date).unwrap_or_default(),
        end_date: end.map(date).unwrap_or_default(),
        years: years(start, end),
        benchmark_symbol: r.benchmark_symbol.clone(),
        metrics: r.metrics.clone(),
        benchmark_metrics: r.benchmark_metrics.clone(),
        is_metrics: r.is_metrics.clone(),
        oos_metrics: r.oos_metrics.clone(),
        split_run_id: None,
        split_date: r.split_t.map(date).unwrap_or_default(),
        synthetic_option_prices: r.synthetic_option_prices,
        synthetic_data: r.synthetic_data,
        curve: curve(r),
    }
}

fn leveraged_symbol(s: &str) -> bool {
    let up = s.trim().to_uppercase();
    bm_blend::caps::underlying(&up) != up || LEVERAGED_EXTRA.contains(&up.as_str())
}

/// Leveraged funds the blend trades (its symbols and each strategy's), and leveraged strategies.
fn leveraged(b: &Blend) -> Vec<String> {
    let mut syms: Vec<String> = b.symbols.clone();
    syms.extend(b.data_symbols().0);
    let mut out: Vec<String> = Vec::new();
    for s in syms {
        let s = s.trim().to_uppercase();
        if leveraged_symbol(&s) && !out.contains(&s) {
            out.push(s);
        }
    }
    for s in b.sleeves() {
        if s.strategy.contains("lever") && !out.contains(&s.strategy) {
            out.push(s.strategy.clone());
        }
    }
    out
}

/// Strategies of the blend whose catalog entry prices options with a model.
fn option_strategies(b: &Blend) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in b.sleeves() {
        let params: HashMap<String, f64> = s.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        if let Ok((info, _)) = bm_backtest::strategy(&s.strategy, &params) {
            if info.synthetic_options && !out.contains(&s.strategy) {
                out.push(s.strategy.clone());
            }
        }
    }
    out
}

fn crash_section(s: &RunSummary, table: Option<&BlendStressReport>) -> ReportCrash {
    match table {
        Some(t) => {
            let title = |id: &str| {
                t.scenarios
                    .iter()
                    .find(|x| x.id == id)
                    .map_or_else(|| id.to_string(), |x| x.title.clone())
            };
            ReportCrash {
                run_id: s.id.clone(),
                at: s.at,
                label: if t.label.is_empty() {
                    STRESS_LABEL.into()
                } else {
                    t.label.clone()
                },
                seeds: t.seeds,
                scenarios: t.scenarios.clone(),
                worst_title: title(&t.worst_scenario),
                worst_scenario: t.worst_scenario.clone(),
                worst_dd: fin(t.worst_dd),
                blowups: t.blowups,
                blowup_dd: t.blowup_dd,
                blowup_scenarios: t
                    .scenarios
                    .iter()
                    .filter(|x| x.blowups > 0)
                    .map(|x| x.title.clone())
                    .collect(),
                table_missing: false,
            }
        }
        None => {
            // Only the worst scenario's medians survive in the run: a median that deep means
            // at least one seed blew up.
            let dd = fin(s.metrics.max_drawdown);
            let blown = dd >= BLOWUP_DD;
            ReportCrash {
                run_id: s.id.clone(),
                at: s.at,
                label: STRESS_LABEL.into(),
                worst_dd: dd,
                worst_title: "the worst scenario".into(),
                blowups: u32::from(blown),
                blowup_dd: BLOWUP_DD,
                blowup_scenarios: if blown {
                    vec!["the worst scenario".into()]
                } else {
                    Vec::new()
                },
                table_missing: true,
                ..Default::default()
            }
        }
    }
}

fn forward_section(t: &TrackSummary, run: Option<&BlendRun>) -> ReportForward {
    let enough = t.days as usize >= MIN_DAYS;
    ReportForward {
        run_id: t.run_id.clone(),
        open: t.open,
        start_date: t.start_date.clone(),
        first_date: t.first_date.clone(),
        last_date: t.last_date.clone(),
        days: t.days,
        total_return: fin(t.total_return),
        benchmark_return: fin(t.benchmark_return),
        enough,
        min_days: MIN_DAYS as u32,
        metrics: run.filter(|_| enough).map(|r| r.metrics.clone()),
        benchmark_metrics: run.filter(|_| enough).map(|r| r.benchmark_metrics.clone()),
        last_decision: t.last_decision.clone(),
        end_reason: t.end_reason.clone(),
        curve: run.map(curve).unwrap_or_default(),
    }
}

fn oos_decay(is: &Metrics, oos: &Metrics) -> bool {
    let (i, o) = (is.sharpe, oos.sharpe);
    i.is_finite()
        && o.is_finite()
        && (i - o >= OOS_SHARPE_GAP || (i > 0.0 && o < i * OOS_SHARPE_SHARE))
}

// ------------------------------------------------------------------------------ build

/// The report from gathered evidence, by fixed rules.
pub fn build(e: &Evidence, at: i64) -> BlendReport {
    let b = &e.blend;
    let backtests: Vec<&RunSummary> = e.backtests.iter().filter(|r| is_backtest(r)).collect();
    let mut backtest = e.latest.as_ref().map(backtest_section);
    // No split in the latest run: take it from the newest run that has one (market data first).
    if let Some(bt) = backtest.as_mut() {
        if bt.is_metrics.is_none() || bt.oos_metrics.is_none() {
            let with = |real: bool| {
                backtests
                    .iter()
                    .filter(|r| has_split(r) && (!real || !r.synthetic_data))
                    .max_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)))
                    .copied()
            };
            if let Some(s) = with(true).or_else(|| with(false)) {
                bt.is_metrics = s.is_metrics.clone();
                bt.oos_metrics = s.oos_metrics.clone();
                bt.split_run_id = Some(s.id.clone());
                bt.split_date = s.split_t.map(date).unwrap_or_default();
            }
        }
    }
    let walk_forward = e.walk_forward.as_ref().map(backtest_section);
    let crash = e.crash.as_ref().map(|(s, t)| crash_section(s, t.as_ref()));
    let forward = e
        .track
        .as_ref()
        .map(|(t, r)| forward_section(t, r.as_ref()));
    let (contributions, contributions_from) = match (&e.latest, &e.walk_forward) {
        (Some(r), _) if !r.sleeves.is_empty() => (r.sleeves.clone(), r.id.clone()),
        (_, Some(w)) if !w.sleeves.is_empty() => (w.sleeves.clone(), w.id.clone()),
        _ => (Vec::new(), String::new()),
    };
    let bench = |bt: &ReportBacktest| {
        if bt.benchmark_symbol.is_empty() {
            "the benchmark".to_string()
        } else {
            bt.benchmark_symbol.clone()
        }
    };

    // Flags.
    let mut flags: Vec<ReportFlag> = Vec::new();
    let mut opt = option_strategies(b);
    let runs_say_options = e
        .latest
        .iter()
        .chain(e.walk_forward.iter())
        .any(|r| r.synthetic_option_prices)
        || backtests.iter().any(|r| r.synthetic_option_prices);
    if runs_say_options && opt.is_empty() {
        opt.push("its backtests".into());
    }
    if !opt.is_empty() {
        flags.push(ReportFlag {
            kind: ReportFlagKind::SyntheticOptions,
            label: "synthetic option prices".into(),
            detail: format!(
                "Option legs are priced with a model, not historical chains ({}): treat option results as estimates.",
                opt.join(", ")
            ),
        });
    }
    let lev = leveraged(b);
    if !lev.is_empty() {
        flags.push(ReportFlag {
            kind: ReportFlagKind::LeveragedFunds,
            label: "leveraged funds".into(),
            detail: format!(
                "Holds leveraged funds or strategies ({}): daily resets compound losses in crashes and chop.",
                lev.join(", ")
            ),
        });
    }
    if let Some(c) = crash.as_ref().filter(|c| c.blowups > 0) {
        flags.push(ReportFlag {
            kind: ReportFlagKind::CrashBlowup,
            label: "crash-test blow-up".into(),
            detail: format!(
                "{} of the synthetic crash-test seeds lost {} or more ({}).",
                c.blowups,
                pct(c.blowup_dd),
                c.blowup_scenarios.join(", ")
            ),
        });
    }
    if let Some(bt) = &backtest {
        if let (Some(is), Some(oos)) = (&bt.is_metrics, &bt.oos_metrics) {
            if oos_decay(is, oos) {
                flags.push(ReportFlag {
                    kind: ReportFlagKind::OosDecay,
                    label: "out-of-sample decay".into(),
                    detail: format!(
                        "Out-of-sample Sharpe {} vs {} in sample: the in-sample result is likely fitted to its window.",
                        num(oos.sharpe),
                        num(is.sharpe)
                    ),
                });
            }
        }
        if bt.years < MIN_YEARS {
            flags.push(ReportFlag {
                kind: ReportFlagKind::ShortHistory,
                label: format!("under {MIN_YEARS:.0} years"),
                detail: format!(
                    "Only {:.1} years of backtest data (under {MIN_YEARS:.0}): too short to span a full market cycle.",
                    bt.years
                ),
            });
        }
        if bt.synthetic_data {
            flags.push(ReportFlag {
                kind: ReportFlagKind::TestDataOnly,
                label: "test data only".into(),
                detail: "Every backtest ran on made-up test prices, not market history.".into(),
            });
        }
    }
    let has = |k: ReportFlagKind| flags.iter().any(|f| f.kind == k);

    // Verdict: one sentence per section.
    let mut verdict: Vec<String> = Vec::new();
    match &backtest {
        Some(bt) => {
            verdict.push(format!(
                "Backtest {} to {} ({:.1} years): CAGR {} vs {} for {}, Sharpe {} vs {}, max drawdown {} vs {}.",
                bt.start_date,
                bt.end_date,
                bt.years,
                pct(bt.metrics.cagr),
                pct(bt.benchmark_metrics.cagr),
                bench(bt),
                num(bt.metrics.sharpe),
                num(bt.benchmark_metrics.sharpe),
                pct(bt.metrics.max_drawdown),
                pct(bt.benchmark_metrics.max_drawdown),
            ));
            match (&bt.is_metrics, &bt.oos_metrics) {
                (Some(is), Some(oos)) => verdict.push(format!(
                    "Out of sample: Sharpe {} vs {} in sample, CAGR {} vs {}: {}.",
                    num(oos.sharpe),
                    num(is.sharpe),
                    pct(oos.cagr),
                    pct(is.cagr),
                    if has(ReportFlagKind::OosDecay) {
                        "it fell off after the window it was chosen on"
                    } else {
                        "it held up"
                    }
                )),
                _ => verdict.push("No out-of-sample split in its backtests.".into()),
            }
        }
        None => verdict.push("No backtest yet.".into()),
    }
    match &walk_forward {
        Some(w) => verdict.push(format!(
            "Walk-forward (out of sample throughout, {:.1} years): CAGR {} vs {} for {}, Sharpe {} vs {}.",
            w.years,
            pct(w.metrics.cagr),
            pct(w.benchmark_metrics.cagr),
            bench(w),
            num(w.metrics.sharpe),
            num(w.benchmark_metrics.sharpe)
        )),
        None => verdict.push("No walk-forward run picked this blend.".into()),
    }
    match &crash {
        None => verdict.push("No crash test yet.".into()),
        Some(c) if c.blowups > 0 => verdict.push(format!(
            "Crash test (synthetic): wiped out in {}.",
            lower_first(&c.blowup_scenarios.join(", "))
        )),
        Some(c) => verdict.push(format!(
            "Crash test (synthetic): no blow-ups; worst was {} with a median max drawdown of {}.",
            lower_first(&c.worst_title),
            pct(c.worst_dd)
        )),
    }
    match &forward {
        Some(f) if f.days == 0 => verdict.push(format!(
            "No forward record yet: tracking since {}, waiting for the first close.",
            f.start_date
        )),
        Some(f) if !f.enough => verdict.push(format!(
            "Forward paper track: {} close{} so far, too few to judge (return {} vs SPY {}).",
            f.days,
            if f.days == 1 { "" } else { "s" },
            pct(f.total_return),
            pct(f.benchmark_return)
        )),
        Some(f) => verdict.push(format!(
            "Forward paper track: {} closes from {} to {}, return {} vs SPY {} over the same days: {}.",
            f.days,
            f.first_date,
            f.last_date,
            pct(f.total_return),
            pct(f.benchmark_return),
            if f.total_return >= f.benchmark_return {
                "ahead"
            } else {
                "behind"
            }
        )),
        None => verdict.push("No forward record yet.".into()),
    }

    let forward_ok = forward
        .as_ref()
        .is_some_and(|f| f.enough && f.total_return >= f.benchmark_return);
    let headline = if has(ReportFlagKind::CrashBlowup) {
        "Fragile: it was wiped out in at least one synthetic crash scenario.".to_string()
    } else if backtest.is_none() && walk_forward.is_none() {
        "Untested: no backtest yet.".to_string()
    } else if has(ReportFlagKind::TestDataOnly) && walk_forward.is_none() {
        "Untested on market data: its backtests ran on made-up prices.".to_string()
    } else if has(ReportFlagKind::OosDecay) {
        "Doubtful: out of sample it fell well short of its in-sample results.".to_string()
    } else {
        let main = backtest.as_ref().or(walk_forward.as_ref());
        let beat = main.is_some_and(|m| m.metrics.sharpe > m.benchmark_metrics.sharpe);
        let name = main.map(bench).unwrap_or_default();
        match (beat, forward_ok) {
            (true, true) => format!(
                "Promising: beat {name} on risk-adjusted return in its backtest and is ahead on its forward paper track."
            ),
            (true, false) => format!(
                "Promising on backtest only: beat {name} on risk-adjusted return; not yet confirmed forward."
            ),
            (false, _) => format!(
                "Unconvincing: it did not beat {name} on risk-adjusted return in its backtest."
            ),
        }
    };

    BlendReport {
        blend_id: b.id.clone(),
        blend_name: b.name.clone(),
        description: b.description.clone(),
        saved: e.saved,
        kind: if b.is_allocator() {
            "allocating".into()
        } else {
            "tree".into()
        },
        symbols: b.symbols.clone(),
        sleeves: b
            .sleeves()
            .iter()
            .map(|s| ReportSleeve {
                label: s.label(),
                strategy: s.strategy.clone(),
                weight: fin(s.weight),
            })
            .collect(),
        generated_at: at,
        backtests: backtests.len() as u32,
        backtest,
        walk_forward,
        crash,
        forward,
        contributions,
        contributions_from,
        flags,
        headline,
        verdict,
    }
}

/// "Sideways chop" -> "sideways chop", but keep a leading number or acronym ("2008-like").
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), c.clone().next()) {
        (Some(f), Some(n)) if f.is_uppercase() && !n.is_uppercase() => {
            f.to_lowercase().chain(c).collect()
        }
        _ => s.to_string(),
    }
}

// ------------------------------------------------------------------------------ markdown

fn metrics_table(out: &mut String, cols: &[(&str, Option<&Metrics>)]) {
    out.push_str("| Metric |");
    for (h, _) in cols {
        out.push_str(&format!(" {h} |"));
    }
    out.push_str("\n|---|");
    for _ in cols {
        out.push_str("---:|");
    }
    out.push('\n');
    type Row = (&'static str, fn(&Metrics) -> String);
    let rows: [Row; 6] = [
        ("Total return", |m| pct(m.total_return)),
        ("CAGR", |m| pct(m.cagr)),
        ("Volatility", |m| pct(m.vol)),
        ("Sharpe", |m| num(m.sharpe)),
        ("Max drawdown", |m| pct(m.max_drawdown)),
        ("Calmar", |m| num(m.calmar)),
    ];
    for (label, f) in rows {
        out.push_str(&format!("| {label} |"));
        for (_, m) in cols {
            out.push_str(&format!(" {} |", m.map_or_else(|| "n/a".into(), f)));
        }
        out.push('\n');
    }
}

fn cell(s: &str) -> String {
    s.replace('|', "/").replace('\n', " ")
}

/// The report as Markdown, for the user to copy or save.
pub fn markdown(r: &BlendReport) -> String {
    let mut o = String::new();
    o.push_str(&format!("# Blend report: {}\n\n", cell(&r.blend_name)));
    o.push_str(&format!(
        "_Generated {} · paper trading only · past results, real or simulated, do not predict future ones._\n\n",
        date(r.generated_at)
    ));

    o.push_str("## Blend\n\n");
    if !r.description.trim().is_empty() {
        o.push_str(&format!("{}\n\n", r.description.trim()));
    }
    o.push_str(&format!(
        "- Id: `{}`{}\n- Kind: {}\n",
        r.blend_id,
        if r.saved { "" } else { " (not saved)" },
        r.kind
    ));
    if !r.symbols.is_empty() {
        o.push_str(&format!("- Symbols: {}\n", r.symbols.join(", ")));
    }
    o.push_str(&format!(
        "- Backtest runs in the history: {}\n",
        r.backtests
    ));
    if !r.sleeves.is_empty() {
        o.push_str("\n| Strategy | Share |\n|---|---:|\n");
        for s in &r.sleeves {
            o.push_str(&format!("| {} | {} |\n", cell(&s.label), pct(s.weight)));
        }
    }

    o.push_str("\n## Verdict\n\n");
    o.push_str(&format!("**{}**\n\n", r.headline));
    for v in &r.verdict {
        o.push_str(&format!("- {v}\n"));
    }

    o.push_str("\n## Flags\n\n");
    if r.flags.is_empty() {
        o.push_str("None.\n");
    }
    for f in &r.flags {
        o.push_str(&format!("- **{}**: {}\n", f.label, f.detail));
    }

    o.push_str("\n## Backtest\n\n");
    match &r.backtest {
        None => o.push_str("No backtest yet.\n"),
        Some(bt) => {
            o.push_str(&format!(
                "Run `{}` ({:?}), {} to {} ({:.1} years){}{}.\n\n",
                bt.run_id,
                bt.source,
                bt.start_date,
                bt.end_date,
                bt.years,
                if bt.synthetic_data {
                    ", made-up test data"
                } else {
                    ""
                },
                if bt.synthetic_option_prices {
                    ", model option prices"
                } else {
                    ""
                }
            ));
            let bench = if bt.benchmark_symbol.is_empty() {
                "Benchmark".to_string()
            } else {
                bt.benchmark_symbol.clone()
            };
            metrics_table(
                &mut o,
                &[
                    ("Blend", Some(&bt.metrics)),
                    (&bench, Some(&bt.benchmark_metrics)),
                ],
            );
            if bt.is_metrics.is_some() || bt.oos_metrics.is_some() {
                o.push_str(&format!(
                    "\nIn-sample vs out-of-sample{}{}:\n\n",
                    if bt.split_date.is_empty() {
                        String::new()
                    } else {
                        format!(", split at {}", bt.split_date)
                    },
                    bt.split_run_id
                        .as_ref()
                        .map(|id| format!(" (from run `{id}`)"))
                        .unwrap_or_default()
                ));
                metrics_table(
                    &mut o,
                    &[
                        ("In-sample", bt.is_metrics.as_ref()),
                        ("Out-of-sample", bt.oos_metrics.as_ref()),
                    ],
                );
            }
        }
    }

    o.push_str("\n## Walk-forward\n\n");
    match &r.walk_forward {
        None => o.push_str("No walk-forward run picked this blend.\n"),
        Some(w) => {
            o.push_str(&format!(
                "Best run `{}`, {} to {} ({:.1} years), out of sample throughout.\n\n",
                w.run_id, w.start_date, w.end_date, w.years
            ));
            let bench = if w.benchmark_symbol.is_empty() {
                "Benchmark".to_string()
            } else {
                w.benchmark_symbol.clone()
            };
            metrics_table(
                &mut o,
                &[
                    ("Walk-forward", Some(&w.metrics)),
                    (&bench, Some(&w.benchmark_metrics)),
                ],
            );
        }
    }

    o.push_str(&format!("\n## Crash test ({STRESS_LABEL})\n\n"));
    match &r.crash {
        None => o.push_str("No crash test yet.\n"),
        Some(c) => {
            o.push_str(&format!(
                "{}: generated prices with crashes of a known shape, not history. Run `{}`, {} seed{} per scenario; a seed losing {} or more is a blow-up.\n\n",
                c.label,
                c.run_id,
                c.seeds,
                if c.seeds == 1 { "" } else { "s" },
                pct(c.blowup_dd)
            ));
            if c.table_missing {
                o.push_str(&format!(
                    "Table not stored; worst scenario's median max drawdown {}.\n",
                    pct(c.worst_dd)
                ));
            } else {
                o.push_str("| Scenario | Return | Median max DD | Worst seed DD | Blow-ups | SPY return | SPY max DD |\n|---|---:|---:|---:|---:|---:|---:|\n");
                for s in &c.scenarios {
                    o.push_str(&format!(
                        "| {} | {} | {} | {} | {} of {} | {} | {} |\n",
                        cell(&s.title),
                        pct(s.median_return),
                        pct(s.median_dd),
                        pct(s.worst_dd),
                        s.blowups,
                        s.seeds,
                        pct(s.spy_return),
                        pct(s.spy_dd)
                    ));
                }
            }
        }
    }

    o.push_str("\n## Forward paper track\n\n");
    match &r.forward {
        None => o.push_str("No forward record yet.\n"),
        Some(f) => {
            o.push_str(&format!(
                "{} since {}: {} close{} booked{}.\n",
                if f.open { "Recording" } else { "Ended" },
                f.start_date,
                f.days,
                if f.days == 1 { "" } else { "s" },
                if f.days > 0 {
                    format!(" ({} to {})", f.first_date, f.last_date)
                } else {
                    String::new()
                }
            ));
            if f.days > 0 {
                o.push_str(&format!(
                    "\n- Return: {}\n- SPY over the same closes: {}\n- Last decision: {}\n",
                    pct(f.total_return),
                    pct(f.benchmark_return),
                    if f.last_decision.is_empty() {
                        "n/a"
                    } else {
                        &f.last_decision
                    }
                ));
            }
            if !f.enough {
                o.push_str(&format!("\nMetrics show after {} closes.\n", f.min_days));
            } else if let (Some(m), Some(bm)) = (&f.metrics, &f.benchmark_metrics) {
                o.push('\n');
                metrics_table(&mut o, &[("Forward", Some(m)), ("SPY", Some(bm))]);
            }
            if !f.open && !f.end_reason.is_empty() {
                o.push_str(&format!("\nEnded: {}\n", f.end_reason));
            }
        }
    }

    o.push_str("\n## Per-sleeve contribution\n\n");
    if r.contributions.is_empty() {
        o.push_str("No contribution data.\n");
    } else {
        o.push_str(&format!(
            "Profit each part added, as a share of starting capital (run `{}`).\n\n| Part | Avg share | Added | Alone CAGR | Alone Sharpe |\n|---|---:|---:|---:|---:|\n",
            r.contributions_from
        ));
        for s in &r.contributions {
            o.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                cell(&s.label),
                if s.weight > 0.0 {
                    pct(s.weight)
                } else {
                    "n/a".into()
                },
                pct(s.contribution),
                s.alone
                    .as_ref()
                    .map_or_else(|| "n/a".into(), |m| pct(m.cagr)),
                s.alone
                    .as_ref()
                    .map_or_else(|| "n/a".into(), |m| num(m.sharpe)),
            ));
        }
    }
    o
}

// ------------------------------------------------------------------------------ app

/// The blend a report is about: the saved one, else as its newest run or track stored it.
fn find_blend(
    home: &std::path::Path,
    id: &str,
    saved: &[Blend],
    runs: &[RunSummary],
) -> Result<(Blend, bool), String> {
    if let Some(b) = saved.iter().find(|b| b.id == id) {
        return Ok((b.clone(), true));
    }
    let from_json = |json: &str, name: &str| -> Option<Blend> {
        let mut b: Blend = serde_json::from_str(json).ok()?;
        b.id = id.to_string();
        if !name.trim().is_empty() {
            b.name = name.to_string();
        }
        Some(b)
    };
    for s in runs {
        if let Ok(r) = blend_history::get(home, &s.id) {
            if let Some(b) = from_json(&r.blend_json, &r.blend_name) {
                return Ok((b, false));
            }
        }
    }
    let lines = blend_track::read_lines(home, id);
    if let Some(l) = lines.iter().rev().find(|l| l.kind == TrackLineKind::Start) {
        if let Some(b) = from_json(&l.blend_json, &l.blend_name) {
            return Ok((b, false));
        }
    }
    Err(format!("no blend `{id}`"))
}

/// Every walk-forward run in `runs` (all of the history, newest first) with the content hash
/// of the blend it picked last. Read once and shared when many blends are reported at once.
pub fn wf_pool(home: &std::path::Path, runs: &[RunSummary]) -> Vec<(String, BlendRun)> {
    runs.iter()
        .filter(|r| r.blend_id.starts_with(WF_PREFIX) && r.source != RunSource::Stress)
        .filter_map(|r| blend_history::get(home, &r.id).ok())
        .filter_map(|r| {
            let b = serde_json::from_str::<Blend>(&r.blend_json).ok()?;
            Some((blend_track::content_hash(&b), r))
        })
        .collect()
}

impl AppService {
    /// What `blend_report` reads: history, crash tables and the track. Read-only.
    pub fn blend_evidence(&self, id: &str) -> Result<Evidence, String> {
        let id = id.trim();
        if id.is_empty() {
            return Err("argument `id`: a blend id is needed".into());
        }
        let own = blend_history::list(&self.home, Some(id), &[]).runs;
        self.evidence_from(id, &self.blends(), own, None)
    }

    /// [`Self::blend_evidence`] from what the caller already read: the saved blends, this
    /// blend's history runs (newest first) and, optionally, [`wf_pool`] of the whole history.
    pub fn evidence_from(
        &self,
        id: &str,
        saved: &[Blend],
        own: Vec<RunSummary>,
        pool: Option<&[(String, BlendRun)]>,
    ) -> Result<Evidence, String> {
        let home = &self.home;
        let (blend, saved) = find_blend(home, id, saved, &own)?;
        let backtests: Vec<RunSummary> = own.iter().filter(|r| is_backtest(r)).cloned().collect();
        let latest = latest_backtest(&backtests).and_then(|s| blend_history::get(home, &s.id).ok());

        // Walk-forward: the blend's own runs when it is a walk-forward entry, else every
        // walk-forward whose latest pick has this blend's symbols and tree.
        let wf_runs: Vec<BlendRun> = if id.starts_with(WF_PREFIX) {
            own.iter()
                .filter(|r| r.source != RunSource::Stress)
                .filter_map(|r| blend_history::get(home, &r.id).ok())
                .collect()
        } else {
            let key = blend_track::content_hash(&blend);
            let read;
            let pool = match pool {
                Some(p) => p,
                None => {
                    read = wf_pool(home, &blend_history::list(home, None, &[]).runs);
                    &read
                }
            };
            pool.iter()
                .filter(|(k, _)| *k == key)
                .map(|(_, r)| r.clone())
                .collect()
        };
        let walk_forward = wf_runs
            .into_iter()
            .filter(|r| r.metrics.sharpe.is_finite())
            .max_by(|a, b| a.metrics.sharpe.total_cmp(&b.metrics.sharpe));

        let crash = own
            .iter()
            .filter(|r| r.source == RunSource::Stress)
            .max_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)))
            .map(|s| (s.clone(), self.blend_stress_report(&s.id).ok()));

        let ledger = blend_track::ledger(home, id);
        let track = ledger
            .tracks
            .iter()
            .find(|t| t.open)
            .or_else(|| ledger.tracks.first())
            .cloned()
            .map(|t| {
                let run = (t.days > 0)
                    .then(|| blend_track::run_by_id(home, &t.run_id))
                    .flatten();
                (t, run)
            });

        Ok(Evidence {
            blend,
            saved,
            backtests,
            latest,
            walk_forward,
            crash,
            track,
        })
    }

    /// `blend_report {id}`: the blend's evidence on one page.
    pub fn blend_report(&self, id: &str) -> Result<BlendReport, String> {
        Ok(build(&self.blend_evidence(id)?, now()))
    }

    /// `blend_report_markdown {id}`: the same report as Markdown text.
    pub fn blend_report_markdown(&self, id: &str) -> Result<String, String> {
        Ok(markdown(&self.blend_report(id)?))
    }
}

#[cfg(test)]
#[path = "blend_report_tests.rs"]
mod tests;
