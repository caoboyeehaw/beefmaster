# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **2682 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_2682`, labels `entry | filter | sizing | exit | vehicle`). Blocks: 13 entries (time-series momentum 63/126/252d, SMA 20/100 and 50/200 crosses, Donchian 55/20 and 52-week breakouts, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d top 3 and 126d top 2), 4 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 4 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor) and 9 vehicles (SPY, QQQ, SSO, QLD, UPRO, TQQQ, SPY with covered calls, a deep ITM QQQ call, sector ETFs). No puts. A 4 x 4 Latin square of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded.
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 2682 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.56e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0441 (0.70 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **2669 of 2682 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 2682); 476 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 476 do both with no blow-up.
- **Finalists** (197 rules on the full seeds): 197 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.49. Median out-of-sample Sharpe of the in-sample top 100: 0.20, of all rules: 0.25.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.43 | +6% | +70% | 0 |
| hold SPY (screen seeds) | 36 | -0.07 | 0.41 | +5% | +68% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.43 | +6% | +70% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +4% | +68% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 2682 rules on the screening seeds. DSR on the full seeds (N = 2682).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_0346 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 167 | 0.61 | +8% | +21% | 0/120 | 0.15 |
| 2 | gen_2371 | SMA 20/100 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 114 | 0.60 | +10% | +37% | 0/120 | 0.05 |
| 3 | gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 148 | 0.59 | +10% | +31% | 0/120 | 0.04 |
| 4 | gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 225 | 0.59 | +8% | +17% | 0/120 | 0.08 |
| 5 | gen_2261 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 580 | 0.58 | +9% | +27% | 0/120 | 0.02 |
| 6 | gen_0071 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 250 | 0.58 | +8% | +18% | 0/120 | 0.08 |
| 7 | gen_0051 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) | 291 | 0.57 | +7% | +18% | 0/120 | 0.06 |
| 8 | gen_0073 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQQ) | 452 | 0.57 | +12% | +39% | 0/120 | 0.07 |
| 9 | gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x SPY (UPRO) | 462 | 0.57 | +6% | +19% | 0/120 | 0.01 |
| 10 | gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 221 | 0.57 | +6% | +18% | 0/120 | 0.01 |
| 11 | gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQQ shares | 495 | 0.57 | +11% | +38% | 0/120 | 0.05 |
| 12 | gen_0055 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 321 | 0.57 | +11% | +39% | 0/120 | 0.01 |
| 13 | gen_0053 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 166 | 0.57 | +7% | +18% | 0/120 | 0.01 |
| 14 | gen_0026 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 193 | 0.56 | +6% | +18% | 0/120 | 0.01 |
| 15 | gen_0027 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares | 286 | 0.56 | +9% | +32% | 0/120 | 0.03 |
| 16 | gen_2251 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) | 234 | 0.55 | +6% | +18% | 0/120 | 0.01 |
| 17 | gen_2382 | SMA 20/100 cross · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) | 74 | 0.55 | +6% | +22% | 0/120 | 0.01 |
| 18 | gen_0029 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 388 | 0.55 | +9% | +41% | 0/120 | 0.00 |
| 19 | gen_1467 | MACD 12/26/9 trend · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) | 207 | 0.54 | +4% | +14% | 0/120 | 0.01 |
| 20 | gen_1484 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 208 | 0.54 | +7% | +28% | 0/120 | 0.00 |
| 21 | gen_0072 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · ATR trail 3x · 3x QQQ (TQQQ) | 513 | 0.54 | +6% | +17% | 0/120 | 0.03 |
| 22 | gen_0070 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · 3x QQQ (TQQQ) | 336 | 0.54 | +10% | +35% | 0/120 | 0.02 |
| 23 | gen_2250 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) | 224 | 0.54 | +8% | +37% | 0/120 | 0.00 |
| 24 | gen_1812 | Sector breadth 6 of 9 above 200d · SPY above 200d SMA · vol target 20% · profit-take 15% then trail · QQQ shares | 1368 | 0.53 | +10% | +42% | 0/120 | 0.00 |
| 25 | gen_0020 | TSMOM 63d · no filter · ATR risk 2% · time stop · QQQ shares | 355 | 0.53 | +5% | +23% | 0/120 | 0.00 |

