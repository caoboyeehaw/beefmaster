//! `bm-lab generate`: screen every generated rule (`gen_0001`..., built by
//! `crates/bm-backtest/src/strategies/generated.rs`) on the **SYNTHETIC** crash scenarios of
//! `bm-lab stress`, not on market data.
//!
//! * Every rule runs on the six scenarios of `stress.md` (seeds from 1) and the six perturbed
//!   shapes of `unseen.md` (seeds from 1001): first on `--screen-seeds` seeds each (3), then
//!   the finalists (the in-sample top `--finalists` and the out-of-sample top `--finalists`)
//!   again on `--seeds` seeds each (10).
//! * Each synthetic path's trading window is cut in half: the first half is in-sample (the
//!   ranking), the second out-of-sample (what is reported). The rules have no fitted
//!   parameters; the halves separate choosing a rule from judging it.
//! * A blow-up is a drawdown of at least 75% over a path's whole trading window.
//! * Multiple testing: the deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each
//!   rule's pooled out-of-sample daily excess returns, against the Sharpe the best of N
//!   skill-less rules would show by luck, N = the number of rules generated.
//!
//! Writes `generated.csv` (one row per rule), `generated.md` and `survivors.csv` (rules with no
//! blow-up on the full seeds and an out-of-sample Sharpe above zero and above buy-and-hold SPY
//! on the same paths, at most 50) to `docs/lab/generated/`.
//!
//! `--real` runs the same rules on real daily bars (the lab's usual Yahoo path with its cache,
//! as `zoo --daily` loads them): one path from `--from`, cut into calendar-year walk-forward
//! folds, the first half of the folds in-sample. Where the bars cannot be loaded it stops with
//! a message and writes nothing; it never tries another host.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::{rf_series, stats, Stats};
use bm_backtest::{BacktestRequest, StrategyCategory};
use bm_core::Bar;

use crate::cli::write;
use crate::stress::{generate, pct, Scenario, BLOWUP_DD};
use crate::stress_unseen::UNSEEN_SEED;
use crate::target::norm_cdf;
use crate::zoo::expected_max_sharpe;

/// DSR at or above this passes the multiple-testing test (as in the zoo).
pub(crate) const DSR_PASS: f64 = 0.95;
const MAX_SURVIVORS: usize = 50;
const TOP: usize = 25;
pub(crate) const SYN: &str = "SYNTHETIC scenarios";
const REAL: &str = "REAL market data";

// ------------------------------------------------------------------ specs

/// One generated rule, as the lab sees it: its id, label and the five blocks of the label,
/// plus its check cadence (the label's sixth segment from round 17; "daily check" without).
#[derive(Debug, Clone)]
pub struct Spec {
    pub id: String,
    pub label: String,
    /// entry, filter, sizing, exit, vehicle.
    pub blocks: [String; 5],
    pub cadence: String,
    pub symbols: Vec<String>,
    pub options: bool,
}

pub const BLOCKS: [&str; 5] = ["entry", "filter", "sizing", "exit", "vehicle"];
/// The cadence of a rule whose label has five segments.
pub const DAILY: &str = "daily check";

impl Spec {
    pub fn levered(&self) -> bool {
        let v = &self.blocks[4];
        v.contains("2x") || v.contains("3x") || v.contains("ITM call")
    }
}

/// Every generated rule, in id order (`gen_0001` until the first id that does not resolve).
pub fn specs() -> Vec<Spec> {
    let none = HashMap::new();
    (1..)
        .map_while(|k| {
            let id = format!("gen_{k:04}");
            let (info, _) = bm_backtest::strategy(&id, &none).ok()?;
            let mut p: Vec<String> = info.name.split(" | ").map(str::to_string).collect();
            let cadence = if p.len() == 6 {
                p.pop()?
            } else {
                DAILY.to_string()
            };
            let blocks: [String; 5] = p.try_into().ok()?;
            Some(Spec {
                id,
                label: info.name.clone(),
                blocks,
                cadence,
                symbols: info
                    .required_symbols
                    .iter()
                    .chain(&info.optional_symbols)
                    .cloned()
                    .collect(),
                options: info.category == StrategyCategory::Options,
            })
        })
        .collect()
}

// ------------------------------------------------------------------ paths

/// One price history a rule runs on: a synthetic world or the real bars.
pub struct PathData<'a> {
    pub scenario: String,
    pub t: &'a [i64],
    pub bars: &'a HashMap<String, Vec<Bar>>,
    /// First trading bar.
    pub start: usize,
    /// First out-of-sample bar.
    pub split: usize,
}

/// One rule on one path.
#[derive(Debug, Clone, Copy, Default)]
pub struct PathStats {
    pub is: Stats,
    pub oos: Stats,
    /// Max drawdown over the whole trading window.
    pub dd: f64,
    pub exposure: f64,
}

/// Running power sums of daily excess returns (for the pooled Sharpe, skew and kurtosis).
#[derive(Debug, Clone, Copy, Default)]
pub struct Moments {
    n: f64,
    s: [f64; 4],
}

impl Moments {
    fn push(&mut self, x: f64) {
        self.n += 1.0;
        let mut p = 1.0;
        for s in &mut self.s {
            p *= x;
            *s += p;
        }
    }
    pub(crate) fn add(&mut self, o: &Moments) {
        self.n += o.n;
        for k in 0..4 {
            self.s[k] += o.s[k];
        }
    }
    /// (per-day Sharpe, sample sd, skew, kurtosis, days), as `target::moments` computes them.
    fn parts(&self) -> Option<(f64, f64, f64, f64, f64)> {
        let n = self.n;
        if n < 3.0 {
            return None;
        }
        let m = self.s[0] / n;
        let e2 = self.s[1] / n;
        let e3 = self.s[2] / n;
        let e4 = self.s[3] / n;
        let var = (e2 - m * m).max(0.0);
        let sd = var.sqrt();
        if sd < 1e-12 {
            return None;
        }
        let c3 = e3 - 3.0 * m * e2 + 2.0 * m.powi(3);
        let c4 = e4 - 4.0 * m * e3 + 6.0 * m * m * e2 - 3.0 * m.powi(4);
        let sd_s = sd * (n / (n - 1.0)).sqrt();
        Some((m / sd_s, sd_s, c3 / sd.powi(3), c4 / var.powi(2), n))
    }
    /// Per-day Sharpe; 0 for a flat (cash-like) series.
    pub fn sharpe(&self) -> f64 {
        self.parts().map_or(0.0, |p| p.0)
    }
    /// Deflated Sharpe ratio against the best of `trials` with per-day Sharpe variance `var`.
    pub fn dsr(&self, var: f64, trials: usize) -> Option<f64> {
        let (sr, _, skew, kurt, n) = self.parts()?;
        let sr0 = expected_max_sharpe(var, trials);
        let den = (1.0 - skew * sr + (kurt - 1.0) / 4.0 * sr * sr)
            .max(1e-12)
            .sqrt();
        Some(norm_cdf((sr - sr0) * (n - 1.0).sqrt() / den))
    }
}

/// Daily returns and cash yields of `eq` over bars `a..=b`, skipping bars without equity.
fn window(eq: &[f64], rf: &[f64], a: usize, b: usize) -> (Vec<f64>, Vec<f64>) {
    let (mut r, mut f) = (Vec::new(), Vec::new());
    for i in a + 1..=b.min(eq.len() - 1) {
        if eq[i].is_finite() && eq[i - 1].is_finite() && eq[i - 1] > 0.0 {
            r.push(eq[i] / eq[i - 1] - 1.0);
            f.push(rf[i - 1]);
        }
    }
    (r, f)
}

fn days(t: &[i64], a: usize, b: usize) -> f64 {
    (t[b.min(t.len() - 1)] - t[a]) as f64 / 86_400.0
}

/// Run `strategy` (a generated id or `buy_hold`) with `symbols` on one path.
pub fn run_path(
    p: &PathData,
    strategy: &str,
    symbols: &[String],
    rf: &[f64],
) -> Result<(PathStats, Moments), String> {
    let req = BacktestRequest {
        strategy: strategy.to_string(),
        symbols: symbols.to_vec(),
        start: Some(p.t[p.start]),
        ..BacktestRequest::default()
    };
    let res = bm_backtest::run(&req, p.bars).map_err(|e| e.to_string())?;
    let index: HashMap<i64, usize> = p.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let mut eq = vec![f64::NAN; p.t.len()];
    for (t, e) in res.t.iter().zip(&res.equity) {
        if let Some(&i) = index.get(t) {
            eq[i] = *e;
        }
    }
    Ok(score(p, &eq, rf, res.metrics.exposure))
}

