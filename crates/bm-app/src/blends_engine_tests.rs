//! Blend engine regressions found by driving the app (`bm-server`) end to end, and the live
//! side of allocating blends' weighting modes and drawdown guard. Synthetic bars only.

use super::*;
use bm_blend::alloc::RegimeSpec;
use bm_blend::{Cadence, Guard, WeightMode, Weighting};

fn bars(c: &[f64], adj: &[f64]) -> Vec<Bar> {
    c.iter()
        .zip(adj)
        .enumerate()
        .map(|(k, (&p, &a))| Bar {
            t: 1_600_000_000 + k as i64 * 86_400,
            open: p,
            high: p * 1.005,
            low: p * 0.995,
            close: p,
            adj_close: a,
            volume: 1e6,
        })
        .collect()
}

fn tree(symbols: &[&str]) -> Blend {
    serde_json::from_value(json!({
        "id": "t", "name": "Tree", "symbols": symbols,
        "nodes": [{"kind": "if", "id": "a",
            "cond": {"left": {"src": "price", "period": 1, "value": 0}, "op": "gt",
                     "right": {"src": "sma", "period": 50, "value": 0}},
            "then": [{"kind": "action", "id": "b", "act": "buy", "weight": 1.0, "note": ""}],
            "otherwise": [{"kind": "action", "id": "c", "act": "sell", "weight": 0.0, "note": ""}]}]
    }))
    .unwrap()
}

/// Bug: a per-symbol (tree) blend's backtest never loaded `^IRX`, so its cash earned a flat 2%
/// while catalog strategies and allocating blends earned the T-bill yield.
#[test]
fn tree_blend_backtests_load_the_cash_yield() {
    let (all, required) = backtest_symbols(&tree(&["SPY"]), "SPY");
    assert!(all.iter().any(|s| s == "^IRX"), "{all:?}");
    assert!(
        !required.iter().any(|s| s == "^IRX"),
        "optional, never required"
    );
    assert!(
        !all.iter().any(|s| s == "^VIX"),
        "a tree without VIX does not load it"
    );
}

/// Bug: live checks of tree blends walked raw closes while the backtest walks dividend-adjusted
/// bars, so the live decision could differ from the backtest's on the same day.
#[test]
fn tree_blend_live_check_reads_adjusted_bars_like_the_backtest() {
    let b = tree(&["SPY"]);
    // Raw closes flat (price = SMA: no), adjusted closes climbing (dividends): yes.
    let flat = vec![100.0; 120];
    let adj: Vec<f64> = (0..120).map(|k| 80.0 + k as f64 * 0.2).collect();
    let data = HashMap::from([("SPY".to_string(), bars(&flat, &adj))]);
    let t = live_traces(&b, &data);
    assert_eq!(t[0].action.as_deref(), Some("b"), "{t:?}");
    // The backtest's last decision is the same: fully invested at the end.
    let req = BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let r = bm_blend::backtest(&b, &req, &data).unwrap();
    assert!(r.metrics.exposure > 0.5, "{:?}", r.metrics);
}

/// Rising regime symbol; `QQQ` steady, `TQQQ` swinging and sliding, `TLT` creeping up.
fn wavy(n: usize) -> HashMap<String, Vec<Bar>> {
    let path = |g: &dyn Fn(usize) -> f64| {
        let mut p = 100.0;
        (0..n)
            .map(|k| {
                if k > 0 {
                    p *= g(k);
                }
                p
            })
            .collect::<Vec<f64>>()
    };
    let mut d = HashMap::new();
    for (s, g) in [
        ("SPY", &(|_| 1.0008) as &dyn Fn(usize) -> f64),
        ("QQQ", &|_| 1.0005),
        ("TQQQ", &|k| if k % 2 == 0 { 1.04 } else { 0.958 }),
        ("TLT", &|_| 1.0001),
    ] {
        let c = path(g);
        d.insert(s.to_string(), bars(&c, &c));
    }
    d
}

fn inverse_vol(guard: Option<Guard>) -> Blend {
    let mut b = RegimeSpec {
        name: "IV".into(),
        sma: 20,
        risk_on: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 0.5),
        ],
        risk_off: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        weighting: Some(Weighting {
            mode: WeightMode::InverseVol,
            lookback: 20,
            rebalance: Cadence::Monthly,
            ..Default::default()
        }),
        guard,
        ..Default::default()
    }
    .blend()
    .unwrap();
    b.id = "iv".into();
    b
}

