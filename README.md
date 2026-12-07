# Beefmaster

**An automated stock trader steered by an ensemble of large language models, kept on a short
leash by deterministic risk rules.**

> **Status: vision only. No trading code exists yet.**
> Beefmaster will be built with [Anthro²](https://github.com/caoboyeehaw/anthro-bit), our graphical
> multi-agent coding harness, once Anthro² is ready. This repo holds the intent and the design
> constraints so the build starts from a clear contract.
>
> **Not financial advice.** This is an experimental personal project. Markets can lose you
> money quickly; automated systems can lose it faster. Paper trading comes first, and it may stay
> that way.

## The idea
- Several LLMs from **different providers and open-source models** independently form a view
  on a ticker from the same data snapshot.
- Their proposals are **compared, not averaged**: disagreement lowers confidence instead of
  being smoothed away.
- A separate, **fresh-context verifier model** checks each proposed order against the data and
  the rules before it can be submitted (the same verification discipline Anthro² uses for code).
- A **deterministic risk engine**, plain code with no LLM in it, has the final say: position
  limits, loss limits, no margin, a kill switch. The LLMs propose; the rules dispose.
- Every decision, prompt, model version, data snapshot and outcome is **journaled**, so
  strategies can be evaluated honestly.

## Hard rules (inherited from the 2023 plan, still non-negotiable)
1. **Paper first.** Paper stocks → small real stocks → (much later, maybe) defined-risk options.
2. **Never margin.** No naked short options, no borrowed money. Options only as defined-risk spreads.
3. **Kill switch.** One action halts all trading and cancels open orders, from desktop or phone.
4. **Limits in code, not prompts.** Max position size, max daily loss, max open orders, and
   allowed tickers are enforced by the risk engine and can't be argued with.

## Planned stack
Tauri desktop dashboard (Rust + TypeScript) · Cloudflare Workers, Durable Objects, D1 and Cron
Triggers for the always-on market loop · Cloudflare AI Gateway for multi-provider LLM calls
(caching, spend limits, logs) · Workers AI and local models for cheap passes · Alpaca for market
data and paper and live brokerage · TA indicators for features.

See [docs/VISION.md](docs/VISION.md), [docs/ARCHITECTURE-SKETCH.md](docs/ARCHITECTURE-SKETCH.md)
and [docs/ROADMAP.md](docs/ROADMAP.md).

The combined plan for both projects (decisions, research, phases, handover) lives in
[anthro-bit/masterplan.md](https://github.com/caoboyeehaw/anthro-bit/blob/main/masterplan.md).

## History
This is a fresh start in the same repo. The original 2023 plan (Tauri options-spread trader
with backtesting and Sharpe-ratio parameter tuning) is kept in this repo's git history, at
commit `b8feed8`.

## License
[MIT](LICENSE)
