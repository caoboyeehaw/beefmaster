//! The blend graph: nodes with typed ports, wires between them, comment frames, the node
//! catalog (ports and parameters of every kind) and the checks a graph must pass before it
//! is evaluated: limits, parameters, wire types, required inputs, one output, no cycles.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use ts_rs::TS;

pub const MAX_NODES: usize = 300;
pub const MAX_WIRES: usize = 600;
pub const MAX_FRAMES: usize = 60;
pub const MAX_PERIOD: u32 = 400;
pub const MAX_PROMPT: usize = 2_000;
pub const MAX_TEXT: usize = 300;

/// A dataflow graph evaluated once per bar for each symbol of the blend.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct BlendGraph {
    pub nodes: Vec<BlendNode>,
    pub wires: Vec<BlendWire>,
    /// Comment frames that group nodes on the canvas (no effect on evaluation).
    pub frames: Vec<BlendFrame>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendNode {
    pub id: String,
    pub kind: NodeKind,
    /// Optional display name; the kind's label when empty.
    #[serde(default)]
    pub title: String,
    /// Parameter values by name; a missing one takes the catalog default.
    #[serde(default)]
    pub params: BTreeMap<String, NodeParam>,
    /// Canvas position of the node's top-left corner.
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
}

/// A wire from an output port to an input port.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendWire {
    pub from: String,
    pub out: String,
    pub to: String,
    pub inp: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendFrame {
    pub id: String,
    pub title: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// A theme color name: coral, teal, gold, green, red, link or dim.
    #[serde(default)]
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(untagged)]
pub enum NodeParam {
    Num(f64),
    Text(String),
}

/// What flows on a wire. `any` input ports take every type; a `delay` output takes the
/// type of what feeds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum PortType {
    /// A number per bar (NaN while an indicator warms up).
    Series,
    /// True or false per bar.
    Bool,
    /// Buy / sell / hold with a weight, or nothing.
    Signal,
    /// Prompt text for the agent.
    Text,
    Any,
}

macro_rules! kinds {
    ($($k:ident),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[ts(export)]
        #[serde(rename_all = "snake_case")]
        pub enum NodeKind { $($k),* }
        impl NodeKind {
            pub const ALL: &'static [NodeKind] = &[$(NodeKind::$k),*];
        }
    };
}

