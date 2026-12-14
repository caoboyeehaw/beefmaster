//! Blend reports: a template blend with a backtest, a walk-forward, a crash test and a track
//! ledger on synthetic data; missing sections; flags; the Markdown.

use super::*;
use crate::blend_stress::LABEL;
use crate::blend_track::{ledger_path, read_lines, TrackLine, TrackWeight};
use std::io::Write as _;
use std::path::PathBuf;

const DAY: i64 = 86_400;

fn home(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("bm-report-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn template(name: &str) -> Blend {
    crate::blends::allocator_templates()
        .into_iter()
        .find(|b| b.name == name)
        .unwrap()
}

fn m(cagr: f64, sharpe: f64, dd: f64) -> Metrics {
    Metrics {
        total_return: cagr * 3.0,
        cagr,
        vol: 0.2,
        sharpe,
        max_drawdown: dd,
        ..Metrics::default()
    }
}

/// A made-up backtest of `b` over `days` daily bars from 2020-01-02, recorded at `at`.
fn run(b: &Blend, days: i64, at: i64) -> BlendRun {
    let t0 = crate::clock::days_from_civil(2020, 1, 2) * DAY + 14 * 3600 + 1800;
    let t: Vec<i64> = (0..days).map(|k| t0 + k * DAY).collect();
    BlendRun {
        id: format!("{}-{}", b.id, at * 1000),
        blend_id: b.id.clone(),
        blend_name: b.name.clone(),
        at,
        source: RunSource::App,
        equity: (0..days).map(|k| 1.0 + k as f64 * 0.001).collect(),
        benchmark: (0..days).map(|k| 1.0 + k as f64 * 0.0005).collect(),
        t,
        benchmark_symbol: "SPY".into(),
        split_t: Some(t0 + days * 7 / 10 * DAY),
        metrics: m(0.18, 0.9, 0.35),
        benchmark_metrics: m(0.10, 0.7, 0.25),
        is_metrics: Some(m(0.30, 1.4, 0.2)),
        oos_metrics: Some(m(0.02, 0.2, 0.35)),
        sleeves: vec![
            SleeveContribution {
                label: "levered_trend".into(),
                weight: 0.4,
                contribution: 0.31,
                alone: Some(m(0.2, 0.8, 0.5)),
            },
            SleeveContribution {
                label: "dual_momentum".into(),
                weight: 0.3,
                contribution: -0.04,
                alone: None,
            },
        ],
        bars: "daily".into(),
        blend_json: serde_json::to_string(b).unwrap(),
        ..BlendRun::default()
    }
}

/// Append `n` booked closes to the blend's open track (the start line came with the save).
fn book_closes(h: &std::path::Path, blend_id: &str, n: usize) {
    let start = read_lines(h, blend_id)
        .into_iter()
        .find(|l| l.kind == TrackLineKind::Start)
        .expect("a start line from save_blend");
    let d0 = crate::clock::days_from_civil(2026, 11, 2);
    let mut text = String::new();
    for k in 0..n {
        let day = d0 + k as i64;
        let l = TrackLine {
            kind: TrackLineKind::Day,
            track: start.track.clone(),
            blend_id: blend_id.into(),
            blend_name: start.blend_name.clone(),
            at: (day + 1) * DAY,
            date: crate::clock::ny_date(day * DAY + 20 * 3600),
            t: day * DAY + 14 * 3600 + 1800,
            decision: "risk on".into(),
            weights: vec![TrackWeight {
                key: "SPY".into(),
                label: "SPY".into(),
                weight: 1.0,
                target: 1.0,
            }],
            day_return: 0.002,
            equity: 1.002_f64.powi(k as i32 + 1),
            benchmark: 1.001_f64.powi(k as i32 + 1),
            rf: 0.04,
            ..TrackLine::default()
        };
        text.push_str(&serde_json::to_string(&l).unwrap());
        text.push('\n');
    }
    std::fs::OpenOptions::new()
        .append(true)
        .open(ledger_path(h, blend_id))
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
}

fn kinds(r: &BlendReport) -> Vec<ReportFlagKind> {
    r.flags.iter().map(|f| f.kind).collect()
}

#[test]
fn a_template_blend_with_every_kind_of_evidence() {
    let h = home("full");
    let app = AppService::open(&h).unwrap();
    let b = app.save_blend(template("Levered trend rider")).unwrap();

    // Two backtests: the newer one (3 years) is shown; it has its own split.
    blend_history::record(&h, &run(&b, 400, 1_000)).unwrap();
    blend_history::record(&h, &run(&b, 3 * 365, 2_000)).unwrap();
    // A walk-forward whose latest pick is this blend, and one that picked something else.
    let mut wf = run(&b, 600, 3_000);
    wf.id = "wf-0000000000aa-3000000".into();
    wf.blend_id = "wf-0000000000aa".into();
    wf.blend_name = "Walk-forward SPY".into();
    wf.source = RunSource::Search;
    wf.is_metrics = None;
    wf.metrics = m(0.12, 0.75, 0.3);
    blend_history::record(&h, &wf).unwrap();
    let mut other = wf.clone();
    other.id = "wf-0000000000bb-3000000".into();
    other.blend_id = "wf-0000000000bb".into();
    other.metrics = m(0.5, 3.0, 0.1);
    other.blend_json = serde_json::to_string(&template("Momentum basket")).unwrap();
    blend_history::record(&h, &other).unwrap();
    // A crash test on synthetic scenarios and 25 forward closes.
    let stress = app.blend_stress(&b.id, Some(1)).unwrap();
    book_closes(&h, &b.id, 25);

    let r = app.blend_report(&b.id).unwrap();
    assert_eq!(
        (r.blend_name.as_str(), r.saved),
        ("Levered trend rider", true)
    );
    assert_eq!(r.kind, "allocating");
    assert!(
        r.sleeves.iter().any(|s| s.strategy == "levered_trend"),
        "{:?}",
        r.sleeves
    );
    assert_eq!(r.backtests, 2);

    let bt = r.backtest.as_ref().expect("a backtest");
    assert_eq!(bt.run_id, format!("{}-2000000", b.id));
    assert!((bt.years - 1094.0 / 365.25).abs() < 1e-9, "{}", bt.years);
    assert_eq!(bt.split_run_id, None);
    assert_eq!(bt.oos_metrics.as_ref().unwrap().sharpe, 0.2);
    assert!(bt.curve.t.len() <= REPORT_POINTS && bt.curve.t.len() > 100);
    assert_eq!(bt.curve.t.len(), bt.curve.benchmark.len());

    let w = r.walk_forward.as_ref().expect("the matching walk-forward");
    assert_eq!(w.run_id, "wf-0000000000aa-3000000");

    let c = r.crash.as_ref().expect("a crash test");
    assert_eq!(
        (c.run_id.as_str(), c.label.as_str()),
        (stress.run_id.as_str(), LABEL)
    );
    assert_eq!(c.scenarios.len(), stress.scenarios.len());
    assert_eq!(c.blowups, stress.blowups);
    assert!(!c.table_missing);

    let f = r.forward.as_ref().expect("a forward track");
    assert_eq!((f.days, f.open, f.enough), (25, true, true));
    assert!((f.total_return - (1.002_f64.powi(25) - 1.0)).abs() < 1e-9);
    assert!(f.metrics.is_some() && f.curve.equity.len() == 25);

    assert_eq!(r.contributions.len(), 2);
    assert_eq!(r.contributions_from, bt.run_id);

    let k = kinds(&r);
    assert!(k.contains(&ReportFlagKind::LeveragedFunds), "{k:?}");
    assert!(k.contains(&ReportFlagKind::OosDecay), "{k:?}");
    assert!(k.contains(&ReportFlagKind::ShortHistory), "{k:?}");
    assert!(!k.contains(&ReportFlagKind::TestDataOnly), "{k:?}");
    assert_eq!(
        k.contains(&ReportFlagKind::CrashBlowup),
        stress.blowups > 0,
        "{k:?}"
    );
    let lev = r
        .flags
        .iter()
        .find(|f| f.kind == ReportFlagKind::LeveragedFunds)
        .unwrap();
    assert!(lev.detail.contains("TQQQ"), "{}", lev.detail);

    assert!(
        r.verdict.iter().any(|v| v.starts_with("Backtest ")),
        "{:?}",
        r.verdict
    );
    assert!(
        r.verdict.iter().any(|v| v.contains("fell off")),
        "{:?}",
        r.verdict
    );
    assert!(
        r.verdict.iter().any(|v| v.starts_with("Walk-forward")),
        "{:?}",
        r.verdict
    );
    assert!(
        r.verdict
            .iter()
            .any(|v| v.starts_with("Crash test (synthetic)")),
        "{:?}",
        r.verdict
    );
    assert!(
        r.verdict
            .iter()
            .any(|v| v.starts_with("Forward paper track: 25 closes")),
        "{:?}",
        r.verdict
    );
    if stress.blowups > 0 {
        assert!(r.headline.starts_with("Fragile"), "{}", r.headline);
    } else {
        assert!(r.headline.starts_with("Doubtful"), "{}", r.headline);
    }

    // Read-only: the history and the ledger are as they were.
    assert_eq!(app.blend_history(Some(&b.id)).runs.len(), 4); // 2 backtests, crash, track
    assert_eq!(read_lines(&h, &b.id).len(), 26);

    let md = app.blend_report_markdown(&b.id).unwrap();
    for s in [
        "# Blend report: Levered trend rider",
        "## Blend",
        "## Verdict",
        "## Flags",
        "## Backtest",
        "In-sample vs out-of-sample",
        "## Walk-forward",
        "## Crash test (Synthetic scenarios, not market data)",
        "| Sideways chop |",
        "## Forward paper track",
        "## Per-sleeve contribution",
        "| levered_trend |",
        "**leveraged funds**",
    ] {
        assert!(md.contains(s), "missing {s:?} in\n{md}");
    }
    // Through dispatch too.
    let v = app
        .dispatch("blend_report", serde_json::json!({ "id": b.id }))
        .unwrap();
    assert_eq!(v["blend_id"], b.id.as_str());
    let v = app
        .dispatch("blend_report_markdown", serde_json::json!({ "id": b.id }))
        .unwrap();
    assert_eq!(v.as_str(), Some(md.as_str()));
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn missing_sections_say_so() {
    let h = home("empty");
    let app = AppService::open(&h).unwrap();
    let mut b: Blend = serde_json::from_value(serde_json::json!({
        "id": "", "name": "Hold SPY", "description": "Buy and hold.", "symbols": ["SPY"],
        "nodes": [{"kind": "action", "id": "buy", "act": "buy", "weight": 1.0, "note": ""}],
    }))
    .unwrap();
    b.validate().unwrap();
    let b = app.save_blend(b).unwrap();
    let r = app.blend_report(&b.id).unwrap();
    assert_eq!(r.kind, "tree");
    assert!(r.backtest.is_none() && r.walk_forward.is_none() && r.crash.is_none());
    assert!(
        r.contributions.is_empty() && r.flags.is_empty(),
        "{:?}",
        r.flags
    );
    let f = r
        .forward
        .as_ref()
        .expect("saved blends are tracked from the save");
    assert_eq!(f.days, 0);
    assert_eq!(r.headline, "Untested: no backtest yet.");
    for want in [
        "No backtest yet.",
        "No walk-forward run picked this blend.",
        "No crash test yet.",
    ] {
        assert!(
            r.verdict.iter().any(|v| v == want),
            "{want}: {:?}",
            r.verdict
        );
    }
    assert!(
        r.verdict
            .iter()
            .any(|v| v.starts_with("No forward record yet")),
        "{:?}",
        r.verdict
    );
    let md = markdown(&r);
    for s in [
        "## Backtest\n\nNo backtest yet.",
        "## Walk-forward\n\nNo walk-forward run picked this blend.",
        "No crash test yet.",
        "## Flags\n\nNone.",
        "Recording since",
        "No contribution data.",
    ] {
        assert!(md.contains(s), "missing {s:?} in\n{md}");
    }

    // Tracking off: no track at all once it is gone is still "no forward record".
    let e = Evidence {
        blend: b.clone(),
        saved: true,
        ..Evidence::default()
    };
    let r = build(&e, 0);
    assert!(r.forward.is_none());
    assert!(r.verdict.iter().any(|v| v == "No forward record yet."));
    assert!(markdown(&r).contains("## Forward paper track\n\nNo forward record yet."));

    assert!(app.blend_report("nope").is_err());
    assert!(app.blend_report(" ").is_err());
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn an_unsaved_blend_reports_from_its_history() {
    let h = home("unsaved");
    let app = AppService::open(&h).unwrap();
    let mut b = template("Momentum basket");
    b.id = "search-abc".into();
    let mut x = run(&b, 30 * 252, 5);
    x.synthetic_data = true;
    x.is_metrics = None;
    x.oos_metrics = None;
    blend_history::record(&h, &x).unwrap();
    let r = app.blend_report("search-abc").unwrap();
    assert!(!r.saved);
    assert_eq!(r.blend_name, "Momentum basket");
    assert!(r.forward.is_none());
    let k = kinds(&r);
    // Its momentum strategies' default universes hold leveraged ETFs.
    assert_eq!(
        k,
        vec![ReportFlagKind::LeveragedFunds, ReportFlagKind::TestDataOnly],
        "{:?}",
        r.flags
    );
    assert!(
        r.headline.starts_with("Untested on market data"),
        "{}",
        r.headline
    );
    assert!(r
        .verdict
        .iter()
        .any(|v| v == "No out-of-sample split in its backtests."));
    let _ = std::fs::remove_dir_all(&h);
}

fn scenario(id: &str, title: &str, dd: f64, blowups: u32) -> BlendStressScenario {
    BlendStressScenario {
        id: id.into(),
        title: title.into(),
        seeds: 5,
        median_return: -0.2,
        median_dd: dd,
        worst_dd: dd + 0.05,
        blowups,
        spy_return: -0.1,
        spy_dd: 0.3,
        ..BlendStressScenario::default()
    }
}

#[test]
fn flags_follow_fixed_rules() {
    let b = template("Call overwriter");
    let summary = |r: &BlendRun| RunSummary {
        id: r.id.clone(),
        blend_id: r.blend_id.clone(),
        at: r.at,
        source: r.source,
        start_t: r.t.first().copied(),
        end_t: r.t.last().copied(),
        split_t: r.split_t,
        metrics: r.metrics.clone(),
        is_metrics: r.is_metrics.clone(),
        oos_metrics: r.oos_metrics.clone(),
        synthetic_data: r.synthetic_data,
        synthetic_option_prices: r.synthetic_option_prices,
        ..RunSummary::default()
    };
    // Latest run: 10 years, no split; an older run has a split that held up.
    let mut latest = run(&b, 3653, 20);
    latest.is_metrics = None;
    latest.oos_metrics = None;
    latest.split_t = None;
    let mut older = run(&b, 2000, 10);
    older.is_metrics = Some(m(0.2, 1.0, 0.2));
    older.oos_metrics = Some(m(0.15, 0.8, 0.25));
    let table = BlendStressReport {
        run_id: "s1".into(),
        seeds: 5,
        label: LABEL.into(),
        scenarios: vec![
            scenario("steady_bull", "Steady bull", 0.1, 0),
            scenario("slow_crash_2008", "2008-like slow crash", 0.6, 0),
            scenario("sideways_chop", "Sideways chop", 0.8, 3),
        ],
        worst_dd: 0.8,
        worst_scenario: "sideways_chop".into(),
        blowups: 3,
        blowup_dd: BLOWUP_DD,
        ..BlendStressReport::default()
    };
    let stress_run = RunSummary {
        id: "s1".into(),
        source: RunSource::Stress,
        metrics: m(-0.2, 0.0, 0.8),
        ..RunSummary::default()
    };
    let e = Evidence {
        blend: b.clone(),
        saved: true,
        backtests: vec![summary(&older), summary(&latest), stress_run.clone()],
        latest: Some(latest.clone()),
        crash: Some((stress_run.clone(), Some(table))),
        ..Evidence::default()
    };
    assert_eq!(
        latest_backtest(&e.backtests).map(|s| s.id.as_str()),
        Some(latest.id.as_str())
    );
    let r = build(&e, 0);
    assert_eq!(r.backtests, 2, "the crash test is not a backtest");
    let bt = r.backtest.as_ref().unwrap();
    assert_eq!(bt.split_run_id.as_deref(), Some(older.id.as_str()));
    assert_eq!(bt.oos_metrics.as_ref().unwrap().sharpe, 0.8);
    let k = kinds(&r);
    // Covered calls and LEAPS are model-priced; QQQ is not leveraged; 0.8 vs 1.0 held up; 10 years.
    assert_eq!(
        k,
        vec![
            ReportFlagKind::SyntheticOptions,
            ReportFlagKind::CrashBlowup
        ],
        "{:?}",
        r.flags
    );
    assert!(
        r.flags[0].detail.contains("covered_call"),
        "{}",
        r.flags[0].detail
    );
    assert!(
        r.flags[1].detail.contains("Sideways chop"),
        "{}",
        r.flags[1].detail
    );
    assert!(
        r.verdict
            .iter()
            .any(|v| v == "Crash test (synthetic): wiped out in sideways chop."),
        "{:?}",
        r.verdict
    );
    assert!(
        r.verdict.iter().any(|v| v.contains("it held up")),
        "{:?}",
        r.verdict
    );
    assert!(r.headline.starts_with("Fragile"), "{}", r.headline);

    // Without the stored table the worst median still tells a blow-up.
    let e2 = Evidence {
        crash: Some((stress_run, None)),
        ..e.clone()
    };
    let c = build(&e2, 0).crash.unwrap();
    assert!(c.table_missing && c.blowups == 1);

    // No crash test: the backtest beat SPY on Sharpe, no forward record -> backtest only.
    let e3 = Evidence {
        crash: None,
        ..e.clone()
    };
    let r3 = build(&e3, 0);
    assert!(
        r3.headline.starts_with("Promising on backtest only"),
        "{}",
        r3.headline
    );

    // OOS rule: a gap of 0.5, or under half of a positive in-sample Sharpe.
    assert!(oos_decay(&m(0.0, 1.0, 0.0), &m(0.0, 0.5, 0.0)));
    assert!(oos_decay(&m(0.0, 0.6, 0.0), &m(0.0, 0.29, 0.0)));
    assert!(!oos_decay(&m(0.0, 0.6, 0.0), &m(0.0, 0.35, 0.0)));
    assert!(!oos_decay(&m(0.0, -0.2, 0.0), &m(0.0, -0.5, 0.0)));

    assert!(leveraged_symbol("tqqq") && leveraged_symbol("SQQQ") && !leveraged_symbol("QQQ"));
    assert_eq!(lower_first("Sideways chop"), "sideways chop");
    assert_eq!(lower_first("2008-like slow crash"), "2008-like slow crash");
}
