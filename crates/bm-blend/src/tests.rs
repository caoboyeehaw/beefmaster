use super::*;
use crate::graph::NodeKind as K;
use crate::tree::legacy;
use bm_backtest::indicators as ind;

const DAY: i64 = 86_400;
/// 2020-01-06, a Monday.
const T0: i64 = 1_578_268_800;

/// Weekday timestamps from T0.
fn days(n: usize) -> Vec<i64> {
    let mut out = Vec::with_capacity(n);
    let mut t = T0;
    while out.len() < n {
        let wd = (t.div_euclid(DAY) + 3).rem_euclid(7);
        if wd < 5 {
            out.push(t + 14 * 3600);
        }
        t += DAY;
    }
    out
}

fn bars(c: &[f64]) -> Vec<Bar> {
    days(c.len())
        .into_iter()
        .zip(c)
        .enumerate()
        .map(|(k, (t, &p))| Bar {
            t,
            open: p * 0.998,
            high: p * (1.004 + 0.002 * ((k % 5) as f64)),
            low: p * (0.995 - 0.001 * ((k % 3) as f64)),
            close: p,
            adj_close: p,
            volume: 1e6 + 3e5 * ((k * 7 % 11) as f64),
        })
        .collect()
}

fn ramp(from: f64, to: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|k| from + (to - from) * k as f64 / (n - 1) as f64)
        .collect()
}

/// A wavy path with trends, dips and spikes: exercises every branch.
fn wavy(n: usize, seed: u64) -> Vec<f64> {
    let mut s = seed;
    let mut p = 100.0;
    (0..n)
        .map(|k| {
            s = s
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let noise = ((s >> 33) as f64 / (1u64 << 31) as f64 - 0.5) * 0.04;
            let drift = 0.004 * ((k as f64) / 90.0).sin();
            p *= 1.0 + drift + noise;
            p
        })
        .collect()
}

fn graph(nodes: Vec<BlendNode>, wires: &[(&str, &str)]) -> BlendGraph {
    BlendGraph {
        nodes,
        wires: wires
            .iter()
            .map(|(f, t)| {
                let (f, o) = f.split_once('.').unwrap();
                let (t, i) = t.split_once('.').unwrap();
                BlendWire {
                    from: f.into(),
                    out: o.into(),
                    to: t.into(),
                    inp: i.into(),
                }
            })
            .collect(),
        frames: vec![],
    }
}

fn node(id: &str, kind: NodeKind) -> BlendNode {
    BlendNode::new(id, kind, 0.0, 0.0)
}

fn no_vix<'a>(b: &'a [Bar]) -> Inputs<'a> {
    Inputs { bars: b, vix: &[] }
}

/// Run a graph over closes; the engine after the last bar.
fn run(g: &BlendGraph, c: &[f64]) -> (Prog, Engine) {
    let prog = Prog::compile(g).unwrap_or_else(|e| panic!("{e}"));
    let mut e = Engine::new(&prog, "SPY", 1);
    for b in feed(&no_vix(&bars(c))) {
        e.step(&prog, &b);
    }
    (prog, e)
}

fn value(e: &Engine, prog: &Prog, port: &str) -> PortValue {
    e.trace(prog, true).values[port].clone()
}

fn num_at(v: &PortValue) -> f64 {
    match v {
        PortValue::Num(x) => x.unwrap_or(f64::NAN),
        PortValue::Bool(b) => f64::from(u8::from(*b)),
        _ => f64::NAN,
    }
}

/// Output wired from a Hold so a probe graph is valid.
fn with_output(mut nodes: Vec<BlendNode>, wires: &[(&str, &str)]) -> BlendGraph {
    nodes.push(node("hold", K::Hold));
    nodes.push(node("out", K::Output));
    let mut w = wires.to_vec();
    w.push(("hold.signal", "out.signal"));
    graph(nodes, &w)
}

fn template(id: &str) -> Blend {
    templates().into_iter().find(|b| b.id == id).unwrap()
}

#[test]
fn every_template_is_a_sound_graph() {
    let ts = templates();
    assert_eq!(ts.len(), 6);
    for mut b in ts {
        b.validate().unwrap_or_else(|e| panic!("{}: {e}", b.id));
        let r = render(&b);
        assert!(r.contains(&format!("BLEND \"{}\"", b.name)), "{r}");
        assert!(r.contains("OUTPUT"), "{r}");
    }
}

