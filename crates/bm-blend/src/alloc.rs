//! Allocating blends: buckets of whole catalog strategies.
//!
//! Each strategy (a "sleeve") runs as its own sub-account through the normal engine, on the
//! blend's dates and costs, so its fills, option pricing and commissions are its own. At each
//! close the tree is read once on the blend's regime symbol (with `^VIX` when it asks); the
//! first `allocate` reached sets each sleeve's share of the blend's capital and the rest sits
//! in cash. Capital moves when that split changes (a regime switch), at that close, and pays
//! `slippage + commission` basis points on every dollar moved. Between switches each sleeve
//! compounds on its own.
//!
//! An ALLOCATE may also re-weight its strategies ([`crate::Weighting`]: equal, inverse
//! volatility or a momentum tilt, read from each strategy's own trailing equity) on a cadence,
//! and carry a drawdown guard ([`crate::Guard`]) that holds cash or another ALLOCATE after the
//! blend falls too far below its peak, and cap the money per underlying symbol and per sector
//! ([`crate::Caps`], applied after the weighting whenever the split is set), and scale its split
//! by a leverage overlay ([`crate::Lever`]: a volatility target and a drawdown brake; cash
//! below zero is borrowed). [`simulate`] runs all of it; live, [`live`] runs the same
//! simulation over a recent window and reads the split it ends on.

use std::collections::HashMap;

use bm_backtest::{
    BacktestRequest, BacktestResult, BarContext, Strategy, StrategyCategory, StrategyInfo,
    TradeRecord,
};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::caps::{self, Exposure};
use crate::cluster::CLUSTER_CORR;
use crate::signals::{self, Aux};
use crate::{
    evaluate, Act, Blend, Cadence, Caps, Cond, Guard, Inputs, Lever, Members, Node, Op, Operand,
    SleeveSpec, Src, Trace, WeightMode, Weighting, VOL_FLOOR,
};

/// A strategy that never trades: its run gives the calendar, the benchmark and the cash yield.
struct Idle(StrategyInfo);

impl Strategy for Idle {
    fn info(&self) -> StrategyInfo {
        self.0.clone()
    }
    fn on_bar(&mut self, _: &mut BarContext) {}
}

fn idle_info(b: &Blend) -> StrategyInfo {
    StrategyInfo {
        id: format!("blend:{}", b.id),
        name: b.name.clone(),
        category: StrategyCategory::Equity,
        citation: "Beefmaster allocating blend (strategies in buckets)".into(),
        description: b.description.clone(),
        params: vec![],
        required_symbols: b.symbols.clone(),
        optional_symbols: vec!["^IRX".into(), "^VIX".into()],
        min_symbols: 1,
        max_symbols: 1,
        synthetic_options: false,
    }
}

fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

/// Dividend/split-adjusted (high, low, close) of `bars`, sorted, with their days.
fn adjusted(bars: &[Bar]) -> (Vec<i64>, Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut v: Vec<&Bar> = bars
        .iter()
        .filter(|b| {
            [b.high, b.low, b.close, b.adj_close]
                .iter()
                .all(|x| x.is_finite() && *x > 0.0)
        })
        .collect();
    v.sort_by_key(|b| b.t);
    v.dedup_by_key(|b| b.t);
    let f = |b: &Bar| b.adj_close / b.close;
    (
        v.iter().map(|b| day(b.t)).collect(),
        v.iter().map(|b| b.high * f(b)).collect(),
        v.iter().map(|b| b.low * f(b)).collect(),
        v.iter().map(|b| b.adj_close).collect(),
    )
}

/// The shared timeline of a blend backtest: dates, cash returns and the regime series.
pub struct Frame {
    pub base: BacktestResult,
    days: Vec<i64>,
    /// Growth of cash from bar k-1 to k (1.0 at k = 0).
    cash: Vec<f64>,
    /// Annual cash yield per bar (for metrics).
    rf: Vec<f64>,
    r_days: Vec<i64>,
    high: Vec<f64>,
    low: Vec<f64>,
    close: Vec<f64>,
    vix_days: Vec<i64>,
    vix: Vec<f64>,
    /// Market-signal series ([`signals::SIGNAL_SYMBOLS`] found in the data), aligned to the
    /// regime series: index i = the last close on or before the regime's bar i.
    aux: Aux,
}

impl Frame {
    /// Run the idle strategy on the blend's regime symbol for the request's dates.
    pub fn new(
        b: &Blend,
        req: &BacktestRequest,
        data: &HashMap<String, Vec<Bar>>,
    ) -> Result<Self, String> {
        let regime = b
            .symbols
            .first()
            .ok_or("an allocating blend needs a regime symbol")?;
        let mut req = req.clone();
        req.strategy = format!("blend:{}", b.id);
        req.symbols = vec![regime.clone()];
        req.params.clear();
        let mut idle = Idle(idle_info(b));
        let base = bm_backtest::run_strategy(&req, &mut idle, std::slice::from_ref(regime), data)
            .map_err(|e| e.to_string())?;
        let n = base.t.len();
        let mut cash = vec![1.0; n];
        for (k, c) in cash.iter_mut().enumerate().skip(1) {
            *c = base.equity[k] / base.equity[k - 1];
        }
        // metrics: excess return k -> k+1 uses rf[k]; cash grew by rf[k] / 252 over it.
        let mut rf: Vec<f64> = (0..n)
            .map(|k| cash.get(k + 1).map_or(0.0, |g| (g - 1.0) * 252.0))
            .collect();
        if n > 1 {
            rf[n - 1] = rf[n - 2];
        }
        let (r_days, high, low, close) = adjusted(data.get(regime).map_or(&[][..], |v| v));
        let (vix_days, _, _, vix) = data.get("^VIX").map(|v| adjusted(v)).unwrap_or_default();
        let aux = signals::aux_for_days(&r_days, signals::SIGNAL_SYMBOLS, data);
        Ok(Self {
            days: base.t.iter().map(|t| day(*t)).collect(),
            base,
            cash,
            rf,
            r_days,
            high,
            low,
            close,
            vix_days,
            vix,
            aux,
        })
    }

    pub fn len(&self) -> usize {
        self.days.len()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }

    /// Unix time of bar `k`.
    pub fn t(&self, k: usize) -> i64 {
        self.base.t[k]
    }

    /// Walk `nodes` on the regime series as of the close of bar `k`.
    pub fn trace(&self, nodes: &[Node], k: usize) -> Trace {
        let d = self.days[k];
        let n = self.r_days.partition_point(|x| *x <= d);
        let v = self.vix_days.partition_point(|x| *x <= d);
        evaluate(
            nodes,
            &Inputs {
                high: &self.high[..n],
                low: &self.low[..n],
                close: &self.close[..n],
                vix: &self.vix[..v],
                aux: Some(&self.aux),
            },
            1,
        )
    }

    /// Growth factor of a sleeve's run from bar k-1 to k on this timeline (cash where the
    /// run has no bar).
    pub fn ratios(&self, run: &BacktestResult) -> Vec<f64> {
        let eq: HashMap<i64, f64> = run
            .t
            .iter()
            .zip(&run.equity)
            .map(|(t, e)| (day(*t), *e))
            .collect();
        (0..self.len())
            .map(|k| {
                if k == 0 {
                    return 1.0;
                }
                match (eq.get(&self.days[k - 1]), eq.get(&self.days[k])) {
                    (Some(a), Some(b)) if *a > 0.0 && b.is_finite() => b / a,
                    _ => self.cash[k],
                }
            })
            .collect()
    }

    pub fn rf(&self) -> &[f64] {
        &self.rf
    }
}

/// What the tree decided at one close: a new split (one weight per sleeve), or keep.
pub type Decision = Option<Vec<f64>>;

/// Equity of the blend, the trades (one per stretch a sleeve was held) and its exposure.
pub struct Combined {
    pub equity: Vec<f64>,
    pub trades: Vec<TradeRecord>,
    pub exposure: f64,
    pub switches: u32,
}

/// Capital in each sleeve and in cash, with one open trade per sleeve held.
struct Book {
    v: Vec<f64>,
    cash: f64,
    /// Yearly spread over the cash yield paid while cash is below zero (a [`Lever`]; 0 = none).
    borrow: f64,
    /// Per sleeve: (entry time, capital put in, pnl).
    open: Vec<Option<(i64, f64, f64)>>,
    trades: Vec<TradeRecord>,
    /// Sum over every move of the dollars moved over the blend's value then (both sides).
    turned: f64,
}

impl Book {
    fn new(m: usize, initial: f64) -> Self {
        Self {
            v: vec![0.0; m],
            cash: initial,
            borrow: 0.0,
            open: vec![None; m],
            trades: Vec::new(),
            turned: 0.0,
        }
    }

    fn total(&self) -> f64 {
        self.cash + self.v.iter().sum::<f64>()
    }

    /// Bar k-1 -> k: cash earns its yield, each sleeve its own return.
    fn grow(&mut self, f: &Frame, ratios: &[Vec<f64>], k: usize) {
        self.cash *= f.cash[k];
        if self.borrow > 0.0 && self.cash < 0.0 {
            self.cash *= 1.0 + self.borrow / 252.0;
        }
        for (s, r) in ratios.iter().enumerate() {
            // Most sleeves of a wide pool hold nothing: skip them (same result, less work).
            if self.v[s] == 0.0 {
                continue;
            }
            let g = self.v[s] * (r[k] - 1.0);
            self.v[s] += g;
            if let Some(o) = self.open[s].as_mut() {
                o.2 += g;
            }
        }
    }

    /// Largest gap between a sleeve's share of `total` and its share in the split `w`.
    fn off_by(&self, w: &[f64], total: f64) -> f64 {
        if total.is_nan() || total <= 0.0 {
            return 0.0;
        }
        self.v
            .iter()
            .zip(w)
            .map(|(v, w)| (v / total - w).abs())
            .fold(0.0, f64::max)
    }

    /// Dollars a move to the split `w` of `total` would trade.
    fn moved(&self, w: &[f64], total: f64) -> f64 {
        self.v
            .iter()
            .zip(w)
            .map(|(v, w)| (w * total - v).abs())
            .sum()
    }

