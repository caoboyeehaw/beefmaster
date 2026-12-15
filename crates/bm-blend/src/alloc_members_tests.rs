//! Round 23's split set by the strategies' own positions ([`Members`]): a concentrated pool
//! and breadth timing. Synthetic bars only: no number here is a result.

use super::*;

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

/// A drifting wave: 10/50 crosses on it go in and out every few weeks.
fn wave(n: usize, period: f64, phase: f64) -> Vec<f64> {
    (0..n)
        .map(|k| {
            let x = k as f64;
            100.0
                * (1.0 + 0.0003 * x)
                * (1.0 + 0.08 * (x / period * std::f64::consts::TAU + phase).sin())
        })
        .collect()
}

const SYMS: [&str; 3] = ["AAA", "BBB", "CCC"];

fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    let mut d = HashMap::from([("SPY".to_string(), bars(&wave(n, 90.0, 0.3)))]);
    for (i, s) in SYMS.iter().enumerate() {
        d.insert(
            s.to_string(),
            bars(&wave(n, 60.0 + 20.0 * i as f64, i as f64 * 1.7)),
        );
    }
    d
}

fn req() -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

fn cross(sym: &str, w: f64) -> SleeveSpec {
    SleeveSpec::new("golden_cross", &[sym], &[("fast", 10.0), ("slow", 50.0)], w)
}

fn members3() -> Vec<SleeveSpec> {
    SYMS.iter().map(|s| cross(s, 0.33)).collect()
}

