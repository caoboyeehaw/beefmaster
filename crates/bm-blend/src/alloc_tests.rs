//! Weighting modes, rebalance cadence, the drawdown guard, backward compatibility and the
//! search's weighting dimension. Synthetic bars only: no number here is a result.

use super::*;
use crate::search::{self, SearchSpec};
use crate::{Cadence, Guard, WeightMode, Weighting};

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

/// `n` closes compounding by `g(k)` each bar from 100.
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

/// SPY rises (always risk on above any average), QQQ steady, TQQQ wild and falling.
fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0008))),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0005))),
        (
            "TQQQ".to_string(),
            bars(&path(n, |k| if k % 2 == 0 { 1.04 } else { 0.958 })),
        ),
        ("TLT".to_string(), bars(&path(n, |_| 1.0001))),
    ])
}

fn two(weighting: Option<Weighting>, guard: Option<Guard>) -> Blend {
    Blend {
        id: "b".into(),
        name: "Two".into(),
        symbols: vec!["SPY".into()],
        nodes: regime_nodes_with(
            0,
            0.0,
            &[
                SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
                SleeveSpec::new("buy_hold", &["TQQQ"], &[], 0.5),
            ],
            &[],
            weighting,
            guard,
        ),
        ..Default::default()
    }
}

#[test]
fn old_blend_json_loads_unchanged_and_runs_exactly_as_the_regime_switch_did() {
    // As saved before weighting modes existed: no `weighting`, no `guard`.
    let old = r#"{"id":"old","name":"Old","description":"","symbols":["SPY"],"updated":1,
        "nodes":[{"kind":"if","id":"trend","cond":{"left":{"src":"price","period":20,"value":0},
          "op":"gt","right":{"src":"sma","period":50,"value":0}},
          "then":[{"kind":"allocate","id":"on","note":"","sleeves":[
            {"strategy":"buy_hold","symbols":["QQQ"],"params":{},"weight":0.6},
            {"strategy":"buy_hold","symbols":["TQQQ"],"params":{},"weight":0.4}]}],
          "otherwise":[{"kind":"allocate","id":"off","note":"","sleeves":[
            {"strategy":"buy_hold","symbols":["TLT"],"params":{},"weight":1.0}]}]}]}"#;
    let mut b: Blend = serde_json::from_str(old).unwrap();
    b.validate().unwrap();
    assert!(b.is_allocator() && !b.is_dynamic());
    assert!(matches!(&b.nodes[0], Node::If { then, .. }
        if matches!(&then[0], Node::Allocate { weighting: None, guard: None, .. })));
    let spec: RegimeSpec = serde_json::from_str(r#"{"name":"r","sma":100,"risk_on":[]}"#).unwrap();
    assert_eq!((spec.weighting, spec.guard), (None, None));
    // Round trip keeps it equal.
    let again: Blend = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(again, b);
    let text = crate::render(&b);
    assert!(
        text.contains("ALLOCATE 60% buy_hold on QQQ; 40% buy_hold on TQQQ"),
        "{text}"
    );
    assert!(text.contains("[on] ALLOCATE"), "{text}");
    assert!(
        !text.contains("guard") && !text.contains("rebalanced"),
        "{text}"
    );

    // The new engine gives exactly the old regime-switch combination on an old blend.
    let mut d = data(500);
    d.insert(
        "SPY".into(),
        bars(&path(
            500,
            |k| if (k / 60) % 2 == 0 { 1.004 } else { 0.996 },
        )),
    );
    let r = run(&b, &req(), &d).unwrap();
    let f = &r.frame;
    let ratios: Vec<Vec<f64>> = r.runs.iter().map(|x| f.ratios(x)).collect();
    let decisions: Vec<Decision> = (0..f.len())
        .map(|k| decision(&f.trace(&b.nodes, k), &r.sleeves))
        .collect();
    let labels: Vec<String> = r.sleeves.iter().map(SleeveSpec::label).collect();
    let old = combine(f, &ratios, &decisions, &labels, 100_000.0, 2.0);
    assert!(old.switches > 2, "the regime flips: {}", old.switches);
    assert_eq!(r.sim.combined.equity, old.equity);
    assert_eq!(r.sim.combined.switches, old.switches);
    assert_eq!(r.sim.combined.trades.len(), old.trades.len());
    assert_eq!((r.sim.rebalances, r.sim.guard_trips), (0, 0));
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

fn mode(m: WeightMode, lookback: u32, tilt: f64) -> Option<Weighting> {
    Some(Weighting {
        mode: m,
        lookback,
        rebalance: Cadence::Never,
        tilt,
        band: None,
    })
}

#[test]
fn weighting_modes_split_the_nodes_total_from_trailing_sleeve_equity() {
    // Sleeve 0 creeps up (vol under the floor), sleeve 1 swings and falls, sleeve 2 not held.
    let n = 12;
    let ratios = vec![
        vec![1.001; n],
        (0..n)
            .map(|k| if k % 2 == 0 { 0.95 } else { 0.97 })
            .collect::<Vec<_>>(),
        vec![1.01; n],
    ];
    let base = [0.4, 0.2, 0.0];
    let sum = |w: &[f64]| w.iter().sum::<f64>();
    assert_eq!(node_weights(&node(&base, None), &ratios, 10), base);
    let eq = node_weights(&node(&base, mode(WeightMode::Equal, 5, 2.0)), &ratios, 10);
    assert!((eq[0] - 0.3).abs() < 1e-12 && (eq[1] - 0.3).abs() < 1e-12 && eq[2] == 0.0);

    let iv = node_weights(
        &node(&base, mode(WeightMode::InverseVol, 5, 2.0)),
        &ratios,
        10,
    );
    assert!((sum(&iv) - 0.6).abs() < 1e-12, "{iv:?}");
    assert!(
        iv[0] > 0.5 && iv[1] > 0.0 && iv[2] == 0.0,
        "calm sleeve leads: {iv:?}"
    );
    // Not enough history yet: the shares as written.
    let early = node_weights(
        &node(&base, mode(WeightMode::InverseVol, 5, 2.0)),
        &ratios,
        3,
    );
    assert_eq!(early, base);

    let mo = node_weights(
        &node(&base, mode(WeightMode::Momentum, 5, 1.0)),
        &ratios,
        10,
    );
    assert!((sum(&mo) - 0.6).abs() < 1e-12, "{mo:?}");
    assert!(
        mo[0] > 0.4 && mo[1] < 0.2 && mo[1] > 0.0,
        "tilts to the winner: {mo:?}"
    );
    // A hard tilt floors the loser at 0; the winner takes the node's whole total.
    let hard = node_weights(
        &node(&base, mode(WeightMode::Momentum, 5, 10.0)),
        &ratios,
        10,
    );
    assert!((hard[0] - 0.6).abs() < 1e-12 && hard[1] == 0.0, "{hard:?}");
    // Every sleeve floored: all cash.
    let losers = vec![vec![0.8; n], vec![0.8; n], vec![0.8; n]];
    let cash = node_weights(
        &node(&base, mode(WeightMode::Momentum, 5, 2.0)),
        &losers,
        10,
    );
    assert_eq!(cash, vec![0.0; 3]);
    // Tilt 0 is the fixed shares.
    let flat = node_weights(
        &node(&base, mode(WeightMode::Momentum, 5, 0.0)),
        &ratios,
        10,
    );
    assert!(flat.iter().zip(&base).all(|(a, b)| (a - b).abs() < 1e-12));
}

#[test]
fn cadence_periods_start_on_mondays_months_and_quarters() {
    // 2024-01-01 is a Monday, day 19723.
    let (sun, mon, next_sun) = (19_722, 19_723, 19_729);
    assert_ne!(Cadence::Weekly.period(sun), Cadence::Weekly.period(mon));
    assert_eq!(
        Cadence::Weekly.period(mon),
        Cadence::Weekly.period(next_sun)
    );
    let (jan31, feb1, mar31, apr1) = (19_753, 19_754, 19_813, 19_814);
    assert_ne!(
        Cadence::Monthly.period(jan31),
        Cadence::Monthly.period(feb1)
    );
    assert_eq!(
        Cadence::Quarterly.period(feb1),
        Cadence::Quarterly.period(mar31)
    );
    assert_ne!(
        Cadence::Quarterly.period(mar31),
        Cadence::Quarterly.period(apr1)
    );
    assert_eq!(Cadence::Never.period(sun), Cadence::Never.period(apr1));
}

#[test]
fn a_cadence_trades_drifted_shares_back_to_target_and_pays_for_it() {
    let n = 400; // about 13 months of daily bars
    let d = data(n);
    let fixed = |c| {
        two(
            Some(Weighting {
                mode: WeightMode::Fixed,
                rebalance: c,
                ..Weighting::default()
            }),
            None,
        )
    };
    let never = run(&fixed(Cadence::Never), &req(), &d).unwrap();
    let monthly = run(&fixed(Cadence::Monthly), &req(), &d).unwrap();
    let quarterly = run(&fixed(Cadence::Quarterly), &req(), &d).unwrap();
    assert_eq!(never.sim.rebalances, 0);
    assert!(
        (12..=14).contains(&monthly.sim.rebalances),
        "{}",
        monthly.sim.rebalances
    );
    assert!((4..=5).contains(&quarterly.sim.rebalances));
    assert_ne!(monthly.sim.combined.equity, never.sim.combined.equity);
    // Back at the written 50/50 right after each rebalance.
    let st = &monthly.sim.state;
    assert!(st.target.iter().all(|w| (w - 0.5).abs() < 1e-12), "{st:?}");
    // Cost on dollars moved: free rebalancing ends higher than paid rebalancing.
    let mut free = req();
    free.slippage_bps = 0.0;
    free.commission_bps = 0.0;
    let mut dear = free.clone();
    dear.commission_bps = 50.0;
    let b = fixed(Cadence::Monthly);
    let (a, c) = (run(&b, &free, &d).unwrap(), run(&b, &dear, &d).unwrap());
    assert!(
        a.sim.combined.equity.last() > c.sim.combined.equity.last(),
        "costs are paid"
    );
    let r = backtest(&b, &req(), &d).unwrap();
    assert!(
        r.notes.iter().any(|x| x.contains("scheduled rebalances")),
        "{:?}",
        r.notes
    );
}

#[test]
fn inverse_vol_and_momentum_backtest_and_lean_away_from_the_wild_sleeve() {
    let d = data(400);
    for m in [
        WeightMode::Equal,
        WeightMode::InverseVol,
        WeightMode::Momentum,
    ] {
        let b = two(
            Some(Weighting {
                mode: m,
                lookback: 20,
                ..Weighting::default()
            }),
            None,
        );
        let mut v = b.clone();
        v.validate().unwrap();
        assert!(v.is_dynamic());
        let r = backtest(&v, &req(), &d).unwrap();
        assert!(r.equity.iter().all(|e| e.is_finite() && *e > 0.0), "{m:?}");
        assert!(
            r.notes.iter().any(|n| n.contains("ALLOCATE `on`")),
            "{:?}",
            r.notes
        );
        let st = run(&v, &req(), &d).unwrap().sim.state;
        let (q, t) = (st.target[0], st.target[1]);
        assert!((q + t - 1.0).abs() < 1e-9, "{m:?} {st:?}");
        match m {
            WeightMode::Equal => assert!((q - 0.5).abs() < 1e-12),
            // The steady sleeve has far lower volatility and a better trailing return.
            WeightMode::InverseVol => assert!(q > 0.9, "{m:?} {st:?}"),
            _ => assert!(q > 0.5, "{m:?} {st:?}"),
        }
    }
    let text = crate::render(&two(
        Some(Weighting {
            mode: WeightMode::InverseVol,
            ..Weighting::default()
        }),
        Some(Guard::default()),
    ));
    assert!(
        text.contains("[inverse-vol over 63 days, rebalanced monthly]"),
        "{text}"
    );
    assert!(
        text.contains("[guard: 15% below the peak, hold cash until its strategies are up 5% from their low or 20 trading days]"),
        "{text}"
    );
}

/// SPY and QQQ rise 150 bars, crash 30% over 30 bars, then recover.
fn crash(n: usize) -> HashMap<String, Vec<Bar>> {
    let g = |k: usize| {
        if k < 150 {
            1.002
        } else if k < 180 {
            0.988
        } else {
            1.003
        }
    };
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0005))),
        ("QQQ".to_string(), bars(&path(n, g))),
        ("TLT".to_string(), bars(&path(n, |_| 1.0002))),
    ])
}

