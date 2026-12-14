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
    /// `blend_search` requests (each runs every candidate strategy) per round, whole crew.
    pub max_blend_searches_per_round: usize,
    /// `blend_walk_forward` requests (a search per window) per round, whole crew.
    pub max_blend_walk_forwards_per_round: usize,
    /// `sweep` requests (a small catalog sweep) per round, whole crew.
    pub max_sweeps_per_round: usize,
    /// `stress` requests (a crash test of one blend) per round, whole crew.
    pub max_stress_per_round: usize,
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
            max_blend_searches_per_round: 2,
            max_blend_walk_forwards_per_round: 1,
            max_sweeps_per_round: 1,
            max_stress_per_round: 2,
        }
    }
}

/// What the crew needs from the app: run a backtest (full result with curves) and list the catalog.
pub trait ResearchTools: Sync {
    /// Request `{strategy, symbols, params, start, end}` (dates `YYYY-MM-DD`), or
    /// `{strategy:"blend", blend:{RegimeSpec}, start, end}`, or
    /// `{strategy:"blend_search", search:{partial SearchSpec}, start, end}`, or
    /// `{strategy:"blend_walk_forward", search:{partial SearchSpec}, wf:{WfSpec}, start, end}`, or
    /// `{strategy:"stress", blend:{RegimeSpec} | blend_id, seeds?}` (a crash test on synthetic
    /// scenarios: `{strategy:"stress", name, blend, seeds, blowups, worst_dd, worst_scenario,
    /// scenarios:[{id,title,median_return,median_dd,worst_dd,blowups,seeds}]}`), or
    /// `{strategy:"sweep", strategies:[ids], max_configs?, from?, allow_puts}` (a catalog sweep:
    /// `{strategy:"sweep", rows:[{strategy,symbols,sharpe,cagr,max_dd,bh_cagr,puts,cfg}],
    /// skipped:[{strategy,symbols,reason}]}`, its numbers out of sample). Returns
    /// `{"error": ...}` or `{strategy,name,symbols,benchmark_symbol,start,end,params,
    /// synthetic,metrics,benchmark_metrics,is_metrics?,oos_metrics?,split_date?,t,equity,benchmark}`
    /// (blends add `blend` (the RegimeSpec) and `notes`; a search adds `search`).
    fn backtest(&self, req: &Value) -> Value;
    fn catalog(&self) -> Value;
    /// Whether the request would trade puts (a put strategy, or a blend holding one). The crew
    /// drops such requests unless the round's goal asks for puts.
    fn trades_puts(&self, _req: &Value) -> bool {
        false
    }
}

/// Request kinds besides catalog ids.
pub const BLEND: &str = "blend";
pub const BLEND_SEARCH: &str = "blend_search";
pub const BLEND_WALK_FORWARD: &str = "blend_walk_forward";
/// A crash test of one blend on synthetic scenarios (context for the round, not a finding).
pub const STRESS: &str = "stress";
/// A small catalog sweep (context for the round, not a finding).
pub const SWEEP: &str = "sweep";
/// Most strategies, and grid points per strategy, one research sweep may run.
pub const MAX_SWEEP_STRATEGIES: usize = 6;
pub const MAX_SWEEP_CONFIGS: u64 = 6;
/// Most seeds per scenario a research crash test runs (default 3).
pub const MAX_STRESS_SEEDS: u64 = 5;

/// Crash tests and sweeps feed the round's context; they have no curve to publish.
fn is_tool_request(req: &Value) -> bool {
    matches!(
        req["strategy"].as_str().map(str::trim),
        Some(STRESS | SWEEP)
    )
}

/// True when the goal asks for puts in so many words (the user's standing preference is to
/// avoid them: "it can technically do puts but try not to"). "No puts" or "avoid puts" is not
/// asking.
pub fn goal_allows_puts(goal: &str) -> bool {
    let g = goal.to_lowercase();
    let w: Vec<&str> = g
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let negated = |i: usize| {
        (i.saturating_sub(3)..i).any(|j| {
            matches!(
                w[j],
                "no" | "not" | "avoid" | "without" | "never" | "excluding" | "except" | "nor"
            )
        })
    };
    (0..w.len()).any(|i| {
        let hit = matches!(
            w[i],
            "puts" | "putwrite" | "wheel" | "condor" | "condors" | "straddle" | "straddles"
        ) || (w[i] == "put"
            && (w.get(i + 1).is_some_and(|n| {
                matches!(
                    *n,
                    "spread" | "spreads" | "write" | "writing" | "selling" | "option" | "options"
                )
            }) || (i > 0
                && matches!(
                    w[i - 1],
                    "secured" | "protective" | "long" | "short" | "sell" | "selling" | "buy"
                ))));
        hit && !negated(i)
    })
}

/// Goals the scheduler's auto research rotates through: aggressive, no puts, judged out of
/// sample. Each round also sees the Library's best out-of-sample results so far.
pub const AUTO_GOALS: [&str; 6] = [
    "Aggressive leveraged-ETF trend: find the highest out-of-sample Sharpe and CAGR from trend and momentum systems on TQQQ, SOXL, UPRO and other 2x/3x ETFs (levered_trend, trend_ensemble, kama_trend, daily_momentum). No puts.",
    "Aggressive momentum baskets: cross-sectional and 52-week-high momentum on high-beta tech and growth names; vary lookbacks and basket size and keep what holds up out of sample. No puts.",
    "Breakouts and gaps: breakout_runner, donchian and other breakout or gap systems on volatile names; maximise out-of-sample Sharpe and CAGR after costs. No puts.",
    "Covered-call overwriting on high-IV tech (NVDA, TSLA, QQQ, SOXX): which deltas and expiries add return or Sharpe over holding the stock, out of sample? No puts.",
    "Long-call trend: leaps_trend_call, momentum_calls and call debit spreads timed by trend filters; find the most aggressive call structures that survive out of sample. No puts.",
    "Regime-switching blends: combine the best out-of-sample results so far into allocating blends (strategy blend, or blend_search over them) that are risk on above a trend filter and below a VIX ceiling; beat every single sleeve out of sample. No puts.",
];

/// The auto-research goal for round number `n` (rotates).
pub fn auto_goal(n: usize) -> &'static str {
    AUTO_GOALS[n % AUTO_GOALS.len()]
}

/// Out-of-sample score used to rank findings: Sharpe plus one point per 20% CAGR (the blend
/// search's `aggressive` score), from a metrics object.
pub fn oos_score(m: &Value) -> Option<f64> {
    let (s, c) = (m["sharpe"].as_f64()?, m["cagr"].as_f64()?);
    let v = s + c / 0.20;
    v.is_finite().then_some(v)
}

/// In-sample looked good but out-of-sample fell apart (negative, or under half the IS Sharpe).
pub fn oos_collapse(result: &Value) -> bool {
    let (Some(is), Some(oos)) = (
        result["is_metrics"]["sharpe"].as_f64(),
        result["oos_metrics"]["sharpe"].as_f64(),
    ) else {
        return false;
    };
    is >= 0.5 && (oos < 0.0 || oos < is * 0.5)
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
    /// Context limit in tokens; 0 = `RESEARCH_CONTEXT`. Round turns always start fresh, so it
    /// bounds the agent's chat session and scales its context meter.
    pub context_cap: u64,
    /// 0 = works alone (its own paper each round); 1-9 = a team that writes one paper together.
    pub team: u32,
    /// Role on its team (an id from `TEAM_ROLES`); empty = generalist. Ignored when alone.
    pub team_role: String,
}

/// Highest team number.
pub const MAX_TEAM: u32 = 9;

