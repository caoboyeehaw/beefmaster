// Wire types for bm-app commands. Mirrors crates/bm-core ts-rs bindings, but timestamps are
// `number` (JSON has no bigint; ts-rs emits `bigint` for i64/u64). Types for crates that have
// no exported bindings yet are guesses documented in the hand-over note; switch to
// ./bindings/* where they appear.

export type Side = "buy" | "sell";
export type OptionRight = "call" | "put";
export type OrderStatus = "filled" | "rejected";
export type AgentStatus = "idle" | "thinking" | "paused" | "error";

export type Instrument =
  | { kind: "stock"; symbol: string }
  | { kind: "option"; symbol: string; underlying: string; right: OptionRight; strike: number; expiry: number };

export interface Position {
  instrument: Instrument;
  qty: number;
  avg_price: number;
  mark: number;
  market_value: number;
  unrealized: number;
}
export interface Account {
  id: string;
  label: string;
  cash: number;
  equity: number;
  starting_cash: number;
  day_start_equity: number;
  realized: number;
  positions: Position[];
  halted: boolean;
}
export interface OrderLeg { instrument: Instrument; side: Side; qty: number }
export interface OrderRequest { account: string; legs: OrderLeg[]; source: string; rationale: string }
export interface Order {
  id: string;
  at_ms: number;
  request: OrderRequest;
  status: OrderStatus;
  reject_reasons: string[];
  fill_prices: number[];
  net_cash: number;
  commission: number;
}
export interface JournalEntry { id: number; at_ms: number; kind: string; account: string | null; summary: string; data: unknown }
export interface Bar { t: number; open: number; high: number; low: number; close: number; adj_close: number; volume: number }
export interface Quote {
  symbol: string; name: string; price: number; bid: number | null; ask: number | null;
  prev_close: number; change_pct: number; volume: number; t: number; market_state: string;
}
export interface OptionQuote {
  symbol: string; underlying: string; right: OptionRight; strike: number; expiry: number;
  bid: number; ask: number; last: number; iv: number; open_interest: number; volume: number;
}
export interface OptionChain {
  underlying: string; spot: number; t: number; expiries: number[]; expiry: number;
  calls: OptionQuote[]; puts: OptionQuote[];
}
export interface AgentInfo {
  id: string; name: string; role: string; model: string; status: AgentStatus;
  context_tokens: number; tokens_today: number; rotations: number; last_message: string;
  /** Effective context limit in tokens (its own, else the crew default). */
  context_cap: number;
  /** Pool (paper account id) its orders go to; several agents may share one. */
  focus: string; pool: string; animal: string; colors: string[]; chair: boolean;
  /** Blend id the agent follows; empty = its own judgment. */
  blend: string;
  /** Not in bm-core yet; UI falls back to DEFAULT_TOKEN_BUDGET. */
  token_budget?: number;
}
export interface BlackboardPost { id: number; at_ms: number; author: string; kind: string; text: string; data: unknown }
export interface CycleReport { proposals: OrderRequest[]; posts: BlackboardPost[]; errors: string[] }

// bm-options
export interface Greeks { price: number; delta: number; gamma: number; theta: number; vega: number; rho: number }
export interface PricingInput {
  spot: number; strike: number; t_years: number; rate: number; div_yield: number; vol: number;
  right: OptionRight; style: "european" | "american";
}
export interface OptLeg { right: OptionRight | null; strike: number; expiry_days: number; qty: number; premium: number; vol: number }
export interface RiskProfile {
  spots: number[]; pl_expiry: number[]; pl_today: number[];
  max_profit: number | null; max_loss: number | null; breakevens: number[]; pop: number; net_greeks: Greeks;
}

// bm-backtest (mirrors ./bindings, with i64 timestamps as number)
export interface ParamSpec { key: string; label: string; default: number; min: number; max: number }
export interface StrategyInfo {
  id: string; name: string; category: "equity" | "options"; citation: string; description: string;
  params: ParamSpec[]; required_symbols: string[]; optional_symbols: string[];
  min_symbols: number; max_symbols: number; synthetic_options: boolean;
}
export type { RiskControls } from "./bindings/RiskControls";
import type { RiskControls } from "./bindings/RiskControls";
import type { Analytics } from "./bindings/Analytics";
export type { Analytics } from "./bindings/Analytics";
export interface BacktestRequest {
  strategy: string; params: Record<string, number>; symbols: string[];
  start: number | null; end: number | null; initial_cash: number;
  /** Delta/DTE/VIX option spreads, SPY vol by tenor, BEY cash yield; absent or false = off. */
  realistic_option_costs?: boolean;
  /** With realistic_option_costs: share of the quote's width paid (0.5 mid to 1); null = by leg count. */
  option_fill_fraction?: number | null;
  risk?: RiskControls;
  /** Square-root market impact coefficient on stock fills; 0 or absent = off. */
  impact?: number;
}
export interface Metrics {
  total_return: number; cagr: number; vol: number; sharpe: number;
  /** Annualised standard error of `sharpe`; absent on runs saved before it existed. */
  sharpe_se?: number | null; sortino: number; max_drawdown: number;
  calmar: number; win_rate: number | null; profit_factor: number | null; exposure: number; trades: number;
}
export interface TradeRecord { symbol: string; label: string; entry_t: number; exit_t: number; pnl: number; ret: number; open: boolean }
export interface BacktestResult {
  strategy: string; name: string; symbols: string[]; benchmark_symbol: string; synthetic_option_prices: boolean;
  t: number[]; equity: number[]; benchmark: number[]; drawdown: number[];
  /** The traded symbols bought and held (equal weight); empty when they are the benchmark. */
  hold?: number[];
  metrics: Metrics; benchmark_metrics: Metrics; trades: TradeRecord[]; notes: string[];
  analytics: Analytics;
  /** Allocating blends: how many independent bets the split held (correlated strategies count as one). */
  effective_bets?: number | null;
}

