//! Pure parser for `claude -p --output-format stream-json --verbose` output.
//!
//! Works on `serde_json::Value` so unknown message types or fields never break a
//! turn; unparseable lines are skipped. No I/O here.

use serde_json::Value;

/// Token usage as reported by the CLI.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_creation_tokens: u64,
    pub cache_read_tokens: u64,
}

impl Usage {
    pub fn from_value(v: &Value) -> Self {
        let n = |k: &str| v[k].as_u64().unwrap_or(0);
        Usage {
            input_tokens: n("input_tokens"),
            output_tokens: n("output_tokens"),
            cache_creation_tokens: n("cache_creation_input_tokens"),
            cache_read_tokens: n("cache_read_input_tokens"),
        }
    }

    /// Everything the model had to read this turn (fresh + cached input).
    pub fn context_tokens(&self) -> u64 {
        self.input_tokens + self.cache_creation_tokens + self.cache_read_tokens
    }

    /// Tokens charged against the daily budget: fresh input, cache writes and
    /// output. Cache *reads* are re-reads of the same context and are excluded,
    /// otherwise a long-lived session would burn the budget on re-reading itself.
    pub fn budget_tokens(&self) -> u64 {
        self.input_tokens + self.cache_creation_tokens + self.output_tokens
    }

    fn is_zero(&self) -> bool {
        *self == Usage::default()
    }
}

/// Everything we keep from one CLI turn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TurnOutput {
    pub session_id: Option<String>,
    /// The model's reply text.
    pub text: String,
    /// Total usage from the `result` message (falls back to the last assistant message).
    pub usage: Usage,
    /// Context size seen by the *last* model call of the turn.
    pub context_tokens: u64,
    pub is_error: bool,
    /// Error text when `is_error` (or when the stream had no `result` at all).
    pub error: Option<String>,
}

/// Parse a whole stream (one JSON object per line).
pub fn parse_stream(input: &str) -> TurnOutput {
    let mut out = TurnOutput::default();
    let mut assistant_text = String::new();
    let mut last_assistant_usage: Option<Usage> = None;
    let mut result_usage: Option<Usage> = None;
    let mut saw_result = false;

    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(id) = v["session_id"].as_str() {
            if !id.is_empty() && out.session_id.is_none() {
                out.session_id = Some(id.to_string());
            }
        }
        match v["type"].as_str().unwrap_or("") {
            "system" if v["subtype"] == "init" => {
                if let Some(id) = v["session_id"].as_str() {
                    out.session_id = Some(id.to_string());
                }
            }
            "assistant" => {
                // Subagent output (none expected: tools are disabled) is not our reply.
                if !v["parent_tool_use_id"].is_null() {
                    continue;
                }
                let blocks = v["message"]["content"].as_array();
                for b in blocks.into_iter().flatten() {
                    if b["type"] == "text" {
                        if let Some(t) = b["text"].as_str() {
                            if !assistant_text.is_empty() {
                                assistant_text.push('\n');
                            }
                            assistant_text.push_str(t);
                        }
                    }
                }
                let u = Usage::from_value(&v["message"]["usage"]);
                if !u.is_zero() {
                    last_assistant_usage = Some(u);
                }
            }
            "result" => {
                saw_result = true;
                out.is_error = v["is_error"].as_bool().unwrap_or(false);
                if let Some(r) = v["result"].as_str() {
                    out.text = r.to_string();
                }
                let u = Usage::from_value(&v["usage"]);
                if !u.is_zero() {
                    result_usage = Some(u);
                }
                if let Some(id) = v["session_id"].as_str() {
                    out.session_id = Some(id.to_string());
                }
            }
            _ => {}
        }
    }

    if out.text.is_empty() {
        out.text = assistant_text;
    }
    out.usage = result_usage.or(last_assistant_usage).unwrap_or_default();
    out.context_tokens = last_assistant_usage.unwrap_or(out.usage).context_tokens();
    if out.is_error {
        out.error = Some(out.text.clone());
    } else if !saw_result {
        out.is_error = true;
        out.error = Some("stream ended without a result message".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK: &str = include_str!("../tests/fixtures/turn_ok.jsonl");
    const NOT_LOGGED_IN: &str = include_str!("../tests/fixtures/turn_not_logged_in.jsonl");

    #[test]
    fn parses_session_text_and_usage() {
        let t = parse_stream(OK);
        assert_eq!(
            t.session_id.as_deref(),
            Some("11111111-0000-4000-8000-000000000001")
        );
        assert!(!t.is_error);
        assert!(t.text.starts_with("Done:"));
        assert_eq!(t.usage.input_tokens, 32);
        assert_eq!(t.usage.output_tokens, 43);
        assert_eq!(t.usage.cache_creation_tokens, 4500);
        assert_eq!(t.usage.cache_read_tokens, 20000);
        // context = last assistant message: 20 + 500 + 12000
        assert_eq!(t.context_tokens, 12_520);
        assert_eq!(t.usage.budget_tokens(), 32 + 4500 + 43);
    }

    #[test]
    fn unknown_and_garbage_lines_are_ignored() {
        let t = parse_stream(
            "garbage\n{\"type\":\"zzz\"}\n[1,2]\n\n{\"type\":\"result\",\"result\":\"hi\"}",
        );
        assert_eq!(t.text, "hi");
        assert!(!t.is_error);
    }

    #[test]
    fn error_result_is_flagged() {
        let t = parse_stream(NOT_LOGGED_IN);
        assert!(t.is_error);
        assert!(t.error.unwrap().contains("Not logged in"));
    }

    #[test]
    fn missing_result_is_error_but_keeps_text() {
        let t = parse_stream(
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"partial\"}]}}",
        );
        assert!(t.is_error);
        assert_eq!(t.text, "partial");
    }

    #[test]
    fn empty_input_does_not_panic() {
        let t = parse_stream("");
        assert!(t.is_error);
        assert_eq!(t.context_tokens, 0);
    }
}
