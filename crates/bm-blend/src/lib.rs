//! Blends: branching behavior trees that trading agents follow and the backtester runs.
//!
//! A blend is a list of nodes walked top to bottom for each of its symbols:
//! * `if` tests a condition on daily bars and walks its `then` or `otherwise` branch;
//! * `prompt` carries an instruction for the agent and walks its children;
//! * `action` is the decision (buy to a target weight, sell to flat, or hold).
//!
//! The first action reached is the decision; a branch with no action falls through to the
//! next sibling. Live, the agent reads the tree, the trace of the last close and applies its
//! judgment at prompt nodes. In a backtest the engine follows prompt nodes' branches as
//! written (no model in the loop) and notes it in the result.

use bm_backtest::indicators as ind;
use bm_backtest::{BacktestRequest, BacktestResult, BarContext, StrategyCategory, StrategyInfo};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;

pub const MAX_NODES: usize = 200;
pub const MAX_DEPTH: usize = 10;
pub const MAX_SYMBOLS: usize = 20;
pub const MAX_PERIOD: u32 = 400;
pub const MAX_PROMPT: usize = 2_000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Blend {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Each symbol walks the tree on its own; a buy's weight is split evenly across them.
    pub symbols: Vec<String>,
    pub nodes: Vec<Node>,
    #[ts(type = "number")]
    pub updated: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Node {
    If {
        id: String,
        cond: Cond,
        then: Vec<Node>,
        otherwise: Vec<Node>,
    },
    Prompt {
        id: String,
        text: String,
        children: Vec<Node>,
    },
    Action {
        id: String,
        act: Act,
        /// Buy: target weight 0..1 of the blend's capital (split across its symbols).
        weight: f64,
        note: String,
    },
}

impl Node {
    pub fn id(&self) -> &str {
        match self {
            Node::If { id, .. } | Node::Prompt { id, .. } | Node::Action { id, .. } => id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Buy,
    Sell,
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Cond {
    pub left: Operand,
    pub op: Op,
    pub right: Operand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Gt,
    Lt,
    CrossAbove,
    CrossBelow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Operand {
    pub src: Src,
    /// Lookback in bars (ignored by price, VIX and value).
    pub period: u32,
    /// The constant for `value`.
    pub value: f64,
}

impl Default for Operand {
    fn default() -> Self {
        Self {
            src: Src::Price,
            period: 20,
            value: 0.0,
        }
    }
}

/// What an operand reads. Returns and ATR are percentages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Src {
    #[default]
    Price,
    Sma,
    Ema,
    Rsi,
    /// Percent change over `period` bars.
    Ret,
    /// Highest close of the last `period` bars.
    High,
    /// Lowest close of the last `period` bars.
    Low,
    /// ATR(period) as a percent of the close.
    Atr,
    Vix,
    Value,
}

/// Daily series up to (and including) the bar being decided.
pub struct Inputs<'a> {
    pub high: &'a [f64],
    pub low: &'a [f64],
    pub close: &'a [f64],
    /// VIX closes aligned to the same bars; may be empty.
    pub vix: &'a [f64],
}

impl Inputs<'_> {
    /// The inputs as of `back` bars ago.
    fn back(&self, back: usize) -> Option<Inputs<'_>> {
        let n = self.close.len().checked_sub(back)?;
        let v = self.vix.len().saturating_sub(back);
        (n > 0).then(|| Inputs {
            high: &self.high[..n.min(self.high.len())],
            low: &self.low[..n.min(self.low.len())],
            close: &self.close[..n],
            vix: &self.vix[..v],
        })
    }
}

impl Operand {
    pub fn eval(&self, x: &Inputs) -> Option<f64> {
        let n = self.period.max(1) as usize;
        let c = x.close;
        let v = match self.src {
            Src::Price => c.last().copied(),
            Src::Sma => ind::sma(c, n),
            Src::Ema => (c.len() >= n).then(|| ind::ema_series(c, n).last().copied())?,
            Src::Rsi => ind::rsi(c, n),
            Src::Ret => {
                let last = *c.last()?;
                let base = *c.get(c.len().checked_sub(n + 1)?)?;
                (base > 0.0).then(|| (last / base - 1.0) * 100.0)
            }
            Src::High => ind::highest(c, n),
            Src::Low => ind::lowest(c, n),
            Src::Atr => {
                let a = ind::atr(x.high, x.low, c, n)?;
                c.last().filter(|p| **p > 0.0).map(|p| a / p * 100.0)
            }
            Src::Vix => x.vix.last().copied(),
            Src::Value => Some(self.value),
        };
        v.filter(|v| v.is_finite())
    }

    pub fn label(&self) -> String {
        let p = self.period;
        match self.src {
            Src::Price => "price".into(),
            Src::Sma => format!("SMA({p})"),
            Src::Ema => format!("EMA({p})"),
            Src::Rsi => format!("RSI({p})"),
            Src::Ret => format!("{p}-day return %"),
            Src::High => format!("{p}-day high"),
            Src::Low => format!("{p}-day low"),
            Src::Atr => format!("ATR({p}) %"),
            Src::Vix => "VIX".into(),
            Src::Value => fmt_num(self.value),
        }
    }
}

impl Op {
    fn label(self) -> &'static str {
        match self {
            Op::Gt => ">",
            Op::Lt => "<",
            Op::CrossAbove => "crosses above",
            Op::CrossBelow => "crosses below",
        }
    }
}

