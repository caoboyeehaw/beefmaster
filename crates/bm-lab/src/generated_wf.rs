//! `bm-lab generate --walk-forward`: an honest walk-forward selection test of the generated
//! rules on **SYNTHETIC** prices (generated, not market data).
//!
//! The 50 survivors of `bm-lab generate` were picked with hindsight: by their out-of-sample
//! Sharpe on 120 synthetic paths, then judged on other synthetic paths. Here nothing is picked
//! with hindsight. On each 20-year chained-regime path (`generated_robust::chain`, seeds from
//! [`WF_SEED`], a range no earlier run used) each generated rule runs once
//! over the whole path;
//! the path is cut into years of [`YEAR`] bars from the first trading bar (the last year runs to
//! the end of the path). At the start of each year from the third, every rule is scored on the
//! trailing [`LOOKBACK_YEARS`] years only, and a selection method picks rules to hold at equal
//! weight for the next year:
//!
//! * scores: the Sharpe over the cash yield, or that Sharpe minus [`DD_PENALTY`] times the
//!   window's max drawdown;
//! * picks: the top 1, 5, 10 and 20; the best rule of each entry family (`bm_blend::family`),
//!   at most [`FAMILY_TOP`]; a decorrelated pick of [`DECOR`] (greedy, as `generated_blends`
//!   does it: the best rule, then the lowest mean trailing return correlation to those picked)
//!   from the top [`DECOR_POOL`].
//!
//! References over the same years, on the same paths and the same yearly rebalance and costs:
//! buy-and-hold SPY and QQQ; the five consensus catalog rules ([`CONSENSUS`], rounds 16 and 17:
//! one rule each, QQQ exposure set by the vote of a fixed panel of generated rules); the static
//! survivor blends (the gen-top-10 members and all 50
//! survivors of `survivors.csv`, fixed, which were chosen with hindsight on other synthetic
//! paths); and an equal weight of every rule (the all-rules average).
//!
//! Between years the held set drifts with its members' returns; at a rebalance it trades back
//! to equal weights, paying [`COST`] per unit of turnover (the sum of absolute weight changes,
//! so buying in from cash is 1 and a full switch is 2). Rule returns already include the
//! backtest engine's own trading costs.
//!
//! Writes `walkforward.csv` and `walkforward.md` next to `survivors.csv`, and the chart
//! (`wf_charts`). Every setting below was fixed before the first run.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::{rf_series, stats};

use crate::cli::write;
use crate::generated::{cut, f4, md_label};
use crate::generated_blends::{
    correlations, decorrelated, equity, read_survivors, Item, RowDef, Survivor,
};
use crate::generated_robust::{chain, quantile, CHAIN_SEED, CHAIN_SEEDS, CHAIN_YEARS};
use crate::stress::{generate, pct, World, BLOWUP_DD};

// ------------------------------------------------------------------ settings (fixed first)

/// First seed of the walk-forward paths: 7001 and up, a range no earlier run used.
pub const WF_SEED: u64 = 7001;
pub const WF_SEEDS: u64 = 50;
/// Bars in a year.
pub const YEAR: usize = 252;
/// Years of trailing history each pick is scored on.
pub const LOOKBACK_YEARS: usize = 2;
/// The first year held (0-based): the third year, after two years of history.
pub const FIRST_YEAR: usize = LOOKBACK_YEARS;
/// Cost per unit of turnover (10 bps).
pub const COST: f64 = 0.001;
/// The drawdown-penalised score: Sharpe minus this times the trailing max drawdown.
pub const DD_PENALTY: f64 = 2.0;
/// Top-k picks.
pub const TOPS: [usize; 4] = [1, 5, 10, 20];
/// Most rules of the family-balanced pick (one per entry family).
pub const FAMILY_TOP: usize = 5;
/// Rules in the decorrelated pick, and the top of the ranking it picks from.
pub const DECOR: usize = 8;
pub const DECOR_POOL: usize = 40;
/// Members of the static top survivor blend (`gen-top-10`).
pub const STATIC_TOP: usize = 10;
/// Catalog rules held as fixed references (rounds 16 and 17): each votes with a fixed panel of
/// the generated rules (`bm_backtest` `strategies/consensus.rs`) and trades one position.
pub const CONSENSUS: [&str; 5] = [
    "consensus_trend",
    "consensus_lev",
    "consensus_calls",
    "consensus_lev_braked",
    "consensus_slow",
];

// ------------------------------------------------------------------ methods

/// How the trailing window scores a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoreKind {
    Sharpe,
    SharpeDd,
}

impl ScoreKind {
    pub fn id(self) -> &'static str {
        match self {
            ScoreKind::Sharpe => "sharpe",
            ScoreKind::SharpeDd => "sharpe-dd",
        }
    }
    pub fn about(self) -> String {
        match self {
            ScoreKind::Sharpe => "trailing Sharpe".into(),
            ScoreKind::SharpeDd => format!("trailing Sharpe - {DD_PENALTY} x max DD"),
        }
    }
}

/// Which of the ranked rules are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    Top(usize),
    Family,
    Decor,
}

impl PickKind {
    pub fn id(self) -> String {
        match self {
            PickKind::Top(k) => format!("top-{k}"),
            PickKind::Family => format!("family-{FAMILY_TOP}"),
            PickKind::Decor => format!("decor-{DECOR}"),
        }
    }
    pub fn about(self) -> String {
        match self {
            PickKind::Top(1) => "the best rule".into(),
            PickKind::Top(k) => format!("the top {k}"),
            PickKind::Family => format!("the best of each entry family (at most {FAMILY_TOP})"),
            PickKind::Decor => format!("decorrelated {DECOR} from the top {DECOR_POOL}"),
        }
    }
}

/// What a method holds each year.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Picked from the trailing window at each rebalance.
    Pick(ScoreKind, PickKind),
    /// The same assets every year (columns of [`PathRets::r`]).
    Fixed(Vec<usize>),
    /// Every rule that ran.
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub id: String,
    /// `walk-forward`, `reference`, `static` or `all-rules`.
    pub kind: &'static str,
    pub about: String,
    pub rule: Rule,
}

