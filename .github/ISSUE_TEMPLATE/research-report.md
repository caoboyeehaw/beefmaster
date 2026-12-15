---
name: Research report
about: Post a research round, study or strategy batch and what worked (one new issue per report)
title: "Research report: "
labels: ["research report"]
---

## Summary
What was tried and what came of it, in two or three sentences.

## What worked
Strategies or blends that held up, with the numbers (CAGR, Sharpe, max drawdown vs SPY) and the period.

## What didn't
What failed or didn't survive a check (holdout, leave-out, costs, crash test).

## Charts
Required: proof-of-work charts from `bm-lab report` (equity curves, holdout vs SPY, leave-out, crash tests). Embed the SVGs from `docs/lab/report/` pinned to a pushed commit: `![equity](https://raw.githubusercontent.com/caoboyeehaw/beefmaster/<sha>/docs/lab/report/equity.svg?sanitize=true)`. Label synthetic charts as synthetic.

## Evidence
Which kind: real-data walk-forward, holdout, synthetic crash scenarios, or paper track. Link the files in `docs/lab/` and the commands to rerun.

## Code
The PR and commits.

## Next
What the next round will try.

Backtests, synthetic tests and paper results don't guarantee live returns. Paper money only.