impl Cond {
    pub fn label(&self) -> String {
        format!(
            "{} {} {}",
            self.left.label(),
            self.op.label(),
            self.right.label()
        )
    }

    /// `None` when there is not enough history to decide.
    pub fn eval(&self, x: &Inputs) -> Option<(bool, String)> {
        let (l, r) = (self.left.eval(x)?, self.right.eval(x)?);
        let now = match self.op {
            Op::Gt | Op::CrossAbove => l > r,
            Op::Lt | Op::CrossBelow => l < r,
        };
        let yes = match self.op {
            Op::Gt | Op::Lt => now,
            Op::CrossAbove | Op::CrossBelow => {
                let p = x.back(1)?;
                let (pl, pr) = (self.left.eval(&p)?, self.right.eval(&p)?);
                let before = if self.op == Op::CrossAbove {
                    pl > pr
                } else {
                    pl < pr
                };
                now && !before
            }
        };
        let side = |o: &Operand, v: f64| {
            if o.src == Src::Value {
                fmt_num(v)
            } else {
                format!("{} = {}", o.label(), fmt_num(v))
            }
        };
        let fact = format!(
            "{} {} {}: {}",
            side(&self.left, l),
            self.op.label(),
            side(&self.right, r),
            if yes { "yes" } else { "no" }
        );
        Some((yes, fact))
    }
}

fn fmt_num(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// Where one walk of the tree went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Trace {
    pub symbol: String,
    /// Node ids visited, in order.
    pub path: Vec<String>,
    /// The action node reached, if any.
    pub action: Option<String>,
    pub act: Option<Act>,
    /// Target weight of this symbol (the buy weight split across the blend's symbols).
    pub target: Option<f64>,
    /// Prompt texts on the path, for the agent.
    pub prompts: Vec<String>,
    /// One line per condition tested.
    pub facts: Vec<String>,
}

/// Walk `nodes` for one symbol. `split` is the number of symbols sharing the blend.
pub fn evaluate(nodes: &[Node], x: &Inputs, split: usize) -> Trace {
    let mut t = Trace::default();
    walk(nodes, x, &mut t);
    if let Some(Act::Buy) = t.act {
        let w = find(nodes, t.action.as_deref().unwrap_or_default())
            .and_then(|n| match n {
                Node::Action { weight, .. } => Some(*weight),
                _ => None,
            })
            .unwrap_or(0.0);
        t.target = Some(w.clamp(0.0, 1.0) / split.max(1) as f64);
    } else if let Some(Act::Sell) = t.act {
        t.target = Some(0.0);
    }
    t
}