    /// Move to the split `w` of `total` at the close of bar k, paying `cost_bps` on every
    /// dollar moved.
    fn set(
        &mut self,
        f: &Frame,
        w: &[f64],
        total: f64,
        k: usize,
        cost_bps: f64,
        labels: &[String],
    ) {
        let m = self.v.len();
        let moved = self.moved(w, total);
        if total > 0.0 {
            self.turned += moved / total;
        }
        let after = total - moved * cost_bps / 10_000.0;
        for s in 0..m {
            let new = w[s] * after;
            match (self.open[s].take(), new > 0.0) {
                (Some((t0, cap, pnl)), false) => self.trades.push(TradeRecord {
                    symbol: labels[s].clone(),
                    label: "sleeve".into(),
                    entry_t: t0,
                    exit_t: f.t(k),
                    pnl,
                    ret: if cap > 0.0 { pnl / cap } else { 0.0 },
                    open: false,
                }),
                (Some((t0, cap, pnl)), true) => {
                    self.open[s] = Some((t0, cap.max(new), pnl));
                }
                (None, true) => self.open[s] = Some((f.t(k), new, 0.0)),
                (None, false) => {}
            }
            self.v[s] = new;
        }
        self.cash = after - self.v.iter().sum::<f64>();
    }

    /// The trades, sleeves still held closing as open trades at bar `last`.
    fn finish(mut self, f: &Frame, labels: &[String], last: usize) -> Vec<TradeRecord> {
        let last = f.t(last);
        for (s, o) in std::mem::take(&mut self.open).into_iter().enumerate() {
            if let Some((t0, cap, pnl)) = o {
                self.trades.push(TradeRecord {
                    symbol: labels[s].clone(),
                    label: "sleeve".into(),
                    entry_t: t0,
                    exit_t: last,
                    pnl,
                    ret: if cap > 0.0 { pnl / cap } else { 0.0 },
                    open: true,
                });
            }
        }
        self.trades.sort_by_key(|t| t.entry_t);
        self.trades
    }
}

fn differs(a: &[f64], b: &[f64]) -> bool {
    a.len() != b.len() || a.iter().zip(b).any(|(x, y)| (x - y).abs() > 1e-9)
}

/// Compound the sleeves' growth with the split each close decided (applied from the next
/// bar), paying `cost_bps` on every dollar moved when the split changes.
pub fn combine(
    f: &Frame,
    ratios: &[Vec<f64>],
    decisions: &[Decision],
    labels: &[String],
    initial: f64,
    cost_bps: f64,
) -> Combined {
    let n = f.len();
    let m = ratios.len();
    let mut book = Book::new(m, initial);
    let mut target: Vec<f64> = vec![0.0; m];
    let mut equity = Vec::with_capacity(n);
    let (mut invested, mut switches) = (0usize, 0u32);
    for k in 0..n {
        if k > 0 {
            book.grow(f, ratios, k);
        }
        let total = book.total();
        if let Some(Some(w)) = decisions.get(k) {
            if w.len() == m && differs(w, &target) {
                switches += 1;
                book.set(f, w, total, k, cost_bps, labels);
                target = w.clone();
            }
        }
        if target.iter().any(|w| *w > 0.0) {
            invested += 1;
        }
        equity.push(book.total());
    }
    Combined {
        equity,
        trades: book.finish(f, labels, n.saturating_sub(1)),
        exposure: invested as f64 / n.max(1) as f64,
        switches,
    }
}

/// Follow splits set at given closes from bar `from` to bar `to` (exclusive): `moves[k]` is the
/// split set at the close of bar k (`None` = leave it). Unlike [`combine`], a split set again
/// is traded back to even when unchanged (its shares drifted). Pays `cost_bps` on every dollar
/// moved; a change of split counts as a switch. Equity starts at bar `from`; the second vector
/// is the value at each close before that close's move (so a move's cost shows).
#[allow(clippy::too_many_arguments)]
pub fn replay(
    f: &Frame,
    ratios: &[Vec<f64>],
    moves: &[Option<Vec<f64>>],
    labels: &[String],
    initial: f64,
    cost_bps: f64,
    from: usize,
    to: usize,
) -> (Combined, Vec<f64>) {
    let to = to.min(f.len());
    let m = ratios.len();
    let mut book = Book::new(m, initial);
    let mut target: Vec<f64> = vec![0.0; m];
    let mut equity = Vec::with_capacity(to.saturating_sub(from));
    let mut before = Vec::with_capacity(to.saturating_sub(from));
    let (mut invested, mut switches) = (0usize, 0u32);
    for k in from..to {
        if k > from {
            book.grow(f, ratios, k);
        }
        let total = book.total();
        before.push(total);
        if let Some(Some(w)) = moves.get(k) {
            if w.len() == m {
                let changed = differs(w, &target);
                if changed || book.moved(w, total) > 1e-9 * total.abs().max(1.0) {
                    if changed {
                        switches += 1;
                    }
                    book.set(f, w, total, k, cost_bps, labels);
                    target = w.clone();
                }
            }
        }
        if target.iter().any(|w| *w > 0.0) {
            invested += 1;
        }
        equity.push(book.total());
    }
    let c = Combined {
        equity,
        trades: book.finish(f, labels, to.max(from + 1) - 1),
        exposure: invested as f64 / to.saturating_sub(from).max(1) as f64,
        switches,
    };
    (c, before)
}

/// What the tree decided at one close, for [`simulate`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// HOLD, or no action reached: keep what is held.
    Keep,
    /// SELL: all cash.
    Cash,
    /// This ALLOCATE (index into [`Plan::nodes`]).
    Node(usize),
}

/// One ALLOCATE node over the blend's sleeves (by index).
#[derive(Debug, Clone, PartialEq)]
pub struct NodePlan {
    pub id: String,
    /// Each sleeve's share as written (0 for sleeves the node does not hold).
    pub base: Vec<f64>,
    pub weighting: Option<Weighting>,
    pub guard: Option<Guard>,
    /// Node held while the guard is tripped (`None` = cash).
    pub fallback: Option<usize>,
    /// Strategy family of each sleeve ([`crate::family`]), read by the `family` weighting
    /// (empty = every sleeve its own family).
    pub family: Vec<&'static str>,
    /// Concentration caps applied after the weighting (`None` = none).
    pub caps: Option<Caps>,
    /// Where each sleeve's money sits, read by the caps (empty = every sleeve `broad`).
    pub exposure: Vec<Exposure>,
    /// Leverage overlay on the split (`None` = off).
    pub lever: Option<Lever>,
    /// Split set by the strategies' own positions (round 23; `None` = off).
    pub members: Option<MemberPlan>,
}

/// A node's [`Members`] rule over the blend's sleeves, with the positions it reads once the
/// strategies have run ([`Plan::follow`]).
#[derive(Debug, Clone, PartialEq)]
pub struct MemberPlan {
    pub rule: Members,
    /// The sleeves whose positions it reads (by index): the node's own strategies for a
    /// concentrated pool, the signal strategies for breadth.
    pub of: Vec<usize>,
    /// Per sleeve (all of them), per close: does it hold a position for the next bar
    /// ([`positioned`]). Empty until [`Plan::follow`]: the rule then changes nothing.
    pub active: Vec<Vec<bool>>,
    /// Breadth: the level (0, 0.5 or 1) held from each close ([`breadth_levels`]).
    pub level: Vec<f64>,
}

/// Whether a strategy holds a position for the bar after each close: after the orders it sent
/// at close k, which fill at the next open, as [`held`] reads at bar k + 1 (the last close
/// reads itself). Known at close k: no look-ahead.
pub fn positioned(held: &[bool]) -> Vec<bool> {
    (0..held.len())
        .map(|k| held[(k + 1).min(held.len() - 1)])
        .collect()
}

/// The breadth level held from each close: 1 while the share of `of` positioned is at least
/// `full_at`, 0.5 from `half_at`, else 0; a level is left downwards only once the share is
/// `band` below its threshold, and raised at the first close the share reaches a higher one.
/// Reads closes up to each one only.
pub fn breadth_levels(
    active: &[Vec<bool>],
    of: &[usize],
    full_at: f64,
    half_at: f64,
    band: f64,
) -> Vec<f64> {
    let n = active.first().map_or(0, Vec::len);
    let at = |b: f64, d: f64| {
        if b >= full_at - d - 1e-12 {
            1.0
        } else if b >= half_at - d - 1e-12 {
            0.5
        } else {
            0.0
        }
    };
    let mut level = 0.0;
    (0..n)
        .map(|k| {
            let on = of.iter().filter(|&&i| active[i][k]).count();
            let b = if of.is_empty() {
                0.0
            } else {
                on as f64 / of.len() as f64
            };
            let (up, down) = (at(b, 0.0), at(b, band));
            if up > level {
                level = up;
            } else if down < level {
                level = down;
            }
            level
        })
        .collect()
}

/// Concentrate `w` (one share per sleeve) at close k: the shares of the sleeves not
/// positioned there go pro rata to the positioned ones, each to at most `cap` times its own
/// share; the rest is cash. Gross never rises above the total of `w`.
pub fn concentrate(w: &[f64], active: &[Vec<bool>], k: usize, cap: f64) -> Vec<f64> {
    let total: f64 = w.iter().sum();
    let on = |i: usize| w[i] > 0.0 && active.get(i).is_some_and(|a| a[k]);
    let inside: f64 = (0..w.len()).filter(|&i| on(i)).map(|i| w[i]).sum();
    if inside <= 1e-12 {
        return vec![0.0; w.len()];
    }
    let scale = (total / inside).min(cap);
    (0..w.len())
        .map(|i| if on(i) { w[i] * scale } else { 0.0 })
        .collect()
}

impl MemberPlan {
    /// The split `w` (as the node's weighting and caps set it) under the rule at close k.
    pub fn split(&self, w: &[f64], k: usize) -> Vec<f64> {
        if self.active.is_empty() {
            return w.to_vec();
        }
        match &self.rule {
            Members::Concentrate { cap } => concentrate(w, &self.active, k, *cap),
            Members::Breadth { .. } => {
                let l = self.level.get(k).copied().unwrap_or(0.0);
                w.iter().map(|x| x * l).collect()
            }
        }
    }

    /// How many of [`MemberPlan::of`] are positioned at close k.
    pub fn count(&self, k: usize) -> usize {
        self.of
            .iter()
            .filter(|&&i| self.active.get(i).is_some_and(|a| a.get(k) == Some(&true)))
            .count()
    }
}

/// The nodes and what the tree decided at each close.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub nodes: Vec<NodePlan>,
    pub choices: Vec<Choice>,
}

