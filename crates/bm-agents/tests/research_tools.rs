//! Offline tests of the crew's crash-test (`stress`) and catalog-sweep (`sweep`) requests:
//! parsed, capped per round, put strategies left out, results kept out of the findings, a blend
//! that blew up demoted in the ranking, and a summary carried into the next round's prompts
//! (fake runner, fake tools, no network, no claude CLI).

use std::sync::{Arc, Mutex};

use bm_agents::{
    Limits, ResearchCrew, ResearchTools, Runner, TurnOutput, TurnRequest, Usage, MAX_STRESS_SEEDS,
    MAX_SWEEP_CONFIGS, MAX_SWEEP_STRATEGIES, STRESS, SWEEP,
};
use serde_json::{json, Value};

const PUTS: &[&str] = &["cash_secured_put", "wheel"];

struct Tools {
    calls: Mutex<Vec<Value>>,
    /// Every crash test blows up (else only the "Hot 3x" blend does).
    blow_all: bool,
}

fn metrics(sharpe: f64, cagr: f64) -> Value {
    json!({"cagr": cagr, "total_return": cagr * 4.0, "sharpe": sharpe, "sortino": sharpe, "max_drawdown": 0.3,
           "calmar": 1.0, "vol": 0.3, "win_rate": 0.55, "profit_factor": 1.4, "exposure": 0.8, "trades": 40})
}

fn is_put(s: &Value) -> bool {
    s["strategy"].as_str().is_some_and(|x| PUTS.contains(&x))
}

impl ResearchTools for Tools {
    fn backtest(&self, req: &Value) -> Value {
        self.calls.lock().unwrap().push(req.clone());
        match req["strategy"].as_str().unwrap_or_default() {
            STRESS => {
                let hot = req["blend"]["name"] == "Hot 3x";
                let n = if hot || self.blow_all { 3 } else { 0 };
                json!({
                    "strategy": STRESS, "name": req["blend"]["name"], "blend": req["blend"],
                    "seeds": req["seeds"], "label": "Synthetic scenarios, not market data",
                    "blowups": n, "worst_dd": if n > 0 { 0.82 } else { 0.31 },
                    "worst_scenario": "slow_crash_2008",
                    "scenarios": [
                        {"id": "slow_crash_2008", "title": "2008-like", "median_return": -0.4,
                         "median_dd": if n > 0 { 0.82 } else { 0.31 }, "worst_dd": 0.9, "blowups": n, "seeds": 3, "spy_dd": 0.5},
                        {"id": "steady_bull", "title": "Bull", "median_return": 0.6, "median_dd": 0.1,
                         "worst_dd": 0.12, "blowups": 0, "seeds": 3, "spy_dd": 0.1}],
                })
            }
            SWEEP => {
                let ids: Vec<String> =
                    serde_json::from_value(req["strategies"].clone()).unwrap_or_default();
                let rows: Vec<Value> = ids
                    .iter()
                    .filter(|id| id.as_str() != "e")
                    .enumerate()
                    .map(|(k, id)| {
                        json!({"strategy": id, "symbols": ["SPY"], "sharpe": 0.4 + k as f64 * 0.2,
                               "cagr": 0.05 + k as f64 * 0.03, "max_dd": 0.2, "bh_cagr": 0.1,
                               "hit_rate": 0.6, "puts": id == "c", "cfg": "{}"})
                    })
                    .collect();
                json!({"strategy": SWEEP, "rows": rows, "backtests": ids.len() * 2,
                       "skipped": [{"strategy": "e", "symbols": ["XYZ"], "reason": "no history for XYZ"}]})
            }
            kind => {
                let hot = req["blend"]["name"] == "Hot 3x";
                let oos = if hot {
                    metrics(2.0, 0.6)
                } else {
                    metrics(1.0, 0.2)
                };
                json!({
                    "strategy": kind, "name": req["blend"]["name"], "blend": req["blend"],
                    "symbols": ["SPY"], "benchmark_symbol": "SPY", "start": "2021-01-04", "end": "2025-01-03",
                    "params": {}, "synthetic": false,
                    "metrics": metrics(1.2, 0.3), "benchmark_metrics": metrics(0.7, 0.11),
                    "is_metrics": metrics(1.3, 0.3), "oos_metrics": oos, "split_date": "2023-10-02",
                    "t": (0..300).map(|i| 1_609_459_200 + i * 86_400).collect::<Vec<i64>>(),
                    "equity": (0..300).map(|i| 100_000.0 + i as f64 * 90.0).collect::<Vec<f64>>(),
                    "benchmark": (0..300).map(|i| 100_000.0 + i as f64 * 30.0).collect::<Vec<f64>>(),
                })
            }
        }
    }

