use super::*;

fn closes(x: &[f64]) -> Inputs<'_> {
    Inputs {
        high: x,
        low: x,
        close: x,
        vix: &[],
        aux: None,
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
        aux: None,
    };
    assert_eq!(evaluate(&b.nodes, &calm, 1).act, Some(Act::Buy));
    let fear = Inputs {
        high: &c,
        low: &c,
        close: &c,
        vix: &[14.0, 31.0],
        aux: None,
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

fn wave(n: usize) -> Vec<f64> {
    // Rise, crash, recover: enough for SMA200 and both regimes.
    let mut c = ramp(100.0, 220.0, n / 2);
    c.extend(ramp(220.0, 120.0, n / 4));
    c.extend(ramp(120.0, 260.0, n - n / 2 - n / 4));
    c.iter()
        .enumerate()
        .map(|(k, p)| p * (1.0 + 0.01 * ((k as f64) * 0.7).sin()))
        .collect()
}

fn alloc_blend() -> Blend {
    let on = vec![
        SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.6),
        SleeveSpec::new("golden_cross", &["QQQ"], &[], 0.4),
    ];
    let off = vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)];
    Blend {
        id: "alloc".into(),
        name: "Alloc".into(),
        symbols: vec!["SPY".into()],
        nodes: alloc::regime_nodes(100, 0.0, &on, &off),
        ..Default::default()
    }
}

#[test]
fn allocating_blend_validates_and_backtests_its_sleeves() {
    let mut b = alloc_blend();
    b.validate().unwrap();
    assert!(b.is_allocator());
    assert_eq!(b.sleeves().len(), 3);
    let (req_syms, _) = b.data_symbols();
    for s in ["SPY", "QQQ", "TLT"] {
        assert!(req_syms.iter().any(|x| x == s), "{req_syms:?}");
    }
    let n = 700;
    let data = HashMap::from([
        ("SPY".to_string(), bars(&wave(n))),
        (
            "QQQ".to_string(),
            bars(&wave(n).iter().map(|p| p * 1.3).collect::<Vec<_>>()),
        ),
        ("TLT".to_string(), bars(&ramp(100.0, 110.0, n))),
    ]);
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let r = backtest(&b, &req, &data).unwrap();
    assert_eq!(r.strategy, "blend:alloc");
    assert_eq!(r.equity.len(), r.t.len());
    assert!(r.equity.iter().all(|e| e.is_finite() && *e > 0.0));
    assert!(!r.trades.is_empty());

    // Weights over 100% and a Buy action next to the allocation are rejected.
    let mut bad = alloc_blend();
    bad.nodes = alloc::regime_nodes(
        100,
        0.0,
        &[
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.6),
            SleeveSpec::new("golden_cross", &["QQQ"], &[], 0.6),
        ],
        &[],
    );
    assert!(bad.validate().is_err(), "weights over 100%");
    let mut bad = alloc_blend();
    bad.nodes.push(Node::Action {
        id: "x".into(),
        act: Act::Buy,
        weight: 1.0,
        note: String::new(),
    });
    assert!(bad.validate().is_err(), "buy inside an allocator");
    assert!(uses_puts("cash_secured_put") && !uses_puts("covered_call"));
}

#[test]
fn every_option_strategy_is_classed_as_puts_or_calls_only() {
    const CALL_ONLY: &[&str] = &[
        "covered_call",
        "call_debit_spread",
        "call_butterfly",
        "pmcc",
        "calendar_spread",
        "leaps_trend_call",
        "momentum_calls",
        "iv_rank_covered_call",
        "momentum_overwrite",
        "trend_call_overlay",
        "itm_call_replacement",
        "adaptive_overwrite",
        "call_spread_overlay",
        "nontech_covered_calls",
        "itm_leaps_trend",
        "consensus_calls",
        "consensus_itm_calls",
    ];
    for s in bm_backtest::catalog() {
        if s.category == bm_backtest::StrategyCategory::Options {
            assert!(
                uses_puts(&s.id) || CALL_ONLY.contains(&s.id.as_str()),
                "classify {}",
                s.id
            );
        }
    }
}

