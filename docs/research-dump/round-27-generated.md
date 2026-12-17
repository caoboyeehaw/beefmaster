# Wave 2: which generated rules survive honest selection

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Date: 2026-12-17. Research only: nothing in the repo was changed. Every number is labelled
**SYNTHETIC** (generated price paths from bm-lab's generators, or my fat-tail transforms of
them) or **REAL** (daily bars from the wave-2 offline cache, 2020-01-02 to 2026-08-28).

## Bottom line

1. **No generated rule passes the deflated Sharpe test once all 7,228 trials are counted**
   (SYNTHETIC). The best screen DSR is 0.61 (`gen_5134`) and the best fresh-seed DSR is 0.27
   (`gen_6376`). The pass mark is 0.95. The bar is the annual Sharpe of about 0.78 that the best
   of 7,228 skill-less rules would show by luck. The best rules sit at 0.70 to 0.77, with a
   standard error of 0.07 to 0.14.
2. **Inside the generator the selection is real, but it tells us almost nothing about real
   prices.** The screen's out-of-sample rank predicts the rank on fresh SYNTHETIC seeds well:
   Spearman 0.72 over all 7,228 rules, and PBO across the whole screen 0.03. On REAL prices
   2020-2026 the same rank predicts almost nothing: Spearman 0.11. The 187 finalists land at
   the **50th percentile** of all rules on real prices (median real Sharpe 0.56, the same as
   all rules). Only 20% of them beat buy-and-hold QQQ's real Sharpe of 0.76.
3. **Picking one "best" finalist is a coin flip.** PBO among the 187 finalists is 0.54
   (SYNTHETIC). The rule that looks best on one half of the data lands below the finalists'
   median on the other half more often than not. The finalists are one strategy family: the
   median correlation with each rule's closest twin is 0.95.
4. **What survives is one idea, not a set of rules.** The idea:
   - a medium-term trend signal on QQQ (Kaufman AMA, Parabolic SAR, SuperTrend, Aroon or MACD);
   - switched off when the VIX curve inverts (VIX above VIX3M), when credit weakens (HYG/IEF
     below its 50-day average) or when SPY's vol is above its 1-year median;
   - sized by 2% ATR risk or a vol target, and checked weekly.

   It roughly doubles buy-and-hold's Sharpe on every SYNTHETIC test. It cuts drawdowns by a
   half to two thirds, on REAL prices too. But on the holdout shapes and under fat tails it does
   **not** beat the catalog's plain `vol_target` on QQQ. On REAL prices it trails the catalog's
   `trend_ensemble` on QQQ (Sharpe 0.92). **The generated grammar adds little over two catalog
   strategies that already exist.**
5. **The pre-registered survival test was not selective.** 140 of 187 finalists pass it, and 102
   remain after dropping twins that correlate above 0.90, because the generator rewards this
   family. The four representatives below are the top of the pre-registered ranking, with as
   little overlap as the family allows.

## The survivors (top of the pre-registered ranking, de-duplicated)

| rule | what it does, plainly | fresh SYNTHETIC OOS Sharpe (SE) | DSR N=7,228 (fresh / screen / lab full seeds) | holdout SYNTHETIC median Sharpe | t3+gaps SYNTHETIC | REAL 2020-26 Sharpe / CAGR / max DD |
|---|---|---:|---:|---:|---:|---:|
| `gen_6376` | Hold QQQ while the Parabolic SAR says up and HYG/IEF is above its 50-day average; size so 2 ATR = 2% of equity; 63-day time stop; check weekly | 0.74 (0.07) | 0.27 / 0.11 / 0.01 | 0.28 | 0.67 | 0.70 / 8.2% / 7% (HYG proxied by LQD) |
| `gen_5113` | Hold QQQ while Kaufman's adaptive average (10/2/30) trends up and VIX is below VIX3M; 2% ATR risk sizing; exit when the signal flips; check weekly | 0.72 (0.07) | 0.26 / 0.47 / 0.12 | 0.30 | 0.66 | 0.66 / 8.9% / 10% |
| `gen_6416` | Hold TQQQ (3x QQQ) while the Parabolic SAR says up and VIX is below VIX3M; vol target 20%; take profit at +15%, then trail; weekly check, 21-day minimum hold | 0.77 (0.07) | 0.19 / 0.24 / 0.04 | 0.30 | 0.50 | 0.65 / 13.5% / 21% (TQQQ synthesised from real QQQ) |
| `gen_6219` | Hold QQQ while SuperTrend (10, 3 ATR) says up and VIX is below VIX3M; 2% ATR risk sizing; exit on the flip; check weekly | 0.69 (0.07) | 0.16 / 0.48 / 0.09 | 0.37 | 0.66 | 0.63 / 8.6% / 9% |
| hold SPY (reference) | | 0.38 | 0.00 | 0.12 | 0.38 | 0.68 / 15.6% / 34% |
| hold QQQ (reference) | | 0.41 | 0.00 | 0.12 | 0.39 | 0.76 / 20.7% / 35% |
| catalog `vol_target` on QQQ | | 0.62 | 0.00 | 0.31 | 0.55 | 0.81 / 13.0% / 17% |
| catalog `trend_ensemble` on QQQ | | 0.55 | 0.00 | 0.18 | 0.63 | 0.92 / 12.3% / 12% |