impl Plan {
    /// Every ALLOCATE of `b` over `sleeves` (by key), and the tree's walk at each close.
    pub fn of(b: &Blend, sleeves: &[SleeveSpec], f: &Frame) -> Self {
        let mut nodes: Vec<NodePlan> = Vec::new();
        let mut fallbacks: Vec<String> = Vec::new();
        let mut confirm: Vec<u32> = Vec::new();
        let capped = b
            .all_nodes()
            .iter()
            .any(|n| matches!(n, Node::Allocate { caps: Some(c), .. } if c.is_on()));
        let exposure = if capped {
            caps::exposures(sleeves)
        } else {
            Vec::new()
        };
        for n in b.all_nodes() {
            if let Node::Allocate {
                id,
                sleeves: own,
                weighting,
                guard,
                caps,
                confirm_days,
                lever,
                members,
                ..
            } = n
            {
                confirm.push(confirm_days.unwrap_or(0));
                let mut base = vec![0.0; sleeves.len()];
                for s in own {
                    if let Some(i) = sleeves.iter().position(|x| x.key() == s.key()) {
                        base[i] += s.weight;
                    }
                }
                let index = |list: &[SleeveSpec]| -> Vec<usize> {
                    let mut v: Vec<usize> = list
                        .iter()
                        .filter_map(|s| sleeves.iter().position(|x| x.key() == s.key()))
                        .collect();
                    v.sort_unstable();
                    v.dedup();
                    v
                };
                let members = members.as_ref().map(|m| MemberPlan {
                    rule: m.clone(),
                    of: match m {
                        Members::Concentrate { .. } => index(own),
                        Members::Breadth { signals, .. } => index(signals),
                    },
                    active: Vec::new(),
                    level: Vec::new(),
                });
                fallbacks.push(
                    guard
                        .as_ref()
                        .map(|g| g.fallback.trim().to_string())
                        .unwrap_or_default(),
                );
                nodes.push(NodePlan {
                    id: id.clone(),
                    base,
                    weighting: weighting.clone(),
                    guard: guard.clone(),
                    fallback: None,
                    family: sleeves.iter().map(|x| crate::family(&x.strategy)).collect(),
                    caps: caps.filter(|c| c.is_on()),
                    exposure: exposure.clone(),
                    lever: lever.clone(),
                    members,
                });
            }
        }
        let ids: Vec<String> = nodes.iter().map(|n| n.id.clone()).collect();
        for (n, fb) in nodes.iter_mut().zip(&fallbacks) {
            n.fallback = ids.iter().position(|i| i == fb);
        }
        let raw: Vec<Choice> = (0..f.len())
            .map(|k| {
                let t = f.trace(&b.nodes, k);
                if t.alloc.is_some() {
                    let id = t.action.unwrap_or_default();
                    return ids
                        .iter()
                        .position(|i| *i == id)
                        .map_or(Choice::Keep, Choice::Node);
                }
                match t.act {
                    Some(Act::Sell) => Choice::Cash,
                    _ => Choice::Keep,
                }
            })
            .collect();
        let choices = confirmed(&raw, &nodes, &confirm);
        Plan { nodes, choices }
    }

    /// Give every [`Members`] rule the strategies' positions (`held`, per sleeve per close, as
    /// [`held`] reads each run): until then such a rule changes nothing.
    pub fn follow(&mut self, held: &[Vec<bool>]) {
        for n in &mut self.nodes {
            if let Some(m) = n.members.as_mut() {
                m.active = held.iter().map(|h| positioned(h)).collect();
                m.level = match m.rule {
                    Members::Breadth {
                        full_at,
                        half_at,
                        band,
                        ..
                    } => breadth_levels(&m.active, &m.of, full_at, half_at, band),
                    Members::Concentrate { .. } => Vec::new(),
                };
            }
        }
    }
}

/// Two ALLOCATEs that set the same split (same shares, weighting and caps), such as the
/// regime builders' `off` and `off-vix`: moving between them trades nothing.
fn same_split(a: &NodePlan, b: &NodePlan) -> bool {
    a.base == b.base
        && a.weighting == b.weighting
        && a.caps == b.caps
        && a.guard == b.guard
        && a.lever == b.lever
        && a.members == b.members
}

/// The tree's choices with each ALLOCATE's switch confirmation (`confirm[i]` closes for node
/// i): the node held is left only once the tree has picked a different split at that many
/// closes in a row, and then for the latest pick. A pick of the same split (or HOLD) breaks the
/// run. 0 or 1 = the raw choices. Reads only closes up to each one (no look-ahead).
pub fn confirmed(raw: &[Choice], nodes: &[NodePlan], confirm: &[u32]) -> Vec<Choice> {
    if confirm.iter().all(|c| *c <= 1) {
        return raw.to_vec();
    }
    let same = |a: Choice, b: Choice| match (a, b) {
        (Choice::Node(i), Choice::Node(j)) => {
            i == j || (i < nodes.len() && j < nodes.len() && same_split(&nodes[i], &nodes[j]))
        }
        _ => a == b,
    };
    let mut out = Vec::with_capacity(raw.len());
    let mut held: Option<Choice> = None;
    let mut run = 0u32;
    for &c in raw {
        match (c, held) {
            (Choice::Keep, _) => {
                run = 0;
                out.push(held.unwrap_or(Choice::Keep));
            }
            (_, None) => {
                held = Some(c);
                out.push(c);
            }
            (_, Some(h)) if same(c, h) => {
                run = 0;
                out.push(h);
            }
            (_, Some(h)) => {
                run += 1;
                let need = match h {
                    Choice::Node(i) => confirm.get(i).copied().unwrap_or(0),
                    _ => 0,
                };
                if run >= need.max(1) {
                    held = Some(c);
                    run = 0;
                    out.push(c);
                } else {
                    out.push(h);
                }
            }
        }
    }
    out
}

/// A node's split at the close of bar k: its total (the sum of its shares) divided by its
/// weighting, read from each sleeve's growth over the trailing `lookback` bars up to k (too
/// little history keeps the shares as written), then held to its caps ([`caps::apply`]).
pub fn node_weights(node: &NodePlan, ratios: &[Vec<f64>], k: usize) -> Vec<f64> {
    let w = weighted(node, ratios, k);
    match &node.caps {
        Some(c) => caps::apply(&w, &node.exposure, c),
        None => w,
    }
}

/// [`node_weights`] before the caps.
fn weighted(node: &NodePlan, ratios: &[Vec<f64>], k: usize) -> Vec<f64> {
    let base = &node.base;
    let Some(w) = node.weighting.as_ref() else {
        return base.clone();
    };
    let held: Vec<usize> = (0..base.len()).filter(|&i| base[i] > 0.0).collect();
    let total: f64 = held.iter().map(|&i| base[i]).sum();
    if held.is_empty() {
        return base.clone();
    }
    let l = w.lookback.max(2) as usize;
    let window = |i: usize| &ratios[i][k + 1 - l..=k];
    let scale = |raw: Vec<(usize, f64)>| {
        let sum: f64 = raw.iter().map(|x| x.1).sum();
        let mut out = vec![0.0; base.len()];
        if sum > 1e-12 {
            for (i, x) in raw {
                out[i] = total * x / sum;
            }
        }
        out
    };
    match w.mode {
        WeightMode::Fixed => base.clone(),
        WeightMode::Equal => scale(held.iter().map(|&i| (i, 1.0)).collect()),
        WeightMode::InverseVol if k >= l => scale(
            held.iter()
                .map(|&i| {
                    let r: Vec<f64> = window(i).iter().map(|g| g - 1.0).collect();
                    let mean = r.iter().sum::<f64>() / r.len() as f64;
                    let var =
                        r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (r.len() - 1) as f64;
                    (i, 1.0 / var.sqrt().max(VOL_FLOOR))
                })
                .collect(),
        ),
        WeightMode::Momentum if k >= l => scale(
            held.iter()
                .map(|&i| {
                    let ret = window(i).iter().product::<f64>() - 1.0;
                    (i, base[i] * (1.0 + w.tilt * ret).max(0.0))
                })
                .collect(),
        ),
        WeightMode::Cluster if k >= l => {
            let rets: Vec<Vec<f64>> = held
                .iter()
                .map(|&i| window(i).iter().map(|g| g - 1.0).collect())
                .collect();
            let (shares, _) = crate::cluster::risk_budget(&rets, CLUSTER_CORR, VOL_FLOOR);
            scale(held.iter().copied().zip(shares).collect())
        }
        WeightMode::InverseVol | WeightMode::Momentum | WeightMode::Cluster => base.clone(),
        WeightMode::Family => {
            let fam = |i: usize| node.family.get(i).copied().unwrap_or("");
            // Families in order of first appearance; a missing family map = each its own.
            let mut groups: Vec<Vec<usize>> = Vec::new();
            for &i in &held {
                match groups
                    .iter_mut()
                    .find(|g| !node.family.is_empty() && fam(g[0]) == fam(i))
                {
                    Some(g) => g.push(i),
                    None => groups.push(vec![i]),
                }
            }
            let part = total / groups.len() as f64;
            let mut out = vec![0.0; base.len()];
            for g in &groups {
                let raw: Vec<f64> = if w.tilt > 0.0 && k >= l {
                    g.iter()
                        .map(|&i| {
                            let ret = window(i).iter().product::<f64>() - 1.0;
                            (1.0 + w.tilt * ret).max(0.0)
                        })
                        .collect()
                } else {
                    vec![1.0; g.len()]
                };
                let sum: f64 = raw.iter().sum();
                for (j, &i) in g.iter().enumerate() {
                    out[i] = if sum > 1e-12 {
                        part * raw[j] / sum
                    } else {
                        part / g.len() as f64
                    };
                }
            }
            out
        }
    }
}

/// Where a simulation ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The node the tree last decided (`None` = cash, or nothing decided yet).
    pub decided: Option<usize>,
    /// What the target split belongs to: `Some(Some(node))`, `Some(None)` = cash, `None` =
    /// nothing decided yet.
    pub held: Option<Option<usize>>,
    /// Target share of each sleeve, as last set.
    pub target: Vec<f64>,
    /// Bar the target was last set (a switch or a rebalance).
    pub last_set: Option<usize>,
    pub tripped: bool,
    /// Below the guard's peak (0..1) while the decided node has a guard.
    pub drawdown: f64,
}

pub struct Simulated {
    pub combined: Combined,
    pub state: State,
    /// Every close the split was set (a switch or a rebalance) and the split set there.
    pub sets: Vec<(usize, Vec<f64>)>,
    /// Why each of [`Simulated::sets`] happened (same order and length).
    pub causes: Vec<SetCause>,
    /// Moves back to a node's weighting on its cadence (switches not counted).
    pub rebalances: u32,
    pub guard_trips: u32,
    /// Moves made because the strategies' positions changed the split ([`Members`]).
    pub member_moves: u32,
    /// Allocator turnover: the dollars moved at every set over the blend's value then, summed
    /// (both sides of each move: a full switch from one strategy to another is 2).
    pub turnover: f64,
}

