//! The code viewer commands: offline, no network.

use bm_app::AppService;
use serde_json::json;

/// A fresh state dir per call: tests run in parallel, so one must never clear another's.
fn home() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("bm-app-source-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn code_viewer_serves_strategy_source() {
    let app = AppService::open(&home()).unwrap();
    let files = app.dispatch("source_files", json!({})).unwrap();
    let files = files.as_array().unwrap();
    assert!(files
        .iter()
        .any(|f| f["path"] == "crates/bm-backtest/src/engine.rs"));

    let span = app
        .dispatch("strategy_source", json!({"id": "golden_cross"}))
        .unwrap();
    let file = files.iter().find(|f| f["path"] == span["path"]).unwrap();
    let lines: Vec<&str> = file["text"].as_str().unwrap().lines().collect();
    let (a, b) = (
        span["start_line"].as_u64().unwrap() as usize,
        span["end_line"].as_u64().unwrap() as usize,
    );
    assert!(lines[a - 1..b].join("\n").contains("id: \"golden_cross\""));

    let err = app
        .dispatch("strategy_source", json!({"id": "nope"}))
        .unwrap_err();
    assert!(err.contains("unknown strategy"), "{err}");
}

#[test]
fn connections_web_lists_every_link_without_secrets() {
    let app = AppService::open(&home().join("conn")).unwrap();
    let v = app.dispatch("connections", json!({})).unwrap();
    let ids: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    for want in [
        "app",
        "broker",
        "database",
        "alpaca",
        "market_data",
        "agents",
        "scheduler",
        "claude_cli",
        "claude_account",
    ] {
        assert!(ids.contains(&want), "missing {want}: {ids:?}");
    }
    let text = v.to_string();
    // An email has a word character right before '@' (npm's "@scope/pkg" does not).
    let b = text.as_bytes();
    let email = (1..b.len()).any(|i| b[i] == b'@' && b[i - 1].is_ascii_alphanumeric());
    assert!(!email, "no account email in the web: {text}");
}

#[test]
fn agent_profiles_list_both_crews_with_skills() {
    let app = AppService::open(&home().join("profiles")).unwrap();
    let p = app.dispatch("agent_profiles", json!({})).unwrap();
    let p = p.as_array().unwrap();
    assert_eq!(p.len(), 12, "5 trading + 7 research");
    assert_eq!(p.iter().filter(|x| x["team"] == "trading").count(), 5);
    let zefa = p.iter().find(|x| x["id"] == "research-7").unwrap();
    assert_eq!(
        (&zefa["name"], &zefa["model"], &zefa["effort"]),
        (&json!("Zefa"), &json!("opus"), &json!("max"))
    );
    let strike = p.iter().find(|x| x["id"] == "research-6").unwrap();
    assert_eq!(strike["name"], "Strike");
    assert!(strike["enabled"].as_bool().unwrap());
    for x in p {
        assert!(
            x["skill"].as_str().unwrap().starts_with("# "),
            "{}",
            x["id"]
        );
        assert!(x["specialties"].as_array().unwrap().len() >= 3);
        assert!(x["context_cap"].as_u64().unwrap() > 0);
    }
    // Trading profiles carry their paper account in the track record.
    let mo = p.iter().find(|x| x["id"] == "agent-1").unwrap();
    assert!(mo["stats"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["label"] == "Paper equity"));
}

#[test]
fn strategy_about_covers_the_catalog_and_open_url_only_opens_its_sources() {
    let app = AppService::open(&home().join("about")).unwrap();
    let a = app.dispatch("strategy_about", json!({})).unwrap();
    let a = a.as_array().unwrap();
    let catalog = app.dispatch("catalog", json!({})).unwrap();
    assert_eq!(a.len(), catalog.as_array().unwrap().len());
    assert!(a.iter().all(|x| !x["entry"].as_str().unwrap().is_empty()));
    let ibs = a.iter().find(|x| x["id"] == "ibs_reversion").unwrap();
    assert!(ibs["sources"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["url"] == "https://arxiv.org/abs/2306.12434"));
    assert!(!ibs["conclusions"].as_array().unwrap().is_empty());
    // Never an arbitrary URL from the UI (rejected before anything is launched).
    let err = app
        .dispatch("open_url", json!({ "url": "https://example.com/&calc" }))
        .unwrap_err();
    assert!(err.contains("not one of the catalog's sources"), "{err}");
}

