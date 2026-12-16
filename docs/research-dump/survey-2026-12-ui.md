# Beefmaster desktop UI: research workflow review

> Web and code survey from 16 December 2026, written ahead of pull requests 17 to 21. It is not a lab round: no strategy was run for it. Facts from vendor pages and papers are as those sources stated them, and prices and limits may have changed since.

Scope: code reading only of `/home/claude/beefmaster` (Dec 16, 2026 checkout, HEAD `013b856`). Nothing was run or edited.
Files read: `README.md`, `CLAUDE.md` (there is no `DESIGN.md`; the UI rules are in `CLAUDE.md`), `handover.md`,
`apps/desktop/src/tabs/{Lab,Research,Backtest,BacktestCompare,BacktestRobust,Blend,BlendBoard,BlendHistory,BlendReport,BlendZoo,ZooGenerated,ZooSweep}.tsx`,
`tabs/blend/WalkForward.tsx`, `components/MixEditor.tsx`, the pool card in `tabs/Monitor.tsx`, `lib/btHistory.ts`, `lib/store.ts`,
and the backend code they reach (`crates/bm-app/src/{lib,research,blends,blend_history,blend_track,feeds}.rs`, `crates/bm-lab/src/dump.rs`,
`crates/bm-agents/src/{research,doc}.rs`, `crates/bm-backtest/src/{montecarlo.rs,strategies/mod.rs}`, `docs/research-dump/*`, `docs/lab/report/progress.csv`).

The loop the app is meant to serve: hypothesis -> test -> report -> blend -> paper trade, with every number resting on an honest backtest.

## 0. Do the commands the UI calls exist?

Yes. I pulled every literal `call("...")` / `call<T>("...")` command name from `apps/desktop/src` (102 names) and checked each against the
match arms in `crates/bm-app/src` (`AppService::dispatch` in `lib.rs:190` and the prefix dispatchers it hands off to: `research_dispatch`
`research.rs:35`, `zoo::dispatch`, `generated_dispatch`, `sweep_dispatch`, `track_dispatch` `blend_track.rs:1132`, sounds, speech).
None is missing. The one dynamic call (`Settings.tsx:242`, `call(cmd, ...)`) is a speech command routed by the `speech_` prefix.

The reverse: `run_blend_tracks` (`blend_track.rs:1150`, "book due closes now") is in dispatch but no UI calls it.

## 1. Dead ends between the research steps (highest value, no new backend command)

The tabs each do their own step well, but several hand-offs stop.

1a. **A Library sheet cannot be re-run or turned into a blend.** The sheet (`Lab.tsx:334-408`) shows strategy, symbols, period and the exact
parameters (`Lab.tsx:365-368`), but its bar has only Back, Open PDF and Save PDF (`Lab.tsx:343-347`). The owner can't press "Backtest
these settings" (to see Robustness: walk-forward, Monte Carlo, sweep) or "Add to a blend". The Research tab's "Backtest this"
(`Research.tsx:235`) only sends a strategy id: `backtestSeed` is a bare string (`store.ts:52`), and `Backtest.tsx:78` resets to the strategy
defaults, so a sheet's params, symbols and dates would be lost even if a button existed. Fix: make the seed a partial `BacktestRequest`
(strategy, params, symbols, start, end), and add "Backtest these settings" and "Open in Blend" (one ALLOCATE sleeve with these params) to the
sheet bar. UI only.

1b. **Generated rules can't reach the Backtest tab.** `ZooGenerated.tsx` runs a gen rule through `generated_run` and shows only CAGR, Sharpe,
max DD, an equity curve, drawdown and yearly returns (`ZooGenerated.tsx:217-244`). The Backtest tab's strategy list is the catalog plus
blends only (`Backtest.tsx:48`, `:197-206`), and `setBacktestSeed` ignores ids it doesn't list (`Backtest.tsx:78`). The backend already
resolves `gen_` ids in the plain `backtest` command (`bm-backtest/src/strategies/mod.rs:117-127`). So the 7,228 generated rules, which hold
the lab's best findings, get no sweep, walk-forward, Monte Carlo or Compare in the app. Fix: an "Open in Backtest" button in `GenDetail`, and
let the Backtest tab accept a `gen_` id (build its `StrategyInfo` from the `GenRow`: symbols, no params). UI only.

1c. **Unsaved candidates in Blend History can't be opened or saved.** Search candidates, drafts and crew-proposed blends land in History under
`search-*` / `unsaved-*` ids (`BlendHistory.tsx:236`; crew crash tests in `research.rs:795-819`). But "Crash test" and "Open blend" render
only when the blend is saved (`BlendHistory.tsx:269-272`), and `onOpenBlend` looks the id up among saved blends (`Blend.tsx:580`). Every
run carries the blend's JSON (`bindings/BlendRun.ts`, `blend_json`), and no UI code reads it (grep finds no use). So a candidate the
research crew found and crash-tested is visible but can't be turned into a blend. Fix: "Open as draft" on a candidate's run, which parses
`blend_json` and calls `open(b, false)`. UI only.

