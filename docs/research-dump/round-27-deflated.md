# Which real-price walk-forward results survive once every trial is counted

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Wave 2 research note, 2026-12-17. Source: `docs/lab/*_folds.csv` and `docs/lab/{universe}.csv` on `main` (commit 40114f5), read only. Scripts: `wave2/scripts/` (`bmstats.py` ports `crates/bm-backtest/src/stats.rs` and reproduces every value in its unit tests; `deflate_real.py` does the analysis; `make_report.py` writes this file). Full per-pair and per-family tables: `wave2/out/*.csv`.

## Verdict

- **No single strategy x symbol pair beats its own buy-and-hold on Sharpe once trials are counted.** Of 916 testable pairs (429 stock-only, 487 model-priced options †), 0 pass Benjamini-Hochberg at q = 0.10 on the fold-level Sharpe-difference test, 0 on the daily-stitched cross-check, and 0 reach a deflated Sharpe of 0.95 against buy-and-hold under any trial count. Raw p < 0.05 against B&H: 1 stock-only and 9 option pairs, where pure luck would give about 21 and 24. **Every pair-level "winner" against buy-and-hold in the lab tables is consistent with luck.**
- **Against zero (is the Sharpe positive at all?)** 198 stock-only and 55 option pairs pass BH at q = 0.10. That mostly measures that long exposure to today's survivor tickers made money. Deflated for the trials in their universe (strategies x symbols), 10 stock-only pairs pass DSR 0.95, all of them baskets in the two small universes (largecap, assets: 8 to 10 trials each); counted as configs x strategies x symbols, 2 pass; against the whole lab (91,103 configs), none. No single-symbol pair and no option pair passes DSR 0.95 against zero.
- **Families do better than pairs.** Pooling a strategy across all its symbols (equal weight, log annual returns), 3 of 49 families beat the same-weight buy-and-hold on Sharpe at BH q = 0.10: `donchian` (+0.42 ± 0.17, q = 0.096), `wheel` † (+0.35 ± 0.12, q = 0.035), `vol_target` (+0.35 ± 0.11, q = 0.035). None reaches deflated Sharpe 0.95 against buy-and-hold (best null-variance DSR 0.81). Their biggest active years are 2008 and 2022. Without those two years `vol_target` (ΔSR +0.38, p 0.012) and † `wheel` (+0.26, p 0.023) keep their edge, while `donchian` (p 0.064) and † `cash_secured_put` (p 0.101) lose significance.
- **Drawdown is the one edge that is not luck, and it is mostly mechanical.** 108 stock-only and 128 option pairs cut the annual-resolution max drawdown against buy-and-hold at BH q = 0.10, but 0 improve Calmar (return per unit of drawdown) significantly. Of the 236 pairs with a significant drawdown cut, 176 also have a lower CAGR than buy-and-hold: mostly time in cash, not skill.
- **How many winners are luck?** Of the lab's 40 "pass every robustness gate" pairs (`summary.md`), 0 beat buy-and-hold on Sharpe after FDR or deflation (best DSR vs B&H 0.83, lowest BH q 1.00). Raw pair-level wins over buy-and-hold turn up less often than luck alone would produce, so treat all of them as luck until new data says otherwise. What survives is weaker and broader: risk-reducing families (`vol_target`, `donchian`, † `wheel`) hold a family-level Sharpe edge over buy-and-hold that passes FDR but not deflation; only `vol_target` and † `wheel` keep it once 2008 and 2022 are dropped.

## What was computed