/// Why the split was set at a close: the tree switched nodes, a node's cadence traded it back to
/// target, or the drawdown guard tripped or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetKind {
    Switch,
    Rebalance,
    Guard,
    /// The strategies' positions changed the split ([`Members`]).
    Members,
}

/// One set of the split: why, and the node held before and after (`None` = cash or nothing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetCause {
    pub kind: SetKind,
    pub from: Option<usize>,
    pub to: Option<usize>,
}

/// A tripped drawdown guard: when, and the split it left, valued on paper from then on.
#[derive(Debug, Clone)]
struct Tripped {
    at: usize,
    split: Vec<f64>,
    value: f64,
    low: f64,
}

/// The drawdown brake of a [`Lever`] on the blend's own close equity (as `bm-backtest`'s
/// `consensus_lev_braked` brakes its own).
#[derive(Debug, Clone, Copy, Default)]
struct LeverBrake {
    peak: f64,
    /// Braked until this bar (exclusive).
    until: Option<usize>,
}

impl LeverBrake {
    /// After the close of bar `k` with equity `eq`: (braked, tripped or released at this
    /// close). Trips when `eq` is `brake_dd` or more under the running peak, holds
    /// `cooldown_days` bars, then the peak restarts from the equity of the bar it ends.
    fn step(&mut self, eq: f64, k: usize, l: &Lever) -> (bool, bool) {
        if let Some(u) = self.until {
            if k < u {
                return (true, false);
            }
            self.until = None;
            self.peak = eq;
            return (false, true);
        }
        self.peak = self.peak.max(eq);
        if eq <= (1.0 - l.brake_dd) * self.peak {
            self.until = Some(k + l.cooldown_days as usize);
            return (true, true);
        }
        (false, false)
    }
}

/// Kelly limit of one series of daily excess returns over cash: `kelly x S / vol`, with `S`
/// the annualised Sharpe of `sharpe_on` shrunk by the days it traded (`S x d / (d + 20)`, at
/// least 0) and `vol` the annualised volatility of `vol_on`. `None` (no cap) with under
/// [`crate::KELLY_MIN_DAYS`] returns or no variance.
fn kelly_limit(kelly: f64, sharpe_on: &[f64], vol_on: &[f64]) -> Option<f64> {
    if sharpe_on.len() < crate::KELLY_MIN_DAYS || vol_on.len() < 2 {
        return None;
    }
    let sd = crate::cluster::stdev(sharpe_on);
    let vol = crate::cluster::stdev(vol_on) * 252f64.sqrt();
    if sd <= 1e-12 || vol <= 1e-12 {
        return None;
    }
    let mean = sharpe_on.iter().sum::<f64>() / sharpe_on.len() as f64;
    let d = sharpe_on.iter().filter(|x| x.abs() > 1e-12).count() as f64;
    let s = mean / sd * 252f64.sqrt() * d / (d + crate::KELLY_SHRINK_DAYS);
    Some(kelly * s.max(0.0) / vol)
}

/// Daily excess returns over cash of the split `w` (each strategy's own return minus the
/// cash yield, weighted) from bar `from` to bar `k`.
fn excess(w: &[f64], f: &Frame, ratios: &[Vec<f64>], from: usize, k: usize) -> Vec<f64> {
    (from..=k)
        .map(|j| {
            w.iter()
                .zip(ratios)
                .filter(|(x, _)| **x != 0.0)
                .map(|(x, r)| x * (r[j] - f.cash[j]))
                .sum()
        })
        .collect()
}

/// The two trailing windows of a Kelly cap at bar `k`: the Sharpe's ([`crate::KELLY_LOOKBACK`]
/// closes) and the volatility's (the overlay's `lookback`), as start bars.
fn kelly_windows(l: &Lever, k: usize) -> (usize, usize) {
    (
        (k + 1).saturating_sub(crate::KELLY_LOOKBACK).max(1),
        (k + 1).saturating_sub(l.lookback as usize).max(1),
    )
}

/// A [`Lever`]'s Kelly cap on each strategy of the split `w` at the close of bar `k`: each
/// share held to at most the Kelly limit of that strategy's own returns (the rest is cash).
/// Reads bars up to `k` only; unchanged when the cap is off.
pub fn kelly_sleeves(l: &Lever, w: &mut [f64], f: &Frame, ratios: &[Vec<f64>], k: usize) {
    let Some(kelly) = l.kelly else { return };
    let (sf, vf) = kelly_windows(l, k);
    for (i, x) in w.iter_mut().enumerate() {
        if *x <= 0.0 || k < 1 {
            continue;
        }
        let r: Vec<f64> = (sf..=k).map(|j| ratios[i][j] - f.cash[j]).collect();
        let v = &r[vf - sf..];
        if let Some(cap) = kelly_limit(kelly, &r, v) {
            *x = x.min(cap);
        }
    }
}

/// A [`Lever`]'s Kelly cap on the multiple of the (sleeve-capped) split `w` at the close of bar
/// `k`: the Kelly limit of the split's own excess returns over its gross, rounded down to 0.05
/// (`None` = no cap: off, too little history or no variance).
fn kelly_multiple(l: &Lever, w: &[f64], f: &Frame, ratios: &[Vec<f64>], k: usize) -> Option<f64> {
    let kelly = l.kelly?;
    if k < 1 {
        return None;
    }
    let (sf, vf) = kelly_windows(l, k);
    let r = excess(w, f, ratios, sf, k);
    let cap = kelly_limit(kelly, &r, &r[vf - sf..])?;
    Some((cap * 20.0 + 1e-9).floor() / 20.0)
}

/// The multiple a [`Lever`] puts on the unscaled split `w` at the close of bar `k`: `max`, or
/// with a volatility target, the target over the annualised volatility of `w`'s daily returns
/// (each strategy's own return, the rest at the cash yield) over the trailing `lookback` bars up
/// to `k`, capped at `max` and rounded down to 0.05 (1, capped at `max`, while there are under
/// `lookback` / 2 returns); at most the Kelly cap's multiple when it is on ([`Lever::kelly`]);
/// at most `brake_to` while `braked`. Reads bars up to `k` only.
pub fn lever_multiple(
    l: &Lever,
    w: &[f64],
    f: &Frame,
    ratios: &[Vec<f64>],
    k: usize,
    braked: bool,
) -> f64 {
    let mut x = l.max;
    if l.target_vol > 0.0 {
        let from = (k + 1).saturating_sub(l.lookback as usize).max(1);
        let invested: f64 = w.iter().sum();
        let r: Vec<f64> = (from..=k)
            .map(|j| {
                w.iter()
                    .zip(ratios)
                    .map(|(x, r)| x * (r[j] - 1.0))
                    .sum::<f64>()
                    + (1.0 - invested) * (f.cash[j] - 1.0)
            })
            .collect();
        x = if r.len() < (l.lookback as usize / 2).max(2) {
            l.max.min(1.0)
        } else {
            let n = r.len() as f64;
            let mean = r.iter().sum::<f64>() / n;
            let vol =
                (r.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0) * 252.0).sqrt();
            if vol > 1e-9 {
                ((l.target_vol / vol).min(l.max) * 20.0).floor() / 20.0
            } else {
                l.max
            }
        };
    }
    if let Some(cap) = kelly_multiple(l, w, f, ratios, k) {
        x = x.min(cap);
    }
    if braked {
        x = x.min(l.brake_to);
    }
    x.max(0.0)
}

/// Run a plan: each close, the tree's choice (or the guard's fallback while tripped) sets the
/// split, recomputed by the node's weighting when it is entered and on its cadence; capital
/// moves only when the split changes and pays `cost_bps` on every dollar moved. With fixed
/// shares and no cadence or guard this is exactly [`combine`].
pub fn simulate(
    f: &Frame,
    ratios: &[Vec<f64>],
    plan: &Plan,
    labels: &[String],
    initial: f64,
    cost_bps: f64,
) -> Simulated {
    simulate_range(f, ratios, plan, labels, initial, cost_bps, 0, f.len())
}

