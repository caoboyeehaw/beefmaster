# Real-broker integration: research and adapter design

Status: research and design only (2026-12-08). Nothing here is implemented. Beefmaster trades only
the in-app `PaperBroker` today. No live-money order path may be built until the safety gates in §6
exist and the user unlocks them by hand.

Evidence tags used below:
- **[src]**: stated by a source listed in §8, fetched 2026-12-08 via web search.
- **[mem]**: from prior knowledge, not re-verified on 2026-12-08. Check before relying on it.

Fees and terms change often. Re-check every number in §2 on the broker's own fee page before funding
an account.

---

## 1. What changed in 2026 that matters

1. **The PDT rule is gone.** On 2026-04-15 the SEC approved FINRA Rule 4210 amendments that replace
   the day-trading margin rules with intraday margin standards. The pattern-day-trader designation and
   the $25,000 minimum are eliminated; day trades are no longer counted. Effective 2026-06-04 per
   FINRA (Schwab said 06-08, E*TRADE 06-05). [src: FINRA RN 26-10, FINRA weekly archive 2026-04-22,
   Schwab, E*TRADE] Consequence: a small **margin** account can now open and close spreads the same
   day without the 3-in-5 trap. Brokers still require a margin account (typically ≥ $2,000) for
   spread approval (options level 3). A cash account cannot hold credit spreads at most brokers.
2. **Regulatory fees moved.** SEC Section 31 fee is $20.60 per $1M of sales from 2026-04-04 (it was
   $0.00 before that date in FY2026). [src: SEC fee advisory 2026-2] FINRA paused the Trading
   Activity Fee for trades 2026-10-01 to 2026-12-31, resuming 2027-01-01. [src: SR-FINRA-2026-021,
   IBKR page] The Options Regulatory Fee (ORF) is a per-contract exchange fee (about $0.02/contract
   at Tradier [src]); exchanges changed it temporarily in H1 2026. [src: SEC notice]
   OCC clearing is about $0.025/contract. [src: IBKR]
3. **Brokers court AI agents.** Alpaca ships an official MCP server and hosted OAuth MCP endpoints
   for Claude Code and others. [src] Webull ships "Agent Skills" and a CLI with multi-leg strategy
   orders. [src] tastytrade has an "Agent Quickstart" in its developer docs. [src] Robinhood
   announced "Agentic Trading" on 2026-05-26, but still publishes no official stock/options API. [src]
4. **IBKR consolidated its web APIs** into one "IBKR Web API". Retail access still goes through the
   local Client Portal Gateway (Java); direct OAuth 2.0 is only for licensed orgs, advisors and
   introducing brokers. The gateway blocks IBKR Lite accounts from 2026-10-30. [src]

---

## 2. Broker comparison

All prices US retail, per contract unless stated. "Reg" = Section 31 + TAF + ORF + OCC pass-through,
charged by every broker on top of commission.

### 2.1 Costs and account