/// True once an action was reached.
fn walk(nodes: &[Node], x: &Inputs, t: &mut Trace) -> bool {
    for n in nodes {
        t.path.push(n.id().to_string());
        let done = match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => match cond.eval(x) {
                Some((yes, fact)) => {
                    t.facts.push(fact);
                    walk(if yes { then } else { otherwise }, x, t)
                }
                None => {
                    t.facts
                        .push(format!("{}: not enough history (no)", cond.label()));
                    walk(otherwise, x, t)
                }
            },
            Node::Prompt { text, children, .. } => {
                t.prompts.push(text.clone());
                walk(children, x, t)
            }
            Node::Action { id, act, .. } => {
                t.action = Some(id.clone());
                t.act = Some(*act);
                true
            }
        };
        if done {
            return true;
        }
    }
    false
}

fn find<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    nodes.iter().find_map(|n| {
        if n.id() == id {
            return Some(n);
        }
        match n {
            Node::If {
                then, otherwise, ..
            } => find(then, id).or_else(|| find(otherwise, id)),
            Node::Prompt { children, .. } => find(children, id),
            Node::Action { .. } => None,
        }
    })
}

fn uses_vix(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| match n {
        Node::If {
            cond,
            then,
            otherwise,
            ..
        } => {
            cond.left.src == Src::Vix
                || cond.right.src == Src::Vix
                || uses_vix(then)
                || uses_vix(otherwise)
        }
        Node::Prompt { children, .. } => uses_vix(children),
        Node::Action { .. } => false,
    })
}

fn has_prompt(nodes: &[Node]) -> bool {
    nodes.iter().any(|n| match n {
        Node::If {
            then, otherwise, ..
        } => has_prompt(then) || has_prompt(otherwise),
        Node::Prompt { .. } => true,
        Node::Action { .. } => false,
    })
}

impl Blend {
    pub fn uses_vix(&self) -> bool {
        uses_vix(&self.nodes)
    }

    /// Check names, symbols, ids, sizes and numbers. Trims the name and symbols.
    pub fn validate(&mut self) -> Result<(), String> {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() || self.name.chars().count() > 60 {
            return Err("a blend needs a name of 1 to 60 characters".into());
        }
        if self.description.chars().count() > 500 {
            return Err("description must be at most 500 characters".into());
        }
        let mut syms: Vec<String> = Vec::new();
        for s in &self.symbols {
            let s = s.trim().to_uppercase();
            if s.is_empty()
                || s.len() > 12
                || !s
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "^.-=".contains(c))
            {
                return Err(format!("`{s}` is not a symbol"));
            }
            if !syms.contains(&s) {
                syms.push(s);
            }
        }
        if syms.is_empty() || syms.len() > MAX_SYMBOLS {
            return Err(format!("a blend trades 1 to {MAX_SYMBOLS} symbols"));
        }
        self.symbols = syms;
        let mut ids = HashSet::new();
        let mut count = 0;
        check(&self.nodes, 1, &mut ids, &mut count)?;
        if count == 0 {
            return Err("add at least one node".into());
        }
        Ok(())
    }
}

fn check(
    nodes: &[Node],
    depth: usize,
    ids: &mut HashSet<String>,
    count: &mut usize,
) -> Result<(), String> {
    if depth > MAX_DEPTH && !nodes.is_empty() {
        return Err(format!("branches may nest at most {MAX_DEPTH} deep"));
    }
    for n in nodes {
        *count += 1;
        if *count > MAX_NODES {
            return Err(format!("a blend has at most {MAX_NODES} nodes"));
        }
        let id = n.id();
        if id.is_empty() || id.len() > 40 || !ids.insert(id.to_string()) {
            return Err(format!("node id `{id}` is empty, too long or repeated"));
        }
        match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                for o in [&cond.left, &cond.right] {
                    if o.period == 0 || o.period > MAX_PERIOD {
                        return Err(format!("lookbacks are 1 to {MAX_PERIOD} bars"));
                    }
                    if !o.value.is_finite() {
                        return Err("values must be numbers".into());
                    }
                }
                check(then, depth + 1, ids, count)?;
                check(otherwise, depth + 1, ids, count)?;
            }
            Node::Prompt { text, children, .. } => {
                if text.trim().is_empty() || text.chars().count() > MAX_PROMPT {
                    return Err(format!("prompts are 1 to {MAX_PROMPT} characters"));
                }
                check(children, depth + 1, ids, count)?;
            }
            Node::Action { weight, note, .. } => {
                if !weight.is_finite() || !(0.0..=1.0).contains(weight) {
                    return Err("action weights are 0% to 100%".into());
                }
                if note.chars().count() > 300 {
                    return Err("action notes are at most 300 characters".into());
                }
            }
        }
    }
    Ok(())
}

