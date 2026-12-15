//! Round 22's idle-money strategy on an ALLOCATE: the money of a strategy that holds nothing
//! earns another strategy's return instead of cash. Synthetic bars only: no number here is a
//! result.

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

/// SPY and QQQ rise; DOWN falls, so a 50/200 golden cross on it never buys.
fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0008))),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0005))),
        ("DOWN".to_string(), bars(&path(n, |_| 0.9995))),
    ])
}

fn req() -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        ..Default::default()
    }
}

fn pool(idle: Option<SleeveSpec>) -> Blend {
    let mut nodes = regime_nodes(
        0,
        0.0,
        &[
            SleeveSpec::new("golden_cross", &["DOWN"], &[], 0.5),
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
        ],
        &[],
    );
    set_idle(&mut nodes, "on", idle);
    let mut b = Blend {
        id: "idle".into(),
        name: "Idle".into(),
        symbols: vec!["SPY".into()],
        nodes,
        ..Default::default()
    };
    b.validate().unwrap();
    b
}

#[test]
fn idle_ratios_swap_flat_stretches_for_the_park_and_pay_only_into_a_held_park() {
    let own = [1.0, 1.0001, 1.0001, 1.02, 0.99, 1.0001];
    let held = [false, false, true, true, false, false];
    let park = [1.0, 1.01, 1.01, 1.01, 1.01, 1.01];
    // Bar 1 (flat at closes 0 and 1): the park's growth, money in at close 0 (park held).
    // Bar 2 (enters at close 2) and bars 3-4: its own; money out at close 1 (park held).
    // Bar 5: parked again, money in at close 4 (park flat then: no cost).
    let park_held = [true, true, true, true, false, true];
    let r = idle_ratios(&own, &held, &park, &park_held, 10.0);
    let c = 1.0 - 10.0 / 10_000.0;
    let want = [1.0, 1.01 * c, 1.0001 * c, 1.02, 0.99, 1.01];
    for (a, b) in r.iter().zip(want) {
        assert!((a - b).abs() < 1e-12, "{r:?}");
    }
    // Never flat: unchanged.
    assert_eq!(idle_ratios(&own, &[true; 6], &park, &park_held, 10.0), own);
}

#[test]
fn a_flat_strategys_money_follows_the_idle_strategy_in_backtest_and_live() {
    let n = 400;
    let d = data(n);
    let spy = SleeveSpec::new("buy_hold", &["SPY"], &[], 0.0);
    let plain = run(&pool(None), &req(), &d).unwrap();
    let with = run(&pool(Some(spy.clone())), &req(), &d).unwrap();
    // The golden cross never buys DOWN; its run holds nothing.
    assert!(plain.held[0].iter().all(|h| !h));
    assert!(plain.held[1].iter().skip(1).all(|h| *h));
    assert_eq!(with.idle, Some((2, vec![0, 1])));
    let (e0, e1) = (
        *plain.sim.combined.equity.last().unwrap(),
        *with.sim.combined.equity.last().unwrap(),
    );
    // The idle half grows with SPY instead of at the (zero) cash yield.
    let spy_growth = d["SPY"][n - 1].close / d["SPY"][0].close;
    let cash_growth: f64 = plain.frame.cash.iter().product();
    let want = e0 + 50_000.0 * (spy_growth - cash_growth);
    assert!(e1 > e0 * 1.1, "{e0} {e1}");
    assert!((e1 / want - 1.0).abs() < 0.01, "{e1} vs {want}");
    // Time in market: half without the idle strategy, nearly all with it.
    assert!((plain.time_in_market() - 0.5).abs() < 0.01);
    assert!(with.time_in_market() > 0.99);
    // Live: the flat strategy's share is held in the idle strategy.
    let l = live(&pool(Some(spy.clone())), &req(), &d).unwrap();
    let split = l.sleeves.unwrap();
    let keys: Vec<(String, f64)> = split
        .iter()
        .map(|s| (s.label(), (s.weight * 100.0).round()))
        .collect();
    assert_eq!(
        keys,
        [
            ("buy_hold on QQQ".to_string(), 50.0),
            ("buy_hold on SPY".to_string(), 50.0)
        ]
    );
    assert!(l
        .facts
        .iter()
        .any(|f| f.contains("waits in buy_hold on SPY")));
    let bt = backtest(&pool(Some(spy)), &req(), &d).unwrap();
    assert!(bt.notes.iter().any(|x| x.starts_with("Idle money")));
}

#[test]
fn an_idle_strategy_validates_renders_and_round_trips() {
    let b = pool(Some(SleeveSpec::new("buy_hold", &["spy"], &[], 0.7)));
    assert!(b.is_dynamic());
    // Normalised: symbols upper case, no weight of its own; it is one of the blend's runs.
    let keys: Vec<String> = b.sleeves().iter().map(SleeveSpec::label).collect();
    assert_eq!(
        keys,
        ["golden_cross on DOWN", "buy_hold on QQQ", "buy_hold on SPY"]
    );
    assert!(crate::render(&b).contains("waits in buy_hold on SPY instead of cash"));
    let json = serde_json::to_string(&b).unwrap();
    let back: Blend = serde_json::from_str(&json).unwrap();
    assert_eq!(back, b);
    assert!(!serde_json::to_string(&pool(None))
        .unwrap()
        .contains("\"idle\":"));
    // Only on a blend's single ALLOCATE, and never a put strategy.
    let mut two = Blend {
        nodes: regime_nodes(
            200,
            0.0,
            &[SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
            &[SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0)],
        ),
        ..b.clone()
    };
    set_idle(
        &mut two.nodes,
        "on",
        Some(SleeveSpec::new("buy_hold", &["SPY"], &[], 0.0)),
    );
    assert!(two.validate().unwrap_err().contains("only ALLOCATE"));
    let mut put = b.clone();
    set_idle(
        &mut put.nodes,
        "on",
        Some(SleeveSpec::new(crate::PUT_STRATEGIES[0], &[], &[], 0.0)),
    );
    assert!(put.validate().is_err());
}
