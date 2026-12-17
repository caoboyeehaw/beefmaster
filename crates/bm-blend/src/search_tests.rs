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
    assert_eq!(
        pool.len(),
        42,
        "18 before round 5, plus 10, plus 7 guarded twins, plus 7 crash-aware"
    );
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
    for id in CRASH_AWARE {
        assert!(pool.iter().any(|s| s.strategy == id), "{id} missing");
    }
    // Seven families to balance across (round 12's leveraged risk parity adds allocation).
    let mut fams: Vec<&str> = pool.iter().map(|s| family(&s.strategy)).collect();
    fams.sort_unstable();
    fams.dedup();
    assert_eq!(fams.len(), 7, "{fams:?}");
}

#[test]
fn aggressive_pool_holds_a_guarded_twin_of_every_guardable_member_after_the_old_entries() {
    let pool = aggressive_pool();
    let cat = bm_backtest::catalog();
    let has_guard = |id: &str| {
        cat.iter()
            .find(|i| i.id == id)
            .is_some_and(|i| i.params.iter().any(|p| p.key == "guard"))
    };
    let (old, rest) = pool.split_at(28);
    let (twins, crash) = rest.split_at(GUARDED.len());
    // The old 28 keep their order and defaults: nothing guarded among them.
    assert_eq!(old[0].strategy, "levered_trend");
    assert_eq!(old[27].strategy, "trend_call_overlay");
    assert!(old.iter().all(|s| !s.params.contains_key("guard")));
    // Every old member whose catalog entry takes `guard` has a twin at guard 1, and only those.
    let want: Vec<&SleeveSpec> = old.iter().filter(|s| has_guard(&s.strategy)).collect();
    assert_eq!(want.len(), GUARDED.len(), "{want:?}");
    assert_eq!(twins.len(), want.len());
    for (t, o) in twins.iter().zip(&want) {
        assert!(GUARDED.contains(&t.strategy.as_str()));
        assert_eq!(t.params.get("guard"), Some(&1.0), "{}", t.label());
        let mut plain = t.clone();
        plain.params.remove("guard");
        assert_eq!(plain.key(), o.key(), "a twin differs only in its guard");
        assert!(t.label().contains("guard=1"), "{}", t.label());
    }
    // Round 12: the crash-aware strategies come last, on their defaults, after the twins (the
    // first 35 entries unchanged), and none takes the guard (their crash control is built in).
    let ids: Vec<&str> = crash.iter().map(|s| s.strategy.as_str()).collect();
    assert_eq!(ids, CRASH_AWARE);
    for s in crash {
        assert!(s.symbols.is_empty() && s.params.is_empty(), "{}", s.label());
        assert!(!has_guard(&s.strategy), "{}", s.strategy);
    }
    assert_eq!(
        bm_backtest::catalog()
            .iter()
            .find(|i| i.id == "itm_leaps_trend")
            .map(|i| i.category),
        Some(bm_backtest::StrategyCategory::Options),
        "the one option rule: calls only (no puts, checked above)"
    );
    // Daily reversal and gap-and-go take the guard too but are not in the pool.
    for id in ["daily_reversal", "gap_go"] {
        assert!(has_guard(id) && !pool.iter().any(|s| s.strategy == id));
    }
    // Three at a time the wider pool is sampled to the cap, singles and pairs kept.
    assert_eq!(n_subsets(35, 3), 7_175);
    let sets = capped_subsets(35, 3, MAX_SETS);
    assert_eq!(sets.len(), MAX_SETS);
    assert_eq!(sets.iter().filter(|s| s.len() == 1).count(), 35);
    assert_eq!(sets.iter().filter(|s| s.len() == 2).count(), 595);
    // Every guarded twin appears in some sampled set of three.
    for k in 28..35 {
        assert!(sets.iter().any(|s| s.len() == 3 && s.contains(&k)), "{k}");
    }
    // Round 12's pool of 42 (the crash-aware seven appended): still 4,096 sets, every single
    // and pair kept, each crash-aware member in some sampled three.
    assert_eq!(aggressive_pool().len(), 42);
    assert_eq!(n_subsets(42, 3), 12_383);
    let sets = capped_subsets(42, 3, MAX_SETS);
    assert_eq!(sets.len(), MAX_SETS);
    assert_eq!(sets.iter().filter(|s| s.len() == 1).count(), 42);
    assert_eq!(sets.iter().filter(|s| s.len() == 2).count(), 861);
    for k in 35..42 {
        assert!(sets.iter().any(|s| s.len() == 3 && s.contains(&k)), "{k}");
    }
}

