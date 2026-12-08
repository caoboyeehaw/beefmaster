//! End-to-end: one agent turn -> proposal -> risk engine -> paper fill -> journal + blackboard.
//! `scripted_*` uses a scripted runner (no `claude`) but live Yahoo quotes, so it needs the
//! network: `cargo test -p bm-app --test solo -- --ignored`.
//! `real_haiku_*` drives the real `claude` CLI (needs `claude` logged in).

use bm_agents::{Crew, Runner, TurnOutput, TurnRequest, Usage};
use bm_app::AppService;
use bm_core::OrderStatus;
use serde_json::{json, Value};

struct Scripted;

impl Runner for Scripted {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        assert!(req.prompt.contains("MARKET CONTEXT"));
        Ok(TurnOutput {
            session_id: Some("scripted".into()),
            text: r#"SPY is above its 200-day average. ```json
{"posts":[{"kind":"idea","text":"buy 2 SPY on trend"}],"backtests":[],
 "orders":[{"legs":[{"instrument":{"kind":"stock","symbol":"SPY"},"side":"buy","qty":2}],"rationale":"SPY above sma200"}]}
```"#
                .into(),
            usage: Usage {
                input_tokens: 1000,
                ..Default::default()
            },
            context_tokens: 1000,
            is_error: false,
            error: None,
        })
    }
}

fn home(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bm-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn check_trade(app: &AppService, out: &Value, account: &str) {
    let orders = out["orders"].as_array().expect("orders");
    assert!(!orders.is_empty(), "agent proposed nothing: {out}");
    let o = &orders[0];
    assert_eq!(o["request"]["account"], account);
    assert_eq!(o["status"], "filled", "order not filled: {o}");

    let accts: Vec<bm_core::Account> =
        serde_json::from_value(app.dispatch("accounts", json!({})).unwrap()).unwrap();
    let a = accts.iter().find(|a| a.id == account).unwrap();
    assert!(a.cash < bm_core::STARTING_CASH, "cash did not move");
    assert!(!a.positions.is_empty(), "no position");

    let journal = app.dispatch("journal", json!({"limit": 20})).unwrap();
    let kinds: Vec<&str> = journal
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|j| j["kind"].as_str())
        .collect();
    assert!(
        kinds.contains(&"order") && kinds.contains(&"agent"),
        "{kinds:?}"
    );

    let board = app.dispatch("blackboard", json!({"limit": 20})).unwrap();
    assert!(
        board.to_string().contains("FILLED"),
        "fill not posted to blackboard"
    );
}

#[test]
#[ignore]
fn scripted_agent_buys_spy_with_live_quotes() {
    let h = home("scripted");
    let crew = Crew::with_runner(h.join("agents"), Box::new(Scripted));
    let app = AppService::with_crew(&h, crew).unwrap();
    let out = app.run_solo("agent-1", None).unwrap();
    check_trade(&app, &out, "agent-1");
    let o: bm_core::Order = serde_json::from_value(out["orders"][0].clone()).unwrap();
    assert_eq!(o.status, OrderStatus::Filled);
    assert!(o.fill_prices[0] > 0.0);
}

/// One real Haiku turn: it reads live Yahoo context and trades its own paper account.
#[test]
#[ignore]
fn real_haiku_makes_one_stock_trade() {
    let h = std::env::var("BEEFMASTER_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| home("haiku"));
    let app = AppService::open(&h).unwrap();
    let out = app.run_solo("agent-1", None).expect("solo turn");
    eprintln!("{}", serde_json::to_string_pretty(&out).unwrap());
    assert!(
        out["report"]["errors"].as_array().is_none_or(Vec::is_empty),
        "agent errors: {}",
        out["report"]["errors"]
    );
    check_trade(&app, &out, "agent-1");
}
