//! The search's pool, its capped strategy sets and the family weighting. Synthetic bars only:
//! no number here is a result.

use super::*;
use crate::alloc::{node_weights, NodePlan};
use crate::{family, family_shares};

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

/// Total share of each family in `w` (sleeve i in family `fam[i]`), by family name.
fn by_family(fam: &[&'static str], w: &[f64]) -> Vec<(&'static str, f64)> {
    let mut out: Vec<(&'static str, f64)> = Vec::new();
    for (f, x) in fam.iter().zip(w) {
        if *x <= 0.0 {
            continue;
        }
        match out.iter_mut().find(|(g, _)| g == f) {
            Some(e) => e.1 += x,
            None => out.push((f, *x)),
        }
    }
    out
}

#[test]
fn aggressive_pool_has_the_round_3_no_put_strategies_and_no_puts() {
    let pool = aggressive_pool();
    assert_eq!(pool.len(), 28, "18 before round 5, plus 10");
    let cat = bm_backtest::catalog();
    let mut keys = std::collections::HashSet::new();
    for s in &pool {
        assert!(!uses_puts(&s.strategy), "{} trades puts", s.strategy);
        assert!(
            cat.iter().any(|i| i.id == s.strategy),
            "{} not in the catalog",
            s.strategy
        );
        assert_ne!(family(&s.strategy), "other", "{} has no family", s.strategy);
        assert!(keys.insert(s.key()), "{} twice", s.label());
        let mut c = s.clone();
        c.check().unwrap_or_else(|e| panic!("{}: {e}", s.label()));
    }
    for id in [
        "lev_rotation",
        "lev_dual_momentum",
        "high52_breakout_atr",
        "lev_dip_buyer",
        "sector_momentum_crash",
        "accel_momentum",
        "lev_seasonal",
        "iv_rank_covered_call",
        "momentum_overwrite",
        "trend_call_overlay",
    ] {
        assert!(pool.iter().any(|s| s.strategy == id), "{id} missing");
    }
    // Six families to balance across.
    let mut fams: Vec<&str> = pool.iter().map(|s| family(&s.strategy)).collect();
    fams.sort_unstable();
    fams.dedup();
    assert_eq!(fams.len(), 6, "{fams:?}");
}

#[test]
fn strategy_sets_are_capped_deterministically_and_keep_every_single_and_pair() {
    for (n, k) in [(5, 3), (18, 3), (18, 4), (10, 1)] {
        assert_eq!(n_subsets(n, k), subsets(n, k).len(), "{n} choose 1..={k}");
    }
    // The old 18-strategy pool fits under the cap even four at a time: nothing changes for it.
    assert_eq!(capped_subsets(18, 4, MAX_SETS), subsets(18, 4));
    // 28 three at a time (the default) still fits; four at a time is sampled.
    assert_eq!(n_subsets(28, 3), 3_682);
    assert!(n_subsets(28, 3) <= MAX_SETS);
    assert_eq!(n_subsets(28, 4), 24_157);
    let sets = capped_subsets(28, 4, MAX_SETS);
    assert_eq!(sets.len(), MAX_SETS);
    assert_eq!(sets, capped_subsets(28, 4, MAX_SETS), "deterministic");
    assert_eq!(sets.iter().filter(|s| s.len() == 1).count(), 28);
    assert_eq!(sets.iter().filter(|s| s.len() == 2).count(), 378);
    assert!(sets.iter().any(|s| s.len() == 3) && sets.iter().any(|s| s.len() == 4));
    let mut uniq = sets.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(uniq.len(), sets.len(), "no set twice");
}

#[test]
fn family_shares_give_each_family_an_equal_part_summing_to_one() {
    let ids = [
        "levered_trend",
        "kama_trend",
        "lev_dual_momentum",
        "xs_momentum",
        "covered_call",
        "trend_call_overlay",
    ];
    let w = family_shares(&ids);
    let fam: Vec<&'static str> = ids.iter().map(|s| family(s)).collect();
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12, "{w:?}");
    let parts = by_family(&fam, &w);
    assert_eq!(parts.len(), 3, "trend, momentum, calls: {parts:?}");
    for (f, x) in &parts {
        assert!((x - 1.0 / 3.0).abs() < 1e-12, "{f}: {x}");
    }
    // Inside a family the part is split evenly.
    assert!((w[0] - 1.0 / 9.0).abs() < 1e-12 && (w[3] - 1.0 / 3.0).abs() < 1e-12);
    assert!((w[4] - 1.0 / 6.0).abs() < 1e-12);
    assert!(family_shares(&[]).is_empty());
}

#[test]
fn family_weighting_splits_a_nodes_total_equally_per_family() {
    // Sleeves: two trend (one rising, one falling), one momentum, one calls, one not held.
    let n = 12;
    let ratios = vec![
        vec![1.01; n],
        vec![0.99; n],
        vec![1.0; n],
        vec![1.002; n],
        vec![1.05; n],
    ];
    let fam = vec!["trend", "trend", "momentum", "calls", "mean reversion"];
    let base = [0.2, 0.2, 0.2, 0.2, 0.0];
    let node = |tilt: f64, family: Vec<&'static str>| NodePlan {
        id: "on".into(),
        base: base.to_vec(),
        weighting: Some(Weighting {
            mode: WeightMode::Family,
            lookback: 5,
            rebalance: Cadence::Monthly,
            tilt,
        }),
        guard: None,
        fallback: None,
        family,
        caps: None,
        exposure: Vec::new(),
    };
    let total = 0.8;
    let sum = |w: &[f64]| w.iter().sum::<f64>();

    // Plain: each of the three held families gets a third of the total, even inside.
    let w = node_weights(&node(0.0, fam.clone()), &ratios, 10);
    assert!((sum(&w) - total).abs() < 1e-12, "{w:?}");
    assert_eq!(w[4], 0.0, "not held stays out");
    for (f, x) in by_family(&fam, &w) {
        assert!((x - total / 3.0).abs() < 1e-12, "{f}: {x}");
    }
    assert!((w[0] - w[1]).abs() < 1e-12);

    // Tilted: the rising trend sleeve leads inside its family; families still equal.
    let t = node_weights(&node(2.0, fam.clone()), &ratios, 10);
    assert!((sum(&t) - total).abs() < 1e-12, "{t:?}");
    for (f, x) in by_family(&fam, &t) {
        assert!((x - total / 3.0).abs() < 1e-12, "{f}: {x}");
    }
    assert!(t[0] > t[1] && t[1] > 0.0, "{t:?}");
    // Too little history: even inside the family.
    let early = node_weights(&node(2.0, fam.clone()), &ratios, 3);
    assert!((early[0] - early[1]).abs() < 1e-12);
    // A family whose strategies are all floored keeps its part, split evenly.
    let losers = vec![vec![0.8; n]; 5];
    let fl = node_weights(&node(10.0, fam.clone()), &losers, 10);
    assert!((sum(&fl) - total).abs() < 1e-12, "{fl:?}");
    assert!((fl[0] - total / 6.0).abs() < 1e-12);
    // No family map: every sleeve its own family, which is equal shares.
    let own = node_weights(&node(0.0, Vec::new()), &ratios, 10);
    assert!(own[..4].iter().all(|x| (x - 0.2).abs() < 1e-12), "{own:?}");
}