/// In-sample and out-of-sample stats of an equity curve already on the path's calendar (NaN
/// where it has no bar), and the moments of its out-of-sample daily excess returns.
pub fn score(p: &PathData, eq: &[f64], rf: &[f64], exposure: f64) -> (PathStats, Moments) {
    let last = p.t.len() - 1;
    let (ri, fi) = window(eq, rf, p.start, p.split);
    let (ro, fo) = window(eq, rf, p.split, last);
    let mut peak = f64::MIN;
    let mut dd: f64 = 0.0;
    for x in eq[p.start..].iter().filter(|x| x.is_finite()) {
        peak = peak.max(*x);
        dd = dd.max(1.0 - x / peak);
    }
    let mut mo = Moments::default();
    for (r, f) in ro.iter().zip(&fo) {
        mo.push(r - f / 252.0);
    }
    (
        PathStats {
            is: stats(&ri, &fi, days(p.t, p.start, p.split)),
            oos: stats(&ro, &fo, days(p.t, p.split, last)),
            dd,
            exposure,
        },
        mo,
    )
}

/// A synthetic path: the world's trading window cut in half.
pub(crate) fn synthetic_path<'a>(
    sc: &Scenario,
    w: &'a crate::stress::World,
    seed: u64,
) -> PathData<'a> {
    PathData {
        scenario: format!("{}#{seed}", sc.id),
        t: &w.t,
        bars: &w.bars,
        start: w.start,
        split: w.start + (w.t.len() - w.start) / 2,
    }
}

// ------------------------------------------------------------------ aggregation

/// Everything one rule did on a set of paths.
#[derive(Debug, Clone, Default)]
pub struct Agg {
    pub paths: Vec<(String, PathStats)>,
    pub errors: usize,
    pub first_error: Option<String>,
    pub oos_moments: Moments,
}

fn mean(v: impl Iterator<Item = f64>) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for x in v {
        s += x;
        n += 1.0;
    }
    if n > 0.0 {
        s / n
    } else {
        f64::NAN
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    crate::stress::median(&mut v)
}

impl Agg {
    pub(crate) fn push(&mut self, path: &str, r: Result<(PathStats, Moments), String>) {
        match r {
            Ok((s, m)) => {
                self.paths.push((path.to_string(), s));
                self.oos_moments.add(&m);
            }
            Err(e) => {
                self.errors += 1;
                self.first_error.get_or_insert(e);
            }
        }
    }
    pub fn ran(&self) -> bool {
        !self.paths.is_empty()
    }
    pub fn is_sharpe(&self) -> f64 {
        mean(self.paths.iter().map(|p| p.1.is.sharpe))
    }
    pub fn oos_sharpe(&self) -> f64 {
        mean(self.paths.iter().map(|p| p.1.oos.sharpe))
    }
    pub fn is_cagr(&self) -> f64 {
        median(self.paths.iter().map(|p| p.1.is.cagr).collect())
    }
    pub fn oos_cagr(&self) -> f64 {
        median(self.paths.iter().map(|p| p.1.oos.cagr).collect())
    }
    pub fn oos_worst_dd(&self) -> f64 {
        self.paths
            .iter()
            .map(|p| p.1.oos.max_dd)
            .fold(0.0, f64::max)
    }
    pub fn worst_dd(&self) -> f64 {
        self.paths.iter().map(|p| p.1.dd).fold(0.0, f64::max)
    }
    pub fn blowups(&self) -> usize {
        self.paths.iter().filter(|p| p.1.dd >= BLOWUP_DD).count()
    }
    pub fn exposure(&self) -> f64 {
        mean(self.paths.iter().map(|p| p.1.exposure))
    }
    /// Worst drawdown on the paths of one scenario (path names are `scenario#seed`).
    pub fn scenario_dd(&self, sc: &str) -> Option<f64> {
        self.paths
            .iter()
            .filter(|p| p.0.split('#').next() == Some(sc))
            .map(|p| p.1.dd)
            .reduce(f64::max)
    }
}

/// Run every rule (and the buy-and-hold references) on every path of `worlds`, in parallel.
fn run_all(
    specs: &[Spec],
    only: &[usize],
    refs: &[(String, Vec<String>)],
    path: &PathData,
    rf: &[f64],
    threads: usize,
) -> (Vec<(usize, Run)>, Vec<RefRun>) {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(only.len()));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(&i) = only.get(k) else { break };
                let r = run_path(path, &specs[i].id, &[], rf);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    let r = refs
        .iter()
        .map(|(name, syms)| (name.clone(), run_path(path, "buy_hold", syms, rf)))
        .collect();
    (v, r)
}

pub(crate) type Run = Result<(PathStats, Moments), String>;
type RefRun = (String, Run);

/// The scenario sets: (scenario, first seed). The originals start at seed 1, the unseen
/// shapes at `UNSEEN_SEED`.
pub(crate) fn scenario_sets(filter: &Option<Vec<String>>) -> Vec<(Scenario, u64)> {
    let mut v: Vec<(Scenario, u64)> = crate::stress::scenarios()
        .into_iter()
        .map(|s| (s, 1))
        .chain(
            crate::stress_unseen::scenarios()
                .into_iter()
                .map(|s| (s, UNSEEN_SEED)),
        )
        .collect();
    if let Some(f) = filter {
        v.retain(|(s, _)| f.iter().any(|x| x == s.id));
    }
    v
}

/// Rules run on `seeds` seeds of every scenario: per-rule and per-reference aggregates.
fn screen(
    specs: &[Spec],
    only: &[usize],
    sets: &[(Scenario, u64)],
    seeds: u64,
    threads: usize,
    tag: &str,
) -> (Vec<Agg>, HashMap<String, Agg>) {
    let mut need: BTreeSet<String> = BTreeSet::new();
    for i in only {
        need.extend(specs[*i].symbols.iter().cloned());
    }
    need.extend(["SPY".to_string(), "QQQ".to_string()]);
    let need: Vec<String> = need.into_iter().collect();
    let refs = reference_rows();
    let mut aggs = vec![Agg::default(); specs.len()];
    let mut ref_aggs: HashMap<String, Agg> = HashMap::new();
    for (sc, first) in sets {
        for k in 0..seeds {
            let seed = first + k;
            let w = generate(sc, seed, &need);
            let p = synthetic_path(sc, &w, seed);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let (runs, rr) = run_all(specs, only, &refs, &p, &rf, threads);
            for (i, r) in runs {
                aggs[i].push(&p.scenario, r);
            }
            for (name, r) in rr {
                ref_aggs.entry(name).or_default().push(&p.scenario, r);
            }
            eprintln!("generate {tag}: {} seed {seed} done", sc.id);
        }
    }
    (aggs, ref_aggs)
}

fn reference_rows() -> Vec<(String, Vec<String>)> {
    ["SPY", "QQQ"]
        .iter()
        .map(|s| (format!("hold {s}"), vec![s.to_string()]))
        .collect()
}

// ------------------------------------------------------------------ the study

/// Everything the reports need.
pub struct Study {
    pub source: &'static str,
    pub specs: Vec<Spec>,
    /// The rules this run was asked for (all of them unless `--only`): the CSV rows.
    pub selected: Vec<usize>,
    /// Screening aggregates, one per rule.
    pub screen: Vec<Agg>,
    /// Full-seed aggregates of the finalists (empty elsewhere).
    pub full: Vec<Option<Agg>>,
    pub ref_screen: HashMap<String, Agg>,
    pub ref_full: HashMap<String, Agg>,
    pub scenarios: Vec<String>,
    pub screen_seeds: u64,
    pub full_seeds: u64,
    /// Rules in the trial count of the DSR (every generated rule).
    pub trials: usize,
    /// Variance of the per-day out-of-sample Sharpe across the rules that ran.
    pub sr_var: f64,
    pub is_rank: Vec<Option<usize>>,
    pub oos_rank: Vec<Option<usize>>,
    pub dsr: Vec<Option<f64>>,
    pub full_dsr: Vec<Option<f64>>,
    pub note: String,
}

fn ranks(aggs: &[Agg], key: impl Fn(&Agg) -> f64) -> Vec<Option<usize>> {
    let mut idx: Vec<usize> = (0..aggs.len()).filter(|i| aggs[*i].ran()).collect();
    idx.sort_by(|a, b| key(&aggs[*b]).total_cmp(&key(&aggs[*a])).then(a.cmp(b)));
    let mut r = vec![None; aggs.len()];
    for (k, i) in idx.into_iter().enumerate() {
        r[i] = Some(k + 1);
    }
    r
}

