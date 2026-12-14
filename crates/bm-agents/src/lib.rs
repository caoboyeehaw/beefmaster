//! Beefmaster agent crew: drives five Claude Haiku agents through the user's own
//! logged-in `claude` CLI. Never `--bare`, never touches login. Paper trading only:
//! the crew returns `OrderRequest` proposals; the app decides what to do with them.
//!
//! The market context handed to [`Crew::run_cycle`] may carry `"accounts"`
//! (array of `Account` or map id → account); each agent is shown only its own.

mod blackboard;
pub mod chat;
mod contract;
mod crew;
mod doc;
mod pdf;
mod research;
mod runner;
mod sheet;
mod skills;
mod stream;

pub use blackboard::Blackboard;
pub use contract::{parse_reply, AgentPost, AgentReply, CONTRACT_PROMPT};
pub use crew::{
    backtest_summary, AgentSpec, Crew, CrewTools, CycleReport, RosterPatch, CONTEXT_CAP,
    DEFAULT_DAILY_BUDGET, ROLE_PRESETS,
};
pub use doc::{
    ratings, valid_id, viability, DocMetrics, DocSource, DocSummary, Library, ResearchDoc,
};
pub use research::{
    auto_goal, goal_allows_puts, oos_collapse, oos_score, AgentPatch, Limits, LogLine, PhaseSecs,
    ResearchAgent, ResearchCrew, ResearchTools, RoundStatus, AUTO_GOALS, BLEND, BLEND_SEARCH,
    BLEND_WALK_FORWARD, EFFORTS, MAX_STRESS_SEEDS, MAX_SWEEP_CONFIGS, MAX_SWEEP_STRATEGIES,
    MAX_TEAM, MODELS, RESEARCH_CONTEXT, STRESS, SWEEP, TEAM_ROLES,
};
pub use runner::{CliRunner, Runner, TurnRequest};
pub use sheet::render_pdf;
pub use skills::{skill, specialties};
pub use stream::{parse_stream, TurnOutput, Usage};