#[test]
fn order_is_topological_whatever_the_node_order() {
    // Nodes listed backwards: output first, source last.
    let g = graph(
        vec![
            node("out", K::Output),
            node("buy", K::Buy),
            node("gt", K::Gt),
            node("sma", K::Sma).with("period", 3.0),
            node("price", K::Price),
        ],
        &[
            ("buy.signal", "out.signal"),
            ("gt.out", "buy.when"),
            ("price.close", "gt.a"),
            ("sma.out", "gt.b"),
            ("price.close", "sma.in"),
        ],
    );
    let order = g.order().unwrap();
    let pos = |id: &str| order.iter().position(|&k| g.nodes[k].id == id).unwrap();
    assert!(pos("price") < pos("sma") && pos("sma") < pos("gt"));
    assert!(pos("gt") < pos("buy") && pos("buy") < pos("out"));
    // Rising prices sit above their 3-bar average: buy.
    let (prog, e) = run(&g, &ramp(10.0, 20.0, 10));
    let t = e.trace(&prog, false);
    assert_eq!((t.act, t.action.as_deref()), (Some(Act::Buy), Some("buy")));
    assert_eq!(t.target, Some(1.0));
    assert!(
        t.facts[0].starts_with("Price close = 20 > SMA(3) = 18.89: yes"),
        "{:?}",
        t.facts
    );
}

#[test]
fn cycles_are_rejected_unless_they_go_through_a_delay() {
    let looped = with_output(
        vec![node("a", K::Add), node("b", K::Add)],
        &[("a.out", "b.a"), ("b.out", "a.a")],
    );
    let issues = looped.issues();
    assert_eq!(
        issues.iter().filter(|i| i.msg.contains("loop")).count(),
        2,
        "{issues:?}"
    );
    assert!(Prog::compile(&looped).is_err());

    // The same loop through a Delay is fine: the delay reads the previous bar.
    let counter = with_output(
        vec![node("d", K::Delay), node("a", K::Add).with("value", 1.0)],
        &[("d.out", "a.a"), ("a.out", "d.in")],
    );
    assert_eq!(counter.issues(), vec![]);
    let (prog, e) = run(&counter, &[1.0; 6]);
    // Bar 0 reads an empty delay (no value), and missing data stays missing.
    assert!(num_at(&value(&e, &prog, "a.out")).is_nan());

    // The delay's type follows its input: a bool delay outputs bools.
    let bool_delay = with_output(
        vec![
            node("p", K::Pulse).with("bars", 2.0),
            node("d", K::Delay),
            node("n", K::Not),
        ],
        &[("p.out", "d.in"), ("d.out", "n.in")],
    );
    assert_eq!(bool_delay.out_type("d", "out"), PortType::Bool);
    assert_eq!(bool_delay.issues(), vec![]);
    let (prog, e) = run(&bool_delay, &[1.0; 5]);
    // Pulse at bars 0, 2, 4; delayed one bar: bar 4 reads bar 3 (false), NOT -> true.
    assert_eq!(value(&e, &prog, "d.out"), PortValue::Bool(false));
    assert_eq!(value(&e, &prog, "n.out"), PortValue::Bool(true));
    // A bool loop through a delay: toggles every bar.
    let toggle = with_output(
        vec![node("d", K::Delay), node("n", K::Not)],
        &[("d.out", "n.in"), ("n.out", "d.in")],
    );
    assert_eq!(toggle.issues(), vec![]);
    let prog = Prog::compile(&toggle).unwrap();
    let mut e = Engine::new(&prog, "SPY", 1);
    let mut seen = Vec::new();
    for b in feed(&no_vix(&bars(&[1.0; 5]))) {
        e.step(&prog, &b);
        seen.push(value(&e, &prog, "n.out") == PortValue::Bool(true));
    }
    assert_eq!(seen, [true, false, true, false, true]);
}