#[test]
fn strategy_sets_are_capped_deterministically_and_keep_every_single_and_pair() {
    for (n, k) in [(5, 3), (18, 3), (18, 4), (10, 1)] {
        assert_eq!(n_subsets(n, k), subsets(n, k).len(), "{n} choose 1..={k}");
    }
    // The old 18-strategy pool fits under the cap even four at a time: nothing changes for it.
    assert_eq!(capped_subsets(18, 4, MAX_SETS), subsets(18, 4));
    // The round-5 pool of 28 three at a time fits; four at a time is sampled.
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
            band: None,
        }),
        guard: None,
        fallback: None,
        family,
        caps: None,
        exposure: Vec::new(),
        lever: None,
        members: None,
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

#[test]
fn defensive_pool_is_diversifying_no_put_catalog_strategies_and_the_core_balances_families() {
    let pool = defensive_pool();
    assert_eq!(pool.len(), 9);
    let cat = bm_backtest::catalog();
    for id in [
        "dual_momentum",
        "bond_trend_rotation",
        "gold_commodity_trend",
        "managed_futures_trend",
        "credit_curve_switch",
        "diversified_dual_momentum",
        "defensive_sector_rotation",
        "vaa_breadth",
        "risk_parity",
    ] {
        assert!(pool.iter().any(|s| s.strategy == id), "{id} missing");
    }
    for s in &pool {
        assert!(!uses_puts(&s.strategy), "{} trades puts", s.strategy);
        assert!(cat.iter().any(|i| i.id == s.strategy), "{}", s.strategy);
        let mut c = s.clone();
        c.check().unwrap_or_else(|e| panic!("{}: {e}", s.label()));
    }
    // The core: at most MAX_CORE, one family at a time, each family the same part of the share.
    let core = core_sleeves(&pool, 0.6);
    assert_eq!(core.len(), MAX_CORE);
    assert!(core
        .iter()
        .all(|s| s.strategy != "defensive_sector_rotation"));
    assert!((core.iter().map(|s| s.weight).sum::<f64>() - 0.6).abs() < 1e-12);
    let fam: Vec<&'static str> = core.iter().map(|s| family(&s.strategy)).collect();
    let w: Vec<f64> = core.iter().map(|s| s.weight).collect();
    let parts = by_family(&fam, &w);
    assert_eq!(parts.len(), 4, "{parts:?}");
    assert!(
        parts.iter().all(|(_, x)| (x - 0.15).abs() < 1e-12),
        "{parts:?}"
    );
}

#[test]
fn risk_off_sides_and_set_side_pairs_stay_under_the_cap_deterministically() {
    assert_eq!(off_sides(9, 1).len(), 9);
    // 9 singles, then 36 pairs and 84 triples each equal and inverse vol.
    let sides = off_sides(9, 3);
    assert_eq!(sides.len(), 9 + 2 * (36 + 84));
    assert!(sides[..9].iter().all(|x| x.set.len() == 1 && !x.inv_vol));
    assert!(sides[9].set.len() == 2 && !sides[9].inv_vol && sides[10].inv_vol);
    let off_lens: Vec<usize> = std::iter::once(0)
        .chain(sides.iter().map(|x| x.set.len()))
        .collect();
    // The round-9 pool (35 with the guarded twins), three at a time and sampled to 4,096 sets,
    // against cash and 249 sides.
    let sets = capped_subsets(35, 3, MAX_SETS);
    let set_lens: Vec<usize> = sets.iter().map(Vec::len).collect();
    let kept = capped_pairs(&set_lens, &off_lens, MAX_PAIRS);
    let total: usize = kept.iter().map(Vec::len).sum();
    assert_eq!(total, MAX_PAIRS);
    assert_eq!(
        kept,
        capped_pairs(&set_lens, &off_lens, MAX_PAIRS),
        "deterministic"
    );
    // Every one- or two-strategy set meets cash and each single defensive strategy.
    for (l, k) in set_lens.iter().zip(&kept) {
        if *l <= 2 {
            assert!((0..10).all(|j| k.contains(&j)), "{k:?}");
        }
    }
    assert!(kept.iter().flatten().any(|&j| off_lens[j] == 3));
    // Round 12's pool of 42: 903 ones and twos against cash and nine single defensives would
    // be 9,030 pairs, past the cap, so only singles with each of those and twos with cash are
    // always kept (1,281) and the rest sampled: still exactly the cap, some threes included.
    for sides in [off_lens.clone(), (0..10).map(|j| j.min(1)).collect()] {
        let sets = capped_subsets(42, 3, MAX_SETS);
        let set_lens: Vec<usize> = sets.iter().map(Vec::len).collect();
        let kept = capped_pairs(&set_lens, &sides, MAX_PAIRS);
        let total: usize = kept.iter().map(Vec::len).sum();
        assert_eq!(total, MAX_PAIRS);
        assert_eq!(kept, capped_pairs(&set_lens, &sides, MAX_PAIRS));
        for (l, k) in set_lens.iter().zip(&kept) {
            match l {
                1 => assert!((0..10).all(|j| k.contains(&j)), "{k:?}"),
                2 => assert!(k.contains(&0), "{k:?}"),
                _ => {}
            }
        }
        assert!(set_lens
            .iter()
            .zip(&kept)
            .any(|(l, k)| *l == 3 && !k.is_empty()));
    }
    // With one defensive strategy the old capped search keeps every pair it had.
    let old = capped_subsets(28, 4, MAX_SETS);
    let old_lens: Vec<usize> = old.iter().map(Vec::len).collect();
    let kept = capped_pairs(&old_lens, &[0, 1], MAX_PAIRS);
    assert!(kept.iter().all(|k| k == &[0, 1]));
}

