//! The Hive's chat windows: talk to any agent directly. Text only (see `bm_agents::chat`):
//! nothing said here becomes an order.

use std::collections::HashSet;
use std::sync::Mutex;

use bm_agents::chat::{self, ChatThread};
use bm_agents::{CliRunner, Runner};

use crate::{now, AppService};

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
    fn chat_dir(&self) -> std::path::PathBuf {
        self.home.join("agents").join("chats")
    }

    pub fn chat_thread(&self, agent: &str) -> Result<ChatThread, String> {
        chat::thread(&self.chat_dir(), agent)
    }

    pub fn chat_clear(&self, agent: &str) -> Result<ChatThread, String> {
        chat::clear(&self.chat_dir(), agent)
    }

    /// Test hook: chat through a fake runner.
    pub fn set_chat_runner(&mut self, runner: Box<dyn Runner>) {
        self.chat = ChatState::with_runner(runner);
    }

    pub fn chat_send(&self, agent: &str, message: &str) -> Result<ChatThread, String> {
        {
            let mut busy = self.chat.busy.lock().unwrap_or_else(|p| p.into_inner());
            if !busy.insert(agent.to_string()) {
                return Err("still answering your last message".into());
            }
        }
        let ctx = self.chat_context(agent);
        let r = chat::send(
            self.chat.runner.as_ref(),
            &self.chat_dir(),
            agent,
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
