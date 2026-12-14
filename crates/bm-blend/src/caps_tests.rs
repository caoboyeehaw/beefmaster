//! Concentration caps: trimming, pro-rata redistribution, cash when nothing has room, the caps
//! at every rebalance of a simulation, `null` = the old behavior, and the search dimension.
//! Synthetic bars only: no number here is a result.

use std::collections::HashMap;

use bm_backtest::BacktestRequest;
use bm_core::Bar;

use super::*;
use crate::alloc::{backtest, regime_nodes_with, run, set_caps};
use crate::search::{self, SearchSpec};
use crate::{Blend, Cadence, Node, WeightMode, Weighting};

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

fn req() -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

/// NVDA runs away (so it drifts over its cap between rebalances), the rest drift slowly.
fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0008))),
        ("NVDA".to_string(), bars(&path(n, |_| 1.004))),
        (
            "MU".to_string(),
            bars(&path(n, |k| if k % 2 == 0 { 1.03 } else { 0.975 })),
        ),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0005))),
        ("TQQQ".to_string(), bars(&path(n, |_| 1.0012))),
        ("TLT".to_string(), bars(&path(n, |_| 1.0001))),
    ])
}

fn exp(symbols: &[&str]) -> Exposure {
    Exposure::of_symbols(&symbols.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}

fn caps(sym: f64, sec: f64) -> Caps {
    Caps {
        max_per_symbol: sym,
        max_per_sector: sec,
    }
}

/// Money per underlying and per capped sector of a split.
fn loads(w: &[f64], e: &[Exposure]) -> (HashMap<String, f64>, HashMap<&'static str, f64>) {
    let (mut sym, mut sec) = (HashMap::new(), HashMap::new());
    for (x, e) in w.iter().zip(e) {
        for (s, p) in &e.symbols {
            *sym.entry(s.clone()).or_insert(0.0) += x * p;
        }
        for (s, p) in &e.sectors {
            *sec.entry(*s).or_insert(0.0) += x * p;
        }
    }
    (sym, sec)
}

fn assert_capped(w: &[f64], e: &[Exposure], c: &Caps) {
    let (sym, sec) = loads(w, e);
    for (s, x) in sym.iter().filter(|_| c.max_per_symbol > 0.0) {
        assert!(*x <= c.max_per_symbol + 1e-9, "{s} at {x}: {w:?}");
    }
    for (s, x) in sec
        .iter()
        .filter(|x| *x.0 != "other" && c.max_per_sector > 0.0)
    {
        assert!(*x <= c.max_per_sector + 1e-9, "{s} at {x}: {w:?}");
    }
    assert!(w.iter().all(|x| *x >= 0.0) && w.iter().sum::<f64>() <= 1.0 + 1e-9);
}

#[test]
fn symbols_map_to_underlyings_and_sectors() {
    assert_eq!(underlying("tqqq"), "QQQ");
    assert_eq!(underlying("SOXL"), "SOXX");
    assert_eq!(underlying("NVDA"), "NVDA");
    for s in [
        "NVDA", "AMD", "MU", "AVGO", "TSM", "SMH", "SOXL", "SOXX", "INTC", "QCOM",
    ] {
        assert_eq!(sector(s), "semis", "{s}");
    }
    assert_eq!(sector("AAPL"), "tech");
    assert_eq!(sector("SPY"), "broad");
    assert_eq!(sector("TQQQ"), "broad");
    assert_eq!(sector("TLT"), "bonds");
    assert_eq!(sector("GLD"), "commodities");
    assert_eq!(sector("TSLA"), "other");
    // Several symbols: an equal part on each; leveraged and plain QQQ are one underlying.
    let e = exp(&["QQQ", "TQQQ", "NVDA", "^VIX"]);
    assert_eq!(e.symbols.len(), 2);
    assert!(e
        .symbols
        .iter()
        .any(|(s, p)| s == "QQQ" && (p - 2.0 / 3.0).abs() < 1e-12));
    assert!(e
        .sectors
        .iter()
        .any(|(s, p)| *s == "semis" && (p - 1.0 / 3.0).abs() < 1e-12));
    // Unknown symbols (or strategy) count as broad, with no symbol to cap.
    assert_eq!(exp(&[]).sectors, vec![("broad", 1.0)]);
    let unknown = Exposure::of(&SleeveSpec::new("no_such_strategy", &[], &[], 1.0));
    assert!(unknown.symbols.is_empty() && unknown.sectors == vec![("broad", 1.0)]);
    // The default universe comes from the catalog.
    let dm = SleeveSpec::new("dual_momentum", &[], &[], 1.0);
    let info = bm_backtest::catalog()
        .into_iter()
        .find(|c| c.id == "dual_momentum")
        .unwrap();
    assert_eq!(
        Exposure::of(&dm),
        Exposure::of_symbols(&info.required_symbols)
    );
    assert!(!Exposure::of(&dm).symbols.is_empty());
}

#[test]
fn excess_over_a_cap_goes_pro_rata_to_sleeves_with_room() {
    let e = [exp(&["NVDA"]), exp(&["SPY"]), exp(&["GLD"])];
    let w = apply(&[0.5, 0.2, 0.3], &e, &caps(0.4, 0.0));
    let want = [0.4, 0.2 + 0.1 * 0.4, 0.3 + 0.1 * 0.6];
    assert!(
        w.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-12),
        "{w:?}"
    );
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12);
    // A node's total below 1 stays its total.
    let w = apply(&[0.4, 0.2, 0.2], &e, &caps(0.3, 0.0));
    assert!((w.iter().sum::<f64>() - 0.8).abs() < 1e-12, "{w:?}");
    assert!(
        (w[1] - 0.25).abs() < 1e-12 && (w[2] - 0.25).abs() < 1e-12,
        "{w:?}"
    );
    assert_capped(&w, &e, &caps(0.3, 0.0));
    // Sleeves the node does not hold get nothing.
    let w = apply(&[0.6, 0.4, 0.0], &e, &caps(0.5, 0.0));
    assert_eq!(w[2], 0.0);
    assert!(
        (w[0] - 0.5).abs() < 1e-12 && (w[1] - 0.5).abs() < 1e-12,
        "{w:?}"
    );
}

