//! Round 17's turnover options: the switch confirmation (`confirm_days` on an ALLOCATE,
//! `confirm_days` / `reentry_days` on a [`RegimeSpec`]) and the no-trade band on rebalances
//! ([`Weighting::band`]). Synthetic bars only: no number here is a result.

use super::*;
use crate::{Cadence, WeightMode, Weighting, MAX_CONFIRM_DAYS};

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

/// SPY whipsaws around its 20-day average (two days up, two down, with a slow swing between
/// longer up and down stretches), QQQ and TLT steady, TQQQ wild.
fn whipsaw(n: usize) -> HashMap<String, Vec<Bar>> {
    let spy = path(n, |k| {
        let drift = if (k / 60) % 2 == 0 { 1.002 } else { 0.998 };
        drift * if k % 4 < 2 { 1.01 } else { 0.99 }
    });
    HashMap::from([
        ("SPY".to_string(), bars(&spy)),
        ("QQQ".to_string(), bars(&path(n, |_| 1.0005))),
        ("TLT".to_string(), bars(&path(n, |_| 1.0001))),
        (
            "TQQQ".to_string(),
            bars(&path(n, |k| if k % 2 == 0 { 1.04 } else { 0.958 })),
        ),
    ])
}

fn spec(confirm: u32, reentry: u32) -> RegimeSpec {
    RegimeSpec {
        name: "Whipsaw".into(),
        regime: "SPY".into(),
        sma: 20,
        vix_max: 0.0,
        risk_on: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0)],
        risk_off: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
        confirm_days: confirm,
        reentry_days: reentry,
        ..Default::default()
    }
}

/// Sum of the target changes of the allocator's moves (shares moved, ignoring drift).
fn moved(r: &Run) -> f64 {
    let mut v = 0.0;
    let mut prev: Vec<f64> = vec![0.0; r.sleeves.len()];
    for (_, w) in &r.sim.sets {
        v += w.iter().zip(&prev).map(|(a, b)| (a - b).abs()).sum::<f64>();
        prev = w.clone();
    }
    v
}