#[test]
fn types_inputs_outputs_and_limits_are_checked() {
    // A bool into a series input, a missing required input, a second Output.
    let g = with_output(
        vec![
            node("p", K::Pulse),
            node("sma", K::Sma),
            node("gt", K::Gt),
            node("out2", K::Output),
        ],
        &[("p.out", "sma.in"), ("hold.signal", "out2.signal")],
    );
    let msgs: Vec<String> = g.issues().into_iter().map(|i| i.msg).collect();
    assert!(
        msgs.iter()
            .any(|m| m.contains("takes a number series, not true/false")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("wire the `a` input")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("exactly one Output")),
        "{msgs:?}"
    );
    let typed = g
        .issues()
        .into_iter()
        .find(|i| i.msg.contains("takes"))
        .unwrap();
    assert_eq!((typed.node.as_deref(), typed.wire), (Some("sma"), Some(0)));

    // Two wires into one input; unknown ports; bad params.
    let mut g = with_output(
        vec![
            node("price", K::Price),
            node("sma", K::Sma).with("period", 0.0),
        ],
        &[
            ("price.close", "sma.in"),
            ("price.open", "sma.in"),
            ("price.nope", "sma.in"),
        ],
    );
    let msgs: Vec<String> = g.issues().into_iter().map(|i| i.msg).collect();
    assert!(
        msgs.iter().any(|m| m.contains("more than one wire")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m.contains("no output `nope`")),
        "{msgs:?}"
    );
    assert!(
        msgs.iter()
            .any(|m| m.contains("Bars must be a number from 1 to 400")),
        "{msgs:?}"
    );
    g.nodes[1] = node("sma", K::Sma).with("period", 401.0);
    assert!(g.issues().iter().any(|i| i.msg.contains("1 to 400")));
    g.nodes[1] = node("sma", K::Sma).with("rate", "hourly");
    assert!(g
        .issues()
        .iter()
        .any(|i| i.msg.contains("no parameter `rate`")));

    // Size limits.
    let many: Vec<BlendNode> = (0..MAX_NODES)
        .map(|k| node(&format!("c{k}"), K::Constant))
        .collect();
    let g = with_output(many, &[]);
    assert!(g
        .issues()
        .iter()
        .any(|i| i.msg.contains("at most 300 nodes")));
    let mut g = with_output(vec![node("c", K::Constant), node("n", K::Neg)], &[]);
    g.wires = (0..=MAX_WIRES)
        .map(|_| BlendWire {
            from: "c".into(),
            out: "value".into(),
            to: "n".into(),
            inp: "a".into(),
        })
        .collect();
    assert!(g
        .issues()
        .iter()
        .any(|i| i.msg.contains("at most 600 wires")));

    // Blend-level validation reports the graph's first problem.
    let mut b = template("trend-guard");
    b.graph.wires.clear();
    assert!(b.validate().unwrap_err().contains("wire the"));
    let mut b = template("trend-guard");
    b.symbols = vec![" spy ".into(), "SPY".into(), "qqq".into()];
    b.validate().unwrap();
    assert_eq!(b.symbols, vec!["SPY", "QQQ"]);
    b.symbols = vec!["SP Y".into()];
    assert!(b.validate().unwrap_err().contains("not a symbol"));
    b.symbols = vec!["SPY".into()];
    b.name = " ".into();
    assert!(b.validate().unwrap_err().contains("name"));
}

#[test]
fn a_rated_source_updates_on_its_rate_and_holds_between() {
    let g = with_output(
        vec![
            node("d", K::Price),
            node("w", K::Price).with("rate", "weekly"),
            node("m", K::Price).with("rate", "monthly"),
            node("e", K::Price)
                .with("rate", "every_n")
                .with("every", 3.0),
        ],
        &[],
    );
    let c: Vec<f64> = (1..=30).map(f64::from).collect();
    let prog = Prog::compile(&g).unwrap();
    let mut e = Engine::new(&prog, "SPY", 1);
    let mut seen = Vec::new();
    for b in feed(&no_vix(&bars(&c))) {
        e.step(&prog, &b);
        let v = e.trace(&prog, true).values;
        let get = |k: &str| num_at(&v[&format!("{k}.close")]);
        seen.push((get("d"), get("w"), get("m"), get("e")));
    }
    // Weekdays from Monday 2020-01-06: each week's value is its Monday close.
    let weekly: Vec<f64> = seen.iter().map(|s| s.1).collect();
    assert_eq!(
        &weekly[..11],
        &[1., 1., 1., 1., 1., 6., 6., 6., 6., 6., 11.]
    );
    // Monthly: January holds the first bar; February starts at bar 20 (Feb 3).
    let monthly: Vec<f64> = seen.iter().map(|s| s.2).collect();
    assert!(monthly[..20].iter().all(|v| *v == 1.0), "{monthly:?}");
    assert_eq!(monthly[20], 21.0);
    // Every 3 bars.
    let every: Vec<f64> = seen.iter().map(|s| s.3).collect();
    assert_eq!(&every[..7], &[1., 1., 1., 4., 4., 4., 7.]);
    assert!(seen.iter().enumerate().all(|(k, s)| s.0 == (k + 1) as f64));
}

