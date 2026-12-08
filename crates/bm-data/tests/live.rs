//! Hits live Yahoo. Run: `cargo test -p bm-data --test live -- --ignored --nocapture`

use bm_data::{now, Yahoo};

#[test]
#[ignore = "network"]
fn live_yahoo() {
    let dir = std::env::temp_dir().join(format!("bm-data-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let y = Yahoo::new(dir.clone());
    let end = now();
    let start = end - 5 * 365 * 86_400;

    let bars = y.history("SPY", start, end, "1d").unwrap();
    println!("SPY bars: {}, last: {:?}", bars.len(), bars.last());
    assert!(bars.len() > 1200, "5y of daily bars");
    assert!(bars.iter().all(|b| b.close > 0.0 && b.adj_close > 0.0));
    assert!(
        bars[0].adj_close < bars[0].close,
        "dividends adjust history down"
    );

    // Second call is served from disk (+ tail) and must agree.
    let again = y.history("SPY", start, end, "1d").unwrap();
    assert!(again.len() >= bars.len() - 1);
    assert_eq!(again[0], bars[0]);

    let vix = y.history("^VIX", end - 30 * 86_400, end, "1d").unwrap();
    assert!(!vix.is_empty());

    let q = y.quotes(&["AAPL", "SPY"]).unwrap();
    println!("quotes: {q:#?}");
    assert_eq!(q.len(), 2);
    assert_eq!(q[0].symbol, "AAPL");
    assert!(q[0].price > 0.0);

    let chain = y.option_chain("SPY", None).unwrap();
    println!(
        "chain: spot {} expiry {} calls {} puts {}",
        chain.spot,
        chain.expiry,
        chain.calls.len(),
        chain.puts.len()
    );
    assert!(chain.spot > 0.0 && !chain.calls.is_empty() && !chain.puts.is_empty());
    let later = *chain.expiries.get(3).unwrap();
    assert_eq!(y.option_chain("SPY", Some(later)).unwrap().expiry, later);

    assert!(y.history("ZZZZNOTASYMBOL", start, end, "1d").is_err());
    let _ = std::fs::remove_dir_all(dir);
}