#[test]
fn search_ranks_regime_blends_on_in_sample_and_reports_out_of_sample() {
    let n = 800;
    let mut data = HashMap::new();
    for (s, m) in [("SPY", 1.0), ("QQQ", 1.3), ("TQQQ", 2.0)] {
        data.insert(
            s.to_string(),
            bars(&wave(n).iter().map(|p| p * m).collect::<Vec<_>>()),
        );
    }
    data.insert("AGG".into(), bars(&ramp(100.0, 104.0, n)));
    let spec = search::SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 1.0),
            SleeveSpec::new("cash_secured_put", &["QQQ"], &[], 1.0),
        ],
        defensive: vec![SleeveSpec::new("buy_hold", &["AGG"], &[], 1.0)],
        smas: vec![0, 100],
        vix_max: vec![0.0],
        max_sleeves: 2,
        top: 5,
        max_drawdown: 1.0,
        ..Default::default()
    };
    let r = search::run(&spec, &data).unwrap();
    assert!(!r.candidates.is_empty());
    assert!(r.candidates.len() <= 5);
    assert!(
        r.sleeves.iter().all(|s| !uses_puts(&s.sleeve.strategy)),
        "puts left out"
    );
    let mut best = r.candidates[0].clone();
    for w in r.candidates.windows(2) {
        assert!(w[0].is_score >= w[1].is_score);
    }
    best.blend.id = "best".into();
    best.blend.validate().unwrap();
}

#[test]
fn history_run_keeps_a_thinned_normalized_curve_and_sleeve_profits() {
    assert_eq!(history::thin_index(5, 10), vec![0, 1, 2, 3, 4]);
    let k = history::thin_index(10_000, 100);
    assert_eq!((k.len(), k[0], *k.last().unwrap()), (100, 0, 9_999));
    let n = 700;
    let data = HashMap::from([
        ("SPY".to_string(), bars(&wave(n))),
        (
            "QQQ".to_string(),
            bars(&wave(n).iter().map(|p| p * 1.3).collect::<Vec<_>>()),
        ),
        ("TLT".to_string(), bars(&ramp(100.0, 110.0, n))),
    ]);
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let b = alloc_blend();
    let r = backtest(&b, &req, &data).unwrap();
    let run = history::BlendRun::from_result(&b, &r, history::RunSource::App, 1_700_000_000);
    assert_eq!(run.t.len(), run.equity.len());
    assert!((run.equity[0] - 1.0).abs() < 1e-12);
    assert!(!run.sleeves.is_empty());
    let back: Blend = serde_json::from_str(&run.blend_json).unwrap();
    assert_eq!(back.id, b.id);
}

#[test]
fn every_catalog_strategy_has_a_family() {
    let unfiled: Vec<String> = bm_backtest::catalog()
        .into_iter()
        .filter(|s| crate::family(&s.id) == "other")
        .map(|s| s.id)
        .collect();
    assert!(unfiled.is_empty(), "file these in family(): {unfiled:?}");
}