fn sr_variance(aggs: &[Agg]) -> f64 {
    let srs: Vec<f64> = aggs
        .iter()
        .filter(|a| a.ran())
        .map(|a| a.oos_moments.sharpe())
        .collect();
    if srs.len() < 2 {
        return 0.0;
    }
    let n = srs.len() as f64;
    let m = srs.iter().sum::<f64>() / n;
    srs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)
}

impl Study {
    fn finish(mut self) -> Self {
        self.trials = self.specs.len();
        self.sr_var = sr_variance(&self.screen);
        self.is_rank = ranks(&self.screen, Agg::is_sharpe);
        self.oos_rank = ranks(&self.screen, Agg::oos_sharpe);
        self.dsr = self
            .screen
            .iter()
            .map(|a| a.oos_moments.dsr(self.sr_var, self.trials))
            .collect();
        self.full_dsr = self
            .full
            .iter()
            .map(|a| {
                a.as_ref()
                    .and_then(|a| a.oos_moments.dsr(self.sr_var, self.trials))
            })
            .collect();
        self
    }

    fn spy(&self, full: bool) -> Option<&Agg> {
        if full {
            self.ref_full.get("hold SPY")
        } else {
            self.ref_screen.get("hold SPY")
        }
    }

    /// Out-of-sample Sharpe above zero and above buy-and-hold SPY on the same paths.
    fn beats_spy(&self, a: &Agg, full: bool) -> bool {
        let spy = self.spy(full).map_or(0.0, Agg::oos_sharpe);
        a.ran() && a.oos_sharpe() > 0.0 && a.oos_sharpe() > spy
    }

    /// Screening survival: no blow-up, beats SPY out of sample.
    fn survives_screen(&self, i: usize) -> bool {
        let a = &self.screen[i];
        a.ran() && a.blowups() == 0 && self.beats_spy(a, false)
    }

    /// The survivors list: finalists with no blow-up on the full seeds that beat SPY out of
    /// sample there, best out-of-sample Sharpe first, at most `MAX_SURVIVORS`.
    pub fn survivors(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.specs.len())
            .filter(|i| {
                self.full[*i]
                    .as_ref()
                    .is_some_and(|a| a.blowups() == 0 && self.beats_spy(a, true))
            })
            .collect();
        v.sort_by(|a, b| {
            let s = |i: usize| self.full[i].as_ref().map_or(f64::MIN, Agg::oos_sharpe);
            s(*b).total_cmp(&s(*a)).then(a.cmp(b))
        });
        v.truncate(MAX_SURVIVORS);
        v
    }

    /// Finalists by full-seed out-of-sample Sharpe.
    pub fn final_order(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.specs.len())
            .filter(|i| self.full[*i].as_ref().is_some_and(Agg::ran))
            .collect();
        let s = |i: usize| self.full[i].as_ref().map_or(f64::MIN, Agg::oos_sharpe);
        v.sort_by(|a, b| s(*b).total_cmp(&s(*a)).then(a.cmp(b)));
        v
    }
}

/// The finalists: the in-sample top `n` and the out-of-sample top `n` of the screen.
fn finalists(is_rank: &[Option<usize>], oos_rank: &[Option<usize>], n: usize) -> Vec<usize> {
    (0..is_rank.len())
        .filter(|i| is_rank[*i].is_some_and(|r| r <= n) || oos_rank[*i].is_some_and(|r| r <= n))
        .collect()
}

// ------------------------------------------------------------------ outputs

pub(crate) fn f4(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.4}")
    } else {
        String::new()
    }
}

fn opt(x: Option<f64>) -> String {
    x.map_or(String::new(), f4)
}

fn csv_header(source: &str, scenarios: &[String]) -> String {
    let mut h = format!(
        "# {source}: generated rules (bm-lab generate). {} Columns: in-sample (is_) is the first half of each path's trading window, out-of-sample (oos_) the second; screen_ columns use the screening seeds, full_ columns the full seeds (finalists only).\n",
        if source == SYN {
            "SYNTHETIC scenarios: generated prices, not market data."
        } else {
            "REAL market data: daily bars, calendar-year walk-forward folds."
        }
    );
    h.push_str("source,id,label");
    for b in BLOCKS {
        let _ = write!(h, ",{b}");
    }
    h.push_str(",options,levered,screen_paths,errors,is_rank,oos_rank,is_sharpe,is_cagr,oos_sharpe,oos_cagr,oos_worst_dd,worst_dd,blowups,exposure,oos_daily_sharpe,dsr,dsr_pass,beats_spy_oos,screen_survivor,finalist,full_paths,full_is_sharpe,full_oos_sharpe,full_oos_cagr,full_worst_dd,full_blowups,full_dsr,survivor");
    for s in scenarios {
        let _ = write!(h, ",worst_dd_{s}");
    }
    h.push('\n');
    h
}

fn row(st: &Study, i: usize, survivors: &[usize]) -> String {
    let s = &st.specs[i];
    let a = &st.screen[i];
    let tag = if st.source == SYN {
        "SYNTHETIC"
    } else {
        "REAL"
    };
    let mut r = format!("{tag},{},{}", s.id, s.label);
    for b in &s.blocks {
        let _ = write!(r, ",{b}");
    }
    let rank = |x: Option<usize>| x.map_or(String::new(), |v| v.to_string());
    let _ = write!(
        r,
        ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
        s.options,
        s.levered(),
        a.paths.len(),
        a.errors,
        rank(st.is_rank[i]),
        rank(st.oos_rank[i]),
        f4(a.is_sharpe()),
        f4(a.is_cagr()),
        f4(a.oos_sharpe()),
        f4(a.oos_cagr()),
        f4(a.oos_worst_dd()),
        f4(a.worst_dd()),
        a.blowups(),
        f4(a.exposure()),
        f4(a.oos_moments.sharpe()),
        opt(st.dsr[i]),
        st.dsr[i].is_some_and(|d| d >= DSR_PASS),
        st.beats_spy(a, false),
        st.survives_screen(i),
    );
    match &st.full[i] {
        Some(f) => {
            let _ = write!(
                r,
                ",true,{},{},{},{},{},{},{}",
                f.paths.len(),
                f4(f.is_sharpe()),
                f4(f.oos_sharpe()),
                f4(f.oos_cagr()),
                f4(f.worst_dd()),
                f.blowups(),
                opt(st.full_dsr[i]),
            );
        }
        None => r.push_str(",false,,,,,,,"),
    }
    let _ = write!(r, ",{}", survivors.contains(&i));
    for sc in &st.scenarios {
        let _ = write!(
            r,
            ",{}",
            st.screen[i].scenario_dd(sc).map_or(String::new(), f4)
        );
    }
    r.push('\n');
    r
}

pub fn csv(st: &Study) -> String {
    let surv = st.survivors();
    let mut out = csv_header(st.source, &st.scenarios);
    for i in st.selected.iter().copied() {
        out.push_str(&row(st, i, &surv));
    }
    out
}

pub fn survivors_csv(st: &Study) -> String {
    let surv = st.survivors();
    let mut out = csv_header(st.source, &st.scenarios);
    for i in surv.iter().copied() {
        out.push_str(&row(st, i, &surv));
    }
    out
}

/// A label for a markdown table cell: blocks separated by a middle dot (a pipe would end the
/// cell).
pub(crate) fn md_label(s: &str) -> String {
    s.replace(" | ", " · ").replace('|', "/")
}

pub(crate) fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n - 1).collect::<String>() + "…"
    }
}

/// Per-block survival: for each value of each block, how its rules did.
fn block_table(st: &Study, top_oos: &BTreeSet<usize>, surv: &[usize]) -> String {
    let mut md = String::from(
        "| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |\n|---|---|---:|---:|---:|---:|---:|---:|---:|---:|\n",
    );
    let names = BLOCKS.iter().copied().chain(["cadence"]);
    let block = |s: &Spec, b: usize| -> String { s.blocks.get(b).unwrap_or(&s.cadence).clone() };
    for (b, name) in names.enumerate() {
        let mut values: Vec<String> = Vec::new();
        for s in &st.specs {
            let v = block(s, b);
            if !values.contains(&v) {
                values.push(v);
            }
        }
        let mut lines: Vec<(f64, String)> = Vec::new();
        for v in values {
            let idx: Vec<usize> = (0..st.specs.len())
                .filter(|i| block(&st.specs[*i], b) == v && st.screen[*i].ran())
                .collect();
            let n = idx.len().max(1) as f64;
            let share =
                |f: &dyn Fn(usize) -> bool| idx.iter().filter(|i| f(**i)).count() as f64 / n;
            let zero = share(&|i| st.screen[i].blowups() == 0);
            let beat = share(&|i| st.beats_spy(&st.screen[i], false));
            let dsr = share(&|i| st.dsr[i].is_some_and(|d| d >= DSR_PASS));
            let surv_rate = share(&|i| st.survives_screen(i));
            let med = median(idx.iter().map(|i| st.screen[*i].oos_sharpe()).collect());
            let top = idx.iter().filter(|i| top_oos.contains(i)).count();
            let sv = idx.iter().filter(|i| surv.contains(i)).count();
            lines.push((
                surv_rate,
                format!(
                    "| {name} | {v} | {} | {} | {} | {} | {} | {:.2} | {top} | {sv} |\n",
                    idx.len(),
                    pct(zero),
                    pct(beat),
                    pct(dsr),
                    pct(surv_rate),
                    med
                ),
            ));
        }
        lines.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, l) in lines {
            md.push_str(&l);
        }
    }
    md
}