## The in-sample top 10 out of sample (SYNTHETIC scenarios, full seeds)

| IS rank | id | rule | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|
| 1 | gen_0986 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.30 | 0.18 | +3% | +22% | 0/120 |
| 2 | gen_1009 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · time stop · 2x QQQ (QLD) | 0.28 | 0.16 | +3% | +22% | 0/120 |
| 3 | gen_2665 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 0.33 | 0.35 | +6% | +45% | 0/120 |
| 4 | gen_1029 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · 3x QQQ (TQQQ) | 0.30 | 0.16 | +3% | +22% | 0/120 |
| 5 | gen_0984 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · signal flip · QQQ shares | 0.30 | 0.29 | +4% | +25% | 0/120 |
| 6 | gen_1027 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · signal flip · 3x QQQ (TQQQ) | 0.31 | 0.28 | +4% | +25% | 0/120 |
| 7 | gen_1011 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · 2x QQQ (QLD) | 0.30 | 0.28 | +4% | +26% | 0/120 |
| 8 | gen_0969 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · time stop · SPY shares | 0.26 | 0.19 | +3% | +32% | 0/120 |
| 9 | gen_1019 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · time stop · 3x SPY (UPRO) | 0.26 | 0.20 | +3% | +34% | 0/120 |
| 10 | gen_2650 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x SPY (SSO) | 0.25 | 0.20 | +4% | +23% | 0/120 |

## Which blocks win (SYNTHETIC scenarios): per-block survival

Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.

| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| entry | TSMOM 126d | 194 | +97% | +43% | +0% | +43% | 0.37 | 29 | 0 |
| entry | TSMOM 63d | 192 | +100% | +41% | +0% | +41% | 0.37 | 27 | 27 |
| entry | TSMOM 63d accelerating | 122 | +100% | +32% | +0% | +32% | 0.36 | 7 | 3 |
| entry | SMA 50/200 cross | 194 | +99% | +30% | +0% | +30% | 0.34 | 14 | 0 |
| entry | Sector breadth 6 of 9 above 200d | 122 | +99% | +29% | +0% | +29% | 0.33 | 10 | 7 |
| entry | SMA 20/100 cross | 192 | +100% | +26% | +0% | +26% | 0.34 | 4 | 5 |
| entry | MACD 12/26/9 trend | 122 | +100% | +23% | +0% | +23% | 0.31 | 2 | 2 |
| entry | Dual momentum 126d vs IEF | 107 | +100% | +17% | +0% | +17% | 0.35 | 0 | 2 |
| entry | Donchian 55/20 breakout | 192 | +100% | +16% | +0% | +16% | 0.32 | 4 | 4 |
| entry | Sector momentum 126d top 2 | 23 | +100% | +13% | +0% | +13% | 0.29 | 0 | 0 |
| entry | TSMOM 21/126 agreement | 122 | +98% | +11% | +0% | +11% | 0.29 | 0 | 0 |
| entry | Keltner 20/2 ATR breakout | 122 | +100% | +11% | +0% | +11% | 0.25 | 0 | 0 |
| entry | Sector momentum 63d top 3 | 23 | +100% | +9% | +0% | +9% | 0.28 | 0 | 0 |
| entry | TSMOM 252d | 192 | +99% | +8% | +0% | +8% | 0.23 | 3 | 0 |
| entry | TSMOM 12-1 month | 122 | +100% | +7% | +0% | +7% | 0.21 | 0 | 0 |
| entry | Volatility-contraction breakout | 122 | +100% | +1% | +0% | +1% | 0.18 | 0 | 0 |
| entry | 52-week high breakout | 192 | +100% | +0% | +0% | +0% | -0.12 | 0 | 0 |
| entry | RSI(2) dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.17 | 0 | 0 |
| entry | IBS dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.22 | 0 | 0 |
| entry | Dual momentum 252d vs IEF | 107 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| entry | Sector momentum 12-1 top 3 | 12 | +100% | +0% | +0% | +0% | 0.16 | 0 | 0 |
| filter | VIX below VIX3M | 533 | +100% | +35% | +0% | +35% | 0.36 | 53 | 27 |
| filter | no filter | 450 | +99% | +22% | +0% | +22% | 0.29 | 15 | 4 |
| filter | HYG/IEF above 50d SMA | 535 | +99% | +18% | +0% | +18% | 0.28 | 19 | 12 |
| filter | SPY above 200d SMA | 494 | +99% | +15% | +0% | +15% | 0.27 | 12 | 6 |
| filter | SPY 20d vol below 1y median | 329 | +100% | +7% | +0% | +7% | 0.22 | 1 | 1 |
| filter | SPY within 10% of 1y high | 341 | +100% | +1% | +0% | +1% | 0.07 | 0 | 0 |
| sizing | vol target 20% | 744 | +100% | +21% | +0% | +21% | 0.26 | 37 | 21 |
| sizing | ATR risk 2% | 668 | +100% | +19% | +0% | +19% | 0.29 | 27 | 12 |
| sizing | vol target 10% | 738 | +100% | +18% | +0% | +18% | 0.26 | 28 | 15 |
| sizing | equal weight | 532 | +98% | +12% | +0% | +12% | 0.14 | 8 | 2 |
| exit | profit-take 15% then trail | 319 | +100% | +29% | +0% | +29% | 0.32 | 25 | 18 |
| exit | time stop | 475 | +99% | +24% | +0% | +24% | 0.27 | 38 | 16 |
| exit | signal flip | 498 | +99% | +19% | +0% | +19% | 0.26 | 18 | 9 |
| exit | ATR trail 3x | 544 | +100% | +18% | +0% | +18% | 0.26 | 15 | 6 |
| exit | drawdown floor 25% | 544 | +100% | +10% | +0% | +10% | 0.23 | 2 | 1 |
| exit | chandelier 3x ATR(22) | 302 | +98% | +7% | +0% | +7% | 0.17 | 2 | 0 |
| vehicle | QQQ shares | 334 | +100% | +36% | +0% | +36% | 0.36 | 36 | 18 |
| vehicle | 2x QQQ (QLD) | 250 | +100% | +32% | +0% | +32% | 0.35 | 20 | 12 |
| vehicle | 3x QQQ (TQQQ) | 201 | +100% | +31% | +0% | +31% | 0.34 | 20 | 14 |
| vehicle | 3x SPY (UPRO) | 199 | +100% | +20% | +0% | +20% | 0.28 | 5 | 2 |
| vehicle | SPY shares | 335 | +100% | +18% | +0% | +18% | 0.30 | 9 | 2 |
| vehicle | 2x SPY (SSO) | 246 | +100% | +17% | +0% | +17% | 0.28 | 5 | 1 |
| vehicle | 2x QQQ (QLD) + covered call | 126 | +100% | +17% | +0% | +17% | 0.30 | 2 | 1 |
| vehicle | SPY + covered call | 243 | +100% | +13% | +0% | +13% | 0.28 | 2 | 0 |
| vehicle | sector ETFs | 58 | +100% | +9% | +0% | +9% | 0.27 | 0 | 0 |
| vehicle | QQQ + covered call | 168 | +100% | +8% | +0% | +8% | 0.26 | 1 | 0 |
| vehicle | QQQ + call spread overlay | 168 | +100% | +1% | +0% | +1% | 0.13 | 0 | 0 |
| vehicle | QQQ deep ITM call | 214 | +96% | +0% | +0% | +0% | -0.02 | 0 | 0 |
| vehicle | SPY deep ITM call | 140 | +96% | +0% | +0% | +0% | -0.23 | 0 | 0 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_0346 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.61 | +8% | +21% | 0.15 |
| gen_2371 | SMA 20/100 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 0.60 | +10% | +37% | 0.05 |
| gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 0.59 | +10% | +31% | 0.04 |
| gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.59 | +8% | +17% | 0.08 |
| gen_2261 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 0.58 | +9% | +27% | 0.02 |
| gen_0071 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 0.58 | +8% | +18% | 0.08 |
| gen_0051 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) | 0.57 | +7% | +18% | 0.06 |
| gen_0073 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQQ) | 0.57 | +12% | +39% | 0.07 |
| gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x SPY (UPRO) | 0.57 | +6% | +19% | 0.01 |
| gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 0.57 | +6% | +18% | 0.01 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