Reading the columns:
- **Fresh**: the mean out-of-sample-half Sharpe on 120 new paths, i.e. the 12 screen scenarios
  on seeds no lab step used (71001+, 72001+).
  - The SE is the Mertens/Opdyke Sharpe standard error (`stats::sharpe_se`) of the pooled
    out-of-sample days. It treats about 46,000 pooled days as independent, which overstates
    certainty.
  - Clustered by scenario, the margin over SPY is +0.31 to +0.39 with an SE of 0.15 to 0.18
    (t about 2), and SPY leads in 2 to 5 of the 12 scenarios.
  - Against `vol_target` on QQQ the margin is +0.08 to +0.15 (t 0.7 to 1.9). On the holdout
    shapes it is -0.03 to +0.05.
- **Holdout**: the median whole-window Sharpe on bm-lab's 12 holdout shapes (jittered, with the
  round-20 shapes roughened), on fresh seeds 73001+ / 77001+ (144 paths).
- **t3+gaps**: the fresh-seed mean OOS Sharpe under my harshest tail transform (method below).
- **REAL**: one path, so the Sharpe SE is about 0.39 (6.7 years). None of the four can be told
  apart from QQQ, or from each other, on real prices. The drawdown can: 7-21% against 34-35%.

**Near-copies.**
- Each of the four has a near-identical twin elsewhere in the grammar, with correlation 0.94 to
  0.98 over the screen paths (`gen_6418`, `gen_5154`, `gen_6499`, `gen_6291`).
- `gen_5135` is the same KAMA rule on QLD (2x) with a time stop. It correlates 0.85 with
  `gen_5113`, and it was the best rule on REAL prices (Sharpe 0.95, DD 14%). That is one draw
  out of 187 on one real path, so I treat it as luck, not a pick.
- Among the four, pairwise correlations are 0.64 to 0.80 (`gen_5113`/`gen_6219` 0.80).
- The closest catalog strategy for all of them is `trend_ensemble` on QQQ (0.72 to 0.79), or
  `vol_target` on QQQ for `gen_6416` (0.76).
- The fifth by rank, `gen_3469` (MACD trend, SPY vol below its 1-year median, vol target 10%,
  QQQ), is the least correlated (0.51 to 0.64), but its REAL Sharpe was 0.18.

**Costs** (lab `--costs`, SYNTHETIC screen paths):

| rule | turnover / yr | Sharpe at +10 bps per side | break-even vs SPY |
|---|---:|---:|---:|
| `gen_6376` | 9x | 0.50 | +17 bps |
| `gen_5113` | 9x | 0.60 | +29 bps |
| `gen_6219` | 5x | 0.63 | +51 bps |
| `gen_6416` | 4x | 0.70 | about +100 bps or more |

A one-day late fill costs at most 0.04 Sharpe for any of them.

**Chained paths and parameter neighbours** (lab `--robust`, SYNTHETIC).
- On 20-year chained-regime paths (fresh seeds 5001+) the four make 4-6% CAGR at a median
  Sharpe of 0.29-0.33. SPY gets 0.04, with a 67% median drawdown.
- Their parameter neighbours all keep at least 92% of the out-of-sample Sharpe.