/// The live split of a re-weighting blend is the one its backtest ends on, not the fixed
/// shares; the pool's stock targets follow it.
#[test]
fn live_split_of_a_reweighting_blend_matches_its_backtest_and_drives_pool_targets() {
    let n = 400;
    let d = wavy(n);
    let b = inverse_vol(None);
    let (start, end) = (
        1_600_000_000 + 30 * 86_400,
        1_600_000_000 + (n as i64 - 1) * 86_400,
    );
    let t = dynamic_traces(&b, &d, start, end);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].action.as_deref(), Some("on"));
    let split = t[0].alloc.clone().unwrap();
    let w = |sym: &str| {
        split
            .iter()
            .find(|s| s.symbols == [sym])
            .map_or(0.0, |s| s.weight)
    };
    assert!(w("QQQ") > 0.9 && w("TQQQ") > 0.0, "{split:?}");
    assert!((w("QQQ") + w("TQQQ") - 1.0).abs() < 1e-9);
    // Same window through the engine: the same target.
    let req = BacktestRequest {
        start: Some(start),
        end: Some(end),
        initial_cash: 100_000.0,
        ..Default::default()
    };
    let run = bm_blend::alloc::run(&b, &req, &d).unwrap();
    let target = &run.sim.state.target;
    assert!(
        (target[0] - w("QQQ")).abs() < 1e-12,
        "{target:?} vs {split:?}"
    );
    assert!(
        t[0].facts
            .iter()
            .any(|f| f.contains("holding ALLOCATE `on`")),
        "{:?}",
        t[0].facts
    );
    // The pool's stock plan uses the live shares, and the brief says so.
    let (stock, options) = split_plan(&t[0]).unwrap();
    assert!(options.is_empty());
    assert_eq!(stock.len(), 2);
    assert!(decision_text(&t[0]).contains(&format!("{:.0}% buy_hold on QQQ", w("QQQ") * 100.0)));
    let text = bm_blend::render(&b);
    assert!(
        text.contains("[inverse-vol over 20 days, rebalanced monthly]"),
        "{text}"
    );
}

#[test]
fn live_split_follows_a_tripped_drawdown_guard_to_its_fallback() {
    let n = 300;
    let mut d = wavy(n);
    // QQQ and TQQQ both crash 40% from bar 200.
    for s in ["QQQ", "TQQQ"] {
        let c: Vec<f64> = d[s]
            .iter()
            .enumerate()
            .map(|(k, b)| b.close * if k >= 200 { 0.6 } else { 1.0 })
            .collect();
        d.insert(s.into(), bars(&c, &c));
    }
    let g = Guard {
        max_drawdown: 0.2,
        recover: 0.5,
        cooldown_days: 0,
        fallback: "off".into(),
    };
    let b = inverse_vol(Some(g));
    let mut v = b.clone();
    v.validate().unwrap();
    let t = dynamic_traces(
        &v,
        &d,
        1_600_000_000,
        1_600_000_000 + (n as i64 - 1) * 86_400,
    );
    let split = t[0].alloc.clone().unwrap();
    assert_eq!(split.len(), 1, "{split:?}");
    assert_eq!(split[0].symbols, ["TLT"]);
    assert!(
        t[0].facts.iter().any(|f| f.contains("guard tripped")),
        "{:?}",
        t[0].facts
    );
    // A blend with neither stays on the old path: the fixed split, no extra facts.
    let mut plain = inverse_vol(None);
    if let Some(bm_blend::Node::If { then, .. }) = plain.nodes.first_mut() {
        if let Some(bm_blend::Node::Allocate { weighting, .. }) = then.first_mut() {
            *weighting = None;
        }
    }
    assert!(!plain.is_dynamic());
    let traces = live_traces(&plain, &d);
    assert_eq!(traces[0].alloc.as_ref().map(Vec::len), Some(2));
}

/// Every allocator template, the new risk-balanced one included, saves and loads unchanged.
#[test]
fn templates_with_weighting_and_guard_save_and_reload() {
    let home = std::env::temp_dir().join(format!("bm-dyn-tpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let app = crate::AppService::open(&home).unwrap();
    let tpl = allocator_templates();
    let rb = tpl
        .iter()
        .find(|b| b.name == "Risk-balanced momentum")
        .unwrap();
    assert!(rb.is_dynamic());
    let saved = app.save_blend(rb.clone()).unwrap();
    let back = app.blend(&saved.id).unwrap();
    assert_eq!(back.nodes, rb.nodes);
    let text = bm_blend::render(&back);
    assert!(text.contains("hold ALLOCATE `off`"), "{text}");
    let _ = std::fs::remove_dir_all(&home);
}

/// A strategy without history does not fail the live walk: the fixed shares stand and a fact
/// says the re-weighting could not run.
#[test]
fn reweighting_without_a_strategys_data_falls_back_to_the_fixed_shares() {
    let mut d = wavy(300);
    d.remove("TQQQ");
    let b = inverse_vol(None);
    let t = dynamic_traces(&b, &d, 1_600_000_000, 1_600_000_000 + 299 * 86_400);
    let split = t[0].alloc.clone().unwrap();
    assert_eq!(
        split.iter().map(|s| s.weight).collect::<Vec<_>>(),
        [0.5, 0.5]
    );
    assert!(
        t[0].facts.iter().any(|f| f.contains("could not run")),
        "{:?}",
        t[0].facts
    );
}

/// Research reads saved regime blends back into a RegimeSpec: the weighting and guard survive.
#[test]
fn research_reads_weighting_and_guard_back_from_a_regime_blend() {
    let g = Guard {
        max_drawdown: 0.25,
        recover: 0.1,
        cooldown_days: 0,
        fallback: "off".into(),
    };
    let b = inverse_vol(Some(g.clone()));
    let spec = crate::research::regime_spec_of(&b);
    assert_eq!(
        spec.weighting.as_ref().map(|w| w.mode),
        Some(WeightMode::InverseVol)
    );
    assert_eq!(spec.guard.as_ref(), Some(&g));
    let again = spec.blend().unwrap();
    assert_eq!(again.nodes, b.nodes);
}
