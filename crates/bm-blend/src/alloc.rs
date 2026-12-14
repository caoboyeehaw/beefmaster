//! Allocating blends: buckets of whole catalog strategies.
//!
//! Each strategy (a "sleeve") runs as its own sub-account through the normal engine, on the
//! blend's dates and costs, so its fills, option pricing and commissions are its own. At each
//! close the tree is read once on the blend's regime symbol (with `^VIX` when it asks); the
//! first `allocate` reached sets each sleeve's share of the blend's capital and the rest sits
//! in cash. Capital only moves when that split changes (a regime switch), at that close, and
//! pays `slippage + commission` basis points on every dollar moved. Between switches each
//! sleeve compounds on its own.

use std::collections::HashMap;

use bm_backtest::{
    BacktestRequest, BacktestResult, BarContext, Strategy, StrategyCategory, StrategyInfo,
    TradeRecord,
};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{evaluate, Act, Blend, Cond, Inputs, Node, Op, Operand, SleeveSpec, Src, Trace};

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
    let mut v = vec![0.0; m];
    let mut cash = initial;
    let mut target: Vec<f64> = vec![0.0; m];
    let mut equity = Vec::with_capacity(n);
    let mut trades = Vec::new();
    // Per sleeve: (entry time, capital put in, pnl).
    let mut open: Vec<Option<(i64, f64, f64)>> = vec![None; m];
    let (mut invested, mut switches) = (0usize, 0u32);
    #[allow(clippy::needless_range_loop)]
    for k in 0..n {
        if k > 0 {
            cash *= f.cash[k];
            for s in 0..m {
                let g = v[s] * (ratios[s][k] - 1.0);
                v[s] += g;
                if let Some(o) = open[s].as_mut() {
                    o.2 += g;
                }
            }
        }
        let total = cash + v.iter().sum::<f64>();
        if let Some(Some(w)) = decisions.get(k) {
            if w.len() == m && w.iter().zip(&target).any(|(a, b)| (a - b).abs() > 1e-9) {
                switches += 1;
                let moved: f64 = (0..m).map(|s| (w[s] * total - v[s]).abs()).sum();
                let after = total - moved * cost_bps / 10_000.0;
                for s in 0..m {
                    let new = w[s] * after;
                    match (open[s].take(), new > 0.0) {
                        (Some((t0, cap, pnl)), false) => trades.push(TradeRecord {
                            symbol: labels[s].clone(),
                            label: "sleeve".into(),
                            entry_t: t0,
                            exit_t: f.t(k),
                            pnl,
                            ret: if cap > 0.0 { pnl / cap } else { 0.0 },
                            open: false,
                        }),
                        (Some((t0, cap, pnl)), true) => {
                            open[s] = Some((t0, cap.max(new), pnl));
                        }
                        (None, true) => open[s] = Some((f.t(k), new, 0.0)),
                        (None, false) => {}
                    }
                    v[s] = new;
                }
                cash = after - v.iter().sum::<f64>();
                target = w.clone();
            }
        }
        if target.iter().any(|w| *w > 0.0) {
            invested += 1;
        }
        equity.push(cash + v.iter().sum::<f64>());
    }
    for (s, o) in open.into_iter().enumerate() {
        if let Some((t0, cap, pnl)) = o {
            trades.push(TradeRecord {
                symbol: labels[s].clone(),
                label: "sleeve".into(),
                entry_t: t0,
                exit_t: f.t(n - 1),
                pnl,
                ret: if cap > 0.0 { pnl / cap } else { 0.0 },
                open: true,
            });
        }
    }
    trades.sort_by_key(|t| t.entry_t);
    Combined {
        equity,
        trades,
        exposure: invested as f64 / n.max(1) as f64,
        switches,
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

/// Backtest an allocating blend over daily bars keyed by symbol.
pub fn backtest(
    b: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult, String> {
    let f = Frame::new(b, req, data)?;
    if f.is_empty() {
        return Err("no bars in the requested window".into());
    }
    let sleeves = b.sleeves();
    let mut runs = Vec::new();
    let mut ratios = Vec::new();
    for s in &sleeves {
        let r =
            bm_backtest::run(&s.request(req), data).map_err(|e| format!("{}: {e}", s.label()))?;
        ratios.push(f.ratios(&r));
        runs.push(r);
    }
    let decisions: Vec<Decision> = (0..f.len())
        .map(|k| decision(&f.trace(&b.nodes, k), &sleeves))
        .collect();
    let labels: Vec<String> = sleeves.iter().map(SleeveSpec::label).collect();
    let cost = req.slippage_bps + req.commission_bps;
    let c = combine(&f, &ratios, &decisions, &labels, req.initial_cash, cost);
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
    r.synthetic_option_prices = runs.iter().any(|x| x.synthetic_option_prices);
    let mut notes = vec![format!(
        "Allocating blend: each of {} strategies ran as its own sub-account on these dates; the tree, read on {} at each close, moved capital between them at that close ({} switches, {cost:.1} bps on every dollar moved).",
        sleeves.len(),
        b.symbols[0],
        c.switches
    )];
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
    if b.uses_puts() {
        notes.push("This blend holds a strategy that trades puts.".into());
    }
    r.notes = notes;
    Ok(r)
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
            nodes: regime_nodes(self.sma, self.vix_max, &self.risk_on, &self.risk_off),
            updated: 0,
        };
        b.validate()?;
        Ok(b)
    }
}

/// `IF price > SMA(sma) -> IF VIX < vix_max -> on, else off; else off` (filters at 0 dropped).
pub fn regime_nodes(sma: u32, vix_max: f64, on: &[SleeveSpec], off: &[SleeveSpec]) -> Vec<Node> {
    let alloc = |id: &str, s: &[SleeveSpec], note: &str| Node::Allocate {
        id: id.into(),
        sleeves: s.to_vec(),
        note: note.into(),
    };
    let mut inner = alloc("on", on, "risk on");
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
            otherwise: vec![alloc("off-vix", off, "fear: VIX high")],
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
            otherwise: vec![alloc("off", off, "downtrend")],
        };
    }
    vec![inner]
}
