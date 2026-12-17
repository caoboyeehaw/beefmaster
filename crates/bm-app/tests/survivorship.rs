//! The survivorship command: membership from a seeded cache, prices from the disk cache only,
//! so no network.

use bm_app::AppService;
use bm_data::membership::{parse_sp500_history, store_sp500};
use serde_json::json;

fn home() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("bm-app-surv-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn survivorship_counts_joined_and_left() {
    let h = home();
    let m = parse_sp500_history(
        "date,tickers\n2000-01-03,\"AAPL,ENRNQ,BRK.B\"\n2020-03-02,\"AAPL,BRK.B,NEW\"\n",
    )
    .unwrap();
    store_sp500(&h.join("cache"), &m, bm_data::now());
    let app = AppService::open(&h).unwrap();
    let v = app
        .dispatch("survivorship", json!({"date": "2005-01-03"}))
        .unwrap();
    assert_eq!(v["start_count"], 3);
    assert_eq!(v["left_since"], json!(["ENRNQ"]));
    assert_eq!(v["joined_since"], json!(["NEW"]));
    assert_eq!(v["prices_unchecked"], 3);
    assert_eq!(v["origin"], "cache");
    let e = app
        .dispatch("survivorship", json!({"date": "1990-01-02"}))
        .unwrap_err();
    assert!(e.contains("before the membership file starts"), "{e}");
    let _ = std::fs::remove_dir_all(&h);
}
