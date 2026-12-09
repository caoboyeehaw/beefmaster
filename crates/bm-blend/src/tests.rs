use super::*;

fn closes(x: &[f64]) -> Inputs<'_> {
    Inputs {
        high: x,
        low: x,
        close: x,
        vix: &[],
    }
}

fn ramp(from: f64, to: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|k| from + (to - from) * k as f64 / (n - 1) as f64)
        .collect()
}

fn trend() -> Blend {
    templates()
        .into_iter()
        .find(|b| b.id == "trend-guard")
        .unwrap()
}

#[test]
fn uptrend_buys_downtrend_sells_and_stretch_asks_the_agent() {
    let b = trend();
    // Steady rise with small pullbacks: SMA50 > SMA200, RSI below 75.
    let up: Vec<f64> = (0..260)
        .map(|k| 100.0 + k as f64 * 0.2 + if k % 3 == 0 { -0.9 } else { 0.0 })
        .collect();
    let t = evaluate(&b.nodes, &closes(&up), 1);
    assert_eq!(t.action.as_deref(), Some("n5"), "{t:?}");
    assert_eq!(t.target, Some(1.0));
    assert_eq!(t.path, vec!["n1", "n2", "n5"]);
    assert_eq!(t.facts.len(), 2);

    let down = ramp(200.0, 100.0, 260);
    let t = evaluate(&b.nodes, &closes(&down), 1);
    assert_eq!((t.act, t.target), (Some(Act::Sell), Some(0.0)));

    // Straight-line rise: RSI 100 > 75, so the prompt node is on the path.
    let hot = ramp(100.0, 200.0, 260);
    let t = evaluate(&b.nodes, &closes(&hot), 1);
    assert_eq!(t.act, Some(Act::Hold));
    assert_eq!(t.prompts.len(), 1);
    assert_eq!(t.target, None, "hold keeps the current weight");
}

#[test]
fn short_history_takes_the_no_branch_and_buys_split_across_symbols() {
    let b = trend();
    let t = evaluate(&b.nodes, &closes(&ramp(100.0, 110.0, 30)), 1);
    assert_eq!(t.act, Some(Act::Sell));
    assert!(t.facts[0].contains("not enough history"));

    let mut b = trend();
    b.nodes = vec![Node::Action {
        id: "a".into(),
        act: Act::Buy,
        weight: 0.9,
        note: String::new(),
    }];
    let t = evaluate(&b.nodes, &closes(&[1.0, 2.0]), 3);
    assert!((t.target.unwrap() - 0.3).abs() < 1e-12);
}

#[test]
fn branches_without_actions_fall_through_and_crosses_need_a_change() {
    let dip = templates()
        .into_iter()
        .find(|b| b.id == "dip-with-judgment")
        .unwrap();
    // Flat: no dip, no cross -> d6 hold, after falling through d1.
    let flat = vec![100.0; 40];
    let t = evaluate(&dip.nodes, &closes(&flat), 3);
    assert_eq!(t.path, vec!["d1", "d4", "d6"]);
    // Price crosses above its 20-day average on the last bar.
    let mut x = ramp(110.0, 90.0, 40);
    x.push(120.0);
    let t = evaluate(&dip.nodes, &closes(&x), 3);
    assert_eq!(t.action.as_deref(), Some("d5"), "{t:?}");
    // Already above the day before: not a cross.
    x.push(121.0);
    let t = evaluate(&dip.nodes, &closes(&x), 3);
    assert_eq!(t.action.as_deref(), Some("d6"));
    // A 5-day drop over 4% walks into the prompt and buys 0.6 / 3.
    let mut d = vec![100.0; 30];
    d.extend([99.0, 97.0, 96.0, 95.0, 94.0]);
    let t = evaluate(&dip.nodes, &closes(&d), 3);
    assert_eq!(t.action.as_deref(), Some("d3"));
    assert!((t.target.unwrap() - 0.2).abs() < 1e-12);
    assert!(t.prompts[0].contains("news"));
}

#[test]
fn vix_operand_reads_the_vix_series() {
    let b = templates()
        .into_iter()
        .find(|b| b.id == "calm-markets")
        .unwrap();
    assert!(b.uses_vix());
    let c = vec![100.0; 10];
    let calm = Inputs {
        high: &c,
        low: &c,
        close: &c,
        vix: &[14.0, 15.0],
    };
    assert_eq!(evaluate(&b.nodes, &calm, 1).act, Some(Act::Buy));
    let fear = Inputs {
        high: &c,
        low: &c,
        close: &c,
        vix: &[14.0, 31.0],
    };
    assert_eq!(evaluate(&b.nodes, &fear, 1).act, Some(Act::Sell));
}