/// [`simulate`] from bar `from` to bar `to` (exclusive), starting in cash at `from`: what the
/// plan would have done had it started there. Equity is indexed from `from`; weightings still
/// read trailing bars before it (they are in the past).
#[allow(clippy::too_many_arguments)]
pub fn simulate_range(
    f: &Frame,
    ratios: &[Vec<f64>],
    plan: &Plan,
    labels: &[String],
    initial: f64,
    cost_bps: f64,
    from: usize,
    to: usize,
) -> Simulated {
    let to = to.min(f.len());
    let span = to.saturating_sub(from);
    let m = ratios.len();
    let mut sets: Vec<(usize, Vec<f64>)> = Vec::new();
    let mut causes: Vec<SetCause> = Vec::new();
    let nodes = &plan.nodes;
    let mut book = Book::new(m, initial);
    let mut target: Vec<f64> = vec![0.0; m];
    let mut equity = Vec::with_capacity(span);
    let (mut invested, mut switches, mut rebalances, mut trips) = (0usize, 0u32, 0u32, 0u32);
    let mut decided: Option<Option<usize>> = None;
    let mut held: Option<Option<usize>> = None;
    let mut last_set: Option<usize> = None;
    // Last close the cadence was checked (= `last_set` unless a band skipped a rebalance).
    let mut last_check: Option<usize> = None;
    // Guard: the guarded node in force and its peak; while tripped, the bar it tripped and the
    // value (and low) of the split it left, kept on paper to see when that split recovers.
    let mut guarded: Option<usize> = None;
    let mut peak = initial;
    let mut tripped: Option<Tripped> = None;
    // Leverage overlay: its brake and the week of its last check.
    let mut brake = LeverBrake::default();
    let mut lever_week: Option<i64> = None;
    // The node's split as its weighting and caps last set it, before a [`Members`] rule.
    let mut raw: Vec<f64> = vec![0.0; m];
    let mut member_moves = 0u32;
    for k in from..to {
        if k > from {
            book.grow(f, ratios, k);
        }
        let total = book.total();
        match plan.choices.get(k) {
            Some(Choice::Cash) => decided = Some(None),
            Some(Choice::Node(i)) if *i < nodes.len() => decided = Some(Some(*i)),
            _ => {}
        }
        let g_node = decided.flatten().filter(|i| nodes[*i].guard.is_some());
        // Set when the guard itself trips or releases at this close (not when the tree moves).
        let mut guard_moved = false;
        if g_node != guarded {
            guarded = g_node;
            peak = total;
            tripped = None;
        }
        if let Some(g) = g_node.and_then(|i| nodes[i].guard.as_ref()) {
            match tripped.as_mut() {
                Some(tr) => {
                    let invested: f64 = tr.split.iter().sum();
                    tr.value *= (1.0 - invested).max(0.0) * f.cash[k]
                        + tr.split
                            .iter()
                            .zip(ratios)
                            .map(|(w, r)| w * r[k])
                            .sum::<f64>();
                    tr.low = tr.low.min(tr.value);
                    let up = g.recover > 0.0 && tr.value >= tr.low * (1.0 + g.recover);
                    let waited = g.cooldown_days > 0 && k - tr.at >= g.cooldown_days as usize;
                    if up || waited {
                        tripped = None;
                        peak = total;
                        guard_moved = true;
                    }
                }
                None => {
                    peak = peak.max(total);
                    if total < peak * (1.0 - g.max_drawdown) {
                        let i = g_node.unwrap_or_default();
                        tripped = Some(Tripped {
                            at: k,
                            split: node_weights(&nodes[i], ratios, k),
                            value: 1.0,
                            low: 1.0,
                        });
                        trips += 1;
                        guard_moved = true;
                    }
                }
            }
        }
        let want = match (&tripped, g_node) {
            (Some(_), Some(i)) => Some(nodes[i].fallback),
            _ => decided,
        };
        // Leverage overlay of the node wanted (round 19; `None` changes nothing): its brake
        // steps on this close's equity, and money borrowed pays its spread from the next bar.
        let lever = want.flatten().and_then(|i| nodes[i].lever.as_ref());
        let (mut braked, mut brake_moved) = (false, false);
        if let Some(l) = lever {
            book.borrow = l.borrow_spread;
            if l.brake_dd > 0.0 {
                (braked, brake_moved) = brake.step(total, k, l);
            }
        }
        let week = Cadence::Weekly.period(f.days[k]);
        if let Some(sel) = want {
            let cadence = sel
                .and_then(|i| nodes[i].weighting.as_ref())
                .map_or(Cadence::Never, |w| w.rebalance);
            let due = cadence != Cadence::Never
                && last_check
                    .is_some_and(|j| cadence.period(f.days[j]) != cadence.period(f.days[k]));
            let entered = held != Some(sel);
            if entered || due {
                let mut w =
                    sel.map_or_else(|| vec![0.0; m], |i| node_weights(&nodes[i], ratios, k));
                raw.clone_from(&w);
                if let Some(l) = lever {
                    kelly_sleeves(l, &mut w, f, ratios, k);
                    let x = lever_multiple(l, &w, f, ratios, k, braked);
                    w.iter_mut().for_each(|v| *v *= x);
                    lever_week = Some(week);
                }
                if let Some(mp) = sel.and_then(|i| nodes[i].members.as_ref()) {
                    w = mp.split(&raw, k);
                }
                // On its cadence the split is traded back to target even when the target is
                // unchanged: the shares have drifted with each strategy's returns.
                let drifted = due && book.moved(&w, total) > 1e-9 * total.abs().max(1.0);
                // A rebalance (not a switch) inside the node's no-trade band is skipped.
                let band = sel
                    .and_then(|i| nodes[i].weighting.as_ref())
                    .map_or(0.0, Weighting::band);
                let outside =
                    entered || brake_moved || band <= 0.0 || book.off_by(&w, total) > band;
                if (differs(&w, &target) || drifted) && outside {
                    if entered {
                        switches += 1;
                    } else {
                        rebalances += 1;
                    }
                    book.set(f, &w, total, k, cost_bps, labels);
                    sets.push((k, w.clone()));
                    causes.push(SetCause {
                        kind: if !entered && brake_moved {
                            SetKind::Guard
                        } else if !entered {
                            SetKind::Rebalance
                        } else if guard_moved {
                            SetKind::Guard
                        } else {
                            SetKind::Switch
                        },
                        from: held.flatten(),
                        to: sel,
                    });
                    target = w;
                }
                held = Some(sel);
                last_check = Some(k);
                if outside {
                    last_set = Some(k);
                }
            } else if let Some(mp) = sel.and_then(|i| nodes[i].members.as_ref()) {
                // The strategies' positions changed the split: move at this close.
                let w = mp.split(&raw, k);
                if differs(&w, &target) {
                    member_moves += 1;
                    book.set(f, &w, total, k, cost_bps, labels);
                    sets.push((k, w.clone()));
                    causes.push(SetCause {
                        kind: SetKind::Members,
                        from: held.flatten(),
                        to: sel,
                    });
                    target = w;
                    last_set = Some(k);
                }
            } else if let (Some(l), Some(i)) = (lever, sel) {
                // The overlay's own check: at a brake trip or release, and at the first close
                // of each week, when gross exposure is more than the band off the wanted one.
                if brake_moved || lever_week != Some(week) {
                    lever_week = Some(week);
                    let mut w = node_weights(&nodes[i], ratios, k);
                    kelly_sleeves(l, &mut w, f, ratios, k);
                    let x = lever_multiple(l, &w, f, ratios, k, braked);
                    w.iter_mut().for_each(|v| *v *= x);
                    let gross = if total > 0.0 {
                        book.v.iter().sum::<f64>() / total
                    } else {
                        0.0
                    };
                    if brake_moved || (gross - w.iter().sum::<f64>()).abs() > l.band {
                        rebalances += 1;
                        book.set(f, &w, total, k, cost_bps, labels);
                        sets.push((k, w.clone()));
                        causes.push(SetCause {
                            kind: if brake_moved {
                                SetKind::Guard
                            } else {
                                SetKind::Rebalance
                            },
                            from: held.flatten(),
                            to: sel,
                        });
                        target = w;
                        last_set = Some(k);
                    }
                }
            }
        }
        if target.iter().any(|w| *w > 0.0) {
            invested += 1;
        }
        equity.push(book.total());
    }
    let last = equity.last().copied().unwrap_or(initial);
    let state = State {
        decided: decided.flatten(),
        held,
        target,
        last_set,
        tripped: tripped.is_some(),
        drawdown: if guarded.is_some() && peak > 0.0 {
            (1.0 - last / peak).max(0.0)
        } else {
            0.0
        },
    };
    let turnover = book.turned;
    Simulated {
        combined: Combined {
            equity,
            trades: book.finish(f, labels, to.max(from + 1) - 1),
            exposure: invested as f64 / span.max(1) as f64,
            switches,
        },
        state,
        sets,
        causes,
        rebalances,
        guard_trips: trips,
        member_moves,
        turnover,
    }
}

/// The split a trace decides over `sleeves` (by key): `Some` for ALLOCATE or SELL, `None` to
/// keep the current one (HOLD, or no action reached).
pub fn decision(t: &Trace, sleeves: &[SleeveSpec]) -> Decision {
    if let Some(a) = &t.alloc {
        let mut w = vec![0.0; sleeves.len()];
        for s in a {
            if let Some(i) = sleeves.iter().position(|x| x.key() == s.key()) {
                w[i] += s.weight;
            }
        }
        return Some(w);
    }
    match t.act {
        Some(Act::Sell) => Some(vec![0.0; sleeves.len()]),
        _ => None,
    }
}

/// Whether a strategy's run holds anything at the close of each bar of `f`: a stock or option
/// trade is held from its entry fill's day up to, not including, its exit fill's day (a trade
/// still open at the end, through the last bar).
pub fn held(f: &Frame, run: &BacktestResult) -> Vec<bool> {
    let mut out = vec![false; f.len()];
    for tr in &run.trades {
        let lo = f.days.partition_point(|d| *d < day(tr.entry_t));
        let hi = if tr.open {
            f.len()
        } else {
            f.days.partition_point(|d| *d < day(tr.exit_t))
        };
        for x in out.iter_mut().take(hi).skip(lo) {
            *x = true;
        }
    }
    out
}

/// A strategy's growth per bar (`own`, as [`Frame::ratios`]) with the money it leaves idle held
/// in another strategy (`park`, round 22): over each bar it holds nothing at either close (its
/// own growth is then the cash yield's) it grows as `park` does instead. The money moves at the
/// close before such a stretch and at the close it ends, paying `cost_bps` when `park` holds
/// something at that close (into a flat `park` it waits as `park`'s cash, which `park`'s own
/// trades then pay for). Causal: whether a strategy holds anything at a close is set by the
/// orders it sent at the close before.
pub fn idle_ratios(
    own: &[f64],
    own_held: &[bool],
    park: &[f64],
    park_held: &[bool],
    cost_bps: f64,
) -> Vec<f64> {
    let mut out = own.to_vec();
    let mut parked = false;
    for k in 1..out.len() {
        let flat = !own_held[k - 1] && !own_held[k];
        if flat {
            out[k] = park[k];
        }
        if flat != parked {
            if park_held[k - 1] {
                out[k] *= 1.0 - cost_bps / 10_000.0;
            }
            parked = flat;
        }
    }
    out
}

/// The blend's strategy for idle money (round 22), by index into `sleeves`, and the strategies
/// whose idle money it holds (the members of the ALLOCATE carrying it, itself excluded).
pub fn idle_plan(b: &Blend, sleeves: &[SleeveSpec]) -> Option<(usize, Vec<usize>)> {
    let pos = |s: &SleeveSpec| sleeves.iter().position(|x| x.key() == s.key());
    b.all_nodes().into_iter().find_map(|n| match n {
        Node::Allocate {
            sleeves: own,
            idle: Some(x),
            ..
        } => {
            let j = pos(x)?;
            let mut members: Vec<usize> = own.iter().filter_map(pos).filter(|i| *i != j).collect();
            members.dedup();
            Some((j, members))
        }
        _ => None,
    })
}

/// An allocating blend run on one window: the timeline, its strategies' own runs and the
/// combined simulation.
pub struct Run {
    pub frame: Frame,
    pub sleeves: Vec<SleeveSpec>,
    pub runs: Vec<BacktestResult>,
    pub plan: Plan,
    pub sim: Simulated,
    /// Per sleeve: does its run hold anything at each close ([`held`]).
    pub held: Vec<Vec<bool>>,
    /// The strategy for idle money and the strategies it holds idle money of ([`idle_plan`]).
    pub idle: Option<(usize, Vec<usize>)>,
    /// Per sleeve: its growth from bar k-1 to k as the simulation compounded it ([`Frame::ratios`],
    /// with idle money parked where the blend says).
    pub ratios: Vec<Vec<f64>>,
}

