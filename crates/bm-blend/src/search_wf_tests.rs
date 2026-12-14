//! Walk-forward search on synthetic bars only: no number here is a result.

use super::*;
use crate::alloc::{replay, Frame};
use bm_backtest::BacktestRequest;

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

/// Closes from 100 with daily growth `g(k)`.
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

/// Regimes that take turns: each symbol leads for a while, then another does.
fn data(n: usize) -> HashMap<String, Vec<Bar>> {
    let wave = |period: f64, phase: f64, drift: f64| {
        move |k: usize| {
            1.0 + drift + 0.004 * ((k as f64 / period) * std::f64::consts::TAU + phase).sin()
        }
    };
    HashMap::from([
        ("SPY".to_string(), bars(&path(n, wave(260.0, 0.0, 0.0004)))),
        ("QQQ".to_string(), bars(&path(n, wave(180.0, 1.0, 0.0005)))),
        ("IWM".to_string(), bars(&path(n, wave(150.0, 2.5, 0.0003)))),
        ("TLT".to_string(), bars(&path(n, wave(220.0, 4.0, 0.0001)))),
    ])
}

fn req(cost: f64) -> BacktestRequest {
    BacktestRequest {
        initial_cash: 100_000.0,
        benchmark: Some("SPY".into()),
        slippage_bps: cost,
        commission_bps: 0.0,
        ..Default::default()
    }
}

fn spec(cost: f64) -> SearchSpec {
    SearchSpec {
        request: req(cost),
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0),
        ],
        defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        max_sleeves: 2,
        smas: vec![0, 50],
        vix_max: vec![0.0],
        max_drawdown: 1.0,
        ..Default::default()
    }
}

fn wf(top_k: u32) -> WfSpec {
    WfSpec {
        train_days: 250,
        test_days: 100,
        anchored: false,
        top_k,
    }
}