/// Spearman rank correlation of two equally long vectors.
fn spearman(a: &[f64], b: &[f64]) -> f64 {
    crate::zoo_daily::spearman(a, b)
}

pub fn markdown(st: &Study, command: &str) -> String {
    let src = st.source;
    let synth = src == SYN;
    let n = st.specs.len();
    let ran: Vec<usize> = st
        .selected
        .iter()
        .copied()
        .filter(|i| st.screen[*i].ran())
        .collect();
    let zero = ran.iter().filter(|i| st.screen[**i].blowups() == 0).count();
    let dsr_pass = ran
        .iter()
        .filter(|i| st.dsr[**i].is_some_and(|d| d >= DSR_PASS))
        .count();
    let beat = ran
        .iter()
        .filter(|i| st.beats_spy(&st.screen[**i], false))
        .count();
    let surv_screen = ran.iter().filter(|i| st.survives_screen(**i)).count();
    let surv = st.survivors();
    let fin: Vec<usize> = st.final_order();
    let fin_dsr = fin
        .iter()
        .filter(|i| st.full_dsr[**i].is_some_and(|d| d >= DSR_PASS))
        .count();
    let fin_zero = fin
        .iter()
        .filter(|i| st.full[**i].as_ref().is_some_and(|a| a.blowups() == 0))
        .count();
    let sr0 = expected_max_sharpe(st.sr_var, st.trials);
    let top_oos: BTreeSet<usize> = (0..n)
        .filter(|i| st.oos_rank[*i].is_some_and(|r| r <= 100))
        .collect();
    let (is_v, oos_v): (Vec<f64>, Vec<f64>) = ran
        .iter()
        .map(|i| (st.screen[*i].is_sharpe(), st.screen[*i].oos_sharpe()))
        .unzip();
    let rho = spearman(&is_v, &oos_v);
    let is_top: Vec<usize> = {
        let mut v: Vec<usize> = ran.clone();
        v.sort_by_key(|i| st.is_rank[*i]);
        v.into_iter().take(100).collect()
    };
    let med_all = median(ran.iter().map(|i| st.screen[*i].oos_sharpe()).collect());
    let med_is_top = median(is_top.iter().map(|i| st.screen[*i].oos_sharpe()).collect());

    let mut md = String::new();
    let _ = writeln!(
        md,
        "# Generated rules on {src}{}\n",
        if synthetic_note(synth).is_empty() {
            ""
        } else {
            " (not market data)"
        }
    );
    let _ = writeln!(md, "> {}\n", synthetic_note(synth));
    let _ = writeln!(md, "Command: `{command}`\n");
    let _ = writeln!(md, "## Setup ({src})\n");
    let _ = writeln!(
        md,
        "- **{n} rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_{n:04}`, labels `entry | filter | sizing | exit | vehicle`, plus ` | cadence` for the low-turnover rules from `gen_2683`). Blocks: 21 entries (time-series momentum in six forms, SMA 20/100 and 50/200 crosses, MACD, Donchian, 52-week, Keltner and volatility-contraction breakouts, sector breadth, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d, 126d and 12-1), 6 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA, SPY vol below its 1-year median, SPY within 10% of its 1-year high), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 6 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor, chandelier, profit-take then trail), 13 vehicles (SPY, QQQ, their 2x and 3x funds, covered calls on SPY, QQQ and QLD, deep ITM SPY and QQQ calls, QQQ with a call spread overlay, sector ETFs) and 4 cadences (daily for `gen_0001` to `gen_2682`; weekly, every 2 weeks, or weekly with a 21-day minimum hold for their low-turnover twins, three in five of the non-dip rules). No puts. Latin squares of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded. From `gen_5244` (round 20): multi-asset rotation, 53 entries (global equities momentum, relative strength with an absolute-momentum filter, GTAA above the 10-month SMA and the VWO/AGG canary, each over 63, 126 or 252 days or the 1-3-6-12 month blend and holding the top 1, 2 or 3; asset-class trend over the same lookbacks; every fund always), no filter, equal or inverse-vol weights, a safe asset (cash, IEF or TLT) in the exit slot, a 4, 6 or 8-fund universe in the vehicle slot and a weekly, two-weekly or monthly check; long only, unlevered, at most 100% gross. From `gen_6198` (round 22): 8 more entries on the earlier filters, sizings, exits and cadences (SuperTrend 10/3, parabolic SAR, vortex 14, NR7 and Bollinger-squeeze breakouts and a close within 5% of the 52-week high on the twelve single-index vehicles, mostly on the slow cadences; the turn of the month in an uptrend and Connors' Double 7s dip, daily, on SPY, QQQ and their 2x and 3x funds)."
    );
    if synth {
        let _ = writeln!(
            md,
            "- **Paths**: {} scenarios ({}), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed {UNSEEN_SEED}. Screening: every rule on {} seeds per scenario ({} paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): {} seeds per scenario ({} paths, the screening seeds included).",
            st.scenarios.len(),
            st.scenarios.join(", "),
            st.screen_seeds,
            st.scenarios.len() as u64 * st.screen_seeds,
            st.full_seeds,
            st.scenarios.len() as u64 * st.full_seeds
        );
        let _ = writeln!(md, "- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.");
    } else {
        let _ = writeln!(md, "- **Path**: one real history; in-sample is the first half of its calendar-year walk-forward folds, out-of-sample the rest.");
    }
    let _ = writeln!(md, "- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of {}% or more.", (BLOWUP_DD * 100.0) as i32);
    let _ = writeln!(md, "- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = {} trials (every generated rule) and the variance of the per-day Sharpe across rules ({:.2e}): the best of N skill-less rules would show a per-day Sharpe of about {:.4} ({:.2} annualised) by luck. A rule passes at DSR >= {DSR_PASS}.\n", st.trials, st.sr_var, sr0, sr0 * 252f64.sqrt());

    let _ = writeln!(md, "## Summary ({src})\n");
    let spy_s = st.spy(false);
    let _ = writeln!(md, "- **{zero} of {} rules had no blow-up** on the screening paths; **{dsr_pass} pass the deflated Sharpe test** (N = {}); {beat} beat buy-and-hold SPY's out-of-sample Sharpe ({}); {surv_screen} do both with no blow-up.", ran.len(), st.trials, spy_s.map_or("n/a".into(), |a| format!("{:.2}", a.oos_sharpe())));
    let _ = writeln!(md, "- **Finalists** ({} rules on the full seeds): {fin_zero} with no blow-up, {fin_dsr} pass the DSR, **{} survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's {}; `survivors.csv`, at most {MAX_SURVIVORS}).", fin.len(), surv.len(), st.spy(true).map_or("n/a".into(), |a| format!("{:.2}", a.oos_sharpe())));
    let _ = writeln!(md, "- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: {rho:.2}. Median out-of-sample Sharpe of the in-sample top 100: {med_is_top:.2}, of all rules: {med_all:.2}.");
    if ran.len() < st.selected.len() {
        let _ = writeln!(
            md,
            "- {} rules did not run on any path (missing series).",
            st.selected.len() - ran.len()
        );
    }
    if st.selected.len() < n {
        let _ = writeln!(
            md,
            "- This run covers {} of the {n} rules (`--only`); ranks and the Sharpe variance are among them, the trial count is still {n}.",
            st.selected.len()
        );
    }
    let _ = writeln!(md);
    let _ = writeln!(md, "### Buy-and-hold references ({src})\n");
    let _ = writeln!(md, "| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |\n|---|---:|---:|---:|---:|---:|---:|");
    for (name, set) in [("screen", &st.ref_screen), ("full", &st.ref_full)] {
        let mut keys: Vec<&String> = set.keys().collect();
        keys.sort();
        for k in keys {
            let a = &set[k];
            let _ = writeln!(
                md,
                "| {k} ({name} seeds) | {} | {:.2} | {:.2} | {} | {} | {} |",
                a.paths.len(),
                a.is_sharpe(),
                a.oos_sharpe(),
                pct(a.oos_cagr()),
                pct(a.worst_dd()),
                a.blowups()
            );
        }
    }

    let _ = writeln!(
        md,
        "\n## Top {TOP} by out-of-sample Sharpe ({src}, full seeds)\n"
    );
    let _ = writeln!(md, "Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all {n} rules on the screening seeds. DSR on the full seeds (N = {}).\n", st.trials);
    let _ = writeln!(md, "| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |\n|---:|---|---|---:|---:|---:|---:|---:|---:|");
    for (k, i) in fin.iter().take(TOP).enumerate() {
        let f = st.full[*i].as_ref().expect("finalist");
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {:.2} | {} | {} | {}/{} | {} |",
            k + 1,
            st.specs[*i].id,
            md_label(&st.specs[*i].label),
            st.is_rank[*i].map_or("-".into(), |r| r.to_string()),
            f.oos_sharpe(),
            pct(f.oos_cagr()),
            pct(f.worst_dd()),
            f.blowups(),
            f.paths.len(),
            st.full_dsr[*i].map_or("-".into(), |d| format!("{d:.2}"))
        );
    }

    let _ = writeln!(
        md,
        "\n## The in-sample top 10 out of sample ({src}, full seeds)\n"
    );
    let _ = writeln!(md, "| IS rank | id | rule | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |\n|---:|---|---|---:|---:|---:|---:|---:|");
    for i in is_top.iter().take(10) {
        if let Some(f) = st.full[*i].as_ref() {
            let _ = writeln!(
                md,
                "| {} | {} | {} | {:.2} | {:.2} | {} | {} | {}/{} |",
                st.is_rank[*i].unwrap_or(0),
                st.specs[*i].id,
                md_label(&st.specs[*i].label),
                f.is_sharpe(),
                f.oos_sharpe(),
                pct(f.oos_cagr()),
                pct(f.worst_dd()),
                f.blowups(),
                f.paths.len()
            );
        }
    }

    let _ = writeln!(md, "\n## Which blocks win ({src}): per-block survival\n");
    let _ = writeln!(md, "Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.\n");
    md.push_str(&block_table(st, &top_oos, &surv));

    let _ = writeln!(md, "\n## Survivors ({src}, full seeds)\n");
    if surv.is_empty() {
        let _ = writeln!(md, "No finalist survived: every one either blew up on some path or failed to beat buy-and-hold SPY out of sample.");
    } else {
        let _ = writeln!(
            md,
            "{} rules (all in `survivors.csv`); the first 10:\n",
            surv.len()
        );
        let _ = writeln!(
            md,
            "| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |\n|---|---|---:|---:|---:|---:|"
        );
        for i in surv.iter().take(10) {
            let f = st.full[*i].as_ref().expect("finalist");
            let _ = writeln!(
                md,
                "| {} | {} | {:.2} | {} | {} | {} |",
                st.specs[*i].id,
                cut(&md_label(&st.specs[*i].label), 120),
                f.oos_sharpe(),
                pct(f.oos_cagr()),
                pct(f.worst_dd()),
                st.full_dsr[*i].map_or("-".into(), |d| format!("{d:.2}"))
            );
        }
    }
    let _ = writeln!(md, "\n## Caveats ({src})\n");
    if synth {
        let _ = writeln!(md, "- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.");
        let _ = writeln!(
            md,
            "- Option prices are model prices (synthetic_option_prices), on synthetic paths."
        );
        let _ = writeln!(md, "- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.");
    } else {
        let _ = writeln!(md, "- One real history; leveraged funds start in 2006-2010, so rules on them cover fewer years (the engine runs a rule from the first bar where all its symbols have data).");
    }
    md
}

