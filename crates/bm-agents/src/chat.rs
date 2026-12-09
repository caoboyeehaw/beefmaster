//! Direct chat with one agent (the Hive's chat window). Text only: the CLI runs with no
//! tools, the reply is never parsed for orders, and the agent is told it cannot trade from
//! here. One resumable session per agent, kept in `<dir>/<agent>.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::runner::{Runner, TurnRequest};

/// A chat session is restarted (history kept for display) past this context size.
const CHAT_CONTEXT_CAP: u64 = 60_000;
/// Messages kept on disk per agent.
const KEEP: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatMessage {
    /// "user" or "agent".
    pub role: String,
    pub text: String,
    /// Unix seconds.
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChatThread {
    pub agent: String,
    pub name: String,
    pub role: String,
    pub model: String,
    pub messages: Vec<ChatMessage>,
    /// Context of the live session (latest turn), 0 before the first reply.
    pub context_tokens: u64,
    pub context_cap: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    session_id: Option<String>,
    context_tokens: u64,
    messages: Vec<ChatMessage>,
}

/// (name, role, model, effort) of any agent in either crew.
pub fn persona(id: &str) -> Option<(String, String, String, String)> {
    crate::crew::spec_persona(id)
        .map(|(n, r)| (n, r, "haiku".to_string(), String::new()))
        .or_else(|| crate::research::spec_persona(id))
}

fn path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn load(dir: &Path, id: &str) -> Stored {
    std::fs::read_to_string(path(dir, id))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(dir: &Path, id: &str, s: &Stored) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(s).map_err(|e| e.to_string())?;
    std::fs::write(path(dir, id), text).map_err(|e| e.to_string())
}

/// The thread as stored (no CLI call).
pub fn thread(dir: &Path, id: &str) -> Result<ChatThread, String> {
    let (name, role, model, _) = persona(id).ok_or_else(|| format!("unknown agent `{id}`"))?;
    let s = load(dir, id);
    Ok(ChatThread {
        agent: id.into(),
        name,
        role,
        model,
        messages: s.messages,
        context_tokens: s.context_tokens,
        context_cap: CHAT_CONTEXT_CAP,
    })
}

/// Forget the thread and its session.
pub fn clear(dir: &Path, id: &str) -> Result<ChatThread, String> {
    let _ = std::fs::remove_file(path(dir, id));
    thread(dir, id)
}

/// Send one user message and wait for the agent's reply. `context` is fresh app state for
/// the agent (its account, recent posts), included every turn.
pub fn send(
    runner: &dyn Runner,
    dir: &Path,
    id: &str,
    message: &str,
    context: &str,
    now: i64,
) -> Result<ChatThread, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("empty message".into());
    }
    if message.chars().count() > 4000 {
        return Err("message too long (4000 characters max)".into());
    }
    let (name, role, model, effort) = persona(id).ok_or_else(|| format!("unknown agent `{id}`"))?;
    let mut s = load(dir, id);
    if s.context_tokens > CHAT_CONTEXT_CAP {
        s.session_id = None;
    }
    let mut prompt = String::new();
    if s.session_id.is_none() {
        prompt.push_str(&crate::skills::preamble(id));
        // A fresh session after a cap: carry the last few exchanges.
        let recent: Vec<String> = s
            .messages
            .iter()
            .rev()
            .take(6)
            .rev()
            .map(|m| {
                format!(
                    "{}: {}",
                    if m.role == "user" { "User" } else { &name },
                    m.text
                )
            })
            .collect();
        if !recent.is_empty() {
            prompt.push_str(&format!(
                "== EARLIER IN THIS CHAT ==\n{}\n\n",
                recent.join("\n")
            ));
        }
    }
    if !context.trim().is_empty() {
        prompt.push_str(&format!("== CURRENT APP STATE ==\n{}\n\n", context.trim()));
    }
    prompt.push_str(&format!("== USER ==\n{message}"));
    let system = format!(
        "You are {name}, the {role} in Beefmaster, a paper-trading app. The user is chatting with you directly. \
         Answer conversationally and concisely in plain text. You cannot place, change or cancel orders from this chat, \
         and all money here is paper money; if asked to trade, explain what you would propose in your next crew cycle."
    );
    let out = runner.run(&TurnRequest {
        prompt,
        system,
        resume: s.session_id.clone(),
        model: Some(model),
        effort: Some(effort).filter(|e| !e.is_empty()),
    })?;
    if out.is_error {
        return Err(out
            .error
            .unwrap_or_else(|| "the agent's turn failed".into()));
    }
    s.session_id = out.session_id.or(s.session_id);
    s.context_tokens = out.context_tokens.max(out.usage.context_tokens());
    s.messages.push(ChatMessage {
        role: "user".into(),
        text: message.into(),
        at: now,
    });
    s.messages.push(ChatMessage {
        role: "agent".into(),
        text: out.text.trim().to_string(),
        at: now,
    });
    let excess = s.messages.len().saturating_sub(KEEP);
    s.messages.drain(..excess);
    save(dir, id, &s)?;
    thread(dir, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::TurnOutput;
    use std::sync::Mutex;

    struct Fake(Mutex<Vec<TurnRequest>>);
    impl Runner for Fake {
        fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
            self.0.lock().unwrap().push(req.clone());
            Ok(TurnOutput {
                session_id: Some("s1".into()),
                text: " Hello from Mo. ".into(),
                context_tokens: 1200,
                ..Default::default()
            })
        }
    }

    #[test]
    fn chat_resumes_its_session_and_never_gets_tools() {
        let dir = std::env::temp_dir().join(format!("bm-chat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Fake(Mutex::new(Vec::new()));
        let t = send(&fake, &dir, "agent-1", "hi", "equity 100000", 10).unwrap();
        assert_eq!(t.messages.len(), 2);
        assert_eq!(t.messages[1].text, "Hello from Mo.");
        assert_eq!(
            (t.name.as_str(), t.model.as_str(), t.context_tokens),
            ("Mo", "haiku", 1200)
        );
        send(&fake, &dir, "agent-1", "again", "", 11).unwrap();
        let reqs = fake.0.lock().unwrap();
        assert!(reqs[0].resume.is_none() && reqs[0].prompt.starts_with("== YOUR SKILL FILE"));
        assert!(
            reqs[0].prompt.contains("equity 100000") && reqs[0].system.contains("cannot place")
        );
        assert_eq!(reqs[1].resume.as_deref(), Some("s1"));
        assert!(!reqs[1].prompt.contains("YOUR SKILL FILE"));
        drop(reqs);
        assert_eq!(thread(&dir, "agent-1").unwrap().messages.len(), 4);
        assert!(clear(&dir, "agent-1").unwrap().messages.is_empty());
        assert!(send(&fake, &dir, "nobody", "hi", "", 1).is_err());
        assert!(send(&fake, &dir, "agent-1", "  ", "", 1).is_err());
        let zefa = persona("research-7").unwrap();
        assert_eq!(
            (zefa.0.as_str(), zefa.2.as_str(), zefa.3.as_str()),
            ("Zefa", "opus", "max")
        );
    }
}
