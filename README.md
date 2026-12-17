# Beefmaster

**A paper-trading desk where Claude agents research, backtest and trade together, and a
deterministic risk engine has the final say.**

Thinkorswim-style desktop app (Tauri 2 + Rust + SolidJS), built with the same layout and flat UI
rules as [Anthro²](https://github.com/caoboyeehaw/anthro-bit). Fifteen tabs: News, Monitor, Trade,
Analyze, Watchlist, Charts, Backtest, Research, Blend, Agents, Lab, Profiles, Education, System
and Code. A pixel office (the Hive) shows the agents at work, and Claude, a small helper in the
corner, shows you around.

> **Paper money only.** In-app paper accounts and pools ($100,000 each) trade against live Yahoo
> Finance quotes. There is no real-money order path in this code. An optional parity mirror copies
> fills to an **Alpaca paper** account and can only talk to Alpaca's paper host. **Not financial
> advice.**

![News: world map with the importance heat map](docs/screenshots/news.png)

| News (heat map off) | Monitor | Trade |
|---|---|---|
| ![](docs/screenshots/news-heat-off.png) | ![](docs/screenshots/monitor.png) | ![](docs/screenshots/trade.png) |
| **Analyze (chain, calculator, risk profile)** | **Watchlist (market map by sector and industry)** | **Charts** |
| ![](docs/screenshots/analyze.png) | ![](docs/screenshots/watchlist.png) | ![](docs/screenshots/charts-indicators.png) |
| **Backtest** | **Research** | **Blend (behavior trees)** |
| ![](docs/screenshots/backtest-summary.png) | ![](docs/screenshots/research.png) | ![](docs/screenshots/blend.png) |
| **Agents and the Hive** | **Lab (research crew)** | **Profiles** |
| ![](docs/screenshots/agents.png) | ![](docs/screenshots/lab.png) | ![](docs/screenshots/profiles.png) |
| **Education** | **System (connections, sounds)** | **Code** |
| ![](docs/screenshots/education.png) | ![](docs/screenshots/system.png) | ![](docs/screenshots/code.png) |

### Features

| Iron condor ticket: legs, credit, max loss, POP, risk graph | Risk engine rejects a short-stock order before it is sent |
|---|---|
| ![](docs/screenshots/trade-iron-condor.png) | ![](docs/screenshots/trade-risk-reject.png) |
| **Backtest: golden cross on SPY** | **Backtest: dual momentum** |
| ![](docs/screenshots/backtest-golden_cross.png) | ![](docs/screenshots/backtest-dual_momentum.png) |

Options calculator (BSM / American, Greeks per day, per vol point, per 1% rate):

![Options calculator](docs/screenshots/analyze-calculator.png)

### News and the market map

The **News** tab places headlines on a world map (zoom, pan, a World button, click a country for
its stories). The **heat map**, on by default, blends every located story into a smooth glow
weighted by importance and recency, with a low-to-high legend; switch it off for the plain map.

The **Watchlist** tab draws a market map of 231 large US companies in 11 sectors and 54
industries (tile area = market cap, color = today's move). Click a sector or industry header to
zoom in. The sector list expands into its industries, or ranks every industry flat, next to your
own watchlist.

| Country view | Zoomed into a sector | Sectors expanded into industries |
|---|---|---|
| ![](docs/screenshots/news-country.png) | ![](docs/screenshots/watchlist-zoom-sector.png) | ![](docs/screenshots/watchlist-sectors-open.png) |

### Backtesting

Every catalog strategy, every saved blend (pick it under **Blends** in the strategy list) and
every generated rule (type its id, such as `gen_0346`, or press **Open in Backtest** on it in
Blend > Zoo > Generated) backtests against buy-and-hold with commission and slippage, and optionally volume-aware fills
(**Market impact**: each stock fill also pays the square-root impact of its size against the
stock's average daily dollar volume, so big orders in thin names cost what they would). Risk controls: stop-loss, take-profit, trailing stop, fixed-fraction or vol-target
sizing, rebalance frequency. Analytics: drawdown table, alpha/beta, capture ratios, VaR/CVaR, trade
stats, monthly-returns heat grid and rolling Sharpe. Robustness: a parameter sweep heat map,
walk-forward folds and Monte Carlo bands (a rule with no parameters is walked forward as it is,
fold by fold); Compare overlays several runs, shows each run's window and marks a best value only
when the ticked runs cover the same dates. **Backtest this** in Research and Code, and
**Backtest these settings** on a Library sheet, open the tab on that strategy, the sheet's own
parameters, symbols and period included, and run it. Hover any chart for a dot
on every line; hover a trade to trace it on the equity curve from entry to exit.

Option strategies are priced with a model (there are no free historical chains). **Realistic
option costs** (off by default, so earlier results are unchanged;
`BacktestRequest::realistic_option_costs`) makes them more honest: each fill pays part of a full
bid-ask spread set by |delta|, days to expiry and the VIX level (index ETFs at a quarter of a
single name's width, never below one tick: $0.01 under $3, $0.05 from $3, SPY/QQQ/IWM $0.01
throughout), filled 0.75 of the way across the quote for one leg down to 0.53 for four (ORATS;
`option_fill_fraction` overrides it), instead of a flat 2.5% of mid. SPY's vol follows the VIX
term structure by expiry (`^VIX9D`/`^VIX`/`^VIX3M`/`^VIX6M`, interpolated in total variance),
and cash earns `^IRX` as a bond-equivalent yield rather than a discount rate. A run without
`^IRX` says in its notes that cash earned an assumed 2%.

| Hover: a dot on every line | Trades traced on the curve | Sweep, walk-forward, Monte Carlo | A blend in the Backtest tab |
|---|---|---|---|
| ![](docs/screenshots/backtest-hover.png) | ![](docs/screenshots/backtest-trades.png) | ![](docs/screenshots/backtest-robustness-top.png) | ![](docs/screenshots/backtest-blend.png) |

### Charts

Candles, Heikin-Ashi, line or area, linear or log, compare symbols, 25 indicators computed in Rust
(`bm-chart`: moving averages, Bollinger, Keltner, Ichimoku, RSI, MACD, stochastics, ATR, ADX, OBV,
VWAP and more), drawing tools (trend lines, horizontals, Fibonacci, rectangles, notes), crosshair
and zoom, and a stats panel.

| Indicators | Drawings | Compare on a log scale |
|---|---|---|
| ![](docs/screenshots/charts-indicators.png) | ![](docs/screenshots/charts-drawings.png) | ![](docs/screenshots/charts-compare-log.png) |

### Blend: behavior trees for the agents

A **blend** is a tree the agents follow, walked per symbol on daily bars: **If** nodes test
indicators (price, SMA, EMA, RSI, returns, highs and lows, ATR, VIX) with greater-than, less-than and
cross conditions; **Prompt** nodes tell the agent what to weigh with its own judgment; **Action**
nodes buy, sell or hold with a weight. The first action reached wins. Each node shows today's
live check, and the whole blend backtests (a prompt branch follows its written path). Assign a
blend to an agent and it gets the evaluated tree in every prompt.

Saving an edit to a blend's symbols or tree ends its forward paper track (a rename keeps it), so
Save first says how many closes the track holds and offers **Save as a copy**, which keeps the
track and saves the edit as a new blend. In **History**, an unsaved blend search candidate, crew
candidate, draft or deleted blend has **Open** (into the editor, unsaved) and **Save**, both from
the tree its newest run kept. Its "Top Sharpe of all runs" column is the best of every run, so it
flatters; the **Leaderboard** shows each row's backtest window (years and end date).

Pools can be **mixed**: give blends and catalog strategies a percentage of a pool, the agents
trade the rest, and Rebalance moves each sleeve to its target through the same risk checks.

**Allocating blends** split money across whole catalog strategies. Besides fixed, equal,
inverse-volatility, momentum and per-family shares, the **Correlation clusters** split groups
strategies whose returns move together (average correlation 0.7 or more) and gives each group the
same risk, inverse-vol inside it, so ten copies of one rule count as one bet. An optional **Kelly
cap** (off by default; half Kelly when on) holds the blend and each strategy to a fraction of
shrunk Sharpe over volatility, so strategies on very volatile names stay small. Every allocating
backtest reports its **effective bets**: how many independent bets its strategies really were
(N for uncorrelated strategies of equal risk, 1 for copies of one). The blend search can **drop
near-duplicates** before it enumerates sets, using only the in-sample bars.

| Blend editor | Pool mix |
|---|---|
| ![](docs/screenshots/blend-edit.png) | ![](docs/screenshots/pool-mix.png) |

### The Hive and the helper

The Agents tab shows the crew as 8-bit animals in an office: desks for traders, lab benches for
researchers, a lounge, a library and a blackboard. Click or box-select, drag an animal onto a desk
to give it a job, right-click to send the selection (an agent left idle on the floor heads back to
the lounge after 10 s), double-click to chat. The mouse wheel zooms (whole floor to 4x), dragging the floor pans,
shift-drag box-selects. Switching tabs keeps everyone where they were, and an agent with a job is
already at its desk. Each agent can be renamed and given an animal, colors, a role, a pool and a
blend.

Every agent card has a context meter with its own limit (click the number; 10K to 1000K, or the
default) and a reset: **Refresh context** summarizes the session into a fresh one, **Clear** starts
clean. The agent's skill file stays either way. With no `claude` CLI or login, every animal wears an
**UNEMPLOYED** tag; one whose last turn hit your plan's usage limit wears **DEMENTIA**. Click either
for one of a hundred reasons it won't work.

**Claude**, the helper in the bottom-right corner, answers questions about the app, switches tabs,
opens popups and walks over to point at things (Sonnet at medium effort by default, through your
own `claude` login). Drop Claude onto an agent, or let it wander over now and then while the
Agents tab is open: the two trade bubbles while the real conversation (two short exchanges on Haiku)
lands in that agent's chat window. Nothing said in any chat places an order.

| Agent editor | A helper visit | The visit in the agent's chat |
|---|---|---|
| ![](docs/screenshots/agent-editor.png) | ![](docs/screenshots/helper-visit.png) | ![](docs/screenshots/helper-visit-chat.png) |

| Zoomed in | No Claude attached |
|---|---|
| ![](docs/screenshots/hive-zoom.png) | ![](docs/screenshots/hive-unemployed.png) |

### Sound

Subtle UI sounds for hover, clicks, tabs, toggles, popups, success, errors and chat replies, from
Kenney's [Interface Sounds](https://kenney.nl/assets/interface-sounds) pack (CC0; credits in
`apps/desktop/public/sounds/CREDITS.md`). Settings has mute, a master volume and levels for hover,
interface and alerts. To swap a sound, drop an MP3 with the same name (`hover.mp3`, `click.mp3`,
...) into `%LOCALAPPDATA%\Beefmaster\sounds` and press Rescan in **System > Sounds**.

![Sound settings](docs/screenshots/settings-sound.png)

### Settings, light mode, fonts

Settings (gear in the title bar, or Ctrl+,): dark / light / system theme, five accent colors,
VS Code fonts or **ALPHAZEFA** (the squared interface font from *Ashes Unto Shadows*, SIL OFL 1.1),
text size, order confirmation, default account, start tab, refresh interval, sound levels and the
helper's model, effort and visits. Saved locally. The title bar also holds the **info scheduler**
(how often each feed refreshes) and the **action limiter** (risk limits and what agents may do).
The desktop window is frameless: the top bar is the title bar (drag to move, double-click to
maximize).

| Settings | Light theme | ALPHAZEFA font |
|---|---|---|
| ![](docs/screenshots/settings.png) | ![](docs/screenshots/agents-light.png) | ![](docs/screenshots/monitor-alphazefa.png) |
| **Trade (light)** | **Analyze (light)** | **Charts (light)** |
| ![](docs/screenshots/trade-light.png) | ![](docs/screenshots/analyze-light.png) | ![](docs/screenshots/charts-light.png) |

The Monitor shot shows the journal after paper orders: stock buys and a bull put spread fill;
a naked short call and a short stock order are rejected by `bm-risk`.

### Education

The **Education** tab teaches every part of the market Beefmaster touches in twelve short
lessons: stocks and orders (bid/ask, spread, slippage), indexes and ETFs, volatility and the VIX,
options basics, the Greeks, implied vs realized volatility, ten option strategies, position sizing
and drawdown, defined vs undefined risk and why there is no margin, backtesting traps (overfitting,
walk-forward, survivorship bias, costs) and five portfolio strategies. Each card has an **Expand**
button that opens a full page with original, interactive diagrams (sliders, order book, payoff
curves, drawdown). Every option diagram (option basics, the Greeks, strategies, the visualizer) has
a 2D and a 3D view of the same position, and its sliders drive both. Option numbers come from `bm-options` through the `option_surface` command, never
from TypeScript; stock-market illustrations use seeded made-up data.

The **options visualizer** (last card) has a 3D and a 2D view. In 2D the same grid shows as price
curves at four dates (today to expiry, with a hover readout per contract) and a heat map of every
price x date. In 3D it draws a rotatable surface of a strategy's P&L, value or any
Greek over stock price x days to expiry: drag to rotate, wheel to zoom, hover for exact values, with
sliders for strikes, volatility and rate. It is a small canvas renderer (no WebGL, no extra
dependency), so it works under the strict Tauri CSP and follows the dark/light theme.

| Lessons | Orders: walk the book | Strategies: iron condor |
|---|---|---|
| ![](docs/screenshots/education-home.png) | ![](docs/screenshots/education-orders.png) | ![](docs/screenshots/education-strategies.png) |
| **3D surface (dark)** | **3D surface, theta (dark)** | **3D surface (light)** |
| ![](docs/screenshots/education-surface3d.png) | ![](docs/screenshots/education-surface3d-theta.png) | ![](docs/screenshots/education-surface3d-light.png) |

### Connections

The **System** tab opens on a connection web: the app in the middle, then the paper broker, its
SQLite ledger, the optional Alpaca paper mirror, Yahoo market data, the trading and research
agents, the scheduler, the Claude CLI and your Claude login (plan and expiry; never keys or email).
Green is linked, gold has a caveat, dashed red is missing; click a node for the fix.

![Connection web](docs/screenshots/system.png)

### Strategy lab

`bm-lab` grid-searches the backtest catalog walk-forward (tune in-sample, score only the next
out-of-sample window) across index ETFs, mega-cap tech, high-beta names, biotech and the top
dollar-volume stocks, plus the options strategies: 90 symbols, about 28,000 backtests, after costs.
Results, method and caveats: [docs/STRATEGY-LAB.md](docs/STRATEGY-LAB.md); raw CSVs in `docs/lab/`.
Short version: 15-delta cash-secured puts and vol targeting held up out of sample; iron condors and
bull put spreads lost after costs; tuned parameters rarely beat the defaults. The agents get these
findings in every prompt ([docs/lab/AGENT-NOTES.md](docs/lab/AGENT-NOTES.md)). Options results use
synthetic prices, and today's tickers are survivors, so treat every number as optimistic.

```powershell
cargo run --release -p bm-app --bin bm-lab -- --universe all
# any list of tickers: --universe custom --symbols IWM,GLD,XLV
```

**Survivorship.** `bm-lab survivorship --date 2005-01-03` compares the S&P 500 members on that
date with today's list: in the membership file, 280 of today's 503 members joined after
2005-01-03 and 272 of that day's 495 members have since left, so a backtest on today's list holds
the winners from day one and never holds the losers (ticker changes count on both sides, so
these include renames). It also counts how many start-date members
the price chain still serves (most delisted names have no Yahoo history) and writes
`docs/lab/survivorship.md` and `survivorship_members.csv`. `--universe sp500pit --from <date>` runs
the factor baskets on the members as of `--from` instead of today's list; members without full
price history are counted in `sp500pit_members.csv`, never dropped silently, and the result is
still an upper bound. The Lab tab's **Survivorship** view shows the same counts.

```powershell
cargo run --release -p bm-app --bin bm-lab -- survivorship --date 2005-01-03
cargo run --release -p bm-app --bin bm-lab -- --universe sp500pit --from 2005-01-03
```

Round four asked for strategies averaging more than 5% a day over the last 6 months (9,614
configs: leveraged ETFs, top movers, short-dated long calls and puts, all-in sizing). None did out
of sample, by arithmetic or compounded mean; the best honest walk-forward result compounded about
0.3% a day. Scoreboard and reasons: [docs/lab/target-5pct.md](docs/lab/target-5pct.md).

```powershell
cargo run --release -p bm-app --bin bm-lab -- target --window 126 --holdout 42 --target-daily 0.05
```

The generated-rule studies run on SYNTHETIC prices with no download (`bm-lab generate --help`
lists them all); the walk-forward pools and their fresh-path confirmation (round 25, seeds 31001
and up, about 28 minutes):

```powershell
cargo run --release -p bm-app --bin bm-lab -- generate --walk-forward
cargo run --release -p bm-app --bin bm-lab -- generate --walk-forward --fresh
# the survivor blends day-traded on SYNTHETIC minute bars (10 paths, about 8 minutes)
cargo run --release -p bm-app --bin bm-lab -- generate --intraday
```

### Research reports (the Research dump)

Reports and research progress live in the **Research dump**, `docs/research-dump/`, which the
app shows in full, tables and charts included, in the Lab tab's Research dump view. Every report
is a new entry: each research round, study or batch of strategies gets its own, never an addition
to an earlier report. Title it `Round <N>, <topic>`. The report says what was tried, what worked,
what didn't, the numbers behind it, and which PR holds the code, in the shape of
`docs/research-dump/TEMPLATE.md`. The raw evidence stays in the repo (`docs/lab/`,
[docs/STRATEGY-LAB.md](docs/STRATEGY-LAB.md), [docs/RESEARCH.md](docs/RESEARCH.md)). Backtests,
synthetic crash tests and paper results don't guarantee live returns, and every report says which
kind of evidence it rests on. `bm-lab report` drafts the report (`docs/lab/REPORT.md`) from the
latest zoo, study and stress CSVs, every number taken from a named file. Rounds 1 to 26 were first
posted as GitHub issues and were moved into the dump whole; those issues are closed, and the list's
"From" column calls each one the original issue. An https link in a report opens in your browser
(the app opens only links a compiled-in report makes).

Every report must include charts as proof of work. `bm-lab report` draws them as SVGs in
`docs/lab/report/` (equity curves on real walk-forward folds, holdout CAGR and Sharpe vs SPY,
leave-out, synthetic crash tests, crash guards, unseen scenarios), each with its source file and,
where synthetic, a SYNTHETIC label. Then
`bm-lab dump add --id round-<N> --title "Round <N>, <topic>" --rounds <N> --body docs/lab/REPORT.md`
files it: the charts are copied into `docs/research-dump/img/` under their content hash, so each
report keeps the charts it was written with, and the app needs no network to show them.
`cargo test -p bm-lab` fails if an entry's file or a chart is missing. A report without charts
is not finished.

### Research agents and the Library

The **Lab** tab runs a second crew that only researches. Five agents in a hierarchy, each with an
`enabled` switch, a model (`opus`/`sonnet`/`haiku`) and an effort (`low`/`medium`/`high`) you can
change on its card. Defaults: the lead, Atlas, is **Opus + medium**; Quill and Sage are **Sonnet +
high**; Rook and Ember are Sonnet + high but **disabled**, so three agents work.

Press **Run research** with a goal and **every enabled researcher works on it**. By default each
works alone and writes its own paper. Give researchers the same **team** number and a **role**
(lead author, technical analyst, quant / backtester, risk analyst, macro / regime analyst, devil's
advocate, writer / editor) and the team writes one paper together: every member requests the tests
its role calls for, and the lead author writes it up with the whole team's evidence. An estimate bar
shows the phase, the step and the time left, learned from how long past rounds took. Atlas plans the
round and assigns each researcher or team a hypothesis; the researchers request backtests (catalog strategies, parameter overrides, at most 3
each); the app runs them and adds a 70/30 in-sample / out-of-sample split; the researchers write
findings; Atlas reviews and publishes at most 4 documents. A round is bounded (300K tokens, 600 s
per turn) and runs **only on demand**, never on the scheduler, because it spends your Claude
subscription usage. Agents get no tools (`--tools ""`), never touch the broker or credentials, and
use your own logged-in `claude` CLI (`--model`, `--effort`, never `--bare`). A CLI error (for
example a model your plan lacks) shows on that agent's card; switch its model and run again.

Each document is a strategy performance sheet: setup, CAGR / Sharpe / Sortino / max drawdown /
Calmar / trades / win rate against buy-and-hold of the traded symbol, in-sample vs out-of-sample,
an equity-curve chart, the agent's write-up, the lead's review, caveats, the research date, and its
**sources**: the Yahoo Finance daily bars for each symbol and the backtest method (derived from the
sheet, so older papers list them too), plus published works the author cites (marked as cited from
memory, not verified). The numbers come from the
backtest result, never from the agent's prose. Sheets are stored as JSON plus a generated **PDF**
(hand-written PDF writer, no dependency) under `<home>/research/docs/`; the **Library** view lists,
filters (agent, strategy), sorts (newest, Sharpe, CAGR) and renders them in the app, with **Open PDF**
(your OS viewer) and **Save PDF**. **Backtest these settings** opens the sheet's exact setup in the
Backtest tab (for the sweep, walk-forward, Monte Carlo and Compare), and **Open in Blend** opens it
as an unsaved allocating blend holding that one strategy. The split reuses the same parameters on both halves: it is not a
refit walk-forward (that is what `bm-lab` does).

![](docs/screenshots/lab-crew.png)
![](docs/screenshots/lab-document.png)
![](docs/screenshots/lab-document-sources.png)

## What it does

- **Paper broker** (`bm-broker`): accounts, multi-leg atomic fills (buy at ask, sell at bid,
  $0.65/contract), positions, marks, realized/unrealized P&L, expiry settlement, append-only
  SQLite journal.
- **Risk engine** (`bm-risk`), plain Rust, no LLM: no margin, no short stock, short calls only
  covered (shares or a long call), short puts only cash-secured, max position 5% of equity, max
  order notional 10%, max 10 positions, 2% daily loss halts the account, kill switch rejects
  everything. Agents propose; the rules dispose.
- **Market data** (`bm-data`): keyless Yahoo Finance history, quotes and option chains, cached
  locally (daily history refetches only the missing tail). Daily history falls back to Cboe (VIX
  family), FRED (yields, spreads, any `FRED:<SERIES>`), Tiingo (free `TIINGO_API_KEY`, delisted
  stocks included) and Stooq (`STOOQ_API_KEY`: Stooq has needed a key since March 2026, so
  without one it is skipped and the Connections web says why), and records which source served
  each symbol. Point-in-time S&P 500 membership (since 1996, from the MIT-licensed
  [fja05680/sp500](https://github.com/fja05680/sp500)) is cached weekly for survivorship checks.
- **Backtester** (`bm-backtest`): event-driven over daily bars, signal at close *t*, fill at open
  *t+1*, adjusted prices, commission and slippage, optional square-root market impact from the
  20 days of volume before each fill (`BacktestRequest::impact`, off by default), a test proving
  future bars are invisible.
  Metrics: total return, CAGR, vol, Sharpe, Sortino, max drawdown, Calmar, win rate, profit factor,
  exposure, trades, always against buy-and-hold.
- **Research catalog**: 24 strategies with citations, from [docs/RESEARCH.md](docs/RESEARCH.md):
  buy-and-hold, equal weight, 60/40, permanent portfolio, Faber GTAA, dual momentum, risk parity,
  volatility targeting, golden cross, MACD, Donchian/Turtle, time-series momentum, sector rotation,
  RSI(2), Bollinger reversion, turn-of-month, sell-in-May, covered call, cash-secured put, bull put
  spread, iron condor, collar, protective put, long straddle. Option strategies use synthetic
  Black-Scholes prices (VIX or realized vol), because there are no free historical option chains,
  and every such result says so.
- **Options** (`bm-options`): Black-Scholes-Merton with dividends, American pricing, all Greeks,
  implied vol, multi-leg risk profile (P&L at expiry and today, breakevens, max P/L, POP). Checked
  against Hull's textbook values (`cargo test -p bm-options reference_values`).
- **Five Haikus** (`bm-agents`): Mo (momentum), Rev (mean reversion), Vega (options), Maya
  (macro), and a risk-minded Chair who also trades the ensemble account. They run through **your
  own logged-in `claude` CLI** (`--model haiku`, stream-json; never `--bare`; the app never
  touches your login). Each agent's context is capped at 50K tokens and rotated with a summary. A
  shared blackboard carries ideas, backtest results, proposals, votes and fill/reject verdicts. A
  daily token budget (400K, crew-wide) pauses them.
- **Scheduler**: a crew cycle every 15 minutes during US regular hours (09:30–16:00 New York,
  Mon–Fri), marks every minute, daily-loss window rolls each trading day.
- **Broker seam** (`bm-alpaca`): a `Venue` trait and an Alpaca **paper** adapter with idempotent
  client order ids, per [docs/BROKERS.md](docs/BROKERS.md) (broker comparison: Alpaca recommended,
  Tradier runner-up). Live trading is out of scope by design.

## Run it

Requirements: Rust (stable), Node 22+, pnpm 10, and the [`claude`](https://claude.com/claude-code)
CLI **logged in** for the agents (run `claude` once and sign in, or `claude auth login`).

```powershell
pnpm install
```

```powershell
pnpm tauri dev
```

Or in a browser against the real backend (two terminals):

```powershell
cargo run -p bm-app --bin bm-server
```

```powershell
pnpm build; pnpm preview
```

Then open http://localhost:1420. `bm-server` listens on 127.0.0.1:1421 and only accepts browser
calls from local origins. State lives in `%LOCALAPPDATA%\Beefmaster` (override with
`BEEFMASTER_HOME`).

Agents tab: **One Haiku trade** runs one turn of `agent-1` (one simple stock buy on its own paper
account). **Run cycle now** runs the full 5-agent research, propose and ensemble cycle. Optional
Alpaca paper mirror: set `APCA_API_KEY_ID` / `APCA_API_SECRET_KEY` in your environment (paper keys
only).

## Verify

```powershell
cargo fmt --all --check; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace
```

```powershell
pnpm typecheck; pnpm check:ui; pnpm build
```

Live checks (network; the Haiku one needs `claude` logged in and spends a little usage):

```powershell
cargo test -p bm-data --test live -- --ignored
```

```powershell
cargo test -p bm-app --test solo -- --ignored
```

Screenshots: start `bm-server` and `pnpm preview`, then `pnpm screenshots` (uses Playwright; set
`CHROMIUM_PATH` to an installed Chromium or Edge to skip the browser download). `RUN_CYCLE=1`
also runs a real crew cycle first.

## Layout

```
crates/bm-core      shared types (ts-rs bindings for the UI)
crates/bm-data      Yahoo client + Cboe/FRED/Tiingo/Stooq fallbacks + cache
crates/bm-options   pricing, Greeks, IV, risk profile
crates/bm-risk      deterministic risk rules
crates/bm-broker    paper broker + SQLite journal
crates/bm-backtest  engine, metrics, strategy catalog, analytics, sweeps, walk-forward, Monte Carlo
crates/bm-chart     chart indicators and stats
crates/bm-blend     behavior trees (blends): evaluate, render for prompts, backtest
crates/bm-lab       walk-forward strategy lab (bm-lab binary)
crates/bm-agents    claude CLI adapter, trading crew, chats and helper visits, research crew + PDF sheets, rotation, budget, blackboard
crates/bm-alpaca    Venue trait, Alpaca paper adapter, parity mirror
crates/bm-app       AppService (one JSON dispatch), scheduler, bm-server
apps/desktop        Tauri shell (one `call` command) + SolidJS UI
docs/               ARCHITECTURE, RESEARCH (strategies, data, math), BROKERS, VISION, ROADMAP
```

## History

Fresh start in the same repo. The original 2023 plan is in git history at commit `b8feed8`.

## Not affiliated

Independent, non-commercial project. Not affiliated with Anthropic, Yahoo or Alpaca. Yahoo
Finance data is unofficial and for personal use. The Hive animals, the helper and the app icon are original pixel characters.

## License

[MIT](LICENSE)