fn synthetic_note(synth: bool) -> &'static str {
    if synth {
        "**SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars."
    } else {
        ""
    }
}

// ------------------------------------------------------------------ command line

struct Opts {
    out: PathBuf,
    screen_seeds: u64,
    seeds: u64,
    finalists: usize,
    threads: usize,
    scenarios: Option<Vec<String>>,
    only: Option<Vec<String>>,
    real: bool,
    from: i64,
    /// Blend the survivors of an earlier run instead of screening (`generated_blends`).
    blend: bool,
    /// Test the survivors' robustness instead (`generated_robust`).
    robust: bool,
    chain_seed: u64,
    chain_seeds: u64,
    /// Walk-forward selection on fresh chained paths instead (`generated_wf`).
    walk_forward: bool,
    wf_seed: u64,
    wf_seeds: u64,
    /// `--wf-seed` was given (the fresh walk-forward's seeds are fixed).
    wf_seed_set: bool,
    /// The chart (`--robust`: robust.svg, `--walk-forward`: walkforward.svg).
    chart: Option<PathBuf>,
    /// Rerun survivors, blends and templates with costs and delays instead (`generated_costs`).
    costs: bool,
    cost_seed: u64,
    cost_seeds: u64,
    /// Score survivors, blends, templates and a random control on the holdout shapes instead
    /// (`generated_holdout`).
    holdout: bool,
    holdout_seed: u64,
    holdout_seeds: u64,
    /// With `holdout`: only SPY, QQQ, the survivors' equal weight and the survivor-pool
    /// templates, printed, nothing written (round 22's quick check, `holdout_capture::quick`).
    pool_only: bool,
    /// With `holdout`: the fresh sealed holdout instead (`holdout_fresh`, round 23). With
    /// `walk_forward`: the walk-forward pools on fresh paths (`wf_fresh`, round 25).
    fresh: bool,
    /// `--holdout-seed` was given (the fresh holdout's seeds are fixed).
    holdout_seed_set: bool,
    /// Day-trade the survivor blends on SYNTHETIC minute bars instead (`intraday`).
    intraday: bool,
    intraday_seeds: u64,
}

/// Seeds per scenario of the screen (`--screen-seeds`), from seed 1 and `UNSEEN_SEED`.
pub const SCREEN_SEEDS: u64 = 3;
/// Seeds per scenario the finalists run on (`--seeds`), the screening seeds included.
pub const FULL_SEEDS: u64 = 10;

const USAGE: &str =
    "usage: bm-lab generate [--out docs/lab/generated] [--screen-seeds 3] [--seeds 10] \
[--finalists 100] [--threads N] [--scenarios a,b] [--only gen_0001,gen_0002]
       bm-lab generate --real [--from 2005-01-01] [--out docs/lab/generated/real]
       bm-lab generate --blend [--out docs/lab/generated] [--seeds 10] [--threads N] [--scenarios a,b]
       bm-lab generate --robust [--out docs/lab/generated] [--seeds 10] [--chain-seed 5001] [--chain-seeds 50]
                        [--chart docs/lab/report/robust.svg] [--threads N] [--scenarios a,b]
       bm-lab generate --walk-forward [--out docs/lab/generated] [--wf-seed 7001] [--wf-seeds 50]
                        [--chart docs/lab/report/walkforward.svg] [--threads N]
       bm-lab generate --walk-forward --fresh [--out docs/lab/generated] [--wf-seeds 50]
                        [--chart docs/lab/report/gen_walkforward_fresh.svg] [--threads N]
       bm-lab generate --costs [--out docs/lab/generated] [--seeds 10] [--cost-seed 9001] [--cost-seeds 20]
                        [--chart docs/lab/report/costs.svg] [--threads N] [--scenarios a,b]
       bm-lab generate --holdout [--out docs/lab/generated] [--holdout-seed 13001] [--holdout-seeds 12]
                        [--chart docs/lab/report/gen_holdout.svg] [--threads N] [--pool-only]
       bm-lab generate --holdout --fresh [--out docs/lab/generated] [--holdout-seeds 12]
                        [--chart docs/lab/report/gen_holdout_fresh.svg] [--threads N]
       bm-lab generate --intraday [--out docs/lab/generated] [--intraday-seeds 10]
                        [--chart docs/lab/report/gen_intraday.svg] [--threads N]
