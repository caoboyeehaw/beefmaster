//! Direct chat with one agent (the Hive's chat windows) and with the app helper. Crew and
//! research agents chat text only: no tools, the reply is never parsed for orders. The helper
//! is text only too unless the user gives it a code folder, and even then it is told to
//! prefer explaining over editing. One resumable session per chat, kept in `<dir>/<id>.json`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::runner::{Runner, TurnRequest};

/// A chat session is restarted (history kept for display) past this context size.
const CHAT_CONTEXT_CAP: u64 = 60_000;
/// Messages kept on disk per chat.
const KEEP: usize = 200;
/// The app helper's chat id.
pub const HELPER_ID: &str = "helper";
/// Built-in tools the helper gets inside its code folder: files only, never a shell.
pub const HELPER_CODE_TOOLS: &str = "Read,Grep,Glob,Edit,Write";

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
    pub effort: String,
    pub messages: Vec<ChatMessage>,
    /// Context of the live session (latest turn), 0 before the first reply.
    pub context_tokens: u64,
    pub context_cap: u64,
    /// The chat may edit files (the helper with a code folder).
    pub can_edit: bool,
}

/// Who answers a chat and how it runs.
#[derive(Debug, Clone, Default)]
pub struct Persona {
    pub id: String,
    pub name: String,
    pub role: String,
    pub model: String,
    /// Empty = the CLI default.
    pub effort: String,
    /// `--append-system-prompt` text.
    pub system: String,
    /// Prepended to the first message of a fresh session.
    pub preamble: String,
    /// Built-in tools; empty = text only.
    pub tools: String,
    pub cwd: Option<PathBuf>,
}

/// The persona of a research agent, or of a default trading agent (the app passes live
/// roster names through `trading_persona`).
pub fn persona(id: &str) -> Option<Persona> {
    let (name, role, model, effort) = crate::crew::spec_persona(id)
        .map(|(n, r)| (n, r, "haiku".to_string(), String::new()))
        .or_else(|| crate::research::spec_persona(id))?;
    Some(build(id, name, role, model, effort))
}

/// A trading agent as the roster has it now (user-chosen name and role).
pub fn trading_persona(id: &str, name: &str, role: &str) -> Persona {
    build(id, name.into(), role.into(), "haiku".into(), String::new())
}

fn build(id: &str, name: String, role: String, model: String, effort: String) -> Persona {
    let system = format!(
        "You are {name}, the {role} in Beefmaster, a paper-trading app. The user is chatting with you directly. \
         Answer conversationally and concisely in plain text. You cannot place, change or cancel orders from this chat, \
         and all money here is paper money; if asked to trade, explain what you would propose in your next crew cycle."
    );
    Persona {
        id: id.into(),
        preamble: crate::skills::preamble(id),
        name,
        role,
        model,
        effort,
        system,
        tools: String::new(),
        cwd: None,
    }
}

/// The app helper: guides the user around the UI and drives it with action tags the UI
/// runs. `code_dir` (opt-in) lets it read and, reluctantly, edit files there.
pub fn helper_persona(model: &str, effort: &str, code_dir: Option<PathBuf>) -> Persona {
    let code = match &code_dir {
        Some(d) => format!(
            "You have file tools (read, search, edit; no shell) inside the app's source folder {}. You are very reluctant \
             to change code: first answer with an explanation or a way to do it in the UI. Edit files only when the user \
             explicitly insists, keep the change minimal, and say exactly which files you changed.",
            d.display()
        ),
        None => "You have no file or code access. If the user wants a code change, say you would rather not, and that \
                 they can give you the app's source folder in Settings > Helper if they really want you to."
            .to_string(),
    };
    let system = format!(
        "You are Claude, the helper that lives in the bottom-right corner of Beefmaster, a paper-trading and backtesting app \
         (paper money only; it never trades real money). Help the user find their way around the UI, explain what they see \
         and do tasks in the app for them. Be brief and friendly, plain text. You can drive the UI by writing action tags on \
         their own line, which the app runs and hides: [[tab:NAME]] switches tab, [[point:TESTID]] walks you over to an \
         element and points at it (use data-testid values from the UI snapshot), [[open:scheduler]] (info scheduler), [[open:limiter]] \
         (action limiter: risk limits and what agents may do) or [[open:settings]] opens that popup, [[chat:AGENT_ID]] opens an agent's chat window. Point at things whenever it helps. You cannot \
         place orders; tell the user where to do it instead. {code}"
    );
    Persona {
        id: HELPER_ID.into(),
        name: "Claude".into(),
        role: "app helper".into(),
        model: model.into(),
        effort: effort.into(),
        system,
        preamble: String::new(),
        tools: if code_dir.is_some() {
            HELPER_CODE_TOOLS.into()
        } else {
            String::new()
        },
        cwd: code_dir,
    }
}