/// Roles a team member can take: (id, label, what the role does in a round).
pub const TEAM_ROLES: [(&str, &str, &str); 8] = [
    (
        "",
        "Generalist",
        "contribute wherever the hypothesis needs it",
    ),
    (
        "lead-author",
        "Lead author",
        "own the paper: pick the strongest evidence from the whole team and write the findings",
    ),
    (
        "technical",
        "Technical analyst",
        "test price-based signals: indicators, breakouts, moving averages, chart setups",
    ),
    (
        "quant",
        "Quant / backtester",
        "design the tests: parameter variations, symbols and periods that make the evidence robust",
    ),
    (
        "risk",
        "Risk analyst",
        "measure the downside: drawdowns, losing streaks, costs, and how sizing changes the result",
    ),
    (
        "macro",
        "Macro / regime analyst",
        "test how the idea behaves across regimes: volatility, rates, bull and bear markets",
    ),
    (
        "skeptic",
        "Devil's advocate",
        "try to break the idea: overfitting, lucky periods, a benchmark it fails to beat",
    ),
    (
        "writer",
        "Writer / editor",
        "turn the team's evidence into a clear, honest paper with caveats",
    ),
];

fn role_label(id: &str) -> &'static str {
    TEAM_ROLES
        .iter()
        .find(|r| r.0 == id)
        .map_or("Generalist", |r| r.1)
}

fn role_job(id: &str) -> &'static str {
    TEAM_ROLES
        .iter()
        .find(|r| r.0 == id)
        .map_or(TEAM_ROLES[0].2, |r| r.2)
}

/// Who works on one paper this round: a researcher alone, or a team.
struct Unit<'a> {
    members: Vec<&'a ResearchAgent>,
    team: u32,
}

impl<'a> Unit<'a> {
    /// Id the lead assigns to and findings are keyed by.
    fn key(&self) -> String {
        if self.team == 0 {
            self.members[0].id.clone()
        } else {
            format!("team-{}", self.team)
        }
    }

    fn label(&self) -> String {
        if self.team == 0 {
            self.members[0].name.clone()
        } else {
            let names: Vec<&str> = self.members.iter().map(|m| m.name.as_str()).collect();
            format!("Team {} ({})", self.team, names.join(", "))
        }
    }

    /// The member who writes the paper: the lead author, else the writer, else the first.
    fn writer(&self) -> &'a ResearchAgent {
        ["lead-author", "writer"]
            .iter()
            .find_map(|r| self.members.iter().find(|m| m.team_role == *r))
            .copied()
            .unwrap_or(self.members[0])
    }
}

/// Default context limit of a research agent (the models' window).
pub const RESEARCH_CONTEXT: u64 = 200_000;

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
        focus: "covered calls on high-IV names, long calls and LEAPS, call debit spreads and poor man's covered calls; strike delta, expiry, assignment and tail risk (puts only when the user asks)",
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
    /// When the current phase began (the estimate bar counts down from here).
    #[ts(type = "number | null")]
    pub phase_started_at: Option<i64>,
    /// Turns and backtests finished, and the expected total (refined as the round learns more).
    pub steps_done: u32,
    pub steps_total: u32,
    /// Expected seconds per phase, learned from past rounds (defaults before the first).
    pub phase_secs: Vec<PhaseSecs>,
}

/// How long a phase is expected to take (`secs`) and, once over, how long it took (`took`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PhaseSecs {
    pub phase: String,
    pub secs: u64,
    #[ts(type = "number | null")]
    pub took: Option<u64>,
}

/// Phases in order, with the expected seconds before any round has been timed.
const PHASES: [(&str, f64); 5] = [
    ("plan", 45.0),
    ("research", 75.0),
    ("backtest", 20.0),
    ("write", 75.0),
    ("review", 45.0),
];

/// Seconds per phase from past rounds (exponential average), in `<dir>/round_timing.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Timing {
    secs: std::collections::BTreeMap<String, f64>,
}