/// Run a logic node over input patterns: `a` feeds `in` / `set`, `b` feeds `reset`.
fn logic(kind: K, params: &[(&str, NodeParam)], a: &[bool], b: &[bool]) -> Vec<bool> {
    // Encode the patterns as closes: 10 + a + 2b.
    let c: Vec<f64> = a
        .iter()
        .zip(b)
        .map(|(x, y)| 10.0 + f64::from(u8::from(*x)) + 2.0 * f64::from(u8::from(*y)))
        .collect();
    let mut x = node("x", kind);
    for (k, v) in params {
        x.params.insert((*k).into(), v.clone());
    }
    let nodes = vec![
        node("price", K::Price),
        // a: close - 10 is 1 or 3.
        node("bits", K::Sub).with("value", 10.0),
        node("a1", K::Between).with("lo", 1.0).with("hi", 1.0),
        node("a3", K::Ge).with("value", 3.0),
        node("a", K::Or),
        node("b", K::Ge).with("value", 2.0),
        x,
    ];
    let mut w = vec![
        ("price.close", "bits.a"),
        ("bits.out", "a1.x"),
        ("bits.out", "a3.a"),
        ("a1.out", "a.in1"),
        ("a3.out", "a.in2"),
        ("bits.out", "b.a"),
    ];
    if kind == K::Latch {
        w.push(("a.out", "x.set"));
        w.push(("b.out", "x.reset"));
    } else {
        w.push(("a.out", "x.in"));
    }
    let g = with_output(nodes, &w);
    let prog = Prog::compile(&g).unwrap_or_else(|e| panic!("{e}"));
    let mut e = Engine::new(&prog, "SPY", 1);
    feed(&no_vix(&bars(&c)))
        .iter()
        .map(|bar| {
            e.step(&prog, bar);
            value(&e, &prog, "x.out") == PortValue::Bool(true)
        })
        .collect()
}

#[test]
fn latch_cooldown_hold_and_edge_semantics() {
    let (f, t) = (false, true);
    let set = [f, t, f, f, t, f, t, f];
    let reset = [f, f, f, t, f, f, t, f];
    // Set turns it on, it keeps its state, reset turns it off; reset wins ties by default.
    assert_eq!(logic(K::Latch, &[], &set, &reset), [f, t, t, f, t, t, f, f]);
    let set_wins = [("wins", NodeParam::Text("set".into()))];
    assert_eq!(
        logic(K::Latch, &set_wins, &set, &reset),
        [f, t, t, f, t, t, t, t]
    );
    let ins = [f, t, t, t, f, t, t, t, t, f, t];
    let none = [f; 11];
    let bars2 = [("bars", NodeParam::Num(2.0))];
    // Cooldown 2: fires, then ignores the next 2 bars.
    assert_eq!(
        logic(K::Cooldown, &bars2, &ins, &none),
        [f, t, f, f, f, t, f, f, t, f, f]
    );
    // Hold for 2: true for 2 bars from each true input.
    assert_eq!(
        logic(K::HoldFor, &bars2, &[f, t, f, f, t, f, f], &[f; 7]),
        [f, t, t, f, t, t, f]
    );
    assert_eq!(
        logic(K::Edge, &[], &ins, &none),
        [f, t, f, f, f, t, f, f, f, f, t]
    );
    let falling = [("mode", NodeParam::Text("falling".into()))];
    assert_eq!(
        logic(K::Edge, &falling, &ins, &none),
        [f, f, f, f, t, f, f, f, f, t, f]
    );
    assert_eq!(logic(K::Not, &[], &[t, f], &[f, f]), [f, t]);
}