impl Run {
    /// Capital-weighted time in market: the mean, over the window's closes, of the blend's
    /// share in strategies that hold something at that close (each at its share as last set;
    /// a strategy's idle money parked in the idle-money strategy counts while that one holds
    /// something). Cash and the shares of flat strategies count as out of the market.
    pub fn time_in_market(&self) -> f64 {
        let n = self.frame.len();
        if n == 0 {
            return 0.0;
        }
        let mut parked = vec![false; self.sleeves.len()];
        if let Some((_, members)) = &self.idle {
            for &i in members {
                parked[i] = true;
            }
        }
        let park = self.idle.as_ref().map(|x| x.0);
        let mut w: Vec<f64> = vec![0.0; self.sleeves.len()];
        let mut sets = self.sim.sets.iter().peekable();
        let mut sum = 0.0;
        for k in 0..n {
            while let Some((at, split)) = sets.next_if(|(at, _)| *at <= k) {
                debug_assert!(*at <= k);
                w.clone_from(split);
            }
            for (s, x) in w.iter().enumerate() {
                let on = self.held[s][k] || (parked[s] && park.is_some_and(|j| self.held[j][k]));
                if on {
                    sum += x;
                }
            }
        }
        sum / n as f64
    }

    /// Effective number of bets ([`crate::cluster::effective_bets`]) of the split held at each
    /// close, on the covariance of the strategies' daily returns over the whole window, averaged
    /// over the closes with money invested. `None` when nothing was invested. Descriptive only:
    /// it reads the whole window and never feeds a decision.
    pub fn effective_bets(&self) -> Option<f64> {
        let n = self.frame.len();
        let m = self.sleeves.len();
        if n < 3 || m == 0 {
            return None;
        }
        let rets: Vec<Vec<f64>> = self
            .ratios
            .iter()
            .map(|r| r[1..n].iter().map(|g| g - 1.0).collect())
            .collect();
        let cov = crate::cluster::covariance(&rets);
        let (mut sum, mut days) = (0.0, 0usize);
        let mut sets = self.sim.sets.iter().peekable();
        let mut w: Vec<f64> = vec![0.0; m];
        let mut cached: Option<f64> = None;
        for k in 0..n {
            let mut changed = false;
            while let Some((_, split)) = sets.next_if(|(at, _)| *at <= k) {
                w.clone_from(split);
                changed = true;
            }
            if changed {
                cached = crate::cluster::effective_bets(&cov, &w);
            }
            if let Some(e) = cached {
                sum += e;
                days += 1;
            }
        }
        (days > 0).then(|| sum / days as f64)
    }
}

/// Run every strategy of `b` on `req`'s dates and combine them as the tree (and each node's
/// weighting and guard) says.
pub fn run(
    b: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<Run, String> {
    let frame = Frame::new(b, req, data)?;
    if frame.is_empty() {
        return Err("no bars in the requested window".into());
    }
    let sleeves = b.sleeves();
    let mut runs = Vec::new();
    let mut ratios = Vec::new();
    for s in &sleeves {
        let r =
            bm_backtest::run(&s.request(req), data).map_err(|e| format!("{}: {e}", s.label()))?;
        ratios.push(frame.ratios(&r));
        runs.push(r);
    }
    let held: Vec<Vec<bool>> = runs.iter().map(|r| held(&frame, r)).collect();
    let cost = req.slippage_bps + req.commission_bps;
    let idle = idle_plan(b, &sleeves);
    if let Some((j, members)) = &idle {
        let park = ratios[*j].clone();
        for &i in members {
            ratios[i] = idle_ratios(&ratios[i], &held[i], &park, &held[*j], cost);
        }
    }
    let mut plan = Plan::of(b, &sleeves, &frame);
    plan.follow(&held);
    let labels: Vec<String> = sleeves.iter().map(SleeveSpec::label).collect();
    let sim = simulate(&frame, &ratios, &plan, &labels, req.initial_cash, cost);
    Ok(Run {
        frame,
        sleeves,
        runs,
        plan,
        sim,
        held,
        idle,
        ratios,
    })
}

fn date(t: i64) -> String {
    let (y, m, d) = bm_backtest::indicators::civil_from_days(day(t));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Backtest an allocating blend over daily bars keyed by symbol.
pub fn backtest(
    b: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult, String> {
    let blend_run = run(b, req, data)?;
    let in_market = blend_run.time_in_market();
    let effective_bets = blend_run.effective_bets();
    let Run {
        frame: f,
        sleeves,
        runs,
        plan,
        sim,
        idle,
        ..
    } = blend_run;
    let cost = req.slippage_bps + req.commission_bps;
    let c = sim.combined;
    let mut r = bm_backtest::with_equity(&f.base, c.equity, f.rf(), c.trades, c.exposure)
        .map_err(|e| e.to_string())?;
    r.strategy = format!("blend:{}", b.id);
    r.name = b.name.clone();
    let mut syms = b.symbols.clone();
    for run in &runs {
        for s in &run.symbols {
            if !syms.contains(s) {
                syms.push(s.clone());
            }
        }
    }
    r.symbols = syms;
    r.hold = Vec::new();
    r.effective_bets = effective_bets;
    r.synthetic_option_prices = runs.iter().any(|x| x.synthetic_option_prices);
    let mut notes = vec![format!(
        "Allocating blend: each of {} strategies ran as its own sub-account on these dates; the tree, read on {} at each close, moved capital between them at that close ({} switches, {cost:.1} bps on every dollar moved).",
        sleeves.len(),
        b.symbols[0],
        c.switches
    )];
    for n in &plan.nodes {
        if let Some(w) = n.weighting.as_ref().filter(|w| w.is_dynamic()) {
            notes.push(format!(
                "ALLOCATE `{}`: {}, from each strategy's own trailing equity (no look-ahead: read at the close it trades).",
                n.id,
                w.text()
            ));
        }
        if let Some(g) = &n.guard {
            notes.push(format!("ALLOCATE `{}`: {}.", n.id, g.text()));
        }
        if let Some(l) = n.lever.as_ref().filter(|l| l.kelly.is_some()) {
            notes.push(format!(
                "ALLOCATE `{}`: {} (Sharpe over cash of the trailing {} closes shrunk by days traded, volatility over {} closes; read at the close it trades, checked weekly).",
                n.id,
                l.text(),
                crate::KELLY_LOOKBACK,
                l.lookback
            ));
        }
        if let Some(c) = &n.caps {
            notes.push(format!(
                "ALLOCATE `{}`: {} (leveraged index ETFs count as their index; a strategy on several symbols counts an equal part on each, one with unknown symbols as broad index), trimmed after the weighting and the excess moved pro rata to strategies with room, else held in cash.",
                n.id,
                c.text()
            ));
        }
    }
    if let Some((j, members)) = &idle {
        notes.push(format!(
            "Idle money: while any of {} strategies holds nothing, its money is held in {} instead of cash, paying the same cost per dollar each time it moves in or out of a position.",
            members.len(),
            sleeves[*j].label()
        ));
    }
    for n in &plan.nodes {
        if let Some(mp) = &n.members {
            notes.push(format!(
                "ALLOCATE `{}` (round 23): {}. Read at each close from the strategies' positions after that close's orders (filled at the next open); {} moves for it, at the same cost per dollar moved.",
                n.id,
                mp.rule.text(),
                sim.member_moves
            ));
        }
    }
    let years = f.len().saturating_sub(1) as f64 / 252.0;
    if years > 0.0 && sim.turnover > 0.0 {
        notes.push(format!(
            "Allocator turnover: {:.1}x the blend a year (dollars bought plus sold over its value), about {:.2}% a year in costs.",
            sim.turnover / years,
            sim.turnover / years * cost / 100.0
        ));
    }
    notes.push(format!(
        "Time in market, weighted by each strategy's share: {:.0}% of the closes' capital sat in strategies holding a position.",
        in_market * 100.0
    ));
    if sim.rebalances > 0 {
        notes.push(format!(
            "{} scheduled rebalances back to target, at the same cost per dollar moved.",
            sim.rebalances
        ));
    }
    if plan.nodes.iter().any(|n| n.guard.is_some()) {
        notes.push(format!(
            "The drawdown guard tripped {} time{}.",
            sim.guard_trips,
            if sim.guard_trips == 1 { "" } else { "s" }
        ));
    }
    for (s, run) in sleeves.iter().zip(&runs) {
        notes.push(format!(
            "{}: alone {:.1}% CAGR, Sharpe {:.2}, max drawdown {:.1}%",
            s.label(),
            run.metrics.cagr * 100.0,
            run.metrics.sharpe,
            run.metrics.max_drawdown * 100.0
        ));
        for note in &run.notes {
            if !notes.contains(note) {
                notes.push(note.clone());
            }
        }
    }
    notes.extend(crate::missing_notes(b, data));
    if b.uses_puts() {
        notes.push("This blend holds a strategy that trades puts.".into());
    }
    r.notes = notes;
    Ok(r)
}

/// The split an allocating blend holds at the last close of a window, as its backtest over
/// that window ends: the live counterpart of [`backtest`] for weighting modes and the guard.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveSplit {
    /// The ALLOCATE whose split is held (`None` = cash, or nothing decided yet).
    pub node: Option<String>,
    /// Each sleeve at its target share of the blend (shares above 0 only). `None` = nothing
    /// decided in the window yet (keep what is held); `Some(empty)` = all cash.
    pub sleeves: Option<Vec<SleeveSpec>>,
    pub tripped: bool,
    pub drawdown: f64,
    /// One line each on the held split, the last rebalance and the guard, for the trace.
    pub facts: Vec<String>,
}

/// Simulate `b` over `req`'s window and read the split it ends on.
pub fn live(
    b: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<LiveSplit, String> {
    let Run {
        frame: f,
        sleeves,
        plan,
        sim,
        held,
        idle,
        ..
    } = run(b, req, data)?;
    let st = &sim.state;
    let node = st.held.flatten().map(|i| plan.nodes[i].id.clone());
    // Strategies for idle money: the shares of strategies that hold nothing at the last close
    // are held in it (the backtest's own idle-money rule, read at its last close).
    let mut target = st.target.clone();
    let mut idle_fact = None;
    if let (Some((j, members)), Some(last)) = (&idle, f.len().checked_sub(1)) {
        let flat: Vec<usize> = members
            .iter()
            .copied()
            .filter(|&i| target.get(i).is_some_and(|w| *w > 1e-9) && !held[i][last])
            .collect();
        let moved: f64 = flat.iter().map(|&i| target[i]).sum();
        for &i in &flat {
            target[i] = 0.0;
        }
        if let Some(w) = target.get_mut(*j) {
            *w += moved;
        }
        idle_fact = Some(format!(
            "{} of {} strategies hold nothing at the last close: their {:.0}% waits in {}",
            flat.len(),
            members.len(),
            moved * 100.0,
            sleeves[*j].label()
        ));
    }
    let split: Vec<SleeveSpec> = sleeves
        .iter()
        .zip(&target)
        .filter(|(_, w)| **w > 1e-9)
        .map(|(s, w)| SleeveSpec {
            weight: *w,
            ..s.clone()
        })
        .collect();
    let mut facts = Vec::new();
    match (st.held, &node) {
        (None, _) => facts.push("no split decided in the live window yet".into()),
        (Some(None), _) => facts.push("holding cash".into()),
        (Some(Some(i)), Some(id)) => {
            let rule = plan.nodes[i]
                .weighting
                .as_ref()
                .filter(|w| w.is_dynamic())
                .map(|w| format!(" ({})", w.text()))
                .unwrap_or_default()
                + &plan.nodes[i]
                    .caps
                    .map(|c| format!(" ({})", c.text()))
                    .unwrap_or_default();
            let since = st
                .last_set
                .map(|k| format!(", split set at the close of {}", date(f.t(k))))
                .unwrap_or_default();
            facts.push(format!("holding ALLOCATE `{id}`{rule}{since}"));
        }
        _ => {}
    }
    if st.held.flatten().is_some() {
        facts.extend(idle_fact);
    }
    if let (Some(mp), Some(last)) = (
        st.held
            .flatten()
            .and_then(|i| plan.nodes[i].members.as_ref()),
        f.len().checked_sub(1),
    ) {
        let on = mp.count(last);
        let invested: f64 = target.iter().sum();
        facts.push(match &mp.rule {
            Members::Concentrate { cap } => format!(
                "{on} of {} strategies hold a position for the next bar: the idle money is shared among them (each at most {cap}x its share), {:.0}% invested, the rest cash",
                mp.of.len(),
                invested * 100.0
            ),
            Members::Breadth { .. } => format!(
                "breadth: {on} of {} strategies hold a position for the next bar; held at {:.0}%",
                mp.of.len(),
                mp.level.get(last).copied().unwrap_or(0.0) * 100.0
            ),
        });
    }
    if let Some(g) = st.decided.and_then(|i| plan.nodes[i].guard.as_ref()) {
        facts.push(if st.tripped {
            format!(
                "drawdown guard tripped: {:.1}% below the peak (limit {:.0}%)",
                st.drawdown * 100.0,
                g.max_drawdown * 100.0
            )
        } else {
            format!(
                "drawdown guard: {:.1}% below the peak (trips at {:.0}%)",
                st.drawdown * 100.0,
                g.max_drawdown * 100.0
            )
        });
    }
    Ok(LiveSplit {
        node,
        sleeves: st.held.map(|_| split),
        tripped: st.tripped,
        drawdown: st.drawdown,
        facts,
    })
}

/// A regime switch in plain fields, for researchers and the search: own `risk_on` while the
/// regime symbol is above its `sma`-day average and the VIX is below `vix_max` (0 turns a
/// filter off), else `risk_off` (empty = cash).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct RegimeSpec {
    pub name: String,
    pub description: String,
    /// Default SPY.
    pub regime: String,
    pub sma: u32,
    pub vix_max: f64,
    pub risk_on: Vec<SleeveSpec>,
    pub risk_off: Vec<SleeveSpec>,
    /// How the risk-on strategies are weighted (absent = their fixed shares).
    #[ts(optional = nullable)]
    pub weighting: Option<Weighting>,
    /// Drawdown guard while risk is on; its `fallback` may be `off` (the risk-off strategies),
    /// `neutral` (three-state only) or empty (cash).
    #[ts(optional = nullable)]
    pub guard: Option<Guard>,
    /// More risk-on filters (two-state only): risk is on only while every one holds too.
    pub filters: Vec<RegimeFilter>,
    /// Three states instead of two: the risk-on score (trend over SMA `sma` or 200, VIX term
    /// structure, credit, breadth) picks bull (`risk_on`), neutral or bear (`risk_off`).
    /// `vix_max` and `filters` do not apply then.
    #[ts(optional = nullable)]
    pub three_state: Option<ThreeState>,
    /// Concentration caps on the risk-on strategies (absent = none).
    #[ts(optional = nullable)]
    pub caps: Option<Caps>,
    /// How the risk-off strategies are weighted (every risk-off ALLOCATE; absent = their fixed
    /// shares), e.g. inverse volatility across a diversified risk-off side.
    #[ts(optional = nullable)]
    pub risk_off_weighting: Option<Weighting>,
    /// Switch confirmation on every ALLOCATE: the split held is left only after the tree has
    /// picked a different one at this many closes in a row (0 or 1 = at the first close, the
    /// old behavior). Damps whipsaws of the SMA, VIX and signal switches, exits included.
    pub confirm_days: u32,
    /// Re-entry confirmation: the risk-off (and neutral) splits are left only after the tree has
    /// picked another at this many closes in a row, while risk-on is still left at the first
    /// close (0 or 1 = off). Exits stay fast; whipsaw re-entries wait.
    pub reentry_days: u32,
    /// No-trade band on the scheduled rebalances of `weighting` and `risk_off_weighting`
    /// (0..0.5 of the blend; 0 = always trade back to target). See [`Weighting::band`].
    pub rebalance_band: f64,
    /// Strategy for the money the risk-on strategies leave idle (round 22; absent = cash). Only
    /// a spec with a single ALLOCATE (no switch: `sma` and `vix_max` 0, no filters) may set it.
    #[ts(optional = nullable)]
    pub idle: Option<SleeveSpec>,
    /// Split set by the risk-on strategies' own positions (round 23; absent = off): a
    /// concentrated pool or breadth timing. Single-ALLOCATE specs only, like `idle`.
    #[ts(optional = nullable)]
    pub members: Option<Members>,
}

/// A market-condition filter for a two-state regime switch: risk is on only while it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum RegimeFilter {
    /// VIX below VIX3M (volatility term structure in contango).
    VixTerm,
    /// HYG / IEF above its 50-day average.
    Credit,
    /// RSP / SPY above its 50-day average.
    Breadth,
    /// 10-year yield above the 13-week T-bill (curve not inverted).
    Curve,
}

impl RegimeFilter {
    pub const ALL: [RegimeFilter; 4] = [
        RegimeFilter::VixTerm,
        RegimeFilter::Credit,
        RegimeFilter::Breadth,
        RegimeFilter::Curve,
    ];

    /// `vix_term`, as in node ids and JSON.
    pub fn key(self) -> &'static str {
        match self {
            RegimeFilter::VixTerm => "vix_term",
            RegimeFilter::Credit => "credit",
            RegimeFilter::Breadth => "breadth",
            RegimeFilter::Curve => "curve",
        }
    }

    /// `credit risk on (HYG/IEF above its 50-day average)`.
    pub fn text(self) -> &'static str {
        match self {
            RegimeFilter::VixTerm => "VIX below VIX3M",
            RegimeFilter::Credit => "credit risk on (HYG/IEF above its 50-day average)",
            RegimeFilter::Breadth => "breadth broad (RSP/SPY above its 50-day average)",
            RegimeFilter::Curve => "yield curve not inverted (10y above 3m)",
        }
    }

    /// The condition that holds while risk may be on.
    pub fn cond(self) -> Cond {
        let op = |src, period| Operand {
            src,
            period,
            value: 0.0,
        };
        let val = |v| Operand {
            src: Src::Value,
            period: 1,
            value: v,
        };
        let avg = signals::SCORE_AVG as u32;
        match self {
            RegimeFilter::VixTerm => Cond {
                left: op(Src::VixTerm, 1),
                op: Op::Lt,
                right: val(1.0),
            },
            RegimeFilter::Credit => Cond {
                left: op(Src::Credit, avg),
                op: Op::Gt,
                right: val(0.0),
            },
            RegimeFilter::Breadth => Cond {
                left: op(Src::Breadth, avg),
                op: Op::Gt,
                right: val(0.0),
            },
            RegimeFilter::Curve => Cond {
                left: op(Src::Curve, 1),
                op: Op::Gt,
                right: val(0.0),
            },
        }
    }
}

