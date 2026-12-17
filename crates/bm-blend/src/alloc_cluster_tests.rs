//! Correlation-cluster weights, the Kelly cap of the leverage overlay and the effective number
//! of bets on blend results: off changes nothing, nothing reads the future, clusters share one
//! risk budget, the cap binds on a volatile strategy. Synthetic bars only: no number here is a
//! result.

use super::*;
use crate::cluster::stdev;
use crate::{Cadence, Lever, WeightMode, Weighting, DEFAULT_KELLY};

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

/// A deterministic wiggle in (-1, 1).
fn noise(k: usize, salt: u64) -> f64 {
    let mut x = (k as u64 + 1).wrapping_mul(6_364_136_223_846_793_005) ^ salt;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x % 20_001) as f64 / 10_000.0 - 1.0
}

/// A swing of about `vol` a day whose ups and downs come in equal pairs (bars 2j and 2j+1), so
/// any window's mean is close to 0 and the edge is the drift alone.
fn swing(k: usize, vol: f64, salt: u64) -> f64 {
    let a = vol * (1.0 + 0.5 * noise(k / 2, salt));
    if k.is_multiple_of(2) {
        a
    } else {
        -a
    }
}

/// SPY steady; QQQ and QQQX near-copies of one swinging series; TLT calm and its own; MARA
/// wild (about 55% a year) with a thin edge; EDGE and EDGE2 near-copies with a modest edge.
fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0004))),
        (
            "QQQ".to_string(),
            bars(&path(n, |k| 1.0004 + 0.015 * noise(k, 1))),
        ),
        (
            "QQQX".to_string(),
            bars(&path(n, |k| {
                1.0004 + 0.015 * noise(k, 1) + 0.001 * noise(k, 7)
            })),
        ),
        (
            "TLT".to_string(),
            bars(&path(n, |k| 1.0003 + 0.002 * noise(k, 2))),
        ),
        (
            "MARA".to_string(),
            bars(&path(n, |k| 1.0003 + swing(k, 0.035, 3))),
        ),
        (
            "EDGE".to_string(),
            bars(&path(n, |k| 1.0003 + swing(k, 0.015, 4))),
        ),
        (
            "EDGE2".to_string(),
            bars(&path(n, |k| {
                1.0003 + swing(k, 0.015, 4) + 0.001 * noise(k, 5)
            })),
        ),
    ])
}

fn req() -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

fn weighting(mode: WeightMode) -> Option<Weighting> {
    Some(Weighting {
        mode,
        lookback: 63,
        rebalance: Cadence::Monthly,
        tilt: 0.0,
        band: None,
    })
}

fn blend(on: &[SleeveSpec], w: Option<Weighting>, lever: Option<Lever>) -> Blend {
    let mut nodes = regime_nodes_with(0, 0.0, on, &[], w, None);
    for n in &mut nodes {
        if let Node::Allocate { lever: l, .. } = n {
            *l = lever.clone();
        }
    }
    Blend {
        id: "b".into(),
        name: "Clusters".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    }
}

fn sleeves(syms: &[&str]) -> Vec<SleeveSpec> {
    let share = 1.0 / syms.len() as f64;
    syms.iter()
        .map(|s| SleeveSpec::new("buy_hold", &[s], &[], share))
        .collect()
}

fn node(base: &[f64], w: Option<Weighting>) -> NodePlan {
    NodePlan {
        id: "on".into(),
        base: base.to_vec(),
        weighting: w,
        guard: None,
        fallback: None,
        family: Vec::new(),
        caps: None,
        exposure: Vec::new(),
        lever: None,
        members: None,
    }
}

fn kelly(frac: f64) -> Lever {
    Lever {
        kelly: Some(frac),
        ..Lever::default()
    }
}