    fn catalog(&self) -> Value {
        json!([
            {"id":"sma_cross","name":"SMA crossover","category":"equity","params":[],"required_symbols":["SPY"],"min_symbols":1,"max_symbols":1,"puts":false},
            {"id":"cash_secured_put","name":"Cash-secured put","category":"options","params":[],"required_symbols":["SPY"],"min_symbols":1,"max_symbols":1,"puts":true}
        ])
    }

    fn trades_puts(&self, req: &Value) -> bool {
        let any = |v: &Value| v.as_array().into_iter().flatten().any(is_put);
        match req["strategy"].as_str().unwrap_or_default() {
            "blend" | STRESS => any(&req["blend"]["risk_on"]) || any(&req["blend"]["risk_off"]),
            SWEEP => req["strategies"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|s| s.as_str().is_some_and(|x| PUTS.contains(&x))),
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
{"plan":"crash-test the hot blend","assignments":[{"unit":"research-2","hypothesis":"3x rotation vs a calm trend"}]}
```"#
        } else if p.contains("TEST REQUEST") {
            r#"```json
{"backtests":[
 {"strategy":"blend","blend":{"name":"Hot 3x","risk_on":[{"strategy":"lev_rotation","symbols":[],"params":{"guard":0},"weight":1.0}],"risk_off":[]}},
 {"strategy":"blend","blend":{"name":"Calm","risk_on":[{"strategy":"sma_cross","symbols":[],"params":{},"weight":1.0}],"risk_off":[]}},
 {"strategy":"stress","backtest":0},
 {"strategy":"stress","backtest":1,"seeds":9},
 {"strategy":"stress","backtest":7},
 {"strategy":"sweep","strategies":["sma_cross","cash_secured_put","a","b","c","sma_cross","d","e","f"],"max_configs":20}]}
```"#
        } else if p.contains("WRITE-UP") {
            r#"```json
{"findings":[{"backtest":2,"title":"A crash test","writeup":"Not a finding."},
             {"backtest":0,"title":"Hot 3x","writeup":"Best out of sample."},
             {"backtest":1,"title":"Calm","writeup":"Steady."}]}
```"#
        } else {
            r#"```json
{"summary":"calm first","publish":[{"finding":"research-2/1","note":"Survives crashes."},{"finding":"research-2/0","note":"Blew up."}]}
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

fn crew(name: &str) -> (ResearchCrew, Arc<Fake>) {
    let d = std::env::temp_dir().join(format!("bm-research-tools-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let fake = Arc::new(Fake {
        seen: Mutex::new(vec![]),
    });
    let mut c = ResearchCrew::with_runner(d, Box::new(Shared(fake.clone())));
    c.set_limits(Limits {
        max_backtests_per_researcher: 6,
        ..Limits::default()
    });
    (c, fake)
}

fn tools(blow_all: bool) -> Tools {
    Tools {
        calls: Mutex::new(vec![]),
        blow_all,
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
fn stress_and_sweep_requests_are_capped_ranked_and_carried_forward() {
    let (c, fake) = crew("round");
    let t = tools(false);
    let st = c
        .run_round("aggressive 3x trend that survives crashes", &t)
        .unwrap();
    assert!(st.error.is_none(), "{:?}", st.error);
    let lines: Vec<&str> = st.lines.iter().map(|l| l.text.as_str()).collect();
    let calls = t.calls.lock().unwrap();

    // Crash tests: two per round for the whole crew, each on the blend its index named,
    // seeds capped; an index that names no blend is dropped.
    let stress: Vec<&Value> = calls.iter().filter(|r| r["strategy"] == STRESS).collect();
    assert_eq!(stress.len(), Limits::default().max_stress_per_round);
    assert_eq!(stress[0]["blend"]["name"], "Hot 3x");
    assert_eq!(stress[0]["seeds"], 3, "default seeds");
    assert_eq!(stress[1]["blend"]["name"], "Calm");
    assert_eq!(stress[1]["seeds"], MAX_STRESS_SEEDS);
    assert!(
        lines
            .iter()
            .any(|l| l.contains("dropped a crash test of request 7")),
        "{lines:#?}"
    );
    assert!(lines
        .iter()
        .any(|l| l.contains("at most 2 crash tests per round")));
    assert!(lines
        .iter()
        .any(|l| l.contains("stress (crash test, 3 seeds) of blend \"Hot 3x\"")));

    // One sweep for the whole crew: named strategies, no puts, no repeats, capped.
    let sweeps: Vec<&Value> = calls.iter().filter(|r| r["strategy"] == SWEEP).collect();
    assert_eq!(sweeps.len(), Limits::default().max_sweeps_per_round);
    let ids: Vec<&str> = sweeps[0]["strategies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(ids, ["sma_cross", "a", "b", "c", "d", "e"]);
    assert_eq!(ids.len(), MAX_SWEEP_STRATEGIES);
    assert_eq!(sweeps[0]["max_configs"], MAX_SWEEP_CONFIGS);
    assert_eq!(sweeps[0]["allow_puts"], false);
    assert!(
        calls.iter().all(|r| !t.trades_puts(r)),
        "no put request ran"
    );
    assert!(lines
        .iter()
        .any(|l| l.contains("sweep: left out cash_secured_put (puts)")));
    assert!(lines
        .iter()
        .any(|l| l.contains("at most 1 sweeps per round")));

    // The write-up sees both as context; a finding citing a crash test is refused. The
    // write-ups run in parallel, so pick the one whose researcher ran the crash tests (the
    // round's cap leaves none for the others) rather than whichever turn arrived first.
    let writes = prompts(&fake, "WRITE-UP");
    let write = writes
        .iter()
        .find(|w| w.contains("CRASH BLOW-UP, 3 seeds lost 75% or more"))
        .unwrap_or_else(|| panic!("no write-up saw the crash test: {writes:#?}"));
    assert!(write.contains("skipped e: no history for XYZ"));
    assert!(write.contains("never a finding of their own"));
    let docs: Vec<_> = st
        .docs
        .iter()
        .map(|id| c.library().get(id).unwrap())
        .collect();
    assert!(docs.iter().all(|d| d.title != "A crash test"));

    // Ranking: the hot blend has the best OOS score but blew up, so the calm one leads.
    assert!(
        lines.iter().any(|l| l.starts_with("OOS ranking: 1. Calm")
            && l.contains("Hot 3x (OOS Sharpe 2.00, CAGR 60.0%, CRASH BLOW-UP (3 seeds))")),
        "{lines:#?}"
    );
    let review = &prompts(&fake, "RESEARCH ROUND - REVIEW")[0];
    let first = review.lines().find(|l| l.starts_with("#1 ")).unwrap();
    assert!(
        first.contains("\"Calm\"") && first.contains("crash-tested, no blow-up"),
        "{first}"
    );
    assert!(review.contains("CRASH BLOW-UP (3 seeds)"));
    let hot = docs.iter().find(|d| d.title == "Hot 3x").unwrap();
    assert!(hot.caveats.iter().any(|c| c.contains("3 blow-up seeds")));

    // The next round's prompts carry the sweep's best rows (no puts), its skip, and the crash
    // tests, blow-ups first.
    drop(calls);
    let mem = c.recent_tools(false);
    let pos = |s: &str| mem.find(s).unwrap_or_else(|| panic!("{s} in {mem}"));
    assert!(pos("1. d on SPY") < pos("2. b on SPY"), "{mem}");
    assert!(!mem.contains("c on SPY"), "put rows hidden: {mem}");
    assert!(c.recent_tools(true).contains("c on SPY"));
    assert!(mem.contains("e: no history for XYZ"));
    assert!(pos("\"Hot 3x\": 3 blow-up seeds") < pos("\"Calm\": 0 blow-up seeds"));
    assert!(mem.contains("BLOW-UP: add a guard"));
    c.run_round("aggressive 3x trend, round two", &tools(false))
        .unwrap();
    let plan2 = &prompts(&fake, "RESEARCH ROUND - PLAN")[1];
    assert!(plan2.contains("== RECENT SWEEPS AND CRASH TESTS =="));
    assert!(
        plan2.contains("1. d on SPY: OOS Sharpe 1.20 CAGR 17.0%"),
        "{plan2}"
    );
    assert!(plan2.contains("\"Hot 3x\": 3 blow-up seeds"));
    let ask2 = &prompts(&fake, "TEST REQUEST").last().cloned().unwrap();
    assert!(ask2.contains("\"Hot 3x\": 3 blow-up seeds") && ask2.contains("CRASH TEST"));
    // The first round's plan had nothing yet and described both requests and the guard.
    let plan1 = &prompts(&fake, "RESEARCH ROUND - PLAN")[0];
    assert!(plan1.contains("(no sweep or crash test yet)"));
    assert!(plan1.contains("\"strategy\":\"sweep\"") && plan1.contains("\"strategy\":\"stress\""));
    assert!(plan1.contains("\"guard\" param") && plan1.contains("skipped with the reason"));
}

#[test]
fn when_every_blend_blew_up_the_best_out_of_sample_one_still_leads() {
    let (c, _) = crew("allblow");
    let st = c.run_round("aggressive 3x trend", &tools(true)).unwrap();
    let lines: Vec<&str> = st.lines.iter().map(|l| l.text.as_str()).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("OOS ranking: 1. Hot 3x")),
        "{lines:#?}"
    );
}
