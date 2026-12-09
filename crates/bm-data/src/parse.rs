//! Pure parsers for Yahoo JSON. They tolerate missing or `null` fields and never panic.

use bm_core::{Bar, OptionChain, OptionQuote, OptionRight, Quote};
use serde_json::Value;

use crate::{Error, Result};

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key)?.as_f64().filter(|x| x.is_finite())
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_owned)
}

/// Positive finite number, else `None` (Yahoo reports 0 for a missing bid/ask).
fn positive(v: &Value, key: &str) -> Option<f64> {
    num(v, key).filter(|x| *x > 0.0)
}

/// Yahoo wraps API errors as `{"<root>": {"error": {"description": ..}}}`.
pub fn api_error(root: &Value) -> Option<String> {
    let obj = root.as_object()?.values().next()?;
    let err = obj.get("error")?;
    if err.is_null() {
        return None;
    }
    Some(
        text(err, "description")
            .or_else(|| text(err, "code"))
            .unwrap_or_else(|| err.to_string()),
    )
}

/// Parse a `v8/finance/chart` response. Rows with a null open/high/low/close are skipped.
pub fn chart(root: &Value) -> Result<Vec<Bar>> {
    if let Some(e) = api_error(root) {
        return Err(Error::Api(e));
    }
    let result = root
        .pointer("/chart/result/0")
        .ok_or_else(|| Error::Parse("chart: no result".into()))?;
    let Some(ts) = result.get("timestamp").and_then(Value::as_array) else {
        return Ok(Vec::new()); // valid but empty range
    };
    let col = |path: &str| result.pointer(path).and_then(Value::as_array);
    let (open, high, low, close, vol) = (
        col("/indicators/quote/0/open"),
        col("/indicators/quote/0/high"),
        col("/indicators/quote/0/low"),
        col("/indicators/quote/0/close"),
        col("/indicators/quote/0/volume"),
    );
    let adj = col("/indicators/adjclose/0/adjclose");
    let at = |c: Option<&Vec<Value>>, i: usize| c.and_then(|a| a.get(i)).and_then(Value::as_f64);

    let mut bars: Vec<Bar> = Vec::with_capacity(ts.len());
    for (i, t) in ts.iter().enumerate() {
        let Some(t) = t.as_i64() else { continue };
        let (Some(o), Some(h), Some(l), Some(c)) =
            (at(open, i), at(high, i), at(low, i), at(close, i))
        else {
            continue;
        };
        if ![o, h, l, c].iter().all(|x| x.is_finite()) {
            continue;
        }
        bars.push(Bar {
            t,
            open: o,
            high: h,
            low: l,
            close: c,
            adj_close: at(adj, i).filter(|x| x.is_finite()).unwrap_or(c),
            volume: at(vol, i).unwrap_or(0.0),
        });
    }
    bars.sort_by_key(|b| b.t);
    bars.dedup_by_key(|b| b.t);
    Ok(bars)
}

fn quote_one(q: &Value) -> Option<Quote> {
    let symbol = text(q, "symbol")?;
    let price = num(q, "regularMarketPrice")?;
    let prev_close = num(q, "regularMarketPreviousClose").unwrap_or(0.0);
    let change_pct = num(q, "regularMarketChangePercent").unwrap_or_else(|| {
        if prev_close > 0.0 {
            (price / prev_close - 1.0) * 100.0
        } else {
            0.0
        }
    });
    Some(Quote {
        name: text(q, "shortName")
            .or_else(|| text(q, "longName"))
            .unwrap_or_else(|| symbol.clone()),
        symbol,
        price,
        bid: positive(q, "bid"),
        ask: positive(q, "ask"),
        prev_close,
        change_pct,
        volume: num(q, "regularMarketVolume").unwrap_or(0.0),
        market_cap: positive(q, "marketCap"),
        t: q.get("regularMarketTime")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        market_state: text(q, "marketState").unwrap_or_default(),
    })
}

/// Parse a `v7/finance/quote` response. Symbols Yahoo omits or cannot price are dropped.
pub fn quotes(root: &Value) -> Result<Vec<Quote>> {
    if let Some(e) = api_error(root) {
        return Err(Error::Api(e));
    }
    let arr = root
        .pointer("/quoteResponse/result")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Parse("quote: no result".into()))?;
    Ok(arr.iter().filter_map(quote_one).collect())
}

fn option_side(
    arr: Option<&Value>,
    underlying: &str,
    right: OptionRight,
    expiry: i64,
) -> Vec<OptionQuote> {
    let mut out: Vec<OptionQuote> = arr
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|o| {
            Some(OptionQuote {
                symbol: text(o, "contractSymbol")?,
                underlying: underlying.to_owned(),
                right,
                strike: num(o, "strike")?,
                expiry: o
                    .get("expiration")
                    .and_then(Value::as_i64)
                    .unwrap_or(expiry),
                bid: num(o, "bid").unwrap_or(0.0),
                ask: num(o, "ask").unwrap_or(0.0),
                last: num(o, "lastPrice").unwrap_or(0.0),
                iv: num(o, "impliedVolatility").unwrap_or(0.0),
                open_interest: num(o, "openInterest").unwrap_or(0.0),
                volume: num(o, "volume").unwrap_or(0.0),
            })
        })
        .collect();
    out.sort_by(|a, b| a.strike.total_cmp(&b.strike));
    out
}

