//! Walk-forward blend search in the app (`blend_walk_forward {spec, wf}`): load the data the
//! search needs, run `bm_blend::search::walk_forward` and record the stitched out-of-sample
//! curve in the backtest history under a stable id (`wf-<hash of the search>`), so re-running
//! the same walk-forward later adds a run to the same entry. The latest pick comes back as a
//! normal allocating blend for `save_blend`.

use crate::{blend_history, AppService};
use bm_blend::history::{thin_index, BlendRun, RunSource, SleeveContribution, MAX_POINTS};
use bm_blend::search::{SearchSpec, WfResult, WfSpec};
use bm_core::Bar;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// Bars loaded before the window so every strategy can warm up (as the plain search does).
const WARMUP_DAYS: i64 = 400;
/// Window lines written into a run's notes.
const NOTE_WINDOWS: usize = 40;

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// The history id of a walk-forward: its search and windows, dates and the plain search's
/// split and table size left out, so the same walk-forward run again lands in the same place.
pub fn walk_forward_key(spec: &SearchSpec, wf: &WfSpec) -> String {
    let mut s = spec.clone();
    s.request.start = None;
    s.request.end = None;
    s.is_frac = 0.0;
    s.top = 0;
    let (train, test, top_k) = wf.bounded();
    let j = serde_json::to_string(&(&s, train, test, wf.anchored, top_k)).unwrap_or_default();
    format!("wf-{:012x}", fnv(&j) & 0xffff_ffff_ffff)
}