1d. **Research findings don't link to the objects they talk about.** The dump's reports name blends and rules ("Workhorse", `gen_6318`,
`round-26.md`), but `DumpReport` (`Lab.tsx:450-475`) only renders markdown. A link opens if it is https; anything else shows "is a path in
the repository" (`Lab.tsx:454-457`). The Research catalog's about page links to crew sheets (`Research.tsx:287-300`) but not to dump reports
or Zoo rows for that strategy. Fix: in `MdDoc`, turn `gen_\d+`, catalog ids and blend names into buttons that open the Zoo, Research or Blend
tab. UI only; mapping names to ids can use `catalog`, `blends` and `generated_list`, which already exist.

## 2. Paper trading doesn't follow the blend (needs backend)

Getting a blend onto paper money runs through Blend > "Mix pools in Monitor" (`Blend.tsx:671`) > pool card "Mix" (`Monitor.tsx:162`) >
`MixEditor`. Problems:

- **Rebalancing is manual only.** `rebalance_pool` (`blends.rs:729`) is called only from the MixEditor's "Rebalance now" button
  (`MixEditor.tsx:47-56`, `:100`). No scheduler feed calls it (grep finds no other caller; `feeds.rs` has no rebalance feed). So a pool's
  blend sleeve trades only when the owner clicks, while the blend's forward ledger (`blend_track.rs`) books every close. The paper pool
  drifts away from the strategy it says it runs.
- **Limits show up only after orders go out.** Rebalance caps every buy at the Action limiter's max position and max order
  (`blends.rs:801-814`; README: 5% per position, 10% per order, 10 positions). A blend that backtests at 100% SPY, or the 30-member
  survivor pool, can't be held as backtested. The owner learns this from notes after orders fill (`MixEditor.tsx:103-110`). Fix: a dry run
  (`rebalance_pool {dry_run:true}`) that shows the targets, the caps and what can't be held, before Save.
- **No paper vs backtest comparison.** The pool card shows equity, day and total P&L and the mix chips (`Monitor.tsx:146-161`), with no
  per-sleeve P&L and no comparison with the blend's forward track or backtest. The Leaderboard's "Forward" column is the ledger, not the
  pool (`BlendBoard.tsx:104-113`). The owner can't see whether the paper money is doing what the evidence said.

Needs: a `pool_rebalance` scheduler feed (off by default, with an interval), a dry-run flag on `rebalance_pool`, and a
`pool_sleeve_performance` command (each sleeve's fills, P&L and value against its blend's forward track over the same days).
Then the pool card and the Report's "Forward paper track" section (`BlendReport.tsx:151-169`) can show forward ledger, paper pool and SPY
side by side.

## 3. Numbers shown without the caveat that matters

Some of these are already well handled: synthetic option prices on Backtest (`Backtest.tsx:259`), the Library sheet's option caveat
(`Lab.tsx:357`), SYNTHETIC labels in Generated (`ZooGenerated.tsx:23`, `:77`), test-data and model-options badges in History
(`BlendHistory.tsx:57-66`), the Leaderboard warning (`BlendBoard.tsx:49-52`), and DSR "luck?" badges in the Zoo (`BlendZoo.tsx:192`).
The gaps:

3a. **Leaderboard rows compare different windows silently.** Each row shows its latest backtest's CAGR and Sharpe (`BlendBoard.tsx:90-92`).
`BoardBacktest` carries `years`, `end_date` and `benchmark_symbol` (`bindings/BoardBacktest.ts`), but the table shows none of them, so a 2-year
run and a 15-year run sort side by side. Fix: a "Window" column (years, end date) and the benchmark symbol in the CAGR/Sharpe tooltip. UI only.

3b. **"Best run" in History is a cherry-pick.** It is the highest full-period Sharpe among all of a blend's runs, over any window and source
(`blend_history.rs:385-403`), shown as "Best run" (`BlendHistory.tsx:229`, `:253-255`). Picking the max of N windows is in-sample selection.
Fix: rename it "highest Sharpe of N runs" with a tooltip, or replace it with "latest out-of-sample" (the newest run with `oos_metrics`). UI only.

