//! Starter blends for a new install. The first three are the original trees, migrated; the
//! rest show information rates, latches, cooldowns, position feedback and vol sizing.

use crate::graph::{BlendFrame, BlendGraph, BlendNode, BlendWire, NodeKind as K, NodeParam};
use crate::tree::{Cond, Op, Operand, Src, TreeNode};
use crate::{layout, node_height, Act, Blend};

struct G(BlendGraph);

impl G {
    fn new() -> Self {
        G(BlendGraph::default())
    }
    fn n(&mut self, id: &str, kind: K, params: &[(&str, NodeParam)]) -> &mut Self {
        let mut n = BlendNode::new(id, kind, 0.0, 0.0);
        for (k, v) in params {
            n.params.insert((*k).into(), v.clone());
        }
        self.0.nodes.push(n);
        self
    }
    fn titled(&mut self, title: &str) -> &mut Self {
        if let Some(n) = self.0.nodes.last_mut() {
            n.title = title.into();
        }
        self
    }
    /// `from` as `node.port`, `to` as `node.port`.
    fn w(&mut self, from: &str, to: &str) -> &mut Self {
        let (f, o) = from.split_once('.').unwrap_or((from, "out"));
        let (t, i) = to.split_once('.').unwrap_or((to, "in"));
        self.0.wires.push(BlendWire {
            from: f.into(),
            out: o.into(),
            to: t.into(),
            inp: i.into(),
        });
        self
    }
    fn done(mut self, frames: &[(&str, &str, &[&str])]) -> BlendGraph {
        layout(&mut self.0);
        frame(&mut self.0, frames);
        self.0
    }
    /// Place nodes by hand: (id, column, y); columns are 230 px apart.
    fn placed(mut self, at: &[(&str, u32, f64)], frames: &[(&str, &str, &[&str])]) -> BlendGraph {
        for (id, col, y) in at {
            if let Some(n) = self.0.nodes.iter_mut().find(|n| n.id == *id) {
                n.x = 40.0 + f64::from(*col) * 230.0;
                n.y = *y;
            }
        }
        frame(&mut self.0, frames);
        self.0
    }
}

/// Comment frames around groups of nodes: (title, color, node ids).
fn frame(g: &mut BlendGraph, frames: &[(&str, &str, &[&str])]) {
    for (k, (title, color, ids)) in frames.iter().enumerate() {
        let ns: Vec<&BlendNode> = g
            .nodes
            .iter()
            .filter(|n| ids.contains(&n.id.as_str()))
            .collect();
        if ns.is_empty() {
            continue;
        }
        let x0 = ns.iter().map(|n| n.x).fold(f64::MAX, f64::min) - 16.0;
        let round = f64::round;
        let y0 = ns.iter().map(|n| n.y).fold(f64::MAX, f64::min) - 40.0;
        let x1 = ns.iter().map(|n| n.x + 200.0).fold(f64::MIN, f64::max) + 16.0;
        let y1 = ns
            .iter()
            .map(|n| n.y + node_height(n))
            .fold(f64::MIN, f64::max)
            + 16.0;
        g.frames.push(BlendFrame {
            id: format!("f{}", k + 1),
            title: (*title).into(),
            x: round(x0),
            y: round(y0),
            w: round(x1 - x0),
            h: round(y1 - y0),
            color: (*color).into(),
        });
    }
}

fn num(v: f64) -> NodeParam {
    NodeParam::Num(v)
}
fn txt(v: &str) -> NodeParam {
    NodeParam::Text(v.into())
}

/// The three original starter trees.
pub(crate) fn legacy_trees() -> Vec<(&'static str, Vec<TreeNode>)> {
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
    let act = |id: &str, act, weight, note: &str| TreeNode::Action {
        id: id.into(),
        act,
        weight,
        note: note.into(),
    };
    vec![
        (
            "trend-guard",
            vec![TreeNode::If {
                id: "n1".into(),
                cond: Cond { left: src(Src::Sma, 50), op: Op::Gt, right: src(Src::Sma, 200) },
                then: vec![TreeNode::If {
                    id: "n2".into(),
                    cond: Cond { left: src(Src::Rsi, 14), op: Op::Gt, right: val(75.0) },
                    then: vec![TreeNode::Prompt {
                        id: "n3".into(),
                        text: "The trend is up but RSI is stretched. Keep what you hold; only add if today's news gives a fresh reason.".into(),
                        children: vec![act("n4", Act::Hold, 0.0, "stretched")],
                    }],
                    otherwise: vec![act("n5", Act::Buy, 1.0, "uptrend")],
                }],
                otherwise: vec![act("n6", Act::Sell, 0.0, "downtrend")],
            }],
        ),
        (
            "dip-with-judgment",
            vec![
                TreeNode::If {
                    id: "d1".into(),
                    cond: Cond { left: src(Src::Ret, 5), op: Op::Lt, right: val(-4.0) },
                    then: vec![TreeNode::Prompt {
                        id: "d2".into(),
                        text: "Check the news for this symbol. If the drop has a company-specific cause (guidance cut, fraud, lawsuit), do not buy. Otherwise buy.".into(),
                        children: vec![act("d3", Act::Buy, 0.6, "dip")],
                    }],
                    otherwise: vec![],
                },
                TreeNode::If {
                    id: "d4".into(),
                    cond: Cond { left: src(Src::Price, 1), op: Op::CrossAbove, right: src(Src::Sma, 20) },
                    then: vec![act("d5", Act::Sell, 0.0, "recovered")],
                    otherwise: vec![act("d6", Act::Hold, 0.0, "")],
                },
            ],
        ),
        (
            "calm-markets",
            vec![TreeNode::If {
                id: "v1".into(),
                cond: Cond { left: src(Src::Vix, 1), op: Op::Gt, right: val(25.0) },
                then: vec![act("v2", Act::Sell, 0.0, "fear")],
                otherwise: vec![act("v3", Act::Buy, 0.9, "calm")],
            }],
        ),
    ]
}

