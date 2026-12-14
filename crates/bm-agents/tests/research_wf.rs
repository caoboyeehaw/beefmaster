//! Offline test of walk-forward blend search requests in a research round: capped at one per
//! round for the whole crew, the round's put setting applied, labelled in the log and offered
//! in the request schema (fake runner, fake tools, no network, no claude CLI).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use bm_agents::{
    Limits, ResearchCrew, ResearchTools, Runner, TurnOutput, TurnRequest, Usage, BLEND_WALK_FORWARD,
};
use serde_json::{json, Value};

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
        let mut out = json!({
            "strategy": kind, "name": "Walk-forward blend search, 6 windows",
            "symbols": ["SPY"], "benchmark_symbol": "SPY", "start": "2021-01-04", "end": "2025-01-03",
            "params": {}, "synthetic": false,
            "metrics": metrics(1.1, 0.3), "benchmark_metrics": metrics(0.7, 0.11),
            "is_metrics": metrics(1.6, 0.4), "oos_metrics": metrics(1.1, 0.3), "split_date": "2022-01-03",
            "t": (0..300).map(|i| 1_609_459_200 + i * 86_400).collect::<Vec<i64>>(),
            "equity": (0..300).map(|i| 1.0 + i as f64 * 0.001).collect::<Vec<f64>>(),
            "benchmark": (0..300).map(|i| 1.0 + i as f64 * 0.0005).collect::<Vec<f64>>(),
        });
        if kind == BLEND_WALK_FORWARD {
            out["blend"] = json!({"name": "WF pick: Levered trend", "regime": "SPY", "sma": 200, "vix_max": 0,
                                  "risk_on": [{"strategy": "levered_trend", "symbols": [], "params": {}, "weight": 1.0}],
                                  "risk_off": []});
        }
        out
    }

    fn catalog(&self) -> Value {
        json!([{"id":"sma_cross","name":"SMA crossover","category":"equity","params":[],"required_symbols":["SPY"],"min_symbols":1,"max_symbols":1,"puts":false}])
    }

    fn trades_puts(&self, req: &Value) -> bool {
        req["search"]["allow_puts"] == true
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
{"plan":"walk forward","assignments":[{"unit":"research-2","hypothesis":"re-picked blends"}]}
```"#
        } else if p.contains("TEST REQUEST") {
            r#"```json
{"backtests":[
 {"strategy":"blend_walk_forward","search":{"allow_puts":true,"max_sleeves":2},"wf":{"train_days":504,"test_days":63}},
 {"strategy":"blend_walk_forward","search":{},"wf":{"train_days":252,"test_days":21}},
 {"strategy":"sma_cross","symbols":["SPY"]}]}
```"#
        } else if p.contains("WRITE-UP") {
            r#"```json
{"findings":[{"backtest":0,"title":"Re-picked blend","writeup":"Out of sample all the way."}]}
```"#
        } else {
            r#"```json
{"summary":"walk-forward first","publish":[{"finding":"research-2/0","note":"Honest test."}]}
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
    let d = std::env::temp_dir().join(format!("bm-research-wf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn walk_forward_requests_run_once_per_round_without_puts() {
    let fake = Arc::new(Fake {
        seen: Mutex::new(vec![]),
    });
    let c = ResearchCrew::with_runner(dir("cap"), Box::new(Shared(fake.clone())));
    let t = Tools {
        calls: Mutex::new(vec![]),
    };
    let st = c
        .run_round("aggressive blends that keep re-picking", &t)
        .unwrap();
    assert!(st.error.is_none(), "{:?}", st.error);
    let calls = t.calls.lock().unwrap();
    let wf: Vec<&Value> = calls
        .iter()
        .filter(|r| r["strategy"] == BLEND_WALK_FORWARD)
        .collect();
    assert_eq!(
        wf.len(),
        Limits::default().max_blend_walk_forwards_per_round
    );
    assert_eq!(wf.len(), 1);
    assert_eq!(
        wf[0]["search"]["allow_puts"], false,
        "the goal decides about puts, not the request"
    );
    assert!(calls.iter().any(|r| r["strategy"] == "sma_cross"));
    let lines: Vec<&str> = st.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("at most 1 walk-forward blend searches per round")),
        "{lines:#?}"
    );
    assert!(lines.iter().any(
        |l| l.contains("blend_walk_forward over the aggressive pool (train 504 / test 63 days")
    ));
    let ask: Vec<String> = fake
        .seen
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.prompt.contains("TEST REQUEST"))
        .map(|r| r.prompt.clone())
        .collect();
    assert!(
        ask[0].contains("\"strategy\":\"blend_walk_forward\"") && ask[0].contains("WALK-FORWARD")
    );
}
