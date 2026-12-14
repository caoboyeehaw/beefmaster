//! Market-condition operands, three-state regimes and the search's new regime rules, on
//! synthetic bars only: no number here is a result.

use std::collections::HashMap;

use bm_backtest::BacktestRequest;
use bm_core::Bar;

use super::*;
use crate::alloc::{
    backtest as alloc_backtest, regime_nodes3, regime_nodes_full, regime_nodes_with, Frame,
    RegimeFilter, RegimeSpec, ThreeState,
};
use crate::search::{self, SearchSpec};
use crate::{evaluate, Act, Blend, Cond, Node, Op, Operand, SleeveSpec, Src};

const T0: i64 = 1_600_000_000;

fn bars(c: &[f64]) -> Vec<Bar> {
    c.iter()
        .enumerate()
        .map(|(k, &p)| Bar {
            t: T0 + k as i64 * 86_400,
            open: p,
            high: p * 1.005,
            low: p * 0.995,
            close: p,
            adj_close: p,
            volume: 1e6,
        })
        .collect()
}

fn path(n: usize, g: impl Fn(usize) -> f64) -> Vec<f64> {
    let mut p = 100.0;
    (0..n)
        .map(|k| {
            if k > 0 {
                p *= g(k);
            }
            p
        })
        .collect()
}

fn op(src: Src, period: u32) -> Operand {
    Operand {
        src,
        period,
        value: 0.0,
    }
}

fn val(v: f64) -> Operand {
    Operand {
        src: Src::Value,
        period: 1,
        value: v,
    }
}

fn x<'a>(c: &'a [f64], aux: Option<&'a Aux>) -> Inputs<'a> {
    Inputs {
        high: c,
        low: c,
        close: c,
        vix: &[],
        aux,
    }
}

