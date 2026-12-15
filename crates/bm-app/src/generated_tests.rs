use std::path::Path;

use super::*;
use crate::clock;
use serde_json::json;

const DAY: i64 = 86_400;

/// The lab folder in this repository.
fn repo_lab() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/lab/generated")
}

fn all() -> GenFilter {
    GenFilter::default()
}

fn seed_of(sym: &str) -> u64 {
    sym.bytes()
        .fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64))
}

/// Weekday bars from 2012-01-03 to `last` (days since epoch): a rising wave per symbol, `^VIX`
/// near 18, `^VIX3M` near 20 (contango), `^IRX` at 2%. In memory: no network.
fn series(sym: &str, last: i64) -> Vec<Bar> {
    let seed = (seed_of(sym) % 97) as f64;
    let first = clock::days_from_civil(2012, 1, 3);
    (first..=last)
        .filter(|d| (1..=5).contains(&(d + 4).rem_euclid(7)))
        .enumerate()
        .map(|(k, d)| {
            let x = k as f64;
            let p = match sym {
                "^VIX" => 18.0 + 4.0 * (x * 0.03 + seed).sin(),
                "^VIX3M" => 20.0 + 2.0 * (x * 0.03 + seed).sin(),
                "^IRX" => 2.0,
                _ => {
                    (50.0 + seed)
                        * (1.0 + 0.0004 * x)
                        * (1.0 + 0.08 * (x * 0.02 + seed).sin())
                        * (1.0 + 0.01 * (x * 0.7).sin())
                }
            };
            Bar {
                t: d * DAY + 14 * 3600 + 30 * 60,
                open: p,
                high: p * 1.01,
                low: p * 0.99,
                close: p,
                adj_close: p,
                volume: 1e6,
            }
        })
        .collect()
}

type Data = HashMap<String, Vec<Bar>>;

/// A synthetic feed; `missing` symbols have no data (an error when required).
fn feed(
    missing: Vec<String>,
    last: i64,
) -> impl Fn(&[String], &[String], i64, i64) -> Result<Data, String> {
    move |syms: &[String], required: &[String], _from: i64, _end: i64| {
        let mut out = HashMap::new();
        for s in syms {
            if missing.contains(s) {
                if required.contains(s) {
                    return Err(format!("no history for {s}"));
                }
                continue;
            }
            out.insert(s.clone(), series(s, last));
        }
        Ok(out)
    }
}

