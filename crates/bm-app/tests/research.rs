//! Research-crew commands through `AppService::dispatch`. The offline tests need no network;
//! `scripted_round_*` runs real backtests on live Yahoo history with a scripted runner:
//! `cargo test -p bm-app --test research -- --ignored`.

use bm_agents::{ResearchCrew, Runner, TurnOutput, TurnRequest, Usage};
use bm_app::AppService;
use serde_json::{json, Value};

struct Scripted;

impl Runner for Scripted {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        let p = &req.prompt;
        let text = if p.contains("- PLAN") {
            r#"```json
{"plan":"p","assignments":[{"agent":"research-2","hypothesis":"trend"},{"agent":"research-3","hypothesis":"reversion"}]}
```"#
        } else if p.contains("TEST REQUEST") {
            r#"```json
{"backtests":[{"strategy":"golden_cross","symbols":["SPY"],"params":{},"start":"2019-01-02","end":"2025-01-02"},
              {"strategy":"not_a_strategy","symbols":["SPY"]}]}
```"#
        } else if p.contains("WRITE-UP") {
            r#"```json
{"findings":[{"backtest":0,"title":"Golden cross on SPY","writeup":"Numbers as given.","caveats":["one index"]}]}
```"#
        } else {
            r#"```json
{"summary":"s","publish":[{"finding":"research-2/0","note":"ok"},{"finding":"research-3/0","note":"ok"}]}
```"#
        };
        Ok(TurnOutput {
            text: text.into(),
            usage: Usage {
                input_tokens: 100,
                ..Default::default()
            },
            is_error: false,
            ..Default::default()
        })
    }
}

fn app(name: &str) -> AppService {
    let d = std::env::temp_dir().join(format!("bm-app-research-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let a = AppService::open(&d).unwrap();
    a.with_research(ResearchCrew::with_runner(
        d.join("research"),
        Box::new(Scripted),
    ))
}

#[test]
fn agents_config_docs_commands() {
    let a = app("cmds");
    let agents = a.dispatch("research_agents", json!({})).unwrap();
    let agents = agents.as_array().unwrap();
    assert_eq!(agents.len(), 7);
    assert_eq!(agents.iter().filter(|x| x["enabled"] == true).count(), 5);
    assert_eq!(
        (agents[0]["model"].as_str(), agents[0]["effort"].as_str()),
        (Some("opus"), Some("medium"))
    );

    let out = a
        .dispatch(
            "set_research_agent",
            json!({"id":"research-4","enabled":true,"model":"haiku"}),
        )
        .unwrap();
    assert_eq!(out[3]["enabled"], true);
    assert_eq!(out[3]["model"], "haiku");
    assert!(a
        .dispatch(
            "set_research_agent",
            json!({"id":"research-4","model":"gpt-9"})
        )
        .is_err());

    assert_eq!(a.dispatch("research_docs", json!({})).unwrap(), json!([]));
    assert!(a.dispatch("research_doc", json!({"id":"../x"})).is_err());
    assert!(a.dispatch("research_pdf", json!({"id":"nope"})).is_err());
    assert!(a
        .dispatch("research_open_pdf", json!({"id":"nope"}))
        .is_err());
    assert!(a.dispatch("run_research", json!({"goal":""})).is_err());
    let st = a.dispatch("research_status", json!({})).unwrap();
    assert_eq!(st["running"], false);
}

#[test]
fn connection_web_has_a_research_node() {
    let a = app("web");
    let links = a.connections(false);
    let l = links
        .iter()
        .find(|l| l.id == "research_agents")
        .expect("research link");
    assert_eq!(l.parent, "agents");
    assert!(
        l.detail.contains("5 of 7 enabled") && l.detail.contains("opus"),
        "{}",
        l.detail
    );
}

#[test]
#[ignore = "needs network (Yahoo history)"]
fn scripted_round_runs_real_backtests_and_writes_a_pdf() {
    let a = app("round");
    let st = a
        .dispatch("run_research", json!({"goal":"trend ideas"}))
        .unwrap();
    assert_eq!(st["error"], Value::Null, "{st}");
    let docs = st["docs"].as_array().unwrap();
    assert!(!docs.is_empty(), "{st}");
    let id = docs[0].as_str().unwrap();
    let doc = a.dispatch("research_doc", json!({"id": id})).unwrap();
    assert_eq!(doc["strategy"], "golden_cross");
    assert!(doc["is_metrics"].is_object() && doc["oos_metrics"].is_object());
    assert!(doc["equity"].as_array().unwrap().len() > 50);
    assert!(doc["metrics"]["trades"].as_u64().unwrap() > 0);
    let pdf = a.dispatch("research_pdf", json!({"id": id})).unwrap();
    assert!(
        pdf["base64"].as_str().unwrap().starts_with("JVBERi0x"),
        "PDF magic"
    ); // "%PDF-1"
}

/// The Research dump (the old research issues, compiled into the app) lists and opens reports.
#[test]
fn research_dump_lists_and_opens_reports() {
    let d = std::env::temp_dir().join(format!("bm-app-research-dump-{}", std::process::id()));
    let a = AppService::open(&d).unwrap();
    let list = a.dispatch("research_dump", Value::Null).unwrap();
    let list = list.as_array().unwrap();
    assert!(list.len() >= 17, "{}", list.len());
    let id = list[0]["id"].as_str().unwrap().to_owned();
    let d = a
        .dispatch("research_dump_doc", json!({ "id": id }))
        .unwrap();
    assert!(d["markdown"].as_str().unwrap().len() > 1000);
    assert_eq!(d["entry"]["id"], id);
    assert!(a
        .dispatch("research_dump_doc", json!({ "id": "nope" }))
        .is_err());
}