#[test]
fn counting_nodes() {
    let g = with_output(
        vec![
            node("p", K::Pulse).with("bars", 3.0),
            node("bs", K::BarsSince),
            node("ct", K::CountTrue).with("period", 6.0),
        ],
        &[("p.out", "bs.in"), ("p.out", "ct.in")],
    );
    let (prog, e) = run(&g, &[1.0; 8]);
    // Bar 7: pulses at 0, 3, 6.
    assert_eq!(value(&e, &prog, "bs.out"), PortValue::Num(Some(1.0)));
    assert_eq!(value(&e, &prog, "ct.out"), PortValue::Num(Some(2.0)));
}

#[test]
fn stepwise_indicators_match_the_backtester_functions() {
    let c = wavy(300, 7);
    let b = bars(&c);
    let g = with_output(
        vec![
            node("rsi", K::Rsi),
            node("ema", K::Ema).with("period", 30.0),
            node("atr", K::Atr),
            node("sma", K::Sma).with("period", 50.0),
            node("bb", K::Bollinger),
            node("macd", K::Macd),
        ],
        &[],
    );
    let (prog, e) = run(&g, &c);
    let h: Vec<f64> = b.iter().map(|x| x.high).collect();
    let l: Vec<f64> = b.iter().map(|x| x.low).collect();
    let v = e.trace(&prog, true).values;
    assert_eq!(num_at(&v["rsi.out"]), ind::rsi(&c, 14).unwrap());
    assert_eq!(
        num_at(&v["ema.out"]),
        *ind::ema_series(&c, 30).last().unwrap()
    );
    assert_eq!(num_at(&v["atr.atr"]), ind::atr(&h, &l, &c, 14).unwrap());
    assert_eq!(num_at(&v["sma.out"]), ind::sma(&c, 50).unwrap());
    assert_eq!(num_at(&v["bb.mid"]), ind::sma(&c, 20).unwrap());
    let ema = |n| *ind::ema_series(&c, n).last().unwrap();
    assert!((num_at(&v["macd.macd"]) - (ema(12) - ema(26))).abs() < 1e-9);
}

/// One node of every kind, every required input wired.
fn kitchen_sink() -> BlendGraph {
    let mut nodes = vec![
        node("price", K::Price),
        node("cond", K::Gt).with("value", 100.0),
        node("kbuy", K::Buy).with("weight", 0.5),
        node("kp", K::Prompt),
    ];
    let mut wires: Vec<(String, String)> = vec![
        ("price.close".into(), "cond.a".into()),
        ("cond.out".into(), "kbuy.when".into()),
        ("cond.out".into(), "kp.gate".into()),
        ("kp.text".into(), "kbuy.note".into()),
    ];
    let mut sigs = vec!["kbuy".to_string()];
    for (k, kind) in NodeKind::ALL.iter().enumerate() {
        if *kind == K::Output {
            continue;
        }
        let id = format!("k{k}");
        let mut n = node(&id, *kind);
        match kind {
            K::Prompt => n = n.with("n", 2.0),
            K::Sizing => n = n.with("period", 5.0),
            K::Price | K::Position => n = n.with("rate", "weekly"),
            K::Vix => n = n.with("rate", "every_n").with("every", 4.0),
            _ => {}
        }
        for p in n.inputs() {
            let src = match p.ty {
                PortType::Series | PortType::Any => "price.close",
                PortType::Bool => "cond.out",
                PortType::Signal => "kbuy.signal",
                PortType::Text => "kp.text",
            };
            if p.required || p.name.starts_with('v') {
                wires.push((src.into(), format!("{id}.{}", p.name)));
            }
        }
        if n.outputs()
            .first()
            .is_some_and(|o| o.ty == PortType::Signal)
        {
            sigs.push(id.clone());
        }
        nodes.push(n);
    }
    nodes.push(node("first", K::Priority).with("n", sigs.len() as f64));
    for (k, s) in sigs.iter().enumerate() {
        wires.push((format!("{s}.signal"), format!("first.in{}", k + 1)));
    }
    nodes.push(node("out", K::Output));
    wires.push(("first.signal".into(), "out.signal".into()));
    let w: Vec<(&str, &str)> = wires
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    graph(nodes, &w)
}