fn blend(id: &str, name: &str, description: &str, symbols: &[&str], graph: BlendGraph) -> Blend {
    Blend {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        symbols: symbols.iter().map(|s| s.to_string()).collect(),
        graph,
        updated: 0,
    }
}

fn weekly_momentum() -> BlendGraph {
    let mut g = G::new();
    g.n("price", K::Price, &[("rate", txt("weekly"))])
        .titled("Price (weekly)")
        .n("roc", K::Roc, &[("period", num(60.0))])
        .n("up", K::Gt, &[("value", num(0.0))])
        .titled("Momentum > 0")
        .n("down", K::Lt, &[("value", num(-5.0))])
        .titled("Momentum < -5%")
        .n("regime", K::Latch, &[])
        .titled("Risk-on regime")
        .n("off", K::Not, &[])
        .n(
            "buy",
            K::Buy,
            &[("weight", num(1.0)), ("note", txt("momentum regime on"))],
        )
        .n("sell", K::Sell, &[("note", txt("momentum regime off"))])
        .n("first", K::Priority, &[("n", num(2.0))])
        .n("out", K::Output, &[]);
    g.w("price.close", "roc")
        .w("roc", "up.a")
        .w("roc", "down.a")
        .w("up", "regime.set")
        .w("down", "regime.reset")
        .w("regime", "buy.when")
        .w("regime", "off")
        .w("off", "sell.when")
        .w("buy.signal", "first.in1")
        .w("sell.signal", "first.in2")
        .w("first.signal", "out.signal");
    g.done(&[
        (
            "Weekly information rate: the price only updates on the first bar of each week",
            "teal",
            &["price", "roc"],
        ),
        (
            "Latch: on when momentum turns positive, off below -5%",
            "gold",
            &["up", "down", "regime"],
        ),
    ])
}

fn rsi_swing() -> BlendGraph {
    let mut g = G::new();
    g.n("price", K::Price, &[])
        .n("rsi", K::Rsi, &[("period", num(2.0))])
        .titled("RSI(2)")
        .n("oversold", K::Lt, &[("value", num(10.0))])
        .n("cool", K::Cooldown, &[("bars", num(10.0))])
        .titled("One entry per 10 bars")
        .n("overbought", K::Gt, &[("value", num(70.0))])
        .n("pos", K::Position, &[])
        .n("stale", K::Ge, &[("value", num(10.0))])
        .titled("Held 10+ bars")
        .n("exit", K::Or, &[("n", num(2.0))])
        .n(
            "buy",
            K::Buy,
            &[("weight", num(0.5)), ("note", txt("oversold bounce"))],
        )
        .n("sell", K::Sell, &[("note", txt("bounce done or stale"))])
        .n("first", K::Priority, &[("n", num(2.0))])
        .n("out", K::Output, &[]);
    g.w("price.close", "rsi")
        .w("rsi", "oversold.a")
        .w("oversold", "cool")
        .w("cool", "buy.when")
        .w("rsi", "overbought.a")
        .w("pos.bars_held", "stale.a")
        .w("overbought", "exit.in1")
        .w("stale", "exit.in2")
        .w("exit", "sell.when")
        .w("sell.signal", "first.in1")
        .w("buy.signal", "first.in2")
        .w("first.signal", "out.signal");
    g.done(&[
        (
            "Entry: deep oversold, with a cooldown",
            "green",
            &["rsi", "oversold", "cool"],
        ),
        (
            "Exit: overbought, or held too long (position feedback)",
            "red",
            &["overbought", "pos", "stale", "exit"],
        ),
    ])
}

