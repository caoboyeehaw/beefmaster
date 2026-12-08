//! Alpaca Trading API v2, PAPER host only.
//!
//! There is deliberately no live host and no way to configure one: Beefmaster never trades
//! real money. Credentials come from `APCA_API_KEY_ID` / `APCA_API_SECRET_KEY`.
//! TODO(BROKERS.md §5.6): move credentials to Windows Credential Manager.

use std::fmt;
use std::time::Duration;

use serde_json::{json, Value};

use crate::venue::*;

/// The only host this crate ever talks to.
pub const PAPER_HOST: &str = "https://paper-api.alpaca.markets";

pub struct AlpacaPaper {
    key_id: String,
    secret: String,
    agent: ureq::Agent,
}

impl fmt::Debug for AlpacaPaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AlpacaPaper")
            .field("host", &PAPER_HOST)
            .field("key_id", &"<redacted>")
            .field("secret", &"<redacted>")
            .finish()
    }
}

impl AlpacaPaper {
    pub fn new(key_id: String, secret: String) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(15))
            .build();
        Self {
            key_id,
            secret,
            agent,
        }
    }

    /// `None` when the paper keys are not set.
    pub fn from_env() -> Option<Self> {
        let id = std::env::var("APCA_API_KEY_ID").ok()?;
        let secret = std::env::var("APCA_API_SECRET_KEY").ok()?;
        if id.trim().is_empty() || secret.trim().is_empty() {
            return None;
        }
        Some(Self::new(id, secret))
    }

    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, VenueError> {
        let url = format!("{PAPER_HOST}{path}");
        let req = self
            .agent
            .request(method, &url)
            .set("APCA-API-KEY-ID", &self.key_id)
            .set("APCA-API-SECRET-KEY", &self.secret)
            .set("Accept", "application/json");
        let res = match body {
            Some(b) => req.send_json(b.clone()),
            None => req.call(),
        };
        match res {
            Ok(r) => {
                let text = r
                    .into_string()
                    .map_err(|e| VenueError::Transport(e.to_string()))?;
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                serde_json::from_str(&text).map_err(|e| VenueError::Transport(e.to_string()))
            }
            Err(ureq::Error::Status(code, r)) => {
                let retry = r.header("Retry-After").and_then(|s| s.parse().ok());
                let body = r.into_string().unwrap_or_default();
                Err(status_error(code, &body, retry))
            }
            Err(e) => Err(VenueError::Transport(e.to_string())),
        }
    }
}

/// Map an HTTP error status and Alpaca error body to a `VenueError`.
pub fn status_error(code: u16, body: &str, retry_after: Option<u64>) -> VenueError {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.get("message").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| body.chars().take(200).collect());
    match code {
        401 | 403 => VenueError::Auth(msg),
        429 => VenueError::RateLimited(retry_after),
        400..=499 => VenueError::Rejected(msg),
        _ => VenueError::Transport(format!("HTTP {code}: {msg}")),
    }
}

/// Alpaca sends most numbers as strings.
fn num(v: &Value, key: &str) -> f64 {
    match v.get(key) {
        Some(Value::String(s)) => s.parse().unwrap_or(0.0),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        _ => 0.0,
    }
}

fn opt_num(v: &Value, key: &str) -> Option<f64> {
    match v.get(key) {
        Some(Value::Null) | None => None,
        _ => Some(num(v, key)),
    }
}