#[test]
fn search_tries_family_weights_where_they_differ_and_the_blend_backtests_alike() {
    let n = 500;
    let d = HashMap::from([
        ("SPY".to_string(), bars(&path(n, |_| 1.0008))),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0005))),
        (
            "TQQQ".to_string(),
            bars(&path(n, |k| if k % 2 == 0 { 1.04 } else { 0.958 })),
        ),
        ("TLT".to_string(), bars(&path(n, |_| 1.0001))),
    ]);
    let base = SearchSpec {
        // Two `allocation` strategies and one `trend`.
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 1.0),
            SleeveSpec::new(
                "golden_cross",
                &["QQQ"],
                &[("fast", 20.0), ("slow", 60.0)],
                1.0,
            ),
        ],
        defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        smas: vec![0],
        vix_max: vec![0.0],
        max_sleeves: 3,
        top: 50,
        max_drawdown: 1.0,
        ..Default::default()
    };
    let plain = run(&base, &d).unwrap();
    let spec = SearchSpec {
        weightings: vec![WeightMode::Equal, WeightMode::Family],
        ..base
    };
    let r = run(&spec, &d).unwrap();
    // Pairs are one family or one strategy per family (same as equal): only the three-set.
    assert_eq!(r.tried, plain.tried + 1);
    assert!(r.notes.iter().any(|x| x.contains("Family weights")));
    let c = r
        .candidates
        .iter()
        .find(|c| c.blend.name.contains("(family)"))
        .expect("a family candidate");
    let mut b = c.blend.clone();
    b.id = "fam".into();
    b.validate().unwrap();
    assert!(
        b.description.contains("equal per strategy family"),
        "{}",
        b.description
    );
    // The saved shares are family-balanced: half to trend, a quarter to each buy-and-hold.
    let on = match &b.nodes[0] {
        crate::Node::Allocate { sleeves, .. } => sleeves.clone(),
        other => panic!("risk-on is an ALLOCATE: {other:?}"),
    };
    let w: Vec<f64> = on.iter().map(|s| s.weight).collect();
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12, "{w:?}");
    let gc = on.iter().find(|s| s.strategy == "golden_cross").unwrap();
    assert!((gc.weight - 0.5).abs() < 1e-12, "{w:?}");
    // The saved candidate's backtest is the search's own run of it.
    let bt = crate::alloc::backtest(&b, &spec.request, &d).unwrap();
    assert!(
        (bt.metrics.total_return - c.full.total_return).abs() < 1e-9,
        "{} vs {}",
        bt.metrics.total_return,
        c.full.total_return
    );
}