#[test]
fn validation_rejects_bad_blends_and_normalizes_symbols() {
    let mut b = trend();
    b.symbols = vec![" spy ".into(), "SPY".into(), "qqq".into()];
    b.validate().unwrap();
    assert_eq!(b.symbols, vec!["SPY", "QQQ"]);

    let bad = |f: &dyn Fn(&mut Blend)| {
        let mut b = trend();
        f(&mut b);
        b.validate().unwrap_err()
    };
    assert!(bad(&|b| b.name = " ".into()).contains("name"));
    assert!(bad(&|b| b.symbols.clear()).contains("symbols"));
    assert!(bad(&|b| b.symbols = vec!["SP Y".into()]).contains("not a symbol"));
    assert!(bad(&|b| b.nodes.clear()).contains("at least one"));
    assert!(bad(&|b| {
        if let Node::If { otherwise, .. } = &mut b.nodes[0] {
            otherwise.push(Node::Action {
                id: "n1".into(),
                act: Act::Hold,
                weight: 0.0,
                note: String::new(),
            });
        }
    })
    .contains("repeated"));
    assert!(bad(&|b| {
        if let Node::If { otherwise, .. } = &mut b.nodes[0] {
            otherwise[0] = Node::Action {
                id: "x".into(),
                act: Act::Buy,
                weight: 1.5,
                note: String::new(),
            };
        }
    })
    .contains("weights"));
    assert!(bad(&|b| {
        if let Node::If { cond, .. } = &mut b.nodes[0] {
            cond.left.period = 0;
        }
    })
    .contains("lookbacks"));
    // Too deep.
    let mut deep = Node::Action {
        id: "leaf".into(),
        act: Act::Hold,
        weight: 0.0,
        note: String::new(),
    };
    for k in 0..12 {
        deep = Node::Prompt {
            id: format!("p{k}"),
            text: "x".into(),
            children: vec![deep],
        };
    }
    assert!(bad(&|b| b.nodes = vec![deep.clone()]).contains("deep"));
}

#[test]
fn json_round_trip_uses_kind_tags() {
    let b = trend();
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["nodes"][0]["kind"], "if");
    assert_eq!(v["nodes"][0]["cond"]["op"], "gt");
    assert_eq!(v["nodes"][0]["then"][0]["then"][0]["kind"], "prompt");
    let back: Blend = serde_json::from_value(v).unwrap();
    assert_eq!(back, b);
}

#[test]
fn render_numbers_branches_for_the_agent() {
    let r = render(&trend());
    assert!(r.contains("BLEND \"Trend guard\" on SPY"));
    assert!(r.contains("1. IF SMA(50) > SMA(200)"));
    assert!(r.contains("1.y1. IF RSI(14) > 75.00"));
    assert!(r.contains("PROMPT: The trend is up"));
    assert!(r.contains("1.n1. SELL to flat (downtrend)"));
    assert!(r.contains("BUY to 100% weight (uptrend)"));
}

fn bars(c: &[f64]) -> Vec<Bar> {
    let t0 = 1_600_000_000;
    c.iter()
        .enumerate()
        .map(|(k, &p)| Bar {
            t: t0 + k as i64 * 86_400,
            open: p,
            high: p * 1.005,
            low: p * 0.995,
            close: p,
            adj_close: p,
            volume: 1e6,
        })
        .collect()
}

#[test]
fn backtest_follows_the_tree_and_notes_prompt_nodes() {
    // Up 300 bars, then down 300 bars: the trend guard is long in the rise, flat in the fall.
    let mut c = ramp(100.0, 200.0, 300);
    c.extend(ramp(200.0, 80.0, 300));
    let data = HashMap::from([("SPY".to_string(), bars(&c))]);
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let r = backtest(&trend(), &req, &data).unwrap();
    assert_eq!(r.strategy, "blend:trend-guard");
    assert!(!r.trades.is_empty(), "it traded");
    let last = *r.equity.last().unwrap();
    let bench = *r.benchmark.last().unwrap();
    assert!(
        last > bench,
        "flat in the fall beats buy and hold: {last} vs {bench}"
    );
    assert!(
        r.notes.iter().any(|n| n.contains("Prompt nodes")),
        "{:?}",
        r.notes
    );
}
