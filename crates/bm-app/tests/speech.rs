//! Speech to text through `AppService::dispatch`: status lists the models, nothing is
//! downloaded by itself, and bad audio or a missing model is a clear error, never a panic.

use base64::Engine;
use bm_app::AppService;
use serde_json::json;

fn app(name: &str) -> (AppService, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("bm-app-speech-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    (AppService::open(&d).unwrap(), d)
}

fn pcm(samples: usize) -> String {
    base64::engine::general_purpose::STANDARD.encode(vec![0u8; samples * 2])
}

#[test]
fn status_lists_models_and_nothing_is_downloaded_by_itself() {
    let (a, home) = app("status");
    let s = a.dispatch("speech_status", json!({})).unwrap();
    assert_eq!(s["default_model"], "parakeet-v2");
    let models = s["models"].as_array().unwrap();
    assert_eq!(models.len(), 2);
    assert!(models
        .iter()
        .all(|m| m["downloaded"] == false && m["bytes_on_disk"] == 0));
    assert!(s["download"].is_null());
    assert!(s["dir"].as_str().unwrap().ends_with("models"));
    assert!(!home.join("models").join("parakeet-v2").exists());
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn transcribe_validates_audio_and_needs_the_model() {
    let (a, home) = app("transcribe");
    let call = |args| a.dispatch("speech_transcribe", args).unwrap_err();
    assert!(
        call(json!({ "pcm16": pcm(16_000), "sample_rate": 16_000 })).contains("Settings > Speech")
    );
    assert!(call(json!({ "pcm16": pcm(16_000), "sample_rate": 2_000 })).contains("sample rate"));
    assert!(call(json!({ "pcm16": "%%%", "sample_rate": 16_000 })).contains("base64"));
    assert!(call(json!({ "pcm16": pcm(10), "sample_rate": 16_000 })).contains("no audio"));
    assert!(call(json!({ "sample_rate": 16_000 })).contains("pcm16"));
    let bad = a
        .dispatch(
            "speech_transcribe",
            json!({ "model": "../x", "pcm16": pcm(16_000), "sample_rate": 16_000 }),
        )
        .unwrap_err();
    assert!(bad.contains("unknown speech model"));
    assert!(a
        .dispatch("speech_delete", json!({ "model": "../x" }))
        .is_err());
    // Deleting a model that is not there is fine.
    a.dispatch("speech_delete", json!({ "model": "parakeet-v3" }))
        .unwrap();
    let _ = std::fs::remove_dir_all(home);
}