/// Parse a `v7/finance/options` response.
pub fn option_chain(root: &Value) -> Result<OptionChain> {
    if let Some(e) = api_error(root) {
        return Err(Error::Api(e));
    }
    let r = root
        .pointer("/optionChain/result/0")
        .ok_or_else(|| Error::Parse("options: no result".into()))?;
    let underlying = text(r, "underlyingSymbol").unwrap_or_default();
    let block = r
        .pointer("/options/0")
        .ok_or_else(|| Error::Parse("options: no chain for expiry".into()))?;
    let expiry = block
        .get("expirationDate")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let quote = r.get("quote");
    Ok(OptionChain {
        spot: quote
            .and_then(|q| num(q, "regularMarketPrice"))
            .unwrap_or(0.0),
        t: quote
            .and_then(|q| q.get("regularMarketTime"))
            .and_then(Value::as_i64)
            .unwrap_or(0),
        expiries: r
            .get("expirationDates")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .unwrap_or_default(),
        calls: option_side(block.get("calls"), &underlying, OptionRight::Call, expiry),
        puts: option_side(block.get("puts"), &underlying, OptionRight::Put, expiry),
        expiry,
        underlying,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Value {
        let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    #[test]
    fn chart_fixture() {
        let bars = chart(&fixture("chart_spy_small.json")).unwrap();
        assert_eq!(bars.len(), 7);
        assert!(bars.windows(2).all(|w| w[0].t < w[1].t));
        let b = &bars[0];
        assert!(b.open > 0.0 && b.high >= b.low && b.volume > 0.0);
        assert!(b.adj_close > 0.0);
    }

    #[test]
    fn chart_nulls_and_missing_adjclose() {
        let v: Value = serde_json::from_str(
            r#"{"chart":{"result":[{"timestamp":[1,2,3],"indicators":{"quote":[{
            "open":[1.0,null,3.0],"high":[2.0,2.0,4.0],"low":[0.5,0.5,2.0],
            "close":[1.5,1.5,3.5],"volume":[10,null,null]}]}}],"error":null}}"#,
        )
        .unwrap();
        let bars = chart(&v).unwrap();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[1].adj_close, 3.5); // falls back to close
        assert_eq!(bars[1].volume, 0.0);
    }

    #[test]
    fn chart_error_and_garbage() {
        let v: Value = serde_json::from_str(
            r#"{"chart":{"result":null,"error":{"code":"Not Found","description":"No data found"}}}"#,
        )
        .unwrap();
        assert!(matches!(chart(&v), Err(Error::Api(m)) if m == "No data found"));
        assert!(chart(&Value::Null).is_err());
        assert!(quotes(&serde_json::json!({"x": 1})).is_err());
        assert!(option_chain(&serde_json::json!([])).is_err());
        let empty = serde_json::json!({"chart":{"result":[{"meta":{}}],"error":null}});
        assert!(chart(&empty).unwrap().is_empty());
    }

    #[test]
    fn quote_fixture() {
        let q = quotes(&fixture("quote.json")).unwrap();
        let aapl = q.iter().find(|q| q.symbol == "AAPL").unwrap();
        assert!(aapl.price > 0.0 && aapl.prev_close > 0.0);
        assert!(aapl.bid.is_some() && aapl.ask.is_some());
        assert!(!aapl.name.is_empty() && !aapl.market_state.is_empty());
    }

    #[test]
    fn quote_zero_bid_is_none_and_unpriced_dropped() {
        let v = serde_json::json!({"quoteResponse":{"result":[
            {"symbol":"A","regularMarketPrice":10.0,"regularMarketPreviousClose":8.0,"bid":0,"ask":0},
            {"symbol":"B"}]}});
        let q = quotes(&v).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!((q[0].bid, q[0].ask), (None, None));
        assert!((q[0].change_pct - 25.0).abs() < 1e-9);
        assert_eq!(q[0].name, "A");
    }

    #[test]
    fn option_chain_fixture() {
        let c = option_chain(&fixture("options_spy.json")).unwrap();
        assert_eq!(c.underlying, "SPY");
        assert!(c.spot > 0.0 && !c.expiries.is_empty());
        assert!(c.expiries.contains(&c.expiry));
        assert!(!c.calls.is_empty() && !c.puts.is_empty());
        assert!(c.calls.windows(2).all(|w| w[0].strike <= w[1].strike));
        let o = &c.calls[0];
        assert_eq!(o.right, OptionRight::Call);
        assert_eq!(o.underlying, "SPY");
        assert!(o.symbol.starts_with("SPY") && o.symbol.contains('C'));
        assert_eq!(c.puts[0].right, OptionRight::Put);
    }
}