#[test]
fn lists_every_rule_with_the_labs_synthetic_metrics() {
    let l = list(Some(repo_lab()), &all());
    let n = n_rules();
    assert!(n >= 2000, "{n}");
    assert_eq!((l.total, l.matched, l.rows.len()), (n, n, n as usize));
    // Rules newer than the lab file (appended since its run) list without metrics.
    assert_eq!(l.lab_rows, lab_rules().min(n), "{:?}", l.lab_error);
    assert!(l.lab_error.is_none(), "{:?}", l.lab_error);
    assert_eq!(l.survivors, 50);
    assert!(l.lab_note.contains("SYNTHETIC"));
    assert_eq!(l.rows[0].id, "gen_0001");
    assert_eq!(l.rows[n as usize - 1].id, format!("gen_{n:04}"));
    let r = &l.rows[0];
    assert_eq!(
        [&r.entry, &r.filter, &r.sizing, &r.exit, &r.vehicle].map(|s| s.as_str()),
        [
            "TSMOM 63d",
            "no filter",
            "equal weight",
            "signal flip",
            "SPY shares"
        ]
    );
    assert_eq!(
        r.label,
        "TSMOM 63d | no filter | equal weight | signal flip | SPY shares"
    );
    let lab = r.lab.as_ref().unwrap();
    assert!((lab.oos_sharpe - 0.4263).abs() < 1e-9 && lab.blowups == 0 && !lab.survivor);
    // Block lists come in the grammar's order.
    // 28 single-index, dual and sector entries, round 20's 53 rotations, then round 22's 8.
    assert_eq!(l.blocks.entry.len(), 28 + 53 + 8);
    assert_eq!(l.blocks.entry[28 + 53], "SuperTrend 10/3 ATR trend");
    assert_eq!(
        l.blocks.exit,
        [
            "signal flip",
            "ATR trail 3x",
            "time stop",
            "drawdown floor 25%",
            "chandelier 3x ATR(22)",
            "profit-take 15% then trail",
            "safe asset cash",
            "safe asset IEF",
            "safe asset TLT"
        ]
    );
    assert_eq!(
        l.blocks.sizing,
        [
            "equal weight",
            "vol target 10%",
            "vol target 20%",
            "ATR risk 2%",
            "inverse vol 63d"
        ]
    );
    // 13 single-index, option and sector vehicles, then the three rotation universes.
    assert_eq!(l.blocks.vehicle.len(), 13 + 3);
    let rot = l
        .rows
        .iter()
        .find(|r| r.vehicle.starts_with("6-asset rotation"))
        .unwrap();
    assert!(!rot.levered && !rot.options && rot.symbols.contains(&"DBC".to_string()));
    // Leverage and option flags.
    let tqqq = l
        .rows
        .iter()
        .find(|r| r.vehicle == "3x QQQ (TQQQ)")
        .unwrap();
    assert!(tqqq.levered && !tqqq.options && tqqq.symbols.contains(&"TQQQ".to_string()));
    let cc = l
        .rows
        .iter()
        .find(|r| r.vehicle == "SPY + covered call")
        .unwrap();
    assert!(cc.options && !cc.levered);
}

#[test]
fn filters_by_block_text_and_survivors_and_sorts() {
    let dir = Some(repo_lab());
    let f = |g: GenFilter| list(dir.clone(), &g);
    let qqq = f(GenFilter {
        vehicle: "QQQ shares".into(),
        ..all()
    });
    assert!(qqq.matched > 0 && qqq.matched < n_rules());
    assert!(qqq.rows.iter().all(|r| r.vehicle == "QQQ shares"));
    let two = f(GenFilter {
        vehicle: "QQQ shares".into(),
        filter: "VIX below VIX3M".into(),
        ..all()
    });
    assert!(two.matched > 0 && two.matched < qqq.matched);
    assert!(two
        .rows
        .iter()
        .all(|r| r.vehicle == "QQQ shares" && r.filter == "VIX below VIX3M"));
    // Words must all appear, in any case.
    let t = f(GenFilter {
        text: "rsi(2) tqqq".into(),
        ..all()
    });
    assert!(t.matched > 0);
    assert!(t
        .rows
        .iter()
        .all(|r| r.entry == "RSI(2) dip in uptrend" && r.vehicle == "3x QQQ (TQQQ)"));
    assert_eq!(
        f(GenFilter {
            text: "gen_0346".into(),
            ..all()
        })
        .matched,
        1
    );
    // Survivors only; sorted best out-of-sample Sharpe first; limited.
    let s = f(GenFilter {
        only_survivors: true,
        sort: GenSort::OosSharpe,
        ..all()
    });
    assert_eq!(s.matched, 50);
    assert!(s.rows.iter().all(|r| r.lab.as_ref().unwrap().survivor));
    let sh: Vec<f64> = s
        .rows
        .iter()
        .map(|r| r.lab.as_ref().unwrap().oos_sharpe)
        .collect();
    assert!(sh.windows(2).all(|w| w[0] >= w[1]));
    let rev = f(GenFilter {
        sort: GenSort::OosSharpe,
        reverse: true,
        limit: 5,
        ..all()
    });
    assert_eq!((rev.matched, rev.rows.len()), (n_rules(), 5));
    let lo: Vec<f64> = rev
        .rows
        .iter()
        .map(|r| r.lab.as_ref().unwrap().oos_sharpe)
        .collect();
    assert!(lo.windows(2).all(|w| w[0] <= w[1]));
    // Smallest worst drawdown first; blocks sort in the grammar's order.
    let dd = f(GenFilter {
        sort: GenSort::WorstDd,
        ..all()
    });
    let d: Vec<f64> = dd
        .rows
        .iter()
        .map_while(|r| r.lab.as_ref().map(|l| l.worst_dd))
        .collect();
    assert_eq!(
        d.len() as u32,
        dd.lab_rows,
        "rules without metrics sort last"
    );
    assert!(d.windows(2).all(|w| w[0] <= w[1]));
    let ex = f(GenFilter {
        sort: GenSort::Exit,
        ..all()
    });
    assert_eq!(ex.rows[0].exit, "signal flip");
    // Round 20's safe-asset exits come after the six exits of the earlier rounds.
    assert_eq!(ex.rows[n_rules() as usize - 1].exit, "safe asset TLT");
}

