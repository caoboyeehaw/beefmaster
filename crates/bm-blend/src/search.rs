//! Blend search: build allocating blends out of catalog strategies and rank them.
//!
//! Every candidate strategy runs once; candidate blends are then regime switches (trend filter
//! on the regime symbol, VIX ceiling) that hold 1 to `max_sleeves` of those strategies in
//! equal shares while risk is on, and cash or a defensive strategy while it is off. Blends are
//! chosen on the in-sample part of the window only (the first `is_frac`) and every result
//! also shows the out-of-sample part they never saw. Ranking on in-sample numbers and
//! reading the out-of-sample column is the honest way to use the table: a blend that only
//! shines in-sample was fitted to noise.
//!
//! `weightings` adds a dimension: besides equal shares, the risk-on strategies can be weighted
//! by inverse volatility, tilted to momentum or split equally per strategy family
//! ([`crate::WeightMode`], `family`: each family such as trend or calls gets the same money),
//! recomputed on `rebalance`. Each extra mode multiplies the blends tried, so the default is
//! equal only.
//!
//! The risk-on sets are every combination of 1 to `max_sleeves` candidates. A wide pool makes
//! that blow up (28 strategies, 4 at a time: 24,157 sets), so past [`MAX_SETS`] every set of
//! one or two strategies is kept and the larger ones are sampled at an even stride through
//! their enumeration order: deterministic, the same sets every run.
//!
//! Market signals add regime rules: `filter_sets` ANDs market-condition filters (VIX term
//! structure, credit, breadth, yield curve) into every trend/VIX rule, and `three_state` adds a
//! bull / neutral / bear switch on the risk-on score per trend filter (bull holds the risk-on
//! strategies, bear the risk-off side, neutral half of each). Every signal at a close reads bars
//! up to that close only. Both are off by default.
//!
//! `caps` (off by default) adds one more dimension: every blend is also tried with those
//! concentration caps on its risk-on strategies ([`crate::Caps`]: money per underlying symbol
//! and per sector), traded back to the capped split on `rebalance`.
//!
//! Risk off holds cash or a side of the [`defensive_pool`] (bonds, gold and commodities,
//! managed futures, credit/curve timing, diversified and defensive momentum, breadth, risk
//! parity): one strategy by default, or with `max_defensive` 2 or 3 every set of up to that many,
//! in equal shares and in inverse-volatility shares. Every risk-on set meets every risk-off side
//! once (a pair); past [`MAX_PAIRS`] pairs every pair of a one- or two-strategy set with cash or
//! a single defensive strategy is kept and the rest sampled at an even stride, so a wider
//! risk-off side never costs more than the old one-defensive search at its [`MAX_SETS`] cap
//! (when those pairs alone pass the cap, as with round 12's pool of 42, only singles with such
//! a side and twos with cash are always kept).
//!
//! `core_shares` (off by default) adds core-plus-satellite blends: that share of the money sits
//! in a diversifying core ([`core_sleeves`]: up to [`MAX_CORE`] defensive strategies, equal money
//! per family) in every state, the rest in the risk-on strategies (equal shares), and risk off
//! moves the rest to cash or into the core. The shares are traded back on `rebalance`, so the
//! core holds its share at every rebalance (caps, when on, trim the whole risk-on split).

use std::collections::HashMap;

use bm_backtest::{BacktestRequest, Metrics, StrategyCategory};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::alloc::{
    combine, is_off_id, regime_nodes, regime_nodes3, regime_nodes_full, set_caps,
    set_weighting_where, simulate, Choice, Decision, Frame, NodePlan, Plan, RegimeFilter,
    ThreeState,
};
use crate::caps::{exposures, Exposure};
use crate::{uses_puts, Blend, Cadence, Caps, SleeveSpec, Src, WeightMode, Weighting};

/// How candidates are ranked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Score {
    Sharpe,
    Cagr,
    /// Sharpe plus one point per 20% of CAGR: rewards return as much as smoothness.
    #[default]
    Aggressive,
}

