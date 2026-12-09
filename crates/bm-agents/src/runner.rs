//! Process spawning for the `claude` CLI. The only module that touches processes.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::stream::{parse_stream, TurnOutput};

/// One CLI turn to run.
#[derive(Debug, Clone, Default)]
pub struct TurnRequest {
    pub prompt: String,
    /// Single-line role text for `--append-system-prompt`.
    pub system: String,
    pub resume: Option<String>,
    /// Per-turn `--model` (`opus`/`sonnet`/`haiku`); `None` = the runner's default.
    pub model: Option<String>,
    /// Per-turn `--effort` (`low`/`medium`/`high`/`xhigh`/`max`); `None` = the CLI default.
    pub effort: Option<String>,
    /// Comma-separated built-in tools (`--tools`); empty = text only (every crew turn).
    /// Non-empty runs with `--permission-mode acceptEdits` inside `cwd`.
    pub tools: String,
    /// Working dir for this turn; `None` = the runner's empty work dir.
    pub cwd: Option<PathBuf>,
}

/// Runs one turn. The crew only talks to this trait, so tests inject a fake.
pub trait Runner: Send + Sync {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String>;
}

/// Real runner: shells out to the user's own logged-in `claude`.
#[derive(Debug, Clone)]
pub struct CliRunner {
    pub program: String,
    pub model: String,
    /// Working dir for the child; keep it an empty dir so no CLAUDE.md is picked up.
    pub work_dir: PathBuf,
    pub timeout: Duration,
}

impl CliRunner {
    pub fn new(program: impl Into<String>, work_dir: PathBuf) -> Self {
        Self {
            program: program.into(),
            model: "haiku".into(),
            work_dir,
            timeout: Duration::from_secs(300),
        }
    }

    /// Exact CLI args. The prompt is NOT here: it goes over stdin (`-p` with no
    /// prompt argument reads stdin), which avoids Windows command-line length
    /// limits and `.cmd` shim quoting of multi-line text.
    /// Never `--bare` (it ignores the user's subscription login).
    pub fn args(&self, req: &TurnRequest) -> Vec<String> {
        let model = req.model.as_deref().unwrap_or(&self.model);
        let mut a: Vec<String> = [
            "-p",
            "--model",
            model,
            "--output-format",
            "stream-json",
            "--verbose",
            // Text only unless the turn names tools; never skills or MCP servers.
            "--tools",
            req.tools.as_str(),
            "--disable-slash-commands",
            "--strict-mcp-config",
        ]
        .map(String::from)
        .to_vec();
        if !req.tools.is_empty() {
            a.push("--permission-mode".into());
            a.push("acceptEdits".into());
        }
        if let Some(e) = req.effort.as_deref().filter(|e| !e.is_empty()) {
            a.push("--effort".into());
            a.push(e.to_string());
        }
        if !req.system.is_empty() {
            a.push("--append-system-prompt".into());
            a.push(sanitize_arg(&req.system));
        }
        if let Some(id) = &req.resume {
            a.push("--resume".into());
            a.push(id.clone());
        }
        a
    }

    fn spawn(
        &self,
        program: &str,
        args: &[String],
        cwd: &std::path::Path,
    ) -> std::io::Result<std::process::Child> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Don't let a parent Claude Code session's markers leak into the child.
        for k in [
            "CLAUDECODE",
            "CLAUDE_CODE_SIMPLE",
            "CLAUDE_CODE_ENTRYPOINT",
            "CLAUDE_CODE_CHILD_SESSION",
        ] {
            cmd.env_remove(k);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        cmd.spawn()
    }
}

/// `.cmd` shims go through cmd.exe: strip characters it would interpret.
fn sanitize_arg(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\n' | '\r' => ' ',
            '"' | '%' | '&' | '|' | '<' | '>' | '^' | '!' => ' ',
            c => c,
        })
        .collect()
}

