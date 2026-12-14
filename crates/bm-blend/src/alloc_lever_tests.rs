//! The leverage overlay (`Lever`, round 19): off changes nothing, the cap holds, nothing reads
//! the future, the brake cuts and releases, borrowing pays its spread, and the app refuses
//! leverage above 1x. Synthetic bars only: no number here is a result.

use super::*;
use crate::{Cadence, Lever, WeightMode, Weighting, MAX_LEVER};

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

fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0004))),
        (
            "QQQ".to_string(),
            bars(&path(n, |k| 1.0004 + 0.015 * noise(k, 1))),
        ),
        (
            "TLT".to_string(),
            bars(&path(n, |k| 1.0001 + 0.006 * noise(k, 2))),
        ),
    ])
}

fn req() -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

fn blend(lever: Option<Lever>) -> Blend {
    blend_on(lever, Cadence::Monthly)
}

fn blend_on(lever: Option<Lever>, rebalance: Cadence) -> Blend {
    let mut nodes = regime_nodes_with(
        0,
        0.0,
        &[
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
            SleeveSpec::new("buy_hold", &["TLT"], &[], 0.5),
        ],
        &[],
        Some(Weighting {
            mode: WeightMode::Equal,
            lookback: 63,
            rebalance,
            tilt: 0.0,
            band: None,
        }),
        None,
    );
    fn put(nodes: &mut [Node], l: &Option<Lever>) {
        for n in nodes {
            match n {
                Node::Allocate { lever, .. } => *lever = l.clone(),
                Node::If {
                    then, otherwise, ..
                } => {
                    put(then, l);
                    put(otherwise, l);
                }
                Node::Prompt { children, .. } => put(children, l),
                Node::Action { .. } => {}
            }
        }
    }
    put(&mut nodes, &lever);
    Blend {
        id: "b".into(),
        name: "Lever".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    }
}

fn vol_lever(target: f64, max: f64) -> Lever {
    Lever {
        target_vol: target,
        max,
        ..Lever::default()
    }
}

/// Every split set, as a multiple of the node's unscaled total (1.0 here).
fn multiples(sets: &[(usize, Vec<f64>)]) -> Vec<f64> {
    sets.iter().map(|(_, w)| w.iter().sum::<f64>()).collect()
}