/// SPY up, down hard (risk off under a 50-day average), then up again; strategies to hold.
fn regime_data(n: usize) -> HashMap<String, Vec<Bar>> {
    HashMap::from([
        (
            "SPY".to_string(),
            bars(&path(n, |k| match k {
                0..=199 => 1.001,
                200..=279 => 0.996,
                _ => 1.0015,
            })),
        ),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0006))),
        (
            "TQQQ".to_string(),
            bars(&path(n, |k| if k % 2 == 0 { 1.03 } else { 0.972 })),
        ),
        (
            "TLT".to_string(),
            bars(&path(n, |k| if k % 3 == 0 { 1.004 } else { 0.999 })),
        ),
        ("IEF".to_string(), bars(&path(n, |_| 1.0002))),
        (
            "GLD".to_string(),
            bars(&path(n, |k| 1.0 + 0.004 * ((k as f64) / 9.0).sin())),
        ),
    ])
}

fn regime_spec() -> SearchSpec {
    SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 1.0),
        ],
        defensive: vec![
            SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["IEF"], &[], 1.0),
            SleeveSpec::new(
                "golden_cross",
                &["GLD"],
                &[("fast", 20.0), ("slow", 60.0)],
                1.0,
            ),
        ],
        smas: vec![50],
        vix_max: vec![0.0],
        max_sleeves: 2,
        top: 200,
        max_drawdown: 1.0,
        ..Default::default()
    }
}

/// Sum of the shares in `w` of the sleeves of `b` whose symbol is one of `syms`.
fn share_of(sleeves: &[SleeveSpec], w: &[f64], syms: &[&str]) -> f64 {
    sleeves
        .iter()
        .zip(w)
        .filter(|(s, _)| s.symbols.iter().any(|x| syms.contains(&x.as_str())))
        .map(|(_, x)| x)
        .sum()
}

