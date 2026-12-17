# Beefmaster architecture

Paper-trading and backtesting desktop app. Five Claude Haiku agents research and propose
trades; a deterministic Rust risk engine decides. **Paper only: no real-money order path exists
or will be built.** Stack and UI rules follow [anthro-bit](https://github.com/caoboyeehaw/anthro-bit)
(Tauri 2, Rust crates, SolidJS, flat square UI, `pnpm check:ui`).

## Crates (one owner each; a crate's public API below is the contract)

```
crates/bm-core      shared types (ts-rs → apps/desktop/src/lib/bindings). Done.
crates/bm-data      Yahoo Finance keyless client + SQLite/file cache
crates/bm-options   BSM + American pricing, Greeks, IV solver, multi-leg payoff/risk profile
crates/bm-risk      deterministic risk engine: pure functions, no I/O
crates/bm-broker    paper broker: accounts, fills, positions, marks, SQLite journal
crates/bm-backtest  event-driven backtester, metrics, strategy catalog
crates/bm-blend     blends: behavior trees (IF / PROMPT / ACTION) agents follow; backtest adapter
crates/bm-chart     chart indicators (25 kinds) and symbol/range statistics, pure functions over Bar
crates/bm-agents    `claude` CLI adapter, 5-agent crew, 50K context rotation, blackboard
crates/bm-app       AppService: wires crates; JSON command dispatch; bin `bm-server` (HTTP)
apps/desktop        Tauri shell (one `call` command → AppService::dispatch) + SolidJS UI
```

Dependency direction: `bm-core` ← everything. `bm-options` ← `bm-backtest`. `bm-risk` ←
`bm-broker`. `bm-app` depends on all. `bm-agents` does **not** depend on broker or data: the app
hands it a JSON market context and executes the proposals it returns.

## Crate APIs

### bm-data
```rust
pub struct Yahoo { /* ureq agent, cookie+crumb, cache dir */ }
impl Yahoo {
    pub fn new(cache_dir: PathBuf) -> Self;
    pub fn history(&self, symbol: &str, start: i64, end: i64, interval: &str) -> Result<Vec<Bar>>; // "1d","1h","5m"
    pub fn quotes(&self, symbols: &[&str]) -> Result<Vec<Quote>>;
    pub fn option_chain(&self, symbol: &str, expiry: Option<i64>) -> Result<OptionChain>;
}
```
Daily history is cached on disk and only the missing tail is refetched. Quotes cached ~15 s.

Daily history walks a source chain (`bm-data/src/sources.rs`): `yahoo,cboe,fred,tiingo,stooq`
by default, reordered or trimmed by `BEEFMASTER_DATA_SOURCES`. Cboe serves the VIX family
(`^VIX ^VIX9D ^VIX3M ^VIX6M ^VVIX ^SKEW`) from its own index files; FRED serves `^TNX ^IRX ^FVX
^TYX` as Treasury yields and any `FRED:<SERIES>` (credit spreads, curve, policy rate); Tiingo
(free key in `TIINGO_API_KEY`, sent as a header and never stored) serves US stocks and ETFs,
delisted ones included; Stooq serves US stocks and ETFs, already adjusted, only with
`STOOQ_API_KEY` (it has needed a key since March 2026 and answers keyless requests with an HTML
page; an HTML answer takes it out of the chain for the process, and `Yahoo::skipped_sources`
says why for the Connections web). The first
source that supports a symbol and returns bars wins; `Yahoo::source_of(symbol)` says which one,
and `history_from(source, ..)` pins one. A Yahoo transport failure skips Yahoo for 5 minutes (its
disk cache still serves when it is recent), and each fallback caches under `<cache>/<id>/`.
Intraday bars, quotes and option chains are Yahoo only. `bm-lab fetch` fills the cache and writes
`docs/lab/data_sources.csv` (source, first and last bar per symbol); `bm-lab`'s
`data_summary.csv` carries a `source` column.

### bm-options
```rust
pub enum Style { European, American }
pub struct PricingInput { pub spot: f64, pub strike: f64, pub t_years: f64, pub rate: f64, pub div_yield: f64, pub vol: f64, pub right: OptionRight, pub style: Style }
pub struct Greeks { pub price: f64, pub delta: f64, pub gamma: f64, pub theta: f64 /* per day */, pub vega: f64 /* per 1 vol pt */, pub rho: f64 /* per 1% */ }
pub fn price(i: &PricingInput) -> Greeks;
pub fn implied_vol(target_price: f64, i: &PricingInput) -> Option<f64>;
pub struct Leg { pub right: Option<OptionRight> /* None = stock */, pub strike: f64, pub expiry_days: f64, pub qty: f64 /* signed */, pub premium: f64, pub vol: f64 }
pub struct RiskProfile { pub spots: Vec<f64>, pub pl_expiry: Vec<f64>, pub pl_today: Vec<f64>, pub max_profit: Option<f64>, pub max_loss: Option<f64>, pub breakevens: Vec<f64>, pub pop: f64, pub net_greeks: Greeks }
pub fn risk_profile(legs: &[Leg], spot: f64, rate: f64, div: f64, days_forward: f64) -> RiskProfile;
```
(`None` = unbounded for max profit/loss.) Types exported to TS.

### bm-risk
```rust
pub struct RiskLimits { max_position_pct: 0.05 (of equity), max_open_positions: 10, max_daily_loss_pct: 0.02, max_order_notional_pct: 0.10, allowed_symbols: Option<Vec<String>> }
pub struct RiskContext<'a> { account: &'a Account, marks: &HashMap<String,f64> /* symbol→price */, kill_switch: bool, now: i64 }
pub fn check(req: &OrderRequest, ctx: &RiskContext, limits: &RiskLimits) -> Vec<String>; // empty = approved
```
Rules (README, non-negotiable): no margin (cash after order ≥ 0 and ≥ spread max-loss
collateral), no short stock, no naked short options (every short option leg covered by a long
leg of the same right/underlying/expiry-or-later and qty, or by 100 shares per short call),
position and daily-loss limits, kill switch rejects everything, halted accounts reject opens.

### bm-broker
```rust
pub struct PaperBroker { /* rusqlite Connection */ }
impl PaperBroker {
    pub fn open(db_path: &Path) -> Result<Self>;          // creates 6 accounts with STARTING_CASH if new
    pub fn accounts(&self) -> Vec<Account>;
    pub fn account(&self, id: &str) -> Option<Account>;
    pub fn submit(&mut self, req: OrderRequest, quotes: &MarkSource, limits: &RiskLimits) -> Order; // risk check then fill
    pub fn mark(&mut self, quotes: &MarkSource);        // revalue positions, update equity, daily-loss halt
    pub fn roll_day(&mut self, now: i64);               // reset day_start_equity, clear daily halts
    pub fn set_kill_switch(&mut self, on: bool);
    pub fn kill_switch(&self) -> bool;
    pub fn orders(&self, account: Option<&str>, limit: usize) -> Vec<Order>;
    pub fn journal(&self, limit: usize) -> Vec<JournalEntry>;
    pub fn log(&mut self, kind: &str, account: Option<&str>, summary: &str, data: Value); // append journal
    pub fn reset(&mut self);                            // fresh accounts, keeps journal
}
pub struct MarkSource { pub stock: HashMap<String, Quote>, pub options: HashMap<String, OptionQuote> }
```
Fills: buy at ask, sell at bid (stock falls back to price ± 0.01% if no bid/ask; options at
mid if one side is 0). Commission: $0 stock, $0.65/contract. Expired options settle at intrinsic.

### bm-backtest
```rust
pub trait Strategy { fn info(&self) -> StrategyInfo; fn on_bar(&mut self, ctx: &mut BarContext); }
pub fn catalog() -> Vec<StrategyInfo>;
pub fn run(req: &BacktestRequest, data: &HashMap<String, Vec<Bar>>) -> Result<BacktestResult>;
```
Event-driven over daily bars; signals at close of day *t* fill at open of *t+1*; uses
`adj_close`-adjusted OHLC; commission + slippage bps; options strategies price legs with
`bm-options` using trailing realized vol (or ^VIX when the underlying is SPY) and label results
"synthetic option prices". Metrics: total return, CAGR, vol, Sharpe, Sortino, max DD, Calmar,
win rate, profit factor, exposure, trades. Always returns a buy-and-hold benchmark curve.
Catalog: every strategy in `docs/RESEARCH.md` that is backtestable on daily bars.

Every `BacktestResult` also carries `analytics` (`analytics.rs`): monthly/yearly returns, rolling
6/12-month Sharpe, top-5 drawdown episodes, alpha/beta/correlation/tracking error/capture vs the
benchmark, trade statistics (avg win/loss, streaks, expectancy, holding period) and return
distribution (skew, kurtosis, VaR/CVaR 95%). `BacktestRequest.risk` (`RiskControls`, `risk.rs`)
layers volatility-target sizing, a position cap, stop-loss / take-profit / trailing-stop exits
(tested on closes, filled at the next open) and a weekly/monthly rebalance gate over any strategy's
stock orders; the defaults change nothing (a regression test pins six strategies' results).
Robustness tools run the same engine: `sweep` (1 or 2 params or `risk.*` fields, any `Metrics`
field), `walk_forward_run` (in-sample grid search, out-of-sample stitching) and `monte_carlo`
(bootstrap of daily returns or trades, percentile bands, drawdown probabilities). The shared pieces
(`stats`, `walkforward`, `grid`) moved here from `bm-lab`, which re-exports them.

### bm-blend
```rust
pub struct Blend { id, name, description, symbols: Vec<String>, nodes: Vec<Node>, updated }
pub enum Node { If { cond, then, otherwise }, Prompt { text, children }, Action { act, weight, note } }
pub fn evaluate(nodes: &[Node], x: &Inputs, split: usize) -> Trace;   // path, decision, facts
pub fn render(b: &Blend) -> String;                                     // numbered text for prompts
pub fn backtest(b: &Blend, req: &BacktestRequest, data) -> Result<BacktestResult, String>;
```
Walked top to bottom per symbol; the first ACTION reached decides (BUY to a weight split across
the symbols, SELL to flat, HOLD); a branch with no action falls through. Live, `bm-app` puts the
rendered tree plus today's walk into the prompt of every agent that follows the blend
(`ctx.blends[agent id]`); the agent applies judgment at PROMPT nodes. Backtests follow PROMPT
branches as written and say so in the result notes.

Pool mixes (`bm-app/src/blends.rs`, `<home>/pool_mix.json`): a pool gives blends and catalog
stock strategies a percent share. `rebalance_pool` trades each share to its targets through
`PaperBroker::submit` (sized inside the Action limiter's risk limits) and books the shares to
that sleeve. Agent orders in the pool are held when they would put more than the agents' share
(100% minus the sleeves) at risk or sell shares a sleeve owns.

Allocate options (`bm-blend/src/alloc.rs`, `simulate`): an ALLOCATE may carry `weighting`
(`fixed` | `equal` | `inverse_vol` | `momentum` tilt | `family`, equal money per strategy family from
`bm_blend::family()`, split evenly or by trailing return inside a family | `cluster`, average-linkage
clusters on the correlation distance `sqrt((1 - rho) / 2)` cut at `cluster::CLUSTER_CORR` (0.7), an
equal risk budget per cluster and inverse-vol inside it (`cluster::risk_budget`), over a trailing `lookback` of each strategy's
own equity, recomputed on a `rebalance` cadence `never` | `weekly` | `monthly` | `quarterly`, cost on
every dollar moved), a drawdown `guard` (below `max_drawdown` from the peak, hold cash or another
ALLOCATE until the left split, followed on paper, is up `recover` or `cooldown_days` pass) and
`caps` (`bm-blend/src/caps.rs`: `max_per_symbol` per underlying, leveraged index ETFs counting as
their index, and `max_per_sector` over an explicit map of semis, tech, broad, bonds and commodities;
a sleeve counts an equal part on each of its own or catalog-default symbols, unknown = `broad`;
after the weighting at each set, shares over a cap are trimmed and the excess goes pro rata to
sleeves with room, iterated until stable, else cash), a weighting `band` (a cadence rebalance trades only
when a share is more than that far off; a switch always trades) and the node's `confirm_days` (leave this
node only after the tree picks another split that many closes in a row; `alloc::confirmed`, causal;
`RegimeSpec` sets it with `confirm_days`, `reentry_days` for every node but risk-on, and
`rebalance_band`). A `lever` (the round-19 overlay) may carry `kelly` (default absent = off; the
editor turns it on at `DEFAULT_KELLY` 0.5): each strategy's share and then the split's multiple are
held to at most `kelly x S / vol` of their own excess returns over cash, `S` the trailing
`KELLY_LOOKBACK` (252) closes' Sharpe shrunk by days traded (`S x d / (d + 20)`, floored at 0) and
`vol` over the lever's `lookback` (`alloc::kelly_sleeves`, `lever_multiple`; causal, checked when the
split is set and weekly). All are optional (`null` = the old
behavior, so saved blends load unchanged). An allocating backtest sets
`BacktestResult.effective_bets` (and `BlendRun.effective_bets`): Meucci's effective number of bets
(`cluster::effective_bets`, the exponential of the entropy of the split's variance across the
principal portfolios of the strategies' whole-window covariance), averaged over the invested
closes; descriptive only, it feeds no decision. Live, `blend_eval` runs such a
blend over the last two years and its trace carries the split that run ends on, so the pool's
rebalance and the agents' brief use the backtest's own weights. `blend_search` takes
`weightings` (default `["equal"]`), `lookback` and `rebalance` as one more dimension, and
`caps` (default `null`) to try each blend capped too, and `dedup_corr` (default `null` = off) to
cluster the risk-on candidates by the correlation of their returns before the split (for a
walk-forward, its first training window) and keep each cluster's best in-sample Sharpe; above
`MAX_SETS` (4,096) sleeve sets it keeps every one- and two-strategy set and samples larger ones at
an even stride.
Risk off holds cash or a side of `defensive_pool()` (9 no-put diversifiers: dual momentum, bond
and gold/commodity trend, managed futures, credit/curve switch, diversified and defensive-sector
momentum, VAA breadth, risk parity), one strategy or, with `max_defensive` 2-3, sets of up to that
many in equal and inverse-vol shares; (risk-on set, risk-off side) pairs are capped at `MAX_PAIRS`
(8,192, the old cost) keeping every small set with cash or a single defensive and sampling the rest
at an even stride. `core_shares` (e.g. `[0.5, 0.6, 0.7]`) adds core-plus-satellite blends: that
share in a family-balanced core of up to `MAX_CORE` (8) defensives in every state, the rest in the
risk-on set, traded back on `rebalance`; `RegimeSpec.risk_off_weighting` weights risk-off ALLOCATEs.

Market signals (`bm-blend/src/signals.rs`): IF operands `vix_term` (^VIX/^VIX3M), `credit` (HYG/IEF
vs its N-day average, %), `curve` (^TNX - ^IRX), `breadth` (RSP/SPY vs its average, %), `trend_atr`,
`vol_pct`, `drawdown` and `risk_score` (0-4: trend, VIX term, credit, breadth). Their series load as
optional data (`Blend::signal_symbols`, in `data_symbols`), aligned to the decided bars (last close on
or before that day); missing data makes the condition NO with a fact naming the symbol. `RegimeSpec`
adds `filters` (two-state, ANDed) and `three_state {bull_at, bear_at, neutral}` (`regime_nodes3`:
bull = risk_on, neutral, bear = risk_off on the score). `SearchSpec` adds `filter_sets`, `three_state`,
`bull_at`, `bear_at` (defaults change nothing; neutral holds half of each side).

Walk-forward search (`bm-blend/src/search_wf.rs`, `search::walk_forward(spec, wf, data)`): every
strategy runs once, then each window ranks the same candidate blends on its training bars only
(`train_days`, rolling or `anchored`), holds the best through the next `test_days` (the step), and
the test windows are stitched into one out-of-sample curve that pays the switching cost whenever
the pick changes (`alloc::replay`). `top_k` > 1 also holds the K best of each window in equal
shares. It reports both curves vs buy-and-hold, each window's pick with its in-sample score and
what it then did, how often the pick changed, the strategies picked most, and the pick of the
window ending at the last close (`latest`, ready for `save_blend`). App: `blend_walk_forward
{spec, wf}` (`bm-app/src/blend_wf.rs`) records the stitched curve in the history under
`wf-<hash of the search>`; research requests `{"strategy":"blend_walk_forward","search":{..},"wf":{..}}`
(at most 8 candidates, one per round).

Backtest history (`bm-app/src/blend_history.rs`, `<home>/blends/history/<blend id>/`): one
`bm_blend::history::BlendRun` JSON per run plus an `index.json` of summaries, newest 200 per blend.
Recorded on every `backtest_blend` (and `backtest` of `blend:<id>`), on `blend_search` (the top 10
candidates, backtested again in a background thread for their curves, with the search's split and
IS/OOS metrics; keyed by content until saved), by research through `blend_history::record(home, &run)`,
and by `import_lab_blends {dir?, overwrite?}` (lab blends from `docs/lab/zoo/blends`, validated, a
clashing id gets `-lab`; runs from `docs/lab/zoo/history`). Saving an unsaved draft or a search
candidate moves its runs to the new id; deleting a blend keeps its history. Commands:
`blend_history {blend_id?}`, `blend_run {id}`, `delete_blend_run {id}`, `delete_blend_history {blend_id}`.
The Blend tab's History view lists them (equity vs benchmark with the IS/OOS split, drawdown,
metrics, per-strategy contribution, compare up to 4 runs).

Crash tests (`bm-app/src/blend_stress.rs`, **synthetic scenarios, not market data**): `blend_stress {id,
seeds?}` backtests a saved blend (tree or allocating, `bm_blend::backtest`) on worlds from
`bm_lab::stress::generate` for each of `bm_lab::stress::scenarios()` (seeds 1..=5 by default) and returns
per scenario the median return, median and worst-seed max drawdown, blow-ups (drawdown >= `BLOWUP_DD`) and
SPY's median return and drawdown on the same worlds. It is saved as a history run with source `stress`
(no curve, `synthetic_data`, never the best run; metrics are the worst scenario's) and the table beside
it in `<home>/blends/stress/<blend id>/<run id>.json` (`blend_stress_report {run_id}`).
`SearchSpec.max_stress_dd` (off by default; `bm-blend` ignores it) makes `blend_search` crash-test its top
20 candidates (3 seeds) and drop those whose worst scenario's median drawdown is deeper, with a note.
The History view's Crash test button shows the table; the Search panel has the filter field.
Round 9: `aggressive_pool()` appends a `guard` = 1 twin of each of its seven crash-guardable members
(`search::GUARDED`, 35 strategies, sampled to `MAX_SETS` three at a time), the templates add "Guarded
aggressive" and "Guarded core and satellite (60/40)", and the Blend tab has a "Crash-safe 50%" filter
preset and a guard toggle on every ALLOCATE strategy whose catalog params include `guard`.
Round 12: `aggressive_pool()` appends the seven crash-aware strategies (`search::CRASH_AWARE`, 42 in all,
same `MAX_SETS`/`MAX_PAIRS` caps) and the templates add "Crash-aware leverage", "Crash-aware core and
satellite (60/40)" and "Crash-aware capped" (family-weighted, core-and-satellite and capped blends of them).
Round 19: an ALLOCATE may carry `lever` (`bm_blend::Lever`, absent = off and not serialised): its split
times a multiple, constant or a trailing-63-day vol target, capped at `MAX_LEVER` (2), trued up weekly,
with an optional drawdown brake (at most `brake_to` for `cooldown_days` after `brake_dd` below the peak);
cash below zero pays the cash yield plus `borrow_spread`. Leverage above 1x is margin, which `bm-risk`
refuses, so `Blend::validate` rejects it and only the lab runs it (`generated_blends` round-19 rows).
Round 21: the "Survivor pool" template holds the first N (20 to 50, default 30) screen survivors of
`docs/lab/generated/survivors.csv` (read at compile time) at equal weight, always on, monthly
(`templates::survivor_pool`, app command `blend_survivor_pool {n}`); an allocating blend of generated
rules only may hold up to `MAX_POOL_SLEEVES` (50) strategies, any other `MAX_SLEEVES` (12).
Round 23: an ALLOCATE may carry `members` (`bm_blend::Members`, absent = off, a blend's single ALLOCATE only,
not with `idle` or `lever`): its split set by its strategies' own positions after each close's orders
(`alloc::positioned`), either `concentrate` (the shares of members holding nothing go pro rata to those
holding a position, each at most `cap` times its share, gross at most 100%) or `breadth` (the node held in
full, at half or not at all by the share of `signals` strategies holding a position, with a hysteresis
band); every move pays the cost per dollar moved (`Simulated::member_moves`, `turnover`). Templates
"Survivor pool, concentrated (top 30, cap 2x)" and "Survivor breadth-timed SPY (top 30)".
The allocator templates have one source, `bm_blend::templates::allocator_specs()`: the app's
`blend_templates` and `bm-lab stress` both build from it (the lab adds a shape label per name), and a
`bm-app` test fails if the lab's stressed set drifts from the app's list.

Forward paper tracks (`bm-app/src/blend_track.rs`, `<home>/blends/track/<blend id>.jsonl`): every saved
blend (on by default, `set_blend_track {blend_id, on}`) gets an append-only ledger that starts when it is
saved. The `blend_track` feed (data only, no Claude calls, on by default, hourly) books each US close 30 min
after 16:00 New York: the decision from bars up to that close exactly as `blend_eval` makes it (tree blends:
the per-symbol walk; allocating blends: the regime walk, or `alloc::run` over the last two years when the
blend re-weights or guards), and the return of the previous close's weights over the day (tree blends:
adjusted close-to-close returns of the symbols; allocating blends: each strategy's own return from a
150-day trailing backtest), cash at the engine's T-bill yield, minus slippage + commission bps on every
weight change; weights drift between changes. Lines are `start` (the blend's JSON), `day` and `end`;
none is ever rewritten. A track is keyed by a hash of the blend's symbols and tree: an edit, a delete or
turning it off ends it, and a new one starts (a rename keeps it). Missed closes are booked in order on the
next run; holidays have no line. It places no orders and never calls the broker. Each track shows in the
backtest history as a `BlendRun` with source `paper` (id `paper:<blend id>:<track>`, metrics after 20
closes, append-only so it cannot be deleted). Commands: `blend_tracks`, `blend_track {blend_id}` (the
ledger), `set_blend_track`, `run_blend_tracks` (book due closes now).

Blend report (`bm-app/src/blend_report.rs`, read-only): `blend_report {id}` gathers one blend's evidence
into a typed `BlendReport` (saved blend, else as its newest run or track stored it): the latest backtest
vs its benchmark (market data before test data; the IS/OOS split from the newest run that has one), the
best walk-forward whose latest pick has the blend's content hash, the latest crash test table (labelled
synthetic), the forward track (open, else newest; return vs SPY over the same closes) and the latest run's
per-sleeve contribution. Flags by fixed rules: model option prices, leveraged funds (`caps::underlying`
plus a list of inverse/leveraged ETFs, or a `lever*` strategy), a crash blow-up, out-of-sample Sharpe
0.5 below in-sample or under half of it, under `MIN_YEARS` (5) of backtest, test data only; a headline and
one verdict sentence per section ("No forward record yet", "Crash test (synthetic): wiped out in sideways
chop"), no model calls. `blend_report_markdown {id}` returns the same as Markdown text. The History view's
Report button shows it (`BlendReport.tsx`) with a Markdown view to select and copy.

Blend leaderboard (`bm-app/src/blend_board.rs`, read-only): `blend_board {sort?, include_deleted?}` returns
one typed `BoardRow` per saved blend, each cut from that blend's `blend_report::build` (so flags and the
one-line verdict match the report): kind, strategies, latest backtest CAGR / Sharpe / max drawdown vs its
benchmark, out-of-sample Sharpe, latest crash test (worst scenario's median drawdown, blow-ups, the synthetic
label), forward track (closes, return, vs SPY). Missing evidence is `null`, never 0. The history and the
walk-forward runs are read once for the whole board (`blend_report::wf_pool`, `evidence_from`); nothing is
re-run. Sorts: `cagr`, `sharpe` (default), `oos_sharpe`, `crash_safety` (fewest blow-ups, then shallowest),
`forward_return`, rows without that evidence last. Deleted blends (history or ledgers left behind; drafts,
search candidates and walk-forwards never count) show only with `include_deleted`. The Blend tab's
Leaderboard button shows it (`BlendBoard.tsx`); a row opens that blend's report.

Strategy zoo (`bm-app/src/zoo.rs`): `zoo_leaderboard {dir?, filter?}` reads `docs/lab/zoo/leaderboard.csv`
(found like `import_lab_blends`; rows with bootstrap intervals, PSR and the deflated Sharpe ratio that
`bm-lab zoo` writes; text filter, sort, puts hidden by default) and `zoo_blend {rows, weighting?,
regime_sma?, vix_max?, regime?, allow_puts?}` turns up to 12 picked rows into an unsaved allocating blend
(equal shares, catalog defaults, optional trend/VIX filter, put rows refused unless allowed, validated).
The Blend tab's Zoo view lists the leaderboard and opens the built blend in the editor.

Catalog sweep (`bm-app/src/sweep.rs`, the Zoo view's "Run every strategy"): `catalog_sweep {from?,
strategies?, max_configs?}` backtests every catalog strategy (or a subset) on its default symbols over
this machine's daily data (from 2012-01-01 by default): up to `max_configs` grid points (default 6, max
24, defaults first), rolling 3 y in-sample / 1 y out-of-sample folds picking the best in-sample Sharpe
(a 70/30 split when the history is shorter), then the leaderboard's metrics from the full yearly folds
(CAGR, Sharpe, fold-end drawdown, B&H CAGR, hit rate, bootstrap intervals, PSR, DSR against the sweep's
own rows). Put strategies run and are flagged; a symbol without data skips its strategy with the reason.
It blocks like `run_research` (one per home); `catalog_sweep_status` gives progress and the last sweep,
`catalog_sweep_cancel` stops it after the running backtest (finished rows are kept, marked cancelled).
Saved as `<home>/zoo/sweep/sweep-<unix>.json` (newest 20 kept); `zoo_leaderboard` merges the newest
sweep after the lab's rows, each row's `source` "lab folds" or "app sweep, <date>" (`filter.source`:
`all` | `lab` | `sweep`). Backtests only: no orders, no broker.

### bm-agents
```rust
pub struct Crew { /* 5 agents, blackboard, token accounting */ }
impl Crew {
    pub fn new(state_dir: PathBuf, claude_bin: String) -> Self; // model "haiku", 50_000 ctx cap, daily budget
    pub fn agents(&self) -> Vec<AgentInfo>;
    pub fn blackboard(&self, limit: usize) -> Vec<BlackboardPost>;
    pub fn run_cycle(&mut self, market_context: &Value, tools: &dyn CrewTools) -> CycleReport;
}
pub trait CrewTools { fn backtest(&self, req: Value) -> Value; fn catalog(&self) -> Value; }
pub struct CycleReport { pub proposals: Vec<OrderRequest>, pub posts: Vec<BlackboardPost>, pub errors: Vec<String> }
```
Each agent is one `claude -p --model haiku --output-format stream-json --verbose
[--resume <session>]` turn per step (never `--bare`, never touches login). Context tokens are
tracked from `usage` in the stream; at ≥ 50 000 the agent writes a summary and starts a fresh
session seeded with it. Output contract: agents reply with a fenced JSON block
(`{"posts":[...],"backtests":[...],"orders":[...]}`); malformed output becomes an error post,
never a panic. Cycle: researchers post ideas → requested backtests run via `CrewTools` →
each agent proposes for its own account → agent-5 (risk-minded chair) proposes the ensemble
order from votes.

#### Research crew (`bm-agents::research`)
```rust
pub struct ResearchCrew { /* 5 ResearchAgent configs, Library, round log */ }
impl ResearchCrew {
    pub fn new(dir: PathBuf, claude_bin: String) -> Self;
    pub fn agents(&self) -> Vec<ResearchAgent>;                       // enabled, model, effort, status
    pub fn set_agent(&self, id: &str, p: AgentPatch) -> Result<Vec<ResearchAgent>, String>;
    pub fn run_round(&self, goal: &str, tools: &dyn ResearchTools) -> Result<RoundStatus, String>;
    pub fn status(&self) -> RoundStatus;                              // live log for the UI
    pub fn library(&self) -> &Library;                                // JSON + PDF documents
}
pub trait ResearchTools: Sync { fn backtest(&self, req: &Value) -> Value; fn catalog(&self) -> Value; }
```
Defaults: lead Opus/medium, two researchers Sonnet/high, two more disabled. Round: lead plans ->
researchers request backtests (structured json, bounded) -> app runs them -> researchers write
findings -> lead reviews and publishes. Requests are catalog ids, `{"strategy":"blend","blend":RegimeSpec}`
allocating blends, `{"strategy":"blend_search","search":SearchSpec}` (two per round) or
`{"strategy":"blend_walk_forward","search":SearchSpec,"wf":WfSpec}` (one per round), each reported
in-sample (first 70%) vs out-of-sample (last 30%); the lead ranks findings by out-of-sample score and
every round sees the Library's best out-of-sample results so far. Two more requests feed context, never
findings: `{"strategy":"stress","backtest":k | "blend":RegimeSpec | "blend_id"}` (two per round; a crash test
through `blend_stress`, recorded in the blend history, a proposed blend under its content key) and
`{"strategy":"sweep","strategies":[..]}` (one per round, at most 6 strategies x 6 configs, saved like
`catalog_sweep`, skipped symbols reported); a blend with a crash blow-up ranks below every finding without one,
and `<research>/tool_memory.json` carries the best sweep rows and the crash tests into later rounds' prompts. Put strategies
(`bm_blend::uses_puts`) are dropped unless the goal asks for puts. Runs on demand, or from the
scheduler's `research` feed ("Auto research": off by default, every 3 h, 30 min to 1 day, at most
`AUTO_ROUNDS_PER_DAY` = 6 rounds a New York day, rotating `bm_agents::AUTO_GOALS`, in its own thread);
backtest-only (no broker, no credentials);
per-turn `--model`/`--effort` via `TurnRequest`. Documents carry numbers from the backtest result and
are rendered to PDF by `sheet.rs`/`pdf.rs`. App commands: `research_agents`, `set_research_agent`,
`run_research`, `research_status`, `research_docs`, `research_doc`, `research_pdf`, `research_open_pdf`.

### bm-chart
```rust
pub fn catalog() -> Vec<IndicatorInfo>;                                   // kind, group, overlay?, params (default/min/max)
pub fn compute_all(bars: &[Bar], specs: &[IndicatorSpec]) -> Vec<IndicatorResult>; // one slot per bar, None while warming up
pub fn compute_stats(daily: &[Bar], bench: &[Bar], visible: &[Bar]) -> ChartStats; // 52w, vol, beta, returns, S/R, range Sharpe/DD
```
App commands: `chart_indicator_catalog`, `chart_indicators {bars, specs}`, `chart_stats {symbol, visible}`
(daily history of the symbol and SPY come from `bm-data`). The Charts tab (`apps/desktop/src/charts`) is a
canvas renderer of its own: panes, zoom/pan, drawing tools (saved per symbol in localStorage).

### bm-app
`AppService::dispatch(cmd: &str, args: Value) -> Result<Value, String>` is the only API the UI
uses. Commands: `accounts`, `orders`, `journal`, `submit_order`, `kill_switch`, `reset`,
`quotes`, `history`, `option_chain`, `price_option`, `risk_profile`, `catalog`, `backtest`, `sweep`, `walk_forward`, `monte_carlo`,
`agents`, `blackboard`, `run_cycle`, `scheduler` (on/off, status). A scheduler thread runs a
crew cycle every 15 min during US regular hours (09:30–16:00 America/New_York, Mon–Fri) and
marks accounts every minute. `bm-server` serves `POST /api/<cmd>` on 127.0.0.1:1421 so the UI
runs in a plain browser (dev, Playwright screenshots) against the real backend. State lives in
`.beefmaster/` (db, cache, agent sessions).

UI sounds (`sounds.rs`, `lib/sound.ts`): defaults ship in `apps/desktop/public/sounds/*.mp3`
(Kenney's CC0 "Interface Sounds", converted by `scripts/kenney-sounds.py`; see `CREDITS.md` there); an MP3 of the same name in `<home>/sounds/` replaces one (fixed
name list, 1 MB cap). Commands: `sounds`, `sound_data` (custom bytes as base64), `sound_reset`
(renames the custom file to `.bak`), `sounds_open_folder`. The UI decodes with Web Audio, so the
CSP needs no `media-src`. Levels live in Settings > Sound; the files in System > Sounds.

## UI (apps/desktop)
Thinkorswim-style tabs: **Monitor** (accounts, positions, orders, journal, kill switch),
**Trade** (quote, order ticket incl. verticals/iron condors), **Analyze** (option chain +
calculator + risk-profile chart), **Charts** (candles + indicators), **Backtest** (run catalog
strategies with risk controls; Summary / Charts / Trades / Robustness / Compare), **Research** (strategy catalog), **Agents** (crew
status, blackboard, small Hive panel), **Lab** (research agents + Library of their performance sheets). Flat, square, VS Code fonts, anthro-bit palette.
