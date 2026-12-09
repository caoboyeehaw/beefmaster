//! The research crew: seven agents in a hierarchy (Atlas, the Opus lead; five Sonnet researchers,
//! Rook and Ember shipped disabled; Zefa, a principal researcher on Opus at max effort). Each agent's skill file (its CLAUDE.md) opens every turn. On demand only: the lead plans a round, researchers request
//! backtests through structured actions, the app runs them, researchers write findings, the
//! lead reviews and publishes the round's documents (JSON + PDF) to the [`Library`].
//!
//! Backtest-only: no broker, no credentials, no orders. Agents get no tools (`--tools ""`);
//! they answer with one fenced json block and the app executes it.

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::contract::extract_json;
use crate::crew::clip;
use crate::doc::{valid_id, DocMetrics, Library, ResearchDoc};
use crate::runner::{CliRunner, Runner, TurnRequest};

pub const MODELS: [&str; 3] = ["opus", "sonnet", "haiku"];
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// What a round may spend. Everything is bounded; nothing here is a prompt rule.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_backtests_per_researcher: usize,
    pub max_findings_per_researcher: usize,
    pub max_docs: usize,
    /// Fresh input + cache writes + output tokens, summed over every turn of the round.
    pub round_token_budget: u64,
    pub max_curve_points: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_backtests_per_researcher: 3,
            max_findings_per_researcher: 2,
            // Five researchers (two findings each) feed one lead review.
            max_docs: 6,
            round_token_budget: 400_000,
            max_curve_points: 240,
        }
    }
}

/// What the crew needs from the app: run a backtest (full result with curves) and list the catalog.
pub trait ResearchTools: Sync {
    /// Request `{strategy, symbols, params, start, end}` (dates `YYYY-MM-DD`). Returns
    /// `{"error": ...}` or `{strategy,name,symbols,benchmark_symbol,start,end,params,
    /// synthetic,metrics,benchmark_metrics,is_metrics?,oos_metrics?,split_date?,t,equity,benchmark}`.
    fn backtest(&self, req: &Value) -> Value;
    fn catalog(&self) -> Value;
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(default)]
#[ts(export)]
pub struct ResearchAgent {
    pub id: String,
    pub name: String,
    pub role: String,
    pub lead: bool,
    pub enabled: bool,
    /// `opus` / `sonnet` / `haiku`.
    pub model: String,
    /// `low` / `medium` / `high`.
    pub effort: String,
    /// `idle` / `working` / `error` / `disabled` (computed on read).
    pub status: String,
    pub last_message: String,
    /// The CLI's own error text (for example a model your plan lacks); empty when fine.
    pub last_error: String,
    #[ts(type = "number | null")]
    pub last_run_at: Option<i64>,
    /// Tokens this agent used in the latest round.
    pub round_tokens: u64,
    /// What the model read on its latest turn (fresh + cached input): its context size.
    pub context_tokens: u64,
    /// Lifetime totals across every round.
    pub total_tokens: u64,
    pub turns: u64,
}

struct Spec {
    id: &'static str,
    name: &'static str,
    role: &'static str,
    focus: &'static str,
    model: &'static str,
    effort: &'static str,
    enabled: bool,
}

/// (name, role, model, effort) of a research agent, at its defaults.
pub(crate) fn spec_persona(id: &str) -> Option<(String, String, String, String)> {
    SPECS.iter().find(|s| s.id == id).map(|s| {
        (
            s.name.to_string(),
            s.role.to_string(),
            s.model.to_string(),
            s.effort.to_string(),
        )
    })
}