/// Fields the UI may change on an agent; anything `None` stays as is.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct AgentPatch {
    pub enabled: Option<bool>,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// 0 = default.
    pub context_cap: Option<u64>,
    /// 0 = alone, 1-9 = team number.
    pub team: Option<u32>,
    /// An id from `TEAM_ROLES`.
    pub team_role: Option<String>,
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
                a.context_cap = crate::crew::valid_context_cap(s.context_cap).unwrap_or(0);
                a.team = if a.lead { 0 } else { s.team.min(MAX_TEAM) };
                if TEAM_ROLES.iter().any(|r| r.0 == s.team_role) {
                    a.team_role = s.team_role.clone();
                }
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
        if let Some(t) = p.context_cap {
            crate::crew::valid_context_cap(t)?;
        }
        if p.team.is_some_and(|t| t > MAX_TEAM) {
            return Err(format!("team must be 0 (alone) to {MAX_TEAM}"));
        }
        if let Some(r) = &p.team_role {
            if !TEAM_ROLES.iter().any(|x| x.0 == r) {
                return Err(format!("unknown team role `{r}`"));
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
            if let Some(t) = p.context_cap {
                a.context_cap = t;
            }
            if let Some(t) = p.team {
                if a.lead && t > 0 {
                    return Err("the lead reviews every paper and cannot join a team".into());
                }
                a.team = t;
            }
            if let Some(r) = p.team_role {
                a.team_role = r;
            }
            self.save(&v);
        }
        Ok(self.agents())
    }

    /// The agent's context limit (its own or the default).
    pub fn context_cap(&self, id: &str) -> u64 {
        self.agents_lock()
            .iter()
            .find(|a| a.id == id)
            .map(|a| a.context_cap)
            .filter(|c| *c > 0)
            .unwrap_or(RESEARCH_CONTEXT)
    }

    /// Zero the agent's context meter. Round turns are stateless, so nothing else carries over;
    /// its skill file and lifetime counters stay.
    pub fn reset_context(&self, id: &str) -> Result<Vec<ResearchAgent>, String> {
        {
            let mut v = self.agents_lock();
            let a = v
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or_else(|| format!("unknown research agent `{id}`"))?;
            a.context_tokens = 0;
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

    /// Enter a phase: the one ending records how long it took.
    fn set_phase(&self, p: &str) {
        let now = now_secs();
        let mut r = self.round_lock();
        let (prev, since) = (r.phase.clone(), r.phase_started_at.unwrap_or(now));
        if let Some(ps) = r.phase_secs.iter_mut().find(|x| x.phase == prev) {
            ps.took = Some((now - since).max(0) as u64);
        }
        r.phase = p.into();
        r.phase_started_at = Some(now);
    }

    /// One step finished (a turn or a backtest).
    fn step(&self) {
        let mut r = self.round_lock();
        r.steps_done += 1;
        r.steps_total = r.steps_total.max(r.steps_done);
    }

    /// Re-estimate the steps left (the round learns how many backtests and write-ups there are).
    fn steps_left(&self, left: u32) {
        let mut r = self.round_lock();
        r.steps_total = r.steps_done + left;
    }

    fn timing(&self) -> Timing {
        std::fs::read_to_string(self.dir.join("round_timing.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Fold this round's phase times into the averages (newer rounds weigh 40%).
    fn learn_timing(&self, took: &[(String, u64)]) {
        if took.is_empty() {
            return;
        }
        let mut t = self.timing();
        for (ph, secs) in took {
            let d = PHASES
                .iter()
                .find(|(p, _)| p == ph)
                .map_or(60.0, |(_, d)| *d);
            let old = t.secs.get(ph).copied().unwrap_or(d);
            t.secs.insert(ph.clone(), old * 0.6 + *secs as f64 * 0.4);
        }
        if let Ok(j) = serde_json::to_string_pretty(&t) {
            let _ = std::fs::write(self.dir.join("round_timing.json"), j);
        }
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
        self.step();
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
            let timing = self.timing();
            let team = self
                .agents_lock()
                .iter()
                .skip(1)
                .filter(|a| a.enabled)
                .count() as u32;
            let bt = self.limits.max_backtests_per_researcher as u32;
            *r = RoundStatus {
                running: true,
                goal: clip(goal, 500),
                phase: "plan".into(),
                started_at: Some(now_secs()),
                phase_started_at: Some(now_secs()),
                token_budget: self.limits.round_token_budget,
                // plan + one ask per researcher + their backtests + one write-up each + review
                steps_total: 1 + team + team * bt + team + 1,
                phase_secs: PHASES
                    .iter()
                    .map(|(ph, d)| PhaseSecs {
                        phase: ph.to_string(),
                        secs: timing.secs.get(*ph).copied().unwrap_or(*d).round() as u64,
                        took: None,
                    })
                    .collect(),
                ..Default::default()
            };
        }
        for a in self.agents_lock().iter_mut() {
            a.round_tokens = 0;
        }
        let out = self.round(goal, tools);
        self.set_phase("done");
        let mut r = self.round_lock();
        r.running = false;
        r.finished_at = Some(now_secs());
        if let Err(e) = &out {
            r.error = Some(e.clone());
        } else {
            r.steps_done = r.steps_total;
        }
        let took: Vec<(String, u64)> = r
            .phase_secs
            .iter()
            .filter_map(|p| p.took.map(|t| (p.phase.clone(), t)))
            .collect();
        drop(r);
        self.learn_timing(&took);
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
        let allow_puts = goal_allows_puts(goal);
        let rules = format!("{OBJECTIVE}\n{}", put_rule(allow_puts));
        let memory = format!(
            "== BEST OUT-OF-SAMPLE RESULTS SO FAR (carry them forward: beat them, vary them, or combine them in a blend) ==\n{}\n\n\
             == RECENT SWEEPS AND CRASH TESTS ==\n{}",
            self.best_so_far(8),
            self.recent_tools(allow_puts)
        );
        let schema = blend_schema(&self.limits);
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
        // Units: each researcher alone is one paper; each team (same number) is one paper.
        let mut units: Vec<Unit> = Vec::new();
        for a in &team {
            match units.iter_mut().find(|u| a.team > 0 && u.team == a.team) {
                Some(u) => u.members.push(a),
                None => units.push(Unit {
                    members: vec![a],
                    team: a.team,
                }),
            }
        }
        let roster: Vec<String> = units
            .iter()
            .map(|u| {
                if u.team == 0 {
                    let a = u.members[0];
                    format!(
                        "{{\"unit\":\"{}\",\"name\":\"{}\",\"focus\":\"{}\"}}",
                        a.id,
                        a.name,
                        spec_focus(&a.id)
                    )
                } else {
                    let m: Vec<String> = u
                        .members
                        .iter()
                        .map(|a| {
                            format!(
                                "{{\"name\":\"{}\",\"role\":\"{}\",\"focus\":\"{}\"}}",
                                a.name,
                                role_label(&a.team_role),
                                spec_focus(&a.id)
                            )
                        })
                        .collect();
                    format!("{{\"unit\":\"{}\",\"team\":[{}]}}", u.key(), m.join(","))
                }
            })
            .collect();
        let prompt = format!(
            "RESEARCH ROUND - PLAN. You lead this round. Goal from the user: {goal}\n{dates}\n{rules}\n\n{memory}\n\n\
             Units (a researcher alone, or a team that writes one paper together). Assign EVERY unit ONE concrete, testable hypothesis \
             in line with its focus; give units different angles so the papers do not overlap:\n[{}]\n\n\
             Each member may request up to {} backtests; each unit writes up its best {} results. \
             Use only strategy ids from the catalog below, or allocating blends of them.\n{schema}\n\n== STRATEGY CATALOG ==\n{catalog}\n\n\
             Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
             {{\"plan\":\"1-3 sentences\",\"assignments\":[{{\"unit\":\"research-2\",\"hypothesis\":\"what to test and why\"}}]}}\n```",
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
        // One hypothesis per unit. The lead may name a unit, or any member of it.
        let mut hyps: Vec<Option<String>> = units.iter().map(|_| None).collect();
        for a in v["assignments"].as_array().into_iter().flatten() {
            let id = a["unit"]
                .as_str()
                .or_else(|| a["agent"].as_str())
                .unwrap_or_default();
            let hyp = a["hypothesis"].as_str().unwrap_or_default().trim();
            let u = units
                .iter()
                .position(|u| u.key() == id || u.members.iter().any(|m| m.id == id));
            match u {
                Some(i) if !hyp.is_empty() && hyps[i].is_none() => {
                    self.log(
                        &lead.id,
                        "plan",
                        format!("{}: {}", units[i].label(), clip(hyp, 400)),
                    );
                    hyps[i] = Some(hyp.to_string());
                }
                _ => self.log("app", "info", format!("ignored assignment for `{id}`")),
            }
        }
        // Every enabled researcher works the round: a unit the lead skipped takes the goal
        // itself, through its own focus.
        let mut assigned: Vec<(&ResearchAgent, String)> = Vec::new();
        for (u, h) in units.iter().zip(hyps) {
            let hyp = h.unwrap_or_else(|| {
                let hyp = format!(
                    "{} (approach it through your focus: {})",
                    clip(goal, 300),
                    spec_focus(&u.writer().id)
                );
                self.log(
                    &lead.id,
                    "plan",
                    format!("{}: {} (the goal itself)", u.label(), clip(&hyp, 400)),
                );
                hyp
            });
            // The writer represents the unit from here on.
            assigned.push((u.writer(), hyp));
        }
        let members = team.len() as u32;
        let n = units.len() as u32;
        self.steps_left(members + members * lim.max_backtests_per_researcher as u32 + n + 1);

        // ---- research: researchers request backtests (parallel turns) -------------------
        self.set_phase("research");
        let asks: Vec<(usize, &ResearchAgent, Result<String, String>)> = std::thread::scope(|sc| {
            let jobs: Vec<(usize, &ResearchAgent)> = units
                .iter()
                .enumerate()
                .flat_map(|(i, u)| u.members.iter().map(move |m| (i, *m)))
                .collect();
            let hs: Vec<_> = jobs
                .into_iter()
                .map(|(i, a)| {
                    let hyp = &assigned[i].1;
                    let crew_note = team_note(&units[i], a);
                    let prompt = format!(
                        "RESEARCH ROUND - TEST REQUEST. Your hypothesis from the lead: {hyp}\nGoal of the round: {goal}\n{dates}\n{crew_note}\n{rules}\n\
                         Request {}-{} backtests that test it (vary a parameter or symbol so the evidence is not one lucky run). \
                         Use strategy ids and parameter keys exactly as in the catalog; leave params empty for defaults. \
                         Every result comes back with in-sample (first 70%) and out-of-sample (last 30%) numbers.\n{schema}\n\n\
                         {memory}\n\n\
                         == STRATEGY CATALOG ==\n{catalog}\n\n\
                         Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
                         {{\"backtests\":[{{\"strategy\":\"<id>\",\"symbols\":[\"SPY\"],\"params\":{{}},\"start\":\"YYYY-MM-DD\",\"end\":\"YYYY-MM-DD\"}}]}}\n```",
                        2.min(lim.max_backtests_per_researcher),
                        lim.max_backtests_per_researcher,
                    );
                    (i, a, sc.spawn(move || self.turn(&a.id, prompt)))
                })
                .collect();
            hs.into_iter()
                .map(|(i, a, h)| {
                    (
                        i,
                        a,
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
            by: String,
            /// For a crash test asked for by `backtest` index: the run (same unit) it tested.
            stress_of: Option<usize>,
        }
        // Each member's reasoning (the prose before its json), for its team's writer.
        let mut notes: Vec<Vec<String>> = units.iter().map(|_| Vec::new()).collect();
        let mut ran: Vec<Vec<Ran>> = assigned.iter().map(|_| Vec::new()).collect();
        self.set_phase("backtest");
        let planned: u32 = asks
            .iter()
            .map(|(_, _, r)| {
                r.as_ref()
                    .ok()
                    .and_then(|t| reply_json(t).ok())
                    .and_then(|v| v["backtests"].as_array().map(|a| a.len()))
                    .unwrap_or(0)
                    .min(lim.max_backtests_per_researcher) as u32
            })
            .sum();
        self.steps_left(planned + assigned.len() as u32 + 1);
        // Capped requests admitted this round, whole crew.
        let mut counts = Counts::default();
        for (i, a, res) in asks {
            if let Ok(t) = &res {
                let prose = t.split("```").next().unwrap_or_default().trim();
                if units[i].team > 0 && !prose.is_empty() {
                    notes[i].push(format!(
                        "{} ({}): {}",
                        a.name,
                        role_label(&a.team_role),
                        clip(prose, 400)
                    ));
                }
            }
            let reqs = match res.and_then(|t| reply_json(&t)) {
                Ok(v) => v["backtests"].as_array().cloned().unwrap_or_default(),
                Err(e) => {
                    self.log(&a.id, "error", format!("{}: {}", a.name, e));
                    continue;
                }
            };
            // This member's request index -> its run in `ran[i]` (a crash test may name one).
            let mut runs_of: Vec<Option<usize>> = Vec::new();
            for mut req in reqs.into_iter().take(lim.max_backtests_per_researcher) {
                runs_of.push(None);
                if req["strategy"].as_str().is_none_or(|s| s.trim().is_empty()) {
                    self.log(
                        "app",
                        "info",
                        format!("{}: dropped a backtest request without a strategy", a.name),
                    );
                    continue;
                }
                // `{"strategy":"stress","backtest":k}` crash-tests the blend of this member's
                // own request k (a blend, or a search's pick).
                let mut stress_of = None;
                if req["strategy"] == STRESS && !req["blend"].is_object() {
                    if let Some(k) = req["backtest"].as_u64() {
                        let target = runs_of.get(k as usize).copied().flatten();
                        match target.map(|j| (j, &ran[i][j].result["blend"])) {
                            Some((j, b)) if b.is_object() => {
                                req["blend"] = b.clone();
                                stress_of = Some(j);
                            }
                            _ => {
                                self.log(
                                    "app",
                                    "info",
                                    format!(
                                        "{}: dropped a crash test of request {k}: it is not an earlier blend that ran",
                                        a.name
                                    ),
                                );
                                continue;
                            }
                        }
                    }
                }
                if let Some(why) = self.admit(&mut req, allow_puts, &mut counts, tools) {
                    self.log(
                        "app",
                        "info",
                        format!("{}: dropped {}: {why}", a.name, req_label(&req)),
                    );
                    continue;
                }
                let result = tools.backtest(&req);
                self.step();
                self.log(&a.id, "backtest", backtest_line(a, &req, &result));
                if let Some(slot) = runs_of.last_mut() {
                    *slot = Some(ran[i].len());
                }
                ran[i].push(Ran {
                    req,
                    result,
                    by: a.name.clone(),
                    stress_of,
                });
            }
        }
        // Sweeps and crash tests reach the next rounds' prompts too.
        self.remember_tools(
            ran.iter()
                .flatten()
                .filter(|r| is_tool_request(&r.req))
                .map(|r| &r.result),
        );
        // A run the write-up may cite: a backtest that ran (not a sweep or crash test).
        let citable = |r: &Ran| r.result.get("error").is_none() && !is_tool_request(&r.req);

        // ---- write: researchers turn results into findings (parallel turns) --------------
        self.set_phase("write");
        let jobs: Vec<usize> = (0..assigned.len())
            .filter(|&i| ran[i].iter().any(citable))
            .collect();
        self.steps_left(jobs.len() as u32 + 1);
        let writes: Vec<(usize, Result<String, String>)> = std::thread::scope(|sc| {
            let hs: Vec<_> = jobs
                .iter()
                .map(|&i| {
                    let (a, hyp) = &assigned[i];
                    let digest: Vec<String> = ran[i]
                        .iter()
                        .enumerate()
                        .map(|(k, r)| {
                            if units[i].team > 0 {
                                format!("[{k}] (run by {}) {}", r.by, digest_line(&r.req, &r.result))
                            } else {
                                format!("[{k}] {}", digest_line(&r.req, &r.result))
                            }
                        })
                        .collect();
                    let team_ctx = if units[i].team > 0 {
                        format!(
                            "You write the paper for {}. Use the whole team's evidence; credit who ran what.\nTeam notes:\n{}\n\n",
                            units[i].label(),
                            notes[i].join("\n")
                        )
                    } else {
                        String::new()
                    };
                    let prompt = format!(
                        "RESEARCH ROUND - WRITE-UP. Your hypothesis: {hyp}\nGoal of the round: {goal}\n{team_ctx}\n\
                         Backtest results (numbers are exact; buy-and-hold in brackets; IS/OOS is a 70/30 sub-period split with the same parameters; \
                         sweeps and crash tests are context to cite in the write-up, never a finding of their own):\n{}\n\n\
                         {OBJECTIVE}\n\
                         Write up at most {} findings, each tied to one backtest by its index; prefer the best out-of-sample results. Lead with the OOS Sharpe and CAGR. \
                         Be honest: say when the strategy trails buy-and-hold, when trades are few, or when out-of-sample disagrees; \
                         a result marked OOS COLLAPSE won in-sample and fell apart out of sample, so say that plainly. Never invent numbers.\n\
                         Under sources, cite up to 4 published works the idea rests on (author, year, title) that you are certain exist; \
                         add a url only if you are sure of it; leave sources empty rather than guess. The data and backtest are credited automatically.\n\
                         Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
                         {{\"findings\":[{{\"backtest\":0,\"title\":\"short title\",\"writeup\":\"120-220 words\",\"caveats\":[\"...\"],\"sources\":[{{\"title\":\"Author (year), Title\",\"url\":\"\"}}]}}]}}\n```",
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
            sources: Vec<crate::doc::DocSource>,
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
                let ok = ran[i].get(bt).is_some_and(citable);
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
                    key: format!("{}/{n}", units[i].key()),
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
                    sources: f["sources"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|s| {
                            let title = s["title"].as_str().or(s.as_str())?.trim();
                            let url = s["url"].as_str().map(str::trim).filter(|u| {
                                u.starts_with("https://") && !u.contains(char::is_whitespace)
                            });
                            (!title.is_empty()).then(|| crate::doc::DocSource {
                                kind: "reference".into(),
                                title: clip(title, 200),
                                detail: String::new(),
                                url: url.map(|u| clip(u, 300)),
                            })
                        })
                        .take(4)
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
        // Best out-of-sample first: the lead ranks and publishes on OOS, never on in-sample.
        let oos_of = |f: &Finding| {
            oos_score(&ran[f.agent][f.bt].result["oos_metrics"]).unwrap_or(f64::NEG_INFINITY)
        };
        // Crash-test blow-ups of each finding's blend this round (None: not crash-tested): a
        // crash test asked for by the finding's own request index, or of the same blend.
        let blowups: Vec<Option<u64>> = findings
            .iter()
            .map(|f| {
                let blend = &ran[f.agent][f.bt].result["blend"];
                ran.iter()
                    .enumerate()
                    .flat_map(|(i, v)| v.iter().map(move |x| (i, x)))
                    .filter(|(i, x)| {
                        x.req["strategy"] == STRESS
                            && x.result.get("error").is_none()
                            && ((*i == f.agent && x.stress_of == Some(f.bt))
                                || (blend.is_object() && x.result["blend"] == *blend))
                    })
                    .map(|(_, x)| x.result["blowups"].as_u64().unwrap_or(0))
                    .max()
            })
            .collect();
        let blew = |i: usize| blowups[i].is_some_and(|n| n > 0);
        // A blend that blew up in a crash scenario ranks below every one that did not (it can
        // top the round only when all did); otherwise best out-of-sample first.
        let mut order: Vec<usize> = (0..findings.len()).collect();
        order.sort_by(|a, b| {
            blew(*a)
                .cmp(&blew(*b))
                .then(oos_of(&findings[*b]).total_cmp(&oos_of(&findings[*a])))
        });
        self.log(
            "app",
            "info",
            format!(
                "OOS ranking: {}",
                order
                    .iter()
                    .take(5)
                    .enumerate()
                    .map(|(k, i)| {
                        let f = &findings[*i];
                        let r = &ran[f.agent][f.bt].result;
                        format!(
                            "{}. {} (OOS Sharpe {}, CAGR {}{}{})",
                            k + 1,
                            clip(&f.title, 60),
                            num(&r["oos_metrics"]["sharpe"]),
                            pct(&r["oos_metrics"]["cagr"]),
                            if oos_collapse(r) {
                                ", collapsed OOS"
                            } else {
                                ""
                            },
                            crash_note(blowups[*i], ", ")
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        );
        let digest: Vec<String> = order
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let f = &findings[i];
                let r = &ran[f.agent][f.bt];
                format!(
                    "#{} {} \"{}\" by {}: {}{}\n   write-up: {}",
                    k + 1,
                    f.key,
                    f.title,
                    units[f.agent].label(),
                    digest_line(&r.req, &r.result),
                    crash_note(blowups[i], " "),
                    clip(&f.writeup, 500)
                )
            })
            .collect();
        let prompt = format!(
            "RESEARCH ROUND - REVIEW. Goal: {goal}\n{OBJECTIVE}\n\
             Below are the researchers' findings, ranked best out-of-sample first (score = OOS Sharpe + OOS CAGR / 20%). \
             Keep that ranking: list publish in OOS order, never promote an in-sample winner over a better OOS result, and name in the summary \
             every finding marked OOS COLLAPSE. A blend marked CRASH BLOW-UP lost 75% or more on some seed of a synthetic crash scenario: \
             it already ranks below every finding without one; say so in its note. Publish at most {} that are honest, well supported by the numbers, \
             and useful to the user; drop weak or misleading ones. Add a short review note for each (what to trust, what not to).\n\n{}\n\n\
             Reply with brief reasoning, then exactly ONE fenced json block:\n```json\n\
             {{\"summary\":\"2-3 sentences on the round, best OOS result first\",\"publish\":[{{\"finding\":\"research-2/0\",\"note\":\"review note\"}}]}}\n```",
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
            doc.author_name = units[f.agent].label();
            doc.author_model = format!("{}/{}", a.model, a.effort);
            doc.goal = clip(goal, 300);
            doc.writeup = f.writeup.clone();
            doc.caveats = f.caveats.clone();
            if let Some(n) = blowups[i] {
                doc.caveats.push(format!(
                    "Crash test (synthetic scenarios, not market data): {n} blow-up seed{} (a drawdown of 75% or more).",
                    if n == 1 { "" } else { "s" }
                ));
            }
            doc.sources = f.sources.clone();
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

    /// Check one requested backtest before it runs: `Some(reason)` drops it. A blend search
    /// (plain or walk-forward) or a sweep takes the round's put setting (the goal decides, not
    /// the request); searches, sweeps and crash tests count against the round's cap for their
    /// kind (a search when asked, a sweep or crash test once admitted); anything that trades
    /// puts is dropped unless the goal asks.
    fn admit(
        &self,
        req: &mut Value,
        allow_puts: bool,
        counts: &mut Counts,
        tools: &dyn ResearchTools,
    ) -> Option<String> {
        let kind_s = req["strategy"].as_str().map(|s| s.trim().to_string());
        let kind = kind_s.as_deref();
        let lim = &self.limits;
        if kind == Some(BLEND_SEARCH) || kind == Some(BLEND_WALK_FORWARD) {
            let (n, cap, what) = if kind == Some(BLEND_SEARCH) {
                (
                    &mut counts.searches,
                    lim.max_blend_searches_per_round,
                    "blend searches",
                )
            } else {
                (
                    &mut counts.walk_forwards,
                    lim.max_blend_walk_forwards_per_round,
                    "walk-forward blend searches",
                )
            };
            if *n >= cap {
                return Some(format!("at most {cap} {what} per round"));
            }
            *n += 1;
            if !req["search"].is_object() {
                req["search"] = Value::Object(Default::default());
            }
            req["search"]["allow_puts"] = Value::Bool(allow_puts);
        }
        if kind == Some(STRESS) {
            if counts.stress >= lim.max_stress_per_round {
                return Some(format!(
                    "at most {} crash tests per round",
                    lim.max_stress_per_round
                ));
            }
            let saved = req["blend_id"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty());
            if !req["blend"].is_object() && !saved {
                return Some("a crash test needs a blend, a saved blend_id, or the index of an earlier blend request (backtest)".into());
            }
            let seeds = req["seeds"]
                .as_u64()
                .unwrap_or(3)
                .clamp(1, MAX_STRESS_SEEDS);
            req["seeds"] = seeds.into();
        }
        if kind == Some(SWEEP) {
            if counts.sweeps >= lim.max_sweeps_per_round {
                return Some(format!(
                    "at most {} sweeps per round",
                    lim.max_sweeps_per_round
                ));
            }
            // Named strategies only (never the whole catalog), puts left out unless the goal
            // asks, at most MAX_SWEEP_STRATEGIES of them.
            let mut ids: Vec<String> = Vec::new();
            let mut dropped: Vec<String> = Vec::new();
            for id in req["strategies"].as_array().into_iter().flatten() {
                let Some(id) = id.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                    continue;
                };
                if ids.iter().any(|x| x == id) {
                    continue;
                }
                if !allow_puts && tools.trades_puts(&serde_json::json!({ "strategy": id })) {
                    dropped.push(id.to_string());
                } else {
                    ids.push(id.to_string());
                }
            }
            if !dropped.is_empty() {
                self.log(
                    "app",
                    "info",
                    format!("sweep: left out {} (puts)", dropped.join(", ")),
                );
            }
            if ids.len() > MAX_SWEEP_STRATEGIES {
                self.log(
                    "app",
                    "info",
                    format!(
                        "sweep: kept the first {MAX_SWEEP_STRATEGIES} of {} strategies",
                        ids.len()
                    ),
                );
                ids.truncate(MAX_SWEEP_STRATEGIES);
            }
            if ids.is_empty() {
                return Some("a sweep needs 1 to 6 named strategies without puts".into());
            }
            req["strategies"] = serde_json::json!(ids);
            let configs = req["max_configs"]
                .as_u64()
                .unwrap_or(MAX_SWEEP_CONFIGS)
                .clamp(1, MAX_SWEEP_CONFIGS);
            req["max_configs"] = configs.into();
            req["allow_puts"] = Value::Bool(allow_puts);
        }
        if !allow_puts && tools.trades_puts(req) {
            return Some(
                "it trades puts, which the user avoids unless the goal asks for them".to_string(),
            );
        }
        match kind {
            Some(STRESS) => counts.stress += 1,
            Some(SWEEP) => counts.sweeps += 1,
            _ => {}
        }
        None
    }

    fn tool_memory(&self) -> ToolMemory {
        std::fs::read_to_string(self.dir.join(TOOL_MEMORY))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Keep this round's sweep rows, skipped strategies and crash tests for later rounds
    /// (newest first, bounded).
    fn remember_tools<'a>(&self, results: impl Iterator<Item = &'a Value>) {
        let mut m = self.tool_memory();
        let at = now_secs();
        let mut changed = false;
        for r in results.filter(|r| r.get("error").is_none()) {
            match r["strategy"].as_str() {
                Some(SWEEP) => {
                    for row in r["rows"].as_array().into_iter().flatten() {
                        let note = SweepNote {
                            at,
                            strategy: row["strategy"].as_str().unwrap_or("?").into(),
                            symbols: serde_json::from_value(row["symbols"].clone())
                                .unwrap_or_default(),
                            sharpe: row["sharpe"].as_f64().unwrap_or(0.0),
                            cagr: row["cagr"].as_f64().unwrap_or(0.0),
                            max_dd: row["max_dd"].as_f64().unwrap_or(0.0),
                            bh_cagr: row["bh_cagr"].as_f64().unwrap_or(0.0),
                            puts: row["puts"] == true,
                            cfg: clip(row["cfg"].as_str().unwrap_or_default(), 120),
                        };
                        m.sweep_rows.retain(|x| {
                            !(x.strategy == note.strategy && x.symbols == note.symbols)
                        });
                        m.sweep_rows.insert(0, note);
                    }
                    for k in r["skipped"].as_array().into_iter().flatten() {
                        let line = clip(
                            &format!(
                                "{}: {}",
                                k["strategy"].as_str().unwrap_or("?"),
                                k["reason"].as_str().unwrap_or("no data")
                            ),
                            160,
                        );
                        m.skipped.retain(|x| x != &line);
                        m.skipped.insert(0, line);
                    }
                    changed = true;
                }
                Some(STRESS) => {
                    let blend = if r["blend"].is_object() {
                        r["blend"].to_string()
                    } else {
                        String::new()
                    };
                    let note = StressNote {
                        at,
                        name: clip(r["name"].as_str().unwrap_or("blend"), 80),
                        blend_id: r["blend_id"].as_str().unwrap_or_default().into(),
                        blend,
                        blowups: r["blowups"].as_u64().unwrap_or(0),
                        seeds: r["seeds"].as_u64().unwrap_or(0),
                        worst_scenario: r["worst_scenario"].as_str().unwrap_or_default().into(),
                        worst_dd: r["worst_dd"].as_f64().unwrap_or(0.0),
                    };
                    m.stress
                        .retain(|x| !(x.blend == note.blend && x.blend_id == note.blend_id));
                    m.stress.insert(0, note);
                    changed = true;
                }
                _ => {}
            }
        }
        if !changed {
            return;
        }
        m.sweep_rows.truncate(40);
        m.skipped.truncate(8);
        m.stress.truncate(8);
        if let Ok(j) = serde_json::to_string_pretty(&m) {
            let _ = std::fs::write(self.dir.join(TOOL_MEMORY), j);
        }
    }

    /// What earlier rounds' sweeps and crash tests found, for the next round's prompts: the
    /// best sweep rows by out-of-sample score (puts left out unless `allow_puts`), strategies a
    /// sweep skipped for missing data, and crash tests, blow-ups first.
    pub fn recent_tools(&self, allow_puts: bool) -> String {
        let m = self.tool_memory();
        let mut out: Vec<String> = Vec::new();
        let score = |r: &SweepNote| {
            let v = r.sharpe + r.cagr / 0.20;
            if v.is_finite() {
                v
            } else {
                f64::NEG_INFINITY
            }
        };
        let mut rows: Vec<&SweepNote> = m
            .sweep_rows
            .iter()
            .filter(|r| allow_puts || !r.puts)
            .collect();
        rows.sort_by(|a, b| score(b).total_cmp(&score(a)));
        if !rows.is_empty() {
            out.push("Sweep rows, best out-of-sample first (stitched walk-forward test years; request them as plain backtests or blend sleeves):".into());
            for (k, r) in rows.iter().take(6).enumerate() {
                out.push(format!(
                    "{}. {} on {}: OOS Sharpe {:.2} CAGR {:.1}% maxDD {:.1}% (B&H CAGR {:.1}%){}",
                    k + 1,
                    r.strategy,
                    r.symbols.join(","),
                    r.sharpe,
                    r.cagr * 100.0,
                    r.max_dd * 100.0,
                    r.bh_cagr * 100.0,
                    if r.cfg.is_empty() {
                        String::new()
                    } else {
                        format!(" last pick {}", r.cfg)
                    },
                ));
            }
        }
        if !m.skipped.is_empty() {
            out.push(format!(
                "Skipped by a sweep (market data unavailable here): {}",
                m.skipped
                    .iter()
                    .take(4)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        let mut stress: Vec<&StressNote> = m.stress.iter().collect();
        stress.sort_by_key(|s| std::cmp::Reverse(s.blowups > 0));
        if !stress.is_empty() {
            out.push("Crash tests (synthetic scenarios, not market data; a blow-up is a seed losing 75% or more):".into());
            for s in stress.iter().take(5) {
                let what = if !s.blend_id.is_empty() {
                    format!("saved blend {}", s.blend_id)
                } else {
                    format!("blend {}", clip(&s.blend, 400))
                };
                out.push(format!(
                    "- \"{}\": {} blow-up seed{} of {} per scenario, worst {} median maxDD {:.0}%{} | {what}",
                    s.name,
                    s.blowups,
                    if s.blowups == 1 { "" } else { "s" },
                    s.seeds,
                    if s.worst_scenario.is_empty() { "?" } else { &s.worst_scenario },
                    s.worst_dd * 100.0,
                    if s.blowups > 0 { " BLOW-UP: add a guard or drop the sleeve" } else { "" },
                ));
            }
        }
        if out.is_empty() {
            "(no sweep or crash test yet)".into()
        } else {
            out.join("\n")
        }
    }

    /// The Library's best results by out-of-sample score, one line each (blends as their
    /// RegimeSpec json, so researchers can reuse them), for the next round to carry forward.
    pub fn best_so_far(&self, n: usize) -> String {
        let mut docs: Vec<(f64, ResearchDoc)> = self
            .library
            .docs()
            .into_iter()
            .filter_map(|d| {
                let o = d.oos_metrics.as_ref()?;
                let v = o.sharpe + o.cagr / 0.20;
                v.is_finite().then_some((v, d))
            })
            .collect();
        docs.sort_by(|a, b| b.0.total_cmp(&a.0));
        if docs.is_empty() {
            return "(none yet: this is the first round with out-of-sample results)".into();
        }
        docs.iter()
            .take(n)
            .enumerate()
            .map(|(k, (_, d))| {
                let (is, oos) = (
                    d.is_metrics.clone().unwrap_or_default(),
                    d.oos_metrics.clone().unwrap_or_default(),
                );
                let what = if d.blend.is_empty() {
                    serde_json::json!({"strategy": d.strategy, "symbols": d.symbols, "params": d.params})
                        .to_string()
                } else {
                    format!("{{\"strategy\":\"blend\",\"blend\":{}}}", d.blend)
                };
                format!(
                    "{}. \"{}\" {} to {}: OOS Sharpe {:.2} CAGR {:.1}% maxDD {:.1}% | IS Sharpe {:.2} CAGR {:.1}%{}{} | request {}",
                    k + 1,
                    clip(&d.title, 80),
                    d.start,
                    d.end,
                    oos.sharpe,
                    oos.cagr * 100.0,
                    oos.max_drawdown * 100.0,
                    is.sharpe,
                    is.cagr * 100.0,
                    if is.sharpe >= 0.5 && (oos.sharpe < 0.0 || oos.sharpe < is.sharpe * 0.5) {
                        " | OOS COLLAPSE"
                    } else {
                        ""
                    },
                    if d.synthetic_options { " | synthetic option prices" } else { "" },
                    clip(&what, 700),
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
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

/// What a member of a team is told about its team and role (empty when alone).
fn team_note(u: &Unit, me: &ResearchAgent) -> String {
    if u.team == 0 {
        return String::new();
    }
    let mates: Vec<String> = u
        .members
        .iter()
        .filter(|m| m.id != me.id)
        .map(|m| format!("{} ({})", m.name, role_label(&m.team_role)))
        .collect();
    format!(
        "You are on Team {} with {}; the team writes ONE paper together. Your role: {}: {}. Request backtests that serve your role.",
        u.team,
        if mates.is_empty() { "nobody else yet".to_string() } else { mates.join(", ") },
        role_label(&me.team_role),
        role_job(&me.team_role)
    )
}

/// Capped request kinds admitted so far this round, whole crew.
#[derive(Default)]
struct Counts {
    searches: usize,
    walk_forwards: usize,
    sweeps: usize,
    stress: usize,
}

/// `<dir>/tool_memory.json`: what recent sweeps and crash tests found, for later rounds.
const TOOL_MEMORY: &str = "tool_memory.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct ToolMemory {
    sweep_rows: Vec<SweepNote>,
    skipped: Vec<String>,
    stress: Vec<StressNote>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct SweepNote {
    at: i64,
    strategy: String,
    symbols: Vec<String>,
    sharpe: f64,
    cagr: f64,
    max_dd: f64,
    bh_cagr: f64,
    puts: bool,
    cfg: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct StressNote {
    at: i64,
    name: String,
    blend_id: String,
    /// The RegimeSpec json (empty for a saved blend).
    blend: String,
    blowups: u64,
    seeds: u64,
    worst_scenario: String,
    worst_dd: f64,
}

/// ` CRASH BLOW-UP (n seeds)` / ` crash-tested, no blow-up`, or nothing when not tested.
fn crash_note(blowups: Option<u64>, sep: &str) -> String {
    match blowups {
        Some(0) => format!("{sep}crash-tested, no blow-up"),
        Some(n) => format!(
            "{sep}CRASH BLOW-UP ({n} seed{})",
            if n == 1 { "" } else { "s" }
        ),
        None => String::new(),
    }
}

/// The standing brief every prompt carries.
const OBJECTIVE: &str = "The user wants aggressive strategies: the highest Sharpe and CAGR you can find, judged ONLY on the \
out-of-sample (OOS, last 30% of the window) numbers. In-sample (IS) numbers are where ideas get fitted to noise: never rank \
on them, and call out by name any idea that wins in-sample and collapses out of sample.";

fn put_rule(allow: bool) -> &'static str {
    if allow {
        "The goal asks for puts, so strategies that trade puts are allowed this round."
    } else {
        "Avoid strategies that buy or sell puts (marked [puts] in the catalog): the user avoids them unless asked, \
         and the app drops such requests this round. Reach for stocks and ETFs (leveraged ones too), covered calls, long calls and call spreads."
    }
}

/// How to ask for allocating blends and blend searches.
fn blend_schema(lim: &Limits) -> String {
    format!(
        "Besides catalog ids you may request ALLOCATING BLENDS: regime switches that hold whole catalog strategies as sleeves \
         (each sleeve trades as its own sub-account; capital moves between them only when the regime flips):\n\
         {{\"strategy\":\"blend\",\"blend\":{{\"name\":\"short name\",\"regime\":\"SPY\",\"sma\":200,\"vix_max\":30,\
         \"risk_on\":[{{\"strategy\":\"<id>\",\"symbols\":[],\"params\":{{}},\"weight\":0.5}}],\"risk_off\":[]}},\"start\":\"YYYY-MM-DD\",\"end\":\"YYYY-MM-DD\"}}\n\
         Risk on while the regime symbol closes above its sma-day average and the VIX is below vix_max (0 turns either filter off), \
         otherwise risk_off (empty = cash). Weights are shares of capital summing to at most 1 (leave them all 0 for equal shares); \
         empty symbols or params mean the strategy's defaults; at most 12 sleeves. Optional on a blend: \
         \"weighting\":{{\"mode\":\"inverse_vol\",\"lookback\":63,\"rebalance\":\"monthly\"}} re-weights the risk_on sleeves \
         from their own trailing equity (modes equal, inverse_vol, momentum; rebalance never, weekly, monthly, quarterly), and \
         \"guard\":{{\"max_drawdown\":0.2,\"recover\":0.08,\"cooldown_days\":30,\"fallback\":\"off\"}} holds risk_off \
         (fallback \"\" = cash) once the blend is that far below its peak, until it recovers or the cooldown ends. \
         Market signals: \"filters\":[\"credit\",\"vix_term\",\"breadth\",\"curve\"] also requires, for risk on, HYG/IEF above its 50-day \
         average, VIX below VIX3M, RSP/SPY above its 50-day average and the 10y yield above the 3m bill (missing data reads as risk off). \
         Three states instead of two: \"three_state\":{{\"bull_at\":4,\"bear_at\":1,\"neutral\":[sleeves]}} counts four risk-on signals \
         (above the sma-day average, VIX below VIX3M, credit, breadth): at bull_at or more hold risk_on (bull), at bear_at or fewer risk_off \
         (bear), between them neutral (for example covered calls plus momentum); vix_max and filters do not apply then.\n\
         Or a BLEND SEARCH (at most {} per round for the whole crew): it tries regime blends of up to max_sleeves candidates, \
         ranks them on the in-sample 70% and reports the out-of-sample 30% of the best ones:\n\
         {{\"strategy\":\"blend_search\",\"search\":{{\"candidates\":[{{\"strategy\":\"<id>\",\"symbols\":[],\"params\":{{}}}}],\
         \"max_sleeves\":3,\"smas\":[0,100,200],\"vix_max\":[0,25,30],\"score\":\"aggressive\"}},\"start\":\"YYYY-MM-DD\",\"end\":\"YYYY-MM-DD\"}}\n\
         (empty candidates = a built-in aggressive pool with no puts; score is sharpe, cagr, or aggressive = Sharpe + CAGR / 20%; \
         \"weightings\":[\"equal\",\"inverse_vol\",\"momentum\"] also tries those weightings, each multiplying the blends tried; \
         \"filter_sets\":[[],[\"credit\"],[\"vix_term\",\"credit\"]] also tries those market-signal filters with every trend/VIX rule, and \
         \"three_state\":true also tries bull/neutral/bear on the risk-on score, neutral holding half risk_on and half risk_off; \
         keep the put rules above for every sleeve, neutral ones included).\n\
         Or a WALK-FORWARD BLEND SEARCH (at most {} per round for the whole crew; at most 8 candidates, 2 sleeves): it re-picks the best blend \
         on each rolling training window, holds it through the next test window and reports the stitched out-of-sample curve, how often the pick changed \
         and which strategies kept being picked; the most honest test of a search:\n\
         {{\"strategy\":\"blend_walk_forward\",\"search\":{{same fields as blend_search}},\"wf\":{{\"train_days\":504,\"test_days\":126,\"anchored\":false,\"top_k\":3}},\
         \"start\":\"YYYY-MM-DD\",\"end\":\"YYYY-MM-DD\"}} (trading days; top_k also reports the top K of each window held in equal shares).\n\
         Crash guard: daily_momentum, daily_reversal, breakout_runner, gap_go, momentum_calls, iv_rank_covered_call, high52_momentum, \
         lev_rotation and lev_dual_momentum take a \"guard\" param (0 off, the default; 1 cash below the guard_sma trend, VIX spikes, vol scaling; \
         2 adds a 25% drawdown stop); set it in params, on a sleeve too.\n\
         Or a CRASH TEST (at most {} per round for the whole crew; synthetic scenarios, not market data): \
         {{\"strategy\":\"stress\",\"backtest\":0,\"seeds\":3}} tests the blend of your own request 0 (a blend, or a search's pick), \
         or give \"blend\":{{same as a blend request}} or a saved \"blend_id\". It reports, per scenario (bull, 2008-like, 2020-like, 2022-like, chop, tech crash), \
         median and worst drawdown and blow-ups (a seed losing 75% or more); a blend that blows up ranks below every blend that does not.\n\
         Or a SWEEP (at most {} per round for the whole crew): {{\"strategy\":\"sweep\",\"strategies\":[\"<id>\"],\"max_configs\":6,\"from\":\"2012-01-01\"}} \
         runs up to {MAX_SWEEP_STRATEGIES} named strategies on their default symbols, up to {MAX_SWEEP_CONFIGS} grid points each, rolling 3-year in-sample / \
         1-year out-of-sample folds, and reports each one's out-of-sample Sharpe, CAGR and drawdown. Market data may be missing on this machine: \
         a strategy without data is skipped with the reason, so read the skipped list. Sweeps and crash tests each take one of your requests \
         and are context, not findings.",
        lim.max_blend_searches_per_round,
        lim.max_blend_walk_forwards_per_round,
        lim.max_stress_per_round,
        lim.max_sweeps_per_round,
    )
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
            "{}{} | {} | {} | symbols {}..{} default {} | {}\n",
            s["id"].as_str().unwrap_or("?"),
            if s["puts"] == true { " [puts]" } else { "" },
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

fn sleeves_label(v: &Value) -> String {
    let parts: Vec<String> = v
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let mut t = s["strategy"].as_str().unwrap_or("?").to_string();
            let syms: Vec<&str> = s["symbols"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .take(4)
                .collect();
            if !syms.is_empty() {
                t.push_str(&format!(" on {}", syms.join(",")));
            }
            if s["params"].as_object().is_some_and(|m| !m.is_empty()) {
                t.push_str(&format!(" {}", s["params"]));
            }
            match s["weight"].as_f64() {
                Some(w) if w > 0.0 => format!("{:.0}% {t}", w * 100.0),
                _ => t,
            }
        })
        .collect();
    if parts.is_empty() {
        "cash".into()
    } else {
        parts.join(" + ")
    }
}

/// `blend "Name" (SPY above SMA200, VIX < 30: 50% a + 50% b | else cash)`.
pub(crate) fn blend_label(b: &Value) -> String {
    let mut rule = Vec::new();
    let regime = b["regime"]
        .as_str()
        .filter(|r| !r.trim().is_empty())
        .unwrap_or("SPY");
    if let Some(n) = b["sma"].as_u64().filter(|n| *n > 0) {
        rule.push(format!("{regime} above SMA{n}"));
    }
    if let Some(v) = b["vix_max"].as_f64().filter(|v| *v > 0.0) {
        rule.push(format!("VIX < {v}"));
    }
    format!(
        "blend \"{}\" ({}: {} | else {})",
        clip(b["name"].as_str().unwrap_or("unnamed"), 60),
        if rule.is_empty() {
            "always on".to_string()
        } else {
            rule.join(", ")
        },
        sleeves_label(&b["risk_on"]),
        sleeves_label(&b["risk_off"]),
    )
}

fn req_label(req: &Value) -> String {
    let dates = format!(
        "{} to {}",
        req["start"].as_str().unwrap_or("?"),
        req["end"].as_str().unwrap_or("?")
    );
    match req["strategy"].as_str() {
        Some(BLEND) => return clip(&format!("{} {dates}", blend_label(&req["blend"])), 600),
        Some(STRESS) => {
            let what = match req["blend_id"].as_str().filter(|s| !s.trim().is_empty()) {
                Some(id) => format!("saved blend `{id}`"),
                None if req["blend"].is_object() => blend_label(&req["blend"]),
                None => format!("request {}", req["backtest"]),
            };
            return clip(
                &format!(
                    "stress (crash test, {} seeds) of {what}",
                    req["seeds"].as_u64().unwrap_or(3)
                ),
                600,
            );
        }
        Some(SWEEP) => {
            let ids: Vec<&str> = req["strategies"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            return clip(
                &format!(
                    "sweep of {} ({} configs each, from {})",
                    if ids.is_empty() {
                        "nothing".to_string()
                    } else {
                        ids.join(", ")
                    },
                    req["max_configs"].as_u64().unwrap_or(MAX_SWEEP_CONFIGS),
                    req["from"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("2012-01-01"),
                ),
                400,
            );
        }
        Some(BLEND_WALK_FORWARD) => {
            let (s, w) = (&req["search"], &req["wf"]);
            let n = s["candidates"].as_array().map_or(0, Vec::len);
            return format!(
                "blend_walk_forward over {} (train {} / test {} days, score {}) {dates}",
                if n == 0 {
                    "the aggressive pool".to_string()
                } else {
                    format!("{n} candidates")
                },
                w["train_days"].as_u64().unwrap_or(504),
                w["test_days"].as_u64().unwrap_or(126),
                s["score"].as_str().unwrap_or("aggressive"),
            );
        }
        Some(BLEND_SEARCH) => {
            let s = &req["search"];
            let n = s["candidates"].as_array().map_or(0, Vec::len);
            return format!(
                "blend_search over {} (up to {} sleeves, score {}) {dates}",
                if n == 0 {
                    "the aggressive pool".to_string()
                } else {
                    format!("{n} candidates")
                },
                s["max_sleeves"].as_u64().unwrap_or(3),
                s["score"].as_str().unwrap_or("aggressive"),
            );
        }
        _ => {}
    }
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
    match req["strategy"].as_str() {
        Some(STRESS) => return stress_digest(req, result),
        Some(SWEEP) => return sweep_digest(req, result),
        _ => {}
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
        if oos_collapse(result) {
            s.push_str(" OOS COLLAPSE");
        }
    }
    if result["blend"].is_object() && req["strategy"] != BLEND {
        s.push_str(&format!("; picked {}", blend_label(&result["blend"])));
    }
    for c in result["search"]["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .take(5)
    {
        s.push_str(&format!(
            "\n      search #{} {}: IS Sharpe {} CAGR {} | OOS Sharpe {} CAGR {}{}",
            c["rank"],
            clip(c["name"].as_str().unwrap_or("?"), 80),
            num(&c["is"]["sharpe"]),
            pct(&c["is"]["cagr"]),
            num(&c["oos"]["sharpe"]),
            pct(&c["oos"]["cagr"]),
            if c["held_up"] == true {
                " (held up)"
            } else {
                " (did not hold up)"
            },
        ));
    }
    s
}

/// A crash test in one line per scenario: synthetic, blow-ups first.
fn stress_digest(req: &Value, r: &Value) -> String {
    let n = r["blowups"].as_u64().unwrap_or(0);
    let mut s = format!(
        "{} (SYNTHETIC scenarios, not market data): {}; worst scenario {} median maxDD {}",
        req_label(req),
        if n == 0 {
            "no blow-up".to_string()
        } else {
            format!(
                "CRASH BLOW-UP, {n} seed{} lost 75% or more",
                if n == 1 { "" } else { "s" }
            )
        },
        r["worst_scenario"].as_str().unwrap_or("?"),
        pct(&r["worst_dd"]),
    );
    for c in r["scenarios"].as_array().into_iter().flatten().take(8) {
        s.push_str(&format!(
            "\n      {}: median return {}, median maxDD {}, worst seed {}, {} blow-up(s) (SPY maxDD {})",
            c["id"].as_str().unwrap_or("?"),
            pct(&c["median_return"]),
            pct(&c["median_dd"]),
            pct(&c["worst_dd"]),
            c["blowups"].as_u64().unwrap_or(0),
            pct(&c["spy_dd"]),
        ));
    }
    s
}

/// A sweep's rows (out-of-sample walk-forward numbers) and what it skipped.
fn sweep_digest(req: &Value, r: &Value) -> String {
    let rows = r["rows"].as_array().map_or(&[][..], Vec::as_slice);
    let mut s = format!(
        "{}: {} rows, {} backtests (rolling 3y in-sample / 1y out-of-sample folds; numbers are the stitched OOS years)",
        req_label(req),
        rows.len(),
        r["backtests"],
    );
    for row in rows.iter().take(MAX_SWEEP_STRATEGIES) {
        s.push_str(&format!(
            "\n      {} on {}: OOS Sharpe {} CAGR {} maxDD {} (B&H CAGR {}), hit rate {}{}",
            row["strategy"].as_str().unwrap_or("?"),
            row["symbols"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(","),
            num(&row["sharpe"]),
            pct(&row["cagr"]),
            pct(&row["max_dd"]),
            pct(&row["bh_cagr"]),
            pct(&row["hit_rate"]),
            if row["puts"] == true { " [puts]" } else { "" },
        ));
    }
    for k in r["skipped"].as_array().into_iter().flatten().take(6) {
        s.push_str(&format!(
            "\n      skipped {}: {}",
            k["strategy"].as_str().unwrap_or("?"),
            clip(k["reason"].as_str().unwrap_or("no data"), 160)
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
        blend: if r["blend"].is_object() {
            r["blend"].to_string()
        } else {
            String::new()
        },
        ..Default::default()
    }
}