fn guarded(guard: Option<Guard>) -> Blend {
    Blend {
        id: "g".into(),
        name: "Guarded".into(),
        symbols: vec!["SPY".into()],
        nodes: regime_nodes_with(
            5,
            0.0,
            &[SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
            &[SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
            None,
            guard,
        ),
        ..Default::default()
    }
}

#[test]
fn drawdown_guard_goes_to_cash_or_risk_off_and_comes_back() {
    let d = crash(320);
    let off = run(&guarded(None), &req(), &d).unwrap();
    let to_cash = Guard {
        max_drawdown: 0.10,
        recover: 0.0,
        cooldown_days: 40,
        fallback: String::new(),
    };
    let g = run(&guarded(Some(to_cash.clone())), &req(), &d).unwrap();
    assert_eq!(g.sim.guard_trips, 1, "trips once in the crash");
    let dd = |e: &[f64]| {
        let mut peak = 0.0f64;
        e.iter().fold(0.0f64, |m, x| {
            peak = peak.max(*x);
            m.max(1.0 - x / peak)
        })
    };
    let (dd_off, dd_on) = (dd(&off.sim.combined.equity), dd(&g.sim.combined.equity));
    assert!(dd_off > 0.25 && dd_on < 0.13, "{dd_off} vs {dd_on}");
    // Back in after the cooldown: invested at the end.
    assert!(
        !g.sim.state.tripped && g.sim.state.target[0] > 0.99,
        "{:?}",
        g.sim.state
    );

    // Mid-crash, the live split is the guard's: cash, then the risk-off strategy.
    let mut mid = req();
    mid.end = Some(T0 + 185 * 86_400);
    let l = live(&guarded(Some(to_cash)), &mid, &d).unwrap();
    assert!(l.tripped, "{l:?}");
    assert_eq!(l.sleeves, Some(vec![]), "all cash");
    assert!(l.facts.iter().any(|f| f.contains("guard tripped")), "{l:?}");
    let to_off = Guard {
        max_drawdown: 0.10,
        recover: 0.05,
        cooldown_days: 0,
        fallback: "off".into(),
    };
    let l = live(&guarded(Some(to_off.clone())), &mid, &d).unwrap();
    assert_eq!(l.node.as_deref(), Some("off"));
    let held = l.sleeves.unwrap();
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].symbols, ["TLT"]);
    // Recovery rule: once up 5% from the low it is back in QQQ.
    let r = run(&guarded(Some(to_off)), &req(), &d).unwrap();
    assert!(!r.sim.state.tripped && r.sim.state.held == Some(Some(0)));
    let bt = backtest(&guarded(Some(Guard::default())), &req(), &d).unwrap();
    assert!(
        bt.notes.iter().any(|n| n.contains("guard tripped")),
        "{:?}",
        bt.notes
    );
}

