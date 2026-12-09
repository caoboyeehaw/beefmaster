//! Beefmaster agent crew: drives five Claude Haiku agents through the user's own
//! logged-in `claude` CLI. Never `--bare`, never touches login. Paper trading only:
//! the crew returns `OrderRequest` proposals; the app decides what to do with them.
//!
//! The market context handed to [`Crew::run_cycle`] may carry `"accounts"`
//! (array of `Account` or map id → account); each agent is shown only its own.

mod blackboard;
mod contract;
mod crew;
mod runner;
mod stream;

pub use blackboard::Blackboard;
pub use contract::{parse_reply, AgentPost, AgentReply, CONTRACT_PROMPT};
pub use crew::{backtest_summary, Crew, CrewTools, CycleReport, CONTEXT_CAP, DEFAULT_DAILY_BUDGET};
pub use runner::{CliRunner, Runner, TurnRequest};
pub use stream::{parse_stream, TurnOutput, Usage};