fn month_end_vol() -> BlendGraph {
    let mut g = G::new();
    g.n("price", K::Price, &[])
        .n("sma", K::Sma, &[("period", num(200.0))])
        .n("trend", K::Gt, &[])
        .titled("Close > SMA(200)")
        .n("cal", K::Calendar, &[])
        .n("rebal_in", K::And, &[("n", num(2.0))])
        .titled("Month end, uptrend")
        .n("notrend", K::Not, &[])
        .n("rebal_out", K::And, &[("n", num(2.0))])
        .titled("Month end, downtrend")
        .n("full", K::Constant, &[("value", num(1.0))])
        .n("tw", K::TargetWeight, &[])
        .n("size", K::Sizing, &[("target", num(12.0)), ("period", num(20.0)), ("cap", num(1.0))])
        .n("sell", K::Sell, &[("note", txt("trend broke"))])
        .n("vix", K::Vix, &[])
        .n("fear", K::Gt, &[("value", num(30.0))])
        .titled("VIX > 30")
        .n("ask", K::Prompt, &[
            ("text", txt("Fear spike: the VIX is above 30. Sell to flat unless today's news shows a one-day panic that is already reversing.")),
            ("assume", txt("yes")),
            ("n", num(2.0)),
        ])
        .n("panic", K::Sell, &[("note", txt("fear spike"))])
        .n("first", K::Priority, &[("n", num(3.0))])
        .n("out", K::Output, &[]);
    g.w("price.close", "sma")
        .w("price.close", "trend.a")
        .w("sma", "trend.b")
        .w("cal.month_end", "rebal_in.in1")
        .w("trend", "rebal_in.in2")
        .w("trend", "notrend")
        .w("cal.month_end", "rebal_out.in1")
        .w("notrend", "rebal_out.in2")
        .w("full.value", "tw.weight")
        .w("rebal_in", "tw.when")
        .w("tw.signal", "size.signal")
        .w("rebal_out", "sell.when")
        .w("vix.vix", "fear.a")
        .w("fear", "ask.gate")
        .w("vix.vix", "ask.v1")
        .w("price.close", "ask.v2")
        .w("ask.yes", "panic.when")
        .w("panic.signal", "first.in1")
        .w("size.signal", "first.in2")
        .w("sell.signal", "first.in3")
        .w("first.signal", "out.signal");
    g.placed(
        &[
            ("price", 0, 50.0),
            ("sma", 1, 50.0),
            ("trend", 2, 50.0),
            ("notrend", 3, 50.0),
            ("rebal_out", 4, 50.0),
            ("sell", 5, 50.0),
            ("cal", 1, 280.0),
            ("rebal_in", 2, 280.0),
            ("full", 3, 280.0),
            ("tw", 4, 280.0),
            ("size", 5, 280.0),
            ("vix", 0, 520.0),
            ("fear", 1, 520.0),
            ("ask", 2, 520.0),
            ("panic", 3, 520.0),
            ("first", 6, 200.0),
            ("out", 7, 220.0),
        ],
        &[
            (
                "Trend: close above its 200-day average",
                "link",
                &["price", "sma", "trend"],
            ),
            (
                "Vol target: 12% annualized",
                "gold",
                &["full", "tw", "size"],
            ),
            (
                "Judgment: the agent decides on fear spikes",
                "coral",
                &["vix", "fear", "ask", "panic"],
            ),
        ],
    )
}

/// Starter blends for a new install.
pub fn templates() -> Vec<Blend> {
    let mut out: Vec<Blend> = legacy_trees()
        .into_iter()
        .map(|(id, nodes)| {
            let g = crate::tree::to_graph(&nodes);
            match id {
                "trend-guard" => blend(id, "Trend guard", "Own the index while its 50-day average is above the 200-day; ask the agent before adding when it is stretched.", &["SPY"], g),
                "dip-with-judgment" => blend(id, "Dip buyer with judgment", "Buy sharp five-day drops in large tech unless the news explains them; take profit back above the 20-day average.", &["QQQ", "AAPL", "MSFT"], g),
                _ => blend(id, "Calm markets only", "Hold the index when the VIX is calm, step aside when fear spikes.", &["SPY"], g),
            }
        })
        .collect();
    out.push(blend(
        "weekly-momentum",
        "Weekly momentum latch",
        "Reads price once a week; a latch turns the regime on when 60-bar momentum is positive and off below -5%, so it does not flip on noise.",
        &["QQQ"],
        weekly_momentum(),
    ));
    out.push(blend(
        "rsi-swing",
        "RSI(2) swing with cooldown",
        "Buy deep oversold days at most once per 10 bars; sell when overbought or after 10 bars held (reads its own position).",
        &["SPY", "IWM"],
        rsi_swing(),
    ));
    out.push(blend(
        "month-end-vol",
        "Month-end trend, vol targeted",
        "Rebalance on the last weekday of each month: in above the 200-day average, sized to 12% volatility, out below it. On fear spikes the agent judges.",
        &["SPY"],
        month_end_vol(),
    ));
    out
}
