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
//! by inverse volatility or tilted to momentum ([`crate::WeightMode`]), recomputed on
//! `rebalance`. Each extra mode multiplies the blends tried, so the default is equal only.
//!
//! Market signals add regime rules: `filter_sets` ANDs market-condition filters (VIX term
//! structure, credit, breadth, yield curve) into every trend/VIX rule, and `three_state` adds a
//! bull / neutral / bear switch on the risk-on score per trend filter (bull holds the risk-on
//! strategies, bear the risk-off side, neutral half of each). Every signal at a close reads bars
//! up to that close only. Both are off by default.

use std::collections::HashMap;

use bm_backtest::{BacktestRequest, Metrics, StrategyCategory};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::alloc::{
    combine, regime_nodes, regime_nodes3, regime_nodes_full, simulate, Choice, Decision, Frame,
    NodePlan, Plan, RegimeFilter, ThreeState,
};
use crate::{uses_puts, Blend, Cadence, SleeveSpec, Src, WeightMode, Weighting};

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
    /// the others only change blends of two or more strategies.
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

/// Aggressive building blocks with no puts: leveraged-ETF trend and momentum, breakouts,
/// concentrated trend followers, cross-sectional momentum, covered calls and long calls.
pub fn aggressive_pool() -> Vec<SleeveSpec> {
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
    ]
}

/// What risk-off can hold besides cash.
pub fn defensive_pool() -> Vec<SleeveSpec> {
    vec![SleeveSpec::new("dual_momentum", &[], &[], 1.0)]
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
}

/// One candidate blend: risk-on strategies (indices into [`Pool::all`]), regime rule, risk-off
/// strategy (`None` = cash) and weighting.
#[derive(Debug, Clone, PartialEq)]
struct Pick {
    set: Vec<usize>,
    rule: usize,
    off: Option<usize>,
    mode: WeightMode,
}