fn s(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// JSON body for `POST /v2/orders`.
pub fn order_body(o: &VenueOrder) -> Value {
    let mut b = json!({
        "qty": o.qty.to_string(),
        "type": o.order_type,
        "time_in_force": "day",
        "client_order_id": o.client_order_id,
    });
    if let Some(p) = o.limit_price {
        b["limit_price"] = json!(format!("{p:.2}"));
    }
    if o.legs.is_empty() {
        b["symbol"] = json!(o.symbol.clone().unwrap_or_default());
        b["side"] = json!(o.side.clone().unwrap_or_default());
    } else {
        b["order_class"] = json!("mleg");
        b["legs"] = Value::Array(
            o.legs
                .iter()
                .map(|l| {
                    json!({
                        "symbol": l.symbol,
                        "side": l.side,
                        "ratio_qty": l.ratio_qty.to_string(),
                    })
                })
                .collect(),
        );
    }
    b
}

pub fn parse_ack(v: &Value) -> VenueAck {
    VenueAck {
        venue_id: s(v, "id"),
        client_order_id: s(v, "client_order_id"),
        status: s(v, "status"),
    }
}

pub fn parse_order(v: &Value) -> VenueOrderState {
    VenueOrderState {
        venue_id: s(v, "id"),
        client_order_id: s(v, "client_order_id"),
        symbol: s(v, "symbol"),
        status: s(v, "status"),
        qty: num(v, "qty"),
        filled_qty: num(v, "filled_qty"),
        filled_avg_price: opt_num(v, "filled_avg_price"),
    }
}

pub fn parse_position(v: &Value) -> VenuePosition {
    VenuePosition {
        symbol: s(v, "symbol"),
        qty: num(v, "qty"),
        avg_entry_price: num(v, "avg_entry_price"),
        market_value: num(v, "market_value"),
        unrealized_pl: num(v, "unrealized_pl"),
    }
}

pub fn parse_balances(v: &Value) -> VenueBalances {
    VenueBalances {
        cash: num(v, "cash"),
        equity: num(v, "equity"),
        buying_power: num(v, "buying_power"),
        status: s(v, "status"),
    }
}

pub fn parse_clock(v: &Value) -> MarketClock {
    MarketClock {
        timestamp: s(v, "timestamp"),
        is_open: v.get("is_open").and_then(Value::as_bool).unwrap_or(false),
        next_open: s(v, "next_open"),
        next_close: s(v, "next_close"),
    }
}

pub fn parse_fill(v: &Value) -> VenueFill {
    VenueFill {
        fill_id: s(v, "id"),
        venue_order_id: s(v, "order_id"),
        symbol: s(v, "symbol"),
        side: s(v, "side"),
        qty: num(v, "qty"),
        price: num(v, "price"),
        at: s(v, "transaction_time"),
    }
}

fn array(v: Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a,
        _ => Vec::new(),
    }
}

/// Minimal query-string escaping for ids we generate ourselves.
fn q(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32)
            }
        })
        .collect()
}

impl Venue for AlpacaPaper {
    fn place(&self, o: &VenueOrder) -> Result<VenueAck, VenueError> {
        self.call("POST", "/v2/orders", Some(&order_body(o)))
            .map(|v| parse_ack(&v))
    }

    fn get_by_client_id(&self, coid: &str) -> Result<Option<VenueOrderState>, VenueError> {
        let path = format!("/v2/orders:by_client_order_id?client_order_id={}", q(coid));
        match self.call("GET", &path, None) {
            Ok(v) => Ok(Some(parse_order(&v))),
            // Alpaca answers 404 for an unknown client order id.
            Err(VenueError::Rejected(m)) if m.to_lowercase().contains("not found") => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn cancel(&self, venue_id: &str) -> Result<(), VenueError> {
        self.call("DELETE", &format!("/v2/orders/{}", q(venue_id)), None)
            .map(|_| ())
    }

    fn cancel_all(&self) -> Result<(), VenueError> {
        self.call("DELETE", "/v2/orders", None).map(|_| ())
    }

    fn open_orders(&self) -> Result<Vec<VenueOrderState>, VenueError> {
        let v = self.call("GET", "/v2/orders?status=open&limit=500", None)?;
        Ok(array(v).iter().map(parse_order).collect())
    }

    fn fills_since(&self, cursor: &str) -> Result<(Vec<VenueFill>, String), VenueError> {
        let mut path = "/v2/account/activities/FILL?direction=asc&page_size=100".to_owned();
        if !cursor.is_empty() {
            path.push_str(&format!("&page_token={}", q(cursor)));
        }
        let fills: Vec<VenueFill> = array(self.call("GET", &path, None)?)
            .iter()
            .map(parse_fill)
            .collect();
        let next = fills
            .last()
            .map(|f| f.fill_id.clone())
            .unwrap_or_else(|| cursor.to_owned());
        Ok((fills, next))
    }

    fn positions(&self) -> Result<Vec<VenuePosition>, VenueError> {
        Ok(array(self.call("GET", "/v2/positions", None)?)
            .iter()
            .map(parse_position)
            .collect())
    }

    fn balances(&self) -> Result<VenueBalances, VenueError> {
        self.call("GET", "/v2/account", None)
            .map(|v| parse_balances(&v))
    }

    fn clock(&self) -> Result<MarketClock, VenueError> {
        self.call("GET", "/v2/clock", None).map(|v| parse_clock(&v))
    }
}
