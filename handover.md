# Handover: blend mode and strategy research

Paste the prompt below into a new session to pick the work up. The rest of this file is the
background it points to.

## Prompt

> You are continuing research on beefmaster (https://github.com/caoboyeehaw/beefmaster), a
> Tauri 2 + Rust + SolidJS paper-trading app. Read `CLAUDE.md`, `docs/ARCHITECTURE.md`,
> `handover.md` and the last rounds of `docs/STRATEGY-LAB.md` first, and follow `CLAUDE.md`'s
> rules: paper money only, risk limits live in `bm-risk`, every order goes through
> `PaperBroker::submit`, generated TS bindings are never hand-edited, and the UI is flat and
> square. Never enable live trading or a live broker host, and avoid put strategies in blends.
>
> The goal: keep finding the highest-Sharpe and most aggressive strategies and blends that
> survive honest tests, and keep Blend mode able to run and show the backtest history of every
> blend. Work in rounds. Each round adds a small set of methods fixed before its run (as consts
> with doc comments), reruns the lab steps it touches, updates `docs/STRATEGY-LAB.md` and
> `docs/lab/report/progress.csv`, and passes the checks in `CLAUDE.md`. Then push to a branch,
> open a PR into main, run `bm-lab report --pr <PR URL>`, commit the report, and file it as a
> **new** entry in the Research dump (`bm-lab dump add --id round-<N> --title "Round <N>, <topic>"
> --rounds <N> --body docs/lab/REPORT.md`), with its charts. Never post reports as GitHub issues,
> and never add a report to an earlier entry. Merge into main once
> both CI checks pass (lint/test/typecheck/build, and the Windows installer).
>
> Round 25 is the last finished round. Start round 26 from the "Next ideas" list in
> `handover.md`.

## Where things stand (Dec 15, 2026, after round 25, merged into main)

- **Catalog:** 100 strategies in `bm-backtest`, plus 7,228 generated rules in
  `strategies/generated.rs`. The consensus rules S106 to S111 are in `consensus.rs`.
- **Blend mode:** `bm-blend`, 26 templates, including the survivor pool (`survivor_pool(n)`,
  read from `docs/lab/generated/survivors.csv`), SPY-core, covered-call core and the `idle` and
  `members` allocator options. Every blend's backtest history is viewable in the app.
- **Reports:** every round's report is in the Research dump, `docs/research-dump/` (the Lab
  tab's Research dump view): rounds 1 to 26, moved there from GitHub issues #3, #5, #7, #9, #11
  and #13 with their charts. `docs/lab/REPORT.md` is the latest full report.

## Main findings so far

**Real prices** (`docs/lab/study`; picked on 2008 to 2020 data by a rule fixed beforehand, scored
2021 to Dec 2026):
- The pre-declared aggressive pick, the trailing-CAGR top 5 (`zoo:top_cagr:top5:lb3`), made
  26.5% a year against SPY's 13.5%: $100k became about $402k against about $212k.
- Its Sharpe is 0.74 against SPY's 0.82, and in 2022 it lost 26% against SPY's 18%.
- About 73% of its profit came from Micron and Nvidia trades. Without those two it made 12.4% a
  year, below SPY. The universe is today's survivors, so the result has survivor bias, and the
  option strategies use synthetic option prices.

**Synthetic prices** (the generator's paths, not market data):
- The survivor pool (top 30 of 50 survivors, equal weight) beats SPY on held-out paths: Sharpe
  0.34 against 0.14, worst drawdown 34% against 86%. A fresh sealed holdout confirmed it
  (round 23).
- The survivors were picked with hindsight. Picked from the past only (walk-forward), the best
  pool is the shrunk pool (round 24), or the combo pool (round 25). Both score about 0.27
  Sharpe on fresh paths, against round 23's 0.21, SPY's 0.07 and the hindsight pool's 0.38.
- Chasing trailing growth fails every time it is tried: the growth pool scored 0.05 with a 52%
  drawdown.
- A wider or concentrated pool, rank consistency, and putting idle cash in SPY all lose most of
  the crash protection, or add nothing.

## How to run

```bash
export ORT_SKIP_DOWNLOAD=1
L="cargo run -q --release -p bm-app --bin bm-lab --"   # not -p bm-lab: that leaves a stale binary
$L stress
$L generate                      # the generator and survivors.csv
$L generate --blend
$L generate --robust
$L generate --walk-forward       # about 32 min
$L generate --walk-forward --fresh   # about 28 min, seeds 31001 and up
$L generate --costs              # about 3 min
$L generate --holdout            # about 39 min (--pool-only is about 75 s)
$L generate --holdout --fresh    # about 30 s, seeds 23001 and 27001
$L report --pr <PR URL>          # 15 charts into docs/lab/report and docs/lab/REPORT.md
$L dump add --id round-<N> --title "Round <N>, <topic>" --rounds <N> --body docs/lab/REPORT.md   # file it in the Research dump
```

Run long steps in the background (`nohup setsid bash script.sh > log 2>&1 < /dev/null &`), and
poll the log.

## Gotchas

- The real-data hosts (Yahoo, Cboe, FRED, Tiingo, Stooq) are blocked from the cloud sandbox.
  Real-price results come only from the files already in `docs/lab/zoo` and `docs/lab/study`, or
  from a cache filled on a machine that can reach them: `bm-lab fetch --universe all` (add
  `TIINGO_API_KEY` for delisted stocks, `STOOQ_API_KEY` to turn Stooq on), then copy
  `BEEFMASTER_HOME/cache` over. raw.githubusercontent.com is reachable, so the S&P 500
  membership file (`bm_data::membership`) downloads from the sandbox; prices for it do not.
- Stooq's key parameter name (`STOOQ_KEY_PARAM` in `bm-data/src/sources.rs`) is unconfirmed.
- Rerunning `generate` changes the survivors. That moves pinned numbers in tests (for example
  the gen_0001 pin in `crates/bm-app/src/generated_tests.rs`), so update them.
- CI uses the newest stable Rust; run `rustup update stable` first so clippy matches.
- The `bm-agents` research_tools test is flaky; rerun it once before treating it as a failure.
- `bm-risk` refuses margin, so levered blends are lab-only. Don't loosen a risk limit.
- Never force-push.
- Exclude `beefmaster-desktop` from clippy and tests in a headless sandbox:
  `cargo clippy --workspace --exclude beefmaster-desktop --all-targets -- -D warnings`.

## Next ideas (round 26 and on)

1. Make the combo or shrunk pool a Blend mode template that refits yearly from the past only,
   so the app can run the no-hindsight pool itself, not just the hindsight survivor pool.
2. Narrow the gap to the hindsight pool by pooling evidence across assets in one path: score a
   rule's entry logic on every asset it can trade, not just its own.
3. A growth tilt that keeps the crash protection: the combo pool plus a small fixed SPY core
   (20% to 40%), judged on the fresh paths and the sealed holdout.
4. Covered calls on the pool's stock members, with no puts, to add income while the pool sits
   in cash.
5. When real data can be fetched again, rerun `docs/lab/study` with the pool, and test it
   without MU and NVDA to check how much it leans on a few winners.