#[test]
fn defaults_are_unchanged_and_serialise_as_before() {
    assert_eq!(Lever::default().kelly, None);
    assert_eq!(Weighting::default().mode, WeightMode::Fixed);
    // A lever without a Kelly cap writes no `kelly` key, and old JSON reads with it off.
    let json = serde_json::to_string(&Lever::default()).unwrap();
    assert!(!json.contains("kelly"), "{json}");
    let old: Lever = serde_json::from_str(r#"{"target_vol":0.2,"max":1.0}"#).unwrap();
    assert_eq!(old.kelly, None);
    let on: Lever = serde_json::from_str(r#"{"kelly":0.5}"#).unwrap();
    assert_eq!(on, kelly(DEFAULT_KELLY));
    // The new mode's name in the bindings and the prompt.
    assert_eq!(
        serde_json::to_string(&WeightMode::Cluster).unwrap(),
        "\"cluster\""
    );
    assert!(weighting(WeightMode::Cluster)
        .unwrap()
        .text()
        .starts_with("equal risk per correlation cluster"));
    assert!(kelly(0.5).text().contains("Kelly cap at 0.5x"));
    // Ranges.
    assert!(kelly(0.5).check().is_ok() && kelly(1.0).check().is_ok());
    assert!(kelly(0.0).check().is_err() && kelly(1.5).check().is_err());
    assert!(kelly(f64::NAN).check().is_err());
    // Off, the cap touches nothing: no sleeve share and no multiple moves.
    let d = data(400);
    let r = run(
        &blend(
            &sleeves(&["TLT", "MARA"]),
            weighting(WeightMode::Equal),
            None,
        ),
        &req(),
        &d,
    )
    .unwrap();
    let off = Lever::default();
    for k in [0, 30, 300] {
        let mut w = vec![0.5, 0.5];
        kelly_sleeves(&off, &mut w, &r.frame, &r.ratios, k);
        assert_eq!(w, vec![0.5, 0.5]);
        assert_eq!(kelly_multiple(&off, &w, &r.frame, &r.ratios, k), None);
    }
    // Too little history: no cap either.
    let mut w = vec![0.5, 0.5];
    kelly_sleeves(&kelly(0.5), &mut w, &r.frame, &r.ratios, 10);
    assert_eq!(w, vec![0.5, 0.5]);
}

#[test]
fn cluster_weights_give_each_cluster_one_risk_budget() {
    let n = 200;
    let d = data(n);
    let b = blend(
        &sleeves(&["QQQ", "QQQX", "TLT"]),
        weighting(WeightMode::Cluster),
        None,
    );
    let mut v = b.clone();
    v.validate().unwrap();
    let r = run(&b, &req(), &d).unwrap();
    let f = &r.frame;
    let k = 150;
    let w = node_weights(&r.plan.nodes[0], &r.ratios, k);
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9, "{w:?}");
    // Two clusters: the QQQ pair and TLT. Each cluster's share times the volatility of its
    // own mix over the lookback is the same.
    let win = |i: usize| -> Vec<f64> {
        r.ratios[i][k + 1 - 63..=k]
            .iter()
            .map(|g| g - 1.0)
            .collect()
    };
    let pair = w[0] + w[1];
    let mix: Vec<f64> = (0..63)
        .map(|t| (w[0] * win(0)[t] + w[1] * win(1)[t]) / pair)
        .collect();
    let (risk_pair, risk_tlt) = (pair * stdev(&mix), w[2] * stdev(&win(2)));
    assert!((risk_pair / risk_tlt - 1.0).abs() < 1e-9, "{w:?}");
    // Inverse vol would give the pair two votes: its share of risk is twice TLT's.
    let iv = node_weights(
        &node(&[1.0 / 3.0; 3], weighting(WeightMode::InverseVol)),
        &r.ratios,
        k,
    );
    let iv_pair = iv[0] + iv[1];
    let iv_mix: Vec<f64> = (0..63)
        .map(|t| (iv[0] * win(0)[t] + iv[1] * win(1)[t]) / iv_pair)
        .collect();
    let ratio = iv_pair * stdev(&iv_mix) / (iv[2] * stdev(&win(2)));
    assert!(ratio > 1.8 && ratio < 2.2, "{ratio}");
    // Too little history: the shares as written.
    assert_eq!(
        node_weights(&r.plan.nodes[0], &r.ratios, 30),
        vec![1.0 / 3.0; 3]
    );
    // The backtest runs, names the mode and reports the bets it held.
    let bt = backtest(&b, &req(), &d).unwrap();
    assert!(bt.notes.iter().any(|x| x.contains("correlation cluster")));
    let e = bt.effective_bets.unwrap();
    assert!(e > 1.0 && e < 2.2, "{e}");
    assert!(f.len() == n);
}

#[test]
fn nothing_reads_the_future() {
    let d = data(400);
    let b = blend(
        &sleeves(&["QQQ", "QQQX", "TLT", "MARA"]),
        weighting(WeightMode::Cluster),
        Some(kelly(0.5)),
    );
    let r = run(&b, &req(), &d).unwrap();
    let f = &r.frame;
    let l = kelly(0.5);
    for k in [10, 70, 150, 300, 399] {
        let mut wild = r.ratios.clone();
        for x in &mut wild {
            for (j, v) in x.iter_mut().enumerate().skip(k + 1) {
                *v = if j % 2 == 0 { 0.7 } else { 1.4 };
            }
        }
        let node = &r.plan.nodes[0];
        assert_eq!(
            node_weights(node, &r.ratios, k),
            node_weights(node, &wild, k)
        );
        let mut a = node_weights(node, &r.ratios, k);
        let mut c = a.clone();
        kelly_sleeves(&l, &mut a, f, &r.ratios, k);
        kelly_sleeves(&l, &mut c, f, &wild, k);
        assert_eq!(a, c, "bar {k}");
        assert_eq!(
            lever_multiple(&l, &a, f, &r.ratios, k, false),
            lever_multiple(&l, &a, f, &wild, k, false)
        );
    }
    // The whole simulation up to bar `cut` does not move when later bars do.
    let cut = 250;
    let mut later = r.ratios.clone();
    for x in &mut later {
        for (j, v) in x.iter_mut().enumerate().skip(cut + 1) {
            *v = if j % 3 == 0 { 0.8 } else { 1.1 };
        }
    }
    let labels: Vec<String> = r.sleeves.iter().map(SleeveSpec::label).collect();
    let a = simulate(f, &r.ratios, &r.plan, &labels, 100_000.0, 2.0);
    let c = simulate(f, &later, &r.plan, &labels, 100_000.0, 2.0);
    assert_eq!(a.combined.equity[..=cut], c.combined.equity[..=cut]);
    let upto = |s: &Simulated| -> Vec<(usize, Vec<f64>)> {
        s.sets.iter().filter(|x| x.0 <= cut).cloned().collect()
    };
    assert_eq!(upto(&a), upto(&c));
}

#[test]
fn the_kelly_cap_keeps_a_volatile_strategy_small() {
    let d = data(600);
    let pair = sleeves(&["TLT", "MARA"]);
    let plain = run(
        &blend(&pair, weighting(WeightMode::Equal), None),
        &req(),
        &d,
    )
    .unwrap();
    let capped = run(
        &blend(&pair, weighting(WeightMode::Equal), Some(kelly(0.5))),
        &req(),
        &d,
    )
    .unwrap();
    let f = &capped.frame;
    // Without the cap MARA holds its half at every set.
    assert!(plain
        .sim
        .sets
        .iter()
        .all(|(_, w)| (w[1] - 0.5).abs() < 1e-12));
    // With it, once a year of history is in, MARA is held well under its half while calm TLT
    // keeps its own; the money taken from MARA waits in cash.
    let late: Vec<&(usize, Vec<f64>)> = capped.sim.sets.iter().filter(|x| x.0 >= 260).collect();
    assert!(!late.is_empty());
    for (k, w) in &late {
        assert!(w[1] < 0.2, "bar {k}: {w:?}");
        assert!((w[0] - 0.5).abs() < 1e-12, "bar {k}: {w:?}");
        // MARA's share is at most its own Kelly limit, recomputed here from its returns.
        let r: Vec<f64> = (k + 1 - crate::KELLY_LOOKBACK..=*k)
            .map(|j| capped.ratios[1][j] - f.cash[j])
            .collect();
        let v = &r[r.len() - 63..];
        let s = r.iter().sum::<f64>() / r.len() as f64 / stdev(&r) * 252f64.sqrt();
        let dd = r.iter().filter(|x| x.abs() > 1e-12).count() as f64;
        let cap =
            0.5 * (s * dd / (dd + crate::KELLY_SHRINK_DAYS)).max(0.0) / (stdev(v) * 252f64.sqrt());
        assert!(w[1] <= cap + 1e-12, "bar {k}: {} vs {cap}", w[1]);
    }
    // A smaller fraction caps harder.
    let tight = run(
        &blend(&pair, weighting(WeightMode::Equal), Some(kelly(0.1))),
        &req(),
        &d,
    )
    .unwrap();
    let mara = |r: &Run| -> f64 {
        r.sim
            .sets
            .iter()
            .filter(|x| x.0 >= 260)
            .map(|x| x.1[1])
            .sum::<f64>()
    };
    assert!(mara(&tight) <= mara(&capped) + 1e-12);
    let mut v = blend(&pair, weighting(WeightMode::Equal), Some(kelly(0.5)));
    v.validate().unwrap();
    let bt = backtest(&v, &req(), &d).unwrap();
    assert!(bt.notes.iter().any(|x| x.contains("Kelly cap")));
}

#[test]
fn the_blend_multiple_is_capped_too() {
    // Two near-copies, each under its own cap: together they are one bet, so the split's own
    // Kelly limit holds the gross near one copy's cap instead of the sum of both.
    let d = data(600);
    let pair = sleeves(&["EDGE", "EDGE2"]);
    let r = run(
        &blend(&pair, weighting(WeightMode::Equal), Some(kelly(0.5))),
        &req(),
        &d,
    )
    .unwrap();
    let f = &r.frame;
    let l = kelly(0.5);
    let late: Vec<&(usize, Vec<f64>)> = r.sim.sets.iter().filter(|x| x.0 >= 260).collect();
    assert!(!late.is_empty());
    for (k, w) in late {
        let mut caps = vec![0.5, 0.5];
        kelly_sleeves(&l, &mut caps, f, &r.ratios, *k);
        let each: f64 = caps.iter().sum();
        let gross: f64 = w.iter().sum();
        assert!(caps[0] < 0.5, "bar {k}: {caps:?}");
        assert!(gross < 0.7 * each, "bar {k}: gross {gross} vs {each}");
        let x = kelly_multiple(&l, &caps, f, &r.ratios, *k).unwrap();
        assert!(x < 0.65 && (gross - x * each).abs() < 1e-9, "bar {k}: {x}");
    }
}

#[test]
fn effective_bets_on_blend_results() {
    let d = data(500);
    // Near-copies count as one bet; two independent ones as about two.
    let copies = backtest(
        &blend(
            &sleeves(&["QQQ", "QQQX"]),
            weighting(WeightMode::Equal),
            None,
        ),
        &req(),
        &d,
    )
    .unwrap();
    let e = copies.effective_bets.unwrap();
    assert!(e < 1.05, "{e}");
    let two = backtest(
        &blend(
            &sleeves(&["QQQ", "MARA"]),
            weighting(WeightMode::InverseVol),
            None,
        ),
        &req(),
        &d,
    )
    .unwrap();
    let e = two.effective_bets.unwrap();
    assert!(e > 1.8 && e <= 2.0 + 1e-9, "{e}");
    // Serialised only when present.
    let json = serde_json::to_string(&two).unwrap();
    assert!(json.contains("\"effective_bets\":"));
    let mut plain = two.clone();
    plain.effective_bets = None;
    assert!(!serde_json::to_string(&plain)
        .unwrap()
        .contains("effective_bets"));
}
