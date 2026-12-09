//! The five-agent crew: roles, token accounting, rotation, budget and the 3-phase cycle.

use std::path::PathBuf;

use bm_core::{AgentInfo, AgentStatus, BlackboardPost, OrderRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use crate::blackboard::Blackboard;
use crate::contract::{parse_reply, AgentReply, CONTRACT_PROMPT};
use crate::runner::{CliRunner, Runner, TurnRequest};

pub const CONTEXT_CAP: u64 = 50_000;
pub const DEFAULT_DAILY_BUDGET: u64 = 400_000;
const BOARD_WINDOW: usize = 20;
const MAX_BACKTESTS_PER_AGENT: usize = 3;
const CHAIR: usize = 4;

/// What the crew needs from the app: run a backtest, list the strategy catalog.
pub trait CrewTools {
    fn backtest(&self, req: Value) -> Value;
    fn catalog(&self) -> Value;
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CycleReport {
    pub proposals: Vec<OrderRequest>,
    pub posts: Vec<BlackboardPost>,
    pub errors: Vec<String>,
}

struct AgentSpec {
    id: &'static str,
    name: &'static str,
    role: &'static str,
    focus: &'static str,
}

/// (name, role) of a trading agent.
pub(crate) fn spec_persona(id: &str) -> Option<(String, String)> {
    SPECS
        .iter()
        .find(|s| s.id == id)
        .map(|s| (s.name.to_string(), s.role.to_string()))
}

const SPECS: [AgentSpec; 5] = [
    AgentSpec {
        id: "agent-1",
        name: "Mo",
        role: "momentum and trend researcher",
        focus: "trend following, breakouts, relative strength, moving-average systems",
    },
    AgentSpec {
        id: "agent-2",
        name: "Rev",
        role: "mean-reversion researcher",
        focus: "oversold/overbought setups, RSI and Bollinger reversion, pairs and spreads",
    },
    AgentSpec {
        id: "agent-3",
        name: "Vega",
        role: "options strategist",
        focus: "defined-risk option structures: verticals, iron condors, covered calls, volatility premium",
    },
    AgentSpec {
        id: "agent-4",
        name: "Maya",
        role: "macro and regime analyst",
        focus: "volatility regime, rates, breadth, sector rotation; says which strategies suit the regime",
    },
    AgentSpec {
        id: "agent-5",
        name: "Chair",
        role: "risk-minded chair",
        focus: "sizing, drawdown control and skepticism; weighs the other agents and runs the ensemble account",
    },
];

/// Single-line, shell-safe system prompt (no quotes or cmd metacharacters).
fn system_prompt(s: &AgentSpec) -> String {
    format!(
        "You are {name}, the {role} on a five-agent paper-trading research crew. Focus: {focus}. \
         Paper money only; you have no tools, answer in plain text. Keep prose under 300 words. \
         Prefer defined-risk trades, small sizes, liquid US tickers. Always end with the single \
         json block the user message specifies.",
        name = s.name,
        role = s.role,
        focus = s.focus
    )
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct AgentState {
    session_id: Option<String>,
    context_tokens: u64,
    tokens_today: u64,
    rotations: u32,
    /// Local date (`YYYY-MM-DD`) `tokens_today` belongs to.
    day: String,
    last_message: String,
    /// Summary carried over from a rotated session, injected into the next fresh one.
    pending_summary: Option<String>,
    last_error: bool,
}

fn local_today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

pub struct Crew {
    state_dir: PathBuf,
    runner: Box<dyn Runner>,
    states: Vec<AgentState>,
    board: Blackboard,
    daily_budget: u64,
    context_cap: u64,
    today: fn() -> String,
}

impl Crew {
    /// Real crew: model "haiku" through the user's own `claude` CLI.
    pub fn new(state_dir: PathBuf, claude_bin: String) -> Self {
        let runner = CliRunner::new(claude_bin, state_dir.join("claude-work"));
        Self::with_runner(state_dir, Box::new(runner))
    }

    /// Crew with an injected runner (tests, alternative backends).
    pub fn with_runner(state_dir: PathBuf, runner: Box<dyn Runner>) -> Self {
        let _ = std::fs::create_dir_all(&state_dir);
        let mut states: Vec<AgentState> = std::fs::read_to_string(state_dir.join("agents.json"))
            .ok()
            .and_then(|s| {
                serde_json::from_str::<std::collections::HashMap<String, AgentState>>(&s).ok()
            })
            .map(|mut m| {
                SPECS
                    .iter()
                    .map(|s| m.remove(s.id).unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default();
        states.resize_with(SPECS.len(), AgentState::default);
        let board = Blackboard::open(state_dir.join("blackboard.jsonl"));
        Self {
            state_dir,
            runner,
            states,
            board,
            daily_budget: DEFAULT_DAILY_BUDGET,
            context_cap: CONTEXT_CAP,
            today: local_today,
        }
    }

    pub fn set_daily_budget(&mut self, tokens: u64) {
        self.daily_budget = tokens;
    }

    pub fn set_context_cap(&mut self, tokens: u64) {
        self.context_cap = tokens;
    }

    /// Override the local-date source (tests).
    pub fn set_day_fn(&mut self, f: fn() -> String) {
        self.today = f;
    }

    fn tokens_today_of(&self, st: &AgentState) -> u64 {
        if st.day == (self.today)() {
            st.tokens_today
        } else {
            0
        }
    }

    fn total_today(&self) -> u64 {
        self.states.iter().map(|s| self.tokens_today_of(s)).sum()
    }

    pub fn budget_exhausted(&self) -> bool {
        self.total_today() >= self.daily_budget
    }

    fn roll_day(&mut self) {
        let today = (self.today)();
        for st in &mut self.states {
            if st.day != today {
                st.day = today.clone();
                st.tokens_today = 0;
            }
        }
    }

    pub fn agents(&self) -> Vec<AgentInfo> {
        let paused = self.budget_exhausted();
        SPECS
            .iter()
            .zip(&self.states)
            .map(|(s, st)| AgentInfo {
                id: s.id.into(),
                name: s.name.into(),
                role: s.role.into(),
                model: "haiku".into(),
                status: if paused {
                    AgentStatus::Paused
                } else if st.last_error {
                    AgentStatus::Error
                } else {
                    AgentStatus::Idle
                },
                context_tokens: st.context_tokens,
                tokens_today: self.tokens_today_of(st),
                rotations: st.rotations,
                last_message: st.last_message.clone(),
            })
            .collect()
    }

    pub fn blackboard(&self, limit: usize) -> Vec<BlackboardPost> {
        self.board.recent(limit)
    }

    fn save(&self) {
        let map: std::collections::BTreeMap<&str, &AgentState> =
            SPECS.iter().map(|s| s.id).zip(&self.states).collect();
        if let Ok(j) = serde_json::to_string_pretty(&map) {
            let _ = std::fs::write(self.state_dir.join("agents.json"), j);
        }
    }

    /// Run one turn for each `(index, prompt)` in parallel threads.
    fn run_phase(&mut self, jobs: Vec<(usize, String)>) -> Vec<(usize, Result<String, String>)> {
        self.roll_day();
        let exhausted = self.budget_exhausted();
        let cap = self.context_cap;
        let runner: &dyn Runner = &*self.runner;
        let mut results = Vec::new();
        std::thread::scope(|sc| {
            let mut handles = Vec::new();
            for (i, st) in self.states.iter_mut().enumerate() {
                let Some((_, prompt)) = jobs.iter().find(|(j, _)| *j == i) else {
                    continue;
                };
                if exhausted {
                    results.push((
                        i,
                        Err("daily token budget reached; agent paused".to_string()),
                    ));
                    continue;
                }
                handles.push((
                    i,
                    sc.spawn(move || agent_turn(runner, &SPECS[i], st, prompt, cap)),
                ));
            }
            for (i, h) in handles {
                let r = h
                    .join()
                    .unwrap_or_else(|_| Err("agent thread panicked".into()));
                results.push((i, r));
            }
        });
        self.save();
        results.sort_by_key(|(i, _)| *i);
        results
    }

    pub fn run_cycle(&mut self, market_context: &Value, tools: &dyn CrewTools) -> CycleReport {
        let mut rep = CycleReport::default();
        let catalog = summarize_catalog(&tools.catalog());

        // Phase 1: researchers post ideas and request backtests.
        let jobs = (0..CHAIR)
            .map(|i| {
                let task = "PHASE 1 - RESEARCH. Post 1-3 concrete ideas for the current market. \
                    Request up to 3 backtests of catalog strategies to test them (strategy id, symbols, params, start, end). \
                    Leave orders empty this phase.";
                (i, self.prompt(i, task, market_context, &catalog))
            })
            .collect();
        for (i, res) in self.run_phase(jobs) {
            let Some(reply) = self.take_reply(i, res, None, &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for req in reply.backtests.into_iter().take(MAX_BACKTESTS_PER_AGENT) {
                let result = tools.backtest(req.clone());
                let text = backtest_summary(&req, &result);
                let p = self.board.append(
                    SPECS[i].id,
                    "backtest",
                    &text,
                    json!({"request": req, "result": result}),
                );
                rep.posts.push(p);
            }
        }

        // Phase 2: every agent proposes for its own account.
        let jobs = (0..SPECS.len())
            .map(|i| {
                let task = "PHASE 2 - PROPOSE. Using the board and backtest results, propose 0-2 orders for YOUR paper account \
                    only (omit orders if nothing is compelling). Each order needs a rationale.";
                (i, self.prompt(i, task, market_context, &catalog))
            })
            .collect();
        let mut proposed: Vec<(usize, OrderRequest)> = Vec::new();
        for (i, res) in self.run_phase(jobs) {
            let Some(reply) = self.take_reply(i, res, None, &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for o in reply.orders {
                let p = self.board.append(
                    SPECS[i].id,
                    "proposal",
                    &format!("{}: {}", SPECS[i].name, clip(&o.rationale, 300)),
                    serde_json::to_value(&o).unwrap_or(Value::Null),
                );
                rep.posts.push(p);
                proposed.push((i, o));
            }
        }
        rep.proposals
            .extend(proposed.iter().map(|(_, o)| o.clone()));

        // Phase 3: chair reads the votes and proposes for the ensemble account.
        let summary: Vec<Value> = proposed
            .iter()
            .map(|(i, o)| json!({"agent": SPECS[*i].id, "name": SPECS[*i].name, "order": o}))
            .collect();
        let task = format!(
            "PHASE 3 - ENSEMBLE. Below are this cycle's agent proposals. Post a vote or verdict on each, \
             then propose 0-2 orders for the shared ensemble account: only trades with real agreement or strong \
             evidence, sized conservatively. Proposals: {}",
            clip(&Value::Array(summary).to_string(), 6000)
        );
        let prompt = self.prompt(CHAIR, &task, market_context, &catalog);
        for (i, res) in self.run_phase(vec![(CHAIR, prompt)]) {
            let Some(reply) = self.take_reply(i, res, Some("ensemble"), &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for o in reply.orders {
                let p = self.board.append(
                    SPECS[i].id,
                    "proposal",
                    &format!("ensemble: {}", clip(&o.rationale, 300)),
                    serde_json::to_value(&o).unwrap_or(Value::Null),
                );
                rep.posts.push(p);
                rep.proposals.push(o);
            }
        }
        rep
    }

    /// Append a post from outside the crew (e.g. the app reporting fills or risk rejects),
    /// so agents see the outcome of their proposals next turn.
    pub fn post(&mut self, author: &str, kind: &str, text: &str, data: Value) -> BlackboardPost {
        self.board.append(author, kind, text, data)
    }

    /// Path of the append-only blackboard file (readable while the crew is busy).
    pub fn blackboard_path(&self) -> PathBuf {
        self.state_dir.join("blackboard.jsonl")
    }

    /// One agent, one turn: it proposes orders for its own paper account. The single-agent
    /// path, used for quick trades and for proving the pipeline with one Haiku.
    pub fn run_solo(
        &mut self,
        agent_id: &str,
        task: &str,
        market_context: &Value,
        tools: &dyn CrewTools,
    ) -> CycleReport {
        let mut rep = CycleReport::default();
        let Some(idx) = SPECS.iter().position(|s| s.id == agent_id) else {
            rep.errors.push(format!("unknown agent {agent_id}"));
            return rep;
        };
        let catalog = summarize_catalog(&tools.catalog());
        let prompt = self.prompt(idx, task, market_context, &catalog);
        for (i, res) in self.run_phase(vec![(idx, prompt)]) {
            let Some(reply) = self.take_reply(i, res, None, &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for o in reply.orders {
                let p = self.board.append(
                    SPECS[i].id,
                    "proposal",
                    &format!("{}: {}", SPECS[i].name, clip(&o.rationale, 300)),
                    serde_json::to_value(&o).unwrap_or(Value::Null),
                );
                rep.posts.push(p);
                rep.proposals.push(o);
            }
        }
        rep
    }

    /// Parse a turn result into a validated reply; failures become error posts.
    /// `account` overrides the agent id as order account and source (ensemble orders).
    fn take_reply(
        &mut self,
        i: usize,
        res: Result<String, String>,
        account: Option<&str>,
        rep: &mut CycleReport,
    ) -> Option<AgentReply> {
        let account = account.unwrap_or(SPECS[i].id);
        let parsed = res.and_then(|text| parse_reply(&text, account, account));
        match parsed {
            Ok(mut r) => {
                for w in std::mem::take(&mut r.warnings) {
                    self.error(&format!("{}: {w}", SPECS[i].id), rep);
                }
                Some(r)
            }
            Err(e) => {
                self.error(&format!("{}: {e}", SPECS[i].id), rep);
                None
            }
        }
    }

    fn error(&mut self, msg: &str, rep: &mut CycleReport) {
        let p = self
            .board
            .append("system", "note", &format!("error: {msg}"), Value::Null);
        rep.posts.push(p);
        rep.errors.push(msg.to_string());
    }

    fn post_reply_posts(&mut self, i: usize, reply: &AgentReply, rep: &mut CycleReport) {
        for p in &reply.posts {
            let post = self
                .board
                .append(SPECS[i].id, &p.kind, &p.text, Value::Null);
            rep.posts.push(post);
        }
    }

    fn prompt(&self, i: usize, task: &str, ctx: &Value, catalog: &str) -> String {
        let id = SPECS[i].id;
        let mut ctx = ctx.clone();
        let accounts = ctx.as_object_mut().and_then(|m| m.remove("accounts"));
        let mut acct = vec![account_summary(accounts.as_ref(), id)];
        if i == CHAIR {
            acct.push(account_summary(accounts.as_ref(), "ensemble"));
        }
        let board: Vec<Value> = self
            .board
            .recent(BOARD_WINDOW)
            .iter()
            .map(|p| json!({"id": p.id, "author": p.author, "kind": p.kind, "text": clip(&p.text, 400)}))
            .collect();
        format!(
            "{task}\n\n== MARKET CONTEXT ==\n{ctx}\n\n== STRATEGY CATALOG ==\n{catalog}\n\n\
             == YOUR ACCOUNT ({id}) ==\n{acct}\n\n== BLACKBOARD (last {n}) ==\n{board}\n\n{CONTRACT_PROMPT}",
            ctx = clip(&ctx.to_string(), 8000),
            acct = acct.join("\n"),
            n = board.len(),
            board = Value::Array(board),
        )
    }
}

/// One agent turn with session resume, token accounting and rotation.
fn agent_turn(
    runner: &dyn Runner,
    spec: &AgentSpec,
    st: &mut AgentState,
    prompt: &str,
    cap: u64,
) -> Result<String, String> {
    let system = system_prompt(spec);
    let seed = if st.session_id.is_none() {
        st.pending_summary.clone()
    } else {
        None
    };
    // A fresh session (first turn or after a rotation) opens with the agent's skill file.
    let skill = if st.session_id.is_none() {
        crate::skills::preamble(spec.id)
    } else {
        String::new()
    };
    let full = match &seed {
        Some(s) => {
            format!("{skill}YOUR MEMORY FROM A PREVIOUS SESSION (summary):\n{s}\n\n{prompt}")
        }
        None => format!("{skill}{prompt}"),
    };

    let mut resume = st.session_id.clone();
    let turn = loop {
        let req = TurnRequest {
            prompt: full.clone(),
            system: system.clone(),
            resume: resume.clone(),
            ..Default::default()
        };
        let t = runner.run(&req);
        match t {
            Ok(t) if !t.is_error => break t,
            // A stale/unknown session id: start over once without --resume.
            _ if resume.is_some() => {
                resume = None;
                st.session_id = None;
                continue;
            }
            Ok(t) => {
                st.last_error = true;
                return Err(t.error.unwrap_or_else(|| "claude turn failed".into()));
            }
            Err(e) => {
                st.last_error = true;
                return Err(e);
            }
        }
    };

    st.last_error = false;
    st.session_id = turn.session_id.clone().or(st.session_id.take());
    st.context_tokens = turn.context_tokens;
    st.tokens_today += turn.usage.budget_tokens();
    st.last_message = clip(turn.text.trim(), 240);
    if seed.is_some() {
        st.pending_summary = None;
    }

    if st.context_tokens >= cap {
        rotate(runner, &system, st);
    }
    Ok(turn.text)
}

/// Ask for a <=300 word summary, then drop the session; the next turn starts fresh seeded with it.
fn rotate(runner: &dyn Runner, system: &str, st: &mut AgentState) {
    let ask = "Your context window is full and will be reset. Write a summary of at most 300 words of everything \
               you need to continue: strategies you favor, backtest findings, open positions/proposals, pending ideas. \
               Plain text only, no json block.";
    let summary = runner
        .run(&TurnRequest {
            prompt: ask.into(),
            system: system.into(),
            resume: st.session_id.clone(),
            ..Default::default()
        })
        .ok()
        .filter(|t| !t.is_error && !t.text.trim().is_empty())
        .map(|t| {
            st.tokens_today += t.usage.budget_tokens();
            t.text
        })
        // Summary turn failed: fall back to the last message so some memory survives.
        .unwrap_or_else(|| st.last_message.clone());
    st.pending_summary = Some(clip(summary.trim(), 3000));
    st.session_id = None;
    st.context_tokens = 0;
    st.rotations += 1;
}

fn account_summary(accounts: Option<&Value>, id: &str) -> String {
    let found = match accounts {
        Some(Value::Array(a)) => a.iter().find(|x| x["id"] == id).cloned(),
        Some(Value::Object(m)) => m.get(id).cloned(),
        _ => None,
    };
    match found {
        Some(a) => format!("{id}: {}", clip(&a.to_string(), 1500)),
        None => format!("{id}: (account summary not provided)"),
    }
}

fn summarize_catalog(c: &Value) -> String {
    let slim = match c {
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|it| match it.as_object() {
                    Some(m) => Value::Object(
                        m.iter()
                            .filter(|(k, _)| {
                                ["id", "name", "description", "params", "category", "kind"]
                                    .contains(&k.as_str())
                            })
                            .map(|(k, v)| (k.clone(), v.clone()))
                            .collect(),
                    ),
                    None => it.clone(),
                })
                .collect(),
        ),
        other => other.clone(),
    };
    clip(&slim.to_string(), 4000)
}

/// Truncate to `n` chars (char-boundary safe).
pub(crate) fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n).collect();
        t.push('…');
        t
    }
}

/// One readable line for a backtest result (the full JSON stays in the post's `data`).
/// Agents read this text on the board, so it is short and numeric.
pub fn backtest_summary(req: &Value, result: &Value) -> String {
    let strategy = req["strategy"].as_str().unwrap_or("?");
    let symbols = req["symbols"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    if let Some(e) = result["error"].as_str() {
        return format!("Backtest {strategy} [{symbols}] failed: {}", clip(e, 300));
    }
    let (m, b) = (&result["metrics"], &result["benchmark_metrics"]);
    let pct = |v: &Value| {
        v.as_f64()
            .map_or("n/a".into(), |x| format!("{:.1}%", x * 100.0))
    };
    let num = |v: &Value| v.as_f64().map_or("n/a".into(), |x| format!("{x:.2}"));
    format!(
        "Backtest {strategy} [{symbols}]: CAGR {} (B&H {}), Sharpe {} ({}), max DD {} ({}), Calmar {} ({}), {} trades, win {}",
        pct(&m["cagr"]),
        pct(&b["cagr"]),
        num(&m["sharpe"]),
        num(&b["sharpe"]),
        pct(&m["max_drawdown"]),
        pct(&b["max_drawdown"]),
        num(&m["calmar"]),
        num(&b["calmar"]),
        m["trades"].as_u64().map_or("n/a".into(), |t| t.to_string()),
        pct(&m["win_rate"]),
    )
}