#[test]
fn no_node_reads_a_later_bar() {
    let g = kitchen_sink();
    assert_eq!(g.issues(), vec![], "kitchen sink must be sound");
    let mut graphs = vec![g];
    graphs.extend(templates().into_iter().map(|b| b.graph));
    let c = wavy(260, 11);
    let b = bars(&c);
    let vix = bars(&wavy(260, 5).iter().map(|v| v / 4.0).collect::<Vec<_>>());
    let all = feed(&Inputs {
        bars: &b,
        vix: &vix,
    });
    for g in &graphs {
        let prog = Prog::compile(g).unwrap();
        let mut full = Engine::new(&prog, "SPY", 2);
        let mut snaps = Vec::new();
        for (t, x) in all.iter().enumerate() {
            full.step(&prog, x);
            snaps.push(full.snapshot(t));
        }
        // Bar t's values must be the same when the bars after it do not exist, and the
        // full run must not rewrite them later.
        for t in [0, 1, 2, 13, 27, 60, 121, 200, 259] {
            let mut part = Engine::new(&prog, "SPY", 2);
            for x in &all[..=t] {
                part.step(&prog, x);
            }
            assert_eq!(part.snapshot(t), snaps[t], "bar {t}");
            assert_eq!(full.snapshot(t), snaps[t], "bar {t} rewritten later");
        }
    }
}

#[test]
fn migrated_trees_decide_exactly_like_the_tree_walk() {
    for (id, tree) in templates::legacy_trees() {
        let g = tree::to_graph(&tree);
        assert_eq!(g.issues(), vec![], "{id}");
        let prog = Prog::compile(&g).unwrap();
        for seed in [1, 2, 3, 9] {
            let mut c = wavy(420, seed);
            let end = c[c.len() - 1];
            c.extend(ramp(end, end * 1.6, 60));
            let end = c[c.len() - 1];
            c.extend(ramp(end, end * 0.7, 40));
            let b = bars(&c);
            // A VIX that swings across 25.
            let vb = bars(
                &(0..c.len())
                    .map(|k| 22.0 + 9.0 * ((k as f64 + seed as f64 * 7.0) / 17.0).sin())
                    .collect::<Vec<_>>(),
            );
            let h: Vec<f64> = b.iter().map(|x| x.high).collect();
            let l: Vec<f64> = b.iter().map(|x| x.low).collect();
            let v: Vec<f64> = vb.iter().map(|x| x.close).collect();
            let mut e = Engine::new(&prog, "SPY", 3);
            let mut hits = std::collections::HashSet::new();
            for (t, x) in feed(&Inputs { bars: &b, vix: &vb }).iter().enumerate() {
                e.step(&prog, x);
                let want = legacy::walk(
                    &tree,
                    &legacy::Inputs {
                        high: &h[..=t],
                        low: &l[..=t],
                        close: &c[..=t],
                        vix: &v[..=t],
                    },
                );
                let (act, target, src) = e.target(&prog);
                let got_id = (src != u32::MAX).then(|| g.nodes[src as usize].id.clone());
                let want_target = match &want {
                    Some((_, Act::Buy, w)) => Some(w.clamp(0.0, 1.0) / 3.0),
                    Some((_, Act::Sell, _)) => Some(0.0),
                    _ => None,
                };
                assert_eq!(
                    got_id,
                    want.as_ref().map(|w| w.0.clone()),
                    "{id} seed {seed} bar {t}"
                );
                assert_eq!(act, want.as_ref().map(|w| w.1), "{id} bar {t}");
                assert_eq!(target, want_target, "{id} bar {t}");
                hits.insert(got_id);
            }
            assert!(hits.len() >= 2, "{id}: several actions taken: {hits:?}");
        }
    }
}

/// The original backtest adapter, walking the tree.
struct LegacyStrategy(Vec<tree::TreeNode>);

