//! The first blend format: a nested IF / PROMPT / ACTION tree walked top to bottom, the
//! first action reached deciding. Saved blends in this format still load: `to_graph` turns a
//! tree into an equivalent graph (each action fires when its path's conditions hold, and a
//! Priority node keeps the walk order, so the first action reached is the first active one).

use crate::graph::{BlendGraph, BlendNode, BlendWire, NodeKind as K};
use crate::Act;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TreeNode {
    If {
        id: String,
        cond: Cond,
        #[serde(default)]
        then: Vec<TreeNode>,
        #[serde(default)]
        otherwise: Vec<TreeNode>,
    },
    Prompt {
        id: String,
        text: String,
        #[serde(default)]
        children: Vec<TreeNode>,
    },
    Action {
        id: String,
        act: Act,
        #[serde(default)]
        weight: f64,
        #[serde(default)]
        note: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cond {
    pub left: Operand,
    pub op: Op,
    pub right: Operand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Gt,
    Lt,
    CrossAbove,
    CrossBelow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Operand {
    pub src: Src,
    pub period: u32,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Src {
    #[default]
    Price,
    Sma,
    Ema,
    Rsi,
    Ret,
    High,
    Low,
    Atr,
    Vix,
    Value,
}

struct Builder {
    g: BlendGraph,
    taken: HashSet<String>,
    seq: usize,
    srcs: HashMap<(Src, u32), (String, String)>,
    actions: Vec<String>,
}

impl Builder {
    fn fresh(&mut self, p: &str) -> String {
        loop {
            self.seq += 1;
            let id = format!("{p}{}", self.seq);
            if self.taken.insert(id.clone()) {
                return id;
            }
        }
    }
    fn add(&mut self, n: BlendNode) -> String {
        let id = n.id.clone();
        self.taken.insert(id.clone());
        self.g.nodes.push(n);
        id
    }
    fn wire(&mut self, from: &(String, String), to: &str, inp: &str) {
        self.g.wires.push(BlendWire {
            from: from.0.clone(),
            out: from.1.clone(),
            to: to.into(),
            inp: inp.into(),
        });
    }
    /// The output port an operand reads (one node per distinct operand).
    fn operand(&mut self, o: &Operand) -> (String, String) {
        let key = match o.src {
            Src::Price | Src::Vix => (o.src, 0),
            _ => (o.src, o.period.max(1)),
        };
        if let Some(p) = self.srcs.get(&key) {
            return p.clone();
        }
        let p = match o.src {
            Src::Price => {
                let id = self.fresh("price");
                (
                    self.add(BlendNode::new(&id, K::Price, 0.0, 0.0)),
                    "close".into(),
                )
            }
            Src::Vix => {
                let id = self.fresh("vix");
                (
                    self.add(BlendNode::new(&id, K::Vix, 0.0, 0.0)),
                    "vix".into(),
                )
            }
            Src::Value => {
                let id = self.fresh("k");
                let n = BlendNode::new(&id, K::Constant, 0.0, 0.0).with("value", o.value);
                return (self.add(n), "value".into());
            }
            src => {
                let price = self.operand(&Operand::default());
                let (kind, port) = match src {
                    Src::Sma => (K::Sma, "out"),
                    Src::Ema => (K::Ema, "out"),
                    Src::Rsi => (K::Rsi, "out"),
                    Src::Ret => (K::Roc, "out"),
                    Src::High => (K::Highest, "out"),
                    Src::Low => (K::Lowest, "out"),
                    _ => (K::Atr, "pct"),
                };
                let id = self.fresh("i");
                let n = BlendNode::new(&id, kind, 0.0, 0.0).with("period", f64::from(key.1));
                let id = self.add(n);
                if kind != K::Atr {
                    self.wire(&price, &id, "in");
                }
                (id, port.into())
            }
        };
        self.srcs.insert(key, p.clone());
        p
    }
    fn and(&mut self, a: Option<(String, String)>, b: (String, String)) -> (String, String) {
        let Some(a) = a else { return b };
        let id = self.fresh("and");
        self.add(BlendNode::new(&id, K::And, 0.0, 0.0).with("n", 2.0));
        self.wire(&a, &id, "in1");
        self.wire(&b, &id, "in2");
        (id, "out".into())
    }
    fn walk(&mut self, nodes: &[TreeNode], cond: Option<(String, String)>) {
        for n in nodes {
            match n {
                TreeNode::If {
                    id,
                    cond: c,
                    then,
                    otherwise,
                } => {
                    let kind = match c.op {
                        Op::Gt => K::Gt,
                        Op::Lt => K::Lt,
                        Op::CrossAbove => K::CrossAbove,
                        Op::CrossBelow => K::CrossBelow,
                    };
                    let a = self.operand(&c.left);
                    let mut cmp = BlendNode::new(id, kind, 0.0, 0.0);
                    if c.right.src == Src::Value {
                        cmp = cmp.with("value", c.right.value);
                    }
                    let cid = self.add(cmp);
                    self.wire(&a, &cid, "a");
                    if c.right.src != Src::Value {
                        let b = self.operand(&c.right);
                        self.wire(&b, &cid, "b");
                    }
                    let yes = (cid.clone(), "out".to_string());
                    if !then.is_empty() {
                        let cy = self.and(cond.clone(), yes.clone());
                        self.walk(then, Some(cy));
                    }
                    if !otherwise.is_empty() {
                        let nid = self.fresh("not");
                        self.add(BlendNode::new(&nid, K::Not, 0.0, 0.0));
                        self.wire(&yes, &nid, "in");
                        let cn = self.and(cond.clone(), (nid, "out".into()));
                        self.walk(otherwise, Some(cn));
                    }
                }
                TreeNode::Prompt { id, text, children } => {
                    let pid = self
                        .add(BlendNode::new(id, K::Prompt, 0.0, 0.0).with("text", text.as_str()));
                    if let Some(c) = &cond {
                        self.wire(c, &pid, "gate");
                    }
                    self.walk(children, Some((pid, "yes".into())));
                }
                TreeNode::Action {
                    id,
                    act,
                    weight,
                    note,
                } => {
                    let kind = match act {
                        Act::Buy => K::Buy,
                        Act::Sell => K::Sell,
                        Act::Hold => K::Hold,
                    };
                    let mut a = BlendNode::new(id, kind, 0.0, 0.0);
                    if *act == Act::Buy {
                        a = a.with("weight", weight.clamp(0.0, 1.0));
                    }
                    if !note.trim().is_empty() {
                        a = a.with("note", note.as_str());
                    }
                    let aid = self.add(a);
                    if let Some(c) = &cond {
                        self.wire(c, &aid, "when");
                    }
                    self.actions.push(aid);
                }
            }
        }
    }
}

fn ids(nodes: &[TreeNode], out: &mut HashSet<String>) {
    for n in nodes {
        match n {
            TreeNode::If {
                id,
                then,
                otherwise,
                ..
            } => {
                out.insert(id.clone());
                ids(then, out);
                ids(otherwise, out);
            }
            TreeNode::Prompt { id, children, .. } => {
                out.insert(id.clone());
                ids(children, out);
            }
            TreeNode::Action { id, .. } => {
                out.insert(id.clone());
            }
        }
    }
}

/// An equivalent graph for a tree, laid out left to right.
pub fn to_graph(nodes: &[TreeNode]) -> BlendGraph {
    let mut taken = HashSet::new();
    ids(nodes, &mut taken);
    let mut b = Builder {
        g: BlendGraph::default(),
        taken,
        seq: 0,
        srcs: HashMap::new(),
        actions: Vec::new(),
    };
    b.walk(nodes, None);
    if b.actions.is_empty() {
        let id = b.fresh("hold");
        b.add(BlendNode::new(&id, K::Hold, 0.0, 0.0));
        b.actions.push(id);
    }
    // Chain priority nodes of up to 32 inputs, in walk order.
    let mut feed: Vec<(String, String)> = b
        .actions
        .iter()
        .map(|a| (a.clone(), "signal".to_string()))
        .collect();
    while feed.len() > 1 {
        let take = feed.len().min(32);
        let rest = feed.split_off(take);
        let id = b.fresh("first");
        b.add(BlendNode::new(&id, K::Priority, 0.0, 0.0).with("n", take as f64));
        for (k, f) in feed.iter().enumerate() {
            b.wire(f, &id, &format!("in{}", k + 1));
        }
        feed = std::iter::once((id, "signal".to_string()))
            .chain(rest)
            .collect();
    }
    let out = b.fresh("out");
    b.add(BlendNode::new(&out, K::Output, 0.0, 0.0));
    b.wire(&feed[0], &out, "signal");
    let mut g = b.g;
    crate::layout(&mut g);
    g
}

/// The original walk, kept to prove the migration equivalent.
#[cfg(test)]
pub(crate) mod legacy {
    use super::*;
    use bm_backtest::indicators as ind;

    pub struct Inputs<'a> {
        pub high: &'a [f64],
        pub low: &'a [f64],
        pub close: &'a [f64],
        pub vix: &'a [f64],
    }

    impl Inputs<'_> {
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

    fn operand(o: &Operand, x: &Inputs) -> Option<f64> {
        let n = o.period.max(1) as usize;
        let c = x.close;
        let v = match o.src {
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
            Src::Value => Some(o.value),
        };
        v.filter(|v| v.is_finite())
    }

    fn cond(c: &Cond, x: &Inputs) -> Option<bool> {
        let (l, r) = (operand(&c.left, x)?, operand(&c.right, x)?);
        let now = match c.op {
            Op::Gt | Op::CrossAbove => l > r,
            Op::Lt | Op::CrossBelow => l < r,
        };
        Some(match c.op {
            Op::Gt | Op::Lt => now,
            Op::CrossAbove | Op::CrossBelow => {
                let p = x.back(1)?;
                let (pl, pr) = (operand(&c.left, &p)?, operand(&c.right, &p)?);
                let before = if c.op == Op::CrossAbove {
                    pl > pr
                } else {
                    pl < pr
                };
                now && !before
            }
        })
    }

    /// (action id, act, weight) of the first action reached.
    pub fn walk(nodes: &[TreeNode], x: &Inputs) -> Option<(String, Act, f64)> {
        for n in nodes {
            let hit = match n {
                TreeNode::If {
                    cond: c,
                    then,
                    otherwise,
                    ..
                } => {
                    if cond(c, x).unwrap_or(false) {
                        walk(then, x)
                    } else {
                        walk(otherwise, x)
                    }
                }
                TreeNode::Prompt { children, .. } => walk(children, x),
                TreeNode::Action {
                    id, act, weight, ..
                } => Some((id.clone(), *act, *weight)),
            };
            if hit.is_some() {
                return hit;
            }
        }
        None
    }
}