const SPECS: [Spec; 7] = [
    Spec {
        id: "research-1",
        name: "Atlas",
        role: "lead researcher",
        focus: "frames the round, assigns hypotheses, reviews every finding with skepticism and publishes only what survives",
        model: "opus",
        effort: "medium",
        enabled: true,
    },
    Spec {
        id: "research-2",
        name: "Quill",
        role: "trend and momentum researcher",
        focus: "trend following, breakouts, relative strength, moving-average and momentum systems",
        model: "sonnet",
        effort: "high",
        enabled: true,
    },
    Spec {
        id: "research-3",
        name: "Sage",
        role: "mean-reversion and volatility researcher",
        focus: "oversold and overbought reversion, Bollinger and RSI setups, volatility premium, option structures",
        model: "sonnet",
        effort: "high",
        enabled: true,
    },
    Spec {
        id: "research-4",
        name: "Rook",
        role: "cross-asset and regime researcher",
        focus: "rotation, risk-on and risk-off regimes, bonds and gold versus equities, defensive overlays",
        model: "sonnet",
        effort: "high",
        enabled: false,
    },
    Spec {
        id: "research-5",
        name: "Ember",
        role: "robustness and sizing researcher",
        focus: "parameter sensitivity, drawdown control, volatility targeting, honest out-of-sample checks",
        model: "sonnet",
        effort: "high",
        enabled: false,
    },
    Spec {
        id: "research-6",
        name: "Strike",
        role: "options income and spreads researcher",
        focus: "cash-secured puts, the wheel, covered calls, verticals and condors; strike delta, expiry, assignment and tail risk",
        model: "sonnet",
        effort: "high",
        enabled: true,
    },
    Spec {
        id: "research-7",
        name: "Zefa",
        role: "principal researcher",
        focus: "the hardest open questions: options spreads and income, walk-forward robustness across many symbols, and combining the lab's survivors into portfolios",
        model: "opus",
        effort: "max",
        enabled: true,
    },
];

