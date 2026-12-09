//! Market helpers: marks for the broker, the agents' market context, date parsing.

use std::collections::{HashMap, HashSet};

use bm_broker::MarkSource;
use bm_core::{Account, Bar, Instrument};
use bm_data::Yahoo;
use serde_json::{json, Value};

use crate::clock;

/// Symbols the agents watch every cycle.
pub const WATCHLIST: [&str; 14] = [
    "SPY", "QQQ", "IWM", "DIA", "TLT", "GLD", "AAPL", "MSFT", "NVDA", "AMZN", "META", "GOOGL",
    "XLE", "XLF",
];

/// Quotes and option quotes covering every instrument given. Missing data is left out;
/// the risk engine then rejects orders on unpriced symbols.
pub fn mark_source<'a>(y: &Yahoo, instruments: impl Iterator<Item = &'a Instrument>) -> MarkSource {
    let mut stocks: HashSet<String> = HashSet::new();
    let mut chains: HashSet<(String, i64)> = HashSet::new();
    for i in instruments {
        match i {
            Instrument::Stock { symbol } => {
                stocks.insert(symbol.clone());
            }
            Instrument::Option {
                underlying, expiry, ..
            } => {
                stocks.insert(underlying.clone());
                chains.insert((underlying.clone(), *expiry));
            }
        }
    }
    let mut ms = MarkSource::default();
    let syms: Vec<&str> = stocks.iter().map(String::as_str).collect();
    if !syms.is_empty() {
        if let Ok(qs) = y.quotes(&syms) {
            for q in qs {
                ms.stock.insert(q.symbol.clone(), q);
            }
        }
    }
    for (u, exp) in chains {
        if let Ok(c) = y.option_chain(&u, Some(exp)) {
            for q in c.calls.into_iter().chain(c.puts) {
                ms.options.insert(q.symbol.clone(), q);
            }
        }
    }
    ms
}

/// "YYYY-MM-DD" to Unix seconds at 00:00 UTC.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.trim().split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || it.next().is_some() {
        return None;
    }
    Some(clock::days_from_civil(y, m, d) * 86_400)
}

fn r2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

fn pct(a: f64, b: f64) -> Option<f64> {
    (b > 0.0).then(|| r2((a / b - 1.0) * 100.0))
}

/// Compact technical summary of daily bars (latest close last).
pub fn bar_stats(bars: &[Bar]) -> Value {
    let c: Vec<f64> = bars.iter().map(|b| b.adj_close).collect();
    let n = c.len();
    if n == 0 {
        return Value::Null;
    }
    let last = c[n - 1];
    let back = |k: usize| (n > k).then(|| c[n - 1 - k]);
    let sma = |k: usize| (n >= k).then(|| r2(c[n - k..].iter().sum::<f64>() / k as f64));
    let rsi14 = (n > 15).then(|| {
        let (mut up, mut dn) = (0.0, 0.0);
        for w in c[n - 15..].windows(2) {
            let d = w[1] - w[0];
            if d > 0.0 {
                up += d
            } else {
                dn -= d
            }
        }
        if dn == 0.0 {
            100.0
        } else {
            r2(100.0 - 100.0 / (1.0 + up / dn))
        }
    });
    let vol20 = (n > 21).then(|| {
        let r: Vec<f64> = c[n - 21..].windows(2).map(|w| (w[1] / w[0]).ln()).collect();
        let m = r.iter().sum::<f64>() / r.len() as f64;
        let v = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (r.len() - 1) as f64;
        r2(v.sqrt() * 252f64.sqrt() * 100.0)
    });
    json!({
        "ret_5d_pct": back(5).and_then(|b| pct(last, b)),
        "ret_20d_pct": back(20).and_then(|b| pct(last, b)),
        "ret_120d_pct": back(120).and_then(|b| pct(last, b)),
        "sma50": sma(50),
        "sma200": sma(200),
        "rsi14": rsi14,
        "realized_vol_20d_pct": vol20,
        "high_52w": r2(c[n.saturating_sub(252)..].iter().cloned().fold(f64::MIN, f64::max)),
        "low_52w": r2(c[n.saturating_sub(252)..].iter().cloned().fold(f64::MAX, f64::min)),
    })
}