/// The methods, walk-forward first: both scores x every pick, then SPY, QQQ, the consensus
/// rules, the static survivor blends and the all-rules average. `spy`, `qqq` and `consensus`
/// (one per [`CONSENSUS`] id, or none) are asset columns; `static_top` and `static_all` rule
/// columns.
pub fn methods(
    spy: usize,
    qqq: usize,
    static_top: &[usize],
    static_all: &[usize],
    consensus: &[usize],
) -> Vec<Method> {
    let mut v = Vec::new();
    for s in [ScoreKind::Sharpe, ScoreKind::SharpeDd] {
        let picks = TOPS
            .iter()
            .map(|k| PickKind::Top(*k))
            .chain([PickKind::Family, PickKind::Decor]);
        for p in picks {
            v.push(Method {
                id: format!("wf-{}-{}", s.id(), p.id()),
                kind: "walk-forward",
                about: format!("{} by {}, equal weight", p.about(), s.about()),
                rule: Rule::Pick(s, p),
            });
        }
    }
    v.push(Method {
        id: "hold-spy".into(),
        kind: "reference",
        about: "buy and hold SPY".into(),
        rule: Rule::Fixed(vec![spy]),
    });
    v.push(Method {
        id: "hold-qqq".into(),
        kind: "reference",
        about: "buy and hold QQQ".into(),
        rule: Rule::Fixed(vec![qqq]),
    });
    for (id, col) in CONSENSUS.iter().zip(consensus) {
        v.push(Method {
            id: (*id).to_string(),
            kind: "consensus",
            about: format!(
                "the catalog rule `{id}` (panel vote of every QQQ entry x filter pair, no picking)"
            ),
            rule: Rule::Fixed(vec![*col]),
        });
    }
    v.push(Method {
        id: format!("static-top-{STATIC_TOP}"),
        kind: "static",
        about: format!(
            "the gen-top-{STATIC_TOP} survivors, fixed (picked with hindsight on other paths)"
        ),
        rule: Rule::Fixed(static_top.to_vec()),
    });
    v.push(Method {
        id: format!("static-{}", static_all.len()),
        kind: "static",
        about: format!(
            "all {} survivors, fixed (picked with hindsight on other paths)",
            static_all.len()
        ),
        rule: Rule::Fixed(static_all.to_vec()),
    });
    v.push(Method {
        id: "all-rules".into(),
        kind: "all-rules",
        about: "every rule, equal weight".into(),
        rule: Rule::All,
    });
    v
}

// ------------------------------------------------------------------ one path

/// Daily returns of every asset on one path over its trading window.
#[derive(Debug, Clone)]
pub struct PathRets {
    pub seed: u64,
    /// Asset x day: the rules first (`n_rules`), then any reference assets. Day `d` is the
    /// return from trading bar `d` to bar `d + 1`.
    pub r: Vec<Vec<f64>>,
    /// Cash yield (annual) for each day, as `stats` takes it.
    pub rf: Vec<f64>,
    /// Bar times, one more than days (`t[d]` is the bar day `d` starts from).
    pub t: Vec<i64>,
    pub n_rules: usize,
    /// The rule ran on this path (rules that failed are never picked or averaged).
    pub ok: Vec<bool>,
    /// The entry family of each rule.
    pub family: Vec<&'static str>,
}

impl PathRets {
    pub fn days(&self) -> usize {
        self.rf.len()
    }
    /// Day of each year's start, and the path's end: years of `YEAR` days, the last one to the
    /// end of the path.
    pub fn bounds(&self) -> Vec<usize> {
        let n = (self.days() / YEAR).max(1);
        let mut b: Vec<usize> = (0..n).map(|y| y * YEAR).collect();
        b.push(self.days());
        b
    }
    fn cal_days(&self, a: usize, b: usize) -> f64 {
        (self.t[b] - self.t[a]) as f64 / 86_400.0
    }
}

/// Daily returns of an equity curve from bar `start` (NaN where it has no bar: the next bar with
/// equity takes the whole move; a curve at or below zero stays flat).
pub fn returns(eq: &[f64], start: usize) -> Vec<f64> {
    let mut last = eq.get(start).copied().unwrap_or(f64::NAN);
    (start + 1..eq.len())
        .map(|i| {
            let x = eq[i];
            if !x.is_finite() {
                return 0.0;
            }
            let r = if last.is_finite() && last > 0.0 {
                x / last - 1.0
            } else {
                0.0
            };
            last = x;
            r
        })
        .collect()
}

/// The ranking at day `b`: every rule that ran, scored on days `[b - LOOKBACK_YEARS * YEAR, b)`
/// only, best first (ties to the lower index). Nothing at or after `b` is read.
pub fn ranking(p: &PathRets, b: usize, score: ScoreKind) -> Vec<usize> {
    let a = b.saturating_sub(LOOKBACK_YEARS * YEAR);
    let rf = &p.rf[a..b];
    let days = p.cal_days(a, b);
    let mut s: Vec<(usize, f64)> = (0..p.n_rules)
        .filter(|&i| p.ok[i])
        .filter_map(|i| {
            let st = stats(&p.r[i][a..b], rf, days);
            let v = match score {
                ScoreKind::Sharpe => st.sharpe,
                ScoreKind::SharpeDd => st.sharpe - DD_PENALTY * st.max_dd,
            };
            v.is_finite().then_some((i, v))
        })
        .collect();
    s.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    s.into_iter().map(|x| x.0).collect()
}

/// The rules `pick` holds from `order` (a ranking at day `b`); the decorrelated pick reads the
/// trailing window's returns, nothing at or after `b`.
pub fn choose(p: &PathRets, order: &[usize], pick: PickKind, b: usize) -> Vec<usize> {
    match pick {
        PickKind::Top(k) => order.iter().take(k).copied().collect(),
        PickKind::Family => {
            let mut seen: Vec<&str> = Vec::new();
            let mut out = Vec::new();
            for &i in order {
                if out.len() >= FAMILY_TOP {
                    break;
                }
                if !seen.contains(&p.family[i]) {
                    seen.push(p.family[i]);
                    out.push(i);
                }
            }
            out
        }
        PickKind::Decor => {
            let a = b.saturating_sub(LOOKBACK_YEARS * YEAR);
            let pool: Vec<usize> = order.iter().take(DECOR_POOL).copied().collect();
            let series: Vec<Vec<f64>> = pool.iter().map(|&i| p.r[i][a..b].to_vec()).collect();
            decorrelated(&correlations(&series), DECOR)
                .into_iter()
                .map(|k| pool[k])
                .collect()
        }
    }
}

/// Rebalance days and what is held from each.
pub type Schedule = Vec<(usize, Vec<usize>)>;

/// What `m` holds from each rebalance day (the start of every year from `FIRST_YEAR`).
pub fn schedule(m: &Method, p: &PathRets) -> Schedule {
    let bounds = p.bounds();
    let years = bounds.len() - 1;
    let all: Vec<usize> = (0..p.n_rules).filter(|&i| p.ok[i]).collect();
    (FIRST_YEAR.min(years.saturating_sub(1))..years)
        .map(|y| {
            let b = bounds[y];
            let held = match &m.rule {
                Rule::Pick(s, k) => choose(p, &ranking(p, b, *s), *k, b),
                Rule::Fixed(v) => v.clone(),
                Rule::All => all.clone(),
            };
            (b, held)
        })
        .collect()
}

/// A schedule run over the path.
#[derive(Debug, Clone, Default)]
pub struct Sim {
    /// Net daily returns from the first rebalance to the end of the path.
    pub daily: Vec<f64>,
    /// Turnover at each rebalance (1 for the first buy from cash).
    pub turnover: Vec<f64>,
    /// Net return of each held year.
    pub years: Vec<f64>,
}