fn aux(pairs: &[(&str, Vec<f64>)]) -> Aux {
    pairs
        .iter()
        .map(|(s, v)| (s.to_string(), v.clone()))
        .collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn each_operand_reads_its_value_on_synthetic_bars() {
    let c = vec![100.0; 3];
    // VIX term structure: spot over 3-month.
    let a = aux(&[
        ("^VIX", vec![20.0, 20.0, 16.0]),
        ("^VIX3M", vec![25.0, 22.0, 20.0]),
    ]);
    assert!(near(
        op(Src::VixTerm, 1).eval(&x(&c, Some(&a))).unwrap(),
        0.8
    ));
    // Yield curve: 10y minus 3m, inverted here.
    let a = aux(&[("^TNX", vec![4.0, 4.1, 4.2]), ("^IRX", vec![5.0, 5.1, 5.3])]);
    assert!(near(
        op(Src::Curve, 1).eval(&x(&c, Some(&a))).unwrap(),
        -1.1
    ));
    // Credit: HYG/IEF ratio 1,1,1,1.5 -> average 1.125 -> +33.3%.
    let c4 = vec![100.0; 4];
    let a = aux(&[("HYG", vec![1.0, 1.0, 1.0, 1.5]), ("IEF", vec![1.0; 4])]);
    let v = op(Src::Credit, 4).eval(&x(&c4, Some(&a))).unwrap();
    assert!(near(v, (1.5 / 1.125 - 1.0) * 100.0), "{v}");
    // Breadth: RSP lagging SPY -> below its average.
    let a = aux(&[("RSP", vec![1.0, 1.0, 1.0, 0.9]), ("SPY", vec![1.0; 4])]);
    let v = op(Src::Breadth, 4).eval(&x(&c4, Some(&a))).unwrap();
    assert!(near(v, (0.9 / 0.975 - 1.0) * 100.0), "{v}");
    // Trend strength: a +1/day ramp with high = close + 1, low = close - 1 has ATR 2 and sits
    // 2 above its 5-day SMA: one ATR.
    let c: Vec<f64> = (0..40).map(|k| 100.0 + k as f64).collect();
    let h: Vec<f64> = c.iter().map(|v| v + 1.0).collect();
    let l: Vec<f64> = c.iter().map(|v| v - 1.0).collect();
    let xi = Inputs {
        high: &h,
        low: &l,
        close: &c,
        vix: &[],
        aux: None,
    };
    assert!(near(op(Src::TrendAtr, 5).eval(&xi).unwrap(), 1.0));
    // Drawdown from the high: 120 -> 90 is 25%.
    let c = vec![100.0, 120.0, 110.0, 90.0];
    assert!(near(op(Src::Drawdown, 4).eval(&x(&c, None)).unwrap(), 25.0));
    assert!(near(op(Src::Drawdown, 1).eval(&x(&c, None)).unwrap(), 0.0));
    // Vol percentile: quiet for a year, wild for the last 20 days -> 100; the reverse -> low.
    let n = 300;
    let calm_then_wild = path(n, |k| {
        if k > n - 20 {
            if k % 2 == 0 {
                1.03
            } else {
                0.97
            }
        } else if k % 2 == 0 {
            1.002
        } else {
            0.998
        }
    });
    assert!(near(
        op(Src::VolPct, 20).eval(&x(&calm_then_wild, None)).unwrap(),
        100.0
    ));
    let wild_then_calm = path(n, |k| {
        if k > n - 40 {
            if k % 2 == 0 {
                1.002
            } else {
                0.998
            }
        } else if k % 2 == 0 {
            1.03
        } else {
            0.97
        }
    });
    let v = op(Src::VolPct, 20).eval(&x(&wild_then_calm, None)).unwrap();
    assert!(v < 15.0, "{v}");
    assert_eq!(
        op(Src::VolPct, 20).eval(&x(&calm_then_wild[..200], None)),
        None
    );
}

fn score_aux(n: usize, credit_up: bool) -> Aux {
    let up: Vec<f64> = (0..n).map(|k| 100.0 + k as f64).collect();
    let flat = vec![100.0; n];
    aux(&[
        ("^VIX", vec![15.0; n]),
        ("^VIX3M", vec![18.0; n]),
        ("HYG", if credit_up { up.clone() } else { flat.clone() }),
        ("IEF", if credit_up { flat.clone() } else { up.clone() }),
        ("RSP", up.clone()),
        ("SPY", flat),
    ])
}

#[test]
fn risk_score_counts_signals_and_says_which() {
    let n = 80;
    let c: Vec<f64> = (0..n).map(|k| 100.0 + k as f64).collect();
    let a = score_aux(n, true);
    assert_eq!(op(Src::RiskScore, 20).eval(&x(&c, Some(&a))), Some(4.0));
    let a = score_aux(n, false);
    assert_eq!(op(Src::RiskScore, 20).eval(&x(&c, Some(&a))), Some(3.0));
    let cond = Cond {
        left: op(Src::RiskScore, 20),
        op: Op::Gt,
        right: val(3.5),
    };
    let (yes, fact) = cond.eval(&x(&c, Some(&a))).unwrap();
    assert!(!yes);
    assert!(
        fact.contains("trend yes, VIX term yes, credit no, breadth yes"),
        "{fact}"
    );
}

#[test]
fn missing_data_makes_the_condition_false_with_a_fact_never_a_panic() {
    let c: Vec<f64> = (0..80).map(|k| 100.0 + k as f64).collect();
    let cond = |src, period, o, v| Node::If {
        id: "c".into(),
        cond: Cond {
            left: op(src, period),
            op: o,
            right: val(v),
        },
        then: vec![Node::Action {
            id: "yes".into(),
            act: Act::Buy,
            weight: 1.0,
            note: String::new(),
        }],
        otherwise: vec![Node::Action {
            id: "no".into(),
            act: Act::Sell,
            weight: 0.0,
            note: String::new(),
        }],
    };
    // No series at all, a half pair, a pair whose last value is not trading yet, and a series
    // shorter than the bars (misaligned): every one is false and named.
    let half = aux(&[("HYG", vec![1.0; 80])]);
    let late = aux(&[("^VIX", vec![15.0; 80]), ("^VIX3M", vec![f64::NAN; 80])]);
    let short = aux(&[("^TNX", vec![4.0; 10]), ("^IRX", vec![3.0; 10])]);
    let cases: Vec<(Node, Option<&Aux>, &str)> = vec![
        (
            cond(Src::Credit, 20, Op::Lt, 100.0),
            None,
            "no HYG / IEF data",
        ),
        (
            cond(Src::Credit, 20, Op::Lt, 100.0),
            Some(&half),
            "no IEF data",
        ),
        (
            cond(Src::VixTerm, 1, Op::Lt, 5.0),
            Some(&late),
            "no ^VIX3M data",
        ),
        (
            cond(Src::Curve, 1, Op::Gt, -9.0),
            Some(&short),
            "no ^TNX / ^IRX data",
        ),
        (
            cond(Src::Breadth, 20, Op::Lt, 100.0),
            None,
            "no RSP / SPY data",
        ),
        (
            cond(Src::RiskScore, 20, Op::Lt, 9.0),
            None,
            "no ^VIX / ^VIX3M / HYG",
        ),
    ];
    for (node, a, want) in cases {
        let t = evaluate(&[node], &x(&c, a), 1);
        assert_eq!(t.action.as_deref(), Some("no"), "{want}");
        assert!(
            t.facts[0].contains(want) && t.facts[0].ends_with("(no)"),
            "{:?}",
            t.facts
        );
    }
    // Too little history is said as such.
    let t = evaluate(&[cond(Src::Drawdown, 252, Op::Lt, 99.0)], &x(&c, None), 1);
    assert!(t.facts[0].contains("not enough history"), "{:?}", t.facts);
    // A backtest without the data says so in its notes and keeps running.
    let b = Blend {
        id: "credit".into(),
        name: "Credit".into(),
        symbols: vec!["SPY".into()],
        nodes: vec![cond(Src::Credit, 20, Op::Gt, 0.0)],
        ..Default::default()
    };
    let d = HashMap::from([("SPY".to_string(), bars(&c))]);
    let r = crate::backtest(&b, &BacktestRequest::default(), &d).unwrap();
    assert!(
        r.notes.iter().any(|n| n.starts_with("HYG not supplied")),
        "{:?}",
        r.notes
    );
    assert!(r.equity.iter().all(|e| e.is_finite()));
}

#[test]
fn signal_data_is_declared_validated_and_explained() {
    let mut b = Blend {
        id: "s".into(),
        name: "Signals".into(),
        symbols: vec!["QQQ".into()],
        nodes: vec![Node::If {
            id: "c".into(),
            cond: Cond {
                left: op(Src::RiskScore, 200),
                op: Op::Gt,
                right: op(Src::Curve, 1),
            },
            then: vec![],
            otherwise: vec![],
        }],
        ..Default::default()
    };
    b.validate().unwrap();
    let (req, opt) = b.data_symbols();
    assert_eq!(req, ["QQQ"]);
    for s in ["^VIX", "^VIX3M", "HYG", "IEF", "RSP", "SPY", "^TNX", "^IRX"] {
        assert!(opt.iter().any(|o| o == s), "{s} in {opt:?}");
    }
    let needs = b.signal_needs();
    assert!(
        needs.iter().any(|l| l.contains("reads ^TNX, ^IRX")),
        "{needs:?}"
    );
    let text = crate::render(&b);
    assert!(text.contains("Risk-on score counts four signals"), "{text}");
    assert!(text.contains("inverted"), "{text}");
    assert!(text.contains("Data: "), "{text}");
    // A lookback of 1 bar is refused for averages, naming what the operand reads.
    if let Node::If { cond, .. } = &mut b.nodes[0] {
        cond.left = op(Src::Credit, 1);
    }
    let e = b.validate().unwrap_err();
    assert!(e.contains("at least 2") && e.contains("HYG, IEF"), "{e}");
}

#[test]
fn aligned_series_never_read_a_later_bar() {
    // Gaps, a late start and an unsorted feed.
    let days = [10, 11, 12, 15, 16];
    let at = |day: i64, close: f64, adj: f64| Bar {
        t: day * 86_400 + 3600,
        open: close,
        high: close,
        low: close,
        close,
        adj_close: adj,
        volume: 0.0,
    };
    let feed = vec![
        at(12, 3.0, 3.0),
        at(11, 2.0, 2.0),
        at(17, 9.0, 9.0),
        at(14, 4.0, 0.0),
    ];
    let v = align(&days, &feed);
    assert!(v[0].is_nan());
    assert_eq!(&v[1..], &[2.0, 3.0, 4.0, 4.0]);

    // A frame's trace at close k is the same as one built from data that ends at k.
    let n = 260;
    let mut d: HashMap<String, Vec<Bar>> = HashMap::new();
    d.insert(
        "SPY".into(),
        bars(&path(n, |k| 1.0 + 0.01 * (k as f64 / 9.0).sin())),
    );
    d.insert(
        "RSP".into(),
        bars(&path(n, |k| 1.0 + 0.012 * (k as f64 / 7.0).sin())),
    );
    d.insert(
        "HYG".into(),
        bars(&path(n, |k| 1.0 + 0.008 * (k as f64 / 5.0).cos())),
    );
    d.insert("IEF".into(), bars(&path(n, |_| 1.0001)));
    d.insert(
        "^VIX".into(),
        bars(&path(n, |k| 1.0 + 0.05 * (k as f64 / 4.0).sin())),
    );
    d.insert("^VIX3M".into(), bars(&path(n, |_| 1.0)));
    let spec = RegimeSpec {
        sma: 20,
        risk_on: vec![SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0)],
        three_state: Some(ThreeState {
            bull_at: 4,
            bear_at: 1,
            neutral: vec![SleeveSpec::new("buy_hold", &["SPY"], &[], 0.5)],
        }),
        ..Default::default()
    };
    let b = spec.blend().unwrap();
    let req = BacktestRequest::default();
    let f = Frame::new(&b, &req, &d).unwrap();
    let mut states = std::collections::HashSet::new();
    for k in [60, 100, 150, 200, n - 1] {
        let cut = f.t(k);
        let past: HashMap<String, Vec<Bar>> = d
            .iter()
            .map(|(s, v)| {
                (
                    s.clone(),
                    v.iter().filter(|b| b.t <= cut).cloned().collect(),
                )
            })
            .collect();
        let g = Frame::new(&b, &req, &past).unwrap();
        let (now, then) = (f.trace(&b.nodes, k), g.trace(&b.nodes, g.len() - 1));
        assert_eq!(now.facts, then.facts, "close {k}");
        assert_eq!(now.action, then.action);
        states.insert(now.action.unwrap());
    }
    assert!(states.len() >= 2, "{states:?}");
}

