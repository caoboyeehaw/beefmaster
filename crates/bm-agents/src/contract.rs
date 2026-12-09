//! The strict agent output contract: one fenced ```json block
//! `{"posts":[{"kind","text"}],"backtests":[{"strategy","symbols","params","start","end"}],"orders":[...]}`.
//! Pure: text in, validated values out. Malformed → `Err`, bad entries → warnings.

use bm_core::OrderRequest;
use serde_json::Value;

pub const POST_KINDS: [&str; 6] = ["idea", "backtest", "proposal", "vote", "verdict", "note"];

#[derive(Debug, Clone, PartialEq)]
pub struct AgentPost {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AgentReply {
    pub posts: Vec<AgentPost>,
    /// Validated backtest requests, passed to `CrewTools::backtest` verbatim.
    pub backtests: Vec<Value>,
    pub orders: Vec<OrderRequest>,
    /// Entries that were dropped, and why.
    pub warnings: Vec<String>,
}

/// Contract text appended to every prompt.
pub const CONTRACT_PROMPT: &str = r#"OUTPUT CONTRACT (strict). Reply with brief reasoning if you like, then exactly ONE fenced json block and nothing after it:
```json
{"posts":[{"kind":"idea|note|vote|verdict","text":"..."}],
 "backtests":[{"strategy":"<catalog id>","symbols":["SPY"],"params":{},"start":"YYYY-MM-DD","end":"YYYY-MM-DD"}],
 "orders":[{"legs":[{"instrument":{"kind":"stock","symbol":"SPY"},"side":"buy","qty":10}],"rationale":"why"}]}
```
Option leg instrument: {"kind":"option","symbol":"<OCC>","underlying":"SPY","right":"call|put","strike":600,"expiry":<unix seconds>}. side is "buy" or "sell"; qty is positive shares/contracts. Omit account and source. Any list may be empty. Paper trading only; a risk engine may reject orders. No spread = no naked short options."#;

/// Last fenced block that parses as JSON.
pub(crate) fn extract_json(text: &str) -> Option<Value> {
    let mut found = None;
    let mut rest = text;
    while let Some(i) = rest.find("```") {
        let after = &rest[i + 3..];
        // Skip the info string ("json") up to the newline.
        let Some(nl) = after.find('\n') else { break };
        let body = &after[nl + 1..];
        let Some(end) = body.find("```") else { break };
        if let Ok(v) = serde_json::from_str::<Value>(body[..end].trim()) {
            found = Some(v);
        }
        rest = &body[end + 3..];
    }
    found
}

pub fn parse_reply(text: &str, account: &str, source: &str) -> Result<AgentReply, String> {
    let v = extract_json(text).ok_or("no parseable ```json block in reply")?;
    let Some(obj) = v.as_object() else {
        return Err("json block is not an object".into());
    };
    let mut r = AgentReply::default();

    for (i, p) in list(obj.get("posts")).iter().enumerate() {
        let text = p["text"].as_str().unwrap_or("").trim();
        if text.is_empty() {
            r.warnings.push(format!("posts[{i}]: missing text"));
            continue;
        }
        let kind = p["kind"].as_str().unwrap_or("note");
        let kind = if POST_KINDS.contains(&kind) {
            kind
        } else {
            "note"
        };
        r.posts.push(AgentPost {
            kind: kind.into(),
            text: text.into(),
        });
    }

    for (i, b) in list(obj.get("backtests")).iter().enumerate() {
        let ok_strategy = b["strategy"].as_str().is_some_and(|s| !s.trim().is_empty());
        let ok_symbols = b["symbols"].as_array().is_some_and(|a| {
            !a.is_empty() && a.iter().all(|s| s.as_str().is_some_and(|s| !s.is_empty()))
        });
        if ok_strategy && ok_symbols {
            r.backtests.push(b.clone());
        } else {
            r.warnings.push(format!(
                "backtests[{i}]: need strategy and non-empty symbols"
            ));
        }
    }

    for (i, o) in list(obj.get("orders")).iter().enumerate() {
        match to_order(o, account, source) {
            Ok(req) => r.orders.push(req),
            Err(e) => r.warnings.push(format!("orders[{i}]: {e}")),
        }
    }
    Ok(r)
}

fn list(v: Option<&Value>) -> Vec<Value> {
    v.and_then(|v| v.as_array()).cloned().unwrap_or_default()
}

fn to_order(o: &Value, account: &str, source: &str) -> Result<OrderRequest, String> {
    let mut m = o.as_object().ok_or("not an object")?.clone();
    m.insert("account".into(), account.into());
    m.insert("source".into(), source.into());
    m.entry("rationale").or_insert(Value::String(String::new()));
    let req: OrderRequest = serde_json::from_value(Value::Object(m)).map_err(|e| e.to_string())?;
    if req.rationale.trim().is_empty() {
        return Err("rationale required".into());
    }
    if req.legs.is_empty() {
        return Err("no legs".into());
    }
    for l in &req.legs {
        if !(l.qty.is_finite() && l.qty > 0.0) {
            return Err(format!("bad qty {}", l.qty));
        }
        if l.instrument.symbol().trim().is_empty() {
            return Err("empty symbol".into());
        }
    }
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"Reasoning here.
```json
{"posts":[{"kind":"idea","text":"SPY trend up"},{"kind":"weird","text":"x"}],
 "backtests":[{"strategy":"sma_cross","symbols":["SPY"],"params":{"fast":20},"start":"2020-01-01","end":"2024-01-01"}],
 "orders":[{"legs":[{"instrument":{"kind":"stock","symbol":"SPY"},"side":"buy","qty":10}],"rationale":"trend"}]}
```"#;

    #[test]
    fn good_reply() {
        let r = parse_reply(GOOD, "agent-2", "agent-2").unwrap();
        assert_eq!(r.posts.len(), 2);
        assert_eq!(r.posts[1].kind, "note"); // unknown kind demoted
        assert_eq!(r.backtests.len(), 1);
        assert_eq!(r.orders.len(), 1);
        assert_eq!(r.orders[0].account, "agent-2");
        assert_eq!(r.orders[0].source, "agent-2");
        assert!(r.warnings.is_empty());
    }

    #[test]
    fn malformed_is_err() {
        assert!(parse_reply("no block here", "a", "a").is_err());
        assert!(parse_reply("```json\n{not json\n```", "a", "a").is_err());
        assert!(parse_reply("```json\n[1,2]\n```", "a", "a").is_err());
        assert!(parse_reply("```json\n{\"posts\":[", "a", "a").is_err()); // truncated, unterminated
    }

    #[test]
    fn partial_keeps_good_entries_and_warns() {
        let t = r#"```json
{"posts":[{"kind":"idea"}],
 "backtests":[{"strategy":"x","symbols":[]}],
 "orders":[
  {"legs":[{"instrument":{"kind":"stock","symbol":"QQQ"},"side":"sell","qty":-1}],"rationale":"r"},
  {"legs":[],"rationale":"r"},
  {"legs":[{"instrument":{"kind":"stock","symbol":"QQQ"},"side":"buy","qty":2}]},
  {"legs":[{"instrument":{"kind":"stock","symbol":"QQQ"},"side":"buy","qty":2}],"rationale":"ok"}
 ]}
```"#;
        let r = parse_reply(t, "agent-1", "agent-1").unwrap();
        assert_eq!(r.orders.len(), 1);
        assert_eq!(r.orders[0].legs[0].qty, 2.0);
        assert!(r.posts.is_empty() && r.backtests.is_empty());
        assert_eq!(r.warnings.len(), 5);
    }

    #[test]
    fn missing_keys_default_empty() {
        let r = parse_reply("```json\n{}\n```", "a", "a").unwrap();
        assert_eq!(r, AgentReply::default());
    }

    #[test]
    fn last_block_wins() {
        let t = "```json\n{\"posts\":[{\"text\":\"first\"}]}\n```\nthen\n```json\n{\"posts\":[{\"text\":\"second\"}]}\n```";
        assert_eq!(parse_reply(t, "a", "a").unwrap().posts[0].text, "second");
    }
}