#[test]
fn feed_schedule_lists_every_feed_and_clamps_and_persists_changes() {
    let dir = home().join("schedule");
    let app = AppService::open(&dir).unwrap();
    let s = app.dispatch("schedule", json!({})).unwrap();
    let s = s.as_array().unwrap();
    let ids: Vec<&str> = s.iter().map(|f| f["id"].as_str().unwrap()).collect();
    for id in ["news:BBC World", "news:Yahoo symbols", "quotes", "crew"] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    let crew = s.iter().find(|f| f["id"] == "crew").unwrap();
    assert_eq!(crew["interval_secs"], 15 * 60);
    // Below the minimum: clamped. Persisted for the next process.
    app.dispatch(
        "set_schedule",
        json!({ "id": "news:BBC World", "interval_secs": 5, "enabled": false }),
    )
    .unwrap();
    let again = AppService::open(&dir).unwrap();
    let s = again.dispatch("schedule", json!({})).unwrap();
    let bbc = s
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "news:BBC World")
        .unwrap()
        .clone();
    assert_eq!(
        (bbc["interval_secs"].as_u64(), bbc["enabled"].as_bool()),
        (Some(60), Some(false))
    );
    assert!(again
        .dispatch("set_schedule", json!({ "id": "nope" }))
        .is_err());
    let st = again.dispatch("scheduler", json!({})).unwrap();
    assert_eq!(st["cycle_minutes"], 15);
}

struct EchoRunner(std::sync::Mutex<Vec<String>>);
impl bm_agents::Runner for EchoRunner {
    fn run(&self, req: &bm_agents::TurnRequest) -> Result<bm_agents::TurnOutput, String> {
        self.0.lock().unwrap().push(req.prompt.clone());
        Ok(bm_agents::TurnOutput {
            session_id: Some("chat-1".into()),
            text: "Paper only, but here is my view.".into(),
            context_tokens: 900,
            ..Default::default()
        })
    }
}

#[test]
fn agent_chat_sends_account_context_and_keeps_the_thread() {
    let mut app = AppService::open(&home().join("chat")).unwrap();
    let runner = std::sync::Arc::new(EchoRunner(std::sync::Mutex::new(Vec::new())));
    struct Shared(std::sync::Arc<EchoRunner>);
    impl bm_agents::Runner for Shared {
        fn run(&self, req: &bm_agents::TurnRequest) -> Result<bm_agents::TurnOutput, String> {
            self.0.run(req)
        }
    }
    app.set_chat_runner(Box::new(Shared(runner.clone())));
    let t = app
        .dispatch(
            "agent_chat_send",
            json!({ "agent": "agent-1", "message": "What would you buy?" }),
        )
        .unwrap();
    assert_eq!(t["messages"].as_array().unwrap().len(), 2);
    assert_eq!(t["messages"][1]["role"], "agent");
    assert!(runner.0.lock().unwrap()[0].contains("Your paper account agent-1"));
    let again = app
        .dispatch("agent_chat", json!({ "agent": "agent-1" }))
        .unwrap();
    assert_eq!(again["messages"].as_array().unwrap().len(), 2);
    assert!(app
        .dispatch("agent_chat", json!({ "agent": "nobody" }))
        .is_err());
    let cleared = app
        .dispatch("agent_chat_clear", json!({ "agent": "agent-1" }))
        .unwrap();
    assert!(cleared["messages"].as_array().unwrap().is_empty());
}