/// One ALLOCATE on `on` with the rule `m`, equal shares traded back monthly.
fn blend(on: &[SleeveSpec], m: Option<Members>) -> Blend {
    let mut nodes = regime_nodes_with(
        0,
        0.0,
        on,
        &[],
        Some(Weighting {
            mode: WeightMode::Equal,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        None,
    );
    set_members(&mut nodes, "on", m);
    let mut b = Blend {
        id: "members".into(),
        name: "Members".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    };
    b.validate().unwrap();
    b
}

fn breadth(signals: Vec<SleeveSpec>) -> Members {
    Members::Breadth {
        signals,
        full_at: 0.6,
        half_at: 0.3,
        band: 0.1,
    }
}

#[test]
fn concentrate_shares_idle_money_pro_rata_within_the_cap_and_never_above_the_total() {
    let w = [0.25, 0.25, 0.25, 0.25];
    let act = |on: [bool; 4]| -> Vec<Vec<bool>> { on.iter().map(|x| vec![*x]).collect() };
    // Half in: all the money at work, each at 2x.
    assert_eq!(
        concentrate(&w, &act([true, false, true, false]), 0, 2.0),
        [0.5, 0.0, 0.5, 0.0]
    );
    // One in: held to its cap, the rest cash.
    assert_eq!(
        concentrate(&w, &act([false, false, true, false]), 0, 2.0),
        [0.0, 0.0, 0.5, 0.0]
    );
    // Three in: pro rata, 1/3 each, under the cap.
    let c = concentrate(&w, &act([true, true, true, false]), 0, 2.0);
    assert!(c[..3].iter().all(|x| (x - 1.0 / 3.0).abs() < 1e-12) && c[3] == 0.0);
    // None in: cash. All in: unchanged.
    assert_eq!(concentrate(&w, &act([false; 4]), 0, 2.0), [0.0; 4]);
    assert_eq!(concentrate(&w, &act([true; 4]), 0, 2.0), w);
    // Pro rata to uneven shares, a 60% node stays at most 60% invested.
    let u = [0.3, 0.1, 0.2, 0.0];
    let c = concentrate(&u, &act([true, true, false, true]), 0, 5.0);
    assert!((c.iter().sum::<f64>() - 0.6).abs() < 1e-12, "{c:?}");
    assert!((c[0] / c[1] - 3.0).abs() < 1e-9 && c[2] == 0.0 && c[3] == 0.0);
}

#[test]
fn breadth_levels_rise_at_a_threshold_and_fall_only_a_band_under_it() {
    // Ten signals; breadth per close as listed.
    let on = [0, 3, 6, 5, 5, 4, 6, 2, 2, 3, 1];
    let active: Vec<Vec<bool>> = (0..10)
        .map(|i| on.iter().map(|x| i < *x).collect())
        .collect();
    let of: Vec<usize> = (0..10).collect();
    let l = breadth_levels(&active, &of, 0.6, 0.3, 0.1);
    assert_eq!(l, [0.0, 0.5, 1.0, 1.0, 1.0, 0.5, 1.0, 0.5, 0.5, 0.5, 0.0]);
    // No band: the plain thresholds.
    let l = breadth_levels(&active, &of, 0.6, 0.3, 0.0);
    assert_eq!(l, [0.0, 0.5, 1.0, 0.5, 0.5, 0.5, 1.0, 0.0, 0.0, 0.5, 0.0]);
    assert_eq!(
        positioned(&[false, true, true, false]),
        [true, true, false, false]
    );
}

#[test]
fn a_concentrated_pool_stays_within_gross_and_caps_and_is_cash_when_all_are_out() {
    let n = 900;
    let d = data(n);
    let cap = 2.0;
    let r = run(
        &blend(&members3(), Some(Members::Concentrate { cap })),
        &req(),
        &d,
    )
    .unwrap();
    let active: Vec<Vec<bool>> = r.held.iter().map(|h| positioned(h)).collect();
    let mut all_out = 0;
    let mut shared = 0;
    assert!(r.sim.member_moves > 20, "{}", r.sim.member_moves);
    for (k, w) in &r.sim.sets {
        let gross: f64 = w.iter().sum();
        assert!(gross <= 0.99 + 1e-9, "close {k}: gross {gross}");
        let on: Vec<usize> = (0..3).filter(|&i| active[i][*k]).collect();
        for i in 0..3 {
            assert!(w[i] <= cap * 0.33 + 1e-9, "close {k}: {w:?}");
            if !active[i][*k] {
                assert_eq!(
                    w[i], 0.0,
                    "close {k}: a member out of the market holds money"
                );
            }
        }
        if on.is_empty() {
            all_out += 1;
            assert_eq!(gross, 0.0);
        }
        if on.len() == 2 {
            // Two in: all the money at work, half each.
            shared += 1;
            assert!((gross - 0.99).abs() < 1e-9, "{w:?}");
        }
    }
    assert!(all_out > 0 && shared > 0, "{all_out} {shared}");
    // More time in market than the plain pool, never above 100%.
    let plain = run(&blend(&members3(), None), &req(), &d).unwrap();
    let (a, b) = (plain.time_in_market(), r.time_in_market());
    assert!(b > a + 0.05 && b <= 1.0, "{a} {b}");
}

#[test]
fn the_members_rules_read_no_bar_after_the_close_they_trade_at() {
    let n = 700;
    let cut = 450;
    let d = data(n);
    let mut scrambled = d.clone();
    for v in scrambled.values_mut() {
        for (j, b) in v.iter_mut().enumerate().skip(cut + 1) {
            let f = if j % 2 == 0 { 1.3 } else { 0.7 };
            b.open *= f;
            b.high *= f * 1.01;
            b.low *= f * 0.99;
            b.close *= f;
            b.adj_close *= f;
        }
    }
    for m in [Members::Concentrate { cap: 2.0 }, breadth(members3())] {
        let on = match m {
            Members::Concentrate { .. } => members3(),
            Members::Breadth { .. } => vec![SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0)],
        };
        let b = blend(&on, Some(m));
        let x = run(&b, &req(), &d).unwrap();
        let y = run(&b, &req(), &scrambled).unwrap();
        let before = |r: &Run| -> Vec<(usize, Vec<f64>)> {
            r.sim.sets.iter().filter(|s| s.0 < cut).cloned().collect()
        };
        assert!(!before(&x).is_empty());
        assert_eq!(before(&x), before(&y));
        for k in 0..=cut {
            let (a, c) = (x.sim.combined.equity[k], y.sim.combined.equity[k]);
            assert!((a - c).abs() < 1e-6 * a, "bar {k}: {a} vs {c}");
        }
        // The futures differ (the test bites).
        assert_ne!(x.sim.combined.equity.last(), y.sim.combined.equity.last());
    }
}

#[test]
fn member_moves_are_counted_and_pay_the_cost_per_dollar_moved() {
    let n = 900;
    let d = data(n);
    let b = blend(&members3(), Some(Members::Concentrate { cap: 2.0 }));
    let free = run(&b, &req(), &d).unwrap();
    // The members' own runs pay their own slippage; only the allocator's cost changes here:
    // the same plan simulated free and with 10 bps on every dollar moved.
    let sleeves = b.sleeves();
    let frame = &free.frame;
    let ratios: Vec<Vec<f64>> = free.runs.iter().map(|r| frame.ratios(r)).collect();
    let labels: Vec<String> = sleeves.iter().map(SleeveSpec::label).collect();
    let sim0 = simulate(frame, &ratios, &free.plan, &labels, 100_000.0, 0.0);
    let sim10 = simulate(frame, &ratios, &free.plan, &labels, 100_000.0, 10.0);
    assert!(sim0.turnover > 5.0, "{}", sim0.turnover);
    assert_eq!(sim0.member_moves, sim10.member_moves);
    assert!(sim0.causes.iter().any(|c| c.kind == SetKind::Members));
    let (e0, e10) = (
        *sim0.combined.equity.last().unwrap(),
        *sim10.combined.equity.last().unwrap(),
    );
    // Costs: about turnover x 10 bps of the blend, compounded.
    let drag = 1.0 - e10 / e0;
    let want = sim10.turnover * 10.0 / 10_000.0;
    assert!(
        drag > 0.0 && (drag / want - 1.0).abs() < 0.15,
        "{drag} vs {want}"
    );
    let bt = backtest(&b, &req(), &d).unwrap();
    assert!(bt.notes.iter().any(|x| x.starts_with("Allocator turnover")));
    assert!(bt.notes.iter().any(|x| x.contains("(round 23)")));
}

#[test]
fn breadth_timing_holds_the_index_at_the_level_its_signals_set() {
    let n = 900;
    let d = data(n);
    let spy = SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0);
    let b = blend(std::slice::from_ref(&spy), Some(breadth(members3())));
    // The signals run but hold no money.
    assert_eq!(b.sleeves().len(), 4);
    let r = run(&b, &req(), &d).unwrap();
    let active: Vec<Vec<bool>> = r.held.iter().map(|h| positioned(h)).collect();
    let level = breadth_levels(&active, &[1, 2, 3], 0.6, 0.3, 0.1);
    assert_eq!(r.plan.nodes[0].members.as_ref().unwrap().level, level);
    let mut seen = [false; 3];
    for (k, w) in &r.sim.sets {
        assert!(
            w[1..].iter().all(|x| *x == 0.0),
            "signals hold money: {w:?}"
        );
        assert_eq!(w[0], level[*k], "close {k}");
        seen[(w[0] * 2.0).round() as usize] = true;
    }
    assert_eq!(seen, [true, true, true], "every level is used");
    // Time in market is the mean level (SPY held throughout).
    let mean = {
        let mut cur = 0.0;
        let mut sets = r.sim.sets.iter().peekable();
        let mut s = 0.0;
        for k in 0..r.frame.len() {
            while let Some((_, w)) = sets.next_if(|(at, _)| *at <= k) {
                cur = w[0];
            }
            s += cur;
        }
        s / r.frame.len() as f64
    };
    assert!((r.time_in_market() - mean).abs() < 1e-9);
    // Live: the split held at the last close, and a fact on breadth.
    let l = live(&b, &req(), &d).unwrap();
    let last = *level.last().unwrap();
    let held: f64 = l.sleeves.unwrap().iter().map(|s| s.weight).sum();
    assert!((held - last).abs() < 1e-9);
    assert!(l.facts.iter().any(|f| f.starts_with("breadth: ")));
}

