//! Blends: dataflow graphs that trading agents follow and the backtester runs.
//!
//! A blend is a graph of typed nodes (sources, indicators, math, comparisons, logic and
//! timing, prompts, actions) joined by wires, evaluated once per daily bar for each of its
//! symbols in topological order. Its single Output node's signal is the decision: buy to a
//! weight (split across the symbols), sell to flat, or hold. Live, the agent reads the graph
//! and today's values and applies judgment at Prompt nodes; evaluations (the live check and
//! backtests) assume each prompt's declared answer and say so.
//!
//! Blends saved as the original IF / PROMPT / ACTION tree load as an equivalent graph.

mod engine;
mod graph;
mod templates;
pub mod tree;

pub use engine::{BarIn, Engine, PortValue, Prog, Trace};
pub use graph::*;
pub use templates::templates;

use bm_backtest::{BacktestRequest, BacktestResult, BarContext, StrategyCategory, StrategyInfo};
use bm_core::Bar;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use ts_rs::TS;

pub const MAX_SYMBOLS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Act {
    Buy,
    Sell,
    Hold,
}

/// Deserializes from a graph or, for blends saved before graphs, from the tree under `nodes`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Blend {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Each symbol runs the graph on its own; a buy's weight is split evenly across them.
    pub symbols: Vec<String>,
    pub graph: BlendGraph,
    #[ts(type = "number")]
    pub updated: i64,
}

/// What a saved blend may look like: a graph, or the original tree under `nodes`.
#[derive(Deserialize, Default)]
#[serde(default)]
struct BlendFile {
    id: String,
    name: String,
    description: String,
    symbols: Vec<String>,
    graph: BlendGraph,
    nodes: Vec<tree::TreeNode>,
    updated: i64,
}

impl<'de> Deserialize<'de> for Blend {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        BlendFile::deserialize(d).map(Blend::from)
    }
}

impl From<BlendFile> for Blend {
    fn from(f: BlendFile) -> Self {
        let graph = if f.graph.nodes.is_empty() && !f.nodes.is_empty() {
            tree::to_graph(&f.nodes)
        } else {
            f.graph
        };
        Blend {
            id: f.id,
            name: f.name,
            description: f.description,
            symbols: f.symbols,
            graph,
            updated: f.updated,
        }
    }
}

impl Blend {
    pub fn uses_vix(&self) -> bool {
        self.graph.uses_vix()
    }

    /// Check the name and symbols (trimmed, upper-cased, deduplicated).
    pub fn validate_head(&mut self) -> Result<(), String> {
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
        Ok(())
    }

    /// `validate_head` plus a sound graph.
    pub fn validate(&mut self) -> Result<(), String> {
        self.validate_head()?;
        let issues = self.graph.issues();
        match issues.first() {
            None => Ok(()),
            Some(i) if issues.len() == 1 => Err(i.msg.clone()),
            Some(i) => Err(format!(
                "{} (and {} more problems)",
                i.msg,
                issues.len() - 1
            )),
        }
    }
}

/// Daily bars of one symbol and the VIX (any days; aligned by calendar day).
pub struct Inputs<'a> {
    pub bars: &'a [Bar],
    pub vix: &'a [Bar],
}

fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

/// Bars with the VIX close of the same day (the last known one when that day is missing).
pub fn feed(x: &Inputs) -> Vec<BarIn> {
    let mut vk = 0;
    let mut vix = f64::NAN;
    x.bars
        .iter()
        .map(|b| {
            while vk < x.vix.len() && day(x.vix[vk].t) <= day(b.t) {
                if x.vix[vk].close.is_finite() {
                    vix = x.vix[vk].close;
                }
                vk += 1;
            }
            BarIn {
                t: b.t,
                open: b.open,
                high: b.high,
                low: b.low,
                close: b.close,
                volume: b.volume,
                vix,
            }
        })
        .collect()
}

/// Run the graph over a symbol's bars and trace the latest one. `split` is the number of
/// symbols sharing the blend; `detail` adds every port's value and sparkline.
pub fn evaluate(prog: &Prog, symbol: &str, split: usize, x: &Inputs, detail: bool) -> Trace {
    let mut e = Engine::new(prog, symbol, split);
    for b in feed(x) {
        e.step(prog, &b);
    }
    let mut t = e.trace(prog, detail);
    t.symbol = symbol.to_string();
    t.date = x.bars.last().map_or(0, |b| b.t);
    t
}