#[test]
fn helper_defaults_to_sonnet_medium_and_sees_the_ui_snapshot() {
    let mut app = AppService::open(&home().join("helper")).unwrap();
    let runner = std::sync::Arc::new(EchoRunner(std::sync::Mutex::new(Vec::new())));
    struct Shared(std::sync::Arc<EchoRunner>);
    impl bm_agents::Runner for Shared {
        fn run(&self, req: &bm_agents::TurnRequest) -> Result<bm_agents::TurnOutput, String> {
            self.0.run(req)
        }
    }
    app.set_chat_runner(Box::new(Shared(runner.clone())));
    let s = app.dispatch("helper_settings", json!({})).unwrap();
    assert_eq!(
        (s["model"].as_str(), s["effort"].as_str()),
        (Some("sonnet"), Some("medium"))
    );
    assert!(s["code_dir"].is_null());
    let t = app
        .dispatch(
            "agent_chat_send",
            json!({ "agent": "helper", "message": "Where do I set feed intervals?", "ui": "tab: News\nscheduler-status: Feed scheduler" }),
        )
        .unwrap();
    assert_eq!(
        (
            t["name"].as_str(),
            t["model"].as_str(),
            t["can_edit"].as_bool()
        ),
        (Some("Claude"), Some("sonnet"), Some(false))
    );
    let prompt = runner.0.lock().unwrap()[0].clone();
    assert!(prompt.contains("== UI SNAPSHOT ==\ntab: News") && prompt.contains("Paper accounts:"));
    let bad = json!({ "settings": { "model": "gpt", "effort": "medium", "code_dir": null } });
    assert!(app.dispatch("set_helper_settings", bad).is_err());
    let missing = json!({ "settings": { "model": "opus", "effort": "high", "code_dir": "Z:/no/such/folder" } });
    assert!(app.dispatch("set_helper_settings", missing).is_err());
    let dir = home().join("helper-code");
    std::fs::create_dir_all(&dir).unwrap();
    let ok = json!({ "settings": { "model": "opus", "effort": "high", "code_dir": dir.to_string_lossy() } });
    app.dispatch("set_helper_settings", ok).unwrap();
    let t = app
        .dispatch("agent_chat", json!({ "agent": "helper" }))
        .unwrap();
    assert_eq!(
        (t["model"].as_str(), t["can_edit"].as_bool()),
        (Some("opus"), Some(true))
    );
}

#[test]
fn pools_and_roster_add_rename_share_and_delete() {
    let app = AppService::open(&home().join("pools")).unwrap();
    let pool = app
        .dispatch(
            "create_pool",
            json!({ "label": "Growth pot", "cash": 50000 }),
        )
        .unwrap();
    let pid = pool["id"].as_str().unwrap().to_string();
    assert_eq!(
        (pool["label"].as_str(), pool["cash"].as_f64()),
        (Some("Growth pot"), Some(50000.0))
    );
    // Two agents share the new pool.
    let a = app
        .dispatch("add_agent", json!({ "agent": { "name": "Ziggy", "pool": pid, "animal": "zebra", "colors": ["#ffffff", "#111111"] } }))
        .unwrap();
    assert_eq!(
        (a["id"].as_str(), a["pool"].as_str(), a["animal"].as_str()),
        (Some("agent-6"), Some(pid.as_str()), Some("zebra"))
    );
    app.dispatch(
        "update_agent",
        json!({ "id": "agent-1", "patch": { "pool": pid, "name": "Momo" } }),
    )
    .unwrap();
    let agents = app.dispatch("agents", json!({})).unwrap();
    let in_pool: Vec<&str> = agents
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["pool"] == pid.as_str())
        .map(|x| x["name"].as_str().unwrap())
        .collect();
    assert_eq!(in_pool, ["Momo", "Ziggy"]);
    // Chat uses the live roster name.
    assert_eq!(
        app.dispatch("agent_chat", json!({ "agent": "agent-1" }))
            .unwrap()["name"],
        "Momo"
    );
    // Bad input is refused.
    assert!(app
        .dispatch(
            "add_agent",
            json!({ "agent": { "name": "X", "pool": "nope" } })
        )
        .is_err());
    assert!(app
        .dispatch(
            "update_agent",
            json!({ "id": "agent-1", "patch": { "colors": ["red"] } })
        )
        .is_err());
    // Deleting the pool moves its agents to the first remaining pool.
    let d = app.dispatch("delete_pool", json!({ "id": pid })).unwrap();
    assert_eq!(d["moved"].as_array().unwrap().len(), 2);
    let to = d["moved_to"].as_str().unwrap();
    let agents = app.dispatch("agents", json!({})).unwrap();
    assert!(agents
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["name"] == "Ziggy" || x["name"] == "Momo")
        .all(|x| x["pool"] == to));
    // Delete an agent; ids are not reused.
    app.dispatch("delete_agent", json!({ "id": "agent-6" }))
        .unwrap();
    let b = app
        .dispatch(
            "add_agent",
            json!({ "agent": { "name": "Bo", "pool": to } }),
        )
        .unwrap();
    assert_eq!(b["id"], "agent-7");
    let s = app
        .dispatch("set_ensemble_pool", json!({ "pool": to }))
        .unwrap();
    assert_eq!(s["ensemble_pool"].as_str(), Some(to));
}

