//! Blend board: three saved blends with different evidence (backtest only; backtest and a crash
//! test with a blow-up; backtest and a forward track), every sort, missing evidence as `null`,
//! deleted blends left out unless asked, rows matching their reports.

use super::*;
use crate::blend_report::ReportFlagKind;
use crate::blend_stress::LABEL;
use crate::blend_track::{ledger_path, read_lines, TrackLine, TrackLineKind, TrackWeight};
use bm_backtest::Metrics;
use bm_blend::history::{BlendRun, RunSource};
use bm_blend::Blend;
use bm_lab::stress::BLOWUP_DD;
use std::io::Write as _;
use std::path::{Path, PathBuf};

const DAY: i64 = 86_400;

fn home(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("bm-board-{tag}-{}", std::process::id()));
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
        total_return: cagr * 6.0,
        cagr,
        vol: 0.2,
        sharpe,
        max_drawdown: dd,
        ..Metrics::default()
    }
}

/// A made-up 6-year backtest of `b` recorded at `at`, with or without an IS/OOS split.
fn run(b: &Blend, at: i64, full: Metrics, oos: Option<Metrics>) -> BlendRun {
    let days = 6 * 365;
    let t0 = crate::clock::days_from_civil(2019, 1, 2) * DAY + 14 * 3600 + 1800;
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
        split_t: oos.as_ref().map(|_| t0 + days * 7 / 10 * DAY),
        metrics: full,
        benchmark_metrics: m(0.10, 0.7, 0.25),
        is_metrics: oos.as_ref().map(|_| m(0.2, 1.0, 0.2)),
        oos_metrics: oos,
        bars: "daily".into(),
        blend_json: serde_json::to_string(b).unwrap(),
        ..BlendRun::default()
    }
}

/// A crash-test run whose worst scenario's median drawdown means a blow-up (table not stored).
fn blown_stress(b: &Blend, at: i64) -> BlendRun {
    BlendRun {
        id: format!("{}-stress-{}", b.id, at * 1000),
        blend_id: b.id.clone(),
        blend_name: b.name.clone(),
        at,
        source: RunSource::Stress,
        metrics: m(-0.6, -1.0, BLOWUP_DD + 0.1),
        synthetic_data: true,
        blend_json: serde_json::to_string(b).unwrap(),
        ..BlendRun::default()
    }
}

