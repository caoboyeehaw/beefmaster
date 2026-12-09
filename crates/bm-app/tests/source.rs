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
