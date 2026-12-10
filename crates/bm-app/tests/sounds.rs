//! Swappable UI sounds through `AppService::dispatch`: a dropped-in MP3 overrides the default,
//! bad names and bad files are refused.

use bm_app::AppService;
use serde_json::{json, Value};

fn app(name: &str) -> (AppService, std::path::PathBuf) {
    let d = std::env::temp_dir().join(format!("bm-app-sounds-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    (AppService::open(&d).unwrap(), d)
}

fn sound<'a>(list: &'a Value, name: &str) -> &'a Value {
    list["sounds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == name)
        .unwrap()
}

#[test]
fn custom_file_overrides_default_and_reset_restores_it() {
    let (a, home) = app("override");
    let dir = home.join("sounds");
    assert!(dir.is_dir(), "startup makes the sounds folder");

    let list = a.dispatch("sounds", json!({})).unwrap();
    assert_eq!(list["sounds"].as_array().unwrap().len(), 9);
    assert_eq!(sound(&list, "hover")["custom"], false);
    assert_eq!(sound(&list, "hover")["file"], "hover.mp3");
    let data = a.dispatch("sound_data", json!({"name":"hover"})).unwrap();
    assert_eq!(
        data["base64"],
        Value::Null,
        "no custom file: the default plays"
    );

    // An MP3 (frame sync) dropped into the folder replaces the default.
    std::fs::write(dir.join("hover.mp3"), [0xFF, 0xFB, 0x70, 0xC4]).unwrap();
    let list = a.dispatch("sounds", json!({})).unwrap();
    assert_eq!(sound(&list, "hover")["custom"], true);
    assert_eq!(sound(&list, "hover")["bytes"], 4);
    assert_eq!(sound(&list, "click")["custom"], false);
    let data = a.dispatch("sound_data", json!({"name":"hover"})).unwrap();
    assert_eq!(data["base64"], "//twxA==");

    // Reset keeps the user's file as a .bak and the default plays again.
    let list = a.dispatch("sound_reset", json!({"name":"hover"})).unwrap();
    assert_eq!(sound(&list, "hover")["custom"], false);
    assert!(dir.join("hover.mp3.bak").is_file());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn bad_names_and_bad_files_are_refused() {
    let (a, home) = app("bad");
    for name in ["../beefmaster", "hover.mp3", "..\\x", "", "HOVER", "music"] {
        assert!(
            a.dispatch("sound_data", json!({ "name": name })).is_err(),
            "{name}"
        );
        assert!(
            a.dispatch("sound_reset", json!({ "name": name })).is_err(),
            "{name}"
        );
    }
    assert!(a.dispatch("sound_data", json!({})).is_err());

    let dir = home.join("sounds");
    std::fs::write(dir.join("click.mp3"), b"<html>not audio</html>").unwrap();
    std::fs::write(dir.join("error.mp3"), vec![0xFF; 1024 * 1024 + 1]).unwrap();
    let list = a.dispatch("sounds", json!({})).unwrap();
    for name in ["click", "error"] {
        let s = sound(&list, name);
        assert_eq!(s["custom"], false, "{name}");
        assert!(s["problem"].is_string(), "{name}");
        let data = a.dispatch("sound_data", json!({ "name": name })).unwrap();
        assert_eq!(data["base64"], Value::Null, "{name}");
    }
    let _ = std::fs::remove_dir_all(&home);
}