impl Score {
    pub fn of(self, m: &Metrics) -> f64 {
        match self {
            Score::Sharpe => m.sharpe,
            Score::Cagr => m.cagr,
            Score::Aggressive => m.sharpe + m.cagr / 0.20,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "sharpe" => Some(Score::Sharpe),
            "cagr" => Some(Score::Cagr),
            "aggressive" => Some(Score::Aggressive),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct SearchSpec {
    /// Dates, costs and starting cash (strategy, symbols and params are ignored).
    pub request: BacktestRequest,
    /// Symbol the regime rules read (default SPY).
    pub regime: String,
    /// Strategies to combine (weights ignored). Empty = [`aggressive_pool`].
    pub candidates: Vec<SleeveSpec>,
    /// Defensive strategies to hold while risk is off, besides cash. Empty = [`defensive_pool`].
    pub defensive: Vec<SleeveSpec>,
    /// Most strategies held at once while risk is on (1..=4).
    pub max_sleeves: u32,
    /// Trend filters tried (days of the regime symbol's SMA; 0 = none).
    pub smas: Vec<u32>,
    /// VIX ceilings tried (0 = none).
    pub vix_max: Vec<f64>,
    /// In-sample share of the window (0.5..0.9).
    pub is_frac: f64,
    pub score: Score,
    /// Candidates whose in-sample max drawdown is deeper are dropped (0..1).
    pub max_drawdown: f64,
    /// Results to return.
    pub top: u32,
    /// Leave strategies that trade puts in (off by default).
    pub allow_puts: bool,
    /// Weightings tried for the risk-on strategies (empty = equal). `fixed` is `equal` here;
    /// the others only change blends of two or more strategies (`family` only blends with two
    /// or more families and two strategies sharing one, where it differs from `equal`).
    pub weightings: Vec<WeightMode>,
    /// Trailing days read by `inverse_vol` and `momentum`.
    pub lookback: u32,
    /// How often those weightings are recomputed and traded back to target.
    pub rebalance: Cadence,
    /// Market-condition filter sets tried with every trend/VIX rule (`[]` = no filter; an
    /// empty list = `[[]]`). Each set multiplies the rules tried.
    pub filter_sets: Vec<Vec<RegimeFilter>>,
    /// Also try a three-state rule (bull / neutral / bear on the risk-on score) per trend filter.
    pub three_state: bool,
    /// Three-state thresholds: bull at a score of `bull_at` or more, bear at `bear_at` or less.
    pub bull_at: u32,
    pub bear_at: u32,
    /// Also try every blend with these concentration caps on its risk-on strategies (`null` =
    /// off). Doubles the blends tried.
    #[ts(optional = nullable)]
    pub caps: Option<Caps>,
    /// Most defensive strategies in one risk-off side (1..=3, default 1). Sides of two or three
    /// are tried in equal and in inverse-volatility shares.
    pub max_defensive: u32,
    /// Core-plus-satellite shares tried (each 0.1..=0.9, at most 3; empty = off): that share in
    /// the diversifying core in every state, the rest in the risk-on strategies.
    pub core_shares: Vec<f64>,
    /// Crash filter (`null` = off): the app's `blend_search` runs the top ranked candidates (at
    /// most 20) through `bm-lab`'s synthetic stress scenarios (3 seeds each) and drops those
    /// whose worst scenario's median max drawdown is deeper than this (0..1). [`run`] ignores it.
    #[ts(optional = nullable)]
    pub max_stress_dd: Option<f64>,
    /// De-duplicate the risk-on candidates before enumerating sets (`null` = off): cluster
    /// them by the correlation of their daily returns before the split (the in-sample part;
    /// for a walk-forward, its first training window), at this average correlation (0.5..0.99,
    /// [`crate::cluster::CLUSTER_CORR`] is the usual one), and keep the member of each cluster
    /// with the highest in-sample Sharpe. Fewer near-copies, fewer sets to fit noise with.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub dedup_corr: Option<f64>,
}

impl Default for SearchSpec {
    fn default() -> Self {
        Self {
            request: BacktestRequest::default(),
            regime: "SPY".into(),
            candidates: Vec::new(),
            defensive: Vec::new(),
            max_sleeves: 3,
            smas: vec![0, 100, 200],
            vix_max: vec![0.0, 25.0, 30.0],
            is_frac: 0.7,
            score: Score::Aggressive,
            max_drawdown: 0.65,
            top: 20,
            allow_puts: false,
            weightings: vec![WeightMode::Equal],
            lookback: 63,
            rebalance: Cadence::Monthly,
            filter_sets: vec![vec![]],
            three_state: false,
            bull_at: 4,
            bear_at: 1,
            caps: None,
            max_defensive: 1,
            core_shares: Vec::new(),
            max_stress_dd: None,
            dedup_corr: None,
        }
    }
}

/// A regime rule the search tries.
#[derive(Debug, Clone, PartialEq)]
enum Rule {
    /// Risk on while above SMA(`sma`) (0 = no trend filter), the VIX is below `vix` (0 = none)
    /// and every filter holds.
    Two {
        sma: u32,
        vix: f64,
        filters: Vec<RegimeFilter>,
    },
    /// Bull / neutral / bear on the risk-on score with trend SMA(`sma`).
    Three { sma: u32 },
}

/// Regime state at a close: risk on / bull.
const ON: u8 = 0;
const NEUTRAL: u8 = 1;
/// Risk off / bear.
const OFF: u8 = 2;

fn three_state(spec: &SearchSpec) -> ThreeState {
    let bull_at = spec.bull_at.clamp(1, 4);
    ThreeState {
        bull_at,
        bear_at: spec.bear_at.min(bull_at - 1),
        neutral: Vec::new(),
    }
}

/// The rules a spec tries, in order: every trend x VIX x filter set, then the three-state rules.
fn rules_of(spec: &SearchSpec) -> Vec<Rule> {
    let mut rules: Vec<Rule> = Vec::new();
    let sets: Vec<Vec<RegimeFilter>> = if spec.filter_sets.is_empty() {
        vec![vec![]]
    } else {
        spec.filter_sets
            .iter()
            .map(|f| {
                let mut v: Vec<RegimeFilter> = Vec::new();
                for x in f {
                    if !v.contains(x) {
                        v.push(*x);
                    }
                }
                v
            })
            .collect()
    };
    for &sma in &spec.smas {
        for &vix in &spec.vix_max {
            for fs in &sets {
                let r = Rule::Two {
                    sma: sma.min(crate::MAX_PERIOD),
                    vix: vix.max(0.0),
                    filters: fs.clone(),
                };
                if !rules.contains(&r) {
                    rules.push(r);
                }
            }
        }
    }
    if rules.is_empty() {
        rules.push(Rule::Two {
            sma: 0,
            vix: 0.0,
            filters: Vec::new(),
        });
    }
    if spec.three_state {
        let smas = if spec.smas.is_empty() {
            vec![200]
        } else {
            spec.smas.clone()
        };
        for sma in smas {
            let r = Rule::Three {
                sma: if sma > 0 {
                    sma.clamp(2, crate::MAX_PERIOD)
                } else {
                    200
                },
            };
            if !rules.contains(&r) {
                rules.push(r);
            }
        }
    }
    rules
}

/// Most risk-on strategy sets a search tries (see the module notes on sampling).
pub const MAX_SETS: usize = 4_096;

/// Strategies of the pool that take the round-8 crash guard (`guard` param, see
/// `bm_backtest`'s `strategies/guard.rs`): they hold leveraged funds or concentrated baskets
/// outright and lost 75% or more in most synthetic crashes unguarded.
pub const GUARDED: [&str; 7] = [
    "daily_momentum",
    "breakout_runner",
    "high52_momentum",
    "momentum_calls",
    "lev_rotation",
    "lev_dual_momentum",
    "iv_rank_covered_call",
];

/// Aggressive building blocks with no puts: leveraged-ETF trend and momentum, breakouts,
/// concentrated trend followers, cross-sectional momentum, covered calls and long calls, and
/// the round-3 no-put strategies (leveraged rotation, dual momentum and dip buying, ATR
/// breakouts, crash-filtered sector momentum, accelerating momentum, leveraged seasonality,
/// IV-rank and momentum-faded covered calls, a trend call overlay), each on its defaults.
///
/// Round 9: each of the [`GUARDED`] strategies is in the pool twice, unguarded (its defaults,
/// in its old place) and with the crash guard on (`guard` = 1, market signals only), appended
/// after the 28 old entries. Both stay because the guard costs return in calm markets: the
/// in-sample ranking decides, and `SearchSpec::max_stress_dd` (the app's crash filter) then
/// drops the candidates that blow up in synthetic crashes. Appending keeps the old entries'
/// order (callers that take the first few get the same strategies). The wider pool (35) is
/// sampled past [`MAX_SETS`] like any other: three at a time it makes 7,175 sets, so every
/// set of one or two is kept and the threes are sampled evenly to 4,096 in all; the
/// (set, risk-off side) pairs stay capped at [`MAX_PAIRS`], so a default search tries at most
/// 4,096 sets (3,682 before, all of them) plus seven more single-strategy backtests. A set may
/// hold a strategy and its guarded twin; the ranking sorts that out like any overlap.
///
/// Round 12: the seven [`CRASH_AWARE`] strategies (round 11's leveraged rules with their own
/// trend gates, vol sizing and exits, and the call-only deep ITM LEAPS), each on its defaults,
/// appended after the 35, so the first entries stay the same. 42 strategies up to three at a
/// time make 12,383 sets: the 903 ones and twos are all kept and the threes sampled evenly to
/// 4,096 sets in all, under the same [`MAX_SETS`] / [`MAX_PAIRS`] caps as before (seven more
/// single-strategy backtests; see `capped_pairs` for the pairs). Leveraged risk parity adds a
/// seventh family (allocation).
pub fn aggressive_pool() -> Vec<SleeveSpec> {
    let mut pool = unguarded_pool();
    let guarded: Vec<SleeveSpec> = pool
        .iter()
        .filter(|s| GUARDED.contains(&s.strategy.as_str()))
        .map(|s| {
            let mut g = s.clone();
            g.params.insert("guard".into(), 1.0);
            g
        })
        .collect();
    pool.extend(guarded);
    pool.extend(
        CRASH_AWARE
            .iter()
            .map(|id| SleeveSpec::new(id, &[], &[], 1.0)),
    );
    pool
}

/// Round 11's crash-aware strategies (S99 to S105, `bm_backtest`'s `strategies/crashaware.rs`),
/// in the aggressive pool since round 12: six leveraged or high-beta rules and one call-only
/// option rule. They carry their own crash controls, so they take no `guard` twin.
pub const CRASH_AWARE: [&str; 7] = [
    "lev_sector_momentum",
    "lev_trend_atr",
    "lev_dip_contango",
    "lev_dual_speed",
    "lev_risk_parity",
    "beta_momentum_brake",
    "itm_leaps_trend",
];

/// The round-3 to round-8 pool, before the guarded variants.
fn unguarded_pool() -> Vec<SleeveSpec> {
    let s = SleeveSpec::new;
    vec![
        s("levered_trend", &[], &[], 1.0),
        s("daily_momentum", &[], &[], 1.0),
        s("breakout_runner", &[], &[], 1.0),
        s("trend_ensemble", &["TQQQ"], &[("target_vol", 0.0)], 1.0),
        s("trend_ensemble", &["NVDA"], &[("target_vol", 0.0)], 1.0),
        s(
            "kama_trend",
            &["TSLA"],
            &[("slow", 60.0), ("band", 0.0)],
            1.0,
        ),
        s("kama_trend", &["SOXL"], &[], 1.0),
        s("xs_momentum", &[], &[], 1.0),
        s("high52_momentum", &[], &[], 1.0),
        s(
            "vrp_timing",
            &["QQQ"],
            &[("rv_window", 10.0), ("smooth", 1.0)],
            1.0,
        ),
        s("ibs_reversion", &["QQQ"], &[("trend", 0.0)], 1.0),
        s("rsi2", &["QQQ"], &[], 1.0),
        s("covered_call", &["QQQ"], &[("delta", 0.3)], 1.0),
        s("covered_call", &["NVDA"], &[("delta", 0.3)], 1.0),
        s("leaps_trend_call", &["QQQ"], &[], 1.0),
        s("pmcc", &["QQQ"], &[], 1.0),
        s("call_debit_spread", &["QQQ"], &[], 1.0),
        s("momentum_calls", &[], &[], 1.0),
        s("lev_rotation", &[], &[], 1.0),
        s("lev_dual_momentum", &[], &[], 1.0),
        s("high52_breakout_atr", &[], &[], 1.0),
        s("lev_dip_buyer", &[], &[], 1.0),
        s("sector_momentum_crash", &[], &[], 1.0),
        s("accel_momentum", &[], &[], 1.0),
        s("lev_seasonal", &[], &[], 1.0),
        s("iv_rank_covered_call", &[], &[], 1.0),
        s("momentum_overwrite", &[], &[], 1.0),
        s("trend_call_overlay", &[], &[], 1.0),
    ]
}

/// Most (risk-on set, risk-off side) pairs a search tries: the old cap of [`MAX_SETS`] sets
/// times cash or one defensive strategy (see the module notes on sampling).
pub const MAX_PAIRS: usize = 2 * MAX_SETS;

/// Most strategies in a core (a blend holds at most [`crate::MAX_SLEEVES`], the satellite up to 4).
pub const MAX_CORE: usize = crate::MAX_SLEEVES - 4;

/// What risk-off (and a core) can hold besides cash: the catalog's diversifying no-put
/// strategies, each on its defaults. Families: trend (dual momentum, gold and commodity trend,
/// managed futures), momentum (bond rotation, diversified dual momentum, defensive sectors),
/// risk-managed (credit/curve switch, risk parity) and allocation (VAA breadth).
pub fn defensive_pool() -> Vec<SleeveSpec> {
    let s = SleeveSpec::new;
    vec![
        s("dual_momentum", &[], &[], 1.0),
        s("bond_trend_rotation", &[], &[], 1.0),
        s("gold_commodity_trend", &[], &[], 1.0),
        s("managed_futures_trend", &[], &[], 1.0),
        s("credit_curve_switch", &[], &[], 1.0),
        s("diversified_dual_momentum", &[], &[], 1.0),
        s("defensive_sector_rotation", &[], &[], 1.0),
        s("vaa_breadth", &[], &[], 1.0),
        s("risk_parity", &[], &[], 1.0),
    ]
}

/// Which of `strategies` make a core: at most [`MAX_CORE`], taken one family at a time (the
/// first of each family in order, then the second, ...), returned in their own order.
fn core_members(strategies: &[&str]) -> Vec<usize> {
    let fams: Vec<&str> = strategies.iter().map(|s| crate::family(s)).collect();
    let mut order: Vec<&str> = Vec::new();
    for f in &fams {
        if !order.contains(f) {
            order.push(f);
        }
    }
    let mut taken = vec![false; strategies.len()];
    let mut count = 0;
    let mut round = 0;
    while count < MAX_CORE.min(strategies.len()) {
        for f in &order {
            if count >= MAX_CORE {
                break;
            }
            if let Some(i) = (0..fams.len()).filter(|&i| fams[i] == *f).nth(round) {
                taken[i] = true;
                count += 1;
            }
        }
        round += 1;
    }
    (0..strategies.len()).filter(|&i| taken[i]).collect()
}

/// A diversifying core worth `share` of the money: up to [`MAX_CORE`] of `pool` (one family at
/// a time), each family the same part of `share`, split evenly inside the family.
pub fn core_sleeves(pool: &[SleeveSpec], share: f64) -> Vec<SleeveSpec> {
    let ids: Vec<&str> = pool.iter().map(|s| s.strategy.as_str()).collect();
    let keep = core_members(&ids);
    let kept: Vec<&str> = keep.iter().map(|&i| ids[i]).collect();
    keep.iter()
        .zip(crate::family_shares(&kept))
        .map(|(&i, w)| SleeveSpec {
            weight: share * w,
            ..pool[i].clone()
        })
        .collect()
}

/// One strategy on its own, over the same window.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SleeveStat {
    pub sleeve: SleeveSpec,
    pub name: String,
    pub category: StrategyCategory,
    pub synthetic_options: bool,
    pub full: Metrics,
    pub is: Metrics,
    pub oos: Metrics,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Candidate {
    pub rank: u32,
    /// Ready to save (no id yet).
    pub blend: Blend,
    pub is_score: f64,
    pub oos_score: f64,
    pub is: Metrics,
    pub oos: Metrics,
    pub full: Metrics,
    pub switches: u32,
    /// Out of sample it kept at least half its in-sample score and beat buy-and-hold's Sharpe.
    pub held_up: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SearchResult {
    pub candidates: Vec<Candidate>,
    pub sleeves: Vec<SleeveStat>,
    /// Buy-and-hold of the regime symbol over the same parts.
    pub benchmark_is: Metrics,
    pub benchmark_oos: Metrics,
    pub split_date: String,
    pub tried: u32,
    pub skipped: Vec<String>,
    pub notes: Vec<String>,
}

/// Symbols the search needs: `(required, optional)`.
pub fn data_symbols(spec: &SearchSpec) -> (Vec<String>, Vec<String>) {
    let (cands, defs) = pools(spec);
    let b = Blend {
        symbols: vec![regime(spec)],
        nodes: regime_nodes(200, 25.0, &cands, &defs),
        ..Default::default()
    };
    let (req, mut opt) = b.data_symbols();
    let mut extra: Vec<&str> = vec!["^VIX", "^IRX"];
    for r in rules_of(spec) {
        match r {
            Rule::Two { filters, .. } => {
                for f in filters {
                    extra.extend(f.cond().left.src.needs());
                }
            }
            Rule::Three { .. } => extra.extend(Src::RiskScore.needs()),
        }
    }
    for x in extra {
        if !opt.iter().any(|o| o == x) && !req.iter().any(|o| o == x) {
            opt.push(x.into());
        }
    }
    (req, opt)
}

fn regime(spec: &SearchSpec) -> String {
    if spec.regime.trim().is_empty() {
        "SPY".into()
    } else {
        spec.regime.trim().to_uppercase()
    }
}

fn pools(spec: &SearchSpec) -> (Vec<SleeveSpec>, Vec<SleeveSpec>) {
    let pick = |v: &[SleeveSpec], d: fn() -> Vec<SleeveSpec>| {
        let v = if v.is_empty() { d() } else { v.to_vec() };
        v.into_iter()
            .filter(|s| spec.allow_puts || !uses_puts(&s.strategy))
            .map(|mut s| {
                s.weight = 1.0;
                s
            })
            .collect::<Vec<_>>()
    };
    (
        pick(&spec.candidates, aggressive_pool),
        pick(&spec.defensive, defensive_pool),
    )
}

fn metrics(f: &Frame, eq: &[f64], from: usize, to: usize) -> Metrics {
    let to = to.min(eq.len());
    if to < from + 2 {
        return Metrics::default();
    }
    let t: Vec<i64> = (from..to).map(|k| f.t(k)).collect();
    bm_backtest::compute_metrics(&eq[from..to], &f.rf()[from..to], &t, &[], 1.0)
}

/// Number of sets of 1 to `k` items out of `n` ([`subsets`]'s length).
fn n_subsets(n: usize, k: usize) -> usize {
    let mut total = 0usize;
    let mut c = 1usize; // C(n, j)
    for j in 1..=k.min(n) {
        c = c * (n + 1 - j) / j;
        total = total.saturating_add(c);
    }
    total
}

/// [`subsets`] capped at `cap`: past it, every set of one or two items is kept and the larger
/// ones are sampled at an even stride, in enumeration order (deterministic).
fn capped_subsets(n: usize, k: usize, cap: usize) -> Vec<Vec<usize>> {
    let all = subsets(n, k);
    let small: Vec<bool> = all.iter().map(|s| s.len() <= 2).collect();
    let keep = stride_keep(&small, cap);
    all.into_iter()
        .zip(keep)
        .filter_map(|(s, k)| k.then_some(s))
        .collect()
}

/// Which of `small.len()` items to keep under `cap`: all when they fit, else every `small` one
/// and the others sampled at an even stride in order (deterministic).
fn stride_keep(small: &[bool], cap: usize) -> Vec<bool> {
    if small.len() <= cap {
        return vec![true; small.len()];
    }
    let big: Vec<usize> = (0..small.len()).filter(|&i| !small[i]).collect();
    let room = cap.saturating_sub(small.len() - big.len());
    let mut keep = small.to_vec();
    for j in 0..room.min(big.len()) {
        keep[big[j * big.len() / room]] = true;
    }
    keep
}

/// Risk-off sides of up to `k` of `n` defensive strategies (indices from 0), singles first,
/// then pairs, then triples; sides of two or more come equal, then inverse-volatility.
fn off_sides(n: usize, k: usize) -> Vec<Side> {
    let mut sets = subsets(n, k.clamp(1, 3));
    sets.sort_by_key(Vec::len);
    let mut out = Vec::new();
    for set in sets {
        let multi = set.len() > 1;
        out.push(Side {
            set: set.clone(),
            inv_vol: false,
        });
        if multi {
            out.push(Side { set, inv_vol: true });
        }
    }
    out
}

/// For each risk-on set (by its size), the risk-off sides it meets (by index into `offs`, of
/// those sizes): every pair while there are at most `cap`, else every pair of a set of one or
/// two with a side of at most one (cash or one strategy) and the rest sampled at an even
/// stride through set-major order. When those alone pass `cap` (round 12's pool of 42 makes
/// 903 ones and twos, 9,030 such pairs with cash and nine single defensives), only a set of
/// one with such a side, or a set of two with cash, is always kept, so the cap still holds and
/// some threes are still tried; under the cap nothing changes.
fn capped_pairs(set_lens: &[usize], off_lens: &[usize], cap: usize) -> Vec<Vec<usize>> {
    let small_sets = set_lens.iter().filter(|&&a| a <= 2).count();
    let small_sides = off_lens.iter().filter(|&&b| b <= 1).count();
    let tight = small_sets * small_sides > cap;
    let small: Vec<bool> = set_lens
        .iter()
        .flat_map(|&a| {
            off_lens.iter().map(move |&b| {
                if tight {
                    (a == 1 && b <= 1) || (a <= 2 && b == 0)
                } else {
                    a <= 2 && b <= 1
                }
            })
        })
        .collect();
    let keep = stride_keep(&small, cap);
    let m = off_lens.len();
    (0..set_lens.len())
        .map(|i| (0..m).filter(|&j| keep[i * m + j]).collect())
        .collect()
}

fn subsets(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    let mut cur = Vec::new();
    fn go(start: usize, n: usize, k: usize, cur: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if !cur.is_empty() {
            out.push(cur.clone());
        }
        if cur.len() == k {
            return;
        }
        for i in start..n {
            cur.push(i);
            go(i + 1, n, k, cur, out);
            cur.pop();
        }
    }
    go(0, n, k, &mut cur, &mut out);
    out
}

/// One strategy's own run on the search's timeline.
struct Ran {
    sleeve: SleeveSpec,
    stat: SleeveStat,
}

/// Every strategy run once on the window, the regime rules and the weightings tried: what each
/// candidate blend is built from (the plain search and every walk-forward window share it).
struct Pool {
    f: Frame,
    /// Risk-on candidates, then defensives, in one index space.
    all: Vec<Ran>,
    n_on: usize,
    ratios: Vec<Vec<f64>>,
    labels: Vec<String>,
    rules: Vec<Rule>,
    /// Per rule: the state ([`ON`], [`NEUTRAL`] or [`OFF`]) decided at each close.
    regimes: Vec<Vec<u8>>,
    ts: ThreeState,
    modes: Vec<WeightMode>,
    cost: f64,
    skipped: Vec<String>,
    /// Risk-on candidates dropped as near-copies of another ([`SearchSpec::dedup_corr`]).
    merged: Vec<String>,
    /// Caps tried as one more dimension (`None` = off), and each sleeve's exposure for them.
    caps: Option<Caps>,
    exposure: Vec<Exposure>,
    /// Risk-off sides: cash first, then the defensive sides ([`off_sides`]), then the core.
    offs: Vec<Side>,
    /// The core (index into `offs`; `None` = no core-plus-satellite blends).
    core: Option<usize>,
    /// Core shares tried.
    core_shares: Vec<f64>,
    /// Each core strategy's part of the core (equal per family), in the core's order.
    core_weights: Vec<f64>,
}

/// A risk-off side: defensive strategies (indices into [`Pool::all`]; empty = cash) in equal
/// shares, or weighted by inverse volatility.
#[derive(Debug, Clone, PartialEq)]
struct Side {
    set: Vec<usize>,
    inv_vol: bool,
}

/// One candidate blend: risk-on strategies (indices into [`Pool::all`]), regime rule, risk-off
/// side (index into [`Pool::offs`], 0 = cash), weighting, whether the risk-on side is capped
/// and the core's share (0 = no core).
#[derive(Debug, Clone, PartialEq)]
struct Pick {
    set: Vec<usize>,
    rule: usize,
    off: usize,
    mode: WeightMode,
    capped: bool,
    core: f64,
}

/// Shares traded back to as written on `rebalance` (capped or core-plus-satellite splits).
fn rebalanced(spec: &SearchSpec) -> Weighting {
    Weighting {
        mode: WeightMode::Fixed,
        lookback: spec.lookback.clamp(2, crate::MAX_LOOKBACK),
        rebalance: spec.rebalance,
        tilt: 0.0,
        band: None,
    }
}

/// The core shares a spec tries: each clamped to 0.1..=0.9 and rounded to a percent, distinct,
/// at most 3.
fn core_shares_of(spec: &SearchSpec) -> Vec<f64> {
    let mut v: Vec<f64> = Vec::new();
    for c in spec.core_shares.iter().filter(|c| c.is_finite()) {
        let c = (c.clamp(0.1, 0.9) * 100.0).round() / 100.0;
        if !v.contains(&c) && v.len() < 3 {
            v.push(c);
        }
    }
    v
}

fn weighting_of(spec: &SearchSpec, mode: WeightMode) -> Option<Weighting> {
    (mode != WeightMode::Equal).then(|| Weighting {
        mode,
        lookback: spec.lookback.clamp(2, crate::MAX_LOOKBACK),
        rebalance: spec.rebalance,
        // Family: plain equal inside each family (the lab's best holdout was plain equal).
        tilt: if mode == WeightMode::Family {
            0.0
        } else {
            Weighting::default().tilt
        },
        band: None,
    })
}

/// Run every strategy once and read the regime rules at every close. `split_of(n)` is where
/// the in-sample part of the strategies' own stats ends.
fn prepare(
    spec: &SearchSpec,
    data: &HashMap<String, Vec<Bar>>,
    split_of: &dyn Fn(usize) -> usize,
) -> Result<Pool, String> {
    let (cands, defs) = pools(spec);
    if cands.is_empty() {
        return Err("no candidate strategies (puts are excluded unless allowed)".into());
    }
    let probe = Blend {
        id: "search".into(),
        name: "search".into(),
        symbols: vec![regime(spec)],
        nodes: regime_nodes(0, 0.0, &[], &[]),
        ..Default::default()
    };
    let f = Frame::new(&probe, &spec.request, data)?;
    let n = f.len();
    if n < 60 {
        return Err("the window has fewer than 60 trading days".into());
    }
    let split = split_of(n).min(n);

    // Run every strategy once.
    let mut skipped = Vec::new();
    let mut run_one = |s: &SleeveSpec| -> Option<(Ran, Vec<f64>)> {
        let mut s = s.clone();
        let info = match s.check() {
            Ok(i) => i,
            Err(e) => {
                skipped.push(e);
                return None;
            }
        };
        match bm_backtest::run(&s.request(&spec.request), data) {
            Ok(r) => {
                let ratios = f.ratios(&r);
                let mut eq = vec![1.0; n];
                for k in 1..n {
                    eq[k] = eq[k - 1] * ratios[k];
                }
                let stat = SleeveStat {
                    name: info.name.clone(),
                    category: info.category,
                    synthetic_options: r.synthetic_option_prices,
                    full: metrics(&f, &eq, 0, n),
                    is: metrics(&f, &eq, 0, split),
                    oos: metrics(&f, &eq, split, n),
                    sleeve: s.clone(),
                };
                Some((Ran { sleeve: s, stat }, ratios))
            }
            Err(e) => {
                skipped.push(format!("{}: {e}", s.label()));
                None
            }
        }
    };
    let on: Vec<_> = cands.iter().filter_map(&mut run_one).collect();
    let off: Vec<_> = defs.iter().filter_map(&mut run_one).collect();
    let mut merged: Vec<String> = Vec::new();
    let on = match spec.dedup_corr.filter(|c| c.is_finite()) {
        Some(c) if on.len() > 1 && split >= 3 => dedup(on, c.clamp(0.5, 0.99), split, &mut merged),
        _ => on,
    };
    if on.is_empty() {
        return Err(format!(
            "no candidate strategy could run: {}",
            skipped.join("; ")
        ));
    }

    // Regime series per rule: the state decided at each close (bars up to that close only).
    let rules = rules_of(spec);
    let ts = three_state(spec);
    let on_marker = vec![SleeveSpec::new("buy_hold", &[], &[], 1.0)];
    let regimes: Vec<Vec<u8>> = rules
        .iter()
        .map(|r| {
            let nodes = match r {
                Rule::Two { sma, vix, filters } => {
                    regime_nodes_full(*sma, *vix, filters, &on_marker, &[], None, None)
                }
                Rule::Three { sma } => regime_nodes3(*sma, &ts, &on_marker, &[], None, None),
            };
            (0..n)
                .map(|k| match f.trace(&nodes, k).action.as_deref() {
                    Some("on") => ON,
                    Some("neutral") => NEUTRAL,
                    _ => OFF,
                })
                .collect()
        })
        .collect();

    // Weightings tried: equal first (`fixed` is equal here), each mode once.
    let mut modes: Vec<WeightMode> = Vec::new();
    for m in spec.weightings.iter().map(|m| match m {
        WeightMode::Fixed => WeightMode::Equal,
        m => *m,
    }) {
        if !modes.contains(&m) {
            modes.push(m);
        }
    }
    if modes.is_empty() {
        modes.push(WeightMode::Equal);
    }

    let n_on = on.len();
    let mut all = Vec::new();
    let mut ratios = Vec::new();
    for (r, x) in on.into_iter().chain(off) {
        all.push(r);
        ratios.push(x);
    }
    let labels = all.iter().map(|x| x.sleeve.label()).collect();
    let caps = spec.caps.filter(|c| c.is_on());
    let exposure = if caps.is_some() {
        let sleeves: Vec<SleeveSpec> = all.iter().map(|x: &Ran| x.sleeve.clone()).collect();
        exposures(&sleeves)
    } else {
        Vec::new()
    };
    let n_def = all.len() - n_on;
    let mut offs = vec![Side {
        set: Vec::new(),
        inv_vol: false,
    }];
    offs.extend(
        off_sides(n_def, spec.max_defensive as usize)
            .into_iter()
            .map(|mut x| {
                for i in &mut x.set {
                    *i += n_on;
                }
                x
            }),
    );
    let mut core_shares = core_shares_of(spec);
    let (mut core, mut core_weights) = (None, Vec::new());
    if n_def > 0 && !core_shares.is_empty() {
        let ids: Vec<&str> = all[n_on..]
            .iter()
            .map(|x: &Ran| x.sleeve.strategy.as_str())
            .collect();
        let members: Vec<usize> = core_members(&ids);
        let kept: Vec<&str> = members.iter().map(|&i| ids[i]).collect();
        core_weights = crate::family_shares(&kept);
        offs.push(Side {
            set: members.into_iter().map(|i| i + n_on).collect(),
            inv_vol: false,
        });
        core = Some(offs.len() - 1);
    } else {
        core_shares.clear();
    }
    Ok(Pool {
        offs,
        core,
        core_shares,
        core_weights,
        f,
        all,
        n_on,
        ratios,
        labels,
        rules,
        regimes,
        ts,
        modes,
        cost: spec.request.slippage_bps + spec.request.commission_bps,
        skipped,
        merged,
        caps,
        exposure,
    })
}

/// The candidates `on` (each with its growth per bar) with near-copies dropped: clustered by
/// the correlation of their daily returns over bars 1..`split` only (never a bar after the
/// split), each cluster keeps its member with the highest in-sample Sharpe (ties to the first).
/// Order is kept. `merged` gets one line per dropped candidate.
fn dedup(
    on: Vec<(Ran, Vec<f64>)>,
    min_corr: f64,
    split: usize,
    merged: &mut Vec<String>,
) -> Vec<(Ran, Vec<f64>)> {
    let rets: Vec<Vec<f64>> = on
        .iter()
        .map(|(_, r)| r[1..split.min(r.len())].iter().map(|g| g - 1.0).collect())
        .collect();
    let groups = crate::cluster::groups(&rets, min_corr);
    let mut keep = vec![false; on.len()];
    for g in &groups {
        let best = g.iter().copied().fold(g[0], |b, i| {
            if on[i].0.stat.is.sharpe > on[b].0.stat.is.sharpe {
                i
            } else {
                b
            }
        });
        keep[best] = true;
        for &i in g.iter().filter(|&&i| i != best) {
            merged.push(format!(
                "{} (kept {})",
                on[i].0.sleeve.label(),
                on[best].0.sleeve.label()
            ));
        }
    }
    on.into_iter()
        .zip(keep)
        .filter_map(|(x, k)| k.then_some(x))
        .collect()
}

impl Pool {
    /// Every candidate blend, in the order the plain search has always tried them.
    fn picks(&self, max_sleeves: usize) -> Vec<Pick> {
        let mut out = Vec::new();
        let sets = capped_subsets(self.n_on, max_sleeves, MAX_SETS);
        let kept = self.pairs(&sets);
        for (set, offs) in sets.into_iter().zip(kept) {
            let fams = self.families(&set);
            for (ri, rule) in self.rules.iter().enumerate() {
                let always_on = matches!(rule, Rule::Two { sma: 0, vix, filters } if *vix <= 0.0 && filters.is_empty());
                for &o in &offs {
                    if always_on && o != 0 {
                        continue;
                    }
                    for &mode in &self.modes {
                        // One strategy takes the whole share whatever the weighting.
                        if mode != WeightMode::Equal && set.len() < 2 {
                            continue;
                        }
                        // Family weights equal `equal` unless two or more families hold
                        // and one holds two or more strategies.
                        if mode == WeightMode::Family && (fams < 2 || fams == set.len()) {
                            continue;
                        }
                        for capped in [false, true] {
                            if capped && self.caps.is_none() {
                                continue;
                            }
                            out.push(Pick {
                                set: set.clone(),
                                rule: ri,
                                off: o,
                                mode,
                                capped,
                                core: 0.0,
                            });
                        }
                    }
                }
                // Core plus satellite: equal satellite, risk off to cash or into the core.
                let Some(ci) = self.core else { continue };
                for o in [0, ci] {
                    if always_on && o != 0 {
                        continue;
                    }
                    for &core in &self.core_shares {
                        for capped in [false, true] {
                            if capped && self.caps.is_none() {
                                continue;
                            }
                            out.push(Pick {
                                set: set.clone(),
                                rule: ri,
                                off: o,
                                mode: WeightMode::Equal,
                                capped,
                                core,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// Risk-off sides (cash and the defensive sides, not the core) each risk-on set meets.
    fn pairs(&self, sets: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let n_off = self.core.unwrap_or(self.offs.len());
        let set_lens: Vec<usize> = sets.iter().map(Vec::len).collect();
        let off_lens: Vec<usize> = self.offs[..n_off].iter().map(|x| x.set.len()).collect();
        capped_pairs(&set_lens, &off_lens, MAX_PAIRS)
    }

    /// Distinct strategy families in a set of risk-on strategies.
    fn families(&self, set: &[usize]) -> usize {
        let mut f: Vec<&str> = set
            .iter()
            .map(|&i| crate::family(&self.all[i].sleeve.strategy))
            .collect();
        f.sort_unstable();
        f.dedup();
        f.len()
    }

    /// Each risk-on strategy's share as written: equal, or equal per family for `family`.
    fn on_shares(&self, p: &Pick) -> Vec<f64> {
        if p.mode == WeightMode::Family {
            let ids: Vec<&str> = p
                .set
                .iter()
                .map(|&i| self.all[i].sleeve.strategy.as_str())
                .collect();
            crate::family_shares(&ids)
        } else {
            vec![1.0 / p.set.len() as f64; p.set.len()]
        }
    }

    /// The risk-on weighting of a pick: its mode's, or for a capped pick in equal shares the
    /// fixed shares traded back to on `rebalance` (so the caps hold as the shares drift).
    fn weighting(&self, spec: &SearchSpec, p: &Pick) -> Option<Weighting> {
        weighting_of(spec, p.mode).or_else(|| (p.capped || p.core > 0.0).then(|| rebalanced(spec)))
    }

    /// The risk-off weighting: inverse volatility for such a side, the core's shares traded
    /// back on `rebalance` for a core pick, else none (the shares as written).
    fn off_weighting(&self, spec: &SearchSpec, p: &Pick) -> Option<Weighting> {
        if p.core > 0.0 {
            Some(rebalanced(spec))
        } else if self.offs[p.off].inv_vol {
            Some(Weighting {
                mode: WeightMode::InverseVol,
                lookback: spec.lookback.clamp(2, crate::MAX_LOOKBACK),
                rebalance: spec.rebalance,
                ..Weighting::default()
            })
        } else {
            None
        }
    }

    /// The neutral weighting (three-state): a core pick's shares traded back, else none.
    fn mid_weighting(&self, spec: &SearchSpec, p: &Pick) -> Option<Weighting> {
        (p.core > 0.0).then(|| rebalanced(spec))
    }

    /// The risk-off side in words: `cash`, `A + B (inverse vol)`, or the core.
    fn off_text(&self, p: &Pick) -> String {
        if p.core > 0.0 {
            return if p.off == 0 {
                format!("the core only ({:.0}%), the rest in cash", p.core * 100.0)
            } else {
                "the whole blend in the core".into()
            };
        }
        let side = &self.offs[p.off];
        if side.set.is_empty() {
            return "cash".into();
        }
        let names: Vec<String> = side
            .set
            .iter()
            .map(|&i| self.all[i].stat.name.clone())
            .collect();
        format!(
            "{}{}",
            names.join(" + "),
            if side.inv_vol { " (inverse vol)" } else { "" }
        )
    }

    /// The caps on a pick's risk-on side.
    fn caps_of(&self, p: &Pick) -> Option<Caps> {
        self.caps.filter(|_| p.capped)
    }

    /// The weighting and caps of a pick in words (`None` = plain equal shares).
    fn how(&self, spec: &SearchSpec, p: &Pick) -> Option<String> {
        let mut v: Vec<String> = Vec::new();
        if p.core > 0.0 {
            let n = self.core.map_or(0, |c| self.offs[c].set.len());
            v.push(format!(
                "{:.0}% in a diversifying core of {n} defensive strategies (equal per family) in every state, {:.0}% in the risk-on strategies, rebalanced {}",
                p.core * 100.0,
                (1.0 - p.core) * 100.0,
                cadence_text(spec.rebalance)
            ));
        }
        let w = weighting_of(spec, p.mode);
        if let Some(w) = &w {
            v.push(w.text());
        }
        match self.caps_of(p) {
            Some(c) if w.is_none() && p.core <= 0.0 => v.push(format!(
                "{}, rebalanced {}",
                c.text(),
                cadence_text(spec.rebalance)
            )),
            Some(c) => v.push(c.text()),
            None => {}
        }
        (!v.is_empty()).then(|| v.join("; "))
    }

    /// Risk-on, neutral (half of each side) and risk-off splits of a pick over every sleeve.
    fn splits(&self, p: &Pick) -> [Vec<f64>; 3] {
        let mut w_on = vec![0.0; self.all.len()];
        let satellite = 1.0 - p.core;
        for (&i, w) in p.set.iter().zip(self.on_shares(p)) {
            w_on[i] = satellite * w;
        }
        let mut w_off = vec![0.0; self.all.len()];
        match self.core.filter(|_| p.core > 0.0) {
            Some(ci) => {
                let full = p.off == ci;
                for (&i, w) in self.offs[ci].set.iter().zip(&self.core_weights) {
                    w_on[i] += p.core * w;
                    w_off[i] = if full { *w } else { p.core * w };
                }
            }
            None => {
                let side = &self.offs[p.off].set;
                for &i in side {
                    w_off[i] = 1.0 / side.len() as f64;
                }
            }
        }
        let w_mid = w_on
            .iter()
            .zip(&w_off)
            .map(|(a, b)| 0.5 * (a + b))
            .collect();
        [w_on, w_mid, w_off]
    }

    /// The pick as a plan over every sleeve: ALLOCATE `on` (weighted) and `off`, chosen by its
    /// rule at each close.
    fn plan(&self, spec: &SearchSpec, p: &Pick) -> Plan {
        let [w_on, w_mid, w_off] = self.splits(p);
        let family: Vec<&'static str> = self
            .all
            .iter()
            .map(|x| crate::family(&x.sleeve.strategy))
            .collect();
        let node = |id: &str, base: Vec<f64>, weighting, caps: Option<Caps>| NodePlan {
            id: id.into(),
            base,
            weighting,
            guard: None,
            fallback: None,
            family: family.clone(),
            exposure: if caps.is_some() {
                self.exposure.clone()
            } else {
                Vec::new()
            },
            caps,
            lever: None,
            members: None,
        };
        Plan {
            nodes: vec![
                node("on", w_on, self.weighting(spec, p), self.caps_of(p)),
                node("off", w_off, self.off_weighting(spec, p), None),
                node("neutral", w_mid, self.mid_weighting(spec, p), None),
            ],
            choices: self.regimes[p.rule]
                .iter()
                .map(|st| {
                    Choice::Node(match *st {
                        ON => 0,
                        NEUTRAL => 2,
                        _ => 1,
                    })
                })
                .collect(),
        }
    }

    /// Names of the risk-on strategies, the rule in words (empty = always on) and risk off.
    fn describe(&self, spec: &SearchSpec, p: &Pick) -> (Vec<String>, Vec<String>, String) {
        let names = p
            .set
            .iter()
            .map(|i| self.all[*i].stat.name.clone())
            .collect();
        let mut rule = Vec::new();
        match &self.rules[p.rule] {
            Rule::Two { sma, vix, filters } => {
                if *sma > 0 {
                    rule.push(format!("{} above its {sma}-day average", regime(spec)));
                }
                if *vix > 0.0 {
                    rule.push(format!("VIX below {vix:.0}"));
                }
                for f in filters {
                    rule.push(f.text().to_string());
                }
            }
            Rule::Three { sma } => rule.push(format!(
                "the risk-on score ({} above its {sma}-day average, VIX below VIX3M, credit and breadth above their 50-day averages) is {} or more (bull); at {} or less (bear) it holds the risk-off side, between (neutral) half of each",
                regime(spec),
                self.ts.bull_at,
                self.ts.bear_at
            )),
        }
        (names, rule, self.off_text(p))
    }

    /// The pick as a blend ready to save (no id yet).
    fn blend(&self, spec: &SearchSpec, p: &Pick, name: String, description: String) -> Blend {
        let [w_on, w_mid, w_off] = self.splits(p);
        let sleeves = |w: &[f64]| -> Vec<SleeveSpec> {
            (0..w.len())
                .filter(|&i| w[i] > 0.0)
                .map(|i| SleeveSpec {
                    weight: w[i],
                    ..self.all[i].sleeve.clone()
                })
                .collect()
        };
        let (on_s, off_s) = (sleeves(&w_on), sleeves(&w_off));
        let mut b = Blend {
            id: String::new(),
            name: name.chars().take(60).collect(),
            description: description.chars().take(500).collect(),
            symbols: vec![regime(spec)],
            nodes: match &self.rules[p.rule] {
                Rule::Two { sma, vix, filters } => regime_nodes_full(
                    *sma,
                    *vix,
                    filters,
                    &on_s,
                    &off_s,
                    self.weighting(spec, p),
                    None,
                ),
                Rule::Three { sma } => {
                    let ts = ThreeState {
                        neutral: sleeves(&w_mid),
                        ..self.ts.clone()
                    };
                    regime_nodes3(*sma, &ts, &on_s, &off_s, self.weighting(spec, p), None)
                }
            },
            updated: 0,
        };
        set_caps(&mut b.nodes, "on", self.caps_of(p));
        set_weighting_where(&mut b.nodes, &is_off_id, self.off_weighting(spec, p));
        set_weighting_where(
            &mut b.nodes,
            &|id| id == "neutral",
            self.mid_weighting(spec, p),
        );
        b
    }

    /// ` (3-state)` or ` (+credit+breadth)` after a pick's name, then ` (capped)`.
    fn rule_tag(&self, p: &Pick) -> String {
        let rule: String = match &self.rules[p.rule] {
            Rule::Three { .. } => " (3-state)".into(),
            Rule::Two { filters, .. } => filters.iter().map(|f| format!(" +{}", f.key())).collect(),
        };
        let core = if p.core > 0.0 {
            format!(" (core {:.0}%)", p.core * 100.0)
        } else {
            String::new()
        };
        if p.capped {
            rule + &core + " (capped)"
        } else {
            rule + &core
        }
    }
}

fn cadence_text(c: Cadence) -> &'static str {
    match c {
        Cadence::Never => "only on regime switches",
        Cadence::Weekly => "weekly",
        Cadence::Monthly => "monthly",
        Cadence::Quarterly => "quarterly",
    }
}

fn mode_tag(m: WeightMode) -> &'static str {
    match m {
        WeightMode::InverseVol => " (inverse vol)",
        WeightMode::Momentum => " (momentum)",
        WeightMode::Family => " (family)",
        WeightMode::Cluster => " (clusters)",
        WeightMode::Fixed | WeightMode::Equal => "",
    }
}

/// Run the search over daily bars keyed by symbol (see [`data_symbols`]).
pub fn run(spec: &SearchSpec, data: &HashMap<String, Vec<Bar>>) -> Result<SearchResult, String> {
    let max_sleeves = spec.max_sleeves.clamp(1, 4) as usize;
    let is_frac = spec.is_frac.clamp(0.5, 0.9);
    let pool = prepare(spec, data, &|n| ((n as f64) * is_frac) as usize)?;
    let f = &pool.f;
    let n = f.len();
    let split = ((n as f64) * is_frac) as usize;
    let bench_eq: Vec<f64> = f.base.benchmark.clone();
    let (benchmark_is, benchmark_oos) = (
        metrics(f, &bench_eq, 0, split),
        metrics(f, &bench_eq, split, n),
    );

    struct Row {
        pick: Pick,
        is: Metrics,
        oos: Metrics,
        full: Metrics,
        switches: u32,
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut tried = 0u32;
    for pick in pool.picks(max_sleeves) {
        tried += 1;
        let plain = pool.weighting(spec, &pick).is_none()
            && pool.off_weighting(spec, &pick).is_none()
            && pool.mid_weighting(spec, &pick).is_none();
        let c = if plain {
            let w = pool.splits(&pick);
            let decisions: Vec<Decision> = pool.regimes[pick.rule]
                .iter()
                .map(|st| {
                    Some(
                        w[match *st {
                            ON => 0,
                            NEUTRAL => 1,
                            _ => 2,
                        }]
                        .clone(),
                    )
                })
                .collect();
            combine(f, &pool.ratios, &decisions, &pool.labels, 1.0, pool.cost)
        } else {
            let plan = pool.plan(spec, &pick);
            simulate(f, &pool.ratios, &plan, &pool.labels, 1.0, pool.cost).combined
        };
        let is = metrics(f, &c.equity, 0, split);
        if is.max_drawdown > spec.max_drawdown {
            continue;
        }
        rows.push(Row {
            oos: metrics(f, &c.equity, split, n),
            full: metrics(f, &c.equity, 0, n),
            is,
            pick,
            switches: c.switches,
        });
    }
    rows.sort_by(|a, b| spec.score.of(&b.is).total_cmp(&spec.score.of(&a.is)));
    let top = spec.top.clamp(1, 200) as usize;
    let candidates: Vec<Candidate> = rows
        .into_iter()
        .take(top)
        .enumerate()
        .map(|(k, r)| {
            let (names, rule, off) = pool.describe(spec, &r.pick);
            let how = pool.how(spec, &r.pick);
            let description = format!(
                "Found by the blend search ({:?} score). Risk on{}: {}{}. Risk off: {}.",
                spec.score,
                if rule.is_empty() {
                    " always".to_string()
                } else {
                    format!(" while {}", rule.join(" and "))
                },
                names.join(" + "),
                how.map(|w| format!(" ({w})")).unwrap_or_default(),
                off
            );
            let name = format!(
                "Search #{}{}{}: {}",
                k + 1,
                mode_tag(r.pick.mode),
                pool.rule_tag(&r.pick),
                names.join(" + ")
            );
            let blend = pool.blend(spec, &r.pick, name, description);
            let (is_score, oos_score) = (spec.score.of(&r.is), spec.score.of(&r.oos));
            Candidate {
                rank: k as u32 + 1,
                held_up: oos_score >= 0.5 * is_score.max(0.0)
                    && r.oos.sharpe > benchmark_oos.sharpe,
                blend,
                is_score,
                oos_score,
                is: r.is,
                oos: r.oos,
                full: r.full,
                switches: r.switches,
            }
        })
        .collect();
    let mut notes = vec![
        format!(
            "Ranked on the first {:.0}% of the window (in-sample); the out-of-sample columns are the remaining {:.0}%, which the ranking never saw.",
            is_frac * 100.0,
            (1.0 - is_frac) * 100.0
        ),
        "Holding a strategy keeps its own trades, fills and costs; capital moves between strategies only when the regime flips.".into(),
        "Today's tickers are survivors and many results reuse the same history, so treat every number as optimistic.".into(),
    ];
    notes.extend(pool_notes(spec, &pool));
    Ok(SearchResult {
        candidates,
        sleeves: pool.all.iter().map(|x| x.stat.clone()).collect(),
        benchmark_is,
        benchmark_oos,
        split_date: f.t(split.min(n - 1)).to_string(),
        tried,
        skipped: pool.skipped.clone(),
        notes,
    })
}

/// Notes on synthetic option prices, puts left out and the weightings tried.
fn pool_notes(spec: &SearchSpec, pool: &Pool) -> Vec<String> {
    let mut notes = Vec::new();
    if pool.all.iter().any(|x| x.stat.synthetic_options) {
        notes.push(
            "Option strategies use synthetic Black-Scholes prices (no historical chains).".into(),
        );
    }
    if !spec.allow_puts {
        notes.push("Strategies that buy or sell puts were left out.".into());
    }
    if let Some(c) = spec.dedup_corr.filter(|c| c.is_finite()) {
        notes.push(if pool.merged.is_empty() {
            format!(
                "Near-duplicates were looked for (average correlation {:.2} or more before the split) and none were found.",
                c.clamp(0.5, 0.99)
            )
        } else {
            format!(
                "{} near-duplicate strategies (average correlation {:.2} or more before the split) were dropped, each cluster keeping its best in-sample Sharpe: {}.",
                pool.merged.len(),
                c.clamp(0.5, 0.99),
                pool.merged.join("; ")
            )
        });
    }
    if pool
        .all
        .iter()
        .any(|x| x.stat.sleeve.params.get("guard").is_some_and(|g| *g > 0.0))
    {
        notes.push("Strategies marked guard=1 run with their crash guard on (scaled down or in cash below their index's 200-day average, in a top-decile vol spike or with the VIX above 35 or VIX3M); untested on real data. Use the crash filter to prefer them.".into());
    }
    if pool
        .rules
        .iter()
        .any(|r| matches!(r, Rule::Two { filters, .. } if !filters.is_empty()))
    {
        notes.push("Market-condition filters (VIX term structure, credit, breadth, yield curve) were tried on top of the trend and VIX rules; a filter whose data is missing reads as risk off.".into());
    }
    if pool.rules.iter().any(|r| matches!(r, Rule::Three { .. })) {
        notes.push(format!(
            "Three-state rules were tried: bull (risk-on score {} or more of 4) holds the risk-on strategies, bear ({} or less) the risk-off side, neutral half of each. Missing signal data reads as bear.",
            pool.ts.bull_at, pool.ts.bear_at
        ));
    }
    let max_sleeves = spec.max_sleeves.clamp(1, 4) as usize;
    let sets = n_subsets(pool.n_on, max_sleeves);
    if sets > MAX_SETS {
        notes.push(format!(
            "{} risk-on strategies {} at a time make {sets} sets; every set of one or two was tried and the larger ones sampled evenly (deterministic) to {MAX_SETS} in all.",
            pool.n_on, max_sleeves
        ));
    }
    let n_off = pool.core.unwrap_or(pool.offs.len());
    let n_sets = n_subsets(pool.n_on, max_sleeves).min(MAX_SETS);
    if n_off > 2 {
        notes.push(format!(
            "Risk off was cash or one of {} sides of up to {} defensive strategies (sides of two or more in equal and in inverse-volatility shares).",
            n_off - 1,
            spec.max_defensive.clamp(1, 3)
        ));
    }
    if n_sets * n_off > MAX_PAIRS {
        notes.push(format!(
            "{n_sets} risk-on sets times {n_off} risk-off sides make {} pairs; every pair of a one- or two-strategy set with cash or one defensive strategy was tried and the rest sampled evenly (deterministic) to {MAX_PAIRS} in all.",
            n_sets * n_off
        ));
    }
    if let Some(ci) = pool.core {
        notes.push(format!(
            "Core-plus-satellite blends were tried with {} of the money in a core of {} defensive strategies (equal per family) in every state and the rest in the risk-on strategies in equal shares, traded back {}; risk off moves the rest to cash or into the core.",
            pool.core_shares
                .iter()
                .map(|c| format!("{:.0}%", c * 100.0))
                .collect::<Vec<_>>()
                .join(", "),
            pool.offs[ci].set.len(),
            cadence_text(spec.rebalance)
        ));
    }
    let modes = &pool.modes;
    if modes.contains(&WeightMode::Family) {
        notes.push("Family weights give each strategy family (trend, momentum, mean reversion, seasonal, risk-managed, allocation, calls) the same money and split it evenly inside the family; tried where a blend holds two or more families and two strategies share one.".into());
    }
    if modes
        .iter()
        .any(|m| !matches!(m, WeightMode::Equal | WeightMode::Family))
    {
        notes.push(format!(
            "Besides equal shares, blends of two or more strategies were tried with {} weights over {} days, recomputed {} from each strategy's own trailing equity; every extra weighting is one more chance to fit noise.",
            modes
                .iter()
                .filter(|m| !matches!(m, WeightMode::Equal | WeightMode::Family))
                .map(|m| match m {
                    WeightMode::InverseVol => "inverse-volatility",
                    WeightMode::Cluster => "correlation-cluster",
                    _ => "momentum-tilt",
                })
                .collect::<Vec<_>>()
                .join(" and "),
            spec.lookback.clamp(2, crate::MAX_LOOKBACK),
            cadence_text(spec.rebalance)
        ));
    }
    if let Some(c) = pool.caps {
        notes.push(format!(
            "Every blend was also tried with {} on its risk-on strategies (leveraged index ETFs count as their index, a strategy on several symbols an equal part on each, unknown symbols as broad index; the excess goes pro rata to strategies with room, else cash), rebalanced {}.",
            c.text(),
            cadence_text(spec.rebalance)
        ));
    }
    notes
}

#[path = "search_wf.rs"]
mod wf;
pub use wf::*;

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