## Fat tails and overnight gaps (SYNTHETIC)

Method (scratch program, not in the repo):
- Start from each fresh-seed world from `stress::generate`.
- For every base series, rescale each day's deviation from its phase mean by a factor
  s = sqrt((nu-2)/chi2_nu), capped. The factor is **common to all series that day**, so every
  day's shock is Student-t with the same variance and the cross-section stays correlated.
- Optionally add **market gap jumps** at the open. With probability lambda a day, a jump J
  (70%: -Exp(3%), 30%: +Exp(2%)) hits each series in proportion to its beta to SPY, entirely
  overnight, so stops and next-open fills pay the gap. The drift is compensated so the expected
  move is unchanged.
- Rebuild the levered funds from their bases with the lab's own `lever`, and recompute VIX/VIX3M
  with the lab's formula.
- Modes: `t4` (nu=4, cap 7), `gap` (lambda 1/100 only), `t4gap` (both), `t3gap` (nu=3, cap 8,
  lambda 1/60).
- Pooled daily kurtosis of SPY: 6.5 Gaussian (from regime mixing), 13 with t4 (real SPY is
  roughly 10-20), about 95 with t3gap.

Fresh-seed mean OOS Sharpe (120 paths each):

| row | Gauss | t4 | gaps | t4+gaps | t3+gaps | worst DD t3+gaps | blow-ups t3+gaps |
|---|---:|---:|---:|---:|---:|---:|---:|
| gen_6376 | 0.74 | 0.72 | 0.65 | 0.78 | 0.67 | 29% | 0/120 |
| gen_5113 | 0.72 | 0.63 | 0.68 | 0.65 | 0.66 | 33% | 0/120 |
| gen_6416 (3x) | 0.77 | 0.64 | 0.68 | 0.74 | 0.50 | 56% | 0/120 |
| gen_6219 | 0.69 | 0.69 | 0.70 | 0.64 | 0.66 | 37% | 0/120 |
| vol_target QQQ | 0.62 | 0.64 | 0.60 | 0.63 | 0.55 | 44% | 0/120 |
| trend_ensemble QQQ | 0.55 | 0.64 | 0.55 | 0.63 | 0.63 | 27% | 0/120 |
| hold SPY | 0.38 | 0.39 | 0.39 | 0.40 | 0.38 | 81% | 1/120 |
| hold TQQQ | 0.39 | 0.43 | 0.40 | 0.43 | 0.37 | 100% | 91/120 |

- On the holdout shapes with t4+gaps the four keep median Sharpes of 0.29 to 0.37 (worst DD
  35-76%). SPY gets 0.11 (worst DD 93%, 14/144 blow-ups).
- Fat tails cost the unlevered rules little and hurt the 3x rule most. Under t3+gaps `gen_6416`
  falls from 0.77 to 0.50, and its margin over `vol_target` on QQQ turns negative (-0.05). This
  is the research note's point: the Gaussian generator flatters levered trend rules.
- All 140 rules that passed tests 1-2 also passed the `t4gap` test, so fat tails of this size
  do not separate the family's members.

## The selection statistics (SYNTHETIC)

These come from all 7,228 rules re-run on the 36 screen paths (scratch `wave2gen screen` +
`analyse`). Two cross-checks against the repo:
- The DSR reproduces the lab's `dsr` column exactly.
- My PBO equals `bm_backtest::stats::pbo` on the finalists (0.5399).

| quantity | value |
|---|---|
| E[max Sharpe] of 7,228 skill-less rules, lab's V (cross-rule variance 1.69e-4 per day) | 0.78 annualised |
| same, with noise-only V (1/T over 13,758 OOS days) | 0.51 annualised |
| finalists passing DSR >= 0.95 at N = 7,228, lab V (screen / full seeds / fresh seeds) | 0 / 0 / 0 |
| finalists passing with noise-only V (screen) | 9 of 187 |
| Sharpe SE of a finalist, pooled screen OOS (13,758 days) / fresh (about 46,000 days) | 0.13-0.14 / 0.07 |
| PBO, all 7,228 rules, whole windows, 16 blocks | 0.03 (the IS-best lands at the 90th percentile OOS) |
| PBO, all rules, OOS halves only | 0.09 |
| PBO, levered (3,211) / unlevered (4,017) rules | 0.03 / 0.03 |
| PBO, among the 187 finalists | **0.54** |
| Spearman, screen OOS vs fresh-seed OOS Sharpe, all rules (36 fresh paths) | 0.72 |
| Spearman, screen OOS vs REAL Sharpe, all rules | 0.11 |
| Spearman, fresh-seed SYNTHETIC vs REAL Sharpe, the 187 finalists | 0.02 |