fn path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    session_id: Option<String>,
    context_tokens: u64,
    messages: Vec<ChatMessage>,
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
pub fn thread(dir: &Path, p: &Persona) -> ChatThread {
    let s = load(dir, &p.id);
    ChatThread {
        agent: p.id.clone(),
        name: p.name.clone(),
        role: p.role.clone(),
        model: p.model.clone(),
        effort: p.effort.clone(),
        messages: s.messages,
        context_tokens: s.context_tokens,
        context_cap: CHAT_CONTEXT_CAP,
        can_edit: !p.tools.is_empty(),
    }
}

/// Forget the thread and its session.
pub fn clear(dir: &Path, p: &Persona) -> ChatThread {
    let _ = std::fs::remove_file(path(dir, &p.id));
    thread(dir, p)
}

/// Send one user message and wait for the reply. `context` is fresh app state, included
/// every turn.
pub fn send(
    runner: &dyn Runner,
    dir: &Path,
    p: &Persona,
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
    let mut s = load(dir, &p.id);
    if s.context_tokens > CHAT_CONTEXT_CAP {
        s.session_id = None;
    }
    let mut prompt = String::new();
    if s.session_id.is_none() {
        prompt.push_str(&p.preamble);
        // A fresh session after a cap: carry the last few exchanges.
        let recent: Vec<String> = s
            .messages
            .iter()
            .rev()
            .take(6)
            .rev()
            .map(|m| {
                let who = if m.role == "user" { "User" } else { &p.name };
                format!("{who}: {}", m.text)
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
    let out = runner.run(&TurnRequest {
        prompt,
        system: p.system.clone(),
        resume: s.session_id.clone(),
        model: Some(p.model.clone()),
        effort: Some(p.effort.clone()).filter(|e| !e.is_empty()),
        tools: p.tools.clone(),
        cwd: p.cwd.clone(),
    })?;
    if out.is_error {
        return Err(out.error.unwrap_or_else(|| "the turn failed".into()));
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
    save(dir, &p.id, &s)?;
    Ok(thread(dir, p))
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
        let mo = persona("agent-1").unwrap();
        let t = send(&fake, &dir, &mo, "hi", "equity 100000", 10).unwrap();
        assert_eq!(t.messages.len(), 2);
        assert_eq!(t.messages[1].text, "Hello from Mo.");
        assert_eq!(
            (
                t.name.as_str(),
                t.model.as_str(),
                t.context_tokens,
                t.can_edit
            ),
            ("Mo", "haiku", 1200, false)
        );
        send(&fake, &dir, &mo, "again", "", 11).unwrap();
        let reqs = fake.0.lock().unwrap();
        assert!(reqs[0].resume.is_none() && reqs[0].prompt.starts_with("== YOUR SKILL FILE"));
        assert!(
            reqs[0].prompt.contains("equity 100000") && reqs[0].system.contains("cannot place")
        );
        assert!(reqs.iter().all(|r| r.tools.is_empty() && r.cwd.is_none()));
        assert_eq!(reqs[1].resume.as_deref(), Some("s1"));
        assert!(!reqs[1].prompt.contains("YOUR SKILL FILE"));
        drop(reqs);
        assert_eq!(thread(&dir, &mo).messages.len(), 4);
        assert!(clear(&dir, &mo).messages.is_empty());
        assert!(persona("nobody").is_none());
        assert!(send(&fake, &dir, &mo, "  ", "", 1).is_err());
        let zefa = persona("research-7").unwrap();
        assert_eq!(
            (
                zefa.name.as_str(),
                zefa.model.as_str(),
                zefa.effort.as_str()
            ),
            ("Zefa", "opus", "max")
        );
    }

    #[test]
    fn helper_is_text_only_until_given_a_code_folder() {
        let plain = helper_persona("sonnet", "medium", None);
        assert!(plain.tools.is_empty() && plain.cwd.is_none());
        assert!(plain.system.contains("[[point:") && plain.system.contains("cannot place orders"));
        let code = helper_persona("sonnet", "medium", Some(PathBuf::from("C:/src/app")));
        assert_eq!(code.tools, HELPER_CODE_TOOLS);
        assert!(!code.tools.contains("Bash"));
        assert!(code.system.contains("reluctant") && code.system.contains("insists"));
        let dir = std::env::temp_dir().join(format!("bm-helper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let fake = Fake(Mutex::new(Vec::new()));
        let t = send(
            &fake,
            &dir,
            &code,
            "where is the scheduler?",
            "tab: News",
            1,
        )
        .unwrap();
        assert!(t.can_edit && t.agent == HELPER_ID);
        let r = &fake.0.lock().unwrap()[0];
        assert_eq!(
            (r.model.as_deref(), r.effort.as_deref()),
            (Some("sonnet"), Some("medium"))
        );
        assert_eq!(r.cwd.as_deref(), Some(Path::new("C:/src/app")));
        assert!(r.prompt.starts_with("== CURRENT APP STATE ==\ntab: News"));
    }
}