- **Unit of observation: one walk-forward fold (one out-of-sample year).** Daily out-of-sample series are not stored in the repo, so every pair-level statistic uses T = number of folds (8 to 22 here). Sharpe is the per-period (annual) Sharpe of fold returns in excess of cash. A daily-stitched cross-check uses the job tables' `oos_sharpe` and `bh_sharpe` (computed by the engine on daily returns) with T = 252 x OOS years and normal-returns standard errors (skew and kurtosis of the daily series are not stored; a stress with skew -2, kurtosis 15 is in the CSV and changes nothing). Its strategy-vs-benchmark correlation is proxied by the correlation of log fold returns, capped at 0.9.
- **Cash per fold** was read from the data itself: a fold with no trade and Sharpe exactly 0 sat in cash, so its return is the engine's ^IRX cash return for that window (21,869 fold rows matched an observed window; 3,465 were interpolated from neighbouring windows).
- **Deduplication.** `highvol` repeats the tech and index symbols with identical rows (6,925 duplicated fold rows), so each strategy x symbol series is tested once (1,339 unique pairs). Trial counts still use every universe it was reported in (the most crowded one).
- **Testable pairs.** Pairs with fewer than 8 folds (the lab's own robustness gate) are counted as trials but not tested: 423 of 1339, mostly the young high-risk and biotech names, where 3-fold Sharpes run to +-10.
- **Standard error:** `sharpe_se` (Mertens 2002) with the fold series' own skew and kurtosis. **PSR / DSR against 0:** `psr` / `dsr` exactly as in `stats.rs`, with V = sample variance of the per-period Sharpes of the testable pairs in the universe (`sharpe_variance`) and N trials. **Against buy-and-hold:** the paired Sharpe difference ΔSR = SR(strategy) - SR(B&H) of the same folds, with the Jobson-Korkie / Memmel (2003) standard error, which uses the correlation of the two fold series; DSR vs B&H = Φ((ΔSR - E[max ΔSR]) / SE(ΔSR)), E[max] from `expected_max_sharpe` with V = cross-pair variance of ΔSR. A literal `psr(x, SR_bh)` (B&H Sharpe treated as a known constant) is in the CSV as `psr_vs_bh_fixed`.
- **Null-variance deflation** (sensitivity): V = SE² (trials differ only by sampling noise), the least the best of N skill-less trials is expected to show. The cross-sectional V above also counts real differences between families (iron condors really are worse than put-writing), so it is the stricter bar; both are reported.
- **FDR:** Benjamini-Hochberg on p = 1 - PSR (and on the one-sided ΔSR p) across all testable pairs at once (m = 916), q-values reported; families separately (m = 49).
- **Drawdown and Calmar:** daily values from the job tables (descriptive), plus a paired moving-block bootstrap over folds (block 3, 2,000 draws) for the annual-resolution max drawdown and Calmar difference, BH-adjusted.
- **PBO:** `pbo` (CSCV) on the fold-level excess series of every pair that covers the universe's common fold calendar (folds labelled by the calendar year of their midpoint), 10 blocks of 2 years for 22 folds (252 splits); also per symbol across strategies.

## Trial counts

"Pairs" = strategies x symbols-or-baskets that produced an out-of-sample series; "configs" = the sum of `configs_tried` over those jobs (Sharpe objective only; the lab also ran every job with a Calmar objective, which would double it). E[max SR] is the annual Sharpe the best of N skill-less trials is expected to reach by luck, given the cross-pair variance V.

| Universe | Strategies | Symbols or baskets | Pairs (N) | Testable (8+ folds) | Configs (N) | V of fold Sharpe | E[max SR], N = pairs | E[max SR], N = configs | E[max SR] daily, N = pairs |
|---|---|---|---|---|---|---|---|---|---|
| index | 44 | 6 | 158 | 158 | 10,461 | 0.2199 | 1.260 | 1.816 | 1.334 |
| tech | 44 | 12 | 350 | 287 | 25,118 | 0.3463 | 1.732 | 2.401 | 1.997 |
| highvol | 48 | 17 | 532 | 490 | 37,679 | 0.2967 | 1.673 | 2.273 | 1.976 |
| highrisk | 44 | 14 | 335 | 87 | 22,381 | 0.2775 | 1.543 | 2.135 | 2.264 |
| biotech | 44 | 14 | 360 | 248 | 25,384 | 0.1918 | 1.293 | 1.788 | 1.636 |
| assets | 8 | 8 | 8 | 8 | 39 | 0.0238 | 0.225 | 0.336 | 0.177 |
| largecap | 10 | 2 | 10 | 10 | 122 | 0.0225 | 0.236 | 0.390 | 0.266 |
| pairs | 1 | 6 | 6 | 6 | 222 | 0.0187 | 0.178 | 0.383 | 0.117 |
| ALL (deduplicated) | 51 | 67 | 1339 | 916 | 91,103 | 0.2763 | 1.754 | 2.298 |  |

Example count, `cash_secured_put` on IBB (biotech): the biotech universe ran 44 strategies on 14 symbols or baskets, 360 pairs, 25,384 configs in all (71 per pair on average; this job alone tried 21). Its deflated Sharpe is computed at N = 360, N = 25,384 and N = 91,103 (all unique configs in the lab).

## How many pass each test

Counts of testable pairs. "Luck" = how many a 5% test would pass with no skill at all.

| Test | Stock-only | † Option model |
|---|---|---|
| Pairs tested | 429 | 487 |
| Sharpe > 0: PSR > 0.95 (no correction) | 242 | 75 |
| Sharpe > 0: BH q < 0.10 (fold) | 198 | 55 |
| Sharpe > 0: BH q < 0.10 (daily cross-check) | 195 | 56 |
| Sharpe > 0: DSR > 0.95, N = universe pairs | 10 | 0 |
| Sharpe > 0: DSR > 0.95, N = universe configs | 2 | 0 |
| Sharpe > 0: DSR > 0.95, N = all lab configs | 0 | 0 |
| Sharpe > 0: DSR > 0.95 daily, N = universe pairs | 11 | 0 |
| Sharpe > B&H, point estimate (daily, lab tables) | 72 | 24 |
| Sharpe > B&H: raw p < 0.05 (fold)  [luck ≈ 5%] | 1 [21] | 9 [24] |
| Sharpe > B&H: raw p < 0.05 (daily) [luck ≈ 5%] | 1 [21] | 1 [24] |
| Sharpe > B&H: BH q < 0.10 (fold) | 0 | 0 |
| Sharpe > B&H: BH q < 0.10 (daily) | 0 | 0 |
| Sharpe > B&H: DSR > 0.95, N = universe pairs | 0 | 0 |
| Sharpe > B&H: null-V DSR > 0.95, N = universe pairs | 0 | 0 |
| Max drawdown < B&H, point estimate (daily) | 365 | 394 |
| Calmar > B&H, point estimate (daily) | 167 | 90 |
| Max drawdown < B&H: BH q < 0.10 (fold bootstrap) | 108 | 128 |
| Calmar > B&H: BH q < 0.10 (fold bootstrap) | 0 | 0 |

## Stock-only shortlist (no option model)

### Families (equal weight across every symbol the strategy ran on)

Annual log returns in excess of cash, same-weight buy-and-hold of the same members as benchmark, folds aligned by calendar year (members with 8+ folds). N = 49 families; the configs behind each family are listed. "Worst drop-one-year p" recomputes the one-sided ΔSR p-value with each year left out and reports the worst; "without 2008 and 2022" drops the two worst market years together.

| Family | Members | Years | OOS Sharpe ± SE | B&H Sharpe | ΔSharpe ± SE | p (ΔSR > 0) | BH q | Worst drop-one-year p | ΔSR, p without 2008 and 2022 | DSR vs B&H (cross V) | DSR vs B&H (null V) | DSR vs 0 | Configs behind it |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `vol_target` | 27 | 22 | 0.86 ± 0.27 | 0.51 | +0.35 ± 0.11 | 0.0008 | 0.035 | 0.003 | +0.38, 0.012 | 0.016 | 0.809 | 0.001 | 999 |
| `donchian` | 27 | 22 | 0.93 ± 0.21 | 0.51 | +0.42 ± 0.17 | 0.0059 | 0.096 | 0.044 | +0.33, 0.064 | 0.156 | 0.600 | 0.000 | 2,457 |
| `vrp_timing` | 4 | 22 | 0.77 ± 0.25 | 0.53 | +0.24 ± 0.12 | 0.0191 | 0.187 | 0.296 | -0.10, 0.738 | 0.001 | 0.422 | 0.000 | 52 |
| `trend_ensemble` | 27 | 22 | 0.74 ± 0.17 | 0.51 | +0.23 ± 0.12 | 0.0265 | 0.213 | 0.125 | +0.03, 0.401 | 0.001 | 0.369 | 0.000 | 513 |
| `golden_cross` | 27 | 22 | 0.63 ± 0.20 | 0.51 | +0.12 ± 0.08 | 0.0726 | 0.445 | 0.249 | +0.01, 0.471 | 0.000 | 0.208 | 0.000 | 567 |
| `pairs_ratio_reversion` | 6 | 22 | 0.64 ± 0.25 | 0.38 | +0.25 ± 0.23 | 0.1344 | 0.732 | 0.616 | -0.12, 0.708 | 0.072 | 0.122 | 0.000 | 222 |
| `risk_parity` | 7 | 22 | 0.64 ± 0.28 | 0.60 | +0.05 ± 0.05 | 0.1737 | 0.851 | 0.269 | +0.09, 0.090 | 0.000 | 0.092 | 0.000 | 35 |
| `double_sevens` | 27 | 22 | 0.56 ± 0.23 | 0.51 | +0.05 ± 0.11 | 0.3249 | 1.000 | 0.567 | -0.07, 0.670 | 0.000 | 0.035 | 0.000 | 189 |
| `rsi2` | 27 | 22 | 0.58 ± 0.26 | 0.51 | +0.07 ± 0.18 | 0.3473 | 1.000 | 0.667 | -0.21, 0.840 | 0.002 | 0.030 | 0.000 | 1,323 |
| `ibs_reversion` | 27 | 22 | 0.57 ± 0.14 | 0.51 | +0.06 ± 0.19 | 0.3872 | 1.000 | 0.859 | -0.27, 0.946 | 0.003 | 0.024 | 0.000 | 999 |

With simple (not log) annual returns the same families rank similarly but look better against B&H, because one member-year of +2,000% or more (for example NVAX in 2020) dominates the buy-and-hold standard deviation and Sharpe punishes upside: simple-return ΔSR `vol_target` +0.55 (q 0.162), `donchian` +0.52 (q 0.162), `trend_ensemble` -0.01 (q 1.000), `rsi2` +0.33 (q 0.449). The log version is the headline.

### Pairs, ranked by deflated Sharpe against 0 (N = pairs in its universe)

These are the best-supported positive Sharpes. None beats its benchmark significantly; the benchmark for a basket is monthly 1/N of the same names, for a single symbol buy-and-hold.

| Pair | Universe | Folds | OOS Sharpe ± SE (fold) | OOS Sharpe ± SE (daily) | Trials: pairs / configs | DSR vs 0: N pairs / N configs / N all | DSR vs 0 daily (N pairs) | Benchmark Sharpe (daily) | ΔSharpe ± SE (fold) | DSR vs B&H (N pairs) | BH q vs 0 / vs B&H |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `dual_momentum` NVDA+AAPL+AGG | largecap | 18 | 0.75 ± 0.18 | 1.09 ± 0.24 | 10 / 122 | 0.998 / 0.979 / 0.000 | 1.000 | 1.15 | -0.29 ± 0.21 | 0.000 | 0.001 / 1.000 |
| `sector_rotation` AAPL+49 more | largecap | 22 | 0.84 ± 0.25 | 0.84 ± 0.21 | 10 / 122 | 0.992 / 0.964 / 0.000 | 0.996 | 0.66 | +0.10 ± 0.30 | 0.054 | 0.008 / 1.000 |
| `tsmom` AAPL+49 more | largecap | 22 | 0.74 ± 0.23 | 0.65 ± 0.21 | 10 / 122 | 0.986 / 0.936 / 0.000 | 0.964 | 0.66 | +0.00 ± 0.16 | 0.000 | 0.010 / 1.000 |
| `low_vol_stocks` AAPL+49 more | largecap | 22 | 0.82 ± 0.29 | 0.57 ± 0.21 | 10 / 122 | 0.979 / 0.933 / 0.000 | 0.923 | 0.66 | +0.08 ± 0.24 | 0.019 | 0.022 / 1.000 |
| `faber_gtaa` AAPL+49 more | largecap | 22 | 0.71 ± 0.23 | 0.75 ± 0.21 | 10 / 122 | 0.979 / 0.915 / 0.000 | 0.988 | 0.66 | -0.03 ± 0.12 | 0.000 | 0.015 / 1.000 |
| `xs_momentum` AAPL+49 more | largecap | 22 | 1.01 ± 0.39 | 0.66 ± 0.21 | 10 / 122 | 0.975 / 0.942 / 0.001 | 0.966 | 0.66 | +0.27 ± 0.17 | 0.033 | 0.037 / 1.000 |
| `sixty_forty` SPY+TLT | assets | 19 | 0.81 ± 0.31 | 0.64 ± 0.23 | 8 / 39 | 0.971 / 0.938 / 0.000 | 0.978 | 0.62 | +0.11 ± 0.07 | 0.000 | 0.035 / 1.000 |
| `risk_parity` AAPL+49 more | largecap | 22 | 0.74 ± 0.29 | 0.65 ± 0.21 | 10 / 122 | 0.961 / 0.891 / 0.000 | 0.965 | 0.66 | +0.00 ± 0.05 | 0.000 | 0.035 / 1.000 |
| `high52_momentum` AAPL+49 more | largecap | 22 | 0.94 ± 0.40 | 0.67 ± 0.21 | 10 / 122 | 0.959 / 0.913 / 0.000 | 0.972 | 0.66 | +0.20 ± 0.21 | 0.030 | 0.055 / 1.000 |
| `equal_weight` AAPL+49 more | largecap | 22 | 0.74 ± 0.29 | 0.66 ± 0.21 | 10 / 122 | 0.958 / 0.886 / 0.000 | 0.968 | 0.66 | +0.00 ± 0.00 | 0.000 | 0.037 / 1.000 |

Best single-symbol stock-only pairs on the same measure (none passes 0.95):

| Pair | Universe | Folds | OOS Sharpe ± SE (fold) | OOS Sharpe ± SE (daily) | Trials: pairs / configs | DSR vs 0: N pairs / N configs / N all | DSR vs 0 daily (N pairs) | Benchmark Sharpe (daily) | ΔSharpe ± SE (fold) | DSR vs B&H (N pairs) | BH q vs 0 / vs B&H |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `vol_target` GOOGL | tech | 17 | 1.40 ± 0.33 | 0.85 ± 0.24 | 532 / 37,679 | 0.202 / 0.004 / 0.003 | 0.000 | 0.81 | +0.46 ± 0.21 | 0.006 | 0.001 / 1.000 |
| `vol_target` VOO | highvol | 11 | 1.13 ± 0.44 | 0.78 ± 0.30 | 532 / 37,679 | 0.109 / 0.005 / 0.004 | 0.000 | 0.76 | -0.11 ± 0.23 | 0.000 | 0.035 / 1.000 |
| `vix_term_structure` DIA | index | 17 | 0.77 ± 0.32 | 0.68 ± 0.24 | 158 / 10,461 | 0.063 / 0.001 / 0.000 | 0.004 | 0.75 | -0.51 ± 0.16 | 0.000 | 0.049 / 1.000 |
| `vol_target` AVGO | tech | 12 | 1.22 ± 0.27 | 1.19 ± 0.29 | 532 / 37,679 | 0.050 / 0.000 / 0.000 | 0.003 | 1.08 | -0.21 ± 0.34 | 0.000 | 0.000 / 1.000 |
| `vrp_timing` DIA | index | 22 | 0.73 ± 0.31 | 0.59 ± 0.21 | 158 / 10,461 | 0.047 / 0.000 / 0.000 | 0.000 | 0.51 | +0.07 ± 0.06 | 0.000 | 0.055 / 1.000 |
| `turn_of_month` META | tech | 10 | 0.88 ± 0.42 | 0.78 ± 0.32 | 532 / 37,679 | 0.029 / 0.000 / 0.000 | 0.000 | 0.53 | +0.33 ± 0.37 | 0.037 | 0.075 / 1.000 |

### "Beats buy-and-hold on Sharpe": the best candidates, all consistent with luck

Ranked by the daily-stitched Sharpe gain (what the lab tables report). p is one-sided for ΔSR > 0.

| Pair | Universe | Folds | OOS Sharpe ± SE (daily) | B&H Sharpe (daily) | p daily | ΔSharpe ± SE (fold) | p fold | BH q (fold / daily) | DSR vs B&H, N pairs (fold / daily) | Null-V DSR vs B&H | Trials (pairs / configs) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `double_sevens` META | tech | 10 | 0.87 ± 0.32 | 0.53 | 0.191 | +0.10 ± 0.43 | 0.403 | 1.00 / 1.00 | 0.019 / 0.000 | 0.002 | 532 / 37,679 |
| `macd` MSTR | highrisk | 22 | 0.74 ± 0.21 | 0.45 | 0.044 | +0.03 ± 0.15 | 0.416 | 1.00 / 1.00 | 0.005 / 0.000 | 0.003 | 335 / 22,381 |
| `turn_of_month` META | tech | 10 | 0.78 ± 0.32 | 0.53 | 0.187 | +0.33 ± 0.37 | 0.190 | 1.00 / 1.00 | 0.037 / 0.000 | 0.014 | 532 / 37,679 |
| `bollinger` IWM | index | 22 | 0.62 ± 0.22 | 0.39 | 0.185 | +0.41 ± 0.27 | 0.063 | 1.00 / 1.00 | 0.015 / 0.000 | 0.062 | 532 / 37,679 |
| `ibs_reversion` BIIB | biotech | 22 | 0.53 ± 0.21 | 0.33 | 0.186 | +0.19 ± 0.21 | 0.174 | 1.00 / 1.00 | 0.017 / 0.000 | 0.022 | 360 / 25,384 |
| `sector_rotation` AAPL+49 more | largecap | 22 | 0.84 ± 0.21 | 0.66 | 0.214 | +0.10 ± 0.30 | 0.366 | 1.00 / 1.00 | 0.054 / 0.529 | 0.109 | 10 / 122 |
| `golden_cross` AMD | tech | 22 | 0.67 ± 0.21 | 0.49 | 0.098 | +0.08 ± 0.09 | 0.184 | 1.00 / 1.00 | 0.000 / 0.000 | 0.015 | 532 / 37,679 |
| `trend_ensemble` AMD | tech | 22 | 0.65 ± 0.21 | 0.49 | 0.114 | +0.05 ± 0.10 | 0.289 | 1.00 / 1.00 | 0.000 / 0.000 | 0.006 | 532 / 37,679 |

### "Beats buy-and-hold on drawdown or Calmar"

108 stock-only pairs cut the annual-resolution drawdown significantly (BH q < 0.10); 0 improve Calmar significantly. By family, the significant drawdown cuts are: `donchian` 17, `vol_target` 17, `bollinger` 12, `trend_ensemble` 10, `rsi2` 10, `double_sevens` 7, `ibs_reversion` 7, `macd` 6. Best Calmar against B&H among them (daily values from the lab tables):

| Pair | Folds | Max DD (daily) | B&H max DD | Calmar | B&H Calmar | CAGR | B&H CAGR | Sharpe (daily) | B&H Sharpe | q drawdown | q Calmar |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `turn_of_month` MARA (highrisk) | 10 | 80.0% | 98.5% | 0.39 | -0.05 | 31.1% | -5.3% | 0.68 | 0.57 | 0.070 | 1.00 |
| `trend_ensemble` MARA (highrisk) | 10 | 83.0% | 98.5% | 0.35 | -0.05 | 29.3% | -5.3% | 0.64 | 0.57 | 0.041 | 1.00 |
| `vol_target` MARA (highrisk) | 10 | 29.6% | 98.5% | 0.30 | -0.05 | 9.0% | -5.3% | 0.42 | 0.57 | 0.000 | 1.00 |
| `donchian` MARA (highrisk) | 10 | 26.4% | 98.5% | 0.26 | -0.05 | 6.8% | -5.3% | 0.31 | 0.57 | 0.000 | 0.46 |
| `rsi2` IWM (index) | 22 | 10.7% | 58.6% | 0.42 | 0.15 | 4.5% | 8.6% | 0.46 | 0.39 | 0.000 | 1.00 |
| `bollinger` IWM (index) | 22 | 13.0% | 58.6% | 0.41 | 0.15 | 5.4% | 8.6% | 0.62 | 0.39 | 0.000 | 1.00 |
| `trend_ensemble` NVDA (tech) | 22 | 35.1% | 85.1% | 0.67 | 0.41 | 23.5% | 35.0% | 0.90 | 0.82 | 0.000 | 0.92 |
| `vol_target` GOOGL (tech) | 17 | 20.6% | 44.3% | 0.76 | 0.50 | 15.6% | 22.1% | 0.85 | 0.81 | 0.096 | 1.00 |

## † Model-priced option strategies (Black-Scholes with a skew, flat 2.5% half-spread on liquid names)

### Families

| Family | Members | Years | OOS Sharpe ± SE | B&H Sharpe | ΔSharpe ± SE | p (ΔSR > 0) | BH q | Worst drop-one-year p | ΔSR, p without 2008 and 2022 | DSR vs B&H (cross V) | DSR vs B&H (null V) | DSR vs 0 | Configs behind it |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `wheel` † | 23 | 22 | 0.74 ± 0.22 | 0.40 | +0.35 ± 0.12 | 0.0014 | 0.035 | 0.009 | +0.26, 0.023 | 0.018 | 0.762 | 0.000 | 1,265 |
| `cash_secured_put` † | 23 | 22 | 0.80 ± 0.24 | 0.40 | +0.41 ± 0.18 | 0.0122 | 0.149 | 0.047 | +0.27, 0.101 | 0.161 | 0.493 | 0.000 | 483 |
| `covered_call` † | 23 | 22 | 0.58 ± 0.24 | 0.40 | +0.19 ± 0.10 | 0.0305 | 0.213 | 0.067 | +0.25, 0.040 | 0.000 | 0.347 | 0.000 | 483 |
| `vrp_put_write` † | 4 | 22 | 0.60 ± 0.33 | 0.53 | +0.07 ± 0.25 | 0.3827 | 1.000 | 0.577 | -0.32, 0.791 | 0.019 | 0.024 | 0.000 | 84 |
| `long_straddle` † | 23 | 22 | 0.23 ± 0.21 | 0.40 | -0.16 ± 0.19 | 0.8056 | 1.000 | 0.880 | -0.29, 0.892 | 0.000 | 0.001 | 0.000 | 1,265 |
| `protective_put` † | 23 | 22 | 0.26 ± 0.22 | 0.40 | -0.14 ± 0.09 | 0.9476 | 1.000 | 0.989 | -0.14, 0.885 | 0.000 | 0.000 | 0.000 | 230 |
| `collar` † | 23 | 22 | 0.17 ± 0.22 | 0.40 | -0.23 ± 0.11 | 0.9804 | 1.000 | 0.989 | -0.28, 0.969 | 0.000 | 0.000 | 0.000 | 1,265 |
| `pmcc` † | 23 | 22 | -0.19 ± 0.24 | 0.40 | -0.59 ± 0.22 | 0.9955 | 1.000 | 1.000 | -0.73, 0.996 | 0.000 | 0.000 | 0.000 | 2,507 |

### Pairs, ranked by deflated Sharpe against buy-and-hold (fold level, N = pairs in its universe)

| Pair | Universe | Folds | OOS Sharpe ± SE (daily) | B&H Sharpe (daily) | p daily | ΔSharpe ± SE (fold) | p fold | BH q (fold / daily) | DSR vs B&H, N pairs (fold / daily) | Null-V DSR vs B&H | Trials (pairs / configs) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `wheel` TSLA † | tech | 10 | 0.91 ± 0.32 | 0.79 | 0.379 | +1.60 ± 0.62 | 0.005 | 1.00 / 1.00 | 0.833 / 0.000 | 0.309 | 532 / 37,679 |
| `cash_secured_put` IBB † | biotech | 21 | 0.83 ± 0.22 | 0.49 | 0.086 | +0.94 ± 0.33 | 0.002 | 1.00 / 1.00 | 0.820 / 0.000 | 0.452 | 360 / 25,384 |
| `wheel` DIA † | index | 22 | 0.62 ± 0.21 | 0.51 | 0.342 | +0.82 ± 0.37 | 0.013 | 1.00 / 1.00 | 0.654 / 0.000 | 0.327 | 158 / 10,461 |
| `cash_secured_put` VRTX † | biotech | 22 | 0.91 ± 0.21 | 0.58 | 0.038 | +0.55 ± 0.23 | 0.008 | 1.00 / 1.00 | 0.350 / 0.000 | 0.289 | 360 / 25,384 |
| `cash_secured_put` BIIB † | biotech | 22 | 0.50 ± 0.21 | 0.33 | 0.219 | +0.54 ± 0.26 | 0.019 | 1.00 / 1.00 | 0.349 / 0.000 | 0.192 | 360 / 25,384 |
| `wheel` GOOGL † | tech | 16 | 0.92 ± 0.25 | 0.82 | 0.356 | +0.80 ± 0.46 | 0.043 | 1.00 / 1.00 | 0.334 / 0.000 | 0.088 | 532 / 37,679 |
| `jade_lizard` XBI † | biotech | 16 | 0.56 ± 0.25 | 0.52 | 0.449 | +0.42 ± 0.41 | 0.154 | 1.00 / 1.00 | 0.304 / 0.000 | 0.027 | 360 / 25,384 |
| `jade_lizard` AMZN † | tech | 10 | 0.73 ± 0.32 | 0.67 | 0.436 | +0.69 ± 0.53 | 0.098 | 1.00 / 1.00 | 0.282 / 0.000 | 0.038 | 532 / 37,679 |
| `vrp_put_write` SPY † | index | 22 | 0.72 ± 0.21 | 0.53 | 0.275 | +0.75 ± 0.38 | 0.024 | 1.00 / 1.00 | 0.263 / 0.000 | 0.135 | 532 / 37,679 |
| `cash_secured_put` MSFT † | tech | 22 | 0.88 ± 0.21 | 0.62 | 0.124 | +0.75 ± 0.30 | 0.006 | 1.00 / 1.00 | 0.201 / 0.000 | 0.297 | 532 / 37,679 |

Fold-level Sharpes of put-writing pairs run well above their daily-stitched Sharpes (for example `cash_secured_put` IBB 1.44 fold vs 0.83 daily): put-writing returns are smooth within most years and lose in a few, so 22 annual points understate the risk that the daily series shows. Treat the fold-level option ΔSR as an upper bound; on the daily cross-check no option pair has a q below 1.00.

### Drawdown

128 option pairs cut drawdown significantly (q < 0.10), 0 improve Calmar significantly. Short-premium spreads cut drawdown by holding almost nothing: they also lose money (negative Sharpe), so the drawdown cut is not useful.

## Probability of backtest overfitting (strategy choice within a universe)

PBO answers: if you had picked the strategy x symbol with the best Sharpe on half the years, how often would it land in the bottom half on the other years? 0.5 is a coin flip. The trials here are already walk-forward outputs, so this measures overfitting of the *strategy choice*, the selection the lab tables make by ranking.

| Universe | Set | Trials (pairs on the common calendar) | Folds | Years | Blocks | PBO | Mean pairwise ρ | Effective independent trials |
|---|---|---|---|---|---|---|---|---|
| index | all | 153 | 22 | 2005-2026 | 10 | 0.063 | 0.18 | 125 |
| index | stock-only | 65 | 22 | 2005-2026 | 10 | 0.266 | 0.29 | 46 |
| index | option-model | 88 | 22 | 2005-2026 | 10 | 0.012 | 0.15 | 75 |
| tech | all | 274 | 10 | 2017-2026 | 4 | 0.167 | 0.07 | 255 |
| tech | stock-only | 92 | 17 | 2010-2026 | 8 | 0.271 | 0.16 | 77 |
| tech | option-model | 147 | 10 | 2017-2026 | 4 | 0.000 | 0.06 | 139 |
| highvol | all | 286 | 22 | 2005-2026 | 10 | 0.155 | 0.15 | 242 |
| highvol | stock-only | 136 | 22 | 2005-2026 | 10 | 0.163 | 0.21 | 108 |
| highvol | option-model | 150 | 22 | 2005-2026 | 10 | 0.012 | 0.15 | 127 |
| highrisk | all | 66 | 10 | 2017-2026 | 4 | 0.833 | 0.28 | 48 |
| highrisk | stock-only | 45 | 10 | 2017-2026 | 4 | 0.833 | 0.36 | 29 |
| highrisk | option-model | 21 | 12 | 2014-2025 | 6 | 0.000 | 0.21 | 17 |
| biotech | all | 204 | 21 | 2006-2026 | 10 | 0.020 | 0.10 | 185 |
| biotech | stock-only | 78 | 21 | 2006-2026 | 10 | 0.468 | 0.16 | 66 |
| biotech | option-model | 126 | 21 | 2006-2026 | 10 | 0.000 | 0.10 | 114 |
| assets | all | 8 | 16 | 2011-2026 | 8 | 0.229 | 0.47 | 5 |
| assets | stock-only | 8 | 16 | 2011-2026 | 8 | 0.229 | 0.47 | 5 |
| largecap | all | 9 | 22 | 2005-2026 | 10 | 0.520 | 0.60 | 4 |
| largecap | stock-only | 9 | 22 | 2005-2026 | 10 | 0.520 | 0.60 | 4 |
| pairs | all | 6 | 16 | 2011-2026 | 8 | 0.286 | 0.18 | 5 |
| pairs | stock-only | 6 | 16 | 2011-2026 | 8 | 0.286 | 0.18 | 5 |

Per symbol, choosing among strategies on one symbol: median PBO stock-only 0.50 over 33 symbols, option-model 0.01 over 23 symbols.

Reading: among the option structures PBO is near 0 because their ranking is stable (put-writing always beats condors and flies); that says the *ranking* persists, not that the winner beats buy-and-hold. Among stock rules PBO is 0.16 to 0.47 in the long-history universes and 0.83 in highrisk: picking "the best stock rule" from these tables is close to a coin flip in biotech and worse than one in highrisk.

## What cannot be concluded

- **Survivor universes.** Every symbol is a ticker that exists today and, for tech, highvol and highrisk, one chosen because it is big or heavily traded now. "Sharpe > 0" and the basket results (largecap, assets) mostly measure that survivors went up. They do not show that any rule would have picked them in 2005. The comparison against buy-and-hold of the same survivor is fairer (both share the bias), but rules that stay long more of the time inherit more of it.
- **Fold-level granularity.** With 8 to 22 annual observations a Sharpe has a standard error of about 0.2 to 0.4, skew and kurtosis are estimated from the same few points, and one crash year can decide a result (see the drop-one-year column). Daily series would tighten the SE only a little (it is about 1/√years either way) but would give real tail moments and a proper drawdown test. The daily cross-check proxies the daily correlation between strategy and benchmark by the log fold-return correlation (capped at 0.9), an approximation.
- **Family alignment.** Family portfolios align folds by calendar year of their midpoint, so members whose windows start in May or August are offset by a few months; members enter as their history starts.
- **The option model.** Every † number comes from Black-Scholes with a fixed skew, 1.1 x realised vol as implied vol off SPY (a built-in volatility risk premium on single names) and a flat half-spread. The lab checked only the at-the-money SPY put-write against the Cboe PUT index. The option families that pass FDR (put-writing, wheel) are exactly the ones whose edge the model hands them through that premium; they cannot be called real until checked on real option quotes.
- **Trials not counted.** The Calmar-objective runs, the 9,614 aggressive configs of round four, the zoo, the generated rules and the strategy ideas rejected before coding all add trials. Counting them would only lower the deflated Sharpes.
- **Dependence between trials.** The deflation treats trials as independent; mean pairwise correlation of fold returns is 0.1 to 0.6, so the effective number of trials is smaller (see the PBO table). With effective N the hurdle drops only slightly, because E[max] grows like √(2 ln N).

## Files

- `wave2/out/pairs_deflated.csv`: every testable pair, all statistics, q-values and DSR variants.
- `wave2/out/families_deflated.csv`: family portfolios, log and simple returns.
- `wave2/out/trials.csv`, `pbo_universe.csv`, `pbo_symbol.csv`.
- `wave2/scripts/bmstats.py` (`python3 bmstats.py` checks the port against the Rust test values), `deflate_real.py`, `make_report.py`.