#[test]
fn action_limiter_validates_persists_and_tightens_risk() {
    let dir = home().join("limiter");
    let app = AppService::open(&dir).unwrap();
    let mut l = app.dispatch("action_limits", json!({})).unwrap();
    assert_eq!(l["agents_can_trade"], true);
    l["risk"]["max_position_pct"] = json!(0.9);
    assert!(
        app.dispatch("set_action_limits", json!({ "limits": l }))
            .is_err(),
        "above the ceiling"
    );
    l["risk"]["max_position_pct"] = json!(0.01);
    l["agents_can_trade"] = json!(false);
    app.dispatch("set_action_limits", json!({ "limits": l }))
        .unwrap();
    drop(app);
    let app = AppService::open(&dir).unwrap();
    let l = app.dispatch("action_limits", json!({})).unwrap();
    assert_eq!(
        (
            l["risk"]["max_position_pct"].as_f64(),
            l["agents_can_trade"].as_bool()
        ),
        (Some(0.01), Some(false))
    );
}

#[test]
fn blends_save_follow_delete_and_pool_mix_shares() {
    let app = AppService::open(&home().join("blends")).unwrap();
    // A new install starts with the starter blends.
    let all = app.dispatch("blends", json!({})).unwrap();
    let ids: Vec<&str> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "trend-guard",
            "dip-with-judgment",
            "calm-markets",
            "weekly-momentum",
            "rsi-swing",
            "month-end-vol"
        ]
    );

    // Save a new one: the id comes from the name; symbols are normalized.
    let mut b = all[0].clone();
    b["id"] = json!("");
    b["name"] = json!("My Trend!");
    b["symbols"] = json!(["qqq", " spy"]);
    let saved = app.dispatch("save_blend", json!({ "blend": b })).unwrap();
    assert_eq!(saved["id"], "my-trend");
    assert_eq!(saved["symbols"], json!(["QQQ", "SPY"]));
    let again = app.dispatch("save_blend", json!({ "blend": b })).unwrap();
    assert_eq!(again["id"], "my-trend-2");
    let mut bad = b.clone();
    bad["graph"] = json!({"nodes": [], "wires": []});
    let err = app
        .dispatch("save_blend", json!({ "blend": bad }))
        .unwrap_err();
    assert!(err.contains("at least one node"), "{err}");

    // An agent follows it: delete is refused until the agent lets go.
    let err = app
        .dispatch(
            "update_agent",
            json!({"id": "agent-1", "patch": {"blend": "nope"}}),
        )
        .unwrap_err();
    assert!(err.contains("no blend"), "{err}");
    let a = app
        .dispatch(
            "update_agent",
            json!({"id": "agent-1", "patch": {"blend": "my-trend"}}),
        )
        .unwrap();
    assert_eq!(a["blend"], "my-trend");
    let err = app
        .dispatch("delete_blend", json!({"id": "my-trend"}))
        .unwrap_err();
    assert!(err.contains("Mo follows"), "{err}");
    app.dispatch(
        "update_agent",
        json!({"id": "agent-1", "patch": {"blend": ""}}),
    )
    .unwrap();

    // Pool mix: a blend and a stock strategy own shares, the agents get the rest.
    let mix = |sleeves: serde_json::Value| {
        app.dispatch(
            "set_pool_mix",
            json!({"pool": "agent-2", "sleeves": sleeves}),
        )
    };
    let err = mix(json!([{"kind": "strategy", "id": "momentum_calls", "pct": 10}])).unwrap_err();
    assert!(err.contains("trades options"), "{err}");
    let err = mix(json!([
        {"kind": "blend", "id": "my-trend", "pct": 70},
        {"kind": "strategy", "id": "buy_hold", "pct": 40}
    ]))
    .unwrap_err();
    assert!(err.contains("110%"), "{err}");
    let err = mix(json!([{"kind": "blend", "id": "ghost", "pct": 10}])).unwrap_err();
    assert!(err.contains("no blend"), "{err}");
    let m = mix(json!([
        {"kind": "blend", "id": "my-trend", "pct": 30},
        {"kind": "strategy", "id": "buy_hold", "pct": 20}
    ]))
    .unwrap();
    assert_eq!(m["agents_pct"], 50.0);
    let mixes = app.dispatch("pool_mixes", json!({})).unwrap();
    let p2 = mixes
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["pool"] == "agent-2")
        .unwrap();
    assert_eq!(p2["sleeves"].as_array().unwrap().len(), 2);
    let err = app
        .dispatch("delete_blend", json!({"id": "my-trend"}))
        .unwrap_err();
    assert!(err.contains("pool mix"), "{err}");

    // Clearing the mix frees the blend; deleting the pool forgets its mix.
    mix(json!([])).unwrap();
    app.dispatch("delete_blend", json!({"id": "my-trend"}))
        .unwrap();
    mix(json!([{"kind": "strategy", "id": "buy_hold", "pct": 20}])).unwrap();
    app.dispatch("delete_pool", json!({"id": "agent-2"}))
        .unwrap();
    let mixes = app.dispatch("pool_mixes", json!({})).unwrap();
    assert!(mixes
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["pool"] != "agent-2"));
    app.dispatch("create_pool", json!({"label": "Again", "cash": 5000}))
        .unwrap();
}