#[test]
fn caps_iterate_until_stable_and_hold_in_cash_what_nothing_can_take() {
    // NVDA and MU are semis, QQQ and TQQQ one underlying, TLT bonds.
    let e = [
        exp(&["NVDA"]),
        exp(&["MU"]),
        exp(&["QQQ"]),
        exp(&["TQQQ"]),
        exp(&["TLT"]),
    ];
    let c = caps(0.25, 0.40);
    let w = apply(&[0.4, 0.2, 0.2, 0.1, 0.1], &e, &c);
    assert_capped(&w, &e, &c);
    let (sym, sec) = loads(&w, &e);
    // Semis and QQQ trimmed to their caps; TLT took the excess up to its own cap.
    assert!((sec["semis"] - 0.40).abs() < 1e-9, "{w:?}");
    assert!((sym["QQQ"] - 0.25).abs() < 1e-9, "{w:?}");
    assert!((w[4] - 0.25).abs() < 1e-9, "{w:?}");
    // The rest has nowhere to go: cash.
    assert!((w.iter().sum::<f64>() - 0.90).abs() < 1e-9, "{w:?}");
    // One name alone: trimmed to the cap, the rest cash.
    let w = apply(&[1.0], &[exp(&["NVDA"])], &c);
    assert!((w[0] - 0.25).abs() < 1e-12);
    // A sleeve on two names counts half on each.
    let w = apply(&[0.8], &[exp(&["NVDA", "AAPL"])], &caps(0.25, 0.0));
    assert!((w[0] - 0.5).abs() < 1e-12, "{w:?}");
    // No cap on: unchanged.
    let w0 = [0.4, 0.2, 0.2, 0.1, 0.1];
    assert_eq!(apply(&w0, &e, &caps(0.0, 0.0)), w0);
    // `other` is no sector: two unlisted names share no sector cap.
    let o = [exp(&["TSLA"]), exp(&["PLTR"])];
    assert_eq!(apply(&[0.5, 0.5], &o, &caps(0.0, 0.3)), [0.5, 0.5]);
}