kinds!(
    // sources
    Price,
    Vix,
    Constant,
    Calendar,
    Position,
    Symbol,
    // indicators
    Sma,
    Ema,
    Wma,
    Rsi,
    Atr,
    Macd,
    Bollinger,
    Donchian,
    Highest,
    Lowest,
    Roc,
    Zscore,
    Stdev,
    VolumeRatio,
    // math
    Add,
    Sub,
    Mul,
    Div,
    Abs,
    Neg,
    Min,
    Max,
    Clamp,
    MapRange,
    Round,
    // compare
    Gt,
    Lt,
    Ge,
    Le,
    Between,
    CrossAbove,
    CrossBelow,
    Changed,
    // logic and timing
    And,
    Or,
    Not,
    Xor,
    Latch,
    Delay,
    BarsSince,
    CountTrue,
    Edge,
    Cooldown,
    HoldFor,
    Pulse,
    // judgment
    Prompt,
    // actions and output
    Buy,
    Sell,
    Hold,
    TargetWeight,
    Priority,
    Sizing,
    Output,
);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PortSpec {
    pub name: String,
    pub label: String,
    pub ty: PortType,
    /// Inputs: must be wired. Unwired optional inputs read `default`.
    pub required: bool,
    /// What an unwired optional input reads, in words ("close", "true", "param value").
    pub default: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParamKind {
    Num { min: f64, max: f64, step: f64 },
    Choice { options: Vec<String> },
    Text { max: u32 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeParamSpec {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    pub default: NodeParam,
}

/// Inputs `{prefix}1..{prefix}N` where N is the node's `n` parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Variadic {
    pub prefix: String,
    pub label: String,
    pub ty: PortType,
    pub min: u32,
    pub max: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NodeSpec {
    pub kind: NodeKind,
    pub label: String,
    pub group: String,
    pub help: String,
    pub inputs: Vec<PortSpec>,
    pub outputs: Vec<PortSpec>,
    pub params: Vec<NodeParamSpec>,
    pub variadic: Option<Variadic>,
    /// Sources with an information rate (`rate`, `every` params).
    pub rated: bool,
}

pub const RATES: [&str; 4] = ["daily", "weekly", "monthly", "every_n"];

fn port(name: &str, label: &str, ty: PortType) -> PortSpec {
    PortSpec {
        name: name.into(),
        label: label.into(),
        ty,
        required: true,
        default: String::new(),
    }
}
fn opt(name: &str, label: &str, ty: PortType, default: &str) -> PortSpec {
    PortSpec {
        required: false,
        default: default.into(),
        ..port(name, label, ty)
    }
}
fn num(name: &str, label: &str, min: f64, max: f64, step: f64, default: f64) -> NodeParamSpec {
    NodeParamSpec {
        name: name.into(),
        label: label.into(),
        kind: ParamKind::Num { min, max, step },
        default: NodeParam::Num(default),
    }
}
fn period(default: f64) -> NodeParamSpec {
    num("period", "Bars", 1.0, MAX_PERIOD as f64, 1.0, default)
}
fn value(default: f64) -> NodeParamSpec {
    num("value", "Value", -1e9, 1e9, 0.0, default)
}
fn choice(name: &str, label: &str, options: &[&str]) -> NodeParamSpec {
    NodeParamSpec {
        name: name.into(),
        label: label.into(),
        kind: ParamKind::Choice {
            options: options.iter().map(|s| s.to_string()).collect(),
        },
        default: NodeParam::Text(options[0].into()),
    }
}
fn text(name: &str, label: &str, max: usize, default: &str) -> NodeParamSpec {
    NodeParamSpec {
        name: name.into(),
        label: label.into(),
        kind: ParamKind::Text { max: max as u32 },
        default: NodeParam::Text(default.into()),
    }
}

use PortType::{Any, Bool, Series, Signal, Text};

impl NodeKind {
    #[allow(clippy::type_complexity)]
    pub fn spec(self) -> NodeSpec {
        use NodeKind as K;
        let s = |name: &str| port(name, name, Series);
        let inp = || opt("in", "in", Series, "close");
        let out = || port("out", "out", Series);
        let bout = || port("out", "out", Bool);
        let sig = || port("signal", "signal", Signal);
        let when = || opt("when", "when", Bool, "true");
        let note = || opt("note", "note", Text, "note param");
        let a = || port("a", "a", Series);
        let b = || opt("b", "b", Series, "value");
        let x = || port("x", "x", Series);
        let n_in = |max| Variadic {
            prefix: "in".into(),
            label: "in".into(),
            ty: Bool,
            min: 2,
            max,
        };
        let (label, group, help, inputs, outputs, params, variadic, rated): (
            &str,
            &str,
            &str,
            Vec<PortSpec>,
            Vec<PortSpec>,
            Vec<NodeParamSpec>,
            Option<Variadic>,
            bool,
        ) = match self {
            K::Price => ("Price", "Sources", "Daily bar of the symbol being evaluated.", vec![], vec![s("open"), s("high"), s("low"), s("close"), s("volume")], vec![], None, true),
            K::Vix => ("VIX", "Sources", "CBOE volatility index close, aligned to the bar's day.", vec![], vec![s("vix")], vec![], None, true),
            K::Constant => ("Constant", "Sources", "A fixed number.", vec![], vec![port("value", "value", Series)], vec![value(0.0)], None, false),
            K::Calendar => ("Calendar", "Sources", "Day of week (1 Mon..5 Fri), month 1..12, day of month, and whether the next weekday starts a new month.", vec![], vec![s("dow"), s("month"), s("dom"), port("month_end", "month end", Bool)], vec![], None, false),
            K::Position => ("Position", "Sources", "The blend's own position in this symbol after the previous bar's decision: held, weight, bars held, unrealized % from the entry close.", vec![], vec![port("held", "held", Bool), s("weight"), s("bars_held"), port("unrl_pct", "unrealized %", Series)], vec![], None, true),
            K::Symbol => ("Symbol filter", "Sources", "True when the symbol being evaluated is in the list.", vec![], vec![port("match", "match", Bool)], vec![text("symbols", "Symbols", MAX_TEXT, "SPY")], None, false),
            K::Sma => ("SMA", "Indicators", "Simple moving average.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Ema => ("EMA", "Indicators", "Exponential moving average (seeded at the first value).", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Wma => ("WMA", "Indicators", "Linearly weighted moving average.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Rsi => ("RSI", "Indicators", "Wilder relative strength index, 0..100.", vec![inp()], vec![out()], vec![period(14.0)], None, false),
            K::Atr => ("ATR", "Indicators", "Wilder average true range of the bar, and as a percent of the close.", vec![], vec![s("atr"), port("pct", "atr %", Series)], vec![period(14.0)], None, false),
            K::Macd => ("MACD", "Indicators", "EMA(fast) - EMA(slow), its signal EMA and the histogram.", vec![inp()], vec![s("macd"), s("signal"), s("hist")], vec![num("fast", "Fast", 1.0, 400.0, 1.0, 12.0), num("slow", "Slow", 1.0, 400.0, 1.0, 26.0), num("signal", "Signal", 1.0, 400.0, 1.0, 9.0)], None, false),
            K::Bollinger => ("Bollinger", "Indicators", "SMA ± k population stdevs; %B is where the value sits in the band (0 lower, 1 upper).", vec![inp()], vec![s("upper"), s("mid"), s("lower"), port("pct_b", "%B", Series)], vec![period(20.0), num("k", "k", 0.1, 10.0, 0.1, 2.0)], None, false),
            K::Donchian => ("Donchian", "Indicators", "Highest high and lowest low of the window, and their middle.", vec![opt("high", "high", Series, "high"), opt("low", "low", Series, "low")], vec![s("upper"), s("lower"), s("mid")], vec![period(20.0)], None, false),
            K::Highest => ("Highest", "Indicators", "Highest value of the window.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Lowest => ("Lowest", "Indicators", "Lowest value of the window.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Roc => ("Return %", "Indicators", "Percent change over N bars.", vec![inp()], vec![out()], vec![period(5.0)], None, false),
            K::Zscore => ("Z-score", "Indicators", "(value - SMA) / stdev over N bars.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::Stdev => ("Stdev", "Indicators", "Population standard deviation over N bars.", vec![inp()], vec![out()], vec![period(20.0)], None, false),
            K::VolumeRatio => ("Volume ratio", "Indicators", "Volume / its N-bar average.", vec![opt("in", "in", Series, "volume")], vec![port("out", "ratio", Series)], vec![period(20.0)], None, false),
            K::Add => ("Add", "Math", "a + b.", vec![a(), b()], vec![out()], vec![value(0.0)], None, false),
            K::Sub => ("Subtract", "Math", "a - b.", vec![a(), b()], vec![out()], vec![value(0.0)], None, false),
            K::Mul => ("Multiply", "Math", "a × b.", vec![a(), b()], vec![out()], vec![value(1.0)], None, false),
            K::Div => ("Divide", "Math", "a / b (NaN when b is 0).", vec![a(), b()], vec![out()], vec![value(1.0)], None, false),
            K::Abs => ("Abs", "Math", "|a|.", vec![a()], vec![out()], vec![], None, false),
            K::Neg => ("Negate", "Math", "-a.", vec![a()], vec![out()], vec![], None, false),
            K::Min => ("Min", "Math", "The smaller of a and b.", vec![a(), b()], vec![out()], vec![value(0.0)], None, false),
            K::Max => ("Max", "Math", "The larger of a and b.", vec![a(), b()], vec![out()], vec![value(0.0)], None, false),
            K::Clamp => ("Clamp", "Math", "x limited to lo..hi.", vec![x()], vec![out()], vec![num("lo", "Low", -1e9, 1e9, 0.0, 0.0), num("hi", "High", -1e9, 1e9, 0.0, 1.0)], None, false),
            K::MapRange => ("Map range", "Math", "x mapped linearly from in-lo..in-hi to out-lo..out-hi, clamped.", vec![x()], vec![out()], vec![num("in_lo", "In low", -1e9, 1e9, 0.0, 0.0), num("in_hi", "In high", -1e9, 1e9, 0.0, 100.0), num("out_lo", "Out low", -1e9, 1e9, 0.0, 0.0), num("out_hi", "Out high", -1e9, 1e9, 0.0, 1.0)], None, false),
            K::Round => ("Round", "Math", "a rounded to N decimals.", vec![a()], vec![out()], vec![num("digits", "Decimals", 0.0, 6.0, 1.0, 0.0)], None, false),
            K::Gt => ("A > B", "Compare", "True when a > b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::Lt => ("A < B", "Compare", "True when a < b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::Ge => ("A ≥ B", "Compare", "True when a ≥ b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::Le => ("A ≤ B", "Compare", "True when a ≤ b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::Between => ("Between", "Compare", "True when lo ≤ x ≤ hi.", vec![x()], vec![bout()], vec![num("lo", "Low", -1e9, 1e9, 0.0, 30.0), num("hi", "High", -1e9, 1e9, 0.0, 70.0)], None, false),
            K::CrossAbove => ("Crosses above", "Compare", "True on the bar a goes from ≤ b to > b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::CrossBelow => ("Crosses below", "Compare", "True on the bar a goes from ≥ b to < b.", vec![a(), b()], vec![bout()], vec![value(0.0)], None, false),
            K::Changed => ("Changed", "Compare", "True when the value differs from the previous bar's.", vec![port("in", "in", Any)], vec![bout()], vec![], None, false),
            K::And => ("AND", "Logic", "True when every input is true.", vec![], vec![bout()], vec![num("n", "Inputs", 2.0, 16.0, 1.0, 2.0)], Some(n_in(16)), false),
            K::Or => ("OR", "Logic", "True when any input is true.", vec![], vec![bout()], vec![num("n", "Inputs", 2.0, 16.0, 1.0, 2.0)], Some(n_in(16)), false),
            K::Xor => ("XOR", "Logic", "True when an odd number of inputs are true.", vec![], vec![bout()], vec![num("n", "Inputs", 2.0, 16.0, 1.0, 2.0)], Some(n_in(16)), false),
            K::Not => ("NOT", "Logic", "True when the input is false.", vec![port("in", "in", Bool)], vec![bout()], vec![], None, false),
            K::Latch => ("Latch", "Logic", "Set/reset flip-flop: set turns it on, reset turns it off, otherwise it keeps its state. `wins` decides when both are true.", vec![port("set", "set", Bool), opt("reset", "reset", Bool, "false")], vec![bout()], vec![choice("wins", "When both", &["reset", "set"])], None, false),
            K::Delay => ("Delay", "Logic", "The input as it was N bars ago. The only node a wire may loop back into.", vec![port("in", "in", Any)], vec![port("out", "out", Any)], vec![num("bars", "Bars", 1.0, MAX_PERIOD as f64, 1.0, 1.0)], None, false),
            K::BarsSince => ("Bars since", "Logic", "Bars since the input was last true (0 on a true bar).", vec![port("in", "in", Bool)], vec![out()], vec![], None, false),
            K::CountTrue => ("Count true", "Logic", "How many of the last N bars were true.", vec![port("in", "in", Bool)], vec![out()], vec![period(10.0)], None, false),
            K::Edge => ("Edge", "Logic", "True on the bar the input turns on (rising), off (falling) or either.", vec![port("in", "in", Bool)], vec![bout()], vec![choice("mode", "Edge", &["rising", "falling", "both"])], None, false),
            K::Cooldown => ("Cooldown", "Logic", "Passes a true input, then ignores it for N bars.", vec![port("in", "in", Bool)], vec![bout()], vec![num("bars", "Bars", 1.0, MAX_PERIOD as f64, 1.0, 5.0)], None, false),
            K::HoldFor => ("Hold for", "Logic", "Stays true for N bars after the input was true.", vec![port("in", "in", Bool)], vec![bout()], vec![num("bars", "Bars", 1.0, MAX_PERIOD as f64, 1.0, 5.0)], None, false),
            K::Pulse => ("Every N bars", "Logic", "True on every Nth bar.", vec![], vec![bout()], vec![num("bars", "Bars", 1.0, MAX_PERIOD as f64, 1.0, 5.0)], None, false),
            K::Prompt => ("Prompt", "Judgment", "An instruction the agent weighs with judgment while the gate is true; it reads the wired values. Evaluation assumes the declared answer.", vec![opt("gate", "gate", Bool, "true")], vec![port("yes", "yes", Bool), port("no", "no", Bool), port("text", "text", Text)], vec![text("text", "Prompt", MAX_PROMPT, "Check today's news before acting."), choice("assume", "Assume", &["yes", "no"]), num("n", "Values", 0.0, 8.0, 1.0, 0.0)], Some(Variadic { prefix: "v".into(), label: "value".into(), ty: Any, min: 0, max: 8 }), false),
            K::Buy => ("Buy", "Actions", "Buy to a weight of the blend's capital (split across its symbols) while `when` is true.", vec![when(), opt("weight", "weight", Series, "weight param"), note()], vec![sig()], vec![num("weight", "Weight", 0.0, 1.0, 0.05, 1.0), text("note", "Note", MAX_TEXT, "")], None, false),
            K::Sell => ("Sell", "Actions", "Sell to flat while `when` is true.", vec![when(), note()], vec![sig()], vec![text("note", "Note", MAX_TEXT, "")], None, false),
            K::Hold => ("Hold", "Actions", "Keep the position while `when` is true.", vec![when(), note()], vec![sig()], vec![text("note", "Note", MAX_TEXT, "")], None, false),
            K::TargetWeight => ("Target weight", "Actions", "Hold a weight from a series (0..1, clamped; 0 sells) while `when` is true.", vec![port("weight", "weight", Series), when()], vec![sig()], vec![], None, false),
            K::Priority => ("Priority", "Actions", "The first active signal wins, in input order.", vec![], vec![sig()], vec![num("n", "Inputs", 1.0, 32.0, 1.0, 2.0)], Some(Variadic { prefix: "in".into(), label: "in".into(), ty: Signal, min: 1, max: 32 }), false),
            K::Sizing => ("Vol sizing", "Actions", "Scales a buy's weight by target vol / realized vol of the input (annualized %), capped.", vec![sig(), inp()], vec![sig()], vec![num("target", "Target vol %", 1.0, 200.0, 1.0, 15.0), period(20.0), num("cap", "Max scale", 0.1, 10.0, 0.1, 1.0)], None, false),
            K::Output => ("Output", "Actions", "The blend's decision for the symbol. Exactly one per blend.", vec![sig()], vec![], vec![], None, false),
        };
        let mut params = params;
        if rated {
            params.push(choice("rate", "Rate", &RATES));
            params.push(num(
                "every",
                "Every N bars",
                1.0,
                MAX_PERIOD as f64,
                1.0,
                5.0,
            ));
        }
        NodeSpec {
            kind: self,
            label: label.into(),
            group: group.into(),
            help: help.into(),
            inputs,
            outputs,
            params,
            variadic,
            rated,
        }
    }
}

/// Every node kind with its ports and parameters, for the editor's palette.
pub fn catalog() -> Vec<NodeSpec> {
    NodeKind::ALL.iter().map(|k| k.spec()).collect()
}

/// A problem that keeps a graph from running, pinned to a node or wire when it has one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendIssue {
    pub node: Option<String>,
    /// Index into `wires`.
    pub wire: Option<u32>,
    pub msg: String,
}

impl BlendNode {
    pub fn new(id: &str, kind: NodeKind, x: f64, y: f64) -> Self {
        Self {
            id: id.into(),
            kind,
            title: String::new(),
            params: BTreeMap::new(),
            x,
            y,
        }
    }

    pub fn with(mut self, name: &str, v: impl Into<NodeParam>) -> Self {
        self.params.insert(name.into(), v.into());
        self
    }

    /// A numeric parameter, or its default.
    pub fn num(&self, name: &str) -> f64 {
        match self.params.get(name) {
            Some(NodeParam::Num(v)) => *v,
            _ => match self.kind.spec().params.into_iter().find(|p| p.name == name) {
                Some(NodeParamSpec {
                    default: NodeParam::Num(v),
                    ..
                }) => v,
                _ => 0.0,
            },
        }
    }

    /// A text or choice parameter, or its default.
    pub fn text(&self, name: &str) -> String {
        match self.params.get(name) {
            Some(NodeParam::Text(v)) => v.clone(),
            _ => match self.kind.spec().params.into_iter().find(|p| p.name == name) {
                Some(NodeParamSpec {
                    default: NodeParam::Text(v),
                    ..
                }) => v,
                _ => String::new(),
            },
        }
    }

    /// Concrete input ports (variadic ones expanded by the `n` parameter).
    pub fn inputs(&self) -> Vec<PortSpec> {
        let spec = self.kind.spec();
        let mut v = spec.inputs;
        if let Some(var) = spec.variadic {
            let n = (self.num("n").round().max(0.0) as u32).clamp(var.min, var.max);
            for k in 1..=n {
                v.push(PortSpec {
                    name: format!("{}{k}", var.prefix),
                    label: format!("{} {k}", var.label),
                    ty: var.ty,
                    required: var.prefix == "in" && self.kind != NodeKind::Priority,
                    default: if var.ty == Bool {
                        String::new()
                    } else {
                        "none".into()
                    },
                });
            }
        }
        v
    }

    pub fn outputs(&self) -> Vec<PortSpec> {
        self.kind.spec().outputs
    }

    /// Display name: the title, else the kind's label with its main parameters.
    pub fn label(&self) -> String {
        if !self.title.trim().is_empty() {
            return self.title.trim().to_string();
        }
        use NodeKind as K;
        let p = |n: &str| fmt_num(self.num(n));
        let base = self.kind.spec().label;
        match self.kind {
            K::Sma
            | K::Ema
            | K::Wma
            | K::Rsi
            | K::Atr
            | K::Highest
            | K::Lowest
            | K::Zscore
            | K::Stdev
            | K::VolumeRatio
            | K::Donchian => format!("{base}({})", p("period")),
            K::Roc => format!("{}-bar return %", p("period")),
            K::Bollinger => format!("Bollinger({}, {})", p("period"), p("k")),
            K::Macd => format!("MACD({}, {}, {})", p("fast"), p("slow"), p("signal")),
            K::Constant => p("value"),
            K::Delay => format!("Delay {}", p("bars")),
            K::CountTrue => format!("Count true ({})", p("period")),
            K::Cooldown | K::HoldFor | K::Pulse => format!("{base} ({})", p("bars")),
            K::Between => format!("Between {} and {}", p("lo"), p("hi")),
            K::Buy => format!("BUY {:.0}%", self.num("weight") * 100.0),
            K::Sell => "SELL".into(),
            K::Hold => "HOLD".into(),
            K::Output => "OUTPUT".into(),
            _ => base,
        }
    }

    pub fn rate(&self) -> (String, u32) {
        (self.text("rate"), self.num("every").round().max(1.0) as u32)
    }
}

impl From<f64> for NodeParam {
    fn from(v: f64) -> Self {
        NodeParam::Num(v)
    }
}
impl From<&str> for NodeParam {
    fn from(v: &str) -> Self {
        NodeParam::Text(v.into())
    }
}

pub(crate) fn fmt_num(v: f64) -> String {
    if !v.is_finite() {
        "n/a".into()
    } else if v == v.round() && v.abs() < 1e9 {
        format!("{v:.0}")
    } else if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

/// A wire's resolved endpoints.
pub(crate) struct Edge {
    pub from: usize,
    pub out: usize,
    pub to: usize,
    pub inp: usize,
}

impl BlendGraph {
    pub fn node(&self, id: &str) -> Option<&BlendNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn uses_vix(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == NodeKind::Vix)
    }

    pub fn has_prompt(&self) -> bool {
        self.nodes.iter().any(|n| n.kind == NodeKind::Prompt)
    }

    /// The type an output port carries (a delay's is the type feeding it).
    pub fn out_type(&self, node: &str, port: &str) -> PortType {
        let mut seen = HashSet::new();
        let (mut node, mut port) = (node.to_string(), port.to_string());
        loop {
            let Some(n) = self.node(&node) else {
                return Series;
            };
            let ty = n
                .outputs()
                .into_iter()
                .find(|p| p.name == port)
                .map_or(Series, |p| p.ty);
            if ty != Any {
                return ty;
            }
            if !seen.insert(node.clone()) {
                return Series;
            }
            match self.wires.iter().find(|w| w.to == node && w.inp == "in") {
                Some(w) => (node, port) = (w.from.clone(), w.out.clone()),
                None => return Series,
            }
        }
    }

    /// Everything that keeps the graph from running; empty when it is sound.
    pub fn issues(&self) -> Vec<BlendIssue> {
        let mut out = Vec::new();
        let mut at = |node: Option<&str>, wire: Option<usize>, msg: String| {
            out.push(BlendIssue {
                node: node.map(str::to_string),
                wire: wire.map(|w| w as u32),
                msg,
            })
        };
        if self.nodes.is_empty() {
            at(None, None, "add at least one node".into());
            return out;
        }
        if self.nodes.len() > MAX_NODES {
            at(None, None, format!("a blend has at most {MAX_NODES} nodes"));
        }
        if self.wires.len() > MAX_WIRES {
            at(None, None, format!("a blend has at most {MAX_WIRES} wires"));
        }
        if self.frames.len() > MAX_FRAMES {
            at(
                None,
                None,
                format!("a blend has at most {MAX_FRAMES} frames"),
            );
        }
        for f in &self.frames {
            if f.title.chars().count() > MAX_TEXT
                || ![f.x, f.y, f.w, f.h].iter().all(|v| v.is_finite())
            {
                at(None, None, "frame titles are at most 300 characters".into());
            }
        }
        let mut ids = HashSet::new();
        for n in &self.nodes {
            if n.id.is_empty() || n.id.len() > 40 || !ids.insert(n.id.as_str()) {
                at(
                    Some(&n.id),
                    None,
                    format!("node id `{}` is empty, too long or repeated", n.id),
                );
            }
            if !n.x.is_finite() || !n.y.is_finite() || n.title.chars().count() > 60 {
                at(Some(&n.id), None, "bad position or title".into());
            }
            let spec = n.kind.spec();
            for (name, v) in &n.params {
                let Some(ps) = spec.params.iter().find(|p| &p.name == name) else {
                    at(
                        Some(&n.id),
                        None,
                        format!("{}: no parameter `{name}`", n.label()),
                    );
                    continue;
                };
                let bad = match (&ps.kind, v) {
                    (ParamKind::Num { min, max, .. }, NodeParam::Num(x)) => {
                        !x.is_finite() || x < min || x > max
                    }
                    (ParamKind::Choice { options }, NodeParam::Text(t)) => !options.contains(t),
                    (ParamKind::Text { max }, NodeParam::Text(t)) => {
                        t.chars().count() > *max as usize
                    }
                    _ => true,
                };
                if bad {
                    let range = match &ps.kind {
                        ParamKind::Num { min, max, .. } => {
                            format!("a number from {} to {}", fmt_num(*min), fmt_num(*max))
                        }
                        ParamKind::Choice { options } => format!("one of {}", options.join(", ")),
                        ParamKind::Text { max } => format!("text of at most {max} characters"),
                    };
                    at(
                        Some(&n.id),
                        None,
                        format!("{}: {} must be {range}", n.label(), ps.label),
                    );
                }
            }
            if n.kind == NodeKind::Prompt && n.text("text").trim().is_empty() {
                at(Some(&n.id), None, "a prompt needs text".into());
            }
            if n.kind == NodeKind::Symbol && n.text("symbols").trim().is_empty() {
                at(Some(&n.id), None, "list at least one symbol".into());
            }
        }
        let outputs: Vec<&BlendNode> = self
            .nodes
            .iter()
            .filter(|n| n.kind == NodeKind::Output)
            .collect();
        match outputs.len() {
            0 => at(
                None,
                None,
                "add an Output node: it is the blend's decision".into(),
            ),
            1 => {}
            _ => {
                for o in &outputs[1..] {
                    at(
                        Some(&o.id),
                        None,
                        "a blend has exactly one Output node".into(),
                    );
                }
            }
        }
        let idx: HashMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(k, n)| (n.id.as_str(), k))
            .collect();
        let mut fed: HashSet<(&str, &str)> = HashSet::new();
        for (k, w) in self.wires.iter().enumerate() {
            let (Some(&f), Some(&t)) = (idx.get(w.from.as_str()), idx.get(w.to.as_str())) else {
                at(None, Some(k), "wire to or from a missing node".into());
                continue;
            };
            let (fnode, tnode) = (&self.nodes[f], &self.nodes[t]);
            let Some(_) = fnode.outputs().into_iter().find(|p| p.name == w.out) else {
                at(
                    Some(&w.from),
                    Some(k),
                    format!("{} has no output `{}`", fnode.label(), w.out),
                );
                continue;
            };
            let Some(ip) = tnode.inputs().into_iter().find(|p| p.name == w.inp) else {
                at(
                    Some(&w.to),
                    Some(k),
                    format!("{} has no input `{}`", tnode.label(), w.inp),
                );
                continue;
            };
            let ot = self.out_type(&w.from, &w.out);
            if ip.ty != Any && ot != ip.ty {
                at(
                    Some(&w.to),
                    Some(k),
                    format!(
                        "{}.{} takes {}, not {} from {}",
                        tnode.label(),
                        ip.label,
                        type_name(ip.ty),
                        type_name(ot),
                        fnode.label()
                    ),
                );
            }
            if !fed.insert((w.to.as_str(), w.inp.as_str())) {
                at(
                    Some(&w.to),
                    Some(k),
                    format!("{}.{} has more than one wire", tnode.label(), ip.label),
                );
            }
        }
        for n in &self.nodes {
            for p in n.inputs() {
                if p.required && !fed.contains(&(n.id.as_str(), p.name.as_str())) {
                    at(
                        Some(&n.id),
                        None,
                        format!("{}: wire the `{}` input", n.label(), p.label),
                    );
                }
            }
        }
        if let Err(stuck) = self.order() {
            for k in stuck {
                at(
                    Some(&self.nodes[k].id),
                    None,
                    format!(
                        "{} is in a loop; feed values back through a Delay node",
                        self.nodes[k].label()
                    ),
                );
            }
        }
        out
    }

    /// Resolved wires (those whose endpoints exist).
    pub(crate) fn edges(&self) -> Vec<Edge> {
        let idx: HashMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(k, n)| (n.id.as_str(), k))
            .collect();
        self.wires
            .iter()
            .filter_map(|w| {
                let f = *idx.get(w.from.as_str())?;
                let t = *idx.get(w.to.as_str())?;
                let out = self.nodes[f]
                    .outputs()
                    .iter()
                    .position(|p| p.name == w.out)?;
                let inp = self.nodes[t]
                    .inputs()
                    .iter()
                    .position(|p| p.name == w.inp)?;
                Some(Edge {
                    from: f,
                    out,
                    to: t,
                    inp,
                })
            })
            .collect()
    }

    /// Node indices in evaluation order (Kahn). Wires into a Delay do not order it: a delay
    /// reads its input's earlier bars, so it is how a graph feeds back. `Err` lists the nodes
    /// caught in a loop.
    pub(crate) fn order(&self) -> Result<Vec<usize>, Vec<usize>> {
        let n = self.nodes.len();
        let mut indeg = vec![0usize; n];
        let mut next: Vec<Vec<usize>> = vec![Vec::new(); n];
        for e in self.edges() {
            if self.nodes[e.to].kind == NodeKind::Delay {
                continue;
            }
            indeg[e.to] += 1;
            next[e.from].push(e.to);
        }
        let mut ready: Vec<usize> = (0..n).rev().filter(|&k| indeg[k] == 0).collect();
        let mut order = Vec::with_capacity(n);
        while let Some(k) = ready.pop() {
            order.push(k);
            for &m in next[k].iter().rev() {
                indeg[m] -= 1;
                if indeg[m] == 0 {
                    ready.push(m);
                }
            }
        }
        if order.len() == n {
            Ok(order)
        } else {
            Err((0..n).filter(|&k| indeg[k] > 0).collect())
        }
    }
}

pub(crate) fn type_name(t: PortType) -> &'static str {
    match t {
        Series => "a number series",
        Bool => "true/false",
        Signal => "a signal",
        Text => "text",
        Any => "any value",
    }
}
