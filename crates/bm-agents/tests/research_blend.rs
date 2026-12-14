//! Offline tests of blend requests, put filtering, out-of-sample ranking and carry-forward in
//! research rounds (fake runner, fake backtest tools, no network, no claude CLI).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bm_agents::{
    auto_goal, goal_allows_puts, oos_collapse, oos_score, Limits, ResearchCrew, ResearchTools,
    Runner, TurnOutput, TurnRequest, Usage, AUTO_GOALS,
};
use serde_json::{json, Value};

const PUTS: &[&str] = &["cash_secured_put", "wheel", "bull_put_spread"];

struct Tools {
    calls: Mutex<Vec<Value>>,
}

fn metrics(sharpe: f64, cagr: f64) -> Value {
    json!({"cagr": cagr, "total_return": cagr * 4.0, "sharpe": sharpe, "sortino": sharpe, "max_drawdown": 0.3,
           "calmar": 1.0, "vol": 0.3, "win_rate": 0.55, "profit_factor": 1.4, "exposure": 0.8, "trades": 40})
}

impl ResearchTools for Tools {
    fn backtest(&self, req: &Value) -> Value {
        self.calls.lock().unwrap().push(req.clone());
        let kind = req["strategy"].as_str().unwrap_or_default();
        // Blends hold up out of sample; the plain strategy wins in-sample and collapses.
        let (is, oos) = match kind {
            "blend" => (metrics(1.4, 0.35), metrics(1.6, 0.40)),
            "blend_search" => (metrics(1.5, 0.30), metrics(1.1, 0.25)),
            _ => (metrics(2.0, 0.50), metrics(-0.3, -0.05)),
        };
        let mut out = json!({
            "strategy": kind, "name": if kind == "blend" { "Lev trend blend" } else { "Something" },
            "symbols": ["SPY"], "benchmark_symbol": "SPY", "start": "2021-01-04", "end": "2025-01-03",
            "params": {}, "synthetic": false,
            "metrics": metrics(1.2, 0.3), "benchmark_metrics": metrics(0.7, 0.11),
            "is_metrics": is, "oos_metrics": oos, "split_date": "2023-10-02",
            "t": (0..300).map(|i| 1_609_459_200 + i * 86_400).collect::<Vec<i64>>(),
            "equity": (0..300).map(|i| 100_000.0 + i as f64 * 90.0).collect::<Vec<f64>>(),
            "benchmark": (0..300).map(|i| 100_000.0 + i as f64 * 30.0).collect::<Vec<f64>>(),
        });
        if kind == "blend" {
            out["blend"] = req["blend"].clone();
        }
        if kind == "blend_search" {
            out["blend"] = json!({"name": "Search #1: Levered trend", "regime": "SPY", "sma": 200, "vix_max": 0,
                                  "risk_on": [{"strategy": "levered_trend", "symbols": [], "params": {}, "weight": 1.0}],
                                  "risk_off": []});
            out["search"] = json!({"tried": 40, "candidates": [
                {"rank": 1, "name": "Search #1: Levered trend", "is": metrics(1.5, 0.3), "oos": metrics(1.1, 0.25), "held_up": true},
                {"rank": 2, "name": "Search #2: Breakout", "is": metrics(1.4, 0.3), "oos": metrics(0.1, 0.01), "held_up": false}]});
        }
        out
    }

    fn catalog(&self) -> Value {
        json!([
            {"id":"sma_cross","name":"SMA crossover","category":"equity","params":[],"required_symbols":["SPY"],"min_symbols":1,"max_symbols":1,"puts":false},
            {"id":"cash_secured_put","name":"Cash-secured put","category":"options","params":[],"required_symbols":["SPY"],"min_symbols":1,"max_symbols":1,"puts":true}
        ])
    }

    fn trades_puts(&self, req: &Value) -> bool {
        let put = |s: &Value| s["strategy"].as_str().is_some_and(|x| PUTS.contains(&x));
        match req["strategy"].as_str().unwrap_or_default() {
            "blend" => req["blend"]["risk_on"]
                .as_array()
                .into_iter()
                .flatten()
                .any(put),
            "blend_search" => req["search"]["allow_puts"] == true,
            id => PUTS.contains(&id),
        }
    }
}

struct Fake {
    seen: Mutex<Vec<TurnRequest>>,
}

struct Shared(Arc<Fake>);