fn date(t: i64) -> String {
    let (y, m, d) = bm_backtest::indicators::civil_from_days(t.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// The stitched out-of-sample curve (single best pick per window) as a history run.
pub fn walk_forward_run(spec: &SearchSpec, wf: &WfSpec, r: &WfResult, at: i64) -> BlendRun {
    let key = walk_forward_key(spec, wf);
    let regime = if spec.regime.trim().is_empty() {
        "SPY".to_string()
    } else {
        spec.regime.trim().to_uppercase()
    };
    let keep = thin_index(r.t.len().min(r.best.equity.len()), MAX_POINTS);
    let pick = |v: &[f64]| -> Vec<f64> {
        keep.iter()
            .map(|&k| v.get(k).copied().unwrap_or(f64::NAN))
            .collect()
    };
    let how = format!(
        "train {} days, test {} days (step {}), {}{}",
        r.train_days,
        r.test_days,
        r.test_days,
        if r.anchored { "anchored" } else { "rolling" },
        if r.top_k > 1 {
            format!(", top {} also tried", r.top_k)
        } else {
            String::new()
        }
    );
    let mut notes = vec![format!(
        "Walk-forward blend search ({how}): {} windows out of sample from {}, each holding the best blend of its training window; the curve is out of sample from start to end.",
        r.windows.len(),
        date(r.oos_start)
    )];
    notes.extend(r.notes.iter().cloned());
    for w in r.windows.iter().take(NOTE_WINDOWS) {
        notes.push(format!(
            "{} to {}: {} (IS score {:.2}) returned {:.1}% vs buy-and-hold {:.1}%{}",
            date(w.test_start),
            date(w.test_end),
            w.pick,
            w.is_score,
            w.oos_return * 100.0,
            w.benchmark_return * 100.0,
            if w.changed { ", new pick" } else { "" }
        ));
    }
    let synthetic = r.best.sleeves.iter().any(|s| {
        r.sleeves
            .iter()
            .any(|x| x.sleeve.label() == s.label && x.synthetic_options)
    });
    BlendRun {
        id: format!("{key}-{}", at.max(0) * 1000),
        blend_id: key,
        blend_name: format!("Walk-forward {regime} ({how})")
            .chars()
            .take(80)
            .collect(),
        at,
        source: RunSource::Search,
        t: keep.iter().map(|&k| r.t[k]).collect(),
        equity: pick(&r.best.equity),
        benchmark: pick(&r.benchmark),
        benchmark_symbol: r.benchmark_symbol.clone(),
        split_t: Some(r.oos_start),
        metrics: r.best.metrics.clone(),
        benchmark_metrics: r.benchmark_metrics.clone(),
        is_metrics: None,
        oos_metrics: Some(r.best.metrics.clone()),
        sleeves: r
            .best
            .sleeves
            .iter()
            .map(|s| SleeveContribution {
                label: s.label.clone(),
                weight: s.weight,
                contribution: s.contribution,
                alone: r
                    .sleeves
                    .iter()
                    .find(|x| x.sleeve.label() == s.label)
                    .map(|x| x.full.clone()),
            })
            .collect(),
        bars: "daily".into(),
        synthetic_option_prices: synthetic,
        synthetic_data: false,
        notes,
        blend_json: r
            .latest
            .as_ref()
            .and_then(|b| serde_json::to_string(b).ok())
            .unwrap_or_default(),
        effective_bets: None,
    }
}

/// Record a walk-forward in the history; returns the run (its `blend_id` is the history id).
pub fn record_walk_forward(
    home: &Path,
    spec: &SearchSpec,
    wf: &WfSpec,
    r: &WfResult,
    at: i64,
) -> Result<BlendRun, String> {
    let run = walk_forward_run(spec, wf, r, at);
    blend_history::record(home, &run)?;
    Ok(run)
}

/// Run the walk-forward on loaded bars and record it: the result as JSON with `history_id`.
pub fn walk_forward_and_record(
    home: &Path,
    spec: &SearchSpec,
    wf: &WfSpec,
    data: &HashMap<String, Vec<Bar>>,
    at: i64,
) -> Result<Value, String> {
    let r = bm_blend::search::walk_forward(spec, wf, data)?;
    let mut v = serde_json::to_value(&r).map_err(|e| e.to_string())?;
    // Failing to record never fails the search.
    let id = record_walk_forward(home, spec, wf, &r, at)
        .map(|run| run.blend_id)
        .unwrap_or_default();
    v["history_id"] = json!(id);
    Ok(v)
}

impl AppService {
    /// Daily bars a (walk-forward) search needs on `spec.request`'s window, the window filled
    /// in (default the last 10 years). Only the regime symbol must have history.
    pub(crate) fn search_data(
        &self,
        spec: &mut SearchSpec,
    ) -> Result<HashMap<String, Vec<Bar>>, String> {
        let end = spec.request.end.unwrap_or_else(crate::now);
        let start = spec
            .request
            .start
            .unwrap_or(end - 10 * 365 * 86_400)
            .min(end - 86_400);
        let (required, optional) = bm_blend::search::data_symbols(spec);
        let mut syms = required.clone();
        syms.extend(optional);
        syms.push(
            spec.request
                .benchmark
                .clone()
                .unwrap_or_else(|| "SPY".into()),
        );
        let mut seen = std::collections::HashSet::new();
        syms.retain(|s| seen.insert(s.clone()));
        let regime = required.first().cloned().unwrap_or_else(|| "SPY".into());
        let data = self.load_history(
            &syms,
            std::slice::from_ref(&regime),
            start - WARMUP_DAYS * 86_400,
            end,
        )?;
        spec.request.start = Some(start);
        spec.request.end = Some(end);
        Ok(data)
    }

    /// `blend_walk_forward {spec, wf}`: the walk-forward search, recorded in the history.
    pub fn blend_walk_forward(&self, mut spec: SearchSpec, wf: WfSpec) -> Result<Value, String> {
        let data = self.search_data(&mut spec)?;
        walk_forward_and_record(&self.home, &spec, &wf, &data, crate::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bm_backtest::BacktestRequest;
    use bm_blend::Blend;
    use bm_blend::SleeveSpec;

    fn home(tag: &str) -> std::path::PathBuf {
        let h = std::env::temp_dir().join(format!("bm-wf-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        h
    }

    /// Closes that take turns leading: synthetic, never prices.
    fn data(n: usize) -> HashMap<String, Vec<Bar>> {
        let series = |period: f64, phase: f64, drift: f64| -> Vec<Bar> {
            let mut p = 100.0;
            (0..n)
                .map(|k| {
                    if k > 0 {
                        p *= 1.0
                            + drift
                            + 0.004 * ((k as f64 / period) * std::f64::consts::TAU + phase).sin();
                    }
                    Bar {
                        t: 1_600_000_000 + k as i64 * 86_400,
                        open: p,
                        high: p * 1.005,
                        low: p * 0.995,
                        close: p,
                        adj_close: p,
                        volume: 1e6,
                    }
                })
                .collect()
        };
        HashMap::from([
            ("SPY".to_string(), series(260.0, 0.0, 0.0004)),
            ("QQQ".to_string(), series(180.0, 1.0, 0.0005)),
            ("IWM".to_string(), series(150.0, 2.5, 0.0003)),
            ("TLT".to_string(), series(220.0, 4.0, 0.0001)),
        ])
    }

    fn spec() -> SearchSpec {
        SearchSpec {
            request: BacktestRequest {
                initial_cash: 100_000.0,
                benchmark: Some("SPY".into()),
                ..Default::default()
            },
            candidates: vec![
                SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
                SleeveSpec::new("buy_hold", &["IWM"], &[], 1.0),
            ],
            defensive: vec![SleeveSpec::new("buy_hold", &["TLT"], &[], 1.0)],
            max_sleeves: 2,
            smas: vec![0, 50],
            vix_max: vec![0.0],
            max_drawdown: 1.0,
            ..Default::default()
        }
    }

    fn wf() -> WfSpec {
        WfSpec {
            train_days: 250,
            test_days: 100,
            anchored: false,
            top_k: 2,
        }
    }

    #[test]
    fn the_key_is_stable_across_dates_and_differs_by_windows() {
        let a = spec();
        let mut b = spec();
        b.request.start = Some(1);
        b.request.end = Some(2);
        b.top = 7;
        assert_eq!(walk_forward_key(&a, &wf()), walk_forward_key(&b, &wf()));
        assert!(walk_forward_key(&a, &wf()).starts_with("wf-"));
        let other = WfSpec {
            test_days: 63,
            ..wf()
        };
        assert_ne!(walk_forward_key(&a, &wf()), walk_forward_key(&a, &other));
        // Out-of-range windows hash as the windows actually used.
        let wide = WfSpec {
            train_days: 9_999,
            ..wf()
        };
        let capped = WfSpec {
            train_days: 2_520,
            ..wf()
        };
        assert_eq!(walk_forward_key(&a, &wide), walk_forward_key(&a, &capped));
    }

    #[test]
    fn a_walk_forward_is_recorded_and_round_trips_through_the_history() {
        let h = home("record");
        let app = AppService::open(&h).unwrap();
        let d = data(900);
        let v = walk_forward_and_record(&h, &spec(), &wf(), &d, 1_700_000_000).unwrap();
        let id = v["history_id"].as_str().unwrap().to_string();
        assert_eq!(id, walk_forward_key(&spec(), &wf()));
        let r: WfResult = serde_json::from_value(v.clone()).unwrap();
        assert!(r.top.is_some() && !r.windows.is_empty());

        let hist = app.blend_history(Some(&id));
        assert_eq!(hist.runs.len(), 1);
        let s = &hist.runs[0];
        assert_eq!(s.source, RunSource::Search);
        assert_eq!(s.split_t, Some(r.oos_start));
        let full = app
            .dispatch("blend_run", json!({ "id": s.id }))
            .and_then(|v| serde_json::from_value::<BlendRun>(v).map_err(|e| e.to_string()))
            .unwrap();
        assert_eq!(full.blend_id, id);
        assert_eq!(full.t.len(), full.equity.len());
        assert_eq!(full.t.len(), r.t.len(), "short curves are kept whole");
        assert_eq!(full.t[0], r.t[0]);
        assert!((full.equity[0] - 1.0).abs() < 1e-12);
        let (a, b) = (full.oos_metrics.as_ref().unwrap(), &r.best.metrics);
        assert!((a.sharpe - b.sharpe).abs() < 1e-9 && (a.cagr - b.cagr).abs() < 1e-9);
        assert!(full.notes[0].contains("train 250 days, test 100 days"));
        assert!(full.notes.iter().any(|n| n.contains("IS score")));
        assert!(!full.sleeves.is_empty());
        let latest: Blend = serde_json::from_str(&full.blend_json).unwrap();
        assert_eq!(Some(&latest), r.latest.as_ref());

        // The same walk-forward later: a second run in the same entry.
        walk_forward_and_record(&h, &spec(), &wf(), &d, 1_700_086_400).unwrap();
        assert_eq!(app.blend_history(Some(&id)).runs.len(), 2);

        // Save as blend: the latest pick saves as a normal allocating blend.
        let saved = app
            .dispatch("save_blend", json!({ "blend": r.latest.clone().unwrap() }))
            .unwrap();
        let saved: Blend = serde_json::from_value(saved).unwrap();
        assert!(!saved.id.is_empty() && saved.is_allocator());
        assert!(saved.description.contains("Walk-forward pick"));
        assert!(app.blends().iter().any(|b| b.id == saved.id));
        // The walk-forward's own history stays where it was.
        assert_eq!(app.blend_history(Some(&id)).runs.len(), 2);
        let _ = std::fs::remove_dir_all(&h);
    }

    #[test]
    fn dispatch_checks_its_arguments() {
        let h = home("dispatch");
        let app = AppService::open(&h).unwrap();
        let e = app.dispatch("blend_walk_forward", json!({})).unwrap_err();
        assert!(e.contains("spec"), "{e}");
        let e = app
            .dispatch(
                "blend_walk_forward",
                json!({ "spec": {}, "wf": { "train_days": "long" } }),
            )
            .unwrap_err();
        assert!(e.contains("wf"), "{e}");
        let _ = std::fs::remove_dir_all(&h);
    }
}
