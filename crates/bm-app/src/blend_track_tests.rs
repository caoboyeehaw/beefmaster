//! Forward paper track: synthetic bars, a fake clock, a scratch home.

use super::*;
use crate::clock::days_from_civil;

const COST: f64 = 2.0 / 10_000.0; // default slippage 2 bps + commission 0

fn home(tag: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("bm-track-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn is_weekday(day: i64) -> bool {
    (1..=5).contains(&(day + 4).rem_euclid(7))
}

/// Weekdays from `first` to `last` (inclusive), minus `holidays`.
fn sessions(first: i64, last: i64, holidays: &[i64]) -> Vec<i64> {
    (first..=last)
        .filter(|d| is_weekday(*d) && !holidays.contains(d))
        .collect()
}

/// A daily bar stamped 09:30 New York (as Yahoo stamps them).
fn bar(day: i64, p: f64) -> Bar {
    Bar {
        t: day * DAY + 14 * 3600 + 30 * 60,
        open: p,
        high: p * 1.002,
        low: p * 0.998,
        close: p,
        adj_close: p,
        volume: 1e6,
    }
}

fn series(days: &[i64], price: impl Fn(usize, i64) -> f64) -> Vec<Bar> {
    days.iter()
        .enumerate()
        .map(|(k, d)| bar(*d, price(k, *d)))
        .collect()
}

type Data = HashMap<String, Vec<Bar>>;

/// A loader over fixed data that hands out every bar it has, future ones included: the track
/// must ignore what lies after each close.
fn loader(data: Data) -> impl Fn(&[String], &[String], i64, i64) -> Result<Data, String> {
    move |syms: &[String], required: &[String], _from: i64, _end: i64| {
        let mut out = HashMap::new();
        for s in syms {
            match data.get(s) {
                Some(v) => {
                    out.insert(s.clone(), v.clone());
                }
                None if required.contains(s) => return Err(format!("no history for {s}")),
                None => {}
            }
        }
        Ok(out)
    }
}

fn blend(v: Value) -> Blend {
    let mut b: Blend = serde_json::from_value(v).unwrap();
    b.validate().unwrap();
    b
}

fn half(sym: &str) -> Blend {
    blend(serde_json::json!({
        "id": "half", "name": "Half", "description": "", "symbols": [sym],
        "nodes": [{"kind": "action", "id": "buy", "act": "buy", "weight": 0.5, "note": ""}],
    }))
}

/// BUY 100% after an up day, SELL after a down day.
fn flip(sym: &str) -> Blend {
    blend(serde_json::json!({
        "id": "flip", "name": "Flip", "description": "", "symbols": [sym],
        "nodes": [{"kind": "if", "id": "up",
            "cond": {"left": {"src": "ret", "period": 1, "value": 0.0}, "op": "gt",
                     "right": {"src": "value", "period": 1, "value": 0.0}},
            "then": [{"kind": "action", "id": "buy", "act": "buy", "weight": 1.0, "note": ""}],
            "otherwise": [{"kind": "action", "id": "sell", "act": "sell", "weight": 0.0, "note": ""}]}],
    }))
}

/// After the close (and the quote delay) of `day`.
fn after(day: i64) -> i64 {
    close_time(day) + CLOSE_DELAY_SECS + 60
}

fn days_of(home: &Path, id: &str) -> Vec<TrackLine> {
    read_lines(home, id)
        .into_iter()
        .filter(|l| l.kind == TrackLineKind::Day)
        .collect()
}

fn bytes(home: &Path, id: &str) -> Vec<u8> {
    std::fs::read(ledger_path(home, id)).unwrap_or_default()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

/// 2026-03-02 (Mon) .. 2026-12-31: history, then the tracked days.
fn cal(holidays: &[i64]) -> (Vec<i64>, usize) {
    let first = days_from_civil(2026, 3, 2);
    let start = days_from_civil(2026, 11, 2); // Monday
    let days = sessions(first, days_from_civil(2026, 12, 31), holidays);
    let k = days.iter().position(|d| *d == start).unwrap();
    (days, k)
}

#[test]
fn close_time_is_four_pm_new_york() {
    let d = days_from_civil(2026, 12, 8);
    assert_eq!(close_time(d), d * DAY + 21 * 3600); // EST
    let s = days_from_civil(2026, 7, 8);
    assert_eq!(close_time(s), s * DAY + 20 * 3600); // EDT
    assert!(clock::market_open(close_time(d) - 60));
    assert!(!clock::market_open(close_time(d)));
}

#[test]
fn returns_and_costs_match_a_hand_calculation_and_runs_are_idempotent() {
    let h = home("hand");
    let (days, k) = cal(&[]);
    // Flat until the start, then +10%, -10%.
    let px = |i: usize, _| {
        if i <= k {
            100.0
        } else if i == k + 1 {
            110.0
        } else {
            99.0
        }
    };
    let data = HashMap::from([
        ("AAA".to_string(), series(&days, px)),
        ("SPY".to_string(), series(&days, |i, _| 400.0 + i as f64)),
    ]);
    let load = loader(data);
    let b = half("AAA");
    // Saved during the session of day k: the first close booked is that day's.
    on_save(&h, &b, close_time(days[k]) - 3 * 3600);
    // Before the close: nothing due.
    let st = run_all(
        &h,
        std::slice::from_ref(&b),
        &load,
        close_time(days[k]) + 60,
    );
    assert_eq!((st.lines, st.last_error.clone()), (0, None));
    let st = run_all(&h, std::slice::from_ref(&b), &load, after(days[k]));
    assert_eq!((st.lines, st.last_error.clone()), (1, None), "{st:?}");
    let first = bytes(&h, "half");
    // The same run again books nothing and leaves the file as it was.
    assert_eq!(
        run_all(&h, std::slice::from_ref(&b), &load, after(days[k])).lines,
        0
    );
    assert_eq!(bytes(&h, "half"), first);
    let st = run_all(&h, std::slice::from_ref(&b), &load, after(days[k + 2]));
    assert_eq!(st.lines, 2, "{st:?}");
    assert_eq!(
        run_all(
            &h,
            std::slice::from_ref(&b),
            &load,
            after(days[k + 2]) + 600
        )
        .lines,
        0
    );

    let l = days_of(&h, "half");
    assert_eq!(l.len(), 3);
    assert_eq!(l[0].date, date_of(days[k]));
    // Close k: from cash to 50% AAA, cost on 0.5 of equity moved.
    assert!(close(l[0].turnover, 0.5));
    assert!(close(l[0].equity, 1.0 - 0.5 * COST), "{:?}", l[0]);
    assert!(close(l[0].weights[0].weight, 0.5));
    assert!(
        l[0].decision.contains("AAA: BUY to 50.0% weight"),
        "{}",
        l[0].decision
    );
    // Close k+1: AAA +10%, cash at the engine's flat 2% (no ^IRX), then back to 50%.
    let mut eq = l[0].equity;
    for (line, g) in [(&l[1], 1.1), (&l[2], 0.9)] {
        assert!((line.rf - 0.02).abs() < 1e-12, "{}", line.rf);
        let cash = 1.0 + line.rf / 252.0;
        let gross = 0.5 * g + 0.5 * cash;
        let drift = 0.5 * g / gross;
        let turnover = (0.5 - drift).abs();
        eq *= gross * (1.0 - turnover * COST);
        assert!(close(line.turnover, turnover), "{line:?}");
        assert!(close(line.cost, turnover * COST));
        assert!(close(line.equity, eq), "{} vs {eq}", line.equity);
        assert!(close(line.weights[0].weight, 0.5));
    }
    assert!(close(l[2].day_return, l[2].equity / l[1].equity - 1.0));
    // SPY over the same closes.
    let spy = |i: usize| 400.0 + i as f64;
    assert!(close(l[2].benchmark, spy(k + 2) / spy(k)));
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn a_decision_uses_bars_up_to_its_close_and_earns_the_next_days_return() {
    let (days, k) = cal(&[]);
    // Up, down, up, up, down after the start; after k+5 the future is wild.
    let moves = [1.02, 0.97, 1.03, 1.01, 0.95];
    let path = |wild: bool| {
        let mut p = 100.0;
        let mut v = Vec::new();
        for i in 0..days.len() {
            if i > k && i <= k + moves.len() {
                p *= moves[i - k - 1];
            } else if i > k + moves.len() {
                p *= if wild { 1.5 } else { 0.5 };
            } else {
                p *= 1.0 + 0.001 * ((i % 3) as f64 - 1.0);
            }
            v.push(p);
        }
        v
    };
    let run = |tag: &str, wild: bool| {
        let h = home(tag);
        let p = path(wild);
        let data = HashMap::from([("AAA".to_string(), series(&days, |i, _| p[i]))]);
        let b = flip("AAA");
        on_save(&h, &b, close_time(days[k]) - 3600);
        let st = run_all(&h, &[b], &loader(data), after(days[k + moves.len()]));
        assert_eq!(st.last_error, None);
        (h, p)
    };
    let (h1, p) = run("look-a", false);
    let (h2, _) = run("look-b", true);
    // What happens after the last booked close changes nothing in the ledger.
    let strip = |h: &Path| -> Vec<TrackLine> {
        days_of(h, "flip")
            .into_iter()
            .map(|mut l| {
                l.at = 0;
                l
            })
            .collect()
    };
    assert_eq!(strip(&h1), strip(&h2));
    let l = days_of(&h1, "flip");
    assert_eq!(l.len(), moves.len() + 1);
    for (j, line) in l.iter().enumerate() {
        let i = k + j;
        // Decided on close i: in after an up day, out after a down day.
        let up = p[i] > p[i - 1];
        assert_eq!(
            line.weights[0].weight,
            if up { 1.0 } else { 0.0 },
            "close {j}"
        );
        if j > 0 {
            // Earned on close i: the weight decided at close i-1 times AAA's move.
            let held = l[j - 1].weights[0].weight;
            let g = p[i] / p[i - 1];
            let cash = 1.0 + line.rf / 252.0;
            let gross = held * g + (1.0 - held) * cash;
            let drift = if gross > 0.0 { held * g / gross } else { 0.0 };
            let turnover = (line.weights[0].weight - drift).abs();
            assert!(
                close(line.day_return, gross * (1.0 - turnover * COST) - 1.0),
                "close {j}: {line:?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&h1);
    let _ = std::fs::remove_dir_all(&h2);
}

#[test]
fn holidays_are_skipped_and_a_missing_symbol_day_is_held_flat() {
    let h = home("holiday");
    let (all, k) = cal(&[]);
    let holiday = all[k + 2];
    let (days, _) = cal(&[holiday]);
    let data = HashMap::from([
        ("AAA".to_string(), series(&days, |i, _| 100.0 + i as f64)),
        // BBB misses the day after the holiday.
        (
            "BBB".to_string(),
            series(&days, |i, _| 50.0 * (1.0 + 0.01 * i as f64))
                .into_iter()
                .filter(|b| day_of(b.t) != all[k + 3])
                .collect(),
        ),
    ]);
    let b = blend(serde_json::json!({
        "id": "two", "name": "Two", "description": "", "symbols": ["AAA", "BBB"],
        "nodes": [{"kind": "action", "id": "buy", "act": "buy", "weight": 1.0, "note": ""}],
    }));
    on_save(&h, &b, close_time(all[k]) - 3600);
    let st = run_all(
        &h,
        std::slice::from_ref(&b),
        &loader(data.clone()),
        after(all[k + 5]),
    );
    assert_eq!(st.last_error, None);
    let l = days_of(&h, "two");
    let dates: Vec<String> = l.iter().map(|x| x.date.clone()).collect();
    let want: Vec<String> = [0, 1, 3, 4, 5]
        .iter()
        .map(|j| date_of(all[k + j]))
        .collect();
    assert_eq!(dates, want, "the holiday has no line");
    // The close after the holiday earns AAA's move over both days (from close k+1).
    let aaa = |d: i64| {
        data["AAA"]
            .iter()
            .find(|b| day_of(b.t) == d)
            .unwrap()
            .adj_close
    };
    let bbb = |d: i64| {
        data["BBB"]
            .iter()
            .rfind(|b| day_of(b.t) <= d)
            .unwrap()
            .adj_close
    };
    let w = &l[1].weights;
    let g_a = aaa(all[k + 3]) / aaa(all[k + 1]);
    let gross = w[0].weight * g_a + w[1].weight * 1.0; // BBB has no bar: held flat
    assert!(
        l[2].note.contains("BBB: no price on this close"),
        "{}",
        l[2].note
    );
    let drift = [w[0].weight * g_a / gross, w[1].weight / gross];
    let turnover = (0.5 - drift[0]).abs() + (0.5 - drift[1]).abs();
    assert!(close(
        l[2].equity,
        l[1].equity * gross * (1.0 - turnover * COST)
    ));
    // The next close catches BBB's move up from its last price.
    let w = &l[2].weights;
    let g = [
        aaa(all[k + 4]) / aaa(all[k + 3]),
        bbb(all[k + 4]) / bbb(all[k + 1]),
    ];
    let gross = w[0].weight * g[0] + w[1].weight * g[1];
    let drift = [w[0].weight * g[0] / gross, w[1].weight * g[1] / gross];
    let turnover = (0.5 - drift[0]).abs() + (0.5 - drift[1]).abs();
    assert!(close(
        l[3].equity,
        l[2].equity * gross * (1.0 - turnover * COST)
    ));
    // A weekend or holiday run has nothing to book.
    let before = bytes(&h, "two");
    let sat = all[k + 5] + 1;
    assert_eq!(
        run_all(&h, &[b], &loader(data), sat * DAY + 20 * 3600).lines,
        0
    );
    assert_eq!(bytes(&h, "two"), before);
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn an_edit_ends_the_track_and_starts_a_new_one_without_rewriting_a_line() {
    let h = home("edit");
    let (days, k) = cal(&[]);
    let data = HashMap::from([("AAA".to_string(), series(&days, |i, _| 100.0 + i as f64))]);
    let load = loader(data);
    let b = half("AAA");
    on_save(&h, &b, close_time(days[k]) - 3600);
    run_all(&h, std::slice::from_ref(&b), &load, after(days[k + 2]));
    let v1 = bytes(&h, "half");
    // Saving it unchanged, or renamed, keeps the track.
    on_save(&h, &b, after(days[k + 2]) + 10);
    let mut renamed = b.clone();
    renamed.name = "Half renamed".into();
    on_save(&h, &renamed, after(days[k + 2]) + 20);
    assert_eq!(bytes(&h, "half"), v1);
    // A new weight is a new blend: the old track ends, a new one starts.
    let edited = blend(serde_json::json!({
        "id": "half", "name": "Half", "description": "", "symbols": ["AAA"],
        "nodes": [{"kind": "action", "id": "buy", "act": "buy", "weight": 0.8, "note": ""}],
    }));
    let edit_at = close_time(days[k + 3]) - 3600;
    on_save(&h, &edited, edit_at);
    run_all(&h, std::slice::from_ref(&edited), &load, after(days[k + 4]));
    let v2 = bytes(&h, "half");
    assert!(v2.starts_with(&v1), "earlier lines are never rewritten");
    let ts = tracks(&read_lines(&h, "half"));
    assert_eq!(ts.len(), 2);
    assert_eq!(ts[0].days.len(), 3);
    assert_eq!(
        ts[0].end.as_ref().unwrap().note,
        "blend edited: a new track started"
    );
    assert_ne!(ts[0].id, ts[1].id);
    assert_eq!(ts[1].id, content_hash(&edited));
    assert!(ts[1].end.is_none());
    // The new track starts at the first close after the edit, with its own equity.
    assert_eq!(ts[1].days[0].date, date_of(days[k + 3]));
    assert!(close(ts[1].days[0].equity, 1.0 - 0.8 * COST));
    assert!(ts[1].start.blend_json.contains("0.8"));
    // Turned off, then on: the track ends; a new one (same content) gets a suffixed id.
    set_on(&h, &edited, false, after(days[k + 4]) + 5).unwrap();
    assert!(!is_on(&h, "half"));
    assert_eq!(
        run_all(&h, std::slice::from_ref(&edited), &load, after(days[k + 6])).lines,
        0
    );
    set_on(&h, &edited, true, after(days[k + 6]) + 5).unwrap();
    run_all(&h, std::slice::from_ref(&edited), &load, after(days[k + 7]));
    let ts = tracks(&read_lines(&h, "half"));
    assert_eq!(ts.len(), 3);
    assert_eq!(ts[1].end.as_ref().unwrap().note, "tracking turned off");
    assert_eq!(ts[2].id, format!("{}-2", content_hash(&edited)));
    assert_eq!(ts[2].days.len(), 1);
    assert!(bytes(&h, "half").starts_with(&v2));
    // Deleting the blend ends its open track; the ledger stays.
    on_delete(&h, "half", after(days[k + 7]) + 5);
    let ts = tracks(&read_lines(&h, "half"));
    assert_eq!(ts[2].end.as_ref().unwrap().note, "blend deleted");
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn a_torn_last_line_is_closed_and_skipped_and_nothing_before_it_changes() {
    let h = home("torn");
    let (days, k) = cal(&[]);
    let data = HashMap::from([("AAA".to_string(), series(&days, |i, _| 100.0 + i as f64))]);
    let load = loader(data);
    let b = half("AAA");
    on_save(&h, &b, close_time(days[k]) - 3600);
    run_all(&h, std::slice::from_ref(&b), &load, after(days[k]));
    let mut torn = bytes(&h, "half");
    torn.extend_from_slice(b"{\"kind\":\"day\",\"tra");
    std::fs::write(ledger_path(&h, "half"), &torn).unwrap();
    run_all(&h, std::slice::from_ref(&b), &load, after(days[k + 1]));
    let now = bytes(&h, "half");
    assert!(now.starts_with(&torn));
    assert_eq!(days_of(&h, "half").len(), 2);
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn an_allocating_blend_earns_its_strategys_own_return() {
    let h = home("alloc");
    let (days, k) = cal(&[]);
    let p: Vec<f64> = (0..days.len())
        .map(|i| 100.0 * (1.0 + 0.002 * i as f64) * (1.0 + 0.01 * (i as f64 * 0.9).sin()))
        .collect();
    let data = HashMap::from([
        ("AAA".to_string(), series(&days, |i, _| p[i])),
        ("SPY".to_string(), series(&days, |i, _| 300.0 + i as f64)),
    ]);
    let b = blend(serde_json::json!({
        "id": "alloc", "name": "Alloc", "description": "", "symbols": ["AAA"],
        "nodes": [{"kind": "allocate", "id": "all-in", "note": "",
            "sleeves": [{"strategy": "buy_hold", "symbols": ["AAA"], "params": {}, "weight": 0.6}]}],
    }));
    on_save(&h, &b, close_time(days[k]) - 3600);
    let st = run_all(
        &h,
        std::slice::from_ref(&b),
        &loader(data),
        after(days[k + 3]),
    );
    assert_eq!(st.last_error, None, "{st:?}");
    let l = days_of(&h, "alloc");
    assert_eq!(l.len(), 4);
    assert!(
        l[0].decision.contains("ALLOCATE 60% buy_hold on AAA"),
        "{}",
        l[0].decision
    );
    assert!(close(l[0].turnover, 0.6));
    for j in 1..l.len() {
        // Buy-and-hold, fully invested in its window: its daily return is AAA's.
        let g = p[k + j] / p[k + j - 1];
        let held = l[j - 1].weights[0].weight;
        let cash = 1.0 + l[j].rf / 252.0;
        let gross = held * g + (1.0 - held) * cash;
        // The split is unchanged: no trade back to 60%, the weight drifts.
        assert_eq!(l[j].turnover, 0.0);
        assert!(
            (l[j].equity / l[j - 1].equity - gross).abs() < 1e-6,
            "close {j}"
        );
        assert!((l[j].weights[0].weight - held * g / gross).abs() < 1e-6);
        assert!(close(l[j].weights[0].target, 0.6));
    }
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn catch_up_books_every_missed_close_in_order_and_history_shows_the_track() {
    let h = home("catchup");
    let (days, k) = cal(&[]);
    let data = HashMap::from([
        (
            "AAA".to_string(),
            series(&days, |i, _| {
                100.0 + (i as f64 * 0.3).sin() * 5.0 + i as f64 * 0.1
            }),
        ),
        ("SPY".to_string(), series(&days, |i, _| 300.0 + i as f64)),
    ]);
    let b = half("AAA");
    on_save(&h, &b, close_time(days[k]) - 3600);
    // The app was off for a month: one run books all of it.
    let st = run_all(
        &h,
        std::slice::from_ref(&b),
        &loader(data),
        after(days[k + 24]),
    );
    assert_eq!((st.lines, st.open), (25, 1));
    let l = days_of(&h, "half");
    assert!(l.windows(2).all(|w| w[0].t < w[1].t));
    let s = summaries(&h);
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].days, s[0].open, s[0].on), (25, true, true));
    assert_eq!(s[0].first_date, date_of(days[k]));
    let r = run_by_id(&h, &s[0].run_id).unwrap();
    assert_eq!(r.source, RunSource::Paper);
    assert_eq!(r.bars, "daily");
    assert_eq!(r.t.len(), 25);
    assert!(r.notes[0].starts_with(&format!("forward paper track since {}", date_of(days[k]))));
    assert!(r.notes[0].contains("not a backtest"));
    assert!(r.metrics.total_return != 0.0 && r.metrics.vol > 0.0);
    assert!(close(
        r.benchmark[24],
        (300.0 + (k + 24) as f64) / (300.0 + k as f64)
    ));
    // Fewer than 20 closes: no metrics yet.
    let short = Track {
        days: l[..5].to_vec(),
        ..tracks(&read_lines(&h, "half")).remove(0)
    };
    let r = as_run(&short);
    assert_eq!(r.metrics, Metrics::default());
    assert!(r.notes[1].contains("metrics show after 20"));
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn the_app_tracks_saved_blends_and_lists_tracks_in_the_history() {
    let h = home("app");
    let app =
        AppService::with_crew(&h, bm_agents::Crew::new(h.join("agents"), "false".into())).unwrap();
    let saved = app
        .save_blend(Blend {
            id: String::new(),
            ..half("AAA")
        })
        .unwrap();
    let led = app.blend_track(&saved.id);
    assert!(led.on);
    assert_eq!(led.tracks.len(), 1);
    assert!(led.tracks[0].open);
    let hist = app.blend_history(Some(&saved.id));
    assert_eq!(
        hist.runs[0].source,
        RunSource::Paper,
        "the track comes first"
    );
    let row = hist.blends.iter().find(|b| b.blend_id == saved.id).unwrap();
    assert_eq!(row.runs, 0, "the count stays the backtests");
    let run = app.blend_run(&hist.runs[0].id).unwrap();
    assert_eq!(run.source, RunSource::Paper);
    assert!(
        app.delete_blend_run(&hist.runs[0].id).is_err(),
        "a track can't be deleted"
    );
    let v = app
        .dispatch(
            "set_blend_track",
            serde_json::json!({ "blend_id": saved.id, "on": false }),
        )
        .unwrap();
    assert_eq!(v["on"], false);
    assert_eq!(v["tracks"][0]["open"], false);
    assert!(app
        .dispatch("blend_tracks", Value::Null)
        .unwrap()
        .is_array());
    let feed = app
        .schedule()
        .into_iter()
        .find(|f| f.id == feeds::TRACK)
        .unwrap();
    assert!(feed.enabled, "data only: on by default");
    drop(app);
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn a_reweighting_allocator_follows_its_live_simulation_and_rebalances_on_its_cadence() {
    let h = home("dyn");
    let (days, k) = cal(&[]);
    let wave = |amp: f64, f: f64| -> Vec<f64> {
        (0..days.len())
            .map(|i| 100.0 * (1.0 + 0.001 * i as f64) * (1.0 + amp * (i as f64 * f).sin()))
            .collect()
    };
    let (a, bb) = (wave(0.02, 0.7), wave(0.05, 0.4));
    let data = HashMap::from([
        ("AAA".to_string(), series(&days, |i, _| a[i])),
        ("BBB".to_string(), series(&days, |i, _| bb[i])),
        ("SPY".to_string(), series(&days, |i, _| 300.0 + i as f64)),
    ]);
    let b = blend(serde_json::json!({
        "id": "dyn", "name": "Dyn", "description": "", "symbols": ["AAA"],
        "nodes": [{"kind": "allocate", "id": "both", "note": "",
            "weighting": {"mode": "inverse_vol", "lookback": 20, "rebalance": "monthly", "tilt": 0.0},
            "sleeves": [
                {"strategy": "buy_hold", "symbols": ["AAA"], "params": {}, "weight": 0.5},
                {"strategy": "buy_hold", "symbols": ["BBB"], "params": {}, "weight": 0.5}]}],
    }));
    assert!(b.is_dynamic());
    on_save(&h, &b, close_time(days[k]) - 3600);
    let st = run_all(
        &h,
        std::slice::from_ref(&b),
        &loader(data),
        after(days[k + 25]),
    );
    assert_eq!(st.last_error, None, "{st:?}");
    let l = days_of(&h, "dyn");
    assert_eq!(l.len(), 26);
    // Inverse volatility: the calmer AAA gets the larger share, the total stays 100%.
    let t = &l[0].weights;
    assert!(t[0].target > t[1].target, "{t:?}");
    assert!(close(t[0].target + t[1].target, 1.0));
    assert!(
        l[0].decision.starts_with("`both`: ALLOCATE"),
        "{}",
        l[0].decision
    );
    // On the first close of December the split is set again (monthly), and capital moves.
    let dec = l
        .iter()
        .position(|x| x.date.starts_with("2026-12"))
        .unwrap();
    assert!(
        l[dec].decision.contains("(set at this close)"),
        "{}",
        l[dec].decision
    );
    assert!(l[dec].turnover > 0.0);
    // Between rebalances weights drift and nothing trades.
    assert!(l[1..dec].iter().all(|x| x.turnover == 0.0));
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn the_track_key_ignores_unset_fields_and_names() {
    let b = half("AAA");
    let mut renamed = b.clone();
    renamed.name = "Other".into();
    renamed.description = "new words".into();
    assert_eq!(content_hash(&b), content_hash(&renamed));
    // An optional field written as null (an older or newer file) is the same blend.
    let mut v = serde_json::to_value(&b).unwrap();
    v["nodes"][0]["future_field"] = Value::Null;
    let same: Blend = serde_json::from_value(v).unwrap();
    assert_eq!(content_hash(&b), content_hash(&same));
    assert_ne!(content_hash(&b), content_hash(&half("BBB")));
}