3c. **The Library ranks on full-period numbers.** The list shows and sorts full-period CAGR and Sharpe (`Lab.tsx:240`, `:282-284`), and
`DocSummary` has no out-of-sample fields (`lib/types.ts:164-170`, `bm-agents/src/doc.rs:215-237`), though every sheet with a split stores
`oos_metrics`. The table also has no B&H Sharpe, and no synthetic-options flag. Fix: add `oos_sharpe`, `oos_cagr`, `benchmark_sharpe` and
`synthetic_options` to `DocSummary` (backend field, no new command), show OOS Sharpe next to Sharpe, and sort on it by default.

3d. **The crew's out-of-sample window gets reused.** Each sheet splits its own period 70/30 with the same parameters (`Lab.tsx:378`), and
auto rounds "see the Library's best out-of-sample results so far" (`bm-agents/src/research.rs:142-143`; tool memory `:1902`). Over many rounds the
same 30% windows are looked at again and again, so they stop being out of sample. The sheet and Library don't say how many sheets tested
this strategy on these symbols. Fix: a "tested N times" count per strategy and symbols in the Library row, and the same deflated-Sharpe
treatment the Zoo already uses (`BlendZoo.tsx:105-107`). Needs a backend field on `DocSummary`.

3e. **Plain backtests have no out-of-sample view.** The Backtest Summary is one window, picked by the owner (`Backtest.tsx:266-311`). A
strategy whose defaults or params came from the lab is then judged on data it was tuned on, with no warning. Blend History already draws an
in-sample / out-of-sample split mark (`BlendHistory.tsx:200`) and a Full / IS / OOS table (`:401-408`). Fix: an optional "hold out the last
30%" toggle that returns `is_metrics` / `oos_metrics` (a field on `BacktestRequest` / `BacktestResult` in Rust, not new command), drawn with
the chart's existing `marks`.

