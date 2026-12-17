//! Beefmaster shared domain types. Every crate and the UI speak these.
//!
//! Conventions: times are Unix seconds (`i64`) unless the field says `_ms`.
//! Money is `f64` dollars. Option quantities are contracts (x100 multiplier).
//! Types shared with the UI derive `ts_rs::TS`; `cargo test` regenerates
//! `apps/desktop/src/lib/bindings`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Contract multiplier for US equity options.
pub const OPTION_MULTIPLIER: f64 = 100.0;

/// Default pools (paper accounts) of a new database: one per default agent plus the shared
/// ensemble pool. Users add, rename and delete pools; these are only the starting set.
pub const ACCOUNT_IDS: [&str; 6] = [
    "agent-1", "agent-2", "agent-3", "agent-4", "agent-5", "ensemble",
];

/// Starting paper cash for every account.
pub const STARTING_CASH: f64 = 100_000.0;

// ---------------------------------------------------------------- market data

/// One OHLCV bar. `adj_close` is split- and dividend-adjusted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Bar {
    pub t: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub volume: f64,
}

/// One headline from a news feed (RSS or Yahoo search). Read-only market context.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NewsItem {
    /// Stable id (hash of the link).
    pub id: String,
    pub title: String,
    /// Plain-text summary from the feed, possibly empty.
    pub summary: String,
    pub link: String,
    /// Publisher, e.g. "BBC World" or "Yahoo Finance".
    pub source: String,
    /// Unix seconds.
    pub published: i64,
    /// "markets" (financial feeds) or "world" (world and geopolitical feeds).
    pub kind: String,
    /// Related tickers when the feed gives them.
    pub tickers: Vec<String>,
    /// ISO 3166-1 numeric codes of countries the headline names, e.g. "840".
    pub countries: Vec<String>,
    /// 0 (routine) to 10 (critical), scored by rules from the text and how many sources
    /// carry the story (`bm_data::news::severity`); no model involved.
    pub severity: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct NewsFeed {
    /// Newest first.
    pub items: Vec<NewsItem>,
    pub fetched_at: i64,
    /// Feeds that failed this time, as "source: error".
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Quote {
    pub symbol: String,
    pub name: String,
    pub price: f64,
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub prev_close: f64,
    pub change_pct: f64,
    pub volume: f64,
    /// Market time of `price`.
    pub t: i64,
    /// Yahoo market state, e.g. "REGULAR", "PRE", "POST", "CLOSED".
    pub market_state: String,
    /// Market capitalization in dollars, when Yahoo reports one (not for indexes).
    #[serde(default)]
    pub market_cap: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OptionRight {
    Call,
    Put,
}

/// One listed option contract as quoted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OptionQuote {
    /// OCC symbol, e.g. "AAPL261218C00200000".
    pub symbol: String,
    pub underlying: String,
    pub right: OptionRight,
    pub strike: f64,
    pub expiry: i64,
    pub bid: f64,
    pub ask: f64,
    pub last: f64,
    /// Yahoo's implied volatility (decimal), may be 0 when missing.
    pub iv: f64,
    pub open_interest: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OptionChain {
    pub underlying: String,
    pub spot: f64,
    pub t: i64,
    /// All listed expiries.
    pub expiries: Vec<i64>,
    /// Expiry the calls/puts below belong to.
    pub expiry: i64,
    pub calls: Vec<OptionQuote>,
    pub puts: Vec<OptionQuote>,
}

// ---------------------------------------------------------------- trading

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[ts(export)]
pub enum Instrument {
    Stock {
        symbol: String,
    },
    Option {
        /// OCC symbol.
        symbol: String,
        underlying: String,
        right: OptionRight,
        strike: f64,
        expiry: i64,
    },
}

impl Instrument {
    /// The tradable symbol (ticker or OCC symbol).
    pub fn symbol(&self) -> &str {
        match self {
            Instrument::Stock { symbol } | Instrument::Option { symbol, .. } => symbol,
        }
    }
    pub fn underlying(&self) -> &str {
        match self {
            Instrument::Stock { symbol } => symbol,
            Instrument::Option { underlying, .. } => underlying,
        }
    }
    pub fn multiplier(&self) -> f64 {
        match self {
            Instrument::Stock { .. } => 1.0,
            Instrument::Option { .. } => OPTION_MULTIPLIER,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OrderLeg {
    pub instrument: Instrument,
    pub side: Side,
    /// Shares or contracts, always positive; `side` gives direction.
    pub qty: f64,
}

/// A request to trade. Multi-leg = one atomic order (spreads).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct OrderRequest {
    pub account: String,
    pub legs: Vec<OrderLeg>,
    /// Who sent it: "user", "agent-3", "ensemble".
    pub source: String,
    /// Why. Required for agent orders; shown in the journal.
    pub rationale: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum OrderStatus {
    Filled,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Order {
    pub id: String,
    pub at_ms: i64,
    pub request: OrderRequest,
    pub status: OrderStatus,
    /// Risk-engine or broker reasons when rejected.
    pub reject_reasons: Vec<String>,
    /// Per-leg fill price (per share / per contract premium), empty if rejected.
    pub fill_prices: Vec<f64>,
    /// Cash change to the account incl. commissions (negative = paid).
    pub net_cash: f64,
    pub commission: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Position {
    pub instrument: Instrument,
    /// Signed: negative only for short option legs of a defined-risk spread.
    pub qty: f64,
    pub avg_price: f64,
    pub mark: f64,
    pub market_value: f64,
    pub unrealized: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Account {
    pub id: String,
    pub label: String,
    pub cash: f64,
    pub equity: f64,
    pub starting_cash: f64,
    /// Equity at the start of the current trading day (daily-loss limit).
    pub day_start_equity: f64,
    pub realized: f64,
    pub positions: Vec<Position>,
    /// True after a daily-loss halt or the kill switch.
    pub halted: bool,
}

// ---------------------------------------------------------------- journal

/// Append-only journal row. Everything that happens is one of these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct JournalEntry {
    pub id: i64,
    pub at_ms: i64,
    /// "order", "reject", "kill_switch", "agent", "backtest", "blackboard", "system".
    pub kind: String,
    pub account: Option<String>,
    pub summary: String,
    pub data: serde_json::Value,
}

// ---------------------------------------------------------------- agents

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum AgentStatus {
    Idle,
    Thinking,
    Paused,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentInfo {
    /// "agent-N", never reused.
    pub id: String,
    pub name: String,
    /// Role in the crew, e.g. "momentum researcher", "options strategist".
    pub role: String,
    pub focus: String,
    /// Pool (paper account id) its orders go to; several agents may share one.
    pub pool: String,
    /// Species id from the UI's animal catalog; empty = the default for the id.
    pub animal: String,
    /// Color overrides `[body, belly]` (`#rrggbb`); empty = the species colors.
    pub colors: Vec<String>,
    /// Runs the ensemble vote into the ensemble pool.
    pub chair: bool,
    /// Blend id the agent follows; empty = none.
    pub blend: String,
    pub model: String,
    pub status: AgentStatus,
    /// Tokens in the current context window (rotates at `context_cap`).
    pub context_tokens: u64,
    /// This agent's context limit: past it the session is summarized and restarted.
    pub context_cap: u64,
    /// Tokens spent today across rotations (daily budget).
    pub tokens_today: u64,
    pub rotations: u32,
    pub last_message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlackboardPost {
    pub id: i64,
    pub at_ms: i64,
    pub author: String,
    /// "idea", "backtest", "proposal", "vote", "verdict", "note".
    pub kind: String,
    pub text: String,
    pub data: serde_json::Value,
}

// -------------------------------------------------------------- research dump

/// One research report in the app's Research dump (`docs/research-dump/index.json`): the
/// rounds' findings, kept in the app instead of as GitHub issues.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResearchDumpEntry {
    /// Stable id, also the file stem, e.g. `round-22` or `round-18-a`.
    pub id: String,
    pub title: String,
    /// Research rounds covered, e.g. `22` or `1-11`.
    pub rounds: String,
    /// `YYYY-MM-DD` the report was written.
    pub date: String,
    /// Where it was first published, e.g. `GitHub issue #5`, or `research dump`.
    pub source: String,
    /// The original web address, when it had one (shown, never opened by the app).
    #[serde(default)]
    pub url: String,
    /// Markdown file name inside `docs/research-dump`.
    pub file: String,
}

/// A chart a research report embeds: its path in the report (`img/<hash>.svg`) and the SVG.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResearchDumpImage {
    pub path: String,
    pub svg: String,
}

/// A research report's full text (markdown: headings, lists, tables, code, images) and the
/// charts it embeds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ResearchDumpDoc {
    pub entry: ResearchDumpEntry,
    pub markdown: String,
    pub images: Vec<ResearchDumpImage>,
}

// --------------------------------------------------------------- survivorship

/// How much a backtest on today's S&P 500 list flatters itself: the members on a start date
/// (point-in-time, from github.com/fja05680/sp500) against the latest list in the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SurvivorshipSummary {
    /// The start date, `YYYY-MM-DD`.
    pub date: String,
    /// The membership file's first and last change dates.
    pub file_first: String,
    pub file_last: String,
    /// Members on `date` and on `file_last`.
    pub start_count: u32,
    pub today_count: u32,
    /// Today's members that were not members on `date` (held with hindsight by a
    /// today's-list backtest).
    pub joined_since: Vec<String>,
    /// `date` members no longer in the index (never held by a today's-list backtest).
    pub left_since: Vec<String>,
    /// Price status of the `date` members: full history over the window, partial (starts late
    /// or stops early), no data from any source, not checked.
    pub prices_full: u32,
    pub prices_partial: u32,
    pub prices_no_data: u32,
    pub prices_unchecked: u32,
    /// How prices were checked, e.g. `disk cache only`.
    pub prices_checked: String,
    /// Where the membership table came from this time: `cache`, `download` or `stale cache`.
    pub origin: String,
    /// Data attribution to show beside the numbers.
    pub attribution: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instrument_roundtrip_and_multiplier() {
        let i = Instrument::Option {
            symbol: "SPY261218C00600000".into(),
            underlying: "SPY".into(),
            right: OptionRight::Call,
            strike: 600.0,
            expiry: 1_797_552_000,
        };
        let s = serde_json::to_string(&i).unwrap();
        assert!(s.contains("\"kind\":\"option\""));
        let back: Instrument = serde_json::from_str(&s).unwrap();
        assert_eq!(back, i);
        assert_eq!(back.multiplier(), 100.0);
        assert_eq!(back.underlying(), "SPY");
    }
}