/// Bull / neutral / bear on the risk-on score (0..4): bull at `bull_at` or more, bear at
/// `bear_at` or fewer, neutral between. A score that cannot be read (missing data) is bear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct ThreeState {
    /// 1..=4, default 4.
    pub bull_at: u32,
    /// 0..bull_at, default 1.
    pub bear_at: u32,
    /// Held while neutral (empty = cash).
    pub neutral: Vec<SleeveSpec>,
}

impl Default for ThreeState {
    fn default() -> Self {
        Self {
            bull_at: 4,
            bear_at: 1,
            neutral: Vec::new(),
        }
    }
}

impl ThreeState {
    pub fn check(&self) -> Result<(), String> {
        if !(1..=4).contains(&self.bull_at) || self.bear_at >= self.bull_at {
            return Err(
                "a three-state regime needs 0 <= bear_at < bull_at <= 4 (risk-on signals counted)"
                    .into(),
            );
        }
        Ok(())
    }

    /// `bull at a score of 4, bear at 1 or less, neutral between`.
    pub fn text(&self) -> String {
        format!(
            "bull at a risk-on score of {} or more, bear at {} or less, neutral between",
            self.bull_at, self.bear_at
        )
    }
}

impl RegimeSpec {
    /// The blend this spec describes (validated).
    pub fn blend(&self) -> Result<Blend, String> {
        let regime = if self.regime.trim().is_empty() {
            "SPY".to_string()
        } else {
            self.regime.trim().to_uppercase()
        };
        let mut b = Blend {
            id: String::new(),
            name: if self.name.trim().is_empty() {
                "Regime blend".into()
            } else {
                self.name.chars().take(60).collect()
            },
            description: self.description.chars().take(500).collect(),
            symbols: vec![regime],
            nodes: match &self.three_state {
                Some(ts) => {
                    ts.check()?;
                    regime_nodes3(
                        if self.sma > 0 { self.sma } else { 200 },
                        ts,
                        &self.risk_on,
                        &self.risk_off,
                        self.weighting.clone(),
                        self.guard.clone(),
                    )
                }
                None => regime_nodes_full(
                    self.sma,
                    self.vix_max,
                    &self.filters,
                    &self.risk_on,
                    &self.risk_off,
                    self.weighting.clone(),
                    self.guard.clone(),
                ),
            },
            updated: 0,
        };
        set_caps(&mut b.nodes, "on", self.caps);
        if self.idle.is_some() {
            set_idle(&mut b.nodes, "on", self.idle.clone());
        }
        if self.members.is_some() {
            set_members(&mut b.nodes, "on", self.members.clone());
        }
        set_weighting_where(&mut b.nodes, &is_off_id, self.risk_off_weighting.clone());
        if self.rebalance_band > 0.0 {
            set_band(&mut b.nodes, self.rebalance_band);
        }
        if self.confirm_days > 1 {
            set_confirm_where(&mut b.nodes, &|_| true, self.confirm_days);
        }
        if self.reentry_days > 1 {
            set_confirm_where(&mut b.nodes, &|id| id != "on", self.reentry_days);
        }
        b.validate()?;
        Ok(b)
    }
}