fn account_view(a: &Account) -> Value {
    json!({
        "id": a.id,
        "cash": r2(a.cash),
        "equity": r2(a.equity),
        "day_pl": r2(a.equity - a.day_start_equity),
        "halted": a.halted,
        "positions": a.positions.iter().map(|p| json!({
            "instrument": p.instrument,
            "qty": p.qty,
            "avg_price": r2(p.avg_price),
            "mark": r2(p.mark),
            "unrealized": r2(p.unrealized),
        })).collect::<Vec<_>>(),
    })
}

/// The JSON every agent sees: time, market state, watchlist quotes and stats, VIX, accounts.
/// Out-of-sample strategy lab results the agents should lean on (regenerate with `bm-lab`,
/// then update this note from `docs/STRATEGY-LAB.md`).
pub const LAB_FINDINGS: &str = include_str!("../../../docs/lab/AGENT-NOTES.md");

pub fn market_context(y: &Yahoo, accounts: &[Account], now: i64) -> Value {
    let quotes: HashMap<String, bm_core::Quote> = y
        .quotes(
            &WATCHLIST
                .iter()
                .copied()
                .chain(["^VIX"])
                .collect::<Vec<_>>(),
        )
        .unwrap_or_default()
        .into_iter()
        .map(|q| (q.symbol.clone(), q))
        .collect();
    let start = now - 400 * 86_400;
    let watch: Vec<Value> = WATCHLIST
        .iter()
        .map(|s| {
            let q = quotes.get(*s);
            let stats = y
                .history(s, start, now, "1d")
                .map(|b| bar_stats(&b))
                .unwrap_or(Value::Null);
            json!({
                "symbol": s,
                "price": q.map(|q| r2(q.price)),
                "change_pct": q.map(|q| r2(q.change_pct)),
                "bid": q.and_then(|q| q.bid),
                "ask": q.and_then(|q| q.ask),
                "stats": stats,
            })
        })
        .collect();
    json!({
        "now_utc": now,
        "ny_date": clock::ny_date(now),
        "us_market_open": clock::market_open(now),
        "market_state": quotes.get("SPY").map(|q| q.market_state.clone()),
        "vix": quotes.get("^VIX").map(|q| r2(q.price)),
        "watchlist": watch,
        "accounts": accounts.iter().map(account_view).collect::<Vec<_>>(),
        "rules": "Paper money only. Risk engine (code, not negotiable): no margin, no short stock, \
                  short calls only covered (shares or long call), short puts only cash-secured, \
                  max position 5% of equity, max order notional 10% of equity, max 10 positions, \
                  2% daily loss halts the account, kill switch rejects all. Quotes are Yahoo and may be delayed.",
        "lab_findings": LAB_FINDINGS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_findings_reach_the_agents() {
        assert!(LAB_FINDINGS.contains("cash_secured_put"));
        assert!(LAB_FINDINGS.contains("out-of-sample"));
        assert!(
            LAB_FINDINGS.len() < 2_500,
            "keep the note short: it is in every agent prompt"
        );
    }

    #[test]
    fn dates() {
        assert_eq!(parse_date("1970-01-02"), Some(86_400));
        assert_eq!(parse_date("2026-12-08"), Some(1_796_688_000));
        assert_eq!(parse_date("2026-13-01"), None);
        assert_eq!(parse_date("garbage"), None);
    }

    #[test]
    fn stats_on_rising_series() {
        let bars: Vec<Bar> = (0..260)
            .map(|i| {
                let p = 100.0 + i as f64;
                Bar {
                    t: i,
                    open: p,
                    high: p,
                    low: p,
                    close: p,
                    adj_close: p,
                    volume: 1.0,
                }
            })
            .collect();
        let s = bar_stats(&bars);
        assert_eq!(s["rsi14"], 100.0);
        assert!(s["ret_20d_pct"].as_f64().unwrap() > 0.0);
        assert_eq!(s["sma50"], 334.5);
        assert!(bar_stats(&[]).is_null());
    }
}