#[test]
fn helper_visit_talks_with_an_agent_in_its_own_chat() {
    let mut app = AppService::open(&home().join("visit")).unwrap();
    let runner = std::sync::Arc::new(EchoRunner(std::sync::Mutex::new(Vec::new())));
    struct Shared(std::sync::Arc<EchoRunner>);
    impl bm_agents::Runner for Shared {
        fn run(&self, req: &bm_agents::TurnRequest) -> Result<bm_agents::TurnOutput, String> {
            self.0.run(req)
        }
    }
    app.set_chat_runner(Box::new(Shared(runner.clone())));
    assert_eq!(
        app.dispatch("helper_settings", json!({})).unwrap()["visits"],
        true
    );
    let v = app
        .dispatch("helper_visit", json!({ "agent": "agent-1" }))
        .unwrap();
    let roles: Vec<&str> = v["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["role"].as_str().unwrap())
        .collect();
    assert_eq!(roles, ["helper", "agent", "helper", "agent"]);
    // Two helper lines and two agent replies, the last helper line wraps up.
    let prompts = runner.0.lock().unwrap().clone();
    assert_eq!(prompts.len(), 4);
    assert!(
        prompts[0].contains("Your paper account agent-1") && prompts[0].contains("Open the chat")
    );
    assert!(prompts[1].contains("DROPS BY") && prompts[3].contains("DROPS BY"));
    assert!(prompts[2].contains("wrap up"));
    // The talk is in the agent's chat, where the user can read it.
    let t = app
        .dispatch("agent_chat", json!({ "agent": "agent-1" }))
        .unwrap();
    assert_eq!(t["messages"].as_array().unwrap().len(), 4);
    assert_eq!(t["messages"][0]["role"], "helper");
    assert!(app
        .dispatch("helper_visit", json!({ "agent": "helper" }))
        .is_err());
    assert!(app
        .dispatch("helper_visit", json!({ "agent": "nobody" }))
        .is_err());
}