fn default_agents() -> Vec<ResearchAgent> {
    SPECS
        .iter()
        .enumerate()
        .map(|(i, s)| ResearchAgent {
            id: s.id.into(),
            name: s.name.into(),
            role: s.role.into(),
            lead: i == 0,
            enabled: s.enabled,
            model: s.model.into(),
            effort: s.effort.into(),
            status: "idle".into(),
            ..Default::default()
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogLine {
    #[ts(type = "number")]
    pub at: i64,
    /// Agent id, or `app` / `lead`.
    pub agent: String,
    /// `info` / `plan` / `backtest` / `finding` / `doc` / `error`.
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RoundStatus {
    pub running: bool,
    pub goal: String,
    /// `plan` / `research` / `write` / `review` / `done`.
    pub phase: String,
    #[ts(type = "number | null")]
    pub started_at: Option<i64>,
    #[ts(type = "number | null")]
    pub finished_at: Option<i64>,
    pub lines: Vec<LogLine>,
    /// Ids of documents the round published.
    pub docs: Vec<String>,
    pub error: Option<String>,
    pub tokens: u64,
    pub token_budget: u64,
}

/// Fields the UI may change on an agent; anything `None` stays as is.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AgentPatch {
    pub enabled: Option<bool>,
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub struct ResearchCrew {
    dir: PathBuf,
    runner: Box<dyn Runner>,
    library: Library,
    limits: Limits,
    agents: Mutex<Vec<ResearchAgent>>,
    round: Mutex<RoundStatus>,
}

fn now_secs() -> i64 {
    chrono::Utc::now().timestamp()
}

impl ResearchCrew {
    /// Real crew: each agent's turn is the user's own `claude` CLI with its own `--model` / `--effort`.
    pub fn new(dir: PathBuf, claude_bin: String) -> Self {
        let mut runner = CliRunner::new(claude_bin, dir.join("claude-work"));
        // Max-effort turns (Zefa) think longer than the others.
        runner.timeout = std::time::Duration::from_secs(900);
        Self::with_runner(dir, Box::new(runner))
    }

    pub fn with_runner(dir: PathBuf, runner: Box<dyn Runner>) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        let mut agents = default_agents();
        let saved: Vec<ResearchAgent> = std::fs::read_to_string(dir.join("agents.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        for a in &mut agents {
            if let Some(s) = saved.iter().find(|s| s.id == a.id) {
                a.enabled = s.enabled;
                if MODELS.contains(&s.model.as_str()) {
                    a.model = s.model.clone();
                }
                if EFFORTS.contains(&s.effort.as_str()) {
                    a.effort = s.effort.clone();
                }
                a.last_message = s.last_message.clone();
                a.last_error = s.last_error.clone();
                a.last_run_at = s.last_run_at;
                a.round_tokens = s.round_tokens;
                a.context_tokens = s.context_tokens;
                // Lifetime counters arrived after the first rounds: never show less than the last round.
                a.total_tokens = s.total_tokens.max(s.round_tokens);
                a.turns = s.turns;
            }
        }
        Self {
            library: Library::new(dir.join("docs")),
            dir,
            runner,
            limits: Limits::default(),
            agents: Mutex::new(agents),
            round: Mutex::new(RoundStatus::default()),
        }
    }

    pub fn set_limits(&mut self, l: Limits) {
        self.limits = l;
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    fn agents_lock(&self) -> std::sync::MutexGuard<'_, Vec<ResearchAgent>> {
        self.agents.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn round_lock(&self) -> std::sync::MutexGuard<'_, RoundStatus> {
        self.round.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn save(&self, agents: &[ResearchAgent]) {
        if let Ok(j) = serde_json::to_string_pretty(agents) {
            let _ = std::fs::write(self.dir.join("agents.json"), j);
        }
    }

    pub fn agents(&self) -> Vec<ResearchAgent> {
        let mut v = self.agents_lock().clone();
        for a in &mut v {
            if !a.enabled {
                a.status = "disabled".into();
            } else if a.status != "working" && !a.last_error.is_empty() {
                a.status = "error".into();
            } else if a.status.is_empty() {
                a.status = "idle".into();
            }
        }
        v
    }

    pub fn set_agent(&self, id: &str, p: AgentPatch) -> Result<Vec<ResearchAgent>, String> {
        if let Some(m) = &p.model {
            if !MODELS.contains(&m.as_str()) {
                return Err(format!("model must be one of {}", MODELS.join(", ")));
            }
        }
        if let Some(e) = &p.effort {
            if !EFFORTS.contains(&e.as_str()) {
                return Err(format!("effort must be one of {}", EFFORTS.join(", ")));
            }
        }
        {
            let mut v = self.agents_lock();
            let a = v
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or_else(|| format!("unknown research agent `{id}`"))?;
            if let Some(e) = p.enabled {
                a.enabled = e;
            }
            if let Some(m) = p.model {
                if a.model != m {
                    a.last_error.clear(); // a model switch is the fix for a model error
                }
                a.model = m;
            }
            if let Some(e) = p.effort {
                a.effort = e;
            }
            self.save(&v);
        }
        Ok(self.agents())
    }

    pub fn status(&self) -> RoundStatus {
        self.round_lock().clone()
    }

    fn log(&self, agent: &str, kind: &str, text: impl Into<String>) {
        let mut r = self.round_lock();
        r.lines.push(LogLine {
            at: now_secs(),
            agent: agent.into(),
            kind: kind.into(),
            text: text.into(),
        });
        let n = r.lines.len();
        if n > 500 {
            r.lines.drain(..n - 500);
        }
    }

    fn set_phase(&self, p: &str) {
        self.round_lock().phase = p.into();
    }

    fn set_agent_state(&self, id: &str, f: impl FnOnce(&mut ResearchAgent)) {
        let mut v = self.agents_lock();
        if let Some(a) = v.iter_mut().find(|a| a.id == id) {
            f(a);
        }
        self.save(&v);
    }

    /// One agent turn: its own model and effort, stateless (everything it needs is in the prompt).
    fn turn(&self, id: &str, prompt: String) -> Result<String, String> {
        let (spent, budget) = {
            let r = self.round_lock();
            (r.tokens, r.token_budget)
        };
        if spent >= budget {
            return Err(format!("round token budget reached ({spent} of {budget})"));
        }
        let a = self
            .agents_lock()
            .iter()
            .find(|a| a.id == id)
            .cloned()
            .ok_or_else(|| format!("unknown agent {id}"))?;
        self.set_agent_state(id, |x| x.status = "working".into());
        let req = TurnRequest {
            prompt: format!("{}{prompt}", crate::skills::preamble(id)),
            system: system_prompt(&a),
            resume: None,
            model: Some(a.model.clone()),
            effort: Some(a.effort.clone()),
            ..Default::default()
        };
        let res = self.runner.run(&req);
        let out = match res {
            Ok(t) if !t.is_error => {
                self.round_lock().tokens += t.usage.budget_tokens();
                Ok(t)
            }
            Ok(t) => {
                self.round_lock().tokens += t.usage.budget_tokens();
                Err(t.error.unwrap_or_else(|| "claude turn failed".into()))
            }
            Err(e) => Err(e),
        };
        match &out {
            Ok(t) => self.set_agent_state(id, |x| {
                x.status = "idle".into();
                x.last_error.clear();
                x.last_message = clip(t.text.trim(), 240);
                x.last_run_at = Some(now_secs());
                x.round_tokens += t.usage.budget_tokens();
                x.total_tokens += t.usage.budget_tokens();
                x.turns += 1;
                x.context_tokens = t.usage.context_tokens();
            }),
            Err(e) => {
                let hint = if e.to_lowercase().contains("model") {
                    format!("{e} (switch this agent's model on its card)")
                } else {
                    e.clone()
                };
                self.set_agent_state(id, |x| {
                    x.status = "error".into();
                    x.last_error = clip(&hint, 400);
                    x.last_run_at = Some(now_secs());
                });
            }
        }
        out.map(|t| t.text)
    }

    /// Run one research round. Blocks until it ends; poll [`ResearchCrew::status`] for the live log.
    pub fn run_round(&self, goal: &str, tools: &dyn ResearchTools) -> Result<RoundStatus, String> {
        let goal = goal.trim();
        if goal.is_empty() {
            return Err("give the round a goal".into());
        }
        {
            let mut r = self.round_lock();
            if r.running {
                return Err("a research round is already running".into());
            }
            *r = RoundStatus {
                running: true,
                goal: clip(goal, 500),
                phase: "plan".into(),
                started_at: Some(now_secs()),
                token_budget: self.limits.round_token_budget,
                ..Default::default()
            };
        }
        for a in self.agents_lock().iter_mut() {
            a.round_tokens = 0;
        }
        let out = self.round(goal, tools);
        let mut r = self.round_lock();
        r.running = false;
        r.phase = "done".into();
        r.finished_at = Some(now_secs());
        if let Err(e) = &out {
            r.error = Some(e.clone());
        }
        drop(r);
        if let Err(e) = &out {
            self.log("app", "error", e.clone());
        }
        out.map(|_| self.status())
    }

    fn round(&self, goal: &str, tools: &dyn ResearchTools) -> Result<(), String> {
        let agents = self.agents();
        let lead = &agents[0];
        if !lead.enabled {
            return Err(format!(
                "the lead researcher ({}) is disabled: enable it to run a round",
                lead.name
            ));
        }
        let team: Vec<&ResearchAgent> = agents[1..].iter().filter(|a| a.enabled).collect();
        if team.is_empty() {
            return Err("enable at least one researcher besides the lead".into());
        }
        let catalog = compact_catalog(&tools.catalog());
        let today = chrono::Utc::now().date_naive();
        let from = today - chrono::Duration::days(5 * 365);
        let dates = format!("Data is daily bars up to {today}. Unless the goal says otherwise test {from} to {today}.");
        let lim = self.limits;

        // ---- plan ------------------------------------------------------------------------
        self.log(
            "app",
            "info",
            format!(
                "round started: {} (lead {} {}/{}; researchers {})",
                clip(goal, 160),
                lead.name,
                lead.model,
                lead.effort,
                team.iter()
                    .map(|a| a.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        let roster: Vec<String> = team
            .iter()
            .map(|a| {
                format!(
                    "{{\"agent\":\"{}\",\"name\":\"{}\",\"focus\":\"{}\"}}",
                    a.id,
                    a.name,
                    spec_focus(&a.id)
                )
            })
            .collect();
        let prompt = format!(
            "RESEARCH ROUND - PLAN. You lead this round. Goal from the user: {goal}\n{dates}\n\n\
             Researchers (assign each ONE concrete, testable hypothesis, in line with their focus):\n[{}]\n\n\
             Each researcher may request up to {} backtests and will write up their best {} results. \
             Use only strategy ids from the catalog below.\n\n== STRATEGY CATALOG ==\n{catalog}\n\n\
             Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
             {{\"plan\":\"1-3 sentences\",\"assignments\":[{{\"agent\":\"research-2\",\"hypothesis\":\"what to test and why\"}}]}}\n```",
            roster.join(","),
            lim.max_backtests_per_researcher,
            lim.max_findings_per_researcher,
        );
        let text = self
            .turn(&lead.id, prompt)
            .map_err(|e| format!("lead {}: {e}", lead.name))?;
        let v = reply_json(&text).map_err(|e| format!("lead plan: {e}"))?;
        self.log(
            &lead.id,
            "plan",
            clip(v["plan"].as_str().unwrap_or("(no plan text)"), 600),
        );
        let mut assigned: Vec<(&ResearchAgent, String)> = Vec::new();
        for a in v["assignments"].as_array().into_iter().flatten() {
            let id = a["agent"].as_str().unwrap_or_default();
            let hyp = a["hypothesis"].as_str().unwrap_or_default().trim();
            match team.iter().find(|t| t.id == id) {
                Some(t) if !hyp.is_empty() && !assigned.iter().any(|(x, _)| x.id == id) => {
                    self.log(&lead.id, "plan", format!("{}: {}", t.name, clip(hyp, 400)));
                    assigned.push((t, hyp.to_string()));
                }
                _ => self.log("app", "info", format!("ignored assignment for `{id}`")),
            }
        }
        if assigned.is_empty() {
            return Err("the lead assigned no hypotheses to enabled researchers".into());
        }

        // ---- research: researchers request backtests (parallel turns) -------------------
        self.set_phase("research");
        let asks: Vec<(usize, Result<String, String>)> = std::thread::scope(|sc| {
            let hs: Vec<_> = assigned
                .iter()
                .enumerate()
                .map(|(i, (a, hyp))| {
                    let prompt = format!(
                        "RESEARCH ROUND - TEST REQUEST. Your hypothesis from the lead: {hyp}\nGoal of the round: {goal}\n{dates}\n\n\
                         Request {}-{} backtests that test it (vary a parameter or symbol so the evidence is not one lucky run). \
                         Use strategy ids and parameter keys exactly as in the catalog; leave params empty for defaults.\n\n\
                         == STRATEGY CATALOG ==\n{catalog}\n\n\
                         Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
                         {{\"backtests\":[{{\"strategy\":\"<id>\",\"symbols\":[\"SPY\"],\"params\":{{}},\"start\":\"YYYY-MM-DD\",\"end\":\"YYYY-MM-DD\"}}]}}\n```",
                        2.min(lim.max_backtests_per_researcher),
                        lim.max_backtests_per_researcher,
                    );
                    (i, sc.spawn(move || self.turn(&a.id, prompt)))
                })
                .collect();
            hs.into_iter()
                .map(|(i, h)| {
                    (
                        i,
                        h.join()
                            .unwrap_or_else(|_| Err("agent thread panicked".into())),
                    )
                })
                .collect()
        });

        // Run the requested backtests here, in order, and keep the full results.
        struct Ran {
            req: Value,
            result: Value,
        }
        let mut ran: Vec<Vec<Ran>> = assigned.iter().map(|_| Vec::new()).collect();
        for (i, res) in asks {
            let a = assigned[i].0;
            let reqs = match res.and_then(|t| reply_json(&t)) {
                Ok(v) => v["backtests"].as_array().cloned().unwrap_or_default(),
                Err(e) => {
                    self.log(&a.id, "error", format!("{}: {}", a.name, e));
                    continue;
                }
            };
            for req in reqs.into_iter().take(lim.max_backtests_per_researcher) {
                if req["strategy"].as_str().is_none_or(|s| s.trim().is_empty()) {
                    self.log(
                        "app",
                        "info",
                        format!("{}: dropped a backtest request without a strategy", a.name),
                    );
                    continue;
                }
                let result = tools.backtest(&req);
                self.log(&a.id, "backtest", backtest_line(a, &req, &result));
                ran[i].push(Ran { req, result });
            }
        }

        // ---- write: researchers turn results into findings (parallel turns) --------------
        self.set_phase("write");
        let jobs: Vec<usize> = (0..assigned.len())
            .filter(|&i| ran[i].iter().any(|r| r.result.get("error").is_none()))
            .collect();
        let writes: Vec<(usize, Result<String, String>)> = std::thread::scope(|sc| {
            let hs: Vec<_> = jobs
                .iter()
                .map(|&i| {
                    let (a, hyp) = &assigned[i];
                    let digest: Vec<String> = ran[i]
                        .iter()
                        .enumerate()
                        .map(|(k, r)| format!("[{k}] {}", digest_line(&r.req, &r.result)))
                        .collect();
                    let prompt = format!(
                        "RESEARCH ROUND - WRITE-UP. Your hypothesis: {hyp}\nGoal of the round: {goal}\n\n\
                         Backtest results (numbers are exact; buy-and-hold in brackets; IS/OOS is a 70/30 sub-period split with the same parameters):\n{}\n\n\
                         Write up at most {} findings, each tied to one backtest by its index. Be honest: say when the strategy trails buy-and-hold, \
                         when trades are few, or when out-of-sample disagrees. Never invent numbers.\n\
                         Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
                         {{\"findings\":[{{\"backtest\":0,\"title\":\"short title\",\"writeup\":\"120-220 words\",\"caveats\":[\"...\"]}}]}}\n```",
                        digest.join("\n"),
                        lim.max_findings_per_researcher,
                    );
                    (i, sc.spawn(move || self.turn(&a.id, prompt)))
                })
                .collect();
            hs.into_iter()
                .map(|(i, h)| {
                    (
                        i,
                        h.join()
                            .unwrap_or_else(|_| Err("agent thread panicked".into())),
                    )
                })
                .collect()
        });

        struct Finding {
            key: String,
            agent: usize,
            bt: usize,
            title: String,
            writeup: String,
            caveats: Vec<String>,
        }
        let mut findings: Vec<Finding> = Vec::new();
        for (i, res) in writes {
            let a = assigned[i].0;
            let v = match res.and_then(|t| reply_json(&t)) {
                Ok(v) => v,
                Err(e) => {
                    self.log(&a.id, "error", format!("{}: {}", a.name, e));
                    continue;
                }
            };
            let mut n = 0;
            for f in v["findings"].as_array().into_iter().flatten() {
                let bt = f["backtest"].as_u64().unwrap_or(u64::MAX) as usize;
                let writeup = f["writeup"].as_str().unwrap_or_default().trim().to_string();
                let ok = ran[i]
                    .get(bt)
                    .is_some_and(|r| r.result.get("error").is_none());
                if !ok || writeup.is_empty() || n >= lim.max_findings_per_researcher {
                    continue;
                }
                let title = f["title"].as_str().unwrap_or_default().trim();
                let title = if title.is_empty() {
                    ran[i][bt].result["name"].as_str().unwrap_or("Finding")
                } else {
                    title
                };
                findings.push(Finding {
                    key: format!("{}/{n}", a.id),
                    agent: i,
                    bt,
                    title: clip(title, 120),
                    writeup: clip(&writeup, 3000),
                    caveats: f["caveats"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|c| c.as_str().map(|c| clip(c.trim(), 300)))
                        .filter(|c| !c.is_empty())
                        .take(5)
                        .collect(),
                });
                self.log(
                    &a.id,
                    "finding",
                    format!(
                        "{}: {}",
                        findings.last().map_or("", |f| f.key.as_str()),
                        clip(title, 160)
                    ),
                );
                n += 1;
            }
        }
        if findings.is_empty() {
            return Err("researchers produced no usable findings".into());
        }

        // ---- review: the lead decides what gets published --------------------------------
        self.set_phase("review");
        let digest: Vec<String> = findings
            .iter()
            .map(|f| {
                let r = &ran[f.agent][f.bt];
                format!(
                    "{} \"{}\" by {}: {}\n   write-up: {}",
                    f.key,
                    f.title,
                    assigned[f.agent].0.name,
                    digest_line(&r.req, &r.result),
                    clip(&f.writeup, 500)
                )
            })
            .collect();
        let prompt = format!(
            "RESEARCH ROUND - REVIEW. Goal: {goal}\nBelow are the researchers' findings. Publish at most {} that are honest, well supported by the numbers, \
             and useful to the user; drop weak or misleading ones. Add a short review note for each (what to trust, what not to).\n\n{}\n\n\
             Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
             {{\"summary\":\"2-3 sentences on the round\",\"publish\":[{{\"finding\":\"research-2/0\",\"note\":\"review note\"}}]}}\n```",
            lim.max_docs,
            digest.join("\n"),
        );
        let reviewed = self
            .turn(&lead.id, prompt)
            .map_err(|e| format!("lead review: {e}"))
            .and_then(|t| reply_json(&t));
        // (finding index, review note)
        let mut chosen: Vec<(usize, String)> = Vec::new();
        match reviewed {
            Ok(v) => {
                self.log(
                    &lead.id,
                    "plan",
                    format!("review: {}", clip(v["summary"].as_str().unwrap_or(""), 600)),
                );
                for p in v["publish"].as_array().into_iter().flatten() {
                    let key = p["finding"].as_str().unwrap_or_default();
                    if let Some(i) = findings.iter().position(|f| f.key == key) {
                        if !chosen.iter().any(|(j, _)| *j == i) {
                            chosen.push((
                                i,
                                p["note"].as_str().unwrap_or_default().trim().to_string(),
                            ));
                        }
                    }
                }
                if chosen.is_empty() {
                    self.log(&lead.id, "info", "the lead published nothing this round");
                }
            }
            Err(e) => {
                self.log(
                    "app",
                    "error",
                    format!("{e}; publishing unreviewed findings"),
                );
                chosen = (0..findings.len())
                    .map(|i| (i, "Not reviewed: the lead's review turn failed, so this sheet was published as the researcher wrote it.".to_string()))
                    .collect();
            }
        }

        // ---- publish ----------------------------------------------------------------------
        for (i, note) in chosen.into_iter().take(lim.max_docs) {
            let f = &findings[i];
            let (a, _) = &assigned[f.agent];
            let r = &ran[f.agent][f.bt];
            let mut doc = build_doc(&r.result, &lim);
            doc.id = self.unique_id(&a.id, &doc.strategy);
            doc.title = f.title.clone();
            doc.author = a.id.clone();
            doc.author_name = a.name.clone();
            doc.author_model = format!("{}/{}", a.model, a.effort);
            doc.goal = clip(goal, 300);
            doc.writeup = f.writeup.clone();
            doc.caveats = f.caveats.clone();
            doc.review = (!note.is_empty()).then(|| clip(&note, 1200));
            match self.library.save(&doc) {
                Ok(()) => {
                    self.log(
                        &lead.id,
                        "doc",
                        format!("published \"{}\" ({})", doc.title, doc.id),
                    );
                    self.round_lock().docs.push(doc.id.clone());
                }
                Err(e) => self.log(
                    "app",
                    "error",
                    format!("could not save \"{}\": {e}", doc.title),
                ),
            }
        }
        if self.round_lock().docs.is_empty() {
            return Err("no document was published".into());
        }
        Ok(())
    }

    fn unique_id(&self, agent: &str, strategy: &str) -> String {
        let slug: String = strategy
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        let base = format!("{}-{agent}-{slug}", now_secs());
        let mut id = base.clone();
        let mut n = 2;
        while self.library.get(&id).is_ok() {
            id = format!("{base}-{n}");
            n += 1;
        }
        debug_assert!(valid_id(&id));
        id
    }
}

fn spec_focus(id: &str) -> &'static str {
    SPECS.iter().find(|s| s.id == id).map_or("", |s| s.focus)
}

/// Single-line, shell-safe (no quotes, parentheses or cmd metacharacters).
fn system_prompt(a: &ResearchAgent) -> String {
    format!(
        "You are {name}, the {role} on the Beefmaster paper-trading research crew. Focus: {focus}. \
         Research is backtest-only on daily bars of liquid US tickers. You have no tools, you never trade, \
         and you never see credentials. Be skeptical and honest: quote numbers exactly as given and flag \
         overfitting, small samples and regime dependence. Keep prose short. Always end with the single json \
         block the user message specifies.",
        name = a.name,
        role = a.role,
        focus = spec_focus(&a.id),
    )
}

fn reply_json(text: &str) -> Result<Value, String> {
    let v = extract_json(text).ok_or("no parseable ```json block in the reply")?;
    if v.is_object() {
        Ok(v)
    } else {
        Err("json block is not an object".into())
    }
}

/// One line per catalog strategy: id, kind, name, parameter keys with default and range, symbols.
fn compact_catalog(c: &Value) -> String {
    let mut out = String::new();
    for s in c.as_array().into_iter().flatten() {
        let params: Vec<String> = s["params"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| {
                format!(
                    "{}={}[{}..{}]",
                    p["key"].as_str().unwrap_or("?"),
                    p["default"],
                    p["min"],
                    p["max"]
                )
            })
            .collect();
        let syms: Vec<&str> = s["required_symbols"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        out.push_str(&format!(
            "{} | {} | {} | symbols {}..{} default {} | {}\n",
            s["id"].as_str().unwrap_or("?"),
            s["category"].as_str().unwrap_or("?"),
            s["name"].as_str().unwrap_or("?"),
            s["min_symbols"],
            s["max_symbols"],
            syms.join(","),
            if params.is_empty() {
                "no params".into()
            } else {
                params.join(" ")
            },
        ));
    }
    out
}

fn pct(v: &Value) -> String {
    v.as_f64()
        .map_or("n/a".into(), |x| format!("{:.1}%", x * 100.0))
}
fn num(v: &Value) -> String {
    v.as_f64().map_or("n/a".into(), |x| format!("{x:.2}"))
}

fn req_label(req: &Value) -> String {
    let syms = req["symbols"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    format!(
        "{} [{}] {} to {} params {}",
        req["strategy"].as_str().unwrap_or("?"),
        syms,
        req["start"].as_str().unwrap_or("?"),
        req["end"].as_str().unwrap_or("?"),
        if req["params"].as_object().is_none_or(|m| m.is_empty()) {
            "default".into()
        } else {
            req["params"].to_string()
        },
    )
}

fn backtest_line(a: &ResearchAgent, req: &Value, result: &Value) -> String {
    match result["error"].as_str() {
        Some(e) => format!("{}: {} failed: {}", a.name, req_label(req), clip(e, 200)),
        None => format!("{}: {}", a.name, digest_line(req, result)),
    }
}

/// What the agents read about a result: short, numeric, buy-and-hold in brackets.
fn digest_line(req: &Value, result: &Value) -> String {
    if let Some(e) = result["error"].as_str() {
        return format!("{} FAILED: {}", req_label(req), clip(e, 200));
    }
    let (m, b) = (&result["metrics"], &result["benchmark_metrics"]);
    let mut s = format!(
        "{}: CAGR {} (B&H {}), Sharpe {} ({}), maxDD {} ({}), Calmar {}, {} trades, win {}",
        req_label(req),
        pct(&m["cagr"]),
        pct(&b["cagr"]),
        num(&m["sharpe"]),
        num(&b["sharpe"]),
        pct(&m["max_drawdown"]),
        pct(&b["max_drawdown"]),
        num(&m["calmar"]),
        m["trades"],
        pct(&m["win_rate"]),
    );
    if result["is_metrics"].is_object() && result["oos_metrics"].is_object() {
        s.push_str(&format!(
            "; IS Sharpe {} CAGR {} | OOS Sharpe {} CAGR {} (split {})",
            num(&result["is_metrics"]["sharpe"]),
            pct(&result["is_metrics"]["cagr"]),
            num(&result["oos_metrics"]["sharpe"]),
            pct(&result["oos_metrics"]["cagr"]),
            result["split_date"].as_str().unwrap_or("?"),
        ));
    }
    s
}

fn metrics_of(v: &Value) -> DocMetrics {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

/// Sheet numbers come from the backtest result, never from the agent's prose.
fn build_doc(r: &Value, lim: &Limits) -> ResearchDoc {
    let t: Vec<i64> = serde_json::from_value(r["t"].clone()).unwrap_or_default();
    let eq: Vec<f64> = serde_json::from_value(r["equity"].clone()).unwrap_or_default();
    let bm: Vec<f64> = serde_json::from_value(r["benchmark"].clone()).unwrap_or_default();
    let n = t.len().min(eq.len());
    let step = n.div_ceil(lim.max_curve_points.max(2)).max(1);
    let mut idx: Vec<usize> = (0..n).step_by(step).collect();
    if n > 0 && idx.last() != Some(&(n - 1)) {
        idx.push(n - 1);
    }
    ResearchDoc {
        created_at: now_secs(),
        strategy: r["strategy"].as_str().unwrap_or_default().into(),
        strategy_name: r["name"].as_str().unwrap_or_default().into(),
        params: serde_json::from_value(r["params"].clone()).unwrap_or_default(),
        symbols: serde_json::from_value(r["symbols"].clone()).unwrap_or_default(),
        benchmark_symbol: r["benchmark_symbol"].as_str().unwrap_or("SPY").into(),
        start: r["start"].as_str().unwrap_or_default().into(),
        end: r["end"].as_str().unwrap_or_default().into(),
        metrics: metrics_of(&r["metrics"]),
        benchmark_metrics: metrics_of(&r["benchmark_metrics"]),
        is_metrics: r["is_metrics"]
            .is_object()
            .then(|| metrics_of(&r["is_metrics"])),
        oos_metrics: r["oos_metrics"]
            .is_object()
            .then(|| metrics_of(&r["oos_metrics"])),
        split_date: r["split_date"].as_str().map(String::from),
        t: idx.iter().map(|&i| t[i]).collect(),
        equity: idx.iter().map(|&i| eq[i]).collect(),
        benchmark: if bm.len() >= n {
            idx.iter().map(|&i| bm[i]).collect()
        } else {
            Vec::new()
        },
        synthetic_options: r["synthetic"].as_bool().unwrap_or(false),
        ..Default::default()
    }
}