#[test]
fn windows_tile_the_out_of_sample_bars_and_stitch_without_gaps() {
    let d = data(900);
    let r = walk_forward(&spec(5.0), &wf(1), &d).unwrap();
    // 900 bars: tests start at 250, 350, ..., 850 -> 7 windows, the last one 50 bars.
    assert_eq!(r.windows.len(), 7);
    assert_eq!(r.windows.last().unwrap().test_days, 50);
    assert_eq!(r.t.len(), r.best.equity.len());
    assert_eq!(r.t.len(), r.benchmark.len());
    assert_eq!(
        r.t.len(),
        900 - 250 + 1,
        "last training close, then every test bar"
    );
    assert!((r.best.equity[0] - 1.0).abs() < 1e-12 && (r.benchmark[0] - 1.0).abs() < 1e-12);
    assert!(r.best.equity.iter().all(|x| x.is_finite() && *x > 0.0));
    assert!(r.t.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(r.t[0], r.windows[0].train_end);
    assert_eq!(r.t[1], r.windows[0].test_start);
    assert_eq!(r.oos_start, r.windows[0].test_start);
    for w in r.windows.windows(2) {
        // Rolling: each training window ends where the previous test window ended.
        assert_eq!(w[1].train_end, w[0].test_end);
        assert!(w[1].test_start > w[0].test_end);
        assert_eq!(w[1].train_start - w[0].train_start, 100 * 86_400);
    }
    // The windows' returns compound to the stitched total: no day is lost or counted twice.
    let chained: f64 = r
        .windows
        .iter()
        .map(|w| 1.0 + w.oos_return)
        .product::<f64>()
        - 1.0;
    let total = r.best.equity.last().unwrap() / r.best.equity[0] - 1.0;
    assert!((chained - total).abs() < 1e-9, "{chained} vs {total}");
    assert!((r.best.metrics.total_return - total).abs() < 1e-9);
    let bench: f64 = r
        .windows
        .iter()
        .map(|w| 1.0 + w.benchmark_return)
        .product::<f64>()
        - 1.0;
    assert!((bench - (r.benchmark.last().unwrap() - 1.0)).abs() < 1e-9);
    // Every window has a pick from the pool and its in-sample score.
    for w in &r.windows {
        assert_ne!(w.pick, "cash");
        assert!(!w.sleeves.is_empty() && w.is_score.is_finite());
        assert!(w.top.len() == 1 && w.top[0] == w.pick);
    }
    assert_eq!(
        r.changes,
        r.windows.iter().filter(|w| w.changed).count() as u32
    );
    assert!(!r.windows[0].changed);
    let picked: u32 = r.picks.iter().map(|p| p.picks).sum();
    let held: usize = r.windows.iter().map(|w| w.sleeves.len()).sum();
    assert_eq!(picked as usize, held);
    assert!(r.top.is_none());
    // What to hold next: trained through the last close, ready to save.
    let mut latest = r.latest.clone().unwrap();
    assert!(latest.name.starts_with("WF pick"));
    assert!(latest
        .description
        .contains("Re-run the walk-forward every 100 trading days"));
    assert_eq!(r.latest_trained_to, Some(T0 + 899 * 86_400));
    assert!(r.next_run.unwrap() > r.latest_trained_to.unwrap());
    latest.validate().unwrap();
    assert!(latest.is_allocator());
}

#[test]
fn a_window_pick_never_sees_its_own_test_bars() {
    let d = data(900);
    let base = walk_forward(&spec(5.0), &wf(2), &d).unwrap();
    // Wreck every bar from the start of window 3's test on.
    let cut = base.windows[3].test_start;
    let mut bad = d.clone();
    for v in bad.values_mut() {
        for (k, b) in v.iter_mut().enumerate() {
            if b.t >= cut {
                let x = 1.0 + 0.3 * ((k as f64) * 1.7).sin();
                b.open *= x;
                b.high *= x * 1.01;
                b.low *= x * 0.99;
                b.close *= x;
                b.adj_close *= x;
            }
        }
    }
    let after = walk_forward(&spec(5.0), &wf(2), &bad).unwrap();
    for w in 0..=3 {
        let (a, b) = (&base.windows[w], &after.windows[w]);
        assert_eq!(a.pick, b.pick, "window {w}");
        assert_eq!(a.top, b.top, "window {w}");
        assert_eq!(a.is_score.to_bits(), b.is_score.to_bits(), "window {w}");
    }
    for w in 0..3 {
        assert_eq!(
            base.windows[w].oos_return.to_bits(),
            after.windows[w].oos_return.to_bits(),
            "window {w} ended before the cut"
        );
    }
    assert_ne!(
        base.windows[3].oos_return, after.windows[3].oos_return,
        "the wrecked bars do show up out of sample"
    );
}

#[test]
fn switching_pays_on_every_dollar_moved_and_drift_is_traded_back() {
    let d = data(300);
    let b = Blend {
        id: "x".into(),
        name: "x".into(),
        symbols: vec!["SPY".into()],
        nodes: regime_nodes(0, 0.0, &[], &[]),
        ..Default::default()
    };
    let f = Frame::new(&b, &req(0.0), &d).unwrap();
    let n = f.len();
    let ratios = vec![vec![1.01; n], vec![0.995; n]];
    let labels = vec!["a".to_string(), "b".to_string()];
    let mut moves: Vec<Option<Vec<f64>>> = vec![None; n];
    moves[10] = Some(vec![1.0, 0.0]);
    moves[20] = Some(vec![0.0, 1.0]);
    moves[30] = Some(vec![0.5, 0.5]);
    moves[40] = Some(vec![0.5, 0.5]);
    let cost = 25.0;
    let (c, before) = replay(&f, &ratios, &moves, &labels, 1.0, cost, 5, n);
    assert_eq!(c.equity.len(), n - 5);
    let at = |k: usize| k - 5;
    // Out of cash into a: one leg; a to b: out of a and into b, both legs pay.
    let fee = |k: usize| 1.0 - c.equity[at(k)] / before[at(k)];
    assert!((fee(10) - cost / 1e4).abs() < 1e-12);
    assert!((fee(20) - 2.0 * cost / 1e4).abs() < 1e-12);
    // Same split again after the shares drifted apart: traded back, paid, not a switch.
    assert!(fee(40) > 0.0 && fee(40) < cost / 1e4);
    assert_eq!(c.switches, 3);
    // No move, no cost: between moves the book only grows.
    assert!((c.equity[at(15)] / c.equity[at(14)] - 1.01).abs() < 1e-12);
    // Free switching changes nothing but the fees.
    let (free, _) = replay(&f, &ratios, &moves, &labels, 1.0, 0.0, 5, n);
    assert!(free.equity.last().unwrap() > c.equity.last().unwrap());
}

#[test]
fn top_k_holds_equal_shares_of_the_window_best_candidates() {
    let d = data(900);
    // Two single-strategy blends, always on: the top 2 are both, every window.
    let s = SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
        ],
        max_sleeves: 1,
        smas: vec![0],
        ..spec(0.0)
    };
    let r = walk_forward(&s, &wf(2), &d).unwrap();
    let top = r.top.as_ref().unwrap();
    assert_eq!(top.equity.len(), r.t.len());
    assert_eq!(r.tried, 2);
    let pool = prepare(&s, &d, &|_| 250).unwrap();
    let f = &pool.f;
    let k_of = |t: i64| (0..f.len()).find(|k| f.t(*k) == t).unwrap();
    for w in &r.windows {
        assert_eq!(w.top.len(), 2);
        let (a, b) = (k_of(w.test_start), k_of(w.test_end) + 1);
        let g = |i: usize| (a..b).map(|k| pool.ratios[i][k]).product::<f64>();
        let even = 0.5 * (g(0) - 1.0) + 0.5 * (g(1) - 1.0);
        assert!((w.top_k_return.unwrap() - even).abs() < 1e-9, "{w:?}");
        // The single best is one of the two, held alone.
        assert!(
            (w.oos_return - (g(0) - 1.0)).abs() < 1e-9
                || (w.oos_return - (g(1) - 1.0)).abs() < 1e-9,
            "{w:?}"
        );
    }
    assert!(r
        .notes
        .iter()
        .any(|x| x.starts_with("Top 2 in equal shares")));
    // Both strategies are in every window's top 2.
    assert!(r.picks.iter().all(|p| p.in_top_k == r.windows.len() as u32));
}

#[test]
fn too_little_history_and_anchored_windows() {
    let d = data(200);
    assert!(walk_forward(&spec(5.0), &wf(1), &d)
        .unwrap_err()
        .contains("training days"));
    let d = data(700);
    let r = walk_forward(
        &spec(5.0),
        &WfSpec {
            anchored: true,
            ..wf(1)
        },
        &d,
    )
    .unwrap();
    assert!(r.windows.iter().all(|w| w.train_start == T0));
    assert!(r.anchored);
    assert!(r.notes[0].contains("anchored"));
}