/// The tree as numbered text, for an agent's prompt.
pub fn render(b: &Blend) -> String {
    let mut out = format!(
        "BLEND \"{}\" on {}. Walk the tree top to bottom for each symbol; the first ACTION \
         reached is the decision; a branch without one falls through to the next line. A BUY \
         weight is the share of your capital, split evenly across the symbols.\n",
        b.name,
        b.symbols.join(", ")
    );
    if !b.description.trim().is_empty() {
        out.push_str(&format!("Purpose: {}\n", b.description.trim()));
    }
    lines(&b.nodes, "", 0, &mut out);
    out
}

fn lines(nodes: &[Node], prefix: &str, depth: usize, out: &mut String) {
    let pad = "  ".repeat(depth);
    for (k, n) in nodes.iter().enumerate() {
        let num = format!("{prefix}{}", k + 1);
        match n {
            Node::If {
                cond,
                then,
                otherwise,
                ..
            } => {
                out.push_str(&format!("{pad}{num}. IF {}\n", cond.label()));
                out.push_str(&format!("{pad}   YES:\n"));
                lines(then, &format!("{num}.y"), depth + 2, out);
                out.push_str(&format!("{pad}   NO:\n"));
                lines(otherwise, &format!("{num}.n"), depth + 2, out);
            }
            Node::Prompt { text, children, .. } => {
                out.push_str(&format!("{pad}{num}. PROMPT: {}\n", text.trim()));
                lines(children, &format!("{num}."), depth + 1, out);
            }
            Node::Action {
                act, weight, note, ..
            } => {
                let what = match act {
                    Act::Buy => format!("BUY to {:.0}% weight", weight * 100.0),
                    Act::Sell => "SELL to flat".into(),
                    Act::Hold => "HOLD (no change)".into(),
                };
                let note = if note.trim().is_empty() {
                    String::new()
                } else {
                    format!(" ({})", note.trim())
                };
                out.push_str(&format!("{pad}{num}. {what}{note}\n"));
            }
        }
    }
}

/// The blend as a backtest strategy: each bar, walk the tree per symbol and set the weight.
pub struct BlendStrategy {
    blend: Blend,
    vix: Vec<f64>,
    prompt_bars: usize,
}

impl BlendStrategy {
    pub fn new(blend: Blend) -> Self {
        Self {
            blend,
            vix: Vec::new(),
            prompt_bars: 0,
        }
    }
}

impl bm_backtest::Strategy for BlendStrategy {
    fn info(&self) -> StrategyInfo {
        StrategyInfo {
            id: format!("blend:{}", self.blend.id),
            name: self.blend.name.clone(),
            category: StrategyCategory::Equity,
            citation: "Beefmaster blend (user-defined behavior tree)".into(),
            description: self.blend.description.clone(),
            params: vec![],
            required_symbols: self.blend.symbols.clone(),
            optional_symbols: if self.blend.uses_vix() {
                vec!["^VIX".into()]
            } else {
                vec![]
            },
            min_symbols: 1,
            max_symbols: MAX_SYMBOLS as u32,
            synthetic_options: false,
        }
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        self.vix.push(ctx.aux("^VIX").unwrap_or(f64::NAN));
        let n = ctx.symbols().len();
        let mut prompted = false;
        for k in 0..n {
            let sym = ctx.sym(k);
            let b = ctx.bars(sym);
            let vix: Vec<f64> = self.vix.iter().copied().filter(|v| v.is_finite()).collect();
            let x = Inputs {
                high: b.high,
                low: b.low,
                close: b.close,
                vix: &vix,
            };
            let t = evaluate(&self.blend.nodes, &x, n);
            prompted |= !t.prompts.is_empty();
            if let Some(w) = t.target {
                ctx.set_weight(sym, w);
            }
        }
        if prompted {
            self.prompt_bars += 1;
        }
    }
}