fn three() -> ThreeState {
    ThreeState {
        bull_at: 4,
        bear_at: 1,
        neutral: vec![SleeveSpec::new(
            "covered_call",
            &["QQQ"],
            &[("delta", 0.3)],
            0.5,
        )],
    }
}

#[test]
fn three_state_regime_switches_bull_neutral_and_bear() {
    let ts = three();
    let bull = [SleeveSpec::new("levered_trend", &[], &[], 1.0)];
    let bear = [SleeveSpec::new("dual_momentum", &[], &[], 1.0)];
    let nodes = regime_nodes3(20, &ts, &bull, &bear, None, None);
    let n = 80;
    let up: Vec<f64> = (0..n).map(|k| 100.0 + k as f64).collect();
    let down: Vec<f64> = (0..n).map(|k| 200.0 - k as f64).collect();
    let all_on = score_aux(n, true);
    let mut off = score_aux(n, false);
    off.insert("^VIX".into(), vec![30.0; n]);
    let mut mixed = score_aux(n, false);
    mixed.insert("RSP".into(), vec![100.0; n]);
    let at = |c: &[f64], a: Option<&Aux>| evaluate(&nodes, &x(c, a), 1).action.unwrap();
    assert_eq!(at(&up, Some(&all_on)), "on"); // 4 of 4
    assert_eq!(at(&down, Some(&all_on)), "neutral"); // 3: trend fails
    assert_eq!(at(&up, Some(&mixed)), "neutral"); // 2: credit and breadth fail
    assert_eq!(at(&down, Some(&off)), "off"); // 1: only breadth
    assert_eq!(at(&up, None), "off"); // no data: bear, said in the fact
    let t = evaluate(&nodes, &x(&up, None), 1);
    assert!(t.facts[0].contains("no ^VIX"), "{:?}", t.facts);

    // As a spec: validated, guard fallback mapped, rendered in plain words.
    let spec = RegimeSpec {
        name: "Three".into(),
        regime: "spy".into(),
        risk_on: bull.to_vec(),
        risk_off: bear.to_vec(),
        three_state: Some(ts.clone()),
        guard: Some(crate::Guard {
            fallback: "neutral".into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let b = spec.blend().unwrap();
    assert!(b.is_allocator() && !b.uses_puts());
    let text = crate::render(&b);
    assert!(
        text.contains("IF risk-on score (0-4, trend SMA(200)) > 3.50"),
        "{text}"
    );
    assert!(
        text.contains("[neutral] ALLOCATE 50% covered_call"),
        "{text}"
    );
    assert!(text.contains("hold ALLOCATE `neutral`"), "{text}");
    let bad = RegimeSpec {
        three_state: Some(ThreeState {
            bull_at: 2,
            bear_at: 2,
            ..Default::default()
        }),
        ..spec
    };
    assert!(bad.blend().unwrap_err().contains("bear_at < bull_at"));
}

#[test]
fn three_state_backtest_moves_between_its_three_allocations() {
    // SPY and credit/breadth series that take turns: the score walks through every state.
    let n = 600;
    let wave = |p: f64, ph: f64| {
        move |k: usize| 1.0 + 0.006 * ((k as f64 / p) * std::f64::consts::TAU + ph).sin()
    };
    let mut d: HashMap<String, Vec<Bar>> = HashMap::new();
    d.insert("SPY".into(), bars(&path(n, wave(200.0, 0.0))));
    d.insert("RSP".into(), bars(&path(n, wave(150.0, 1.0))));
    d.insert("HYG".into(), bars(&path(n, wave(170.0, 2.0))));
    d.insert("IEF".into(), bars(&path(n, |_| 1.0001)));
    d.insert("^VIX".into(), bars(&path(n, wave(90.0, 0.5))));
    d.insert("^VIX3M".into(), bars(&path(n, |_| 1.0)));
    d.insert("QQQ".into(), bars(&path(n, |_| 1.0005)));
    d.insert("TLT".into(), bars(&path(n, |_| 1.0001)));
    let spec = RegimeSpec {
        sma: 50,
        risk_on: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
        risk_off: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        three_state: Some(ThreeState {
            bull_at: 3,
            bear_at: 1,
            neutral: vec![
                SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
                SleeveSpec::new("buy_hold", &["TLT"], &[], 0.5),
            ],
        }),
        ..Default::default()
    };
    let mut b = spec.blend().unwrap();
    b.id = "three".into();
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let run = crate::alloc::run(&b, &req, &d).unwrap();
    let mut seen = std::collections::HashSet::new();
    for c in &run.plan.choices {
        if let crate::alloc::Choice::Node(i) = c {
            seen.insert(run.plan.nodes[*i].id.clone());
        }
    }
    assert_eq!(seen.len(), 3, "{seen:?}");
    let r = alloc_backtest(&b, &req, &d).unwrap();
    assert!(r.equity.iter().all(|e| e.is_finite() && *e > 0.0));
    assert!(
        !r.notes
            .iter()
            .any(|n| n.contains("conditions that read it")),
        "{:?}",
        r.notes
    );
}

#[test]
fn old_regime_json_and_builders_are_unchanged() {
    // RegimeSpec JSON from before filters and three states.
    let spec: RegimeSpec = serde_json::from_str(
        r#"{"name":"r","regime":"SPY","sma":200,"vix_max":30,"risk_on":[{"strategy":"buy_hold","symbols":["QQQ"],"params":{},"weight":1}],"risk_off":[]}"#,
    )
    .unwrap();
    assert!(spec.filters.is_empty() && spec.three_state.is_none());
    let on = [SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)];
    assert_eq!(
        spec.blend().unwrap().nodes,
        regime_nodes_with(200, 30.0, &on, &[], None, None)
    );
    assert_eq!(
        regime_nodes_full(100, 25.0, &[], &on, &[], None, None),
        regime_nodes_with(100, 25.0, &on, &[], None, None)
    );
    // New fields round trip, with snake_case names.
    let three = RegimeSpec {
        filters: vec![RegimeFilter::Credit, RegimeFilter::VixTerm],
        three_state: Some(ThreeState::default()),
        ..spec.clone()
    };
    let json = serde_json::to_string(&three).unwrap();
    assert!(
        json.contains(r#""filters":["credit","vix_term"]"#) && json.contains(r#""bull_at":4"#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<RegimeSpec>(&json).unwrap(), three);
    let o: Operand = serde_json::from_str(r#"{"src":"vol_pct","period":20}"#).unwrap();
    assert_eq!(o.src, Src::VolPct);

    // Two-state filters nest inside the trend and VIX filters, each with its own risk-off,
    // and a guard falling back to `off` lands on the outermost one.
    let g = crate::Guard {
        fallback: "off".into(),
        ..Default::default()
    };
    let nodes = regime_nodes_full(
        0,
        0.0,
        &[RegimeFilter::Credit, RegimeFilter::Breadth],
        &on,
        &[],
        None,
        Some(g),
    );
    let mut b = Blend {
        id: "f".into(),
        name: "Filters".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    };
    b.validate().unwrap();
    let text = crate::render(&b);
    assert!(
        text.contains("1. IF credit HYG/IEF vs its 50-day average % > 0.00"),
        "{text}"
    );
    assert!(text.contains("IF breadth RSP/SPY"), "{text}");
    assert!(text.contains("hold ALLOCATE `off-credit`"), "{text}");
}

#[test]
fn search_tries_market_signal_rules_and_its_picks_backtest_alike() {
    let base = SearchSpec::default();
    assert_eq!(
        base.filter_sets,
        vec![Vec::<RegimeFilter>::new()],
        "default unchanged"
    );
    assert!(!base.three_state);
    let n = 500;
    let wave = |p: f64, ph: f64| {
        move |k: usize| 1.0 + 0.006 * ((k as f64 / p) * std::f64::consts::TAU + ph).sin()
    };
    let mut d: HashMap<String, Vec<Bar>> = HashMap::new();
    d.insert("SPY".into(), bars(&path(n, wave(160.0, 0.0))));
    d.insert("RSP".into(), bars(&path(n, wave(120.0, 1.0))));
    d.insert("HYG".into(), bars(&path(n, wave(140.0, 2.0))));
    d.insert("IEF".into(), bars(&path(n, |_| 1.0001)));
    d.insert("^VIX".into(), bars(&path(n, wave(80.0, 0.5))));
    d.insert("^VIX3M".into(), bars(&path(n, |_| 1.0)));
    d.insert("QQQ".into(), bars(&path(n, wave(100.0, 0.3))));
    d.insert("TLT".into(), bars(&path(n, |_| 1.0002)));
    let plain = SearchSpec {
        candidates: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
        defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        smas: vec![50],
        vix_max: vec![0.0],
        max_sleeves: 1,
        top: 50,
        max_drawdown: 1.0,
        ..Default::default()
    };
    let (_, opt) = search::data_symbols(&plain);
    assert!(!opt.iter().any(|s| s == "HYG"), "{opt:?}");
    let p = search::run(&plain, &d).unwrap();
    let spec = SearchSpec {
        filter_sets: vec![vec![], vec![RegimeFilter::Credit]],
        three_state: true,
        bull_at: 3,
        ..plain
    };
    let (_, opt) = search::data_symbols(&spec);
    for s in ["HYG", "IEF", "RSP", "^VIX3M"] {
        assert!(opt.iter().any(|o| o == s), "{s} in {opt:?}");
    }
    let r = search::run(&spec, &d).unwrap();
    // One set x (cash, TLT): plain 2; +credit 2; 3-state 2.
    assert_eq!((p.tried, r.tried), (2, 6));
    assert!(
        r.notes.iter().any(|n| n.contains("Three-state rules")),
        "{:?}",
        r.notes
    );
    for tag in [" +credit", "(3-state)"] {
        let c = r
            .candidates
            .iter()
            .find(|c| c.blend.name.contains(tag))
            .unwrap_or_else(|| panic!("a {tag} candidate"));
        let mut b = c.blend.clone();
        b.id = "pick".into();
        b.validate().unwrap();
        let bt = crate::backtest(&b, &spec.request, &d).unwrap();
        assert!(
            (bt.metrics.total_return - c.full.total_return).abs() < 1e-9,
            "{tag}: {} vs {}",
            bt.metrics.total_return,
            c.full.total_return
        );
    }
    // Walk-forward runs the same rules.
    let wf = search::walk_forward(
        &spec,
        &search::WfSpec {
            train_days: 200,
            test_days: 100,
            top_k: 1,
            ..Default::default()
        },
        &d,
    )
    .unwrap();
    assert_eq!(wf.tried, 6);
    assert!(!wf.windows.is_empty());
}