| Broker | Stock | Equity option | Exercise / assignment | Platform / API / data fees | Minimum |
|---|---|---|---|---|---|
| **Alpaca** | $0 [mem] | $0 retail Trading API [src]; Broker-API changelog 2026-11-17 adds per-contract commission field for `mleg` (for partner brokers charging their own clients, not retail) [src] | $0 [mem] | API free. Market data: Basic free (IEX stocks, *indicative* options feed, "not for live trading decisions"); Algo Trader Plus ≈ $99/mo for full SIP + OPRA [src; price mem] | $0 to open; margin/L3 needs ≥ $2,000 [mem] |
| **Tradier** | Lite: $0 [mem] | Lite $0.35; Pro ($10/mo) $0; Pro Plus ($35/mo) $0; index opts $0.35 / $0.10 [src, rates "as of March 2026"] | $0 [mem] | API included on all tiers [src]. Real-time quotes/streaming included for funded accounts [mem] | $0; margin $2,000 [mem] |
| **IBKR Pro** | $0.005/sh, $1 min (Fixed) [mem] | $0.65 (premium ≥ $0.10), $0.50 / $0.25 lower premiums, $1 min per order; tiers down to $0.15 [src] | no commission on US exercise/assignment [src] | Market data subscriptions needed (OPRA ≈ $1.50/mo, waived over commission thresholds) [mem]. Web API: Pro only, not Lite [src] | $0; must be fully funded and activated before API use [src] |
| **Schwab (thinkorswim)** | $0 [mem] | $0.65 [mem] | $0 [mem] | API free; data free with account [mem] | $0 [mem] |
| **tastytrade** | $0 [mem] | $1.00 to open, $0 to close, cap $10/leg; index options excluded from cap [src] | $5 [mem] | API free; DXLink streaming free to funded customers [src] | $0 [mem] |
| **Webull** | $0 [mem] | equity options commission-free per QuantConnect; Webull table lists $0.10–0.65 + platform fees with $1 min in some regions (garbled) [src] | [unknown] | API free [mem] | $0 [mem] |
| **Robinhood** | $0 | $0 | $0 | **No official stock/options API.** Only a crypto API. Reverse-engineered clients violate expectations of support [src] | n/a |
| **E*TRADE (Morgan Stanley)** | $0 [mem] | $0.65, $0.50 at 30+ trades/qtr [mem] | $0 [mem] | API free [mem] | $0 [mem] |
| **Public.com** (newcomer) | $0 [mem] | $0 + **rebate** $0.06–0.18/contract, API trades qualify [src] | [unknown] | Individual API free "for now", personal non-commercial use only, may charge later [src, terms Feb 2026] | $0 [mem] |
| **TradeStation** | $0 [mem] | multi-leg $0.40 down to $0 by volume; promo "as low as $0" [src] | [unknown] | API free [mem] | $0 [mem] |

### 2.2 API capability

| Broker | Multi-leg via API | Paper / sandbox | Auth | Re-login | Streaming | Rate limits |
|---|---|---|---|---|---|---|
| **Alpaca** | Yes, `order_class: mleg`, up to 4 legs, L3 strategies incl. verticals, iron condors, butterflies; paper and live [src] | Free persistent paper account, same API, separate keys and host `paper-api.alpaca.markets` [src] | API key + secret headers; OAuth for third-party apps / hosted MCP [src] | **None** for API keys [mem] | WebSocket: trade updates; market data stocks + options (Basic 200 options quotes, Plus 1,000) [src] | Trading 200 req/min/account; data 200/min Basic, 10,000/min Plus [src] |
| **Tradier** | Yes, `class=multileg` (up to 4 legs) and `combo` [mem] | Sandbox `api.sandbox.tradier.com/v1`, delayed data [src] | Bearer token (personal access token) or OAuth 2 [mem] | Personal token does not expire [mem] | HTTP streaming + WebSocket for quotes and account events [mem] | ~120 req/min trading/market data, ~60 for some endpoints [mem; see docs.tradier.com rate-limiting] |
| **IBKR** | Yes (combo/BAG orders); conid lookups needed per leg [mem] | Paper account, needs funded live account first [src] | Retail: local Client Portal Gateway (Java) + browser login with 2FA; TWS API needs TWS/IB Gateway running [src] | **Yes**, gateway sessions expire daily and need a manual 2FA login [mem] | WebSocket via gateway; TWS socket API [mem] | Global ~10 req/s per session, per-endpoint pacing [src: pacing page; numbers mem] |
| **Schwab** | Yes, complex order strategies (VERTICAL, IRON_CONDOR, …) [mem] | **No sandbox for retail** [mem] | OAuth 2: access token 30 min, refresh token **7 days, no programmatic renewal** [src] | **Yes, every 7 days** via browser [src] | WebSocket streamer (quotes, option level 1, account activity) [mem] | Order limit set per app, suggested 120 orders/min [src]; other limits undocumented publicly |
| **tastytrade** | Yes, native multi-leg; order dry-run endpoint [mem] | Sandbox `api.cert.tastyworks.com`, separate creds, resets every 24 h, quotes 15-min delayed [src] | OAuth 2: refresh token → 15-min access token [src]; DXLink quote token 24 h [src] | No, if refresh token kept [src] | DXLink WebSocket (5 concurrent sessions max) + account streamer [src] | Documented; exceeding streamer caps fails, not throttles [src] |
| **Webull** | Yes: COVERED_STOCK, VERTICAL, iron condor example; `option-preview` [src] | Test environment on some regions [mem] | App key + secret, HMAC-SHA1 signed requests + token verified once in Webull app (2FA) [src] | Token reusable after first 2FA; docs disagree on 2FA rules [src] | MQTT/gRPC market data [mem] | [unknown] |
| **Robinhood** | No official API | No | n/a | n/a | n/a | n/a |
| **E*TRADE** | Yes, spreads via preview + place [mem] | Sandbox `apisb.etrade.com` (canned responses) [src/mem] | OAuth 1.0a, HMAC-SHA1 [src] | **Yes, daily**: token dies at midnight ET, idle 2 h inactivates it [src] | No streaming (polling only) [mem] | [unknown] |
| **Public.com** | Yes, multi-leg strategies [src] | No sandbox found [mem] | API secret → access token [mem] | [unknown] | [unknown] | [unknown] |
| **TradeStation** | Yes, multi-leg + OCO/OSO/brackets; v3 recommended [src] | SIM environment [mem] | OAuth 2 auth-code / PKCE; refresh tokens valid indefinitely by default (can rotate) [src]; access token ~20 min [src, community crate] | No, if refresh token kept [src] | HTTP chunked streaming quotes/orders [mem] | Documented per resource [src] |