/// Run `sched` on the path: at each rebalance day trade to equal weights of the held assets
/// (cash at the cash yield when none), paying `cost` per unit of turnover; between rebalances
/// each holding drifts with its own returns.
pub fn simulate(p: &PathRets, sched: &[(usize, Vec<usize>)], cost: f64) -> Sim {
    let mut sim = Sim::default();
    if sched.is_empty() {
        return sim;
    }
    let end = p.days();
    // (asset or None for cash, value); total value starts at 1, all in cash.
    let mut hold: Vec<(Option<usize>, f64)> = vec![(None, 1.0)];
    for (k, (b, held)) in sched.iter().enumerate() {
        let next = sched.get(k + 1).map_or(end, |x| x.0);
        let before: f64 = hold.iter().map(|h| h.1).sum();
        let target: Vec<(Option<usize>, f64)> = if held.is_empty() {
            vec![(None, 1.0)]
        } else {
            let w = 1.0 / held.len() as f64;
            let mut t: Vec<(Option<usize>, f64)> = Vec::new();
            for a in held {
                match t.iter_mut().find(|x| x.0 == Some(*a)) {
                    Some(x) => x.1 += w,
                    None => t.push((Some(*a), w)),
                }
            }
            t
        };
        // Turnover over assets (cash is what is left over, not traded itself).
        let mut keys: Vec<Option<usize>> = hold.iter().map(|h| h.0).collect();
        keys.extend(target.iter().map(|x| x.0));
        keys.sort();
        keys.dedup();
        let w_of = |v: &[(Option<usize>, f64)], tot: f64, key: Option<usize>| {
            v.iter().filter(|x| x.0 == key).map(|x| x.1).sum::<f64>() / tot
        };
        let turnover: f64 = keys
            .iter()
            .filter(|key| key.is_some())
            .map(|key| (w_of(&target, 1.0, *key) - w_of(&hold, before, *key)).abs())
            .sum();
        let after = before * (1.0 - cost * turnover);
        hold = target.iter().map(|(a, w)| (*a, after * w)).collect();
        sim.turnover.push(turnover);
        let start_value = before;
        let mut prev = before;
        for d in *b..next {
            for h in hold.iter_mut() {
                let r = match h.0 {
                    Some(a) => p.r[a][d],
                    None => p.rf[d] / 252.0,
                };
                h.1 *= 1.0 + r;
            }
            let now: f64 = hold.iter().map(|h| h.1).sum();
            // The rebalance cost lands on the year's first day.
            sim.daily
                .push(if prev > 0.0 { now / prev - 1.0 } else { 0.0 });
            prev = now;
        }
        sim.years.push(if start_value > 0.0 {
            prev / start_value - 1.0
        } else {
            0.0
        });
    }
    sim
}

/// One method on one path.
#[derive(Debug, Clone, Copy, Default)]
pub struct PathResult {
    pub cagr: f64,
    pub sharpe: f64,
    pub max_dd: f64,
    /// Turnover per held year (the first buy included).
    pub turnover: f64,
    /// Held years whose net return beat the all-rules average's, and held years.
    pub wins: usize,
    pub years: usize,
    /// Sum over held years of (the year's net return - the all-rules average's).
    pub excess: f64,
}

/// Every method on one path: results in `ms` order, and how often each rule was held by each
/// method (rule index -> years held), for the pick tables.
pub fn run_path(
    p: &PathRets,
    ms: &[Method],
    cost: f64,
) -> (Vec<PathResult>, Vec<HashMap<usize, usize>>) {
    let sims: Vec<(Sim, Schedule)> = ms
        .iter()
        .map(|m| {
            let s = schedule(m, p);
            (simulate(p, &s, cost), s)
        })
        .collect();
    let base = ms
        .iter()
        .position(|m| m.rule == Rule::All)
        .map(|k| sims[k].0.years.clone());
    let from = schedule_start(p);
    let days = p.cal_days(from, p.days());
    let rf = &p.rf[from..];
    let mut out = Vec::new();
    let mut held = Vec::new();
    for (sim, sched) in &sims {
        let st = stats(&sim.daily, rf, days);
        let excess = base.as_ref().map_or(0.0, |b| {
            sim.years.iter().zip(b).map(|(x, y)| x - y).sum::<f64>()
        });
        let wins = base.as_ref().map_or(0, |b| {
            sim.years
                .iter()
                .zip(b)
                .filter(|(x, y)| **x > **y + 1e-12)
                .count()
        });
        out.push(PathResult {
            cagr: st.cagr,
            sharpe: st.sharpe,
            max_dd: st.max_dd,
            turnover: sim.turnover.iter().sum::<f64>() / sim.years.len().max(1) as f64,
            wins,
            years: sim.years.len(),
            excess,
        });
        let mut h: HashMap<usize, usize> = HashMap::new();
        for (_, v) in sched {
            for &i in v {
                *h.entry(i).or_default() += 1;
            }
        }
        held.push(h);
    }
    (out, held)
}

/// The first held day.
pub fn schedule_start(p: &PathRets) -> usize {
    let b = p.bounds();
    b[FIRST_YEAR.min(b.len() - 2)]
}

// ------------------------------------------------------------------ the run

/// One rule of the test (a generated rule as the lab runs it).
#[derive(Debug, Clone)]
pub struct WfRule {
    pub id: String,
    pub label: String,
    pub family: &'static str,
}

/// Every rule of `bm_backtest::generated_specs` (the rules `bm-lab generate` screened), in id
/// order.
pub fn rules() -> Vec<WfRule> {
    bm_backtest::generated_specs()
        .into_iter()
        .map(|s| {
            let id = s.id();
            WfRule {
                family: bm_blend::family(&id),
                label: s.label(),
                id,
            }
        })
        .collect()
}

/// Indices of the survivors in `rules`: by id when the label still matches, else by label (in
/// case the generator renumbered its rules since `survivors.csv` was written).
pub fn survivor_columns(surv: &[Survivor], rules: &[WfRule]) -> Result<Vec<usize>, String> {
    surv.iter()
        .map(|s| {
            rules
                .iter()
                .position(|r| r.id == s.id && r.label == s.label)
                .or_else(|| rules.iter().position(|r| r.label == s.label))
                .ok_or_else(|| {
                    format!(
                        "survivor {} ({}) is not among the generated rules",
                        s.id, s.label
                    )
                })
        })
        .collect()
}