Screens every generated rule on the SYNTHETIC crash scenarios (no download), in-sample first half,
out-of-sample second half, deflated Sharpe over all rules. --only reruns a few rules (spot checks;
writes to --out). --real loads daily bars through the lab's Yahoo cache and runs real walk-forward
folds instead; it stops with a message when bars cannot be loaded. --blend reads <out>/survivors.csv,
blends the survivors (top 5/10/20, family-balanced, decorrelated, with a diversified risk-off, as a
60/40 satellite), crash-tests them on the same SYNTHETIC worlds against SPY, QQQ, the best survivor
and the crash-aware core and satellite template, and writes blends.csv and blends.md. --robust reads
<out>/survivors.csv and blends.csv, nudges each survivor's parameters one at a time on the same
SYNTHETIC paths, runs survivors, blends, templates, SPY and QQQ on 20-year chained-regime paths
(fresh seeds), and writes robust.csv, robust.md and the chart. --walk-forward runs every generated
rule on 20-year chained paths from fresh seeds, picks rules each year from the trailing two years
only (top 1/5/10/20, family-balanced, decorrelated; Sharpe and Sharpe minus drawdown; round 23 adds
equal-weight pools of the top 30 by two cost-aware scores, round 24 five more pools, round 25 two
more), holds them a year at 10 bps per unit of turnover against SPY, QQQ, the static survivor blends
and all rules, and writes walkforward.csv, walkforward.md and the chart. --walk-forward --fresh is
round 25's confirmation: the same machinery on 50 fresh paths (seeds 31001 and up) that no earlier
run used, only the pools, static-50, static-top-10, all-rules, SPY and QQQ, scored on three
pre-registered checks; it writes walkforward_fresh.csv, walkforward_fresh.md and the chart and
leaves walkforward.csv and walkforward.md alone. --costs reruns the survivors, their blends, the
templates, SPY and QQQ on the screening paths and fresh chained paths with 0-50 bps added per side and
fills 0-2 days late, and writes costs.csv, costs.md and the chart. --holdout runs SPY, QQQ, the
survivors, their blends, the templates, the consensus rules, 50 rules drawn at random and every rule on
seven new SYNTHETIC holdout shapes and fresh seeds that nothing may select on, tests survivors against
the random draw, and writes holdout.csv, holdout.md and the chart. --holdout --pool-only runs only SPY,
QQQ, the survivors' equal weight and the survivor-pool templates on those paths and prints their
exposure, capture and per-group tables; it writes nothing. --holdout --fresh is round 23's sealed
holdout: the same 12 shapes on fresh seeds (23001 and 27001 up) that no earlier step used, only SPY,
the survivor pool template, the survivors, the random 50 and the top 5/20/50 pools, scored on the three
pre-registered comparisons; it writes holdout_fresh.csv, holdout_fresh.md and the chart and leaves
holdout.csv and holdout.md alone. --intraday day-trades the survivor blends on SYNTHETIC minute bars:
10 chained paths (seeds 41001 and up, 30 reserved; about 50 s a path on 4 cores) of two years, each daily bar turned into 390 one-minute bars
(an overnight gap, then a Brownian bridge to the close), every survivor rule run on the minutes with
each minute a bar, flat at every close and at most 20 entries a day, as the Workhorse (top 30, equal
weight) and the Aggressive (top 5 of the 49 share-only survivors by trailing 20-day growth) at 0, 0.5,
1 and 2 bps per side, against SPY held, SPY day-traded and the same blends on daily bars, plus a faster
variant (windows / 5) when the rules trade under 10 times a day; --intraday-seeds runs 1 to 30 of the
fixed seeds. It writes intraday.csv, intraday.md and the chart.";

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        out: PathBuf::new(),
        screen_seeds: SCREEN_SEEDS,
        seeds: FULL_SEEDS,
        finalists: 100,
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        scenarios: None,
        only: None,
        real: false,
        from: crate::cli::days_from_civil(2005, 1, 1) * 86_400,
        blend: false,
        robust: false,
        chain_seed: crate::generated_robust::CHAIN_SEED,
        chain_seeds: crate::generated_robust::CHAIN_SEEDS,
        walk_forward: false,
        wf_seed: crate::generated_wf::WF_SEED,
        wf_seeds: crate::generated_wf::WF_SEEDS,
        wf_seed_set: false,
        chart: None,
        costs: false,
        cost_seed: crate::generated_costs::COST_SEED,
        cost_seeds: crate::generated_costs::COST_SEEDS,
        holdout: false,
        holdout_seed: crate::generated_holdout::HOLDOUT_SEED,
        holdout_seeds: crate::generated_holdout::HOLDOUT_SEEDS,
        pool_only: false,
        fresh: false,
        holdout_seed_set: false,
        intraday: false,
        intraday_seeds: crate::intraday::INTRA_SEEDS,
    };
    let list = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let mut it = args.iter();
    let mut out = None;
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        let num = |v: &str| {
            v.parse::<u64>()
                .map_err(|_| format!("{a}: not a number: {v}"))
        };
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(val()?)),
            "--screen-seeds" => o.screen_seeds = num(val()?)?,
            "--seeds" => o.seeds = num(val()?)?,
            "--finalists" => o.finalists = num(val()?)? as usize,
            "--threads" => o.threads = num(val()?)?.max(1) as usize,
            "--scenarios" => o.scenarios = Some(list(val()?)),
            "--only" => o.only = Some(list(val()?)),
            "--real" => o.real = true,
            "--blend" => o.blend = true,
            "--robust" => o.robust = true,
            "--chain-seed" => o.chain_seed = num(val()?)?,
            "--chain-seeds" => o.chain_seeds = num(val()?)?,
            "--walk-forward" => o.walk_forward = true,
            "--wf-seed" => {
                o.wf_seed = num(val()?)?;
                o.wf_seed_set = true;
            }
            "--wf-seeds" => o.wf_seeds = num(val()?)?,
            "--chart" => o.chart = Some(PathBuf::from(val()?)),
            "--costs" => o.costs = true,
            "--cost-seed" => o.cost_seed = num(val()?)?,
            "--cost-seeds" => o.cost_seeds = num(val()?)?,
            "--holdout" => o.holdout = true,
            "--holdout-seed" => {
                o.holdout_seed = num(val()?)?;
                o.holdout_seed_set = true;
            }
            "--holdout-seeds" => o.holdout_seeds = num(val()?)?,
            "--pool-only" => o.pool_only = true,
            "--fresh" => o.fresh = true,
            "--intraday" => o.intraday = true,
            "--intraday-seeds" => o.intraday_seeds = num(val()?)?,
            "--from" => {
                let v = val()?;
                let p: Vec<i64> = v.split('-').filter_map(|x| x.parse().ok()).collect();
                let [y, m, d] = p[..] else {
                    return Err(format!("bad date '{v}', want YYYY-MM-DD"));
                };
                o.from = crate::cli::days_from_civil(y, m, d) * 86_400;
            }
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown option {x}")),
        }
    }
    if o.real && (o.blend || o.robust || o.walk_forward || o.costs || o.holdout || o.intraday) {
        return Err(
            "--blend, --robust, --walk-forward, --costs, --holdout and --intraday run on the SYNTHETIC scenarios; drop --real"
                .into(),
        );
    }
    if [
        o.blend,
        o.robust,
        o.walk_forward,
        o.costs,
        o.holdout,
        o.intraday,
    ]
    .iter()
    .filter(|x| **x)
    .count()
        > 1
    {
        return Err(
            "--blend, --robust, --walk-forward, --costs, --holdout and --intraday are separate runs; pick one"
                .into(),
        );
    }
    if o.intraday && (o.fresh || o.pool_only) {
        return Err("--intraday takes neither --fresh nor --pool-only".into());
    }
    if o.intraday && (o.intraday_seeds == 0 || o.intraday_seeds > crate::intraday::PLANNED_SEEDS) {
        return Err(format!(
            "--intraday-seeds runs 1 to {} of the fixed seeds (got {})",
            crate::intraday::PLANNED_SEEDS,
            o.intraday_seeds
        ));
    }
    if o.pool_only && !o.holdout {
        return Err("--pool-only goes with --holdout".into());
    }
    if o.fresh && !o.holdout && !o.walk_forward {
        return Err("--fresh goes with --holdout or --walk-forward".into());
    }
    if o.fresh && o.wf_seed_set {
        return Err(format!(
            "--walk-forward --fresh runs the pre-registered seeds ({} and up); drop --wf-seed",
            crate::wf_fresh::WF_FRESH_SEED
        ));
    }
    if o.fresh && o.walk_forward && o.wf_seeds > crate::wf_fresh::WF_FRESH_SEEDS {
        return Err(format!(
            "--walk-forward --fresh runs at most the {} pre-registered seeds (got {})",
            crate::wf_fresh::WF_FRESH_SEEDS,
            o.wf_seeds
        ));
    }
    if o.fresh && o.pool_only {
        return Err("--fresh and --pool-only are separate runs; pick one".into());
    }
    if o.fresh && o.holdout_seed_set {
        return Err(format!(
            "--fresh runs the pre-registered seeds ({} and {} up); drop --holdout-seed",
            crate::holdout_fresh::FRESH_SEED,
            crate::holdout_fresh::FRESH_NEW_SEED
        ));
    }
    if o.screen_seeds == 0
        || o.seeds == 0
        || o.chain_seeds == 0
        || o.wf_seeds == 0
        || o.cost_seeds == 0
        || o.holdout_seeds == 0
    {
        return Err(
            "--screen-seeds, --seeds, --chain-seeds, --wf-seeds, --cost-seeds and --holdout-seeds must be at least 1".into(),
        );
    }
    o.out = out.unwrap_or_else(|| {
        PathBuf::from(if o.real {
            "docs/lab/generated/real"
        } else {
            "docs/lab/generated"
        })
    });
    Ok(o)
}

