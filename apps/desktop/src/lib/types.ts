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

// bm-backtest (shapes proposed by the UI; see hand-over note)
export interface ParamSpec { key: string; label: string; default: number; min?: number; max?: number; step?: number }
export interface StrategyInfo {
  id: string; name: string; category: string; citation: string; description: string;
  rules: string[]; params: ParamSpec[]; default_symbols?: string[]; synthetic_options?: boolean;
}
export interface BacktestRequest {
  strategy: string; params: Record<string, number>; symbols: string[];
  start: number; end: number; starting_cash: number;
}
export interface EquityPoint { t: number; equity: number; benchmark: number }
export interface BacktestTrade {
  t: number; symbol: string; side: string; qty: number; price: number; pnl: number | null; note?: string;
}
export interface BacktestResult {
  strategy: string; symbols: string[];
  equity: EquityPoint[]; metrics: Record<string, number>; trades: BacktestTrade[]; notes?: string[];
}

export interface SchedulerStatus {
  enabled: boolean; running: boolean; market_open: boolean;
  next_run_ms?: number | null; last_run_ms?: number | null;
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