/// Layered left-to-right layout: a node's column is its longest path from a source.
pub fn layout(g: &mut BlendGraph) {
    let order = match g.order() {
        Ok(o) => o,
        Err(_) => (0..g.nodes.len()).collect(),
    };
    let edges = g.edges();
    let mut depth = vec![0usize; g.nodes.len()];
    for &k in &order {
        for e in edges.iter().filter(|e| e.from == k) {
            if g.nodes[e.to].kind != NodeKind::Delay {
                depth[e.to] = depth[e.to].max(depth[k] + 1);
            }
        }
    }
    // The Output sits alone in the last column.
    let last = depth.iter().copied().max().unwrap_or(0);
    for (k, n) in g.nodes.iter().enumerate() {
        if n.kind == NodeKind::Output {
            depth[k] = last.max(1);
        }
    }
    let mut ys = vec![0.0f64; g.nodes.len()];
    for col in 0..=last.max(1) {
        let ks: Vec<usize> = order.iter().copied().filter(|&k| depth[k] == col).collect();
        // Barycenter of the nodes feeding each one (sources keep their order).
        let mut keyed: Vec<(usize, Option<f64>)> = ks
            .iter()
            .map(|&k| {
                let ups: Vec<f64> = edges
                    .iter()
                    .filter(|e| e.to == k)
                    .map(|e| ys[e.from])
                    .collect();
                (
                    k,
                    (!ups.is_empty() && col > 0)
                        .then(|| ups.iter().sum::<f64>() / ups.len() as f64),
                )
            })
            .collect();
        keyed.sort_by(|a, b| a.1.unwrap_or(f64::MAX).total_cmp(&b.1.unwrap_or(f64::MAX)));
        let mut y = 40.0;
        for (k, want) in keyed {
            let at = want.map_or(y, |w| w.max(y)).round();
            ys[k] = at;
            g.nodes[k].x = 40.0 + col as f64 * 230.0;
            g.nodes[k].y = at;
            y = at + node_height(&g.nodes[k]) + 22.0;
        }
    }
}

/// Matches the editor's node box: header, one row per port pair, one per parameter shown
/// (a source's `every` only with the every-N rate).
pub fn node_height(n: &BlendNode) -> f64 {
    let ports = n.inputs().len().max(n.outputs().len());
    let spec = n.kind.spec();
    let hidden = usize::from(spec.rated && n.text("rate") != "every_n");
    let params = spec.params.len() - hidden;
    let text = usize::from(n.kind == NodeKind::Prompt) * 2;
    28.0 + 20.0 * ports as f64 + 26.0 * (params + text) as f64 + 8.0
}