impl bm_backtest::Strategy for LegacyStrategy {
    fn info(&self) -> StrategyInfo {
        StrategyInfo {
            id: "legacy".into(),
            name: "legacy".into(),
            category: StrategyCategory::Equity,
            citation: String::new(),
            description: String::new(),
            params: vec![],
            required_symbols: vec![],
            optional_symbols: vec![],
            min_symbols: 1,
            max_symbols: 20,
            synthetic_options: false,
        }
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let n = ctx.symbols().len();
        for k in 0..n {
            let sym = ctx.sym(k);
            let b = ctx.bars(sym);
            let x = legacy::Inputs {
                high: b.high,
                low: b.low,
                close: b.close,
                vix: &[],
            };
            match legacy::walk(&self.0, &x) {
                Some((_, Act::Buy, w)) => ctx.set_weight(sym, w.clamp(0.0, 1.0) / n as f64),
                Some((_, Act::Sell, _)) => ctx.set_weight(sym, 0.0),
                _ => {}
            }
        }
    }
}

#[test]
fn migrated_trees_backtest_exactly_like_the_tree() {
    let mut c = wavy(500, 3);
    c.extend(ramp(c[499], c[499] * 1.5, 150));
    c.extend(ramp(c[649], c[649] * 0.6, 150));
    let data: HashMap<String, Vec<Bar>> = ["QQQ", "AAPL", "MSFT"]
        .iter()
        .enumerate()
        .map(|(k, s)| {
            let path: Vec<f64> = c
                .iter()
                .zip(wavy(c.len(), k as u64 + 20))
                .map(|(a, b)| a * b / 100.0)
                .collect();
            (s.to_string(), bars(&path))
        })
        .chain([("SPY".to_string(), bars(&c))])
        .collect();
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        start: Some(days(800)[300]),
        ..Default::default()
    };
    for (id, tree) in templates::legacy_trees() {
        if id == "calm-markets" {
            continue; // the VIX is aligned by day now (the old adapter dropped history)
        }
        let b = template(id);
        let new = backtest(&b, &req, &data).unwrap();
        let mut legacy = LegacyStrategy(tree);
        let old = bm_backtest::run_strategy(&req, &mut legacy, &b.symbols, &data).unwrap();
        assert!(!new.trades.is_empty(), "{id} traded");
        assert_eq!(new.equity, old.equity, "{id}");
        assert_eq!(new.trades.len(), old.trades.len(), "{id}");
    }
}

#[test]
fn old_tree_json_loads_as_a_graph_and_new_json_round_trips() {
    let old = r#"{"id":"x","name":"Old","description":"","symbols":["SPY"],"updated":5,
      "nodes":[{"kind":"if","id":"n1","cond":{"left":{"src":"sma","period":50,"value":0},
      "op":"gt","right":{"src":"value","period":1,"value":3}},"then":[{"kind":"action",
      "id":"a","act":"buy","weight":0.5,"note":"up"}],"otherwise":[]}]}"#;
    let b: Blend = serde_json::from_str(old).unwrap();
    assert_eq!(b.updated, 5);
    assert_eq!(b.graph.issues(), vec![]);
    assert!(b
        .graph
        .node("n1")
        .is_some_and(|n| n.kind == K::Gt && n.num("value") == 3.0));
    assert!(b
        .graph
        .node("a")
        .is_some_and(|n| n.kind == K::Buy && n.num("weight") == 0.5));
    let v = serde_json::to_value(&b).unwrap();
    assert!(v.get("nodes").is_none(), "saved without the tree");
    assert!(v["graph"]["nodes"].as_array().unwrap().len() >= 4);
    let back: Blend = serde_json::from_value(v).unwrap();
    assert_eq!(back, b);
    let all = serde_json::to_string(&templates()).unwrap();
    let again: Vec<Blend> = serde_json::from_str(&all).unwrap();
    for (a, b) in again.iter().zip(templates()) {
        assert_eq!(a.graph.nodes, b.graph.nodes, "{}", b.id);
        assert_eq!(a.graph.wires, b.graph.wires, "{}", b.id);
        assert_eq!(a.graph.frames, b.graph.frames, "{}", b.id);
    }
}