/// `IF price > SMA(sma) -> IF VIX < vix_max -> on, else off; else off` (filters at 0 dropped).
pub fn regime_nodes(sma: u32, vix_max: f64, on: &[SleeveSpec], off: &[SleeveSpec]) -> Vec<Node> {
    regime_nodes_with(sma, vix_max, on, off, None, None)
}

/// [`regime_nodes`] with a weighting and a drawdown guard on the risk-on ALLOCATE. A guard
/// falling back to `off` uses the risk-off ALLOCATE the filters make (`off`, or `off-vix` when
/// only the VIX filter is on); with no filter there is none, so it falls back to cash.
pub fn regime_nodes_with(
    sma: u32,
    vix_max: f64,
    on: &[SleeveSpec],
    off: &[SleeveSpec],
    weighting: Option<Weighting>,
    guard: Option<Guard>,
) -> Vec<Node> {
    regime_nodes_full(sma, vix_max, &[], on, off, weighting, guard)
}

fn alloc_node(id: &str, s: &[SleeveSpec], note: &str) -> Node {
    Node::Allocate {
        id: id.into(),
        sleeves: s.to_vec(),
        note: note.into(),
        weighting: None,
        guard: None,
        caps: None,
        confirm_days: None,
        lever: None,
        idle: None,
        members: None,
    }
}

/// Set the caps of every ALLOCATE `id` in `nodes` (at any depth).
pub fn set_caps(nodes: &mut [Node], id: &str, caps: Option<Caps>) {
    for n in nodes {
        match n {
            Node::Allocate {
                id: own, caps: c, ..
            } if own == id => *c = caps,
            Node::If {
                then, otherwise, ..
            } => {
                set_caps(then, id, caps);
                set_caps(otherwise, id, caps);
            }
            Node::Prompt { children, .. } => set_caps(children, id, caps),
            _ => {}
        }
    }
}

/// Set the strategy for idle money of every ALLOCATE `id` in `nodes` (at any depth).
pub fn set_idle(nodes: &mut [Node], id: &str, idle: Option<SleeveSpec>) {
    for n in nodes {
        match n {
            Node::Allocate {
                id: own, idle: x, ..
            } if own == id => *x = idle.clone().map(Box::new),
            Node::If {
                then, otherwise, ..
            } => {
                set_idle(then, id, idle.clone());
                set_idle(otherwise, id, idle.clone());
            }
            Node::Prompt { children, .. } => set_idle(children, id, idle.clone()),
            _ => {}
        }
    }
}

/// Set the [`Members`] rule of every ALLOCATE `id` in `nodes` (at any depth).
pub fn set_members(nodes: &mut [Node], id: &str, members: Option<Members>) {
    for n in nodes {
        match n {
            Node::Allocate {
                id: own,
                members: x,
                ..
            } if own == id => x.clone_from(&members),
            Node::If {
                then, otherwise, ..
            } => {
                set_members(then, id, members.clone());
                set_members(otherwise, id, members.clone());
            }
            Node::Prompt { children, .. } => set_members(children, id, members.clone()),
            _ => {}
        }
    }
}

/// Set the no-trade band of every ALLOCATE's weighting in `nodes` (at any depth; nodes with no
/// weighting have no scheduled rebalance to skip).
pub fn set_band(nodes: &mut [Node], band: f64) {
    for n in nodes {
        match n {
            Node::Allocate {
                weighting: Some(w), ..
            } => w.band = Some(band),
            Node::If {
                then, otherwise, ..
            } => {
                set_band(then, band);
                set_band(otherwise, band);
            }
            Node::Prompt { children, .. } => set_band(children, band),
            _ => {}
        }
    }
}

/// Raise the switch confirmation of every ALLOCATE whose id `pick` accepts (at any depth) to
/// at least `days`.
pub fn set_confirm_where(nodes: &mut [Node], pick: &dyn Fn(&str) -> bool, days: u32) {
    for n in nodes {
        match n {
            Node::Allocate {
                id, confirm_days, ..
            } if pick(id) => *confirm_days = Some(confirm_days.unwrap_or(0).max(days)),
            Node::If {
                then, otherwise, ..
            } => {
                set_confirm_where(then, pick, days);
                set_confirm_where(otherwise, pick, days);
            }
            Node::Prompt { children, .. } => set_confirm_where(children, pick, days),
            _ => {}
        }
    }
}

/// A risk-off ALLOCATE of the regime builders: `off`, `off-vix` or `off-<filter>`.
pub fn is_off_id(id: &str) -> bool {
    id == "off" || id.starts_with("off-")
}

/// Set the weighting of every ALLOCATE whose id `pick` accepts (at any depth).
pub fn set_weighting_where(nodes: &mut [Node], pick: &dyn Fn(&str) -> bool, w: Option<Weighting>) {
    for n in nodes {
        match n {
            Node::Allocate {
                id, weighting: x, ..
            } if pick(id) => *x = w.clone(),
            Node::If {
                then, otherwise, ..
            } => {
                set_weighting_where(then, pick, w.clone());
                set_weighting_where(otherwise, pick, w.clone());
            }
            Node::Prompt { children, .. } => set_weighting_where(children, pick, w.clone()),
            _ => {}
        }
    }
}

/// [`regime_nodes_with`] with market-condition filters inside the trend and VIX filters: an IF
/// `f-<filter>` per filter, each falling to its own risk-off ALLOCATE `off-<filter>`. A guard
/// falling back to `off` uses the outermost risk-off ALLOCATE (none: cash).
pub fn regime_nodes_full(
    sma: u32,
    vix_max: f64,
    filters: &[RegimeFilter],
    on: &[SleeveSpec],
    off: &[SleeveSpec],
    weighting: Option<Weighting>,
    guard: Option<Guard>,
) -> Vec<Node> {
    let mut fs: Vec<RegimeFilter> = Vec::new();
    for f in filters {
        if !fs.contains(f) {
            fs.push(*f);
        }
    }
    let outer_off = if sma > 0 {
        "off".to_string()
    } else if vix_max > 0.0 {
        "off-vix".to_string()
    } else {
        fs.first()
            .map(|f| format!("off-{}", f.key()))
            .unwrap_or_default()
    };
    let guard = guard.map(|mut g| {
        let f = g.fallback.trim();
        if f == "off" || f.starts_with("off-") {
            g.fallback = outer_off.clone();
        }
        g
    });
    let mut inner = Node::Allocate {
        id: "on".into(),
        sleeves: on.to_vec(),
        note: "risk on".into(),
        weighting,
        guard,
        caps: None,
        confirm_days: None,
        lever: None,
        idle: None,
        members: None,
    };
    for f in fs.iter().rev() {
        inner = Node::If {
            id: format!("f-{}", f.key()),
            cond: f.cond(),
            then: vec![inner],
            otherwise: vec![alloc_node(
                &format!("off-{}", f.key()),
                off,
                &format!("risk off: not {}", f.text()),
            )],
        };
    }
    if vix_max > 0.0 {
        inner = Node::If {
            id: "vix".into(),
            cond: Cond {
                left: Operand {
                    src: Src::Vix,
                    period: 1,
                    value: 0.0,
                },
                op: Op::Lt,
                right: Operand {
                    src: Src::Value,
                    period: 1,
                    value: vix_max,
                },
            },
            then: vec![inner],
            otherwise: vec![alloc_node("off-vix", off, "fear: VIX high")],
        };
    }
    if sma > 0 {
        inner = Node::If {
            id: "trend".into(),
            cond: Cond {
                left: Operand::default(),
                op: Op::Gt,
                right: Operand {
                    src: Src::Sma,
                    period: sma,
                    value: 0.0,
                },
            },
            then: vec![inner],
            otherwise: vec![alloc_node("off", off, "downtrend")],
        };
    }
    vec![inner]
}

/// The risk-on score operand (trend over SMA(`sma`)).
pub fn score_operand(sma: u32) -> Operand {
    Operand {
        src: Src::RiskScore,
        period: sma.max(2),
        value: 0.0,
    }
}

/// Three states on the risk-on score: `IF score > bull_at - 0.5 -> ALLOCATE on (bull); else IF
/// score > bear_at + 0.5 -> ALLOCATE neutral; else ALLOCATE off (bear)`. Missing data makes
/// both conditions false: bear. The weighting and guard go on the bull ALLOCATE; the guard may
/// fall back to `off`, `neutral` or cash.
pub fn regime_nodes3(
    sma: u32,
    ts: &ThreeState,
    bull: &[SleeveSpec],
    bear: &[SleeveSpec],
    weighting: Option<Weighting>,
    guard: Option<Guard>,
) -> Vec<Node> {
    let guard = guard.map(|mut g| {
        let f = g.fallback.trim();
        if f.starts_with("off") {
            g.fallback = "off".into();
        } else if f == "neutral" {
            g.fallback = "neutral".into();
        }
        g
    });
    let at = |id: &str, v: f64, then: Node, otherwise: Node| Node::If {
        id: id.into(),
        cond: Cond {
            left: score_operand(sma),
            op: Op::Gt,
            right: Operand {
                src: Src::Value,
                period: 1,
                value: v,
            },
        },
        then: vec![then],
        otherwise: vec![otherwise],
    };
    vec![at(
        "bull",
        ts.bull_at as f64 - 0.5,
        Node::Allocate {
            id: "on".into(),
            sleeves: bull.to_vec(),
            note: "bull: most risk-on signals agree".into(),
            weighting,
            guard,
            caps: None,
            confirm_days: None,
            lever: None,
            idle: None,
            members: None,
        },
        at(
            "bear",
            ts.bear_at as f64 + 0.5,
            alloc_node("neutral", &ts.neutral, "neutral: signals mixed"),
            alloc_node("off", bear, "bear: few risk-on signals"),
        ),
    )]
}

#[cfg(test)]
#[path = "alloc_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "alloc_turnover_tests.rs"]
mod turnover_tests;

#[cfg(test)]
#[path = "alloc_lever_tests.rs"]
mod lever_tests;

#[cfg(test)]
#[path = "alloc_idle_tests.rs"]
mod idle_tests;

#[cfg(test)]
#[path = "alloc_members_tests.rs"]
mod members_tests;

#[cfg(test)]
#[path = "alloc_cluster_tests.rs"]
mod cluster_tests;