#[test]
fn no_lever_serialises_and_runs_as_before() {
    let b = blend(None);
    let json = serde_json::to_string(&b).unwrap();
    assert!(!json.contains("lever"), "{json}");
    let again: Blend = serde_json::from_str(&json).unwrap();
    assert_eq!(again, b);
    // The overlay off: every set is the plain split (sum 1), cash never below zero.
    let r = run(&b, &req(), &data(400)).unwrap();
    assert!(multiples(&r.sim.sets)
        .iter()
        .all(|m| (m - 1.0).abs() < 1e-12));
    // A lever round-trips, and a partial one fills in its defaults.
    let with = blend(Some(vol_lever(0.2, 1.0)));
    let text = serde_json::to_string(&with).unwrap();
    assert!(text.contains("\"lever\":{\"target_vol\":0.2"), "{text}");
    let back: Blend = serde_json::from_str(&text).unwrap();
    assert_eq!(back, with);
    let l: Lever = serde_json::from_str(r#"{"target_vol":0.2,"max":1.0}"#).unwrap();
    assert_eq!(l, vol_lever(0.2, 1.0));
}

#[test]
fn leverage_never_exceeds_the_cap_and_targets_vol() {
    let d = data(600);
    for (target, max) in [(0.25, 2.0), (2.0, 2.0), (0.05, 2.0), (0.4, 1.5), (0.0, 2.0)] {
        let r = run(&blend(Some(vol_lever(target, max))), &req(), &d).unwrap();
        let m = multiples(&r.sim.sets);
        assert!(!m.is_empty());
        assert!(
            m.iter().all(|x| *x <= max + 1e-12 && *x >= 0.0),
            "{target} {max}: {m:?}"
        );
        assert!(r.sim.state.target.iter().sum::<f64>() <= max + 1e-12);
        if target == 0.0 {
            assert!(m.iter().all(|x| (x - max).abs() < 1e-12), "fixed {max}x");
        }
        if target == 2.0 {
            // A target far above the split's vol: the cap once the estimate has its history.
            let late: Vec<f64> = multiples(
                &r.sim
                    .sets
                    .iter()
                    .filter(|x| x.0 > 70)
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            assert!(
                !late.is_empty() && late.iter().all(|x| (x - max).abs() < 1e-12),
                "{m:?}"
            );
        }
        if target == 0.05 {
            // A low target de-levers below 1x.
            assert!(m.iter().skip(1).any(|x| *x < 1.0), "{m:?}");
        }
    }
}

#[test]
fn the_multiple_reads_no_future() {
    let d = data(400);
    let b = blend(Some(vol_lever(0.25, 2.0)));
    let r = run(&b, &req(), &d).unwrap();
    let f = &r.frame;
    let ratios: Vec<Vec<f64>> = r.runs.iter().map(|x| f.ratios(x)).collect();
    let l = vol_lever(0.25, 2.0);
    let w = [0.5, 0.5];
    for k in [5, 40, 100, 250, 399] {
        let x = lever_multiple(&l, &w, f, &ratios, k, false);
        let mut wild = ratios.clone();
        for r in &mut wild {
            for v in r.iter_mut().skip(k + 1) {
                *v = 0.5;
            }
        }
        assert_eq!(x, lever_multiple(&l, &w, f, &wild, k, false), "bar {k}");
        assert!(lever_multiple(&l, &w, f, &ratios, k, true) <= l.brake_to);
    }
    // The whole simulation: equity and sets up to bar k do not move when later bars do.
    let mut l2 = vol_lever(0.25, 2.0);
    l2.brake_dd = 0.05;
    let plan = Plan::of(&blend(Some(l2)), &r.sleeves, f);
    let labels: Vec<String> = r.sleeves.iter().map(SleeveSpec::label).collect();
    let a = simulate(f, &ratios, &plan, &labels, 100_000.0, 2.0);
    let cut = 200;
    let mut later = ratios.clone();
    for r in &mut later {
        for (j, v) in r.iter_mut().enumerate().skip(cut + 1) {
            *v = if j % 2 == 0 { 0.9 } else { 1.12 };
        }
    }
    let b2 = simulate(f, &later, &plan, &labels, 100_000.0, 2.0);
    assert_eq!(a.combined.equity[..=cut], b2.combined.equity[..=cut]);
    let upto = |s: &Simulated| -> Vec<(usize, Vec<f64>)> {
        s.sets.iter().filter(|x| x.0 <= cut).cloned().collect()
    };
    assert_eq!(upto(&a), upto(&b2));
}

#[test]
fn the_brake_cuts_to_its_floor_then_releases() {
    // QQQ halves over bars 150..200, then recovers: the blend falls far below its peak.
    let n = 500;
    let mut d = data(n);
    d.insert(
        "QQQ".into(),
        bars(&path(n, |k| {
            if (150..200).contains(&k) {
                0.985
            } else {
                1.002 + 0.004 * noise(k, 9)
            }
        })),
    );
    let l = Lever {
        target_vol: 0.0,
        max: 2.0,
        brake_dd: 0.2,
        brake_to: 1.0,
        cooldown_days: 30,
        ..Lever::default()
    };
    let r = run(&blend(Some(l.clone())), &req(), &d).unwrap();
    let guards: Vec<(usize, f64)> = r
        .sim
        .sets
        .iter()
        .zip(&r.sim.causes)
        .filter(|(_, c)| c.kind == SetKind::Guard)
        .map(|((k, w), _)| (*k, w.iter().sum::<f64>()))
        .collect();
    assert!(guards.len() >= 2, "trip and release: {guards:?}");
    let (trip, at) = guards[0];
    assert!((at - 1.0).abs() < 1e-12, "cut to 1x: {at}");
    // Tripped at the first close 20% under the running peak (closes before it were not).
    let eq = &r.sim.combined.equity;
    let runmax = |j: usize| eq[..=j].iter().copied().fold(f64::MIN, f64::max);
    assert!(
        eq[trip] <= 0.8 * runmax(trip) * 1.001,
        "{} {}",
        eq[trip],
        runmax(trip)
    );
    assert!((0..trip).all(|j| eq[j] > 0.8 * runmax(j) * 0.999));
    // Inside the cooldown every set is at most 1x; the release restores 2x.
    for (k, w) in &r.sim.sets {
        if *k > trip && *k < trip + 30 {
            assert!(w.iter().sum::<f64>() <= 1.0 + 1e-12, "bar {k}");
        }
    }
    let (rel, back) = guards[1];
    assert_eq!(rel, trip + 30);
    assert!((back - 2.0).abs() < 1e-12, "{back}");
}

#[test]
fn borrowing_pays_the_cash_yield_plus_the_spread() {
    // Flat strategies (ratio 1) and flat cash: a 2x book loses only the spread on the loan.
    // No cadence and no weekly trade (band 1): the loan is set once, at the first close.
    let d = data(300);
    let r = run(&blend(Some(vol_lever(0.0, 2.0))), &req(), &d).unwrap();
    let f = &r.frame;
    let flat: Vec<Vec<f64>> = r.runs.iter().map(|_| vec![1.0; f.len()]).collect();
    let mut l = vol_lever(0.0, 2.0);
    l.borrow_spread = 0.0252;
    l.band = 1.0;
    let plan = Plan::of(&blend_on(Some(l), Cadence::Never), &r.sleeves, f);
    let labels: Vec<String> = r.sleeves.iter().map(SleeveSpec::label).collect();
    let s = simulate(f, &flat, &plan, &labels, 100.0, 0.0);
    let cash_growth: f64 = (1..f.len()).map(|k| f.cash[k]).product();
    let e = s.combined.equity.last().copied().unwrap();
    // Loan of 100 grows by the cash yield and 0.01% a day; the strategies hold 200.
    let loan = 100.0 * cash_growth * (1.0f64 + 0.0001).powi(f.len() as i32 - 1);
    assert!((e - (200.0 - loan)).abs() < 1e-6, "{e} vs {}", 200.0 - loan);
}

#[test]
fn the_app_refuses_leverage_above_one() {
    let mut b = blend(Some(vol_lever(0.25, 2.0)));
    let e = b.validate().unwrap_err();
    assert!(e.contains("margin"), "{e}");
    let mut ok = blend(Some(Lever {
        target_vol: 0.15,
        max: 1.0,
        brake_dd: 0.2,
        brake_to: 0.0,
        ..Lever::default()
    }));
    ok.validate().unwrap();
    assert!(ok.is_dynamic());
    assert!(crate::render(&ok).contains("leverage: vol target 15% up to 1x, brake to 0x at 20%"));
    let mut bad = blend(Some(Lever {
        max: MAX_LEVER + 0.5,
        ..Lever::default()
    }));
    assert!(bad.validate().is_err());
    let mut no_way_back = blend(Some(Lever {
        brake_dd: 0.2,
        cooldown_days: 0,
        ..Lever::default()
    }));
    assert!(no_way_back.validate().is_err());
}