#[test]
fn new_fields_validate_and_round_trip() {
    let ok = |w: Option<Weighting>, g: Option<Guard>| {
        let mut b = guarded(g);
        if let Some(Node::If { then, .. }) = b.nodes.first_mut() {
            if let Some(Node::Allocate { weighting, .. }) = then.first_mut() {
                *weighting = w;
            }
        }
        b.validate()
    };
    let w = |lookback, tilt| {
        Some(Weighting {
            mode: WeightMode::Momentum,
            lookback,
            tilt,
            ..Weighting::default()
        })
    };
    ok(w(63, 2.0), None).unwrap();
    assert!(ok(w(1, 2.0), None).unwrap_err().contains("lookbacks"));
    assert!(ok(w(63, 11.0), None).unwrap_err().contains("tilt"));
    assert!(ok(w(63, f64::NAN), None).is_err());
    let g = |dd, recover, cooldown_days, fallback: &str| {
        Some(Guard {
            max_drawdown: dd,
            recover,
            cooldown_days,
            fallback: fallback.into(),
        })
    };
    ok(None, g(0.2, 0.05, 0, "off")).unwrap();
    ok(None, g(0.2, 0.0, 10, "")).unwrap();
    assert!(ok(None, g(0.2, 0.0, 0, ""))
        .unwrap_err()
        .contains("way back"));
    assert!(ok(None, g(0.0, 0.1, 0, "")).is_err());
    assert!(ok(None, g(1.2, 0.1, 0, "")).is_err());
    // regime_nodes_with maps "off" to the node it made; an unknown id is refused.
    let mut b = guarded(g(0.2, 0.1, 0, "off"));
    b.validate().unwrap();
    if let Some(Node::If { then, .. }) = b.nodes.first_mut() {
        if let Some(Node::Allocate {
            guard: Some(gd), ..
        }) = then.first_mut()
        {
            gd.fallback = "nope".into();
        }
    }
    assert!(b.validate().unwrap_err().contains("fallback"));
    let mut own = guarded(g(0.2, 0.1, 0, ""));
    if let Some(Node::If { then, .. }) = own.nodes.first_mut() {
        if let Some(Node::Allocate {
            guard: Some(gd), ..
        }) = then.first_mut()
        {
            gd.fallback = "on".into();
        }
    }
    assert!(own.validate().unwrap_err().contains("fallback"));
    // With no trend filter there is no `off` node: the guard falls back to cash.
    let spec = RegimeSpec {
        risk_on: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
        risk_off: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        guard: g(0.2, 0.1, 0, "off"),
        weighting: w(30, 1.0),
        ..Default::default()
    };
    let b = spec.blend().unwrap();
    let json = serde_json::to_string(&b).unwrap();
    assert!(
        json.contains("\"mode\":\"momentum\"") && json.contains("\"fallback\":\"\""),
        "{json}"
    );
    let back: Blend = serde_json::from_str(&json).unwrap();
    assert_eq!(back, b);
    assert!(back.is_dynamic());
}