#[test]
fn caps_validate_and_old_json_has_none() {
    assert!(Caps::default().check().is_ok());
    assert!(caps(0.0, 0.0).check().is_ok());
    for bad in [
        caps(1.5, 0.4),
        caps(-0.1, 0.4),
        caps(0.25, 0.005),
        caps(f64::NAN, 0.4),
    ] {
        assert!(bad.check().is_err(), "{bad:?}");
    }
    let mut b = blend(Some(caps(1.5, 0.4)));
    assert!(b.validate().is_err());
    let old = r#"{"kind":"allocate","id":"on","note":"","sleeves":[]}"#;
    let n: Node = serde_json::from_str(old).unwrap();
    assert!(matches!(n, Node::Allocate { caps: None, .. }));
    let spec: crate::alloc::RegimeSpec = serde_json::from_str(r#"{"name":"r"}"#).unwrap();
    assert_eq!(spec.caps, None);
    assert_eq!(
        caps(0.25, 0.4).text(),
        "caps: 25% per symbol, 40% per sector"
    );
}

/// Five buy-and-hold sleeves, always risk on, fixed shares traded back monthly.
fn blend(c: Option<Caps>) -> Blend {
    let s = SleeveSpec::new;
    let mut nodes = regime_nodes_with(
        0,
        0.0,
        &[
            s("buy_hold", &["NVDA"], &[], 0.4),
            s("buy_hold", &["MU"], &[], 0.2),
            s("buy_hold", &["QQQ"], &[], 0.2),
            s("buy_hold", &["TQQQ"], &[], 0.1),
            s("buy_hold", &["TLT"], &[], 0.1),
        ],
        &[],
        Some(Weighting {
            mode: WeightMode::Fixed,
            rebalance: Cadence::Monthly,
            ..Weighting::default()
        }),
        None,
    );
    set_caps(&mut nodes, "on", c);
    Blend {
        id: "c".into(),
        name: "Capped".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    }
}

#[test]
fn caps_hold_at_every_rebalance_of_a_simulation() {
    let d = data(400);
    let c = caps(0.25, 0.40);
    let mut b = blend(Some(c));
    b.validate().unwrap();
    assert!(b.is_dynamic());
    assert!(crate::render(&b).contains("[caps: 25% per symbol, 40% per sector]"));
    let r = run(&b, &req(), &d).unwrap();
    let e = exposures(&r.sleeves);
    assert!(r.sim.rebalances >= 12, "{}", r.sim.rebalances);
    assert_eq!(r.sim.sets.len() as u32, r.sim.rebalances + 1);
    for (_, w) in &r.sim.sets {
        assert_capped(w, &e, &c);
        // Excess moved to TLT up to its cap; 10% has no room anywhere.
        assert!((w.iter().sum::<f64>() - 0.9).abs() < 1e-9, "{w:?}");
        assert!((w[4] - 0.25).abs() < 1e-9, "{w:?}");
    }
    // Uncapped, NVDA keeps its 40% at every rebalance.
    let plain = run(&blend(None), &req(), &d).unwrap();
    assert!(plain
        .sim
        .sets
        .iter()
        .all(|(_, w)| (w[0] - 0.4).abs() < 1e-12));
    assert_ne!(plain.sim.combined.equity, r.sim.combined.equity);
    let bt = backtest(&b, &req(), &d).unwrap();
    assert!(
        bt.notes.iter().any(|n| n.contains("caps: 25% per symbol")),
        "{:?}",
        bt.notes
    );
    // Live, the split it ends on is the capped one.
    let live = crate::alloc::live(&b, &req(), &d).unwrap();
    let held: f64 = live.sleeves.unwrap().iter().map(|s| s.weight).sum();
    assert!((held - 0.9).abs() < 1e-9);
    assert!(
        live.facts.iter().any(|f| f.contains("caps:")),
        "{:?}",
        live.facts
    );
}

#[test]
fn null_or_slack_caps_run_exactly_as_before() {
    let d = data(400);
    let plain = run(&blend(None), &req(), &d).unwrap();
    for c in [caps(0.0, 0.0), caps(1.0, 1.0)] {
        let r = run(&blend(Some(c)), &req(), &d).unwrap();
        assert_eq!(r.sim.combined.equity, plain.sim.combined.equity, "{c:?}");
        assert_eq!(r.sim.sets, plain.sim.sets, "{c:?}");
    }
    let mut b = blend(None);
    b.validate().unwrap();
    assert!(!crate::render(&b).contains("caps"));
}

#[test]
fn search_tries_caps_as_a_dimension_and_its_candidates_backtest_alike() {
    assert_eq!(SearchSpec::default().caps, None, "off by default");
    let d = data(500);
    let base = SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["NVDA"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["MU"], &[], 1.0),
        ],
        defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        smas: vec![0],
        vix_max: vec![0.0],
        max_sleeves: 2,
        top: 50,
        max_drawdown: 1.0,
        ..Default::default()
    };
    let plain = search::run(&base, &d).unwrap();
    let spec = SearchSpec {
        caps: Some(caps(0.25, 0.40)),
        ..base
    };
    let r = search::run(&spec, &d).unwrap();
    assert_eq!(r.tried, plain.tried * 2);
    assert!(r.notes.iter().any(|n| n.contains("caps: 25% per symbol")));
    let pair = r
        .candidates
        .iter()
        .find(|c| c.blend.name.contains("(capped)") && c.blend.sleeves().len() == 2)
        .expect("a capped pair");
    let mut b = pair.blend.clone();
    b.id = "cap".into();
    b.validate().unwrap();
    assert!(b.is_dynamic());
    assert!(
        b.description.contains("caps: 25% per symbol"),
        "{}",
        b.description
    );
    // The saved candidate's backtest is the search's own run of it.
    let bt = backtest(&b, &spec.request, &d).unwrap();
    assert!(
        (bt.metrics.total_return - pair.full.total_return).abs() < 1e-9,
        "{} vs {}",
        bt.metrics.total_return,
        pair.full.total_return
    );
    // Both semis: 40% between them, the rest cash.
    let rr = run(&b, &spec.request, &d).unwrap();
    for (_, w) in &rr.sim.sets {
        assert!(w.iter().sum::<f64>() <= 0.4 + 1e-9, "{w:?}");
    }
}