/// Append `n` booked closes to the blend's open track.
fn book_closes(h: &Path, blend_id: &str, n: usize) {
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

/// An app with none of the starter blends (their histories never existed).
fn app(h: &Path) -> AppService {
    let app = AppService::open(h).unwrap();
    for b in app.blends() {
        app.delete_blend(&b.id).unwrap();
        blend_history::delete_blend_history(h, &b.id).unwrap();
        let _ = std::fs::remove_file(ledger_path(h, &b.id));
    }
    app
}

fn names(b: &BlendBoard) -> Vec<&str> {
    b.rows.iter().map(|r| r.blend_name.as_str()).collect()
}

#[test]
fn three_blends_with_different_evidence() {
    let h = home("three");
    let app = app(&h);
    // Backtest only.
    let a = app.save_blend(template("Momentum basket")).unwrap();
    blend_history::record(
        &h,
        &run(&a, 1_000, m(0.10, 0.8, 0.30), Some(m(0.05, 0.6, 0.3))),
    )
    .unwrap();
    // Backtest and a crash test with a blow-up (no split).
    let b = app.save_blend(template("Levered trend rider")).unwrap();
    blend_history::record(&h, &run(&b, 1_000, m(0.25, 0.9, 0.55), None)).unwrap();
    blend_history::record(&h, &blown_stress(&b, 2_000)).unwrap();
    // Backtest and 25 forward closes.
    let c = app.save_blend(template("Risk-balanced momentum")).unwrap();
    blend_history::record(
        &h,
        &run(&c, 1_000, m(0.15, 1.1, 0.20), Some(m(0.12, 1.0, 0.2))),
    )
    .unwrap();
    book_closes(&h, &c.id, 25);
    let lines_before = read_lines(&h, &c.id).len();

    let board = app.blend_board(BoardSort::Cagr, false);
    assert!(board.skipped.is_empty(), "{:?}", board.skipped);
    assert_eq!(
        names(&board),
        [
            "Levered trend rider",
            "Risk-balanced momentum",
            "Momentum basket"
        ]
    );
    let row = |id: &str| board.rows.iter().find(|r| r.blend_id == id).unwrap();
    let (ra, rb, rc) = (row(&a.id), row(&b.id), row(&c.id));

    // Backtest columns for everyone, against the benchmark.
    for r in [ra, rb, rc] {
        assert!(r.saved && r.kind == "allocating" && r.sleeves > 0, "{r:?}");
        assert_eq!(r.backtests, 1);
        let bt = r.backtest.as_ref().unwrap();
        assert_eq!(bt.benchmark_cagr, Some(0.10));
        assert_eq!(bt.benchmark_symbol, "SPY");
        assert!(!r.headline.is_empty());
    }
    assert_eq!(rb.backtest.as_ref().unwrap().max_drawdown, Some(0.55));

    // Out-of-sample Sharpe only where a run has a split.
    assert_eq!(
        (ra.oos_sharpe, rb.oos_sharpe, rc.oos_sharpe),
        (Some(0.6), None, Some(1.0))
    );

    // Crash test: only b, labelled synthetic, with its blow-up flag and verdict.
    assert!(ra.crash.is_none() && rc.crash.is_none());
    let cr = rb.crash.as_ref().unwrap();
    assert_eq!((cr.label.as_str(), cr.blowups), (LABEL, 1));
    assert_eq!(cr.worst_dd, Some(BLOWUP_DD + 0.1));
    assert!(rb
        .flags
        .iter()
        .any(|f| f.kind == ReportFlagKind::CrashBlowup));
    assert!(rb.headline.starts_with("Fragile"), "{}", rb.headline);

    // Forward: every saved blend has a track, but only c has closes; the others are empty, not 0.
    for r in [ra, rb] {
        let f = r.forward.as_ref().unwrap();
        assert_eq!(f.days, 0);
        assert_eq!(
            (f.total_return, f.benchmark_return, f.vs_benchmark),
            (None, None, None)
        );
    }
    let f = rc.forward.as_ref().unwrap();
    assert_eq!((f.days, f.enough, f.open), (25, true, true));
    let want = 1.002_f64.powi(25) - 1.0;
    assert!((f.total_return.unwrap() - want).abs() < 1e-9);
    assert!(f.vs_benchmark.unwrap() > 0.0);

    // Each row says what its report says.
    for r in &board.rows {
        let rep = app.blend_report(&r.blend_id).unwrap();
        assert_eq!(r.flags, rep.flags, "{}", r.blend_id);
        assert_eq!(r.headline, rep.headline, "{}", r.blend_id);
    }

    // Read-only: history and ledger unchanged.
    assert_eq!(app.blend_history(Some(&b.id)).runs.len(), 3); // backtest, crash, track
    assert_eq!(read_lines(&h, &c.id).len(), lines_before);
}

#[test]
fn every_sort_puts_missing_evidence_last() {
    let h = home("sorts");
    let app = app(&h);
    let a = app.save_blend(template("Momentum basket")).unwrap();
    blend_history::record(
        &h,
        &run(&a, 1_000, m(0.10, 0.8, 0.30), Some(m(0.05, 0.6, 0.3))),
    )
    .unwrap();
    let b = app.save_blend(template("Levered trend rider")).unwrap();
    blend_history::record(&h, &run(&b, 1_000, m(0.25, 0.9, 0.55), None)).unwrap();
    blend_history::record(&h, &blown_stress(&b, 2_000)).unwrap();
    let c = app.save_blend(template("Risk-balanced momentum")).unwrap();
    blend_history::record(
        &h,
        &run(&c, 1_000, m(0.15, 1.1, 0.20), Some(m(0.12, 1.0, 0.2))),
    )
    .unwrap();
    book_closes(&h, &c.id, 5);
    // A blend with no evidence at all sorts last everywhere.
    let d = app.save_blend(template("Call overwriter")).unwrap();

    let order = |s: BoardSort| {
        app.blend_board(s, false)
            .rows
            .iter()
            .map(|r| r.blend_id.clone())
            .collect::<Vec<_>>()
    };
    let ids = |v: [&Blend; 4]| v.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
    assert_eq!(order(BoardSort::Cagr), ids([&b, &c, &a, &d]));
    assert_eq!(order(BoardSort::Sharpe), ids([&c, &b, &a, &d]));
    // b and d have no split: both last, by name.
    assert_eq!(order(BoardSort::OosSharpe), ids([&c, &a, &d, &b]));
    // Only b has a crash test; unknown is not safe, so it still leads.
    assert_eq!(order(BoardSort::CrashSafety)[0], b.id);
    assert_eq!(order(BoardSort::ForwardReturn)[0], c.id);

    let empty = app.blend_board(BoardSort::Sharpe, false);
    let rd = empty.rows.iter().find(|r| r.blend_id == d.id).unwrap();
    assert!(rd.backtest.is_none() && rd.oos_sharpe.is_none() && rd.crash.is_none());
    assert_eq!(rd.backtests, 0);
    assert!(rd.headline.starts_with("Untested"), "{}", rd.headline);

    // Through the dispatcher, with the sort as the UI sends it.
    let v = app
        .dispatch("blend_board", serde_json::json!({ "sort": "oos_sharpe" }))
        .unwrap();
    assert_eq!(v["sort"], "oos_sharpe");
    assert_eq!(v["rows"][0]["blend_id"], c.id.as_str());
    assert!(v["rows"][3]["oos_sharpe"].is_null());
    assert!(app
        .dispatch("blend_board", serde_json::json!({ "sort": "nope" }))
        .is_err());
}

#[test]
fn deleted_blends_only_when_asked() {
    let h = home("deleted");
    let app = app(&h);
    let keep = app.save_blend(template("Momentum basket")).unwrap();
    let gone = app.save_blend(template("Levered trend rider")).unwrap();
    blend_history::record(&h, &run(&gone, 1_000, m(0.25, 0.9, 0.55), None)).unwrap();
    app.delete_blend(&gone.id).unwrap();
    // A search candidate's runs are not a blend of the board.
    let mut cand = template("Call overwriter");
    cand.id = blend_history::search_key(&cand);
    blend_history::record(&h, &run(&cand, 1_000, m(0.3, 2.0, 0.1), None)).unwrap();

    let board = app.blend_board(BoardSort::Sharpe, false);
    assert_eq!(names(&board), ["Momentum basket"]);
    assert_eq!(board.rows[0].blend_id, keep.id);
    assert_eq!(board.deleted, 1);

    let all = app.blend_board(BoardSort::Sharpe, true);
    assert_eq!(names(&all), ["Levered trend rider", "Momentum basket"]);
    let r = &all.rows[0];
    assert!(!r.saved);
    assert_eq!(r.backtest.as_ref().unwrap().sharpe, Some(0.9));
    let v = app
        .dispatch(
            "blend_board",
            serde_json::json!({ "include_deleted": true }),
        )
        .unwrap();
    assert_eq!(v["rows"].as_array().unwrap().len(), 2);
}
