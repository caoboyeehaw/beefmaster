# Architecture sketch

A sketch, not a spec. It'll be refined when the build starts (with Anthro²).

```
            ┌───────────────────────── Cloudflare ─────────────────────────┐
 Cron ─────►│ Worker: market loop (market hours only)                      │
 Triggers   │   ├─ Durable Object per strategy: state, locks, idempotency  │
            │   ├─ AI Gateway ──► Claude / GPT / Gemini APIs (cached,       │
            │   │                 spend-limited, logged)                   │
            │   ├─ Workers AI ──► open-source models (screening, summaries)│
            │   ├─ Risk engine (plain TS/Rust→WASM, no LLM)                │
            │   ├─ D1: journal (decisions, theses, verdicts, orders, fills)│
            │   └─ R2: data snapshots (hashed), reports                    │
            └───────────────┬──────────────────────────────┬──────────────┘
                            │ broker API                   │ state + kill switch
                            ▼                              ▼
                     Alpaca (paper → live)          Tauri desktop dashboard
                                                     (Rust + TS), phone view
```

## Components
| Component | Responsibility | Notes |
|---|---|---|
| Market loop Worker | Runs each window: snapshot → screen → analyze → reconcile → verify → risk → execute | Cron Triggers; skips closed-market days |
| Strategy Durable Object | Single-writer state per strategy; prevents double orders | idempotency key = window + strategy |
| Data snapshotter | Pulls Alpaca bars, computes indicators, stores hashed bundle in R2 | every model sees the same hash |
| Analyst adapters | Provider-neutral thesis schema; fresh context per call | via AI Gateway for caching and spend caps |
| Verifier | Checks proposal vs snapshot; pass/fail + findings | different model from the analysts |
| Risk engine | Sizing, limits, allow-list, no-margin, max daily loss, kill switch | deterministic, exhaustively tested |
| Broker adapter | Orders, fills, positions; paper and live share one interface | live gated behind config + manual unlock |
| Journal | Everything, append-only | D1; exportable for analysis |
| Dashboard | Positions, P&L, theses, verdicts, kill switch | Tauri app; read-mostly |

## Thesis schema (draft)
```json
{
  "ticker": "XYZ",
  "direction": "long | flat",
  "conviction": 0.0,
  "horizon_days": 5,
  "entry": {"type": "limit", "price": 0.0},
  "exit": {"take_profit": 0.0, "stop": 0.0},
  "invalidation": "string",
  "evidence": [{"source": "snapshot:<hash>#field", "claim": "string"}],
  "model": "provider/model@version"
}
```
`direction` excludes `short` in early phases (no borrowing).

## Risk rules (initial values, all configurable *down*, never up without a code change)
- Paper only until the success criteria in VISION are met.
- Max position: 5% of equity. Max open positions: 10. Max daily loss: 2% → halt for the day.
- Allow-listed, liquid tickers only. No orders in the first or last 10 minutes of the session.
- No margin, no shorting, no options until the options phase. Options only as defined-risk spreads.

## Origins
The 2023 plan aimed at bullish vertical credit spreads with theta hedging, backtesting, and
Sharpe-optimized parameters. That survives as the **options phase** of the roadmap, behind
the same risk engine.