#[test]
fn defaults_leave_template_json_and_runs_unchanged() {
    // Unset, the new fields stay out of the JSON (saved blends and templates hash the same) and
    // old JSON loads them as unset.
    let b = spec(0, 0).blend().unwrap();
    let json = serde_json::to_string(&b).unwrap();
    assert!(
        !json.contains("confirm_days") && !json.contains("band"),
        "{json}"
    );
    let w: Weighting =
        serde_json::from_str(r#"{"mode":"fixed","lookback":63,"rebalance":"monthly","tilt":0}"#)
            .unwrap();
    assert_eq!((w.band, w.band()), (None, 0.0));
    let s: RegimeSpec = serde_json::from_str(r#"{"name":"r","sma":100,"risk_on":[]}"#).unwrap();
    assert_eq!(
        (s.confirm_days, s.reentry_days, s.rebalance_band),
        (0, 0, 0.0)
    );
    // 0 and 1 both mean "at the first close": the same run as before.
    let d = whipsaw(400);
    let base = run(&b, &req(), &d).unwrap();
    for (c, e) in [(1, 0), (0, 1), (1, 1)] {
        let r = run(&spec(c, e).blend().unwrap(), &req(), &d).unwrap();
        assert_eq!(r.plan.choices, base.plan.choices, "{c} {e}");
        assert_eq!(r.sim.combined.equity, base.sim.combined.equity, "{c} {e}");
        assert_eq!(r.sim.sets, base.sim.sets, "{c} {e}");
    }
    // A band of 0 is the same as none.
    let mut fixed = spec(0, 0);
    fixed.weighting = Some(Weighting {
        mode: WeightMode::Fixed,
        lookback: 63,
        rebalance: Cadence::Monthly,
        tilt: 0.0,
        band: None,
    });
    let mut zero = fixed.clone();
    zero.weighting.as_mut().unwrap().band = Some(0.0);
    let (a, z) = (
        run(&fixed.blend().unwrap(), &req(), &d).unwrap(),
        run(&zero.blend().unwrap(), &req(), &d).unwrap(),
    );
    assert_eq!(a.sim.combined.equity, z.sim.combined.equity);
    assert_eq!(a.sim.rebalances, z.sim.rebalances);
}

#[test]
fn spec_settings_reach_the_nodes_and_are_checked() {
    let mut s = spec(0, 5);
    s.rebalance_band = 0.05;
    s.weighting = Some(Weighting {
        mode: WeightMode::Equal,
        rebalance: Cadence::Monthly,
        ..Default::default()
    });
    let b = s.blend().unwrap();
    let mut seen = Vec::new();
    for n in b.all_nodes() {
        if let Node::Allocate {
            id,
            confirm_days,
            weighting,
            ..
        } = n
        {
            seen.push((
                id.clone(),
                *confirm_days,
                weighting.as_ref().and_then(|w| w.band),
            ));
        }
    }
    assert_eq!(
        seen,
        [
            ("on".to_string(), None, Some(0.05)),
            ("off".to_string(), Some(5), None)
        ]
    );
    assert!(b.is_dynamic());
    let text = crate::render(&b);
    assert!(text.contains("5 closes in a row"), "{text}");
    assert!(text.contains("over 5 points off"), "{text}");
    // Every node confirms with confirm_days; the larger of the two wins on risk-off.
    let b = spec(3, 7).blend().unwrap();
    let c: Vec<Option<u32>> = b
        .all_nodes()
        .iter()
        .filter_map(|n| match n {
            Node::Allocate { confirm_days, .. } => Some(*confirm_days),
            _ => None,
        })
        .collect();
    assert_eq!(c, [Some(3), Some(7)]);
    let mut bad = spec(0, 0);
    bad.confirm_days = MAX_CONFIRM_DAYS + 1;
    assert!(bad.blend().is_err());
    let mut bad = spec(0, 0);
    bad.rebalance_band = 0.6;
    bad.weighting = Some(Weighting::default());
    assert!(bad.blend().is_err());
}

#[test]
fn confirmation_cuts_whipsaw_switches_and_reentry_keeps_exits_fast() {
    let d = whipsaw(600);
    let raw = run(&spec(0, 0).blend().unwrap(), &req(), &d).unwrap();
    let both = run(&spec(5, 0).blend().unwrap(), &req(), &d).unwrap();
    let back = run(&spec(0, 5).blend().unwrap(), &req(), &d).unwrap();
    let (n0, n1, n2) = (
        raw.sim.combined.switches,
        both.sim.combined.switches,
        back.sim.combined.switches,
    );
    assert!(n0 > 20, "the series whipsaws: {n0} switches");
    assert!(n1 * 2 < n0, "confirmation: {n1} of {n0}");
    assert!(n2 * 2 < n0, "re-entry confirmation: {n2} of {n0}");
    assert!(moved(&both) < moved(&raw) && moved(&back) < moved(&raw));
    assert!(raw.sim.causes.iter().all(|c| c.kind == SetKind::Switch));
    assert_eq!(raw.sim.causes.len(), raw.sim.sets.len());
    // Re-entry confirmation never delays an exit: whenever it held risk on and the tree said
    // risk off, it left at that close.
    let on = raw.plan.nodes.iter().position(|n| n.id == "on").unwrap();
    for k in 1..raw.plan.choices.len() {
        if back.plan.choices[k - 1] == Choice::Node(on) && raw.plan.choices[k] != Choice::Node(on) {
            assert_eq!(back.plan.choices[k], raw.plan.choices[k], "close {k}");
        }
    }
    // ... and it re-enters only after five closes in a row of risk on.
    for k in 1..raw.plan.choices.len() {
        if back.plan.choices[k] == Choice::Node(on) && back.plan.choices[k - 1] != Choice::Node(on)
        {
            assert!(k >= 5, "close {k}");
            assert!(
                (k - 4..=k).all(|j| raw.plan.choices[j] == Choice::Node(on)),
                "close {k}"
            );
        }
    }
}

#[test]
fn confirmation_reads_no_future() {
    // Pure function: the confirmed choice at k depends only on raw choices up to k.
    let nodes = vec![
        NodePlan {
            id: "on".into(),
            base: vec![1.0, 0.0],
            weighting: None,
            guard: None,
            fallback: None,
            family: Vec::new(),
            caps: None,
            exposure: Vec::new(),
            lever: None,
            members: None,
        },
        NodePlan {
            id: "off".into(),
            base: vec![0.0, 1.0],
            weighting: None,
            guard: None,
            fallback: None,
            family: Vec::new(),
            caps: None,
            exposure: Vec::new(),
            lever: None,
            members: None,
        },
    ];
    let mut x: u64 = 7;
    let raw: Vec<Choice> = (0..300)
        .map(|_| {
            x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            match (x >> 33) % 7 {
                0..=2 => Choice::Node(0),
                3..=5 => Choice::Node(1),
                _ => Choice::Keep,
            }
        })
        .collect();
    let full = confirmed(&raw, &nodes, &[4, 4]);
    for k in 1..raw.len() {
        assert_eq!(confirmed(&raw[..k], &nodes, &[4, 4]), full[..k], "{k}");
    }
    // Through the engine: change every SPY price after bar `cut` and nothing up to it moves.
    let n = 400;
    let cut = 250;
    let d = whipsaw(n);
    let mut d2 = d.clone();
    let spy = d2.get_mut("SPY").unwrap();
    for b in spy.iter_mut().skip(cut + 1) {
        b.close *= 0.7;
        b.adj_close *= 0.7;
        b.open *= 0.7;
        b.high *= 0.7;
        b.low *= 0.7;
    }
    for s in [spec(5, 0), spec(0, 5)] {
        let b = s.blend().unwrap();
        let (a, z) = (run(&b, &req(), &d).unwrap(), run(&b, &req(), &d2).unwrap());
        assert_eq!(a.plan.choices[..=cut], z.plan.choices[..=cut]);
        assert_eq!(a.sim.combined.equity[..=cut], z.sim.combined.equity[..=cut]);
        assert_ne!(
            a.plan.choices, z.plan.choices,
            "the change after the cut matters"
        );
    }
}

#[test]
fn band_skips_small_rebalances_but_never_a_switch() {
    // Always risk on (sma 0, no filters): a 50/50 QQQ / TQQQ split drifts as TQQQ swings.
    let mk = |band: Option<f64>| RegimeSpec {
        name: "Band".into(),
        regime: "SPY".into(),
        sma: 0,
        vix_max: 0.0,
        risk_on: vec![
            SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.5),
            SleeveSpec::new("buy_hold", &["TQQQ"], &[], 0.5),
        ],
        weighting: Some(Weighting {
            mode: WeightMode::Fixed,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band,
        }),
        ..Default::default()
    };
    let d = whipsaw(800);
    let all = run(&mk(None).blend().unwrap(), &req(), &d).unwrap();
    let some = run(&mk(Some(0.05)).blend().unwrap(), &req(), &d).unwrap();
    let wide = run(&mk(Some(0.5)).blend().unwrap(), &req(), &d).unwrap();
    assert!(all.sim.rebalances > 20, "{}", all.sim.rebalances);
    assert!(
        some.sim.rebalances > 0 && some.sim.rebalances * 2 < all.sim.rebalances,
        "{} of {}",
        some.sim.rebalances,
        all.sim.rebalances
    );
    assert!(some
        .sim
        .causes
        .iter()
        .skip(1)
        .all(|c| c.kind == SetKind::Rebalance));
    // Each band rebalance happened because a share was more than 5 points off.
    let f = &some.frame;
    let ratios: Vec<Vec<f64>> = some.runs.iter().map(|x| f.ratios(x)).collect();
    let mut v = [0.0; 2];
    let mut cash = 100_000.0;
    let mut next = some.sim.sets.iter().peekable();
    for k in 0..f.len() {
        if k > 0 {
            cash *= f.cash[k];
            for (vs, r) in v.iter_mut().zip(&ratios) {
                *vs *= r[k];
            }
        }
        if let Some((j, w)) = next.peek() {
            if *j == k {
                let total = cash + v.iter().sum::<f64>();
                if k > 0 {
                    let off = (0..2)
                        .map(|s| (v[s] / total - w[s]).abs())
                        .fold(0.0, f64::max);
                    assert!(off > 0.05, "close {k}: {off}");
                }
                for (vs, ws) in v.iter_mut().zip(w.iter()) {
                    *vs = ws * total;
                }
                cash = total - v.iter().sum::<f64>();
                next.next();
            }
        }
    }
    // The widest band never trades back here; the entry (a switch) still trades.
    assert_eq!(wide.sim.rebalances, 0);
    assert_eq!(wide.sim.combined.switches, 1);
}