#[test]
fn search_tries_weightings_as_a_dimension_and_its_candidates_backtest_alike() {
    assert_eq!(
        SearchSpec::default().weightings,
        [WeightMode::Equal],
        "default stays fast"
    );
    let d = data(500);
    let base = SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 1.0),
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
        weightings: vec![
            WeightMode::Fixed,
            WeightMode::Equal,
            WeightMode::InverseVol,
            WeightMode::Momentum,
        ],
        lookback: 20,
        ..base
    };
    let r = search::run(&spec, &d).unwrap();
    // Two extra modes, each only for the two-strategy set.
    assert_eq!(r.tried, plain.tried + 2);
    let iv = r
        .candidates
        .iter()
        .find(|c| c.blend.name.contains("(inverse vol)"))
        .expect("an inverse-vol candidate");
    assert!(r
        .candidates
        .iter()
        .any(|c| c.blend.name.contains("(momentum)")));
    let mut b = iv.blend.clone();
    b.id = "iv".into();
    b.validate().unwrap();
    assert!(b.is_dynamic());
    assert!(
        b.description.contains("inverse-vol over 20 days"),
        "{}",
        b.description
    );
    // The saved candidate's backtest is the search's own run of it.
    let bt = backtest(&b, &spec.request, &d).unwrap();
    assert!(
        (bt.metrics.total_return - iv.full.total_return).abs() < 1e-9,
        "{} vs {}",
        bt.metrics.total_return,
        iv.full.total_return
    );
}