impl Runner for CliRunner {
    fn run(&self, req: &TurnRequest) -> Result<TurnOutput, String> {
        std::fs::create_dir_all(&self.work_dir).map_err(|e| format!("work dir: {e}"))?;
        let args = self.args(req);
        let cwd = req.cwd.clone().unwrap_or_else(|| self.work_dir.clone());
        let mut child = match self.spawn(&self.program, &args, &cwd) {
            Ok(c) => c,
            // Windows npm install ships `claude.cmd`; CreateProcess won't find it as `claude`.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && cfg!(windows) => self
                .spawn(&format!("{}.cmd", self.program), &args, &cwd)
                .map_err(|e2| format!("cannot start `{}`: {e} / {e2}", self.program))?,
            Err(e) => return Err(format!("cannot start `{}`: {e}", self.program)),
        };

        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        let prompt = req.prompt.clone();
        let writer = std::thread::spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        });
        let mut stdout = child.stdout.take().ok_or("no stdout")?;
        let mut stderr = child.stderr.take().ok_or("no stderr")?;
        let out_t = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = stdout.read_to_end(&mut b);
            b
        });
        let err_t = std::thread::spawn(move || {
            let mut b = Vec::new();
            let _ = stderr.read_to_end(&mut b);
            b
        });

        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s,
                Ok(None) if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("claude timed out after {:?}", self.timeout));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(e) => return Err(format!("wait: {e}")),
            }
        };
        let _ = writer.join();
        let out = String::from_utf8_lossy(&out_t.join().unwrap_or_default()).into_owned();
        let err = String::from_utf8_lossy(&err_t.join().unwrap_or_default()).into_owned();

        let mut turn = parse_stream(&out);
        if turn.is_error && turn.text.is_empty() {
            let detail = err.trim();
            turn.error = Some(format!(
                "claude exited {status} with no reply{}{}",
                if detail.is_empty() { "" } else { ": " },
                detail.chars().take(400).collect::<String>()
            ));
        }
        Ok(turn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runner() -> CliRunner {
        CliRunner::new("claude", std::env::temp_dir())
    }

    #[test]
    fn args_exact_and_never_bare() {
        let r = runner();
        let a = r.args(&TurnRequest {
            prompt: "x".into(),
            system: "You are \"A\" & B\nline".into(),
            resume: Some("sid-1".into()),
            ..Default::default()
        });
        assert_eq!(
            a,
            [
                "-p",
                "--model",
                "haiku",
                "--output-format",
                "stream-json",
                "--verbose",
                "--tools",
                "",
                "--disable-slash-commands",
                "--strict-mcp-config",
                "--append-system-prompt",
                "You are  A    B line",
                "--resume",
                "sid-1",
            ]
        );
        assert!(!a.iter().any(|s| s == "--bare" || s == "--permission-mode"));
        let tools = r.args(&TurnRequest {
            tools: "Read,Edit".into(),
            ..Default::default()
        });
        assert!(tools.windows(2).any(|w| w == ["--tools", "Read,Edit"]));
        assert!(tools
            .windows(2)
            .any(|w| w == ["--permission-mode", "acceptEdits"]));
    }

    #[test]
    fn model_and_effort_per_turn() {
        let a = runner().args(&TurnRequest {
            model: Some("opus".into()),
            effort: Some("medium".into()),
            ..Default::default()
        });
        let at = |k: &str| a.iter().position(|s| s == k).unwrap();
        assert_eq!(a[at("--model") + 1], "opus");
        assert_eq!(a[at("--effort") + 1], "medium");
        assert!(a.windows(2).any(|w| w == ["--tools", ""]));
        assert!(!a.iter().any(|s| s == "--bare"));
    }

    #[test]
    fn fresh_turn_has_no_resume() {
        let a = runner().args(&TurnRequest::default());
        assert!(!a
            .iter()
            .any(|s| s == "--resume" || s == "--append-system-prompt"));
    }

    #[cfg(unix)]
    fn make_executable(p: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    fn make_executable(_: &std::path::Path) {}

    /// Real process spawn against a stand-in `claude` script that prints a fixture.
    #[test]
    fn spawns_fake_cli_and_parses() {
        let dir = std::env::temp_dir().join(format!("bm-agents-fake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fixture = std::fs::canonicalize(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/turn_ok.jsonl"
        ))
        .unwrap();
        let fixture = fixture
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_string();
        let script = if cfg!(windows) {
            let p = dir.join("fakeclaude.cmd");
            std::fs::write(&p, format!("@echo off\r\ntype \"{fixture}\"\r\n")).unwrap();
            p
        } else {
            let p = dir.join("fakeclaude.sh");
            std::fs::write(&p, format!("#!/bin/sh\ncat '{fixture}'\n")).unwrap();
            make_executable(&p);
            p
        };
        let r = CliRunner::new(script.to_string_lossy(), dir.join("work"));
        let t = r
            .run(&TurnRequest {
                prompt: "hello".into(),
                system: "role".into(),
                ..Default::default()
            })
            .unwrap();
        assert!(!t.is_error);
        assert_eq!(t.usage.cache_read_tokens, 20000);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_binary_is_an_error_not_a_panic() {
        let r = CliRunner::new("definitely-not-a-real-claude-bin", std::env::temp_dir());
        assert!(r.run(&TurnRequest::default()).is_err());
    }
}
