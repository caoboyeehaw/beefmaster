//! The code viewer commands: offline, no network.

use bm_app::AppService;
use serde_json::json;

fn home() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bm-app-source-{}", std::process::id()));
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