fn chosen(specs: &[Spec], only: &Option<Vec<String>>) -> Result<Vec<usize>, String> {
    match only {
        None => Ok((0..specs.len()).collect()),
        Some(ids) => ids
            .iter()
            .map(|id| {
                specs
                    .iter()
                    .position(|s| &s.id == id || &s.label == id)
                    .ok_or_else(|| format!("no generated rule '{id}'"))
            })
            .collect(),
    }
}

/// The synthetic study: screen, then the finalists on the full seeds.
pub fn synthetic(
    specs: Vec<Spec>,
    only: &[usize],
    scenarios: &Option<Vec<String>>,
    screen_seeds: u64,
    full_seeds: u64,
    n_final: usize,
    threads: usize,
) -> Result<Study, String> {
    let sets = scenario_sets(scenarios);
    if sets.is_empty() {
        return Err("no scenario matches --scenarios".into());
    }
    let (scr, ref_screen) = screen(&specs, only, &sets, screen_seeds, threads, "screen");
    let is_rank = ranks(&scr, Agg::is_sharpe);
    let oos_rank = ranks(&scr, Agg::oos_sharpe);
    let fin = finalists(&is_rank, &oos_rank, n_final);
    let (full_aggs, ref_full) = screen(&specs, &fin, &sets, full_seeds, threads, "finalists");
    let mut full = vec![None; specs.len()];
    for i in &fin {
        full[*i] = Some(full_aggs[*i].clone());
    }
    Ok(Study {
        source: SYN,
        trials: specs.len(),
        selected: only.to_vec(),
        specs,
        screen: scr,
        full,
        ref_screen,
        ref_full,
        scenarios: sets.iter().map(|(s, _)| s.id.to_string()).collect(),
        screen_seeds,
        full_seeds,
        sr_var: 0.0,
        is_rank: Vec::new(),
        oos_rank: Vec::new(),
        dsr: Vec::new(),
        full_dsr: Vec::new(),
        note: String::new(),
    }
    .finish())
}

/// The real-data study on bars already loaded: one path from `from`, split at the first bar
/// of the middle calendar year (walk-forward folds by year; the rules have no parameters, so
/// every fold is out of sample for the rule itself).
pub fn real_study(
    specs: Vec<Spec>,
    only: &[usize],
    data: &HashMap<String, Vec<Bar>>,
    from: i64,
    threads: usize,
) -> Result<Study, String> {
    let spy = data
        .get("SPY")
        .filter(|b| b.len() > 300)
        .ok_or("no SPY bars")?;
    let t: Vec<i64> = spy.iter().map(|b| b.t).collect();
    let start = t
        .iter()
        .position(|x| *x >= from)
        .ok_or("no bars after --from")?;
    let year = |ts: i64| crate::report::ymd(ts)[..4].parse::<i32>().unwrap_or(0);
    let (y0, y1) = (year(t[start]), year(t[t.len() - 1]));
    let mid = y0 + (y1 - y0 + 1) / 2;
    let split = t
        .iter()
        .position(|x| year(*x) >= mid)
        .filter(|s| *s > start + 60 && *s + 60 < t.len())
        .ok_or("too short a history for in-sample and out-of-sample folds")?;
    let p = PathData {
        scenario: "real".into(),
        t: &t,
        bars: data,
        start,
        split,
    };
    let rf = rf_series(&t, data.get("^IRX").map(Vec::as_slice));
    let (runs, rr) = run_all(&specs, only, &reference_rows(), &p, &rf, threads);
    let mut scr = vec![Agg::default(); specs.len()];
    for (i, r) in runs {
        scr[i].push("real", r);
    }
    let mut ref_screen: HashMap<String, Agg> = HashMap::new();
    for (name, r) in rr {
        ref_screen.entry(name).or_default().push("real", r);
    }
    let full: Vec<Option<Agg>> = scr
        .iter()
        .map(|a| if a.ran() { Some(a.clone()) } else { None })
        .collect();
    Ok(Study {
        source: REAL,
        trials: specs.len(),
        selected: only.to_vec(),
        specs,
        screen: scr,
        full,
        ref_full: ref_screen.clone(),
        ref_screen,
        scenarios: vec!["real".into()],
        screen_seeds: 1,
        full_seeds: 1,
        sr_var: 0.0,
        is_rank: Vec::new(),
        oos_rank: Vec::new(),
        dsr: Vec::new(),
        full_dsr: Vec::new(),
        note: format!("in-sample {y0}-{}, out-of-sample {mid}-{y1}", mid - 1),
    }
    .finish())
}

fn write_all(st: &Study, out: &Path, command: &str) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    write(&out.join("generated.csv"), &csv(st))?;
    write(&out.join("survivors.csv"), &survivors_csv(st))?;
    let mut md = markdown(st, command);
    if !st.note.is_empty() {
        md = md.replacen(
            "\n## Setup",
            &format!("\nFolds: {}.\n\n## Setup", st.note),
            1,
        );
    }
    write(&out.join("generated.md"), &md)?;
    Ok(())
}