#[test]
fn generated_rules_resolve_as_sleeves_after_the_catalog() {
    // A generated id resolves through the same lookup as catalog ids (`bm_backtest::strategy`,
    // catalog first), so a sleeve can hold it.
    let mut s = SleeveSpec::new("gen_0346", &[], &[], 0.5);
    let info = s.check().unwrap();
    assert_eq!(info.id, "gen_0346");
    assert_eq!(
        info.name,
        "SMA 20/100 cross | VIX below VIX3M | ATR risk 2% | signal flip | QQQ shares"
    );
    assert_eq!(info.required_symbols, ["QQQ"]);
    assert!(SleeveSpec::new("gen_9999", &[], &[], 0.5).check().is_err());
    assert!(SleeveSpec::new("gen_0346", &[], &[("x", 1.0)], 0.5)
        .check()
        .is_err());
    // No catalog id is also a generated id or label, so the order only matters in principle.
    for c in bm_backtest::catalog() {
        assert!(bm_backtest::generated_spec(&c.id).is_none(), "{}", c.id);
        let (i, _) = bm_backtest::strategy(&c.id, &HashMap::new()).unwrap();
        assert_eq!(i.name, c.name);
    }
    // In an allocating blend: validates, loads its symbols and signal series, backtests.
    let mut b = alloc::RegimeSpec {
        name: "Generated sleeve".into(),
        regime: "SPY".into(),
        sma: 200,
        risk_on: vec![
            SleeveSpec::new("gen_0346", &[], &[], 0.5),
            SleeveSpec::new("gen_0028", &[], &[], 0.5),
        ],
        ..Default::default()
    }
    .blend()
    .unwrap();
    b.id = "gen".into();
    b.validate().unwrap();
    assert!(!b.uses_puts());
    let (req, opt) = b.data_symbols();
    assert!(req.contains(&"QQQ".to_string()), "{req:?}");
    assert!(opt.contains(&"^VIX3M".to_string()), "{opt:?}");
    let n = 700;
    let data = HashMap::from([
        ("SPY".to_string(), bars(&wave(n))),
        (
            "QQQ".to_string(),
            bars(&wave(n).iter().map(|p| p * 1.3).collect::<Vec<_>>()),
        ),
    ]);
    let r = alloc::run(&b, &BacktestRequest::default(), &data).unwrap();
    assert_eq!(r.sleeves.len(), 2);
    assert_eq!(r.runs[0].strategy, "gen_0346");
}

#[test]
fn every_generated_rule_has_the_family_of_its_entry() {
    let specs = bm_backtest::generated_specs();
    assert!(specs.len() >= 1000, "{}", specs.len());
    let mut seen = std::collections::BTreeSet::new();
    for s in &specs {
        let id = s.id();
        let fam = family(&id);
        let entry = s.entry.label();
        let want = if entry.starts_with("TSMOM")
            || entry.starts_with("3/10 oscillator")
            || entry.starts_with("Within 5% of 52-week high")
        {
            "momentum"
        } else if entry.starts_with("SMA")
            || entry.starts_with("MACD")
            || entry.starts_with("Sector breadth")
            || entry.starts_with("ADX")
            || entry.starts_with("Aroon")
            || entry.starts_with("Ichimoku")
            || entry.starts_with("Heikin-Ashi")
            || entry.starts_with("Kaufman AMA")
            || entry.starts_with("SuperTrend")
            || entry.starts_with("Parabolic SAR")
            || entry.starts_with("Vortex")
        {
            "trend"
        } else if entry.contains("breakout") {
            "breakout"
        } else if entry.contains("dip") {
            "mean reversion"
        } else if entry.starts_with("Turn of the month") {
            assert!(s.index >= 6_197, "{id}");
            "seasonal"
        } else if entry.starts_with("Dual momentum")
            || entry.starts_with("Sector momentum")
            || entry.starts_with("Global equities momentum")
            || entry.starts_with("Relative strength")
            || entry.starts_with("GTAA")
            || entry.starts_with("VWO/AGG canary")
            || entry.starts_with("Asset-class trend")
            || entry.starts_with("All assets held")
        {
            assert_eq!(
                s.entry.is_rotation(),
                (5_243..6_197).contains(&s.index),
                "{id}"
            );
            "rotation"
        } else {
            panic!("unmapped entry {entry}")
        };
        assert_eq!(fam, want, "{id}: {entry}");
        assert_eq!(generated_family(&id), Some(want));
        // The label resolves to the same rule and family.
        assert_eq!(family(&s.label()), want);
        seen.insert(fam);
    }
    assert_eq!(
        seen.into_iter().collect::<Vec<_>>(),
        [
            "breakout",
            "mean reversion",
            "momentum",
            "rotation",
            "seasonal",
            "trend"
        ]
    );
    // Catalog families are unchanged by the generated lookup.
    assert_eq!(family("tsmom"), "trend");
    assert_eq!(family("sector_rotation"), "momentum");
    assert_eq!(family("no_such_strategy"), "other");
    assert_eq!(generated_family("tsmom"), None);
}
