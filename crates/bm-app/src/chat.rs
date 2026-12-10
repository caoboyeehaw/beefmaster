//! Chat windows: talk to any agent directly (the Hive) or to the app helper (bottom right).
//! Nothing said here becomes an order (see `bm_agents::chat`). The helper's model, effort and
//! optional code folder are user settings in `<home>/helper.json`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Mutex;

use bm_agents::chat::{self, ChatThread, Persona, Visit, HELPER_ID, VISIT_ROUNDS};
use bm_agents::{CliRunner, Runner};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{now, AppService};

pub const HELPER_MODELS: [&str; 3] = ["haiku", "sonnet", "opus"];
pub const HELPER_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The helper's settings. Default: Sonnet at medium effort, no code access.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct HelperSettings {
    pub model: String,
    pub effort: String,
    /// The app's source folder. Set = the helper may read and (reluctantly) edit files there.
    pub code_dir: Option<String>,
    /// The helper walks over to agents in the Hive on its own now and then for a chat.
    #[serde(default = "yes")]
    pub visits: bool,
}

fn yes() -> bool {
    true
}

impl Default for HelperSettings {
    fn default() -> Self {
        Self {
            model: "sonnet".into(),
            effort: "medium".into(),
            code_dir: None,
            visits: true,
        }
    }
}

pub(crate) struct ChatState {
    runner: Box<dyn Runner>,
    /// Agents with a reply in flight (one message at a time per agent).
    busy: Mutex<HashSet<String>>,
}

impl ChatState {
    pub(crate) fn new(home: &std::path::Path) -> Self {
        let program = std::env::var("BEEFMASTER_CLAUDE").unwrap_or_else(|_| "claude".into());
        let work = home.join("agents").join("chat-work");
        let _ = std::fs::create_dir_all(&work);
        Self::with_runner(Box::new(CliRunner::new(program, work)))
    }

    pub(crate) fn with_runner(runner: Box<dyn Runner>) -> Self {
        Self {
            runner,
            busy: Mutex::new(HashSet::new()),
        }
    }
}

impl AppService {
    fn chat_dir(&self) -> PathBuf {
        self.home.join("agents").join("chats")
    }