/// Symbols the rules and references read on real bars.
fn real_symbols(specs: &[Spec], only: &[usize]) -> Vec<String> {
    let mut need: BTreeSet<String> = ["SPY", "QQQ", "^IRX", "^VIX", "^VIX3M"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for i in only {
        need.extend(specs[*i].symbols.iter().cloned());
    }
    need.into_iter().collect()
}

fn real_main(o: &Opts, specs: Vec<Spec>, only: Vec<usize>, command: &str) -> Result<(), String> {
    let yahoo = bm_data::Yahoo::new(crate::cli::cache_dir());
    let load_from = o.from - 2 * 365 * 86_400;
    let to = bm_data::now();
    // SPY first: when it cannot be loaded nothing else is tried.
    let spy = crate::cli::fetch(&yahoo, "SPY", load_from, to).map_err(|e| {
        format!(
            "generate --real: could not load daily bars for SPY ({e}). Real bars are not reachable from here (Yahoo with the cache at {}), so nothing ran and nothing was written; no other data host is tried. The SYNTHETIC screen (`bm-lab generate`) needs no download.",
            crate::cli::cache_dir().display()
        )
    })?;
    let mut data = HashMap::new();
    data.insert("SPY".to_string(), spy);
    for s in real_symbols(&specs, &only) {
        if data.contains_key(&s) {
            continue;
        }
        match crate::cli::fetch(&yahoo, &s, load_from, to) {
            Ok(b) => {
                data.insert(s, b);
            }
            Err(e) => eprintln!("  {s}: {e} (rules that need it are skipped)"),
        }
    }
    let st = real_study(specs, &only, &data, o.from, o.threads)?;
    write_all(&st, &o.out, command)?;
    eprintln!("wrote {}", o.out.join("generated.md").display());
    Ok(())
}

pub fn main(args: &[String]) -> Result<(), String> {
    let o = match parse(args) {
        Err(e) if e.is_empty() => {
            println!("{USAGE}");
            return Ok(());
        }
        x => x?,
    };
    let mut command = String::from("bm-lab generate");
    for a in args {
        command.push(' ');
        command.push_str(a);
    }
    if o.intraday {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report").join(crate::intraday::CHART));
        return crate::intraday::main(&o.out, &chart, o.intraday_seeds, o.threads, &command);
    }
    if o.blend {
        return crate::generated_blends::main(&o.out, o.seeds, &o.scenarios, o.threads, &command);
    }
    if o.robust {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report/robust.svg"));
        return crate::generated_robust::main(
            &o.out,
            &chart,
            o.seeds,
            o.chain_seed,
            o.chain_seeds,
            &o.scenarios,
            o.threads,
            &command,
        );
    }
    if o.walk_forward && o.fresh {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report").join(crate::wf_fresh::CHART));
        return crate::wf_fresh::main(&o.out, &chart, o.wf_seeds, o.threads, &command);
    }
    if o.walk_forward {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report/walkforward.svg"));
        return crate::generated_wf::main(
            &o.out, &chart, o.wf_seed, o.wf_seeds, o.threads, &command,
        );
    }
    if o.costs {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report/costs.svg"));
        return crate::generated_costs::main(
            &o.out,
            &chart,
            o.seeds,
            o.cost_seed,
            o.cost_seeds,
            &o.scenarios,
            o.threads,
            &command,
        );
    }
    if o.holdout && o.fresh {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report").join(crate::holdout_fresh::CHART));
        return crate::holdout_fresh::main(&o.out, &chart, o.holdout_seeds, o.threads, &command);
    }
    if o.holdout && o.pool_only {
        return crate::holdout_capture::quick(&o.out, o.holdout_seed, o.holdout_seeds, o.threads);
    }
    if o.holdout {
        let chart = o
            .chart
            .clone()
            .unwrap_or_else(|| PathBuf::from("docs/lab/report/gen_holdout.svg"));
        return crate::generated_holdout::main(
            &o.out,
            &chart,
            o.holdout_seed,
            o.holdout_seeds,
            o.threads,
            &command,
        );
    }
    let specs = specs();
    if specs.is_empty() {
        return Err("no generated rules resolve".into());
    }
    let only = chosen(&specs, &o.only)?;
    if o.real {
        return real_main(&o, specs, only, &command);
    }
    let clock = Instant::now();
    eprintln!(
        "generate: {} rules ({} selected), {} screening seeds, {} full seeds, {} threads",
        specs.len(),
        only.len(),
        o.screen_seeds,
        o.seeds,
        o.threads
    );
    let st = synthetic(
        specs,
        &only,
        &o.scenarios,
        o.screen_seeds,
        o.seeds,
        o.finalists,
        o.threads,
    )?;
    write_all(&st, &o.out, &command)?;
    let surv = st.survivors();
    for i in st.final_order().iter().take(5) {
        let f = st.full[*i].as_ref().expect("finalist");
        println!(
            "{} {}: OOS Sharpe {:.2}, OOS CAGR {}, worst DD {}, blow-ups {}/{} (SYNTHETIC)",
            st.specs[*i].id,
            st.specs[*i].label,
            f.oos_sharpe(),
            pct(f.oos_cagr()),
            pct(f.worst_dd()),
            f.blowups(),
            f.paths.len()
        );
    }
    eprintln!(
        "wrote {}/{{generated.csv,generated.md,survivors.csv}} ({} survivors) in {:.0} s",
        o.out.display(),
        surv.len(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_resolve_with_five_blocks_and_no_puts() {
        let v = specs();
        assert_eq!(v.len(), bm_backtest::generated_specs().len());
        assert!(v.iter().any(|s| s.cadence != DAILY));
        assert!(v[..2682].iter().all(|s| s.cadence == DAILY));
        let ids: BTreeSet<&str> = v.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids.len(), v.len());
        for s in &v {
            assert!(s.blocks.iter().all(|b| !b.is_empty()));
            assert!(!s.label.to_lowercase().contains("put"));
            assert!(!s.label.contains(','), "commas break the CSV");
        }
    }

    /// Every fund a rotation rule (round 20) or a round-22 rule (`gen_6198` onward) reads is
    /// generated with its own profile in every synthetic scenario the lab runs: the crash
    /// scenarios, the unseen shapes and the holdout shapes.
    #[test]
    fn rotation_symbols_are_in_every_scenario() {
        let specs = bm_backtest::generated_specs();
        // Round 22 appends 1,031 rules to the 6,197 of rounds 12 to 20.
        assert_eq!(specs.len(), 6_197 + 1_031);
        let mut need: BTreeSet<String> = BTreeSet::new();
        for s in specs
            .iter()
            .filter(|s| s.entry.is_rotation() || s.index >= 6_197)
        {
            need.extend(s.symbols());
        }
        assert!(need.len() >= 10, "{need:?}");
        let need: Vec<String> = need.into_iter().collect();
        let sets = [
            crate::stress::scenarios(),
            crate::stress_unseen::scenarios(),
            crate::generated_holdout::shapes(),
        ];
        assert!(sets.iter().all(|v| !v.is_empty()));
        let want: usize = sets.iter().map(Vec::len).sum();
        let mut n = 0;
        for sc in sets.iter().flatten() {
            let w = generate(sc, 1, &need);
            assert!(w.fallback.is_empty(), "{}: {:?}", sc.id, w.fallback);
            for s in &need {
                let b = &w.bars[s];
                assert_eq!(b.len(), w.t.len(), "{} {s}", sc.id);
            }
            n += 1;
        }
        assert_eq!(n, want);
    }

    #[test]
    fn walk_forward_fresh_takes_its_fixed_seeds_only() {
        let a = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
        let o = parse(&a(&["--walk-forward", "--fresh"])).unwrap();
        assert!(o.walk_forward && o.fresh && !o.holdout);
        assert_eq!(o.wf_seeds, crate::wf_fresh::WF_FRESH_SEEDS);
        let o = parse(&a(&["--walk-forward", "--fresh", "--wf-seeds", "2"])).unwrap();
        assert_eq!(o.wf_seeds, 2);
        assert!(
            parse(&a(&["--walk-forward", "--fresh", "--wf-seed", "7001"]))
                .err()
                .is_some_and(|e| e.contains("drop --wf-seed"))
        );
        assert!(parse(&a(&["--walk-forward", "--fresh", "--wf-seeds", "51"])).is_err());
        assert!(parse(&a(&["--fresh"]))
            .err()
            .is_some_and(|e| e.contains("--holdout or --walk-forward")));
        assert!(parse(&a(&["--holdout", "--fresh"])).unwrap().fresh);
        assert!(USAGE.contains("--walk-forward --fresh"));
    }

    #[test]
    fn moments_match_the_direct_formula() {
        let r: Vec<f64> = (0..500)
            .map(|k| ((k * 37 % 101) as f64 - 50.0) / 5000.0 + 0.0004)
            .collect();
        let mut m = Moments::default();
        for x in &r {
            m.push(*x);
        }
        let (dsr, _) = crate::target::deflated_sharpe(&r, 1e-4, 1000);
        let ours = m.dsr(1e-4, 1000).unwrap();
        assert!((dsr - ours).abs() < 1e-9, "{dsr} vs {ours}");
        assert!((m.sharpe() - crate::target::daily_sr(&r)).abs() < 1e-12);
    }

    #[test]
    fn a_small_synthetic_study_is_deterministic_and_labelled() {
        let all = specs();
        let only: Vec<usize> = vec![0, 1, 100, 400, 700, 1000];
        let sc = Some(vec!["v_crash_2020".to_string()]);
        let a = synthetic(all.clone(), &only, &sc, 1, 2, 2, 2).unwrap();
        let b = synthetic(all, &only, &sc, 1, 2, 2, 2).unwrap();
        let (ca, cb) = (csv(&a), csv(&b));
        assert_eq!(ca, cb);
        assert!(ca.starts_with("# SYNTHETIC scenarios"));
        let md = markdown(&a, "test");
        assert_eq!(md, markdown(&b, "test"));
        for line in md.lines().filter(|l| l.starts_with('#')) {
            assert!(
                line.contains("SYNTHETIC"),
                "header without SYNTHETIC: {line}"
            );
        }
        assert!(survivors_csv(&a).starts_with("# SYNTHETIC scenarios"));
        for s in &a.specs {
            assert!(
                !md.contains(&s.label),
                "a raw label breaks a markdown table"
            );
        }
        for i in &only {
            assert!(a.screen[*i].ran(), "{}", a.specs[*i].id);
        }
        assert!(a.full.iter().filter(|f| f.is_some()).count() >= 2);
        // One row per selected rule after the two header lines.
        assert_eq!(ca.lines().count(), 2 + only.len());
    }

    #[test]
    fn real_study_runs_on_loaded_bars() {
        // Bars from a synthetic world stand in for loaded real bars (no network in tests).
        let sc = crate::stress::scenarios().remove(1);
        let all = specs();
        let only: Vec<usize> = vec![0, 5, 900];
        let need = real_symbols(&all, &only);
        let w = generate(&sc, 7, &need);
        let st = real_study(all, &only, &w.bars, w.t[w.start], 2).unwrap();
        assert!(csv(&st).starts_with("# REAL market data"));
        assert!(only.iter().all(|i| st.screen[*i].ran()));
    }
}
