//! The trading crew: a user-editable roster (names, roles, pools, looks), token accounting,
//! rotation, budget and the 3-phase cycle. Agents trade in pools (paper accounts); several
//! agents may share one pool. The chair runs the ensemble vote into the ensemble pool.

use std::path::PathBuf;

use bm_core::{AgentInfo, AgentStatus, BlackboardPost, OrderRequest};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use crate::blackboard::Blackboard;
use crate::contract::{parse_reply, AgentReply, CONTRACT_PROMPT};
use crate::runner::{CliRunner, Runner, TurnRequest};

pub const CONTEXT_CAP: u64 = 50_000;
/// Range a custom per-agent context limit may take (0 = the crew default).
pub const CONTEXT_CAP_MIN: u64 = 10_000;
pub const CONTEXT_CAP_MAX: u64 = 1_000_000;

/// Check a custom context limit: 0 (default) or within `CONTEXT_CAP_MIN..=CONTEXT_CAP_MAX`.
pub fn valid_context_cap(t: u64) -> Result<u64, String> {
    if t == 0 || (CONTEXT_CAP_MIN..=CONTEXT_CAP_MAX).contains(&t) {
        Ok(t)
    } else {
        Err(format!(
            "context limit must be between {}K and {}K tokens (or 0 for the default)",
            CONTEXT_CAP_MIN / 1000,
            CONTEXT_CAP_MAX / 1000
        ))
    }
}
pub const DEFAULT_DAILY_BUDGET: u64 = 400_000;
const BOARD_WINDOW: usize = 20;
const MAX_BACKTESTS_PER_AGENT: usize = 3;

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

/// One trading agent of the roster (`<state_dir>/roster.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentSpec {
    pub id: String,
    pub name: String,
    pub role: String,
    pub focus: String,
    /// Pool (paper account id) its orders go to.
    pub pool: String,
    /// Species id from the UI's animal catalog; empty = the UI default for the id.
    pub animal: String,
    /// Color overrides `[body, belly]` as `#rrggbb`; empty = the species colors.
    pub colors: Vec<String>,
    /// The chair also runs the ensemble vote (phase 3). At most one.
    pub chair: bool,
    /// Blend id the agent follows; empty = its own judgment.
    pub blend: String,
    /// Context limit in tokens; 0 = the crew default (`CONTEXT_CAP`).
    pub context_cap: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Roster {
    agents: Vec<AgentSpec>,
    /// Pool the chair's ensemble orders go to.
    ensemble_pool: String,
    /// Next `agent-N` number; ids are never reused, so old posts keep their author.
    next_id: u32,
}

/// Fields of a new agent or of an edit; `None` keeps the current value.
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct RosterPatch {
    pub name: Option<String>,
    pub role: Option<String>,
    pub focus: Option<String>,
    pub pool: Option<String>,
    pub animal: Option<String>,
    pub colors: Option<Vec<String>>,
    pub chair: Option<bool>,
    /// Blend id to follow; empty string = none.
    pub blend: Option<String>,
    /// Context limit in tokens; 0 = the crew default.
    pub context_cap: Option<u64>,
}

/// Role presets for new agents: (role, focus).
pub const ROLE_PRESETS: [(&str, &str); 5] = [
    ("momentum and trend researcher", "trend following, breakouts, relative strength, moving-average systems"),
    ("mean-reversion researcher", "oversold/overbought setups, RSI and Bollinger reversion, pairs and spreads"),
    ("options strategist", "defined-risk option structures: verticals, iron condors, covered calls, volatility premium"),
    ("macro and regime analyst", "volatility regime, rates, breadth, sector rotation; says which strategies suit the regime"),
    ("risk-minded chair", "sizing, drawdown control and skepticism; weighs the other agents and runs the ensemble pool"),
];