3f. **Compare bolds a "best" across runs that don't match.** Runs are labelled by name, symbols and risk tags only (`Backtest.tsx:101`), with
no dates or params. The table bolds the best metric among any ticked runs (`BacktestCompare.tsx:33-38`, `:78`), even over different windows,
and there is no buy-and-hold column. Runs are kept in memory only, 6 at most (`btHistory.ts:1-15`). Fix: put the window and params in the
label, flag (and don't bold) runs whose windows differ, and add each run's benchmark row. UI only.

3g. **Smaller wording problems.**
- The Monte Carlo heading says it "shuffles the order" of returns (`BacktestRobust.tsx:234`), but the engine bootstraps with replacement
  (`montecarlo.rs:1-5`). The reading of "Real run percentile" depends on which one it is. Reword the tooltip.
- The Lab says "On demand only" as fixed text (`Lab.tsx:140`), but auto research rounds run when the `research` feed is on
  (`research.rs:230-260`; System shows "auto research on" at `research.rs:123-127`). Show the feed state and today's auto rounds here.
- The Blend Report's "Walk-forward" section shows the stitched out-of-sample curve of the search procedure, which re-picks a blend every window
  (`WalkForward.tsx:1-6`), next to a blend that is one fixed pick. "Save as blend" saves only the latest pick (`WalkForward.tsx:127-139`).
  Label the section "the search's walk-forward, not this fixed blend" (`BlendReport.tsx:116-119`).
- The Survivor pool tooltip says "Synthetic results only" (`Blend.tsx:464`), but the tree's Backtest runs the pool on this machine's
  daily data. Say that the members were picked on synthetic paths and the backtest beside it uses market data.
- The blend search ranks `tried` blends on the first 70% and shows the OOS columns (`Blend.tsx:535-566`). Reading the OOS column to pick a
  blend makes it in-sample. Show how many blends were tried next to "Held up", and consider the Zoo's DSR here.

## 4. The Research dump is a reader, not a research log (needs backend fields)

The view (`Lab.tsx:410-475`) lists title, rounds, date and "From", and searches title and rounds only (`Lab.tsx:414-417`).

- The entry has no evidence kind or headline result: `ResearchDumpEntry` is id, title, rounds, date, source, url, file
  (`bindings/ResearchDumpEntry.ts`). `TEMPLATE.md` asks every report to state its evidence kind (real walk-forward, holdout, synthetic, paper),
  but the list doesn't show it, so synthetic-only rounds (e.g. `round-26.md` line 1) look the same as real-data ones.
- "From" shows "GitHub issue #3", "#9" and so on (`docs/research-dump/index.json`). `CLAUDE.md` says those issues were moved out, so the
  column points to issues that are gone. "Research dump" or the PR is more useful.
- Several titles say nothing ("Round 12" to "Round 17" in `index.json`), and search can't reach the body, so "which round tried covered calls?"
  needs opening each report.
- There is no view across rounds. `docs/lab/report/progress.csv` has round, catalog size, rows tested, templates and a note, with no result
  metric, and the app doesn't show it (grep finds no reader). The handover's main story (survivor pool vs SPY Sharpe, hindsight vs
  walk-forward pools, round by round, `handover.md` "Main findings") has no table or chart in the app.
- Every report ends with a `https://claude.ai/code` link (17 reports). `DumpReport` sends https links to `open_url` (`Lab.tsx:455`), which
  allows only catalog sources, news and Library citations (`lib.rs:470-483`), so the click shows an error.
- New reports need a rebuild: the dump is compiled in (`bm-lab/src/dump.rs:1-19`). The crew's own runtime papers go to the Library, a separate
  system. That is by design, but the Lab could say so, and the crew's best sheets could be listed in the dump view, or linked from it.

Fix: add `evidence` (real / synthetic / paper / mixed), `headline` (one line) and `pr` fields to `ResearchDumpEntry` and `index.json`, filled by
`bm-lab dump add`, then show them as columns with an evidence filter. Add a `research_dump_search` command (full text), or fetch all docs
on first search; there are about 20. Add a Progress view: a table or chart per round of the headline metric vs SPY and the evidence kind,
from a progress file that records the result per round. Render the footer link as plain text, or let `open_url` accept URLs that a dump report
cites.

## 5. Out-of-sample evidence is easy to destroy by accident (UI only)

- **Saving an edit ends the forward track with no warning.** An edit to symbols or tree ends the blend's append-only forward track and starts a
  new one (`blend_track.rs:14-18`, `blends.rs:320-323`). The Blend tab's Save asks nothing (`Blend.tsx:205-213`, `:588`). The forward
  track is the only evidence recorded after the blend was made (`BlendBoard.tsx:49-52`), and one tweak resets it to zero closes. Fix: when
  the blend has an open track with N closes, ask "Saving ends its forward track of N closes and starts a new one", with a "Save as a copy"
  choice. The count is in `blend_tracks` (`BlendHistory.tsx:126`). UI only.
- Delete keeps the history (`Blend.tsx:216`), good, but the same warning should name the forward track.

## 6. Other observations

- The research crew's goal box defaults to an ETF trend goal (`Lab.tsx:105`). The six auto goals (`bm-agents/src/research.rs:144-151`) and
  the handover's "Next ideas" (`handover.md`) aren't offered as presets. A goal picker would speed up starting a round.
- A round's log shows lines, and its published sheets link to the Library (`Lab.tsx:204-209`). Blends the crew proposed and tested
  (recorded in Blend History, `research.rs:795-819`) don't link from the round, so the owner has to search History for `search-*` rows.
- The Zoo is hidden behind a button inside the Blend tab (`Blend.tsx:459`), though it is the main "what has been tested" board. A link from
  Lab or Research would help.
- `README.md` says crew agents request "catalog strategies, parameter overrides, at most 3 each". The crew can also request blends,
  blend searches, walk-forwards, sweeps and crash tests (`bm-agents/src/research.rs:63-96`). The README is behind the code.
- Design rules: no shadows or left stripes stood out in the files I read. Colors are CSS variables, including inline styles
  (`ZooSweep.tsx:57-58`, `Lab.tsx:384`). I didn't run `pnpm check:ui`.

## Priority summary

| # | Improvement | Files | Backend |
|---|---|---|---|
| 1 | Close the dead ends: sheet -> Backtest / Blend, generated rule -> Backtest, History candidate -> Open as draft, dump -> objects | `Lab.tsx`, `Backtest.tsx`, `store.ts`, `ZooGenerated.tsx`, `BlendHistory.tsx`, `Blend.tsx`, `MdDoc.tsx` | No new command |
| 2 | Paper pools that follow the blend: scheduled rebalance, dry-run preview of caps, pool vs forward track vs SPY | `MixEditor.tsx`, `Monitor.tsx`, `BlendReport.tsx`; `blends.rs`, `feeds.rs` | Yes: rebalance feed, `dry_run` on `rebalance_pool`, `pool_sleeve_performance` |
| 3 | Honest comparisons: window on Leaderboard, "Best run" renamed, Library OOS columns and test counts, Backtest holdout toggle, Compare window checks | `BlendBoard.tsx`, `BlendHistory.tsx`, `Lab.tsx`, `Backtest.tsx`, `BacktestCompare.tsx`, `btHistory.ts` | Partly: `DocSummary` fields; holdout field on `BacktestRequest`/`BacktestResult` |
| 4 | Research dump as a log: evidence kind, headline, PR, full-text search, cross-round progress view, footer link fix | `Lab.tsx`; `bm-core` `ResearchDumpEntry`, `bm-lab/src/dump.rs`, `index.json`, `lib.rs` | Yes: entry fields, optionally `research_dump_search` |
| 5 | Warn before an edit resets the forward track; offer Save as a copy | `Blend.tsx` | No |
