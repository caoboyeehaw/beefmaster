//! Streaming evaluation of a blend graph. A `Prog` is the graph compiled once (evaluation
//! order, resolved inputs and parameters); an `Engine` holds one symbol's port histories and
//! node state and is stepped one bar at a time. A node at bar t reads only columns that end
//! at bar t (or earlier bars through a Delay), so nothing can see bar t+1: it does not exist
//! yet when bar t is computed.

use crate::graph::{fmt_num, BlendGraph, NodeKind, PortType};
use crate::Act;
use bm_backtest::indicators as ind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use ts_rs::TS;

// Bar columns: open is column 0.
const HIGH: usize = 1;
const LOW: usize = 2;
const CLOSE: usize = 3;
const VOLUME: usize = 4;
const NBAR: usize = 5;
/// Histories keep at least this many bars (longest lookback is 400 plus one).
const KEEP: usize = 512;
const TRIM_AT: usize = 2048;
/// Values per sparkline.
pub const SPARK: usize = 60;

/// One bar fed to an engine; `vix` is NaN when unknown.
#[derive(Debug, Clone, Copy)]
pub struct BarIn {
    pub t: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub vix: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Sig {
    pub act: Option<Act>,
    /// Buy weight 0..1 of the blend's capital (before the split across symbols).
    pub w: f64,
    /// Node index of the action that produced it.
    pub src: u32,
}

const NOSIG: Sig = Sig {
    act: None,
    w: 0.0,
    src: u32::MAX,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Val {
    N(f64),
    B(bool),
    S(Sig),
    /// Prompt text by node index, or none.
    T(Option<u32>),
}

pub(crate) struct Hist<T> {
    off: usize,
    v: Vec<T>,
}

impl<T: Copy> Hist<T> {
    fn new() -> Self {
        Self {
            off: 0,
            v: Vec::new(),
        }
    }
    fn push(&mut self, x: T) {
        if self.v.len() >= TRIM_AT {
            let cut = self.v.len() - KEEP;
            self.v.drain(..cut);
            self.off += cut;
        }
        self.v.push(x);
    }
    pub(crate) fn at(&self, t: usize) -> Option<T> {
        self.v.get(t.checked_sub(self.off)?).copied()
    }
    fn last(&self) -> Option<T> {
        self.v.last().copied()
    }
    fn tail(&self, n: usize) -> &[T] {
        &self.v[self.v.len().saturating_sub(n)..]
    }
}

pub(crate) enum Col {
    N(Hist<f64>),
    B(Hist<bool>),
    S(Hist<Sig>),
    T(Hist<Option<u32>>),
}

impl Col {
    fn of(ty: PortType) -> Col {
        match ty {
            PortType::Bool => Col::B(Hist::new()),
            PortType::Signal => Col::S(Hist::new()),
            PortType::Text => Col::T(Hist::new()),
            PortType::Series | PortType::Any => Col::N(Hist::new()),
        }
    }
    fn push(&mut self, v: Val) {
        match (self, v) {
            (Col::N(h), Val::N(x)) => h.push(x),
            (Col::N(h), Val::B(b)) => h.push(if b { 1.0 } else { 0.0 }),
            (Col::N(h), _) => h.push(f64::NAN),
            (Col::B(h), Val::B(b)) => h.push(b),
            (Col::B(h), _) => h.push(false),
            (Col::S(h), Val::S(s)) => h.push(s),
            (Col::S(h), _) => h.push(NOSIG),
            (Col::T(h), Val::T(t)) => h.push(t),
            (Col::T(h), _) => h.push(None),
        }
    }
    pub(crate) fn at(&self, t: usize) -> Option<Val> {
        match self {
            Col::N(h) => h.at(t).map(Val::N),
            Col::B(h) => h.at(t).map(Val::B),
            Col::S(h) => h.at(t).map(Val::S),
            Col::T(h) => h.at(t).map(Val::T),
        }
    }
    fn last(&self) -> Option<Val> {
        match self {
            Col::N(h) => h.last().map(Val::N),
            Col::B(h) => h.last().map(Val::B),
            Col::S(h) => h.last().map(Val::S),
            Col::T(h) => h.last().map(Val::T),
        }
    }
    fn empty(&self) -> Val {
        match self {
            Col::N(_) => Val::N(f64::NAN),
            Col::B(_) => Val::B(false),
            Col::S(_) => Val::S(NOSIG),
            Col::T(_) => Val::T(None),
        }
    }
}

/// Where an input reads from.
#[derive(Debug, Clone, Copy)]
enum In {
    Col(usize),
    Num(f64),
    Bool(bool),
    None,
}

#[derive(Debug, Clone, Copy)]
enum Rate {
    Daily,
    Weekly,
    Monthly,
    Every(usize),
}

struct PNode {
    kind: NodeKind,
    rate: Option<Rate>,
    ins: Vec<In>,
    outs: Vec<usize>,
    /// Parameters in catalog order; choices as their option index.
    p: Vec<f64>,
    syms: Vec<String>,
}

/// A graph compiled for evaluation.
pub struct Prog {
    pub(crate) graph: BlendGraph,
    nodes: Vec<PNode>,
    order: Vec<usize>,
    col_types: Vec<PortType>,
    output: usize,
}

impl Prog {
    pub fn compile(g: &BlendGraph) -> Result<Prog, String> {
        let issues = g.issues();
        if !issues.is_empty() {
            let msgs: Vec<String> = issues.into_iter().take(3).map(|i| i.msg).collect();
            return Err(msgs.join("; "));
        }
        let order = g.order().map_err(|_| "the graph has a loop".to_string())?;
        let mut col_types = vec![PortType::Series; NBAR];
        let mut nodes: Vec<PNode> = g
            .nodes
            .iter()
            .map(|n| {
                let outs = n
                    .outputs()
                    .iter()
                    .map(|o| {
                        col_types.push(g.out_type(&n.id, &o.name));
                        col_types.len() - 1
                    })
                    .collect();
                let p = n
                    .kind
                    .spec()
                    .params
                    .iter()
                    .map(|ps| match &ps.kind {
                        crate::graph::ParamKind::Choice { options } => {
                            let v = n.text(&ps.name);
                            options.iter().position(|o| *o == v).unwrap_or(0) as f64
                        }
                        crate::graph::ParamKind::Num { .. } => n.num(&ps.name),
                        crate::graph::ParamKind::Text { .. } => 0.0,
                    })
                    .collect();
                let ins = n
                    .inputs()
                    .iter()
                    .map(|ip| match ip.default.as_str() {
                        "close" => In::Col(CLOSE),
                        "high" => In::Col(HIGH),
                        "low" => In::Col(LOW),
                        "volume" => In::Col(VOLUME),
                        "true" => In::Bool(true),
                        "false" => In::Bool(false),
                        "value" => In::Num(n.num("value")),
                        "weight param" => In::Num(n.num("weight")),
                        _ => In::None,
                    })
                    .collect();
                let syms = n
                    .text("symbols")
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .map(|s| s.trim().to_uppercase())
                    .filter(|s| !s.is_empty())
                    .collect();
                let rate = n.kind.spec().rated.then(|| match n.text("rate").as_str() {
                    "weekly" => Rate::Weekly,
                    "monthly" => Rate::Monthly,
                    "every_n" => Rate::Every(n.num("every").round().max(1.0) as usize),
                    _ => Rate::Daily,
                });
                PNode {
                    kind: n.kind,
                    rate,
                    ins,
                    outs,
                    p,
                    syms,
                }
            })
            .collect();
        for e in g.edges() {
            let col = nodes[e.from].outs[e.out];
            nodes[e.to].ins[e.inp] = In::Col(col);
        }
        let output = g
            .nodes
            .iter()
            .position(|n| n.kind == NodeKind::Output)
            .ok_or("no Output node")?;
        Ok(Prog {
            graph: g.clone(),
            nodes,
            order,
            col_types,
            output,
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct St {
    f: [f64; 6],
    k: [usize; 3],
    on: bool,
    /// Index of the last bar this node fired / was true (`usize::MAX` = never).
    last: Option<usize>,
}

/// The blend's own position in a symbol, driven by its Output.
#[derive(Debug, Clone, Copy, Default)]
struct Pos {
    weight: f64,
    entry: f64,
    bars: usize,
}

/// One symbol's evaluation state.
pub struct Engine {
    symbol: String,
    split: usize,
    cols: Vec<Col>,
    st: Vec<St>,
    /// Bars processed.
    n: usize,
    prev_t: Option<i64>,
    pos: Pos,
    /// Whether some prompt's gate was open on the latest bar.
    last_prompt: bool,
}

fn ema_step(st: &mut St, slot: usize, x: f64, n: usize) -> f64 {
    // f[slot] = ema, k-counter in f[slot+1]
    if !x.is_finite() {
        return f64::NAN;
    }
    let a = 2.0 / (n as f64 + 1.0);
    let cnt = st.f[slot + 1];
    st.f[slot] = if cnt == 0.0 {
        x
    } else {
        a * x + (1.0 - a) * st.f[slot]
    };
    st.f[slot + 1] = cnt + 1.0;
    if st.f[slot + 1] >= n as f64 {
        st.f[slot]
    } else {
        f64::NAN
    }
}

fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

fn weekday(t: i64) -> i64 {
    // 1970-01-01 was a Thursday; 1 = Monday .. 7 = Sunday.
    (day(t) + 3).rem_euclid(7) + 1
}

impl Engine {
    pub fn new(prog: &Prog, symbol: &str, split: usize) -> Self {
        Self {
            symbol: symbol.to_uppercase(),
            split: split.max(1),
            cols: prog.col_types.iter().map(|t| Col::of(*t)).collect(),
            st: vec![St::default(); prog.nodes.len()],
            n: 0,
            prev_t: None,
            pos: Pos::default(),
            last_prompt: false,
        }
    }

    /// Every column's value at bar `t`, as text (NaN-safe comparison in tests).
    #[cfg(test)]
    pub(crate) fn snapshot(&self, t: usize) -> Vec<String> {
        self.cols.iter().map(|c| format!("{:?}", c.at(t))).collect()
    }

    fn num(&self, i: In, t: usize) -> f64 {
        match i {
            In::Col(c) => match self.cols[c].at(t) {
                Some(Val::N(x)) => x,
                Some(Val::B(b)) => f64::from(u8::from(b)),
                _ => f64::NAN,
            },
            In::Num(v) => v,
            In::Bool(b) => f64::from(u8::from(b)),
            In::None => f64::NAN,
        }
    }
    fn boo(&self, i: In, t: usize) -> bool {
        match i {
            In::Col(c) => matches!(self.cols[c].at(t), Some(Val::B(true))),
            In::Bool(b) => b,
            _ => false,
        }
    }
    fn sig(&self, i: In, t: usize) -> Sig {
        match i {
            In::Col(c) => match self.cols[c].at(t) {
                Some(Val::S(s)) => s,
                _ => NOSIG,
            },
            _ => NOSIG,
        }
    }
    fn val(&self, i: In, t: usize) -> Option<Val> {
        match i {
            In::Col(c) => self.cols[c].at(t),
            In::Num(v) => Some(Val::N(v)),
            In::Bool(b) => Some(Val::B(b)),
            In::None => None,
        }
    }
    /// The last `n` values of a series input up to the current bar, if all are numbers.
    fn win(&self, i: In, n: usize) -> Option<&[f64]> {
        let In::Col(c) = i else { return None };
        let Col::N(h) = &self.cols[c] else {
            return None;
        };
        let w = h.tail(n);
        (n > 0 && w.len() == n && w.iter().all(|v| v.is_finite())).then_some(w)
    }
    fn bools(&self, i: In, n: usize) -> &[bool] {
        match i {
            In::Col(c) => match &self.cols[c] {
                Col::B(h) => h.tail(n),
                _ => &[],
            },
            _ => &[],
        }
    }

    /// Advance one bar.
    pub fn step(&mut self, prog: &Prog, bar: &BarIn) {
        let t = self.n;
        for (c, v) in [bar.open, bar.high, bar.low, bar.close, bar.volume]
            .into_iter()
            .enumerate()
        {
            self.cols[c].push(Val::N(v));
        }
        let week_new = self
            .prev_t
            .is_none_or(|p| (day(p) + 3).div_euclid(7) != (day(bar.t) + 3).div_euclid(7));
        let month_new = self
            .prev_t
            .is_none_or(|p| ind::month_key(p) != ind::month_key(bar.t));
        let mut prompted = false;
        for &i in &prog.order {
            let node = &prog.nodes[i];
            let mut st = self.st[i];
            let o = self.compute(i, node, &mut st, bar, t);
            if node.kind == NodeKind::Prompt && matches!(o[2], Val::T(Some(_))) {
                prompted = true;
            }
            self.st[i] = st;
            // Information rate: a rated source only takes a new value on its update bars.
            let fresh = match node.rate {
                Some(Rate::Weekly) => week_new,
                Some(Rate::Monthly) => month_new,
                Some(Rate::Every(k)) => t.is_multiple_of(k),
                Some(Rate::Daily) | None => true,
            };
            for (k, &c) in node.outs.iter().enumerate() {
                let v = if fresh || t == 0 {
                    o[k]
                } else {
                    self.cols[c].last().unwrap_or_else(|| self.cols[c].empty())
                };
                self.cols[c].push(v);
            }
        }
        self.last_prompt = prompted;
        // The blend's own position follows its decision.
        let s = self.decision_at(prog, t);
        match s.act {
            Some(Act::Buy) => {
                let w = s.w.clamp(0.0, 1.0) / self.split as f64;
                if self.pos.weight <= 0.0 && w > 0.0 {
                    self.pos.entry = bar.close;
                    self.pos.bars = 0;
                }
                self.pos.weight = w;
            }
            Some(Act::Sell) => self.pos.weight = 0.0,
            _ => {}
        }
        if self.pos.weight > 0.0 {
            self.pos.bars += 1;
        } else {
            self.pos = Pos::default();
        }
        self.prev_t = Some(bar.t);
        self.n += 1;
    }

    /// The Output's signal on the latest bar.
    pub(crate) fn decision(&self, prog: &Prog) -> Sig {
        self.decision_at(prog, self.n.saturating_sub(1))
    }

    fn decision_at(&self, prog: &Prog, t: usize) -> Sig {
        prog.nodes[prog.output]
            .ins
            .first()
            .map_or(NOSIG, |i| self.sig(*i, t))
    }

    /// Target weight for the symbol on the latest bar: `Some` for buy (split) and sell.
    pub(crate) fn target(&self, prog: &Prog) -> (Option<Act>, Option<f64>, u32) {
        let s = self.decision(prog);
        let target = match s.act {
            Some(Act::Buy) => Some(s.w.clamp(0.0, 1.0) / self.split as f64),
            Some(Act::Sell) => Some(0.0),
            _ => None,
        };
        (s.act, target, s.src)
    }

    pub(crate) fn last_prompted(&self) -> bool {
        self.last_prompt
    }

    pub(crate) fn bars(&self) -> usize {
        self.n
    }

    #[allow(clippy::too_many_lines)]
    fn compute(&self, i: usize, nd: &PNode, st: &mut St, bar: &BarIn, t: usize) -> [Val; 5] {
        use NodeKind as K;
        let nan = Val::N(f64::NAN);
        let mut o = [nan; 5];
        let p = &nd.p;
        let inp = |k: usize| nd.ins.get(k).copied().unwrap_or(In::None);
        let x0 = || self.num(inp(0), t);
        let per = |k: usize| p[k].round().max(1.0) as usize;
        let n = |v: Option<f64>| Val::N(v.filter(|x| x.is_finite()).unwrap_or(f64::NAN));
        let fin = |v: f64| if v.is_finite() { v } else { f64::NAN };
        let sig = |act: Act, w: f64| {
            Val::S(Sig {
                act: Some(act),
                w,
                src: i as u32,
            })
        };
        match nd.kind {
            K::Price => {
                for (k, v) in [bar.open, bar.high, bar.low, bar.close, bar.volume]
                    .into_iter()
                    .enumerate()
                {
                    o[k] = Val::N(v);
                }
            }
            K::Vix => o[0] = Val::N(bar.vix),
            K::Constant => o[0] = Val::N(p[0]),
            K::Calendar => {
                let (_, m, d) = ind::civil_from_days(day(bar.t));
                let wd = weekday(bar.t);
                let ahead = if wd >= 5 { 8 - wd } else { 1 };
                let (_, m2, _) = ind::civil_from_days(day(bar.t) + ahead);
                o[0] = Val::N(wd as f64);
                o[1] = Val::N(f64::from(m));
                o[2] = Val::N(f64::from(d));
                o[3] = Val::B(m2 != m);
            }
            K::Position => {
                let held = self.pos.weight > 0.0;
                o[0] = Val::B(held);
                o[1] = Val::N(self.pos.weight);
                o[2] = Val::N(self.pos.bars as f64);
                o[3] = Val::N(if held && self.pos.entry > 0.0 {
                    (bar.close / self.pos.entry - 1.0) * 100.0
                } else {
                    0.0
                });
            }
            K::Symbol => o[0] = Val::B(nd.syms.contains(&self.symbol)),
            K::Sma => o[0] = n(self.win(inp(0), per(0)).and_then(|w| ind::sma(w, w.len()))),
            K::Ema => o[0] = Val::N(ema_step(st, 0, x0(), per(0))),
            K::Wma => {
                o[0] = n(self.win(inp(0), per(0)).map(|w| {
                    let (mut s, mut d) = (0.0, 0.0);
                    for (k, v) in w.iter().enumerate() {
                        s += v * (k + 1) as f64;
                        d += (k + 1) as f64;
                    }
                    s / d
                }))
            }
            K::Rsi => {
                // Wilder RSI, stepwise; equal to `ind::rsi` over the whole series.
                let x = x0();
                let nn = per(0);
                let nf = nn as f64;
                if x.is_finite() {
                    if st.k[0] == 0 {
                        st.f[0] = x;
                        st.k[0] = 1;
                    } else {
                        let d = x - st.f[0];
                        st.f[0] = x;
                        let c = st.k[0];
                        st.k[0] += 1;
                        if c <= nn {
                            st.f[1] += d.max(0.0);
                            st.f[2] += (-d).max(0.0);
                            if c == nn {
                                st.f[1] /= nf;
                                st.f[2] /= nf;
                            }
                        } else {
                            st.f[1] = (st.f[1] * (nf - 1.0) + d.max(0.0)) / nf;
                            st.f[2] = (st.f[2] * (nf - 1.0) + (-d).max(0.0)) / nf;
                        }
                        if c >= nn {
                            o[0] = Val::N(if st.f[2] == 0.0 {
                                100.0
                            } else {
                                100.0 - 100.0 / (1.0 + st.f[1] / st.f[2])
                            });
                        }
                    }
                }
            }
            K::Atr => {
                // Wilder ATR, stepwise; equal to `ind::atr` over the whole series.
                let nn = per(0);
                let nf = nn as f64;
                if st.k[0] > 0 {
                    let pc = st.f[0];
                    let tr = (bar.high - bar.low)
                        .max((bar.high - pc).abs())
                        .max((bar.low - pc).abs());
                    let c = st.k[0];
                    if c <= nn {
                        st.f[1] += tr;
                        if c == nn {
                            st.f[1] /= nf;
                        }
                    } else {
                        st.f[1] = (st.f[1] * (nf - 1.0) + tr) / nf;
                    }
                    if c >= nn {
                        o[0] = Val::N(st.f[1]);
                        o[1] = Val::N(if bar.close > 0.0 {
                            st.f[1] / bar.close * 100.0
                        } else {
                            f64::NAN
                        });
                    }
                }
                st.f[0] = bar.close;
                st.k[0] += 1;
            }
            K::Macd => {
                let x = x0();
                let f = ema_step(st, 0, x, per(0));
                let s = ema_step(st, 2, x, per(1));
                let m = f - s;
                if m.is_finite() {
                    o[0] = Val::N(m);
                    let sg = ema_step(st, 4, m, per(2));
                    o[1] = Val::N(sg);
                    o[2] = Val::N(m - sg);
                }
            }
            K::Bollinger => {
                if let Some(w) = self.win(inp(0), per(0)) {
                    let m = ind::sma(w, w.len()).unwrap_or(f64::NAN);
                    let sd = ind::stdev_pop(w, w.len()).unwrap_or(f64::NAN);
                    let (u, l) = (m + p[1] * sd, m - p[1] * sd);
                    o[0] = Val::N(u);
                    o[1] = Val::N(m);
                    o[2] = Val::N(l);
                    o[3] = Val::N(if u > l {
                        fin((x0() - l) / (u - l))
                    } else {
                        f64::NAN
                    });
                }
            }
            K::Donchian => {
                let nn = per(0);
                let u = self.win(inp(0), nn).and_then(|w| ind::highest(w, w.len()));
                let l = self.win(inp(1), nn).and_then(|w| ind::lowest(w, w.len()));
                o[0] = n(u);
                o[1] = n(l);
                o[2] = n(u.zip(l).map(|(u, l)| (u + l) / 2.0));
            }
            K::Highest => {
                o[0] = n(self
                    .win(inp(0), per(0))
                    .and_then(|w| ind::highest(w, w.len())))
            }
            K::Lowest => {
                o[0] = n(self
                    .win(inp(0), per(0))
                    .and_then(|w| ind::lowest(w, w.len())))
            }
            K::Roc => {
                o[0] = n(self.win(inp(0), per(0) + 1).and_then(|w| {
                    let (base, last) = (w[0], w[w.len() - 1]);
                    if base > 0.0 {
                        Some((last / base - 1.0) * 100.0)
                    } else if base < 0.0 {
                        Some((last - base) / -base * 100.0)
                    } else {
                        None
                    }
                }))
            }
            K::Zscore => {
                o[0] = n(self.win(inp(0), per(0)).and_then(|w| {
                    let m = ind::sma(w, w.len())?;
                    let sd = ind::stdev_pop(w, w.len())?;
                    (sd > 0.0).then(|| (w[w.len() - 1] - m) / sd)
                }))
            }
            K::Stdev => {
                o[0] = n(self
                    .win(inp(0), per(0))
                    .and_then(|w| ind::stdev_pop(w, w.len())))
            }
            K::VolumeRatio => {
                o[0] = n(self.win(inp(0), per(0)).and_then(|w| {
                    let m = ind::sma(w, w.len())?;
                    (m > 0.0).then(|| w[w.len() - 1] / m)
                }))
            }
            K::Add | K::Sub | K::Mul | K::Div | K::Min | K::Max => {
                let (a, b) = (x0(), self.num(inp(1), t));
                o[0] = Val::N(fin(match nd.kind {
                    K::Add => a + b,
                    K::Sub => a - b,
                    K::Mul => a * b,
                    K::Div if b != 0.0 => a / b,
                    K::Div => f64::NAN,
                    K::Min if a.is_finite() && b.is_finite() => a.min(b),
                    K::Max if a.is_finite() && b.is_finite() => a.max(b),
                    _ => f64::NAN,
                }));
            }
            K::Abs => o[0] = Val::N(x0().abs()),
            K::Neg => o[0] = Val::N(-x0()),
            K::Round => {
                let m = 10f64.powi(p[0].round() as i32);
                o[0] = Val::N((x0() * m).round() / m);
            }
            K::Clamp => {
                let x = x0();
                o[0] = Val::N(if x.is_finite() {
                    x.max(p[0]).min(p[1])
                } else {
                    f64::NAN
                });
            }
            K::MapRange => {
                let x = x0();
                let span = p[1] - p[0];
                o[0] = Val::N(if span != 0.0 && x.is_finite() {
                    p[2] + ((x - p[0]) / span).clamp(0.0, 1.0) * (p[3] - p[2])
                } else {
                    f64::NAN
                });
            }
            K::Gt | K::Lt | K::Ge | K::Le => {
                let (a, b) = (x0(), self.num(inp(1), t));
                o[0] = Val::B(match nd.kind {
                    K::Gt => a > b,
                    K::Lt => a < b,
                    K::Ge => a >= b,
                    _ => a <= b,
                });
            }
            K::Between => {
                let x = x0();
                o[0] = Val::B(x >= p[0] && x <= p[1]);
            }
            K::CrossAbove | K::CrossBelow => {
                let (a, b) = (x0(), self.num(inp(1), t));
                let (pa, pb) = match t.checked_sub(1) {
                    Some(q) => (self.num(inp(0), q), self.num(inp(1), q)),
                    None => (f64::NAN, f64::NAN),
                };
                let all = [a, b, pa, pb].iter().all(|v| v.is_finite());
                o[0] = Val::B(
                    all && if nd.kind == K::CrossAbove {
                        a > b && pa <= pb
                    } else {
                        a < b && pa >= pb
                    },
                );
            }
            K::Changed => {
                let now = self.val(inp(0), t);
                let before = t.checked_sub(1).and_then(|q| self.val(inp(0), q));
                o[0] = Val::B(match (now, before) {
                    (Some(Val::N(a)), Some(Val::N(b))) => {
                        a.is_finite() != b.is_finite() || (a.is_finite() && a != b)
                    }
                    (Some(a), Some(b)) => a != b,
                    _ => false,
                });
            }
            K::And | K::Or | K::Xor => {
                let vals = nd.ins.iter().map(|&x| self.boo(x, t));
                o[0] = Val::B(match nd.kind {
                    K::And => vals.into_iter().all(|v| v),
                    K::Or => vals.into_iter().any(|v| v),
                    _ => vals.filter(|v| *v).count() % 2 == 1,
                });
            }
            K::Not => o[0] = Val::B(!self.boo(inp(0), t)),
            K::Latch => {
                let (set, reset) = (self.boo(inp(0), t), self.boo(inp(1), t));
                st.on = match (set, reset) {
                    (true, true) => p[0] == 1.0,
                    (true, false) => true,
                    (false, true) => false,
                    (false, false) => st.on,
                };
                o[0] = Val::B(st.on);
            }
            K::Delay => {
                let back = per(0);
                let c = match inp(0) {
                    In::Col(c) => c,
                    _ => return o,
                };
                o[0] = t
                    .checked_sub(back)
                    .and_then(|q| self.cols[c].at(q))
                    .unwrap_or_else(|| self.cols[c].empty());
            }
            K::BarsSince => {
                if self.boo(inp(0), t) {
                    st.last = Some(t);
                }
                o[0] = Val::N(st.last.map_or(f64::NAN, |l| (t - l) as f64));
            }
            K::CountTrue => {
                o[0] = Val::N(self.bools(inp(0), per(0)).iter().filter(|b| **b).count() as f64)
            }
            K::Edge => {
                let now = self.boo(inp(0), t);
                let before = t.checked_sub(1).is_some_and(|q| self.boo(inp(0), q));
                o[0] = Val::B(match p[0] as usize {
                    0 => now && !before,
                    1 => !now && before,
                    _ => now != before,
                });
            }
            K::Cooldown => {
                let fire = self.boo(inp(0), t) && st.last.is_none_or(|l| t - l > per(0));
                if fire {
                    st.last = Some(t);
                }
                o[0] = Val::B(fire);
            }
            K::HoldFor => {
                if self.boo(inp(0), t) {
                    st.last = Some(t);
                }
                o[0] = Val::B(st.last.is_some_and(|l| t - l < per(0)));
            }
            K::Pulse => o[0] = Val::B(t.is_multiple_of(per(0))),
            K::Prompt => {
                let gate = self.boo(inp(0), t);
                let yes = p[1] == 0.0;
                o[0] = Val::B(gate && yes);
                o[1] = Val::B(gate && !yes);
                o[2] = Val::T(gate.then_some(i as u32));
            }
            K::Buy => {
                let w = self.num(inp(1), t);
                o[0] = if self.boo(inp(0), t) && w.is_finite() {
                    sig(Act::Buy, w.clamp(0.0, 1.0))
                } else {
                    Val::S(NOSIG)
                };
            }
            K::Sell | K::Hold => {
                o[0] = if self.boo(inp(0), t) {
                    sig(
                        if nd.kind == K::Sell {
                            Act::Sell
                        } else {
                            Act::Hold
                        },
                        0.0,
                    )
                } else {
                    Val::S(NOSIG)
                };
            }
            K::TargetWeight => {
                let w = x0();
                o[0] = if self.boo(inp(1), t) && w.is_finite() {
                    if w <= 0.0 {
                        sig(Act::Sell, 0.0)
                    } else {
                        sig(Act::Buy, w.min(1.0))
                    }
                } else {
                    Val::S(NOSIG)
                };
            }
            K::Priority => {
                o[0] = Val::S(
                    nd.ins
                        .iter()
                        .map(|&x| self.sig(x, t))
                        .find(|s| s.act.is_some())
                        .unwrap_or(NOSIG),
                );
            }
            K::Sizing => {
                let s = self.sig(inp(0), t);
                o[0] = Val::S(if s.act == Some(Act::Buy) {
                    match self.win(inp(1), per(1) + 1) {
                        Some(w) => {
                            let r = ind::returns(w);
                            let vol =
                                ind::stdev_pop(&r, r.len()).unwrap_or(0.0) * 252f64.sqrt() * 100.0;
                            let scale = if vol > 0.0 {
                                (p[0] / vol).min(p[2])
                            } else {
                                p[2]
                            };
                            Sig {
                                w: (s.w * scale).clamp(0.0, 1.0),
                                ..s
                            }
                        }
                        None => NOSIG,
                    }
                } else {
                    s
                });
            }
            K::Output => {}
        }
        o
    }

    /// The trace of the latest bar. `detail` adds every port's value and sparkline.
    pub(crate) fn trace(&self, prog: &Prog, detail: bool) -> Trace {
        let g = &prog.graph;
        let t = self.n.saturating_sub(1);
        let (act, target, src) = self.target(prog);
        let action = (src != u32::MAX).then_some(src as usize);
        // Nodes upstream of a node (inclusive).
        let edges = g.edges();
        let up = |start: usize| {
            let mut seen = HashSet::from([start]);
            let mut stack = vec![start];
            while let Some(k) = stack.pop() {
                for e in edges.iter().filter(|e| e.to == k) {
                    if seen.insert(e.from) {
                        stack.push(e.from);
                    }
                }
            }
            seen
        };
        let out_up = up(prog.output);
        let path: HashSet<usize> = match action {
            Some(a) => {
                let mut s = up(a);
                // From the action down to the output.
                let mut stack = vec![a];
                while let Some(k) = stack.pop() {
                    for e in edges.iter().filter(|e| e.from == k) {
                        if out_up.contains(&e.to) && s.insert(e.to) {
                            stack.push(e.to);
                        }
                    }
                }
                s.insert(prog.output);
                s
            }
            None => out_up.clone(),
        };
        let mut tr = Trace {
            act,
            target,
            action: action.map(|a| g.nodes[a].id.clone()),
            bars: self.n as u32,
            ..Trace::default()
        };
        let in_label = |k: usize, inp: usize| -> String {
            match edges.iter().find(|e| e.to == k && e.inp == inp) {
                Some(e) => {
                    let f = &g.nodes[e.from];
                    let outs = f.outputs();
                    if outs.len() > 1 {
                        format!("{} {}", f.label(), outs[e.out].label)
                    } else {
                        f.label()
                    }
                }
                None => g.nodes[k].inputs()[inp].default.clone(),
            }
        };
        let show = |v: Option<Val>| -> String {
            match v {
                Some(Val::N(x)) => fmt_num(x),
                Some(Val::B(b)) => if b { "yes" } else { "no" }.into(),
                Some(Val::S(s)) => sig_text(&s, self.split),
                Some(Val::T(Some(k))) => {
                    format!("\"{}\"", short(&g.nodes[k as usize].text("text"), 60))
                }
                Some(Val::T(None)) | None => "-".into(),
            }
        };
        for &k in &prog.order {
            let nd = &prog.nodes[k];
            let node = &g.nodes[k];
            let out0 = nd.outs.first().and_then(|&c| self.cols[c].at(t));
            use NodeKind as K;
            if path.contains(&k) {
                let fact = match nd.kind {
                    K::Gt | K::Lt | K::Ge | K::Le | K::CrossAbove | K::CrossBelow => {
                        let op = match nd.kind {
                            K::Gt => ">",
                            K::Lt => "<",
                            K::Ge => ">=",
                            K::Le => "<=",
                            K::CrossAbove => "crosses above",
                            _ => "crosses below",
                        };
                        let side = |inp: usize| {
                            let v = fmt_num(self.num(nd.ins[inp], t));
                            if matches!(nd.ins[inp], In::Col(_)) {
                                format!("{} = {v}", in_label(k, inp))
                            } else {
                                v
                            }
                        };
                        Some(format!("{} {op} {}: {}", side(0), side(1), show(out0)))
                    }
                    K::Between => Some(format!(
                        "{} = {} between {} and {}: {}",
                        in_label(k, 0),
                        fmt_num(self.num(nd.ins[0], t)),
                        fmt_num(nd.p[0]),
                        fmt_num(nd.p[1]),
                        show(out0)
                    )),
                    K::And
                    | K::Or
                    | K::Xor
                    | K::Not
                    | K::Latch
                    | K::Changed
                    | K::Edge
                    | K::Cooldown
                    | K::HoldFor
                    | K::Pulse
                    | K::Symbol => Some(format!("{}: {}", node.label(), show(out0))),
                    K::Prompt => Some(format!(
                        "PROMPT {}: gate {}",
                        node.label(),
                        show(self.val(nd.ins[0], t))
                    )),
                    _ => None,
                };
                if let Some(f) = fact {
                    tr.facts.push(f);
                }
                tr.path.push(node.id.clone());
            }
            if nd.kind == K::Prompt && self.boo(nd.ins[0], t) {
                let vals: Vec<String> = (1..nd.ins.len())
                    .filter(|&q| matches!(nd.ins[q], In::Col(_)))
                    .map(|q| format!("{} = {}", in_label(k, q), show(self.val(nd.ins[q], t))))
                    .collect();
                let mut s = node.text("text").trim().to_string();
                if !vals.is_empty() {
                    s.push_str(&format!(" [values: {}]", vals.join(", ")));
                }
                s.push_str(&format!(
                    " (evaluation assumed {})",
                    node.text("assume").to_uppercase()
                ));
                tr.prompts.push(s);
            }
            if detail {
                for (q, &c) in nd.outs.iter().enumerate() {
                    let key = format!("{}.{}", node.id, node.outputs()[q].name);
                    let col = &self.cols[c];
                    tr.values
                        .insert(key.clone(), port_value(col.at(t), g, self.split));
                    let from = (t + 1).saturating_sub(SPARK);
                    let spark: Vec<Option<f64>> = (from..=t)
                        .map(|q| match col.at(q) {
                            Some(Val::N(x)) => x.is_finite().then_some(x),
                            Some(Val::B(b)) => Some(f64::from(u8::from(b))),
                            Some(Val::S(s)) => match s.act {
                                Some(Act::Buy) => Some(s.w / self.split as f64),
                                Some(Act::Sell) => Some(0.0),
                                _ => None,
                            },
                            _ => None,
                        })
                        .collect();
                    if self.n > 0 && !matches!(col, Col::T(_)) {
                        tr.sparks.insert(key, spark);
                    }
                }
            }
        }
        tr
    }
}

fn short(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

fn sig_text(s: &Sig, split: usize) -> String {
    match s.act {
        Some(Act::Buy) => format!("BUY {:.1}%", s.w / split.max(1) as f64 * 100.0),
        Some(Act::Sell) => "SELL".into(),
        Some(Act::Hold) => "HOLD".into(),
        None => "none".into(),
    }
}

fn port_value(v: Option<Val>, g: &BlendGraph, split: usize) -> PortValue {
    match v {
        Some(Val::N(x)) => PortValue::Num(x.is_finite().then_some(x)),
        Some(Val::B(b)) => PortValue::Bool(b),
        Some(Val::S(s)) => PortValue::Signal {
            act: s.act,
            weight: if s.act == Some(Act::Buy) {
                s.w / split.max(1) as f64
            } else {
                0.0
            },
            from: (s.src != u32::MAX)
                .then(|| g.nodes.get(s.src as usize).map(|n| n.id.clone()))
                .flatten(),
        },
        Some(Val::T(Some(k))) => PortValue::Text(Some(g.nodes[k as usize].text("text"))),
        Some(Val::T(None)) | None => PortValue::Text(None),
    }
}

/// A port's value on the latest bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
pub enum PortValue {
    Num(Option<f64>),
    Bool(bool),
    Signal {
        act: Option<Act>,
        /// Target weight of this symbol (split across the blend's symbols).
        weight: f64,
        /// The action node that produced it.
        from: Option<String>,
    },
    Text(Option<String>),
}

/// One symbol's evaluation on its latest bar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Trace {
    pub symbol: String,
    /// Unix time of the bar evaluated.
    #[ts(type = "number")]
    pub date: i64,
    pub bars: u32,
    /// Nodes that decided: the winning action, what feeds it and the path to the Output.
    pub path: Vec<String>,
    /// The action node whose signal reached the Output, if any.
    pub action: Option<String>,
    pub act: Option<Act>,
    /// Target weight of this symbol (buy weight split across the blend's symbols; 0 = sell).
    pub target: Option<f64>,
    /// Prompts whose gate is open, with the values wired into them.
    pub prompts: Vec<String>,
    /// One line per comparison or logic node on the path.
    pub facts: Vec<String>,
    /// `node.port` -> value on the latest bar (the focus symbol only).
    pub values: BTreeMap<String, PortValue>,
    /// `node.port` -> last values (numbers; true = 1; buy = weight), oldest first.
    pub sparks: BTreeMap<String, Vec<Option<f64>>>,
}