    pub fn helper_settings(&self) -> HelperSettings {
        std::fs::read_to_string(self.home.join("helper.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn set_helper_settings(&self, mut h: HelperSettings) -> Result<HelperSettings, String> {
        if !HELPER_MODELS.contains(&h.model.as_str()) {
            return Err(format!("model must be one of {}", HELPER_MODELS.join(", ")));
        }
        if !HELPER_EFFORTS.contains(&h.effort.as_str()) {
            return Err(format!(
                "effort must be one of {}",
                HELPER_EFFORTS.join(", ")
            ));
        }
        h.code_dir = h
            .code_dir
            .map(|d| d.trim().to_string())
            .filter(|d| !d.is_empty());
        if let Some(d) = &h.code_dir {
            let p = PathBuf::from(d);
            if !p.is_absolute() || !p.is_dir() {
                return Err(format!(
                    "code folder `{d}` is not an existing absolute folder"
                ));
            }
        }
        let text = serde_json::to_string_pretty(&h).map_err(|e| e.to_string())?;
        std::fs::write(self.home.join("helper.json"), text).map_err(|e| e.to_string())?;
        Ok(h)
    }

    fn persona(&self, agent: &str) -> Result<Persona, String> {
        if agent == HELPER_ID {
            let h = self.helper_settings();
            let dir = h.code_dir.map(PathBuf::from).filter(|p| p.is_dir());
            return Ok(chat::helper_persona(&h.model, &h.effort, dir));
        }
        if let Some(a) = self.agents().into_iter().find(|a| a.id == agent) {
            let mut p = chat::trading_persona(&a.id, &a.name, &a.role);
            p.context_cap = a.context_cap;
            return Ok(p);
        }
        let mut p = chat::persona(agent)
            .filter(|_| agent.starts_with("research-"))
            .ok_or_else(|| format!("unknown agent `{agent}`"))?;
        // A researcher's own limit bounds its chat; unset keeps the chat default.
        p.context_cap = self
            .research
            .agents()
            .into_iter()
            .find(|r| r.id == agent)
            .map_or(0, |r| r.context_cap);
        Ok(p)
    }

    /// Reset an agent's context: a fresh crew session (trading) or a zeroed meter (research),
    /// and a fresh chat session; skill files and the messages on screen stay. `keep_summary`
    /// (trading only) has the agent summarize first so the next session starts with its notes.
    pub fn reset_agent_context(&self, agent: &str, keep_summary: bool) -> Result<(), String> {
        let persona = self.persona(agent)?;
        if agent == HELPER_ID {
            return Err("the helper has no crew context; clear its chat instead".into());
        }
        if agent.starts_with("research-") {
            self.research.reset_context(agent)?;
        } else {
            self.crew_edit(|crew| crew.reset_context(agent, keep_summary))?;
        }
        chat::reset_session(&self.chat_dir(), &persona)?;
        Ok(())
    }

    pub fn chat_thread(&self, agent: &str) -> Result<ChatThread, String> {
        Ok(chat::thread(&self.chat_dir(), &self.persona(agent)?))
    }

    pub fn chat_clear(&self, agent: &str) -> Result<ChatThread, String> {
        Ok(chat::clear(&self.chat_dir(), &self.persona(agent)?))
    }

    /// Test hook: chat through a fake runner.
    pub fn set_chat_runner(&mut self, runner: Box<dyn Runner>) {
        self.chat = ChatState::with_runner(runner);
    }

    /// `ui` is the helper's snapshot of the screen (tab, visible elements); ignored for agents.
    pub fn chat_send(&self, agent: &str, message: &str, ui: &str) -> Result<ChatThread, String> {
        let persona = self.persona(agent)?;
        {
            let mut busy = self.chat.busy.lock().unwrap_or_else(|p| p.into_inner());
            if !busy.insert(agent.to_string()) {
                return Err("still answering your last message".into());
            }
        }
        let ctx = if agent == HELPER_ID {
            self.helper_context(ui)
        } else {
            self.chat_context(agent)
        };
        let r = chat::send(
            self.chat.runner.as_ref(),
            &self.chat_dir(),
            &persona,
            message,
            &ctx,
            now(),
        );
        self.chat
            .busy
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(agent);
        r
    }

    /// The helper walks over to `agent` and they talk for `VISIT_ROUNDS` exchanges. The helper's
    /// lines come from one-shot Haiku turns; the agent answers in its own chat session, so the
    /// whole talk shows in that agent's chat window. Text only: nothing said becomes an order.
    pub fn helper_visit(&self, agent: &str) -> Result<Visit, String> {
        if agent == HELPER_ID {
            return Err("the helper cannot visit itself".into());
        }
        let persona = self.persona(agent)?;
        {
            let mut busy = self.chat.busy.lock().unwrap_or_else(|p| p.into_inner());
            if !busy.insert(agent.to_string()) {
                return Err(format!("{} is busy chatting", persona.name));
            }
        }
        let run = || -> Result<Visit, String> {
            let facts = self.chat_context(agent);
            let runner = self.chat.runner.as_ref();
            let mut said = Vec::new();
            for round in 0..VISIT_ROUNDS {
                let line =
                    chat::visit_line(runner, &persona, &facts, &said, round + 1 == VISIT_ROUNDS)?;
                let t = chat::send_from(
                    runner,
                    &self.chat_dir(),
                    &persona,
                    "helper",
                    &line,
                    &facts,
                    now(),
                )?;
                let n = t.messages.len();
                said.extend(t.messages.into_iter().skip(n.saturating_sub(2)));
            }
            Ok(Visit {
                agent: agent.to_string(),
                name: persona.name.clone(),
                messages: said,
            })
        };
        let r = run();
        self.chat
            .busy
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(agent);
        r
    }

    /// The helper sees the app's state and what is on screen.
    fn helper_context(&self, ui: &str) -> String {
        let accounts: Vec<String> = self
            .broker()
            .accounts()
            .into_iter()
            .map(|a| {
                format!(
                    "{} ({}): equity ${:.0}, cash ${:.0}, {} position(s){}",
                    a.id,
                    a.label,
                    a.equity,
                    a.cash,
                    a.positions.len(),
                    if a.halted { ", halted" } else { "" }
                )
            })
            .collect();
        let ui: String = ui.chars().take(8000).collect();
        format!(
            "Paper accounts:
{}
Crew cycle every {} min during US market hours.
== UI SNAPSHOT ==
{}",
            accounts.join(
                "
"
            ),
            self.cycle_minutes(),
            ui.trim()
        )
    }

    /// Fresh facts for the agent: its paper account and recent posts (trading agents), or
    /// its published sheets (researchers).
    fn chat_context(&self, agent: &str) -> String {
        let mut out = Vec::new();
        if let Some(a) = self.broker().account(agent) {
            out.push(format!(
                "Your paper account {}: equity ${:.0}, cash ${:.0}, realized P&L ${:.0}, {} open position(s){}.",
                a.id,
                a.equity,
                a.cash,
                a.realized,
                a.positions.len(),
                if a.halted { ", HALTED" } else { "" }
            ));
            let posts: Vec<String> = bm_agents::Blackboard::open(self.board_path.clone())
                .recent(200)
                .into_iter()
                .filter(|p| p.author == agent)
                .rev()
                .take(5)
                .map(|p| {
                    format!(
                        "- [{}] {}",
                        p.kind,
                        p.text.chars().take(240).collect::<String>()
                    )
                })
                .collect();
            if !posts.is_empty() {
                out.push(format!(
                    "Your latest blackboard posts:\n{}",
                    posts.join("\n")
                ));
            }
        } else if agent.starts_with("research-") {
            let docs: Vec<String> = self
                .research
                .library()
                .list()
                .into_iter()
                .filter(|d| d.author == agent)
                .take(8)
                .map(|d| {
                    format!(
                        "- {} (rating {}/100, Sharpe {:.2})",
                        d.title, d.rating, d.sharpe
                    )
                })
                .collect();
            if !docs.is_empty() {
                out.push(format!("Your latest Library sheets:\n{}", docs.join("\n")));
            }
        }
        out.join("\n")
    }
}