**How to read the low all-rule PBO.** The grammar contains plenty of junk, such as dip rules on
3x funds and rules that sit in cash, and the generator reliably punishes it. So "trend on QQQ
with a risk-off gate" beats junk on any half of any synthetic path. That separation is real, but
only **in the generator**. Among the finalists, which all belong to the good family, the ranking
is noise.

**Fresh-seed population check** (36 paths, all rules).
- Percentile among all rules: the finalists sit at the 90th, the lab's 50 survivors at the 98th,
  and the four picks at the 98th to 100th.
- The screen's top 100 have a median fresh OOS Sharpe of 0.57, against 0.12 for the bottom half
  (SPY 0.39).

## REAL prices (wave-2 offline cache)

Source: `/mnt/project-files/beefmaster-research/wave2/real-data.md`.
- Daily bars identical to Yahoo's, 2019-01-02 to 2026-08-28. Trading starts 2020-01-02, so every
  rule gets a year of warm-up.
- ^IRX is FRED DGS3MO, ^VIX comes from Cboe and ^VIX3M from Yahoo.

**Caveats:**
- It is one 6.7-year path (Sharpe SE about 0.39). It includes the 2020 crash and the 2022 bear
  market, but it is mostly a QQQ bull market.
- The levered funds (TQQQ, QLD, UPRO, SSO) are **synthesised** from real QQQ/SPY with the lab's
  `lever` (0.95% fee plus (k-1) times the bill rate). The synthetic TQQQ's 81% drawdown matches
  the real fund's 2021-22 drawdown.
- **HYG is missing, so the HYG/IEF-filter rules use LQD/IEF as a proxy.** That affects 27
  finalists, including `gen_6376`. VWO is proxied by EEM.
- All 7,228 rules ran.

| set | REAL Sharpe | REAL CAGR | REAL max DD |
|---|---:|---:|---:|
| hold SPY | 0.68 | 15.6% | 34% |
| hold QQQ | 0.76 | 20.7% | 35% |
| catalog `vol_target` QQQ | 0.81 | 13.0% | 17% |
| catalog `trend_ensemble` QQQ | 0.92 | 12.3% | 12% |
| all 7,228 generated rules (median / p10 / p90 Sharpe) | 0.56 / 0.17 / 0.86 | | |
| equal-weight pool, 187 finalists (monthly rebalance) | 0.74 | 8.3% | 9% |
| equal-weight pool, lab's 50 survivors | 0.74 | 9.3% | 12% |
| equal-weight pool, the 4 picks + gen_5135 | 0.80 | 10.6% | 9% |

The SYNTHETIC ranking does not carry over. Median REAL Sharpe by screen OOS rank:

| screen OOS rank | median REAL Sharpe |
|---|---:|
| top 100 | 0.51 |
| 724-3614 | 0.58 |
| bottom half | 0.54 |

On REAL prices the generated family is a drawdown cut at about QQQ's Sharpe and half its CAGR.
That is what `trend_ensemble` and `vol_target` already deliver.

## Pipeline rerun (SYNTHETIC, `/tmp/wave2-gen/`, release binary, --threads 4)

These steps reproduced the committed `docs/lab/generated/` CSVs byte for byte:
- `generate` (8.7 min): 50 survivors, 0 DSR passes, and a Spearman of 0.39 between the IS and
  OOS ranks;
- `--blend` and `--robust`;
- `--costs`;
- `--holdout` (44 min under shared CPU) and `--holdout --fresh`;
- `--walk-forward`.

The run is deterministic, so the committed numbers stand. Points relevant here:
- **Lab holdout** (seeds 13001/17001, whole windows): the four picks' median Sharpes are 0.27
  (`gen_6376`), 0.33 (`gen_5113`), 0.34 (`gen_6416`) and 0.22 (`gen_6219`). That puts them at
  the 84th to 98th percentile of all 7,228 rules (all-rule median 0.09, SPY 0.14, 18/144 SPY
  blow-ups). `gen_6416`'s worst drawdown there is 71%.