impl Runner for Shared {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        self.0.seen.lock().unwrap().push(req.clone());
        let p = &req.prompt;
        let text = if p.contains("RESEARCH ROUND - PLAN") {
            r#"```json
{"plan":"aggressive","assignments":[{"unit":"research-2","hypothesis":"levered trend blend"}]}
```"#
        } else if p.contains("TEST REQUEST") {
            r#"```json
{"backtests":[
 {"strategy":"cash_secured_put","symbols":["SPY"]},
 {"strategy":"blend","blend":{"name":"Lev trend","regime":"SPY","sma":200,"vix_max":30,
   "risk_on":[{"strategy":"levered_trend","symbols":[],"params":{},"weight":0.6},{"strategy":"covered_call","symbols":["NVDA"],"params":{"delta":0.3},"weight":0.4}],
   "risk_off":[]},"start":"2020-01-02","end":"2025-01-02"},
 {"strategy":"blend","blend":{"name":"Sneaky","risk_on":[{"strategy":"wheel","weight":1.0}]}},
 {"strategy":"blend_search","search":{"allow_puts":true,"max_sleeves":2}},
 {"strategy":"sma_cross","symbols":["SPY"]}]}
```"#
        } else if p.contains("WRITE-UP") {
            r#"```json
{"findings":[{"backtest":0,"title":"Levered trend blend","writeup":"Holds up out of sample."},
             {"backtest":2,"title":"Fitted crossover","writeup":"Collapsed out of sample."}]}
```"#
        } else {
            r#"```json
{"summary":"blend first","publish":[{"finding":"research-2/0","note":"Best OOS."}]}
```"#
        };
        Ok(TurnOutput {
            text: text.into(),
            usage: Usage {
                input_tokens: 100,
                ..Default::default()
            },
            ..Default::default()
        })
    }
}

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("bm-research-blend-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn crew(name: &str) -> (ResearchCrew, Arc<Fake>) {
    let fake = Arc::new(Fake {
        seen: Mutex::new(vec![]),
    });
    let mut c = ResearchCrew::with_runner(dir(name), Box::new(Shared(fake.clone())));
    c.set_limits(Limits {
        max_backtests_per_researcher: 5,
        ..Limits::default()
    });
    (c, fake)
}

fn tools() -> Tools {
    Tools {
        calls: Mutex::new(vec![]),
    }
}

fn prompts(f: &Fake, marker: &str) -> Vec<String> {
    f.seen
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.prompt.contains(marker))
        .map(|r| r.prompt.clone())
        .collect()
}

#[test]
fn goals_allow_puts_only_when_they_ask_for_them() {
    for g in [
        "test cash-secured puts on IWM",
        "does the wheel beat holding?",
        "put spreads on QQQ",
        "iron condors in low vol",
        "sell puts on NVDA",
    ] {
        assert!(goal_allows_puts(g), "{g}");
    }
    for g in [
        "aggressive leveraged ETF trend",
        "No puts. Covered calls on TSLA",
        "avoid puts, find momentum",
        "momentum without cash-secured puts",
        "put money into the best breakout system",
        "covered calls and long calls",
    ] {
        assert!(!goal_allows_puts(g), "{g}");
    }
}

#[test]
fn auto_goals_rotate_and_ask_for_aggressive_no_put_work() {
    assert_eq!(AUTO_GOALS.len(), 6);
    assert_eq!(auto_goal(0), auto_goal(AUTO_GOALS.len()));
    assert_ne!(auto_goal(0), auto_goal(1));
    let all = AUTO_GOALS.join(" ").to_lowercase();
    for topic in [
        "leveraged",
        "momentum",
        "breakout",
        "covered-call",
        "long-call",
        "blend",
    ] {
        assert!(all.contains(topic), "rotation covers {topic}");
    }
    for g in AUTO_GOALS {
        assert!(!goal_allows_puts(g), "{g}");
        assert!(g.contains("No puts"), "{g}");
    }
}

#[test]
fn oos_score_and_collapse() {
    let r =
        |is: f64, oos: f64| json!({"is_metrics": {"sharpe": is}, "oos_metrics": {"sharpe": oos}});
    assert!(oos_collapse(&r(2.0, -0.3)));
    assert!(oos_collapse(&r(1.2, 0.5)));
    assert!(!oos_collapse(&r(1.2, 0.8)));
    assert!(!oos_collapse(&r(0.3, -0.1)), "nothing to collapse from");
    assert!(!oos_collapse(&json!({})));
    let s = oos_score(&json!({"sharpe": 1.0, "cagr": 0.4})).unwrap();
    assert!((s - 3.0).abs() < 1e-12);
    assert_eq!(oos_score(&json!({})), None);
}

#[test]
fn blends_run_puts_are_dropped_searches_are_capped_and_review_ranks_by_oos() {
    let (c, fake) = crew("round");
    let t = tools();
    let st = c
        .run_round("aggressive leveraged trend, highest Sharpe", &t)
        .unwrap();
    assert!(st.error.is_none(), "{:?}", st.error);
    let calls = t.calls.lock().unwrap();
    // Four researchers each asked for a put strategy, a put blend and a search.
    assert!(
        calls.iter().all(|r| !t.trades_puts(r)),
        "no put request ran"
    );
    assert!(!calls.iter().any(|r| r["strategy"] == "cash_secured_put"));
    let searches: Vec<&Value> = calls
        .iter()
        .filter(|r| r["strategy"] == "blend_search")
        .collect();
    assert_eq!(
        searches.len(),
        Limits::default().max_blend_searches_per_round
    );
    assert!(
        searches.iter().all(|r| r["search"]["allow_puts"] == false),
        "the goal decides about puts, not the request"
    );
    assert_eq!(calls.iter().filter(|r| r["strategy"] == "blend").count(), 4);
    let lines: Vec<&str> = st.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(lines.iter().any(|l| l.contains("trades puts")));
    assert!(lines.iter().any(|l| l.contains("at most 2 blend searches")));
    // Readable labels for blend requests in the log.
    assert!(
        lines
            .iter()
            .any(|l| l.contains("blend \"Lev trend\" (SPY above SMA200, VIX < 30: 60% levered_trend + 40% covered_call on NVDA")),
        "{lines:#?}"
    );
    assert!(lines
        .iter()
        .any(|l| l.contains("blend_search over the aggressive pool")));
    assert!(lines
        .iter()
        .any(|l| l.starts_with("OOS ranking: 1. Levered trend blend")));

    // Prompts: the blend schema, the put rule and the out-of-sample brief.
    let plan = &prompts(&fake, "RESEARCH ROUND - PLAN")[0];
    assert!(plan.contains("BEST OUT-OF-SAMPLE RESULTS SO FAR") && plan.contains("(none yet"));
    assert!(plan.contains("\"strategy\":\"blend\"") && plan.contains("blend_search"));
    assert!(plan.contains("Avoid strategies that buy or sell puts"));
    let ask = &prompts(&fake, "TEST REQUEST")[0];
    assert!(ask.contains("cash_secured_put [puts]") && ask.contains("risk_on"));
    assert!(ask.contains("out-of-sample"));
    let review = &prompts(&fake, "RESEARCH ROUND - REVIEW")[0];
    let first = review.lines().find(|l| l.starts_with("#1 ")).unwrap();
    assert!(first.contains("Levered trend blend"), "{first}");
    assert!(review.contains("OOS COLLAPSE") && review.contains("ranked best out-of-sample first"));
    let blend_at = review.find("Levered trend blend").unwrap();
    let fitted_at = review.find("Fitted crossover").unwrap();
    assert!(
        blend_at < fitted_at,
        "OOS winner listed before the collapse"
    );

    // The published blend sheet keeps its spec, and the next round carries it forward.
    let doc = c.library().get(&st.docs[0]).unwrap();
    assert_eq!(doc.strategy, "blend");
    let spec: Value = serde_json::from_str(&doc.blend).unwrap();
    assert_eq!(spec["sma"], 200);
    let pdf = std::fs::read(c.library().pdf_path(&doc.id)).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    let memory = c.best_so_far(5);
    assert!(memory.starts_with("1. \"Levered trend blend\""), "{memory}");
    assert!(memory.contains("OOS Sharpe 1.60") && memory.contains("\"strategy\":\"blend\""));
    drop(calls);
    c.run_round("aggressive leveraged trend, round two", &tools())
        .unwrap();
    let plan2 = &prompts(&fake, "RESEARCH ROUND - PLAN")[1];
    assert!(
        plan2.contains("1. \"Levered trend blend\"") && !plan2.contains("(none yet"),
        "carried forward"
    );
}

#[test]
fn a_goal_that_asks_for_puts_lets_them_run() {
    let (c, _) = crew("puts");
    let t = tools();
    c.run_round("test cash-secured puts and the wheel", &t)
        .unwrap();
    let calls = t.calls.lock().unwrap();
    assert!(calls.iter().any(|r| r["strategy"] == "cash_secured_put"));
    assert!(calls
        .iter()
        .filter(|r| r["strategy"] == "blend_search")
        .all(|r| r["search"]["allow_puts"] == true));
}
