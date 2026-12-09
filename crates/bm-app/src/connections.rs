//! What the app is plugged into, for the Monitor tab's connection web: each node says
//! whether a link (broker, database, Claude login, market data, ...) is up, and how to fix
//! it when it is not. Facts only; no secrets (never keys, never the account email).

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum LinkState {
    /// Connected and working.
    Ok,
    /// Works, with a caveat (delayed data, budget low, ...).
    Warn,
    /// Not connected: something the user must set up.
    Missing,
    /// Deliberately switched off.
    Off,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Link {
    pub id: String,
    pub label: String,
    /// Node this one hangs from in the web ("app" is the hub).
    pub parent: String,
    pub state: LinkState,
    pub detail: String,
    /// What to do when it is not `ok`.
    pub fix: Option<String>,
}

pub(crate) fn link(
    id: &str,
    label: &str,
    parent: &str,
    state: LinkState,
    detail: impl Into<String>,
    fix: Option<&str>,
) -> Link {
    Link {
        id: id.into(),
        label: label.into(),
        parent: parent.into(),
        state,
        detail: detail.into(),
        fix: fix.map(String::from),
    }
}

/// Facts about the user's `claude` CLI, from `claude auth status` (identity fields dropped).
#[derive(Debug, Clone, Default)]
pub struct ClaudeAuth {
    pub installed: bool,
    pub logged_in: bool,
    pub method: String,
    pub plan: String,
    pub expires: String,
}

impl ClaudeAuth {
    pub fn from_status_json(v: &Value) -> Self {
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        Self {
            installed: true,
            logged_in: v["loggedIn"].as_bool().unwrap_or(false),
            method: s("authMethod"),
            plan: s("subscriptionType"),
            expires: s("loginExpiresAt").chars().take(10).collect(),
        }
    }

    /// Ask the CLI. Never logs in or out; read-only.
    pub fn probe(program: &str) -> Self {
        let mut cmd = std::process::Command::new(program);
        cmd.args(["auth", "status"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        // Like the agent runner: on Windows the npm install is a `claude.cmd` shim.
        let out = cmd.output().or_else(|e| {
            if cfg!(windows) && e.kind() == std::io::ErrorKind::NotFound {
                let mut c = std::process::Command::new(format!("{program}.cmd"));
                c.args(["auth", "status"]);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    c.creation_flags(0x0800_0000);
                }
                c.output()
            } else {
                Err(e)
            }
        });
        match out {
            Err(_) => Self::default(),
            Ok(out) => serde_json::from_slice::<Value>(&out.stdout)
                .map(|v| Self::from_status_json(&v))
                .unwrap_or(Self {
                    installed: true,
                    ..Self::default()
                }),
        }
    }

    pub fn links(&self) -> Vec<Link> {
        let cli = if self.installed {
            link(
                "claude_cli",
                "Claude CLI",
                "agents",
                LinkState::Ok,
                "claude on PATH",
                None,
            )
        } else {
            link(
                "claude_cli",
                "Claude CLI",
                "agents",
                LinkState::Missing,
                "claude not found",
                Some("Install Claude Code (npm i -g @anthropic-ai/claude-code), or set BEEFMASTER_CLAUDE to its path."),
            )
        };
        let account = if self.logged_in {
            let plan = if self.plan.is_empty() {
                "subscription".into()
            } else {
                self.plan.clone()
            };
            let exp = if self.expires.is_empty() {
                String::new()
            } else {
                format!(", login until {}", self.expires)
            };
            link(
                "claude_account",
                "Claude account",
                "claude_cli",
                LinkState::Ok,
                format!("{plan} via {}{exp}", self.method),
                None,
            )
        } else {
            link(
                "claude_account",
                "Claude account",
                "claude_cli",
                LinkState::Missing,
                "not logged in",
                Some("Run `claude.cmd auth login` in a terminal. Agents use your own Claude login; the app never handles it."),
            )
        };
        vec![cli, account]
    }
}