- **Sealed fresh holdout** (`--holdout --fresh`): the equal-weight survivors beat 50 random
  rules by +0.27 Sharpe per path (95% +0.25 to +0.30). The survivor pool beats SPY (0.27 vs
  0.08, worst DD 37% vs 83%). Pooling 20-50 instead of 5 does **not** raise the Sharpe
  (pre-registered claim (c) fails).
- **Walk-forward** (50 chained 20-year paths, 10 bps per unit of turnover): picking the single
  best rule from the trailing two years each year gives a median held-year Sharpe of 0.13 (0.07
  at +10 bps). The shrunk/combo top-30 pools give 0.23. The hindsight `static-top-10` gives 0.36,
  all rules 0.06, SPY 0.02. This agrees with the finalist PBO of 0.54: picking one rule from the
  past does about as well as holding all of them, and an equal-weight pool is the only
  no-hindsight choice that clearly helps.
- **`--walk-forward --fresh`** (rerun on its own after the first run hit a time limit; 1,871 s):
  byte-identical too. All three pre-registered checks hold. The shrunk top-30 pool scores 0.27
  against round 23's pool at 0.21 (+0.061 per path, 95% +0.037 to +0.085). The hindsight
  `static-50` scores 0.38, all rules 0.13, SPY 0.07.

## Method notes and limits

- **Survival test.** I pre-registered it in this file before reading any fresh, holdout or tail
  number:
  1. Fresh screen seeds: mean OOS Sharpe above SPY's, and PSR(>0) >= 0.95.
  2. Fresh holdout shapes: median whole-window Sharpe above SPY's, and no blow-up.
  3. t4+gaps: no blow-up, and mean OOS Sharpe above SPY's.
  4. Drop twins that correlate above 0.90 with a better-ranked survivor.

  Ranking: fresh DSR at N = 187. Results: 145 / 140 / 140 pass tests 1 / 2 / 3, and 102 remain
  after de-duplication. I added the REAL check after the fact, as a report, not as a filter.
- **The DSR at N = 7,228** uses the lab's V, the variance of per-day OOS Sharpe across all rules.
  That V includes true differences between rules, so it is conservative. With noise-only V the
  threshold is 0.51 and 9 finalists pass on the screen. Either way, nothing would pass once the
  earlier rounds of grammar redesign are counted, since N is then larger still.
- **Engine and windows.** All fresh, holdout and tail runs use the lab's engine
  (`bm_backtest::run`) with default costs. Out-of-sample means the second half of each path, as
  in the lab. The holdout uses whole windows.
- **Limits of the tail transform.** It has no volatility clustering beyond the generator's
  phases, and its jumps are market-wide only. It is a stress test of the generator, not a market
  model.

## Files

- **Scratch program**: `wave2/scripts/gen/` (`Cargo.toml`, `src/main.rs`). Build it with
  `CARGO_TARGET_DIR=/home/claude/scratch-gen-target cargo build --release --offline`.
  Subcommands:
  - `screen`: all rules on the screen paths, daily returns to a binary file;
  - `analyse`: DSR, Sharpe SE, PBO and correlations;
  - `paths`: the fresh and holdout sets, with `gauss|t4|gap|t4gap|t3gap`;
  - `real`: bars from CSV (`DUMP=` writes daily returns).
- **Helper scripts** in `wave2/scripts/gen/`: `agg.py` (aggregation), `select.py` (the
  pre-registered selection), `paired.py` (margins clustered by scenario) and `cache_to_csv.py`
  (real-cache conversion).
- **Results** in `wave2/scripts/gen/results/`:
  - `an_summary.txt`;
  - `an_finalists.csv`: per finalist, the Sharpe, SE, DSR variants, closest twin and closest
    catalog strategy;
  - `an_corr.csv`;
  - `agg_*.csv`: per rule, per path set;
  - `survivors_wave2.csv` and `dropped_twins.csv`;
  - `real_all_proxy.csv`: all rules on real bars.
- **Lab pipeline outputs**: `/tmp/wave2-gen/` (not copied into docs).