#[test]
fn a_members_rule_validates_renders_and_round_trips() {
    let b = blend(&members3(), Some(Members::Concentrate { cap: 2.0 }));
    assert!(b.is_dynamic());
    assert!(crate::render(&b).contains("each at most 2x its share"));
    let json = serde_json::to_string(&b).unwrap();
    assert!(json.contains("\"members\":{\"kind\":\"concentrate\",\"cap\":2.0}"));
    let back: Blend = serde_json::from_str(&json).unwrap();
    assert_eq!(back, b);
    assert!(!serde_json::to_string(&blend(&members3(), None))
        .unwrap()
        .contains("\"members\":"));
    let br = blend(
        &[SleeveSpec::new("buy_hold", &["spy"], &[], 1.0)],
        Some(breadth(vec![cross("aaa", 0.5)])),
    );
    // Normalised: symbols upper case, signals with no weight.
    let Some(Node::Allocate {
        members: Some(Members::Breadth { signals, .. }),
        ..
    }) = br.nodes.first()
    else {
        panic!("breadth node");
    };
    assert_eq!(
        (signals[0].symbols.clone(), signals[0].weight),
        (vec!["AAA".to_string()], 0.0)
    );
    let bad = |m: Members| {
        let mut x = b.clone();
        set_members(&mut x.nodes, "on", Some(m));
        x.validate()
    };
    assert!(bad(Members::Concentrate { cap: 0.5 }).is_err());
    assert!(bad(Members::Concentrate { cap: 11.0 }).is_err());
    for (full, half, band) in [(0.2, 0.3, 0.1), (0.6, 0.0, 0.0), (0.6, 0.3, 0.3)] {
        let m = Members::Breadth {
            signals: members3(),
            full_at: full,
            half_at: half,
            band,
        };
        assert!(bad(m).is_err(), "{full} {half} {band}");
    }
    assert!(bad(breadth(vec![])).is_err());
    assert!(bad(breadth(vec![SleeveSpec::new(
        crate::PUT_STRATEGIES[0],
        &[],
        &[],
        0.0
    )]))
    .is_err());
    // Only on a blend's single ALLOCATE, and not with idle money or leverage.
    let mut two = Blend {
        nodes: regime_nodes(200, 0.0, &members3(), &[cross("AAA", 1.0)]),
        ..b.clone()
    };
    set_members(
        &mut two.nodes,
        "on",
        Some(Members::Concentrate { cap: 2.0 }),
    );
    assert!(two.validate().unwrap_err().contains("only ALLOCATE"));
    let mut idle = b.clone();
    set_idle(
        &mut idle.nodes,
        "on",
        Some(SleeveSpec::new("buy_hold", &["SPY"], &[], 0.0)),
    );
    assert!(idle.validate().unwrap_err().contains("no idle-money"));
    let mut lev = b.clone();
    if let Node::Allocate { lever, .. } = &mut lev.nodes[0] {
        *lever = Some(Lever::default());
    }
    assert!(lev.validate().unwrap_err().contains("no leverage"));
}