#[test]
fn without_the_lab_file_the_rules_still_list_with_empty_metrics() {
    let nowhere = std::env::temp_dir().join(format!("bm-gen-none-{}", std::process::id()));
    let l = list(Some(nowhere.clone()), &all());
    assert_eq!((l.total, l.lab_rows, l.survivors), (n_rules(), 0, 0));
    assert!(l.rows.iter().all(|r| r.lab.is_none()));
    assert!(l.lab_error.is_some());
    // Metric sorts and the survivor filter still answer.
    let s = list(
        Some(nowhere.clone()),
        &GenFilter {
            sort: GenSort::OosSharpe,
            ..all()
        },
    );
    assert_eq!(s.rows[0].id, "gen_0001");
    let v = list(
        Some(nowhere),
        &GenFilter {
            only_survivors: true,
            ..all()
        },
    );
    assert_eq!(v.matched, 0);
    // A stale row (same id, another rule) loses its metrics rather than mislabel a rule.
    let text = std::fs::read_to_string(repo_lab().join("generated.csv")).unwrap();
    let stale = text.replacen(
        "gen_0001,TSMOM 63d | no filter | equal weight | signal flip | SPY shares",
        "gen_0001,TSMOM 63d | no filter | equal weight | signal flip | QQQ shares",
        1,
    );
    let d = std::env::temp_dir().join(format!("bm-gen-stale-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("generated.csv"), stale).unwrap();
    let l = list(Some(d.clone()), &all());
    assert_eq!(l.lab_rows, lab_rules().min(n_rules()) - 1);
    assert!(l.rows[0].lab.is_none() && l.lab_error.unwrap().contains("1 rows"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn runs_a_rule_on_a_synthetic_feed_like_a_catalog_strategy() {
    let last = clock::days_from_civil(2024, 6, 28);
    let now = last * DAY + 22 * 3600;
    let load = feed(Vec::new(), last);
    let req = BacktestRequest {
        start: Some(clock::days_from_civil(2015, 1, 2) * DAY),
        ..BacktestRequest::default()
    };
    let r = run_rule("gen_0001", Some(req.clone()), now, &load).unwrap();
    assert_eq!(r.strategy, "gen_0001");
    assert_eq!(r.symbols, ["SPY"]);
    assert_eq!(r.benchmark_symbol, "SPY");
    assert!(r.t.len() > 2000 && r.equity.len() == r.t.len() && r.drawdown.len() == r.t.len());
    assert!(r.metrics.trades > 0, "a 63-day momentum rule trades a wave");
    assert!(r.analytics.yearly.len() >= 9);
    assert!(r.equity.iter().all(|e| e.is_finite() && *e > 0.0));
    // The default window is the last ten years; a label works as an id.
    let d = run_rule(
        "TSMOM 63d | no filter | equal weight | signal flip | SPY shares",
        None,
        now,
        &load,
    )
    .unwrap();
    assert_eq!(d.strategy, "gen_0001");
    // A basket rule reads its nine sector funds.
    let basket = list(
        Some(repo_lab()),
        &GenFilter {
            vehicle: "sector ETFs".into(),
            limit: 1,
            ..all()
        },
    );
    let b = run_rule(&basket.rows[0].id, Some(req.clone()), now, &load).unwrap();
    assert_eq!(b.symbols.len(), 9);
    // Same as running the id through the engine directly.
    let same = bm_backtest::run(
        &BacktestRequest {
            strategy: "gen_0001".into(),
            end: Some(now),
            ..req.clone()
        },
        &load(&["SPY".into(), "^IRX".into()], &["SPY".into()], 0, 0).unwrap(),
    )
    .unwrap();
    assert_eq!(same.equity, r.equity);
}

#[test]
fn a_run_without_data_or_with_a_bad_id_says_so() {
    let last = clock::days_from_civil(2024, 6, 28);
    let now = last * DAY;
    let gone = feed(vec!["QQQ".into()], last);
    let e = run_rule("gen_0346", None, now, &gone).unwrap_err();
    assert!(
        e.contains("market data is unavailable") && e.contains("QQQ"),
        "{e}"
    );
    assert!(run_rule("gen_9999", None, now, &gone)
        .unwrap_err()
        .contains("no generated rule"));
    assert!(run_rule("golden_cross", None, now, &gone)
        .unwrap_err()
        .contains("no generated rule"));
    let bad = BacktestRequest {
        start: Some(now),
        end: Some(now - DAY),
        ..BacktestRequest::default()
    };
    assert!(run_rule("gen_0001", Some(bad), now, &gone)
        .unwrap_err()
        .contains("before the end"));
}

#[test]
fn picked_rules_make_an_unsaved_blend_and_the_app_answers_the_commands() {
    let b = build_blend(
        &GenBlendSpec {
            ids: vec!["gen_0346".into(), "gen_0028".into()],
            ..GenBlendSpec::default()
        },
        1_700_000_000,
    )
    .unwrap();
    assert!(b.id.is_empty() && b.name.starts_with("Generated: gen_0346"));
    let text = bm_blend::render(&b);
    assert!(
        text.contains("gen_0346") && text.contains("gen_0028"),
        "{text}"
    );
    assert!(build_blend(
        &GenBlendSpec {
            ids: vec!["gen_0000".into()],
            ..GenBlendSpec::default()
        },
        0
    )
    .is_err());
    assert!(build_blend(&GenBlendSpec::default(), 0).is_err());

    let h = std::env::temp_dir().join(format!("bm-gen-app-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    let app = AppService::open(&h).unwrap();
    let v = app
        .dispatch(
            "generated_list",
            json!({ "dir": repo_lab().display().to_string(), "filter": { "entry": "TSMOM 63d", "limit": 3 } }),
        )
        .unwrap();
    assert_eq!(v["total"], n_rules());
    assert_eq!(v["rows"].as_array().unwrap().len(), 3);
    assert!(v["matched"].as_u64().unwrap() > 3);
    assert_eq!(v["rows"][0]["entry"], "TSMOM 63d");
    let v = app.dispatch("generated_list", Value::Null).unwrap();
    assert_eq!(v["total"], n_rules());
    // An unknown id fails before any data is asked for.
    assert!(app
        .dispatch("generated_run", json!({ "id": "gen_9999" }))
        .unwrap_err()
        .contains("no generated rule"));
    let v = app
        .dispatch("generated_blend", json!({ "ids": ["gen_0346"] }))
        .unwrap();
    assert_eq!(v["name"], "Generated: gen_0346");
    let _ = std::fs::remove_dir_all(&h);
}

/// How many generated rules there are, as the list counts them.
fn n_rules() -> u32 {
    bm_backtest::generated_specs().len() as u32
}

/// Rules in the repo's lab file (`bm-lab generate` may predate the newest rules).
fn lab_rules() -> u32 {
    let text = std::fs::read_to_string(repo_lab().join("generated.csv")).unwrap();
    text.lines()
        .filter(|l| l.starts_with("SYNTHETIC,") || l.starts_with("REAL,"))
        .count() as u32
}