fn default_roster() -> Roster {
    let names = ["Mo", "Rev", "Vega", "Maya", "Chair"];
    let animals = ["fox", "rabbit", "octopus", "turtle", "bear"];
    Roster {
        agents: (0..5)
            .map(|i| AgentSpec {
                id: format!("agent-{}", i + 1),
                name: names[i].into(),
                role: ROLE_PRESETS[i].0.into(),
                focus: ROLE_PRESETS[i].1.into(),
                pool: format!("agent-{}", i + 1),
                animal: animals[i].into(),
                colors: vec![],
                chair: i == 4,
                blend: String::new(),
                context_cap: 0,
            })
            .collect(),
        ensemble_pool: "ensemble".into(),
        next_id: 6,
    }
}

/// (name, role) of a default trading agent (tests and fallbacks).
pub(crate) fn spec_persona(id: &str) -> Option<(String, String)> {
    default_roster()
        .agents
        .into_iter()
        .find(|s| s.id == id)
        .map(|s| (s.name, s.role))
}

fn valid_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())
}

/// Single-line, shell-safe system prompt (no quotes or cmd metacharacters).
fn system_prompt(s: &AgentSpec, crew_size: usize) -> String {
    format!(
        "You are {name}, the {role} on a {crew_size}-agent paper-trading research crew. Focus: {focus}. \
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
    roster: Roster,
    /// Parallel to `roster.agents`.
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
        let roster: Roster = std::fs::read_to_string(state_dir.join("roster.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_else(default_roster);
        let mut saved: std::collections::HashMap<String, AgentState> =
            std::fs::read_to_string(state_dir.join("agents.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();
        let states = roster
            .agents
            .iter()
            .map(|s| saved.remove(&s.id).unwrap_or_default())
            .collect();
        let board = Blackboard::open(state_dir.join("blackboard.jsonl"));
        Self {
            state_dir,
            runner,
            roster,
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
        self.roster
            .agents
            .iter()
            .zip(&self.states)
            .map(|(s, st)| AgentInfo {
                id: s.id.clone(),
                name: s.name.clone(),
                role: s.role.clone(),
                focus: s.focus.clone(),
                pool: s.pool.clone(),
                animal: s.animal.clone(),
                colors: s.colors.clone(),
                chair: s.chair,
                blend: s.blend.clone(),
                model: "haiku".into(),
                status: if paused {
                    AgentStatus::Paused
                } else if st.last_error {
                    AgentStatus::Error
                } else {
                    AgentStatus::Idle
                },
                context_tokens: st.context_tokens,
                context_cap: Self::cap_of(s, self.context_cap),
                tokens_today: self.tokens_today_of(st),
                rotations: st.rotations,
                last_message: st.last_message.clone(),
            })
            .collect()
    }

    pub fn blackboard(&self, limit: usize) -> Vec<BlackboardPost> {
        self.board.recent(limit)
    }

    pub fn ensemble_pool(&self) -> &str {
        &self.roster.ensemble_pool
    }

    pub fn set_ensemble_pool(&mut self, pool: &str) {
        self.roster.ensemble_pool = pool.into();
        self.save_roster();
    }

    /// Validate and apply a patch to a spec (shared by add and update).
    fn apply(s: &mut AgentSpec, p: RosterPatch) -> Result<(), String> {
        if let Some(n) = p.name {
            let n = n.trim();
            if n.is_empty() || n.chars().count() > 30 {
                return Err("name must be 1 to 30 characters".into());
            }
            s.name = n.into();
        }
        if let Some(r) = p.role {
            let r = r.trim();
            if r.is_empty() || r.chars().count() > 80 {
                return Err("role must be 1 to 80 characters".into());
            }
            s.role = r.into();
        }
        if let Some(f) = p.focus {
            if f.chars().count() > 300 {
                return Err("focus must be at most 300 characters".into());
            }
            s.focus = f.trim().into();
        }
        if let Some(pool) = p.pool {
            if pool.trim().is_empty() {
                return Err("pick a pool".into());
            }
            s.pool = pool.trim().into();
        }
        if let Some(a) = p.animal {
            if a.chars().count() > 40 {
                return Err("animal id too long".into());
            }
            s.animal = a;
        }
        if let Some(c) = p.colors {
            if c.len() > 2 || !c.iter().all(|x| valid_color(x)) {
                return Err("colors must be up to two #rrggbb values".into());
            }
            s.colors = c;
        }
        if let Some(b) = p.blend {
            if b.chars().count() > 60 {
                return Err("blend id too long".into());
            }
            s.blend = b.trim().into();
        }
        if let Some(c) = p.chair {
            s.chair = c;
        }
        if let Some(t) = p.context_cap {
            s.context_cap = valid_context_cap(t)?;
        }
        Ok(())
    }

    /// The agent's own limit, or the crew default.
    fn cap_of(s: &AgentSpec, default: u64) -> u64 {
        if s.context_cap > 0 {
            s.context_cap
        } else {
            default
        }
    }

    /// Start the agent's trading session over. Its skill file is untouched and opens the next
    /// session as always. `keep_summary`: first ask the agent for a short summary that seeds the
    /// next session (one turn); otherwise forget the session and any carried summary.
    pub fn reset_context(&mut self, id: &str, keep_summary: bool) -> Result<AgentInfo, String> {
        let i = self.index(id)?;
        let st = &mut self.states[i];
        if keep_summary {
            if st.session_id.is_some() {
                let system = system_prompt(&self.roster.agents[i], self.roster.agents.len());
                rotate(&*self.runner, &system, st);
            }
        } else {
            st.session_id = None;
            st.pending_summary = None;
            st.context_tokens = 0;
        }
        st.context_tokens = 0;
        self.save();
        Ok(self.agents().swap_remove(i))
    }

    /// Add an agent. Name and pool are required; role and focus default to the first preset.
    pub fn add_agent(&mut self, p: RosterPatch) -> Result<AgentInfo, String> {
        if p.name.is_none() || p.pool.is_none() {
            return Err("a new agent needs a name and a pool".into());
        }
        let n = self.roster.next_id.max(1);
        let mut s = AgentSpec {
            id: format!("agent-{n}"),
            role: ROLE_PRESETS[0].0.into(),
            focus: ROLE_PRESETS[0].1.into(),
            ..Default::default()
        };
        Self::apply(&mut s, p)?;
        if s.chair {
            self.roster.agents.iter_mut().for_each(|a| a.chair = false);
        }
        self.roster.next_id = n + 1;
        self.roster.agents.push(s);
        self.states.push(AgentState::default());
        self.save_roster();
        self.save();
        Ok(self.agents().pop().expect("just added"))
    }

    pub fn update_agent(&mut self, id: &str, p: RosterPatch) -> Result<AgentInfo, String> {
        let i = self.index(id)?;
        let mut s = self.roster.agents[i].clone();
        let chair = p.chair == Some(true);
        Self::apply(&mut s, p)?;
        if chair {
            self.roster.agents.iter_mut().for_each(|a| a.chair = false);
        }
        // A changed role or focus changes the system prompt: start a fresh session.
        if s.role != self.roster.agents[i].role || s.focus != self.roster.agents[i].focus {
            self.states[i].session_id = None;
        }
        self.roster.agents[i] = s;
        self.save_roster();
        self.save();
        Ok(self.agents().swap_remove(i))
    }

    /// Remove an agent from the roster. Its posts stay on the blackboard; its pool stays.
    pub fn delete_agent(&mut self, id: &str) -> Result<(), String> {
        let i = self.index(id)?;
        self.roster.agents.remove(i);
        self.states.remove(i);
        self.save_roster();
        self.save();
        Ok(())
    }

    /// Move every agent (and the ensemble) out of a deleted pool. Returns who moved.
    pub fn reassign_pool(&mut self, from: &str, to: &str) -> Vec<String> {
        let mut moved = Vec::new();
        for a in &mut self.roster.agents {
            if a.pool == from {
                a.pool = to.into();
                moved.push(a.name.clone());
            }
        }
        if self.roster.ensemble_pool == from {
            self.roster.ensemble_pool = to.into();
        }
        self.save_roster();
        moved
    }

    fn index(&self, id: &str) -> Result<usize, String> {
        self.roster
            .agents
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| format!("unknown agent {id}"))
    }

    fn chair(&self) -> Option<usize> {
        self.roster.agents.iter().position(|s| s.chair)
    }

    fn save_roster(&self) {
        if let Ok(j) = serde_json::to_string_pretty(&self.roster) {
            let _ = std::fs::write(self.state_dir.join("roster.json"), j);
        }
    }

    fn save(&self) {
        let map: std::collections::BTreeMap<&str, &AgentState> = self
            .roster
            .agents
            .iter()
            .map(|s| s.id.as_str())
            .zip(&self.states)
            .collect();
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
        let specs = &self.roster.agents;
        let size = specs.len();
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
                    sc.spawn(move || {
                        agent_turn(
                            runner,
                            &specs[i],
                            size,
                            st,
                            prompt,
                            Self::cap_of(&specs[i], cap),
                        )
                    }),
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

        let chair = self.chair();
        // Phase 1: researchers (everyone but the chair) post ideas and request backtests.
        let jobs = (0..self.roster.agents.len())
            .filter(|i| Some(*i) != chair)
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
                    &self.roster.agents[i].id,
                    "backtest",
                    &text,
                    json!({"request": req, "result": result}),
                );
                rep.posts.push(p);
            }
        }

        // Phase 2: every agent proposes for its pool.
        let jobs = (0..self.roster.agents.len())
            .map(|i| {
                let task = "PHASE 2 - PROPOSE. Using the board and backtest results, propose 0-2 orders for YOUR pool \
                    only (omit orders if nothing is compelling; other agents may share the pool, so size modestly). \
                    Each order needs a rationale.";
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
                let a = &self.roster.agents[i];
                let p = self.board.append(
                    &a.id,
                    "proposal",
                    &format!("{}: {}", a.name, clip(&o.rationale, 300)),
                    serde_json::to_value(&o).unwrap_or(Value::Null),
                );
                rep.posts.push(p);
                proposed.push((i, o));
            }
        }
        rep.proposals
            .extend(proposed.iter().map(|(_, o)| o.clone()));

        // Phase 3: the chair reads the votes and proposes for the ensemble pool.
        let Some(chair) = chair else {
            return rep;
        };
        let summary: Vec<Value> = proposed
            .iter()
            .map(|(i, o)| {
                let a = &self.roster.agents[*i];
                json!({"agent": a.id, "name": a.name, "pool": a.pool, "order": o})
            })
            .collect();
        let task = format!(
            "PHASE 3 - ENSEMBLE. Below are this cycle's agent proposals. Post a vote or verdict on each, \
             then propose 0-2 orders for the shared ensemble pool: only trades with real agreement or strong \
             evidence, sized conservatively. Proposals: {}",
            clip(&Value::Array(summary).to_string(), 6000)
        );
        let prompt = self.prompt(chair, &task, market_context, &catalog);
        let ensemble = self.roster.ensemble_pool.clone();
        for (i, res) in self.run_phase(vec![(chair, prompt)]) {
            let Some(reply) = self.take_reply(i, res, Some(&ensemble), &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for o in reply.orders {
                let p = self.board.append(
                    &self.roster.agents[i].id,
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
        let idx = match self.index(agent_id) {
            Ok(i) => i,
            Err(e) => {
                rep.errors.push(e);
                return rep;
            }
        };
        let catalog = summarize_catalog(&tools.catalog());
        let prompt = self.prompt(idx, task, market_context, &catalog);
        for (i, res) in self.run_phase(vec![(idx, prompt)]) {
            let Some(reply) = self.take_reply(i, res, None, &mut rep) else {
                continue;
            };
            self.post_reply_posts(i, &reply, &mut rep);
            for o in reply.orders {
                let a = &self.roster.agents[i];
                let p = self.board.append(
                    &a.id,
                    "proposal",
                    &format!("{}: {}", a.name, clip(&o.rationale, 300)),
                    serde_json::to_value(&o).unwrap_or(Value::Null),
                );
                rep.posts.push(p);
                rep.proposals.push(o);
            }
        }
        rep
    }

    /// Parse a turn result into a validated reply; failures become error posts. Orders go to
    /// the agent's pool unless `account` overrides it (ensemble orders); the source is the agent.
    fn take_reply(
        &mut self,
        i: usize,
        res: Result<String, String>,
        account: Option<&str>,
        rep: &mut CycleReport,
    ) -> Option<AgentReply> {
        let a = self.roster.agents[i].clone();
        let account = account.unwrap_or(&a.pool);
        let parsed = res.and_then(|text| parse_reply(&text, account, &a.id));
        match parsed {
            Ok(mut r) => {
                for w in std::mem::take(&mut r.warnings) {
                    self.error(&format!("{}: {w}", a.id), rep);
                }
                Some(r)
            }
            Err(e) => {
                self.error(&format!("{}: {e}", a.id), rep);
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
                .append(&self.roster.agents[i].id, &p.kind, &p.text, Value::Null);
            rep.posts.push(post);
        }
    }

    fn prompt(&self, i: usize, task: &str, ctx: &Value, catalog: &str) -> String {
        let me = &self.roster.agents[i];
        let id = me.pool.as_str();
        let mut ctx = ctx.clone();
        let accounts = ctx.as_object_mut().and_then(|m| m.remove("accounts"));
        // Briefs of the blends agents follow, keyed by agent id (bm-app `blend_briefs`).
        let blends = ctx.as_object_mut().and_then(|m| m.remove("blends"));
        let blend = blends
            .as_ref()
            .and_then(|b| b.get(&me.id))
            .and_then(Value::as_str)
            .map(|b| {
                format!(
                    "\n\n== YOUR BLEND ==\nYou follow this blend. Propose orders for your pool that carry \
                     out its decision for each symbol; at PROMPT nodes apply the instruction with your own \
                     judgment, and say in your rationale which node you followed.\n{}",
                    clip(b, 6000)
                )
            })
            .unwrap_or_default();
        let mates: Vec<&str> = self
            .roster
            .agents
            .iter()
            .filter(|a| a.pool == me.pool && a.id != me.id)
            .map(|a| a.name.as_str())
            .collect();
        let mut acct = vec![account_summary(accounts.as_ref(), id)];
        if !mates.is_empty() {
            acct.push(format!("Shared with: {}", mates.join(", ")));
        }
        if me.chair {
            acct.push(format!(
                "Ensemble pool: {}",
                account_summary(accounts.as_ref(), &self.roster.ensemble_pool)
            ));
        }
        let board: Vec<Value> = self
            .board
            .recent(BOARD_WINDOW)
            .iter()
            .map(|p| json!({"id": p.id, "author": p.author, "kind": p.kind, "text": clip(&p.text, 400)}))
            .collect();
        format!(
            "{task}\n\n== MARKET CONTEXT ==\n{ctx}\n\n== STRATEGY CATALOG ==\n{catalog}\n\n\
             == YOUR POOL ({id}) ==\n{acct}{blend}\n\n== BLACKBOARD (last {n}) ==\n{board}\n\n{CONTRACT_PROMPT}",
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
    crew_size: usize,
    st: &mut AgentState,
    prompt: &str,
    cap: u64,
) -> Result<String, String> {
    let system = system_prompt(spec, crew_size);
    let seed = if st.session_id.is_none() {
        st.pending_summary.clone()
    } else {
        None
    };
    // A fresh session (first turn or after a rotation) opens with the agent's skill file.
    let skill = if st.session_id.is_none() {
        crate::skills::preamble(&spec.id)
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
                let e = t.error.unwrap_or_else(|| "claude turn failed".into());
                st.last_error = true;
                st.last_message = clip(&format!("error: {e}"), 240);
                return Err(e);
            }
            Err(e) => {
                st.last_error = true;
                st.last_message = clip(&format!("error: {e}"), 240);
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