export interface SchedulerStatus {
  enabled: boolean; running: boolean; market_open: boolean;
  next_run_ms?: number | null; last_run_ms?: number | null; cycle_minutes?: number;
}

/** One leg of the option strategy being built in Analyze/Trade. qty signed: + long, - short. */
export interface TicketLeg {
  kind: "stock" | "option";
  right?: OptionRight;
  strike: number;
  expiry: number; // unix seconds; 0 for stock
  qty: number;
  premium: number; // per share, fill estimate
  iv: number;
  symbol: string; // OCC or ticker
}

// bm-agents research crew (mirrors ./bindings, with u64/i64 as number)
export interface ResearchAgent {
  id: string; name: string; role: string; lead: boolean; enabled: boolean;
  model: string; effort: string; status: string; last_message: string; last_error: string;
  last_run_at: number | null; round_tokens: number;
  /** Context the model read on its latest turn; lifetime totals across rounds. */
  context_tokens: number; total_tokens: number; turns: number;
  /** Own context limit in tokens; 0 = default (200K). */
  context_cap: number;
  /** 0 = works alone (its own paper); 1-9 = team that writes one paper together. */
  team: number;
  /** Role id on its team (see research_team_roles); "" = generalist. */
  team_role: string;
}
export interface TeamRole { id: string; label: string; job: string }
export interface PhaseSecs { phase: string; secs: number; took: number | null }
export interface ResearchLogLine { at: number; agent: string; kind: string; text: string }
export interface RoundStatus {
  running: boolean; goal: string; phase: string; started_at: number | null; finished_at: number | null;
  lines: ResearchLogLine[]; docs: string[]; error: string | null; tokens: number; token_budget: number;
  /** Estimate bar: when the phase began, steps (turns + backtests) done of expected, expected secs per phase. */
  phase_started_at: number | null; steps_done: number; steps_total: number; phase_secs: PhaseSecs[];
}
export interface DocSource { kind: "data" | "method" | "reference" | string; title: string; detail: string; url: string | null }
export interface DocMetrics {
  total_return: number; cagr: number; vol: number; sharpe: number;
  /** Annualised standard error of `sharpe`; absent on runs saved before it existed. */
  sharpe_se?: number | null; sortino: number; max_drawdown: number;
  calmar: number; win_rate: number | null; profit_factor: number | null; exposure: number; trades: number;
}
export interface DocSummary {
  id: string; title: string; author: string; author_name: string; created_at: number;
  strategy: string; strategy_name: string; symbols: string[]; start: string; end: string;
  cagr: number; benchmark_cagr: number; sharpe: number; max_drawdown: number; trades: number;
  /** 0-100, relative to the best sheet in the Library (recomputed on every read). */
  rating: number;
}
export interface ResearchDoc {
  id: string; title: string; author: string; author_name: string; author_model: string; created_at: number;
  goal: string; strategy: string; strategy_name: string; params: Record<string, number>; symbols: string[];
  benchmark_symbol: string; start: string; end: string; metrics: DocMetrics; benchmark_metrics: DocMetrics;
  is_metrics: DocMetrics | null; oos_metrics: DocMetrics | null; split_date: string | null;
  t: number[]; equity: number[]; benchmark: number[]; writeup: string; caveats: string[];
  review: string | null; synthetic_options: boolean; sources: DocSource[];
}

// bm-app agent profiles (mirrors ./bindings/AgentProfile, with u64/i64 as number)
export interface ProfileStat { label: string; value: string }
export interface Contribution {
  at: number; kind: string; title: string; detail: string; doc_id: string | null; rating: number | null;
}
export interface AgentProfile {
  id: string; name: string; team: "trading" | "research"; role: string; model: string; effort: string;
  lead: boolean; enabled: boolean; status: string; specialties: string[]; skill: string;
  context_tokens: number; context_cap: number; tokens_label: string; tokens: number;
  stats: ProfileStat[]; contributions: Contribution[];
}
export interface SourceLink { label: string; url: string }
export interface LabRow {
  symbols: number; oos_sharpe: number; bh_sharpe: number; default_sharpe: number;
  oos_cagr: number; bh_cagr: number; oos_maxdd: number; bh_maxdd: number; oos_calmar: number;
  trades_per_year: number; folds_profitable: number; beats_bh: number;
}
export interface Study { title: string; path: string }
export interface StrategyAbout {
  id: string; rating: number | null; synthetic: boolean; entry: string; evidence: string; sources: SourceLink[]; conclusions: string[];
  lab: LabRow | null; studies: Study[]; sheets: DocSummary[];
}
export interface NewsItem {
  id: string; title: string; summary: string; link: string; source: string; published: number;
  kind: "markets" | "world" | string; tickers: string[]; countries: string[]; severity: number;
}
export interface NewsFeed { items: NewsItem[]; fetched_at: number; errors: string[] }
export interface FeedSetting {
  id: string; name: string; kind: string; detail: string; enabled: boolean;
  interval_secs: number; min_secs: number; max_secs: number;
  last_run: number | null; last_error: string | null; items: number;
}
export interface ChatMessage { role: "user" | "agent" | "helper" | string; text: string; at: number }
/** One helper visit (mirrors ./bindings/Visit): the lines it and the agent said. */
export interface Visit { agent: string; name: string; messages: ChatMessage[] }
export interface ChatThread {
  agent: string; name: string; role: string; model: string; effort: string; messages: ChatMessage[];
  context_tokens: number; context_cap: number; can_edit: boolean;
}
export interface HelperSettings { model: string; effort: string; code_dir: string | null; visits: boolean }