#[test]
fn search_tries_multi_strategy_risk_off_sides_and_holds_them_when_the_regime_flips() {
    let d = regime_data(500);
    let one = run(&regime_spec(), &d).unwrap();
    assert!(one.skipped.is_empty(), "{:?}", one.skipped);
    // 3 risk-on sets x (cash + 3 single defensives), one rule.
    assert_eq!(one.tried, 12);
    let spec = SearchSpec {
        max_defensive: 3,
        ..regime_spec()
    };
    let r = run(&spec, &d).unwrap();
    // Cash, 3 singles, 3 pairs and 1 triple in equal and inverse-vol shares: 12 sides.
    assert_eq!(r.tried, 3 * 12);
    assert!(r.notes.iter().any(|x| x.contains("11 sides of up to 3")));
    let c = r
        .candidates
        .iter()
        .find(|c| {
            c.blend.description.contains(" + SMA crossover")
                && c.blend.description.contains("(inverse vol).")
        })
        .unwrap_or_else(|| {
            let d: Vec<&str> = r
                .candidates
                .iter()
                .map(|c| c.blend.description.as_str())
                .collect();
            panic!("an inverse-vol risk-off side: {d:#?}")
        });
    let mut b = c.blend.clone();
    b.id = "div-off".into();
    b.validate().unwrap();
    let off = b
        .all_nodes()
        .into_iter()
        .find_map(|n| match n {
            crate::Node::Allocate {
                id,
                sleeves,
                weighting,
                ..
            } if id == "off" => Some((sleeves.clone(), weighting.clone())),
            _ => None,
        })
        .expect("a risk-off ALLOCATE");
    assert!(off.0.len() >= 2, "{:?}", off.0);
    assert_eq!(off.1.map(|w| w.mode), Some(WeightMode::InverseVol));
    // The saved blend runs as the search ran it, and holds the risk-off side once SPY breaks.
    let run_b = crate::alloc::run(&b, &spec.request, &d).unwrap();
    let total = run_b.sim.combined.equity.last().unwrap() / run_b.sim.combined.equity[0] - 1.0;
    assert!(
        (total - c.full.total_return).abs() < 1e-9,
        "{total} vs {}",
        c.full.total_return
    );
    let sl = &run_b.sleeves;
    let flip = run_b
        .sim
        .sets
        .iter()
        .find(|(k, _)| *k > 200 && *k < 300)
        .expect("a switch in the sell-off");
    let defensive = share_of(sl, &flip.1, &["TLT", "IEF", "GLD"]);
    let risky = share_of(sl, &flip.1, &["QQQ", "TQQQ"]);
    assert!((defensive - 1.0).abs() < 1e-9 && risky == 0.0, "{flip:?}");
    let held: Vec<f64> = flip.1.iter().copied().filter(|x| *x > 0.0).collect();
    assert!(held.len() >= 2, "{flip:?}");
    assert!(run_b
        .sim
        .sets
        .iter()
        .any(|(k, w)| *k > 300 && share_of(sl, w, &["QQQ", "TQQQ"]) > 0.99));
}

#[test]
fn core_and_satellite_keeps_the_core_share_at_every_rebalance() {
    let d = regime_data(500);
    let spec = SearchSpec {
        core_shares: vec![0.6, 0.6, 2.0],
        ..regime_spec()
    };
    let r = run(&spec, &d).unwrap();
    // 12 plain picks, then each set with the core share 60% (and 90%, clamped), risk off to
    // cash or the core: 3 sets x 2 shares x 2.
    assert_eq!(r.tried, 12 + 3 * 2 * 2);
    assert!(r.notes.iter().any(|x| x.contains("60%, 90% of the money")));
    for (needle, off_core) in [("the core only (60%)", 0.6), ("in the core.", 1.0)] {
        let c = r
            .candidates
            .iter()
            .find(|c| c.blend.name.contains("(core 60%)") && c.blend.description.contains(needle))
            .unwrap_or_else(|| panic!("a core pick with {needle}"));
        let mut b = c.blend.clone();
        b.id = "core".into();
        b.validate().unwrap();
        let run_b = crate::alloc::run(&b, &spec.request, &d).unwrap();
        let total = run_b.sim.combined.equity.last().unwrap() / run_b.sim.combined.equity[0] - 1.0;
        assert!((total - c.full.total_return).abs() < 1e-9, "{}", b.name);
        assert!(run_b.sim.rebalances > 0, "monthly rebalances");
        let sl = &run_b.sleeves;
        let (mut on, mut off) = (0, 0);
        for (k, w) in &run_b.sim.sets {
            let core = share_of(sl, w, &["TLT", "IEF", "GLD"]);
            let sat = share_of(sl, w, &["QQQ", "TQQQ"]);
            if sat > 0.0 {
                on += 1;
                assert!(
                    (core - 0.6).abs() < 1e-9 && (sat - 0.4).abs() < 1e-9,
                    "{k}: {w:?}"
                );
                // Inside the core each family holds the same part: GLD (trend) half.
                assert!((share_of(sl, w, &["GLD"]) - 0.3).abs() < 1e-9, "{k}: {w:?}");
            } else {
                off += 1;
                assert!((core - off_core).abs() < 1e-9, "{k}: {w:?}");
            }
        }
        assert!(on > 1 && off > 1, "{on} risk-on and {off} risk-off sets");
    }
}