#[test]
fn trace_explains_the_decision_and_open_prompts() {
    let b = template("trend-guard");
    let prog = Prog::compile(&b.graph).unwrap();
    // Straight-line rise: trend up and RSI 100: the prompt is open; the hold wins.
    let hot = bars(&ramp(100.0, 200.0, 260));
    let t = evaluate(&prog, "SPY", 1, &no_vix(&hot), true);
    assert_eq!((t.act, t.action.as_deref()), (Some(Act::Hold), Some("n4")));
    assert_eq!(t.target, None, "hold keeps the current weight");
    assert_eq!(t.prompts.len(), 1);
    assert!(t.prompts[0].contains("RSI is stretched") && t.prompts[0].contains("assumed YES"));
    assert!(
        t.facts
            .iter()
            .any(|f| f.contains("SMA(50) = ") && f.ends_with(": yes")),
        "{:?}",
        t.facts
    );
    assert!(t.path.contains(&"n3".to_string()));
    assert_eq!(t.values["n1.out"], PortValue::Bool(true));
    assert_eq!(t.sparks["n1.out"].len(), engine::SPARK);
    let brief = today(&[t]);
    assert!(brief.contains("- SPY: HOLD (from node n4)"), "{brief}");
    assert!(brief.contains("PROMPT ACTIVE"), "{brief}");
    let r = render(&b);
    assert!(r.contains("PROMPT \"The trend is up"), "{r}");
    assert!(r.contains("assumed answer YES"), "{r}");
    assert!(r.contains("SELL [note: downtrend] <- when: #"), "{r}");

    // Short history: averages not ready, so the "no" branch sells.
    let short = bars(&ramp(100.0, 110.0, 30));
    let t = evaluate(&prog, "SPY", 1, &no_vix(&short), false);
    assert_eq!(t.act, Some(Act::Sell));
    assert!(t.values.is_empty(), "no detail asked");
}

#[test]
fn position_feedback_and_vol_sizing() {
    let b = template("rsi-swing");
    let prog = Prog::compile(&b.graph).unwrap();
    let c = wavy(400, 4);
    let mut e = Engine::new(&prog, "SPY", 2);
    let mut held_max = 0.0f64;
    for bar in feed(&no_vix(&bars(&c))) {
        e.step(&prog, &bar);
        held_max = held_max.max(num_at(&value(&e, &prog, "pos.bars_held")));
    }
    // The stale exit sells on the bar it reads 10 bars held, so it never reads more.
    assert!((1.0..=10.0).contains(&held_max), "{held_max}");

    let g = with_output(
        vec![
            node("buy", K::Buy),
            node("size", K::Sizing)
                .with("target", 10.0)
                .with("period", 20.0),
        ],
        &[("buy.signal", "size.signal")],
    );
    // Alternating ±2% days: ~32% annualized vol, so a 10% target scales a full buy to ~0.31.
    let c: Vec<f64> = (0..60)
        .map(|k| if k % 2 == 0 { 100.0 } else { 102.0 })
        .collect();
    let (prog, e) = run(&g, &c);
    match value(&e, &prog, "size.signal") {
        PortValue::Signal { act, weight, from } => {
            assert_eq!((act, from.as_deref()), (Some(Act::Buy), Some("buy")));
            assert!((0.25..0.4).contains(&weight), "{weight}");
        }
        v => panic!("{v:?}"),
    }
}

#[test]
fn backtest_notes_prompt_bars() {
    let mut c = ramp(100.0, 200.0, 300);
    c.extend(ramp(200.0, 80.0, 300));
    let data = HashMap::from([("SPY".to_string(), bars(&c))]);
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let r = backtest(&template("trend-guard"), &req, &data).unwrap();
    assert_eq!(r.strategy, "blend:trend-guard");
    assert!(!r.trades.is_empty());
    assert!(r.equity.last().unwrap() > r.benchmark.last().unwrap());
    assert!(
        r.notes.iter().any(|n| n.contains("Prompt nodes were open")),
        "{:?}",
        r.notes
    );
}

#[test]
fn catalog_lists_every_kind_once() {
    let c = catalog();
    assert_eq!(c.len(), NodeKind::ALL.len());
    assert!(c.len() >= 59, "{}", c.len());
    let groups: std::collections::BTreeSet<&str> = c.iter().map(|s| s.group.as_str()).collect();
    assert_eq!(groups.len(), 7, "{groups:?}");
    assert_eq!(c.iter().filter(|s| s.rated).count(), 3);
    assert!(K::Price.spec().params.iter().any(|p| p.name == "rate"));
}