### 2.3 Rust friendliness, terms, reputation

| Broker | Rust over plain HTTP | Official SDKs | Automated / LLM trading terms | Reliability reputation |
|---|---|---|---|---|
| Alpaca | Easiest: two headers, JSON REST, JSON/msgpack WS. `ureq` + `tungstenite` enough | Python, Go, JS, C# [mem]; official MCP server [src] | Built for algorithmic trading; officially promotes AI-agent trading via MCP, advises human review and paper-first [src] | Good API uptime; occasional market-open incidents and options-chain staleness reports on forum [src: forum thread titles] |
| Tradier | Easy: one bearer header, form-encoded POSTs, JSON | None official beyond docs; community libs [mem] | API-first broker, partner platforms (Option Alpha, etc.) automate on it [src] | Mixed: historical outage complaints at peak opens [mem] |
| IBKR | Hard: run Java gateway locally, keep session alive (`/tickle`), conid resolution, cert quirks | TWS API (Java, Python, C++, C#) [mem] | Algo trading allowed; strict pacing; data entitlements per user [mem] | Excellent execution; API ergonomics poor [mem] |
| Schwab | Medium: OAuth 2 + callback URL + 7-day human login | None official; community `schwab-py`, Rust crates `schwab_api`, `schwab-sdk` [src] | Personal-use API with app approval; no stated bar on automation [mem] | Inherited TDA infra; approval wait days–weeks [mem] |
| tastytrade | Medium: OAuth refresh + DXLink protocol (dxFeed JSON over WS) | JS (`@tastytrade/api`) official; Rust crate `tastytrade` community [src] | Allows automation; using the old quote-streamer endpoint violates dxFeed ToS [src] | Good; sandbox resets daily [src] |
| Webull | Medium: HMAC signing + SDK-shaped endpoints | Python, Java [mem]; CLI + agent skills [src] | Explicitly targets AI agents [src] | Newer API, less track record [mem] |
| Robinhood | Not viable | none | Unofficial use is unsupported and can break any day [src] | n/a |
| E*TRADE | Medium-hard: OAuth 1.0a signing, daily login, no streaming | Samples only [mem] | Allowed for personal use [mem] | Stable but dated [mem] |
| Public.com | Easy REST [mem] | Python SDK [mem] | **Personal, non-commercial only**; may start charging [src] | Young API [mem] |
| TradeStation | Medium: OAuth PKCE once, then unattended refresh | none official; community Rust crate `tradestation-api` [src] | Allows automation; integrations like Tradetron [src] | Good [mem] |

---

## 3. Scored table

Weights reflect *this* app: small account, defined-risk option spreads, 5 automated agents firing
every 15 min, Windows desktop, Rust, and the paper-first rule. Score 1–5, 5 = best.

| Criterion (weight) | Alpaca | Tradier | tastytrade | TradeStation | Schwab | IBKR | Webull | E*TRADE | Public |
|---|---|---|---|---|---|---|---|---|---|
| Unattended auth, no re-login (×3) | 5 | 5 | 4 | 4 | 1 | 1 | 4 | 1 | 3 |
| Paper/sandbox parity with live (×3) | 5 | 3 | 3 | 3 | 1 | 4 | 2 | 1 | 1 |
| Multi-leg spreads via API (×3) | 4 | 5 | 5 | 5 | 5 | 4 | 4 | 4 | 4 |
| Cost for ~1–2-lot spreads (×2) | 5 | 4 | 3 | 4 | 3 | 3 | 4 | 3 | 5 |
| Rust over plain HTTP (×2) | 5 | 5 | 3 | 3 | 3 | 1 | 3 | 2 | 4 |
| Options data via same vendor (×1) | 3 | 4 | 4 | 4 | 4 | 3 | 3 | 1 | 2 |
| Terms fit for agent trading (×1) | 5 | 4 | 4 | 4 | 3 | 4 | 5 | 3 | 2 |
| Reliability (×1) | 4 | 3 | 4 | 4 | 4 | 5 | 3 | 4 | 3 |
| **Weighted total (/80)** | **74** | **68** | **60** | **62** | **44** | **47** | **55** | **36** | **49** |

Robinhood is excluded: no official stock/options API.

### Recommendation

**Execution: Alpaca.** API-key auth never needs a human login, so the 15-min scheduler can run all
day. The free paper account uses the *same* endpoints and order model as live, which makes the
paper-vs-live parity period (§6) cheap and honest. `mleg` orders cover verticals and iron condors.
$0 commission keeps 1-lot spreads viable. Plain JSON over HTTP fits `ureq`. Alpaca's own agent
guidance (paper first, human review) matches our gates.

Caveat: Alpaca's free options feed is *indicative* and must not drive live decisions. [src]

**Runner-up: Tradier.** Native multileg, a never-expiring bearer token, simple REST, $0 options on
Pro ($10/mo), and real-time data included with a funded account. Weaker: sandbox has delayed data and
is not a full live mirror, and its reputation at the open is mixed. Use it if Alpaca's L3 approval or
fills disappoint.

Avoid for this app: **Schwab** and **E*TRADE** (forced human re-login every 7 days / every day, no
real sandbox), **IBKR** (local Java gateway + daily 2FA; great broker, wrong shape for an unattended
Rust desktop app), **Robinhood** (no API).

### Market data

- **Paper phase:** keep `bm-data::Yahoo` for history and chains. Optionally add Alpaca Basic for
  stock quotes. Do not use indicative options quotes for anything that will reach live.
- **Live phase:** use **Alpaca Algo Trader Plus (OPRA + SIP)** so marks, risk checks and execution
  share one vendor and one clock. Cheaper alternative: a funded Tradier account's included real-time
  options quotes as a data-only source (execution stays on Alpaca). Either way the risk engine must
  use the same quotes for limit pricing and for marks.
- Yahoo stays the backtest/history source; it is not a live-trading feed.

---

## 4. Gap analysis: paper broker vs a real broker

The current `OrderRequest` has no price; `PaperBroker::submit` fills instantly at the mark and
returns `Filled | Rejected`. A real broker differs in four ways the core types must absorb first:

1. **Limit price.** Spreads must go as a *net* limit order (net debit or credit per spread), never
   market. Add `limit: Option<f64>` (net per unit, signed: + debit, − credit) and
   `tif: Day` to `OrderRequest`. The paper broker should then also honor the limit (fill only if mid
   is at or better), which improves paper realism before any live work.
2. **Async lifecycle.** Add statuses `Pending`, `Accepted`, `PartiallyFilled`, `Canceled`,
   `Expired`. `Filled`/`Rejected` stay terminal.
3. **Client order id.** Add `client_order_id: String` (see §5.3).
4. **Ratio.** Multi-leg at Alpaca/Tradier is expressed as a per-leg ratio times an order qty. Our
   `qty` per leg maps to `ratio = leg.qty / gcd(all leg qtys)`, `order_qty = gcd`.

These are `bm-core` changes owned by the orchestrating session, not by a broker adapter.

---

## 5. Adapter design

### 5.1 Crate layout

```
crates/bm-broker
  src/paper.rs        PaperBroker (today's code), implements Broker
  src/live/mod.rs     LiveBroker<C: Venue> : Broker   (journal, reconciliation, gates)
  src/live/alpaca.rs  AlpacaVenue : Venue             (HTTP + WS only, no policy)
  src/live/tradier.rs TradierVenue : Venue            (later, only if needed)
```

Two layers on purpose. `LiveBroker` owns everything venue-independent: idempotency, the SQLite
journal, reconciliation, gates, kill switch. `Venue` is a thin translation of one broker's wire
format. This keeps safety logic in one place and testable against a fake venue.

### 5.2 Traits (design, not code to paste)

```rust
/// What bm-app sees. Same surface for paper and live.
pub trait Broker {
    fn mode(&self) -> Mode;                          // Paper | Live
    fn accounts(&self) -> Vec<Account>;
    fn account(&self, id: &str) -> Option<Account>;
    /// Risk check, then send. Returns immediately; live orders are usually `Pending`.
    fn submit(&mut self, req: OrderRequest, quotes: &MarkSource, limits: &RiskLimits) -> Order;
    fn cancel(&mut self, order_id: &str) -> Result<Order>;
    fn mark(&mut self, quotes: &MarkSource);
    fn roll_day(&mut self, now: i64);
    /// Pull broker truth and fix local state. No-op for paper.
    fn reconcile(&mut self) -> Result<ReconcileReport>;
    fn set_kill_switch(&mut self, on: bool);         // live: also cancels all open broker orders
    fn kill_switch(&self) -> bool;
    fn orders(&self, account: Option<&str>, limit: usize) -> Vec<Order>;
    fn journal(&self, limit: usize) -> Vec<JournalEntry>;
    fn log(&mut self, kind: &str, account: Option<&str>, summary: &str, data: Value);
}

/// One broker's wire protocol. No risk, no journal, no retries beyond transport.
pub trait Venue {
    fn place(&self, o: &VenueOrder) -> Result<VenueAck, VenueError>; // carries client_order_id
    fn get_by_client_id(&self, coid: &str) -> Result<Option<VenueOrderState>, VenueError>;
    fn cancel(&self, venue_id: &str) -> Result<(), VenueError>;
    fn cancel_all(&self) -> Result<(), VenueError>;
    fn open_orders(&self) -> Result<Vec<VenueOrderState>, VenueError>;
    fn fills_since(&self, cursor: &str) -> Result<(Vec<VenueFill>, String), VenueError>;
    fn positions(&self) -> Result<Vec<VenuePosition>, VenueError>;
    fn balances(&self) -> Result<VenueBalances, VenueError>;
    fn clock(&self) -> Result<MarketClock, VenueError>;
}
```

`VenueError` distinguishes `Rejected(reason)` (broker said no: terminal), `RateLimited(retry_after)`,
`Transport` (unknown outcome), `Auth` (stop everything, surface in UI). Only `Transport` on `place`
is ambiguous; §5.3 resolves it.

`bm-app` holds `Box<dyn Broker>` and the existing six paper accounts stay paper forever. A live
account is a *seventh* account with `mode = Live`, so agents never "become" live by a config flip.

### 5.3 Idempotency

- `client_order_id = "bm-{account}-{ulid}"`, created **before** the first network call and written
  to the journal with status `Pending` in the same SQLite transaction that reserves risk budget.
- Alpaca `client_order_id` (≤ 128 chars, unique per account) and Tradier `tag` carry it. [mem]
- On `Transport` error or timeout during `place`: do **not** resend blindly. Call
  `get_by_client_id`. Found → adopt its state. Not found after 2 checks over ~5 s → resend with the
  *same* id (the broker rejects a duplicate id, so a double fill is impossible).
- On app restart: every journal row in `Pending` is resolved by `get_by_client_id` before the
  scheduler may run.
- One in-flight order per account per underlying. A second proposal for the same underlying waits or
  is dropped. This stops the 5 agents from racing.

### 5.4 Reconciliation

Broker is the source of truth for orders, fills, positions and cash. Local SQLite is a cache plus an
audit log.

Event sources, in order of trust:
1. **Trade-updates WebSocket** (Alpaca `trade_updates`): `new`, `partial_fill`, `fill`, `canceled`,
   `expired`, `rejected`, `replaced`. Applied as they arrive, keyed by `client_order_id`.
2. **Polling** every 30 s while any order is open, and every 5 min otherwise: `open_orders`,
   `fills_since(cursor)`, `positions`, `balances`.
3. **Full reconcile** at startup, after any WS reconnect, after the kill switch, and at 16:05 ET.

Reconcile algorithm:
- Apply fills idempotently by `(venue_fill_id)`; store the cursor.
- Recompute local positions from fills, then diff against `venue.positions()`. Any qty mismatch, or
  a position the app never opened (manual trade, assignment, exercise) → write a `reconcile` journal
  row, adopt broker qty, and **halt the live account** until the user acknowledges in the UI.
- Diff cash vs `balances()`; tolerance $0.01 + known pending fees. Larger diff → halt + journal.
- Assignment / exercise on a short leg (the classic spread risk) shows up as an unexpected stock
  position: halt, notify, never auto-trade around it. The user decides.

### 5.5 Partial fills and rejections

- Multi-leg orders at Alpaca/Tradier fill as a package, but a package *quantity* can partially fill
  (2 of 3 spreads). Treat `filled_qty < qty` as `PartiallyFilled`; positions reflect filled units
  only. Risk budget holds the unfilled remainder until terminal.
- Live orders are `Day` limit orders. Unfilled after N minutes (default 10) or at 15:50 ET → cancel.
  No automatic re-pricing chase. Agents may propose again next cycle with a fresh limit.
- Never leg into a spread with separate single-leg orders. If the venue cannot place the package,
  reject locally.
- Broker rejection → `Rejected` with the broker's reason text in `reject_reasons`, journal row,
  and the reason goes back to the agents' blackboard so they stop repeating it. Three broker rejects
  in one day on a live account → auto-halt that account.
- Bm-risk runs **before** the venue. The broker's own buying-power check is a second net, not the
  first.

### 5.6 Secrets on Windows

- Store API key/secret in **Windows Credential Manager** (generic credential, target
  `beefmaster/alpaca/live/<account>`), via the `keyring` crate's Windows backend (DPAPI, per-user).
  Paper keys use a separate target. Live and paper never share a credential entry.
- Entered once through a Settings dialog. Never written to the repo, SQLite, logs, the journal,
  agent prompts, the blackboard, crash dumps, or the HTTP API of `bm-server`.
- `bm-agents` never receives keys and never calls the broker. It only returns proposals (already the
  architecture rule).
- Redact `Authorization`, `APCA-API-*` headers in any HTTP debug log.
- Add `*.env`, `secrets*`, `*.key` to `.gitignore` as defense in depth; the design uses none of them.
- Prefer Alpaca keys created with the narrowest scope offered; rotate on any suspected leak. "Delete
  live credentials" button in Settings removes the Credential Manager entry.

---

## 6. Safety gates before any live trading

All gates are deterministic Rust in `LiveBroker`, below the agents and above the venue. None can be
changed by an agent or by `bm-server` HTTP; changes only through the desktop UI with the user present.

1. **Separate manual unlock.** Live mode is off on every launch. To arm it the user opens Settings →
   Live trading, types the account's last 4 characters and the phrase `TRADE REAL MONEY`, and sets an
   expiry (max end of today). Arming is journaled. Disarm on expiry, on app close, and on any `Auth`
   error.
2. **Tiny size caps, hard-coded floors** that config can only make stricter:
   - max 1 contract per leg, max 4 legs per order;
   - max loss per order ≤ $100 and ≤ 2 % of live equity;
   - max 3 open live positions; max 5 live orders per day;
   - daily realized+unrealized loss ≥ $150 → halt until next day;
   - defined-risk only (already a bm-risk rule); no 0DTE; no index options; underlying allow-list.
3. **Kill switch that reaches the broker.** UI button and `kill_switch` command: set local halt →
   `venue.cancel_all()` → poll `open_orders` until empty (retry 3× with backoff) → full reconcile →
   journal. If cancel fails, show a red banner with the broker's web URL so the user can cancel by
   hand. The kill switch never closes positions automatically (closing spreads at a bad price is its
   own risk); a separate "flatten" button asks for confirmation.
4. **Paper-vs-live parity period.** Before arming is even offered: ≥ 20 trading days with the same
   agents placing identical orders on an **Alpaca paper** account (same venue code path, paper host)
   in parallel with `PaperBroker`. Require: zero unreconciled diffs, zero idempotency incidents,
   fill-price slippage vs our mark within a set tolerance, and no unhandled venue error. The parity
   report is a UI screen; it gates the unlock button.
5. **Human-in-the-loop start.** For the first 10 live orders, each order needs a click to confirm in
   the UI (agent rationale, legs, limit, max loss shown). After that, auto mode may be enabled
   separately.
6. **Market-state guard.** Only send live orders inside 09:35–15:45 ET on days `venue.clock()` says
   are open; no orders on stale quotes (> 5 s old) or when the bid-ask of any leg is wider than a set
   percent of mid.
7. **Fail closed.** Any reconcile mismatch, WS gap without successful re-sync, rate-limit storm, or
   clock skew > 2 s → halt live account, keep paper running.
8. **Audit.** Every live submit, cancel, fill, reject, arm, disarm and kill is an append-only
   journal row with the agent's rationale. Export to CSV for tax and review.

---

## 7. Suggested order of work (when the time comes)

1. `bm-core`: limit price, TIF, async statuses, `client_order_id` (§4). Teach `PaperBroker` to
   respect limits.
2. `Broker` trait; make `PaperBroker` implement it; `bm-app` uses `Box<dyn Broker>`.
3. `LiveBroker` + fake `Venue` for tests (partial fills, timeouts, duplicate ids, assignment).
4. `AlpacaVenue` against the **paper** host only. Credential Manager storage.
5. Parity period (§6.4). Then, and only then, the live unlock UI.

---

## 8. Sources (all retrieved 2026-12-08)

- FINRA Regulatory Notice 26-10, intraday margin standards replacing day-trading rules (Apr 2026):
  https://www.finra.org/rules-guidance/notices/26-10
- FINRA weekly archive 2026-04-22 (effective date June 4):
  https://www.finra.org/compliance-tools/weekly-archive/04222026
- Federal Register notice of filing, 2026-04-17: https://www.federalregister.gov/documents/2026/04/17/2026-07485
- Schwab PDT summary: https://advisorservices.schwab.com/story/introduction-to-pattern-day-trader-rules
- E*TRADE PDT change (06/05/26): https://us.etrade.com/knowledge/library/margin/pattern-day-trading-rule-change
- SEC Section 31 fee advisory FY2026 ($20.60/M from 2026-04-04): https://www.sec.gov/rules-regulations/fee-rate-advisories/2026-2
- FINRA TAF pause Oct–Dec 2026, SR-FINRA-2026-021: https://www.finra.org/sites/default/files/2026-09/SR-FINRA-2026-021.pdf
- Alpaca options commission support article: https://alpaca.markets/support/what-are-the-commission-fees-per-option-contract
- Alpaca changelog 2026-11-17, mleg commission (Broker API): https://docs.alpaca.markets/us/changelog/2026-11-17-mleg-commission-22e86f7
- Alpaca Level 3 / multi-leg: https://docs.alpaca.markets/us/v1.1/docs/options-level-3-trading ,
  https://alpaca.markets/blog/level-3-options-trading-now-available-with-alpacas-trading-api/
- Alpaca market data plans and limits: https://docs.alpaca.markets/us/docs/about-market-data-api
- Alpaca rate limits: https://docs.alpaca.markets/docs/rate-limits
- Alpaca agent tools / MCP: https://docs.alpaca.markets/us/docs/agentic , https://github.com/alpacahq/alpaca-mcp-server
- Alpaca forum (options chain staleness): https://forum.alpaca.markets/t/options-chain-frozen/19462
- Tradier pricing (rates as of March 2026): https://tradier.com/individuals/pricing ,
  https://trade.tradier.com/options-traders/
- Tradier sandbox base URL: https://apis.io/providers/tradier/ ; rate limiting: https://docs.tradier.com/docs/rate-limiting
- IBKR Web API intro and OAuth scope: https://www.interactivebrokers.com/docs/web-api/v1/introduction ,
  https://www.interactivebrokers.com/docs/web-api/authentication/oauth-2/introduction
- IBKR Web API changelog (Lite block from 2026-10-30): https://www.interactivebrokers.com/campus/ibkr-api-page/web-api-changelog/
- IBKR options commissions: https://www.interactivebrokers.com/en/pricing/commissions-options.php
- IBKR pacing: https://www.interactivebrokers.com/docs/web-api/v1/pacing-limitations
- Schwab token lifetimes (third-party, citing TraderAPI@Schwab.com): https://github.com/48n116w/tda_to_schwab ,
  https://rdrr.io/cran/schwabr/man/schwab_auth2_refreshToken.html , https://www.quantvps.com/blog/schwab-api-thinkorswim-guide
- tastytrade fees: https://tastytrade.com/commissions-and-fees
- tastytrade API: https://developer.tastytrade.com/docs/agent-quickstart/ ,
  https://developer.tastytrade.com/docs/concepts/streaming/ , https://developer.tastytrade.com/docs/guides/rate-limits-and-backoff/
- tastytrade quote-streamer ToS note: https://github.com/tastyware/tastytrade/issues/142
- Webull OpenAPI options and auth: https://developer.webull.com/apis/docs/trade-api/options ,
  https://developer.webull.com/apis/docs/authentication/overview , https://developer.webull.com/apis/docs/AI-friendly-Resources/skills/
- Webull via QuantConnect: https://www.quantconnect.com/docs/v2//cloud-platform/live-trading/brokerages/webull
- Robinhood crypto API only: https://robinhood.com/us/en/support/articles/crypto-api ;
  Agentic Trading (2026-05-26): https://finance.yahoo.com/markets/stocks/articles/robinhood-now-lets-ai-trade-001000698.html
- E*TRADE OAuth token lifetime: https://apisb.etrade.com/docs/api/authorization/renew_access_token.html ,
  https://developer.etrade.com/getting-started/developer-guides
- Public.com API and rebates: https://public.com/api , https://public.com/documents/individual-api-program ,
  https://www.nerdwallet.com/investing/reviews/public
- TradeStation refresh tokens and options API: https://api.tradestation.com/docs/fundamentals/authentication/refresh-tokens/ ,
  https://apis.io/apis/tradestation/tradestation-options-api/ , https://www.tradestation.com/promo/pricing/