/// Backtest a blend over daily bars keyed by symbol (blend symbols, `^VIX` if used, benchmark).
pub fn backtest(
    blend: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult, String> {
    let mut strat = BlendStrategy::new(blend.clone());
    let mut req = req.clone();
    req.strategy = format!("blend:{}", blend.id);
    req.params.clear();
    let mut r = bm_backtest::run_strategy(&req, &mut strat, &blend.symbols, data)
        .map_err(|e| e.to_string())?;
    if has_prompt(&blend.nodes) {
        r.notes.push(format!(
            "Prompt nodes were followed as written on {} bars; live, the agent applies judgment there, \
             so live results can differ.",
            strat.prompt_bars
        ));
    }
    Ok(r)
}

/// Starter blends for a new install.
pub fn templates() -> Vec<Blend> {
    let sma = |p| Operand {
        src: Src::Sma,
        period: p,
        value: 0.0,
    };
    let src = |s, p| Operand {
        src: s,
        period: p,
        value: 0.0,
    };
    let val = |v| Operand {
        src: Src::Value,
        period: 1,
        value: v,
    };
    let act = |id: &str, act, weight, note: &str| Node::Action {
        id: id.into(),
        act,
        weight,
        note: note.into(),
    };
    vec![
        Blend {
            id: "trend-guard".into(),
            name: "Trend guard".into(),
            description: "Own the index while its 50-day average is above the 200-day; ask the agent before adding when it is stretched.".into(),
            symbols: vec!["SPY".into()],
            nodes: vec![Node::If {
                id: "n1".into(),
                cond: Cond { left: sma(50), op: Op::Gt, right: sma(200) },
                then: vec![Node::If {
                    id: "n2".into(),
                    cond: Cond { left: src(Src::Rsi, 14), op: Op::Gt, right: val(75.0) },
                    then: vec![Node::Prompt {
                        id: "n3".into(),
                        text: "The trend is up but RSI is stretched. Keep what you hold; only add if today's news gives a fresh reason.".into(),
                        children: vec![act("n4", Act::Hold, 0.0, "stretched")],
                    }],
                    otherwise: vec![act("n5", Act::Buy, 1.0, "uptrend")],
                }],
                otherwise: vec![act("n6", Act::Sell, 0.0, "downtrend")],
            }],
            updated: 0,
        },
        Blend {
            id: "dip-with-judgment".into(),
            name: "Dip buyer with judgment".into(),
            description: "Buy sharp five-day drops in large tech unless the news explains them; take profit back above the 20-day average.".into(),
            symbols: vec!["QQQ".into(), "AAPL".into(), "MSFT".into()],
            nodes: vec![
                Node::If {
                    id: "d1".into(),
                    cond: Cond { left: src(Src::Ret, 5), op: Op::Lt, right: val(-4.0) },
                    then: vec![Node::Prompt {
                        id: "d2".into(),
                        text: "Check the news for this symbol. If the drop has a company-specific cause (guidance cut, fraud, lawsuit), do not buy. Otherwise buy.".into(),
                        children: vec![act("d3", Act::Buy, 0.6, "dip")],
                    }],
                    otherwise: vec![],
                },
                Node::If {
                    id: "d4".into(),
                    cond: Cond { left: src(Src::Price, 1), op: Op::CrossAbove, right: sma(20) },
                    then: vec![act("d5", Act::Sell, 0.0, "recovered")],
                    otherwise: vec![act("d6", Act::Hold, 0.0, "")],
                },
            ],
            updated: 0,
        },
        Blend {
            id: "calm-markets".into(),
            name: "Calm markets only".into(),
            description: "Hold the index when the VIX is calm, step aside when fear spikes.".into(),
            symbols: vec!["SPY".into()],
            nodes: vec![Node::If {
                id: "v1".into(),
                cond: Cond { left: src(Src::Vix, 1), op: Op::Gt, right: val(25.0) },
                then: vec![act("v2", Act::Sell, 0.0, "fear")],
                otherwise: vec![act("v3", Act::Buy, 0.9, "calm")],
            }],
            updated: 0,
        },
    ]
}

#[cfg(test)]
mod tests;
