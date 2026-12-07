# Vision

## Goal
A trading system where language models contribute **judgment** (reading filings, news,
earnings calls and price structure, and forming a thesis) while **code** contributes
discipline (risk limits, execution, accounting). Measured honestly against simple baselines.

## Why an ensemble
- Single-model outputs are confident whether or not they're right.
- Independent models (different vendors, different training) fail differently. Agreement across
  them is a signal; disagreement is a reason to size down or skip.
- Cheap open-source models screen many tickers; expensive frontier models only look at
  the shortlist. (Same auto-mode routing idea as Anthro².)

## The decision loop (per trading window)
1. **Snapshot:** freeze one data bundle (prices, indicators, fundamentals, news headlines)
   with a hash. Every model sees the identical snapshot.
2. **Screen:** a cheap or local model ranks the universe and produces a shortlist.
3. **Analyze:** N analyst models (e.g. Claude, GPT, Gemini, an OSS model), each in fresh
   context, return a structured thesis: direction, conviction 0–1, horizon, entry, exit,
   invalidation level, and the evidence used.
4. **Reconcile:** deterministic code merges theses. Disagreement penalizes conviction.
5. **Verify:** a fresh verifier model checks the reconciled proposal against the snapshot. Do
   the cited numbers exist? Does the invalidation level make sense? Is anything hallucinated?
   Its output is a pass/fail verdict with findings, like Anthro²'s.
6. **Risk gate:** the risk engine (no LLM) sizes the order or rejects it.
7. **Execute:** submit to the broker (paper by default). Reconcile fills.
8. **Journal:** store everything for evaluation; repeated verifier findings become new
   deterministic checks.

## Success criteria (before any real money)
- Months of paper trading with a full journal.
- Beats or matches simple baselines (buy-and-hold index, equal-weight universe) after costs,
  with lower drawdown, over multiple regimes.
- Zero risk-rule violations; kill switch tested regularly.
- If it can't clear these, it stays a research tool. That is an acceptable outcome.

## Non-goals
- High-frequency trading, market making, or anything latency-sensitive.
- Leverage of any kind.
- Letting a model place orders directly.