#[test]
fn every_risk_off_side_and_core_candidate_saves_valid_and_backtests_as_searched() {
    let d = regime_data(400);
    let spec = SearchSpec {
        max_defensive: 2,
        core_shares: vec![0.5],
        three_state: true,
        caps: Some(Caps {
            max_per_symbol: 0.45,
            max_per_sector: 1.0,
        }),
        ..regime_spec()
    };
    let r = run(&spec, &d).unwrap();
    // Rules: SMA 50 and three-state. Sides: cash, 3 singles, 3 pairs x 2 = 10; core: 2 x 1
    // share. Each capped and not: 3 sets x 2 rules x (10 + 2) x 2.
    assert_eq!(r.tried, 3 * 2 * 12 * 2);
    assert_eq!(r.candidates.len(), r.tried as usize);
    for c in &r.candidates {
        let mut b = c.blend.clone();
        b.id = "x".into();
        b.validate()
            .unwrap_or_else(|e| panic!("{}: {e}", c.blend.name));
        let bt = crate::alloc::backtest(&b, &spec.request, &d).unwrap();
        assert!(
            (bt.metrics.total_return - c.full.total_return).abs() < 1e-9,
            "{}: {} vs {}",
            b.name,
            bt.metrics.total_return,
            c.full.total_return
        );
    }
}

/// A deterministic wiggle in (-1, 1).
fn wiggle(k: usize, salt: u64) -> f64 {
    let mut x = (k as u64 + 1).wrapping_mul(6_364_136_223_846_793_005) ^ salt;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x % 20_001) as f64 / 10_000.0 - 1.0
}

#[test]
fn dedup_drops_near_copies_from_in_sample_bars_only() {
    let n = 400;
    let qqq = |k: usize| 1.0005 + 0.015 * wiggle(k, 1);
    let data = |late: bool| {
        HashMap::from([
            ("SPY".to_string(), bars(&path(n, |_| 1.0004))),
            ("QQQ".to_string(), bars(&path(n, qqq))),
            (
                "QQQX".to_string(),
                // A near-copy of QQQ; with `late`, its own series after bar 300 (after the split).
                bars(&path(n, |k| {
                    if late && k > 300 {
                        1.0 + 0.02 * wiggle(k, 9)
                    } else {
                        qqq(k) + 0.001 * wiggle(k, 7)
                    }
                })),
            ),
            (
                "IWM".to_string(),
                bars(&path(n, |k| 1.0004 + 0.012 * wiggle(k, 2))),
            ),
            ("TLT".to_string(), bars(&path(n, |_| 1.0001))),
        ])
    };
    let base = SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["QQQX"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
        ],
        defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        smas: vec![0, 100],
        vix_max: vec![0.0],
        max_sleeves: 3,
        top: 50,
        max_drawdown: 1.0,
        ..Default::default()
    };
    // Off by default, and not written when off.
    assert_eq!(SearchSpec::default().dedup_corr, None);
    assert!(!serde_json::to_string(&base).unwrap().contains("dedup_corr"));
    let plain = run(&base, &data(false)).unwrap();
    assert!(!plain.notes.iter().any(|x| x.contains("near-duplicate")));
    let spec = SearchSpec {
        dedup_corr: Some(crate::cluster::CLUSTER_CORR),
        ..base.clone()
    };
    let d = data(false);
    let r = run(&spec, &d).unwrap();
    // QQQ and QQQX are one bet: one of them is dropped, so fewer sets are tried.
    assert!(r.tried < plain.tried, "{} vs {}", r.tried, plain.tried);
    assert_eq!(r.sleeves.len(), plain.sleeves.len() - 1);
    let note = r
        .notes
        .iter()
        .find(|x| x.contains("near-duplicate"))
        .expect("a dedup note");
    assert!(note.contains("1 near-duplicate"), "{note}");
    // The kept member is the copy with the higher in-sample Sharpe.
    let split = |m: usize| ((m as f64) * 0.7) as usize;
    let pool = prepare(&spec, &d, &split).unwrap();
    let all = prepare(&base, &d, &split).unwrap();
    let sharpe = |label: &str| {
        all.all
            .iter()
            .find(|x| x.sleeve.label() == label)
            .map(|x| x.stat.is.sharpe)
            .unwrap()
    };
    let q = SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0).label();
    let qx = SleeveSpec::new("buy_hold", &["QQQX"], &[], 1.0).label();
    let kept = if sharpe(&q) >= sharpe(&qx) { &q } else { &qx };
    assert_eq!(pool.n_on, 2);
    assert!(pool.all.iter().any(|x| &x.sleeve.label() == kept));
    // No look-ahead: QQQX parting ways with QQQ after the split changes nothing dropped.
    let later = prepare(&spec, &data(true), &split).unwrap();
    assert_eq!(later.merged, pool.merged);
    // Without copies nothing is dropped, and the note says so.
    let apart = SearchSpec {
        candidates: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
        ],
        ..spec
    };
    let s = run(&apart, &d).unwrap();
    assert_eq!(s.sleeves.len(), 3);
    assert!(s.notes.iter().any(|x| x.contains("none were found")));
}