fn weighting_of(spec: &SearchSpec, mode: WeightMode) -> Option<Weighting> {
    (mode != WeightMode::Equal).then(|| Weighting {
        mode,
        lookback: spec.lookback.clamp(2, crate::MAX_LOOKBACK),
        rebalance: spec.rebalance,
        ..Weighting::default()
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
    Ok(Pool {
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
    })
}

impl Pool {
    /// Every candidate blend, in the order the plain search has always tried them.
    fn picks(&self, max_sleeves: usize) -> Vec<Pick> {
        let mut out = Vec::new();
        let offs: Vec<Option<usize>> = std::iter::once(None)
            .chain((self.n_on..self.all.len()).map(Some))
            .collect();
        for set in subsets(self.n_on, max_sleeves) {
            for (ri, rule) in self.rules.iter().enumerate() {
                let always_on = matches!(rule, Rule::Two { sma: 0, vix, filters } if *vix <= 0.0 && filters.is_empty());
                for &o in &offs {
                    if always_on && o.is_some() {
                        continue;
                    }
                    for &mode in &self.modes {
                        // One strategy takes the whole share whatever the weighting.
                        if mode != WeightMode::Equal && set.len() < 2 {
                            continue;
                        }
                        out.push(Pick {
                            set: set.clone(),
                            rule: ri,
                            off: o,
                            mode,
                        });
                    }
                }
            }
        }
        out
    }

    /// Risk-on, neutral (half of each side) and risk-off splits of a pick over every sleeve.
    fn splits(&self, p: &Pick) -> [Vec<f64>; 3] {
        let mut w_on = vec![0.0; self.all.len()];
        for &i in &p.set {
            w_on[i] = 1.0 / p.set.len() as f64;
        }
        let mut w_off = vec![0.0; self.all.len()];
        if let Some(i) = p.off {
            w_off[i] = 1.0;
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
        let node = |id: &str, base: Vec<f64>, weighting| NodePlan {
            id: id.into(),
            base,
            weighting,
            guard: None,
            fallback: None,
        };
        Plan {
            nodes: vec![
                node("on", w_on, weighting_of(spec, p.mode)),
                node("off", w_off, None),
                node("neutral", w_mid, None),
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
        let off = p
            .off
            .map(|i| self.all[i].stat.name.clone())
            .unwrap_or_else(|| "cash".into());
        (names, rule, off)
    }

    /// The pick as a blend ready to save (no id yet).
    fn blend(&self, spec: &SearchSpec, p: &Pick, name: String, description: String) -> Blend {
        let w = 1.0 / p.set.len() as f64;
        let on_s: Vec<SleeveSpec> = p
            .set
            .iter()
            .map(|i| SleeveSpec {
                weight: w,
                ..self.all[*i].sleeve.clone()
            })
            .collect();
        let off_s: Vec<SleeveSpec> = p
            .off
            .map(|i| self.all[i].sleeve.clone())
            .into_iter()
            .collect();
        Blend {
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
                    weighting_of(spec, p.mode),
                    None,
                ),
                Rule::Three { sma } => {
                    let half = |v: &[SleeveSpec]| -> Vec<SleeveSpec> {
                        v.iter()
                            .map(|s| SleeveSpec {
                                weight: s.weight * 0.5,
                                ..s.clone()
                            })
                            .collect()
                    };
                    let mut neutral = half(&on_s);
                    neutral.extend(half(&off_s));
                    let ts = ThreeState {
                        neutral,
                        ..self.ts.clone()
                    };
                    regime_nodes3(*sma, &ts, &on_s, &off_s, weighting_of(spec, p.mode), None)
                }
            },
            updated: 0,
        }
    }

    /// ` (3-state)` or ` (+credit+breadth)` after a pick's name.
    fn rule_tag(&self, p: &Pick) -> String {
        match &self.rules[p.rule] {
            Rule::Three { .. } => " (3-state)".into(),
            Rule::Two { filters, .. } => filters.iter().map(|f| format!(" +{}", f.key())).collect(),
        }
    }
}

fn mode_tag(m: WeightMode) -> &'static str {
    match m {
        WeightMode::InverseVol => " (inverse vol)",
        WeightMode::Momentum => " (momentum)",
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
        let c = match weighting_of(spec, pick.mode) {
            None => {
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
            }
            Some(_) => {
                let plan = pool.plan(spec, &pick);
                simulate(f, &pool.ratios, &plan, &pool.labels, 1.0, pool.cost).combined
            }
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
            let wt = weighting_of(spec, r.pick.mode);
            let description = format!(
                "Found by the blend search ({:?} score). Risk on{}: {}{}. Risk off: {}.",
                spec.score,
                if rule.is_empty() {
                    " always".to_string()
                } else {
                    format!(" while {}", rule.join(" and "))
                },
                names.join(" + "),
                wt.as_ref()
                    .map(|w| format!(" ({})", w.text()))
                    .unwrap_or_default(),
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
    let modes = &pool.modes;
    if modes.iter().any(|m| *m != WeightMode::Equal) {
        notes.push(format!(
            "Besides equal shares, blends of two or more strategies were tried with {} weights over {} days, recomputed {} from each strategy's own trailing equity; every extra weighting is one more chance to fit noise.",
            modes
                .iter()
                .filter(|m| **m != WeightMode::Equal)
                .map(|m| match m {
                    WeightMode::InverseVol => "inverse-volatility",
                    _ => "momentum-tilt",
                })
                .collect::<Vec<_>>()
                .join(" and "),
            spec.lookback.clamp(2, crate::MAX_LOOKBACK),
            match spec.rebalance {
                Cadence::Never => "only on regime switches",
                Cadence::Weekly => "weekly",
                Cadence::Monthly => "monthly",
                Cadence::Quarterly => "quarterly",
            }
        ));
    }
    notes
}

#[path = "search_wf.rs"]
mod wf;
pub use wf::*;