/// The graph as numbered text, for an agent's prompt.
pub fn render(b: &Blend) -> String {
    let g = &b.graph;
    let mut out = format!(
        "BLEND \"{}\" on {}: a dataflow graph run on daily bars for each symbol. Values flow \
         along the wires listed below; the OUTPUT's signal is the decision (BUY to a weight of \
         your capital split evenly across the symbols, SELL to flat, HOLD or no signal keeps \
         the position). PROMPT nodes are where you apply judgment: the evaluation assumed each \
         prompt's declared answer.\n",
        b.name,
        b.symbols.join(", ")
    );
    if !b.description.trim().is_empty() {
        out.push_str(&format!("Purpose: {}\n", b.description.trim()));
    }
    let order = match g.order() {
        Ok(o) => o,
        Err(_) => (0..g.nodes.len()).collect(),
    };
    let num: HashMap<usize, usize> = order.iter().enumerate().map(|(k, &n)| (n, k + 1)).collect();
    let edges = g.edges();
    out.push_str("Nodes in evaluation order (#n name [settings] <- inputs):\n");
    for &k in &order {
        let n = &g.nodes[k];
        let mut line = format!("#{} {}", num[&k], n.label());
        let mut set: Vec<String> = Vec::new();
        if n.kind.spec().rated && n.text("rate") != "daily" {
            set.push(match n.text("rate").as_str() {
                "every_n" => format!("updates every {} bars", fmt_num(n.num("every"))),
                r => format!("updates {r}"),
            });
        }
        match n.kind {
            NodeKind::Prompt => {
                line = format!(
                    "#{} PROMPT \"{}\"",
                    num[&k],
                    n.text("text").trim().replace('\n', " ")
                );
                set.push(format!(
                    "assumed answer {}",
                    n.text("assume").to_uppercase()
                ));
            }
            NodeKind::Symbol => set.push(format!("symbols {}", n.text("symbols"))),
            NodeKind::Latch => set.push(format!("{} wins", n.text("wins"))),
            NodeKind::Edge => set.push(n.text("mode")),
            NodeKind::Clamp => set.push(format!(
                "{}..{}",
                fmt_num(n.num("lo")),
                fmt_num(n.num("hi"))
            )),
            NodeKind::MapRange => set.push(format!(
                "{}..{} -> {}..{}",
                fmt_num(n.num("in_lo")),
                fmt_num(n.num("in_hi")),
                fmt_num(n.num("out_lo")),
                fmt_num(n.num("out_hi"))
            )),
            NodeKind::Sizing => set.push(format!(
                "target vol {}%, {} bars, max x{}",
                fmt_num(n.num("target")),
                fmt_num(n.num("period")),
                fmt_num(n.num("cap"))
            )),
            NodeKind::Buy | NodeKind::Sell | NodeKind::Hold
                if !n.text("note").trim().is_empty() =>
            {
                set.push(format!("note: {}", n.text("note").trim()))
            }
            _ => {}
        }
        let ins = n.inputs();
        let mut srcs: Vec<String> = Vec::new();
        for (q, p) in ins.iter().enumerate() {
            match edges.iter().find(|e| e.to == k && e.inp == q) {
                Some(e) => {
                    let f = &g.nodes[e.from];
                    let outs = f.outputs();
                    let port = if outs.len() > 1 {
                        format!(" {}", outs[e.out].label)
                    } else {
                        String::new()
                    };
                    srcs.push(format!("{}: #{}{port}", p.label, num[&e.from]));
                }
                None if p.default == "value" => {
                    srcs.push(format!("{}: {}", p.label, fmt_num(n.num("value"))))
                }
                None => {}
            }
        }
        if !set.is_empty() {
            line.push_str(&format!(" [{}]", set.join("; ")));
        }
        if !srcs.is_empty() {
            line.push_str(&format!(" <- {}", srcs.join(", ")));
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// What a trace decided, in words.
pub fn decision_text(t: &Trace) -> String {
    match (t.act, t.target) {
        (Some(Act::Buy), Some(w)) => format!("BUY to {:.1}% weight", w * 100.0),
        (Some(Act::Sell), _) => "SELL to flat".into(),
        (Some(Act::Hold), _) => "HOLD".into(),
        _ => "no signal (hold)".into(),
    }
}

/// Today's evaluation for the agent: per symbol the decision, the node that made it, the
/// facts on its path and any prompt waiting for judgment.
pub fn today(traces: &[Trace]) -> String {
    let mut s = String::from("TODAY (last daily close):\n");
    for t in traces {
        s.push_str(&format!("- {}: {}", t.symbol, decision_text(t)));
        if let Some(a) = &t.action {
            s.push_str(&format!(" (from node {a})"));
        }
        if !t.facts.is_empty() {
            s.push_str(&format!(" | {}", t.facts.join("; ")));
        }
        for p in &t.prompts {
            s.push_str(&format!(" | PROMPT ACTIVE: {p}"));
        }
        s.push('\n');
    }
    s
}

/// The blend as a backtest strategy: each bar, step every symbol's graph and set its weight.
pub struct BlendStrategy {
    blend: Blend,
    prog: Prog,
    engines: Vec<Engine>,
    volume: HashMap<String, BTreeMap<i64, f64>>,
    vix: BTreeMap<i64, f64>,
    prompt_bars: usize,
}

impl BlendStrategy {
    /// `data` supplies volume and the VIX, which the engine's bar context does not carry.
    pub fn new(blend: Blend, data: &HashMap<String, Vec<Bar>>) -> Result<Self, String> {
        let prog = Prog::compile(&blend.graph)?;
        let volume = blend
            .symbols
            .iter()
            .map(|s| {
                let v = data
                    .get(s)
                    .map(|b| b.iter().map(|x| (day(x.t), x.volume)).collect())
                    .unwrap_or_default();
                (s.clone(), v)
            })
            .collect();
        let vix = data
            .get("^VIX")
            .map(|b| b.iter().map(|x| (day(x.t), x.close)).collect())
            .unwrap_or_default();
        Ok(Self {
            blend,
            prog,
            engines: Vec::new(),
            volume,
            vix,
            prompt_bars: 0,
        })
    }
}

impl bm_backtest::Strategy for BlendStrategy {
    fn info(&self) -> StrategyInfo {
        StrategyInfo {
            id: format!("blend:{}", self.blend.id),
            name: self.blend.name.clone(),
            category: StrategyCategory::Equity,
            citation: "Beefmaster blend (user-defined node graph)".into(),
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
        let n = ctx.symbols().len();
        if self.engines.len() != n {
            self.engines = (0..n)
                .map(|k| Engine::new(&self.prog, ctx.sym(k), n))
                .collect();
        }
        let mut prompted = false;
        for k in 0..n {
            let sym = ctx.sym(k);
            let b = ctx.bars(sym);
            let e = &mut self.engines[k];
            // Feed every bar not seen yet: the history before the first traded bar, then one.
            while e.bars() < b.len() {
                let j = e.bars();
                let t = b.t[j];
                let vol = self
                    .volume
                    .get(sym)
                    .and_then(|v| v.get(&day(t)))
                    .copied()
                    .unwrap_or(f64::NAN);
                let vix = self
                    .vix
                    .range(..=day(t))
                    .next_back()
                    .map_or(f64::NAN, |(_, v)| *v);
                e.step(
                    &self.prog,
                    &BarIn {
                        t,
                        open: b.open[j],
                        high: b.high[j],
                        low: b.low[j],
                        close: b.close[j],
                        volume: vol,
                        vix,
                    },
                );
            }
            prompted |= e.last_prompted();
            if let (_, Some(w), _) = e.target(&self.prog) {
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
    let mut strat = BlendStrategy::new(blend.clone(), data)?;
    let mut req = req.clone();
    req.strategy = format!("blend:{}", blend.id);
    req.params.clear();
    let mut r = bm_backtest::run_strategy(&req, &mut strat, &blend.symbols, data)
        .map_err(|e| e.to_string())?;
    if blend.graph.has_prompt() {
        r.notes.push(format!(
            "Prompt nodes were open on {} bars and took their declared answer; live, the agent \
             applies judgment there, so live results can differ.",
            strat.prompt_bars
        ));
    }
    Ok(r)
}

#[cfg(test)]
mod tests;