/// `f(0..n)` on `threads` threads, results in index order.
fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let r = f(k);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((k, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Every rule, then SPY, QQQ and the [`CONSENSUS`] rules, on the chained path of `seed`.
pub fn path_returns(
    seed: u64,
    rules: &[WfRule],
    threads: usize,
) -> (PathRets, Vec<Option<String>>) {
    let defs: Vec<RowDef> = rules
        .iter()
        .map(|r| RowDef {
            id: r.id.clone(),
            name: r.label.clone(),
            kind: "rule",
            item: Item::Rule(r.id.clone()),
            app: true,
            how: r.label.clone(),
        })
        .chain(["SPY", "QQQ"].iter().map(|s| RowDef {
            id: format!("hold-{}", s.to_lowercase()),
            name: format!("hold {s}"),
            kind: "reference",
            item: Item::Hold(s.to_string()),
            app: true,
            how: format!("buy and hold {s}"),
        }))
        .chain(CONSENSUS.iter().map(|id| RowDef {
            id: (*id).to_string(),
            name: (*id).to_string(),
            kind: "reference",
            item: Item::Rule((*id).to_string()),
            app: true,
            how: format!("the catalog rule {id}"),
        }))
        .collect();
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for d in &defs {
        for s in d.symbols() {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let c = chain(seed);
    let w: World = generate(&c.scenario, seed, &need);
    let rf_all = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let n_days = w.t.len() - 1 - w.start;
    let res = parallel(defs.len(), threads, |k| {
        equity(&defs[k], &w, &index).map(|(eq, _)| returns(&eq, w.start))
    });
    let mut r = Vec::with_capacity(defs.len());
    let mut ok = Vec::with_capacity(defs.len());
    let mut errors = Vec::with_capacity(defs.len());
    for x in res {
        match x {
            Ok(v) if v.len() == n_days => {
                r.push(v);
                ok.push(true);
                errors.push(None);
            }
            Ok(v) => {
                r.push(vec![0.0; n_days]);
                ok.push(false);
                errors.push(Some(format!("{} days, want {n_days}", v.len())));
            }
            Err(e) => {
                r.push(vec![0.0; n_days]);
                ok.push(false);
                errors.push(Some(e));
            }
        }
    }
    (
        PathRets {
            seed,
            r,
            rf: rf_all[w.start..w.t.len() - 1].to_vec(),
            t: w.t[w.start..].to_vec(),
            n_rules: rules.len(),
            ok,
            family: rules.iter().map(|r| r.family).collect(),
        },
        errors,
    )
}

/// One method over every path.
#[derive(Debug, Clone, Default)]
pub struct MethodAgg {
    pub runs: Vec<(u64, PathResult)>,
}

impl MethodAgg {
    fn col(&self, f: impl Fn(&PathResult) -> f64) -> Vec<f64> {
        self.runs.iter().map(|r| f(&r.1)).collect()
    }
    pub fn cagr_median(&self) -> f64 {
        quantile(&self.col(|r| r.cagr), 0.5)
    }
    pub fn cagr_p10(&self) -> f64 {
        quantile(&self.col(|r| r.cagr), 0.10)
    }
    pub fn sharpe_median(&self) -> f64 {
        quantile(&self.col(|r| r.sharpe), 0.5)
    }
    pub fn worst_dd(&self) -> f64 {
        self.runs
            .iter()
            .map(|r| r.1.max_dd)
            .fold(f64::NAN, f64::max)
    }
    pub fn dd_median(&self) -> f64 {
        quantile(&self.col(|r| r.max_dd), 0.5)
    }
    pub fn blowups(&self) -> usize {
        self.runs.iter().filter(|r| r.1.max_dd >= BLOWUP_DD).count()
    }
    pub fn turnover(&self) -> f64 {
        quantile(&self.col(|r| r.turnover), 0.5)
    }
    pub fn wins(&self) -> usize {
        self.runs.iter().map(|r| r.1.wins).sum()
    }
    pub fn years(&self) -> usize {
        self.runs.iter().map(|r| r.1.years).sum()
    }
    /// Mean over held path-years of the year's net return minus the all-rules average's.
    pub fn excess(&self) -> f64 {
        let y = self.years();
        if y == 0 {
            f64::NAN
        } else {
            self.runs.iter().map(|r| r.1.excess).sum::<f64>() / y as f64
        }
    }
    /// Share of held years that beat the all-rules average.
    pub fn skill(&self) -> f64 {
        let y = self.years();
        if y == 0 {
            f64::NAN
        } else {
            self.wins() as f64 / y as f64
        }
    }
}

/// The whole study.
pub struct WfStudy {
    pub rules: Vec<WfRule>,
    pub methods: Vec<Method>,
    pub aggs: Vec<MethodAgg>,
    /// Per method: rule index -> years held over every path.
    pub held: Vec<HashMap<usize, usize>>,
    /// Survivor columns (the static-50 members), in `survivors.csv` order.
    pub survivors: Vec<usize>,
    pub first: u64,
    pub seeds: u64,
    /// Held years per path (the same on every path).
    pub years_held: usize,
    /// Rule runs that failed, and the first failure.
    pub errors: usize,
    pub first_error: Option<String>,
    pub secs: f64,
}

pub fn study(
    rules: Vec<WfRule>,
    survivors: Vec<usize>,
    first: u64,
    seeds: u64,
    threads: usize,
) -> Result<WfStudy, String> {
    let clock = Instant::now();
    let n = rules.len();
    if n == 0 {
        return Err("no generated rules".into());
    }
    let top: Vec<usize> = survivors.iter().take(STATIC_TOP).copied().collect();
    let cons: Vec<usize> = (0..CONSENSUS.len()).map(|k| n + 2 + k).collect();
    let ms = methods(n, n + 1, &top, &survivors, &cons);
    let mut aggs = vec![MethodAgg::default(); ms.len()];
    let mut held: Vec<HashMap<usize, usize>> = vec![HashMap::new(); ms.len()];
    let (mut errors, mut first_error, mut years_held) = (0, None, 0);
    for seed in first..first + seeds {
        let t0 = Instant::now();
        let (p, errs) = path_returns(seed, &rules, threads);
        for (k, e) in errs.into_iter().enumerate() {
            if let Some(e) = e {
                errors += 1;
                let name = if k < n {
                    rules[k].id.clone()
                } else {
                    ["SPY", "QQQ"]
                        .iter()
                        .chain(&CONSENSUS)
                        .nth(k - n)
                        .map_or_else(String::new, |s| s.to_string())
                };
                first_error.get_or_insert(format!("{name} on seed {seed}: {e}"));
            }
        }
        if !p.ok[n] || !p.ok[n + 1] {
            return Err(format!("buy-and-hold SPY or QQQ failed on seed {seed}"));
        }
        if let Some(k) = cons.iter().position(|&c| !p.ok[c]) {
            return Err(format!("{} failed on seed {seed}", CONSENSUS[k]));
        }
        let ran = (0..n).filter(|&i| p.ok[i]).count();
        let (res, h) = run_path(&p, &ms, COST);
        years_held = res.first().map_or(0, |r| r.years);
        for (k, r) in res.into_iter().enumerate() {
            aggs[k].runs.push((seed, r));
        }
        for (k, m) in h.into_iter().enumerate() {
            for (i, c) in m {
                *held[k].entry(i).or_default() += c;
            }
        }
        eprintln!(
            "generate --walk-forward: seed {seed} done ({ran} of {n} rules ran, {:.0} s, {:.0} s in all)",
            t0.elapsed().as_secs_f64(),
            clock.elapsed().as_secs_f64()
        );
    }
    Ok(WfStudy {
        rules,
        methods: ms,
        aggs,
        held,
        survivors,
        first,
        seeds,
        years_held,
        errors,
        first_error,
        secs: clock.elapsed().as_secs_f64(),
    })
}

// ------------------------------------------------------------------ outputs

pub const CSV_COLUMNS: [&str; 17] = [
    "scope",
    "method",
    "kind",
    "paths",
    "years",
    "cagr_median",
    "cagr_p10",
    "sharpe_median",
    "worst_dd",
    "dd_median",
    "blowups",
    "turnover_per_year",
    "skill_wins",
    "skill",
    "excess_vs_all",
    "survivor_share",
    "about",
];

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Share of the years-held of a method that went to survivors.
fn survivor_share(st: &WfStudy, k: usize) -> f64 {
    let h = &st.held[k];
    let tot: usize = h
        .iter()
        .filter(|(i, _)| **i < st.rules.len())
        .map(|x| x.1)
        .sum();
    if tot == 0 {
        return f64::NAN;
    }
    let s: usize = h
        .iter()
        .filter(|(i, _)| st.survivors.contains(i))
        .map(|x| x.1)
        .sum();
    s as f64 / tot as f64
}

/// `walkforward.csv`: one `all` row per method (over every path), then one row per method and
/// path (`scope` = the seed; one path, so median and p10 are that path's value).
pub fn csv(st: &WfStudy) -> String {
    let mut s = format!(
        "# SYNTHETIC scenarios: walk-forward selection of the generated rules (bm-lab generate --walk-forward). SYNTHETIC: generated prices, not market data. {} chained 20-year paths, seeds {}-{}; each year from the third, rules scored on the trailing {LOOKBACK_YEARS} years only and held at equal weight for the next year; {} bps per unit of turnover. skill = share of held years beating the all-rules average.\n",
        st.seeds,
        st.first,
        st.first + st.seeds - 1,
        COST * 10_000.0
    );
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let row = |s: &mut String, scope: String, k: usize, a: &MethodAgg, share: f64| {
        let m = &st.methods[k];
        let cells = [
            scope,
            m.id.clone(),
            m.kind.to_string(),
            a.runs.len().to_string(),
            a.years().to_string(),
            f4(a.cagr_median()),
            f4(a.cagr_p10()),
            f4(a.sharpe_median()),
            f4(a.worst_dd()),
            f4(a.dd_median()),
            a.blowups().to_string(),
            f4(a.turnover()),
            a.wins().to_string(),
            if m.rule == Rule::All {
                String::new()
            } else {
                f4(a.skill())
            },
            if m.rule == Rule::All {
                String::new()
            } else {
                f4(a.excess())
            },
            f4(share),
            csv_field(&m.about),
        ];
        s.push_str(&cells.join(","));
        s.push('\n');
    };
    for (k, a) in st.aggs.iter().enumerate() {
        row(&mut s, "all".into(), k, a, survivor_share(st, k));
    }
    for (k, a) in st.aggs.iter().enumerate() {
        for run in &a.runs {
            let one = MethodAgg { runs: vec![*run] };
            row(&mut s, run.0.to_string(), k, &one, f64::NAN);
        }
    }
    s
}

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn share(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn share1(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn pp(x: f64) -> String {
    if x.is_finite() {
        format!("{:+.1} pt", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn find(st: &WfStudy, id: &str) -> Option<usize> {
    st.methods.iter().position(|m| m.id == id)
}

pub fn markdown(st: &WfStudy, command: &str) -> String {
    let mut md = String::new();
    let n = st.rules.len();
    let last = st.first + st.seeds - 1;
    let _ = writeln!(
        md,
        "# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)\n"
    );
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the two years before it on the same path. The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).\n");
    let _ = writeln!(md, "Command: `{command}` ({:.0} s)\n", st.secs);

    let _ = writeln!(
        md,
        "## Setup (SYNTHETIC scenarios, fixed before the first run)\n"
    );
    let _ = writeln!(md, "- **Paths**: {} chained-regime paths, seeds {}-{last} (`chained_regimes`, the generator of `robust.md`; {} years of regimes after the warm-up). No earlier run used these seeds (`generate` uses 1 and up and 1001 and up, `--robust` {}-{}).", st.seeds, st.first, CHAIN_YEARS, CHAIN_SEED, CHAIN_SEED + CHAIN_SEEDS - 1);
    let _ = writeln!(md, "- **Rules**: all {n} rules of the first generator (`gen_0001` to `gen_{n:04}`, the first {n} of `bm_backtest::generated_specs`, the rules `bm-lab generate` screened), no reduction; each runs once over each whole path (from the first trading bar, as in `robust.md`) and its daily returns are kept in memory. A rule whose run fails on a path is never picked or averaged there ({} failed runs{}).", st.errors, st.first_error.as_ref().map_or(String::new(), |e| format!("; first: {e}")));
    let _ = writeln!(md, "- **Years**: {YEAR}-bar years from the first trading bar, the last one running to the end of the path. The first {LOOKBACK_YEARS} years are history only; years {} to the end are held ({} held years per path, {} path-years in all).", FIRST_YEAR + 1, st.years_held, st.years_held as u64 * st.seeds);
    let _ = writeln!(md, "- **Scores** at each year's start, from the trailing {LOOKBACK_YEARS} years only: `sharpe` is the Sharpe over the cash yield; `sharpe-dd` is that Sharpe minus {DD_PENALTY} x the window's max drawdown. A rule with a flat window scores 0 (cash). Ties go to the lower rule id.");
    let _ = writeln!(md, "- **Picks**: the top 1, 5, 10 and 20; `family-{FAMILY_TOP}` the best rule of each entry family (momentum, trend, breakout, mean reversion, rotation); `decor-{DECOR}` greedy from the top {DECOR_POOL}: the best rule, then repeatedly the one with the lowest mean trailing daily-return correlation to those picked (`generated_blends::decorrelated`). Picks are held at equal weight for the year.");
    let _ = writeln!(md, "- **References**, on the same held years, paths, yearly rebalance and costs: buy-and-hold SPY and QQQ; the consensus catalog rules {} (each one rule: QQQ exposure set by the share of a fixed panel, every distinct entry x filter pair of the generated rules on QQQ shares, that is long; chosen by rule, not by results); `static-top-{STATIC_TOP}` (the gen-top-{STATIC_TOP} members, the first {STATIC_TOP} rows of `survivors.csv`) and `static-{}` (all survivors), fixed: chosen with hindsight on the paths of `bm-lab generate`, so not a fair walk-forward rival but the yardstick the walk-forward picks have to beat; `all-rules`, every rule that ran at equal weight.", CONSENSUS.map(|c| format!("`{c}`")).join(", "), st.survivors.len());
    let _ = writeln!(md, "- **Costs**: between rebalances each holding drifts with its own returns; at each rebalance the set trades back to equal weights at {} bps per unit of turnover (sum of absolute weight changes: the first buy from cash is 1, a full switch 2). Rule returns already carry the backtest engine's own costs; the {} bps charge the switching between rules.", COST * 10_000.0, COST * 10_000.0);
    let _ = writeln!(md, "- **Columns**: over the held years of each path; **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median; **worst DD** the deepest drawdown of any path; a **blow-up** a path with a drawdown of 75% or more; **turnover** per held year (median over paths, the first buy included); **skill** the share of held path-years whose net return beat the all-rules average's that year (50% is a coin flip); **excess** the mean over held path-years of the year's net return minus the all-rules average's, in percentage points; **survivor share** the share of held rule-years that went to one of the {} survivors.\n", st.survivors.len());

    // ---- summary
    let _ = writeln!(md, "## Summary (SYNTHETIC scenarios)\n");
    let line = |k: usize| {
        let a = &st.aggs[k];
        format!(
            "`{}` CAGR median {} / p10 {}, Sharpe {}, worst DD {}, {} blow-ups",
            st.methods[k].id,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            a.blowups()
        )
    };
    let wf: Vec<usize> = (0..st.methods.len())
        .filter(|&k| st.methods[k].kind == "walk-forward")
        .collect();
    let all = find(st, "all-rules");
    let spy = find(st, "hold-spy");
    let stat = find(st, &format!("static-top-{STATIC_TOP}"));
    for k in [
        spy,
        find(st, "hold-qqq"),
        all,
        stat,
        find(st, &format!("static-{}", st.survivors.len())),
    ]
    .into_iter()
    .flatten()
    {
        let _ = writeln!(md, "- Reference: {}.", line(k));
    }
    for k in CONSENSUS.iter().filter_map(|c| find(st, c)) {
        let a = &st.aggs[k];
        let _ = writeln!(md, "- Consensus rule: {}; beat the all-rules average in {} of held path-years ({} a year).", line(k), share1(a.skill()), pp(a.excess()));
    }
    if let Some(best) = wf.iter().copied().max_by(|a, b| {
        st.aggs[*a]
            .cagr_p10()
            .total_cmp(&st.aggs[*b].cagr_p10())
            .then(b.cmp(a))
    }) {
        let _ = writeln!(
            md,
            "- Best walk-forward method by CAGR p10: {}.",
            line(best)
        );
    }
    if let Some(best) = wf.iter().copied().max_by(|a, b| {
        st.aggs[*a]
            .sharpe_median()
            .total_cmp(&st.aggs[*b].sharpe_median())
            .then(b.cmp(a))
    }) {
        let _ = writeln!(
            md,
            "- Best walk-forward method by median Sharpe: {}.",
            line(best)
        );
    }
    let skills: Vec<f64> = wf.iter().map(|&k| st.aggs[k].skill()).collect();
    let above = skills.iter().filter(|s| **s > 0.5).count();
    let py = st.years_held as f64 * st.seeds as f64;
    let band = if py > 0.0 {
        1.96 * (0.25 / py).sqrt()
    } else {
        f64::NAN
    };
    let _ = writeln!(md, "- Selection skill: {above} of {} walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from {} to {} (median {}). A coin flip over {py:.0} path-years lands within 50% +/- {:.1} points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).", wf.len(), share1(quantile(&skills, 0.0)), share1(quantile(&skills, 1.0)), share1(quantile(&skills, 0.5)), band * 100.0);
    let ex: Vec<f64> = wf.iter().map(|&k| st.aggs[k].excess()).collect();
    let static_ex = stat.map_or("n/a".to_string(), |k| pp(st.aggs[k].excess()));
    let _ = writeln!(md, "- Mean yearly return over the all-rules average, walk-forward methods: {} to {} (median {}); the static gen-top-{STATIC_TOP}, picked with hindsight: {static_ex}. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.", pp(quantile(&ex, 0.0)), pp(quantile(&ex, 1.0)), pp(quantile(&ex, 0.5)));
    let shares: Vec<f64> = wf.iter().map(|&k| survivor_share(st, k)).collect();
    let _ = writeln!(md, "- Survivors among the picks: the walk-forward methods put {} to {} of their rule-years in the {} survivors, against {} if rules were drawn at random.", share(quantile(&shares, 0.0)), share(quantile(&shares, 1.0)), st.survivors.len(), share1(st.survivors.len() as f64 / n.max(1) as f64));
    let cmp = |r: Option<usize>, name: &str| -> String {
        let Some(r) = r else { return String::new() };
        let ra = &st.aggs[r];
        let p10 = wf
            .iter()
            .filter(|&&k| st.aggs[k].cagr_p10() > ra.cagr_p10())
            .count();
        let medc = wf
            .iter()
            .filter(|&&k| st.aggs[k].cagr_median() > ra.cagr_median())
            .count();
        let shp = wf
            .iter()
            .filter(|&&k| st.aggs[k].sharpe_median() > ra.sharpe_median())
            .count();
        let dd = wf
            .iter()
            .filter(|&&k| st.aggs[k].worst_dd() < ra.worst_dd())
            .count();
        format!("- Against {name}, of {} walk-forward methods: {p10} have a higher CAGR p10, {medc} a higher median CAGR, {shp} a higher median Sharpe, {dd} a shallower worst drawdown.", wf.len())
    };
    for (r, name) in [
        (spy, "hold SPY"),
        (find(st, "hold-qqq"), "hold QQQ"),
        (stat, "the static gen-top-10 (hindsight)"),
        (all, "the all-rules average"),
    ] {
        let l = cmp(r, name);
        if !l.is_empty() {
            let _ = writeln!(md, "{l}");
        }
    }
    let _ = writeln!(md);

    // ---- table
    let _ = writeln!(
        md,
        "## Methods (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |");
    let _ = writeln!(
        md,
        "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for (k, m) in st.methods.iter().enumerate() {
        let a = &st.aggs[k];
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {:.2} | {} | {} | {} |",
            m.id,
            m.kind,
            m.about,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            pct(-a.dd_median()),
            a.blowups(),
            a.turnover(),
            if m.rule == Rule::All {
                "-".into()
            } else {
                share1(a.skill())
            },
            if m.rule == Rule::All {
                "-".into()
            } else {
                pp(a.excess())
            },
            share(survivor_share(st, k)),
        );
    }
    let _ = writeln!(md);

    // ---- what the walk-forward picks held
    for id in ["wf-sharpe-top-10", "wf-sharpe-dd-top-10"] {
        let Some(k) = find(st, id) else { continue };
        let mut v: Vec<(usize, usize)> = st.held[k]
            .iter()
            .filter(|(i, _)| **i < st.rules.len())
            .map(|(i, c)| (*i, *c))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let total: usize = v.iter().map(|x| x.1).sum();
        let _ = writeln!(md, "## Most held by `{id}` (SYNTHETIC scenarios)\n");
        let _ = writeln!(md, "{} distinct rules held over {} rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).\n", v.len(), total);
        let _ = writeln!(md, "| id | rule | family | years held | share | survivor |");
        let _ = writeln!(md, "|---|---|---|---:|---:|---:|");
        for (i, c) in v.iter().take(10) {
            let r = &st.rules[*i];
            let surv = st
                .survivors
                .iter()
                .position(|s| s == i)
                .map_or("-".to_string(), |p| format!("#{}", p + 1));
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} | {} | {} |",
                r.id,
                cut(&md_label(&r.label), 80),
                r.family,
                c,
                share1(*c as f64 / total.max(1) as f64),
                surv
            );
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "## Notes\n");
    let _ = writeln!(md, "- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.");
    let _ = writeln!(md, "- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.");
    let _ = writeln!(md, "- Every setting (seeds, two-year lookback, scores, picks, {} bps) was fixed before the first run; nothing was tuned on these paths. Per-path rows are in `walkforward.csv` (`scope` = seed).", COST * 10_000.0);
    md
}

// ------------------------------------------------------------------ main

pub fn main(
    out: &Path,
    chart: &Path,
    first: u64,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    let path = out.join("survivors.csv");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let surv = read_survivors(&text)?;
    let rules = rules();
    let cols = survivor_columns(&surv, &rules)?;
    eprintln!(
        "generate --walk-forward: {} rules x {seeds} chained paths from seed {first}, {threads} threads",
        rules.len()
    );
    let mut st = study(rules, cols, first, seeds, threads)?;
    st.secs = clock.elapsed().as_secs_f64();
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&st);
    write(&out.join("walkforward.csv"), &text)?;
    write(&out.join("walkforward.md"), &markdown(&st, command))?;
    let src = out.join("walkforward.csv").display().to_string();
    let svg = crate::wf_charts::walkforward_chart(&text, &src)?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    for (k, m) in st.methods.iter().enumerate() {
        let a = &st.aggs[k];
        println!(
            "{:<24} CAGR median {:>6} p10 {:>6} Sharpe {:>5} worst DD {:>5} blow-ups {:>2} turnover {:.2} skill {} (SYNTHETIC)",
            m.id,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            a.blowups(),
            a.turnover(),
            if m.rule == Rule::All {
                "-".into()
            } else {
                share(a.skill())
            }
        );
    }
    eprintln!(
        "wrote {}/{{walkforward.csv,walkforward.md}} and {} in {:.0} s",
        out.display(),
        chart.display(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic pseudo-random path: `n` rules plus seven reference assets (SPY, QQQ and
    /// the five consensus rules), `years` years.
    fn fake(n: usize, years: usize, seed: u64) -> PathRets {
        let days = years * YEAR + 30;
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64 - 0.5
        };
        let fams = [
            "momentum",
            "trend",
            "breakout",
            "mean reversion",
            "rotation",
        ];
        let r: Vec<Vec<f64>> = (0..n + 7)
            .map(|i| {
                // Each rule has its own drift that changes every year, so picks move.
                let drifts: Vec<f64> = (0..=years).map(|_| next() * 0.002).collect();
                (0..days)
                    .map(|d| drifts[d / YEAR] + next() * 0.02 * (1.0 + (i % 3) as f64 * 0.5))
                    .collect()
            })
            .collect();
        PathRets {
            seed,
            r,
            rf: vec![0.02; days],
            t: (0..=days as i64).map(|d| d * 86_400 * 365 / 252).collect(),
            n_rules: n,
            ok: vec![true; n + 7],
            family: (0..n).map(|i| fams[i % 5]).collect(),
        }
    }

    fn all_methods(n: usize) -> Vec<Method> {
        methods(
            n,
            n + 1,
            &[0, 1, 2],
            &[0, 1, 2, 3, 4, 5],
            &[n + 2, n + 3, n + 4, n + 5, n + 6],
        )
    }

    #[test]
    fn settings_are_fresh_seeds_and_the_pre_registered_methods() {
        // No overlap with generate's seeds (1.., 1001..) or --robust's chained seeds.
        const { assert!(WF_SEED >= CHAIN_SEED + CHAIN_SEEDS) };
        const { assert!(WF_SEED > 1000 + 100) };
        let ids: Vec<String> = all_methods(30).iter().map(|m| m.id.clone()).collect();
        for id in [
            "wf-sharpe-top-1",
            "wf-sharpe-top-5",
            "wf-sharpe-top-10",
            "wf-sharpe-top-20",
            "wf-sharpe-family-5",
            "wf-sharpe-decor-8",
            "wf-sharpe-dd-top-1",
            "wf-sharpe-dd-decor-8",
            "hold-spy",
            "hold-qqq",
            "static-top-10",
            "static-6",
            "all-rules",
            "consensus_trend",
            "consensus_lev",
            "consensus_calls",
            "consensus_lev_braked",
            "consensus_slow",
        ] {
            assert!(ids.iter().any(|x| x == id), "{id}");
        }
        assert_eq!(ids.len(), 22);
        // Without consensus columns the pre-registered 17 are unchanged.
        assert_eq!(methods(30, 31, &[0], &[0, 1], &[]).len(), 17);
    }

    #[test]
    fn picks_are_deterministic_and_well_formed() {
        let p = fake(40, 6, 7);
        let ms = all_methods(40);
        let a = run_path(&p, &ms, COST);
        let b = run_path(&p, &ms, COST);
        for (x, y) in a.0.iter().zip(&b.0) {
            assert_eq!(x.cagr.to_bits(), y.cagr.to_bits());
            assert_eq!(x.sharpe.to_bits(), y.sharpe.to_bits());
            assert_eq!(x.wins, y.wins);
        }
        assert_eq!(a.1, b.1);
        let bounds = p.bounds();
        assert_eq!(bounds.len(), 7);
        assert_eq!(*bounds.last().unwrap(), p.days());
        for m in &ms {
            let s = schedule(m, &p);
            // Rebalance at the start of years 3..6.
            assert_eq!(
                s.iter().map(|x| x.0).collect::<Vec<_>>(),
                bounds[FIRST_YEAR..6]
            );
            for (_, held) in &s {
                match &m.rule {
                    Rule::Pick(_, PickKind::Top(k)) => assert_eq!(held.len(), *k),
                    Rule::Pick(_, PickKind::Family) => {
                        assert_eq!(held.len(), FAMILY_TOP);
                        let mut f: Vec<&str> = held.iter().map(|&i| p.family[i]).collect();
                        f.sort();
                        f.dedup();
                        assert_eq!(f.len(), FAMILY_TOP);
                    }
                    Rule::Pick(_, PickKind::Decor) => {
                        assert_eq!(held.len(), DECOR);
                        let mut h = held.clone();
                        h.sort();
                        h.dedup();
                        assert_eq!(h.len(), DECOR);
                    }
                    Rule::All => assert_eq!(held.len(), 40),
                    Rule::Fixed(v) => assert_eq!(held, v),
                }
                // Picks are rules, never the reference assets.
                if matches!(m.rule, Rule::Pick(..)) {
                    assert!(held.iter().all(|&i| i < 40));
                }
            }
        }
        // A rule that failed is never picked or averaged.
        let mut q = p.clone();
        let best = ranking(&q, bounds[FIRST_YEAR], ScoreKind::Sharpe)[0];
        q.ok[best] = false;
        for m in &ms {
            if matches!(m.rule, Rule::Pick(..) | Rule::All) {
                assert!(schedule(m, &q).iter().all(|(_, h)| !h.contains(&best)));
            }
        }
    }

    #[test]
    fn picks_never_look_ahead() {
        let p = fake(40, 6, 11);
        let ms = all_methods(40);
        let bounds = p.bounds();
        let mut changed_later = false;
        for (k, &b) in bounds.iter().enumerate().take(6).skip(FIRST_YEAR) {
            // Scramble every return from day b on (the future of the pick at b).
            let mut q = p.clone();
            for (i, col) in q.r.iter_mut().enumerate() {
                for (d, x) in col.iter_mut().enumerate().skip(b) {
                    *x = -3.0 * *x + 0.01 * (((i * 31 + d * 7) % 13) as f64 - 6.0) / 6.0;
                }
            }
            for rf in q.rf.iter_mut().skip(b) {
                *rf = 0.5;
            }
            for m in &ms {
                let (a, c) = (schedule(m, &p), schedule(m, &q));
                let upto = k - FIRST_YEAR;
                assert_eq!(a[..=upto], c[..=upto], "{} at year {k}", m.id);
                if a[upto + 1..] != c[upto + 1..] {
                    changed_later = true;
                }
            }
        }
        // The test can see a change: scrambling the past does move later picks.
        assert!(changed_later);
    }

    #[test]
    fn costs_are_charged_on_turnover() {
        // Flat assets: only costs move the value.
        let mut p = fake(4, 6, 3);
        for col in p.r.iter_mut() {
            col.iter_mut().for_each(|x| *x = 0.0);
        }
        let b = p.bounds();
        // Hold asset 0, then switch fully to 1 each year: turnover 1 then 2, 2, 2.
        let sched: Vec<(usize, Vec<usize>)> = (FIRST_YEAR..6)
            .map(|y| (b[y], vec![if y % 2 == 0 { 0 } else { 1 }]))
            .collect();
        let s = simulate(&p, &sched, COST);
        assert_eq!(s.turnover, [1.0, 2.0, 2.0, 2.0]);
        let value: f64 = s.daily.iter().map(|r| 1.0 + r).product();
        let want = (1.0 - COST) * (1.0 - 2.0 * COST).powi(3);
        assert!((value - want).abs() < 1e-12, "{value} vs {want}");
        assert_eq!(s.daily.len(), p.days() - b[FIRST_YEAR]);
        // A fixed set pays once (drift back to equal weight costs nothing when flat).
        let fixed: Vec<(usize, Vec<usize>)> =
            (FIRST_YEAR..6).map(|y| (b[y], vec![0, 1, 2])).collect();
        let f = simulate(&p, &fixed, COST);
        assert_eq!(f.turnover[0], 1.0);
        assert!(f.turnover[1..].iter().all(|t| t.abs() < 1e-12));
        // Without costs the switching set keeps its value; with them it loses exactly the charge.
        let free = simulate(&p, &sched, 0.0);
        assert!(free.daily.iter().all(|r| r.abs() < 1e-15));
        // On a real path, a costed method never beats its cost-free twin.
        let q = fake(40, 6, 5);
        for m in all_methods(40) {
            let s = schedule(&m, &q);
            let net: f64 = simulate(&q, &s, COST)
                .daily
                .iter()
                .map(|r| 1.0 + r)
                .product();
            let gross: f64 = simulate(&q, &s, 0.0)
                .daily
                .iter()
                .map(|r| 1.0 + r)
                .product();
            assert!(net < gross, "{}", m.id);
        }
    }

    #[test]
    fn drift_and_turnover_follow_weights() {
        // Asset 0 doubles over the first held year, asset 1 is flat: weights drift to 2/3, 1/3,
        // so trading back to 1/2, 1/2 is 1/6 + 1/6 = 1/3 of turnover.
        let mut p = fake(2, 4, 1);
        for col in p.r.iter_mut() {
            col.iter_mut().for_each(|x| *x = 0.0);
        }
        let b = p.bounds();
        p.r[0][b[FIRST_YEAR]] = 1.0;
        let sched = vec![(b[2], vec![0, 1]), (b[3], vec![0, 1])];
        let s = simulate(&p, &sched, COST);
        assert!((s.turnover[1] - 1.0 / 3.0).abs() < 1e-12);
        assert!((s.years[0] - (1.5 * (1.0 - COST) - 1.0)).abs() < 1e-12);
    }

    #[test]
    fn returns_handle_gaps_and_ruin() {
        let eq = [1.0, 1.1, f64::NAN, 1.21, 0.0, 0.5];
        let r = returns(&eq, 0);
        assert_eq!(r.len(), 5);
        assert!((r[0] - 0.1).abs() < 1e-12);
        assert_eq!(r[1], 0.0);
        assert!((r[2] - 0.1).abs() < 1e-12);
        assert_eq!(r[3], -1.0);
        assert_eq!(r[4], 0.0);
    }

    #[test]
    fn csv_and_markdown_are_labelled() {
        let rules: Vec<WfRule> = (0..40)
            .map(|i| WfRule {
                id: format!("gen_{:04}", i + 1),
                label: format!("rule {i} | a | b | c | d"),
                family: [
                    "momentum",
                    "trend",
                    "breakout",
                    "mean reversion",
                    "rotation",
                ][i % 5],
            })
            .collect();
        let survivors = vec![0, 1, 2, 3, 4, 5];
        let ms = methods(40, 41, &survivors[..3], &survivors, &[42, 43, 44]);
        let mut aggs = vec![MethodAgg::default(); ms.len()];
        let mut held = vec![HashMap::new(); ms.len()];
        for seed in 0..3 {
            let p = fake(40, 6, seed + 20);
            let (res, h) = run_path(&p, &ms, COST);
            for (k, r) in res.into_iter().enumerate() {
                aggs[k].runs.push((7001 + seed, r));
            }
            for (k, m) in h.into_iter().enumerate() {
                for (i, c) in m {
                    *held[k].entry(i).or_default() += c;
                }
            }
        }
        let st = WfStudy {
            rules,
            methods: ms,
            aggs,
            held,
            survivors,
            first: 7001,
            seeds: 3,
            years_held: 4,
            errors: 0,
            first_error: None,
            secs: 1.0,
        };
        let c = csv(&st);
        assert!(c.starts_with("# SYNTHETIC"));
        assert_eq!(c.lines().nth(1).unwrap(), CSV_COLUMNS.join(","));
        assert_eq!(c.lines().count(), 2 + 20 + 20 * 3);
        assert!(c.lines().all(|l| !l.contains("NaN")));
        let md = markdown(&st, "bm-lab generate --walk-forward");
        assert!(md.contains("SYNTHETIC scenarios, not market data"));
        assert!(md.contains("`wf-sharpe-top-10`"));
        assert!(md.contains("seeds 7001-7003"));
        assert!(md.contains("Consensus rule: `consensus_lev`"));
        let svg = crate::wf_charts::walkforward_chart(&c, "walkforward.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
    }

    #[test]
    fn every_generated_rule_resolves_with_a_family() {
        let r = rules();
        let n = bm_backtest::generated_specs().len();
        assert_eq!(r.len(), n);
        assert_eq!(r[n - 1].id, format!("gen_{n:04}"));
        assert!(r.iter().all(|x| x.family != "other"));
        // The survivors in survivors.csv map onto the rules.
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/lab/generated/survivors.csv"),
        );
        if let Ok(text) = text {
            let surv = read_survivors(&text).unwrap();
            let cols = survivor_columns(&surv, &r).unwrap();
            assert_eq!(cols.len(), surv.len());
        }
    }
}
