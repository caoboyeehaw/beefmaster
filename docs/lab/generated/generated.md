# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **7228 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_7228`, labels `entry | filter | sizing | exit | vehicle`, plus ` | cadence` for the low-turnover rules from `gen_2683`). Blocks: 21 entries (time-series momentum in six forms, SMA 20/100 and 50/200 crosses, MACD, Donchian, 52-week, Keltner and volatility-contraction breakouts, sector breadth, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d, 126d and 12-1), 6 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA, SPY vol below its 1-year median, SPY within 10% of its 1-year high), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 6 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor, chandelier, profit-take then trail), 13 vehicles (SPY, QQQ, their 2x and 3x funds, covered calls on SPY, QQQ and QLD, deep ITM SPY and QQQ calls, QQQ with a call spread overlay, sector ETFs) and 4 cadences (daily for `gen_0001` to `gen_2682`; weekly, every 2 weeks, or weekly with a 21-day minimum hold for their low-turnover twins, three in five of the non-dip rules). No puts. Latin squares of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded. From `gen_5244` (round 20): multi-asset rotation, 53 entries (global equities momentum, relative strength with an absolute-momentum filter, GTAA above the 10-month SMA and the VWO/AGG canary, each over 63, 126 or 252 days or the 1-3-6-12 month blend and holding the top 1, 2 or 3; asset-class trend over the same lookbacks; every fund always), no filter, equal or inverse-vol weights, a safe asset (cash, IEF or TLT) in the exit slot, a 4, 6 or 8-fund universe in the vehicle slot and a weekly, two-weekly or monthly check; long only, unlevered, at most 100% gross. From `gen_6198` (round 22): 8 more entries on the earlier filters, sizings, exits and cadences (SuperTrend 10/3, parabolic SAR, vortex 14, NR7 and Bollinger-squeeze breakouts and a close within 5% of the 52-week high on the twelve single-index vehicles, mostly on the slow cadences; the turn of the month in an uptrend and Connors' Double 7s dip, daily, on SPY, QQQ and their 2x and 3x funds).
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 7228 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.69e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0491 (0.78 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **7179 of 7228 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 7228); 1593 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 1593 do both with no blow-up.
- **Finalists** (187 rules on the full seeds): 187 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.39. Median out-of-sample Sharpe of the in-sample top 100: 0.46, of all rules: 0.25.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.44 | +10% | +71% | 0 |
| hold SPY (screen seeds) | 36 | -0.06 | 0.41 | +5% | +69% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.42 | +6% | +71% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +5% | +69% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 7228 rules on the screening seeds. DSR on the full seeds (N = 7228).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 5 | 0.75 | +12% | +46% | 0/120 | 0.12 |
| 2 | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check | 447 | 0.72 | +11% | +34% | 0/120 | 0.08 |
| 3 | gen_6416 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check + 21d min hold | 59 | 0.72 | +14% | +48% | 0/120 | 0.04 |
| 4 | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min hold | 853 | 0.71 | +12% | +39% | 0/120 | 0.11 |
| 5 | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 234 | 0.71 | +8% | +22% | 0/120 | 0.12 |
| 6 | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 55 | 0.70 | +9% | +28% | 0/120 | 0.05 |
| 7 | gen_6265 | SuperTrend 10/3 ATR trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check | 491 | 0.69 | +9% | +33% | 0/120 | 0.04 |
| 8 | gen_6706 | NR7 narrow-range breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 31 | 0.69 | +10% | +47% | 0/120 | 0.02 |
| 9 | gen_6245 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 29 | 0.69 | +7% | +17% | 0/120 | 0.07 |
| 10 | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min hold | 120 | 0.69 | +7% | +20% | 0/120 | 0.06 |
| 11 | gen_6219 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 127 | 0.68 | +8% | +19% | 0/120 | 0.09 |
| 12 | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 121 | 0.68 | +7% | +21% | 0/120 | 0.02 |
| 13 | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check + 21d min hold | 823 | 0.68 | +8% | +24% | 0/120 | 0.05 |
| 14 | gen_6375 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 311 | 0.68 | +8% | +28% | 0/120 | 0.02 |
| 15 | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 88 | 0.68 | +11% | +44% | 0/120 | 0.02 |
| 16 | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 39 | 0.67 | +7% | +24% | 0/120 | 0.04 |
| 17 | gen_6244 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · check every 2 weeks | 181 | 0.67 | +6% | +22% | 0/120 | 0.01 |
| 18 | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · weekly check + 21d min hold | 152 | 0.67 | +10% | +45% | 0/120 | 0.00 |
| 19 | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop · 3x SPY (UPRO) · weekly check + 21d min hold | 329 | 0.66 | +9% | +27% | 0/120 | 0.02 |
| 20 | gen_6218 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min hold | 133 | 0.66 | +7% | +19% | 0/120 | 0.04 |
| 21 | gen_6388 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x SPY (SSO) · weekly check + 21d min hold | 147 | 0.66 | +8% | +24% | 0/120 | 0.02 |
| 22 | gen_6726 | NR7 narrow-range breakout · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check + 21d min hold | 34 | 0.66 | +6% | +24% | 0/120 | 0.01 |
| 23 | gen_6515 | Vortex(14) VI+ over VI- · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 93 | 0.66 | +8% | +22% | 0/120 | 0.01 |
| 24 | gen_6681 | NR7 narrow-range breakout · VIX below VIX3M · equal weight · signal flip · QQQ shares · weekly check + 21d min hold | 52 | 0.66 | +13% | +51% | 0/120 | 0.01 |
| 25 | gen_6246 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 63 | 0.65 | +7% | +24% | 0/120 | 0.01 |

## The in-sample top 10 out of sample (SYNTHETIC scenarios, full seeds)

| IS rank | id | rule | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|
| 1 | gen_3330 | TSMOM 12-1 month · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check | 0.31 | 0.39 | +4% | +20% | 0/120 |
| 2 | gen_3319 | TSMOM 12-1 month · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 0.28 | 0.37 | +4% | +22% | 0/120 |
| 3 | gen_2834 | TSMOM 252d · VIX below VIX3M · vol target 20% · time stop · 2x SPY (SSO) · weekly check | 0.30 | 0.24 | +3% | +42% | 0/120 |
| 4 | gen_2842 | TSMOM 252d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 0.32 | 0.42 | +4% | +18% | 0/120 |
| 5 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.25 | 0.75 | +12% | +46% | 0/120 |
| 6 | gen_2665 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 0.33 | 0.35 | +6% | +39% | 0/120 |
| 7 | gen_4003 | TSMOM 252d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 0.29 | 0.51 | +7% | +39% | 0/120 |
| 8 | gen_3204 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · 2x QQQ (QLD) · weekly check | 0.28 | 0.30 | +4% | +23% | 0/120 |
| 9 | gen_0252 | TSMOM 252d · VIX below VIX3M · vol target 20% · time stop · 2x SPY (SSO) | 0.27 | 0.24 | +3% | +48% | 0/120 |
| 10 | gen_0986 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.26 | 0.19 | +3% | +21% | 0/120 |

## Which blocks win (SYNTHETIC scenarios): per-block survival

Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.

| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| entry | Sector momentum 63d top 3 | 38 | +100% | +76% | +0% | +76% | 0.45 | 0 | 0 |
| entry | Global equities momentum 126d top 2 | 18 | +100% | +72% | +0% | +72% | 0.45 | 0 | 0 |
| entry | Sector momentum 126d top 2 | 37 | +100% | +68% | +0% | +68% | 0.49 | 0 | 0 |
| entry | Global equities momentum 126d top 3 | 18 | +100% | +61% | +0% | +61% | 0.46 | 0 | 0 |
| entry | Kaufman AMA 10/2/30 trend | 153 | +99% | +54% | +0% | +54% | 0.44 | 29 | 11 |
| entry | SuperTrend 10/3 ATR trend | 154 | +100% | +53% | +0% | +53% | 0.42 | 16 | 10 |
| entry | Vortex(14) VI+ over VI- | 153 | +100% | +51% | +0% | +51% | 0.42 | 7 | 7 |
| entry | Global equities momentum 126d top 1 | 18 | +100% | +50% | +0% | +50% | 0.42 | 0 | 0 |
| entry | TSMOM 126d | 311 | +98% | +48% | +0% | +48% | 0.40 | 1 | 0 |
| entry | MACD 12/26/9 trend | 192 | +100% | +45% | +0% | +45% | 0.39 | 15 | 1 |
| entry | Parabolic SAR 0.02/0.2 trend | 155 | +99% | +45% | +0% | +45% | 0.36 | 9 | 7 |
| entry | Aroon(25) up over down | 153 | +100% | +44% | +0% | +44% | 0.39 | 4 | 5 |
| entry | TSMOM 63d | 309 | +100% | +43% | +0% | +43% | 0.39 | 2 | 0 |
| entry | Global equities momentum 63d top 3 | 18 | +100% | +39% | +0% | +39% | 0.39 | 0 | 0 |
| entry | NR7 narrow-range breakout | 149 | +100% | +38% | +0% | +38% | 0.36 | 2 | 3 |
| entry | TSMOM 63d accelerating | 198 | +100% | +35% | +0% | +35% | 0.36 | 2 | 0 |
| entry | Dual momentum 126d vs IEF | 171 | +100% | +32% | +0% | +32% | 0.37 | 0 | 0 |
| entry | Bollinger 20/2 breakout | 154 | +100% | +29% | +0% | +29% | 0.32 | 4 | 2 |
| entry | Heikin-Ashi 3-bar trend | 154 | +99% | +28% | +0% | +28% | 0.28 | 1 | 0 |
| entry | Global equities momentum 63d top 1 | 18 | +100% | +28% | +0% | +28% | 0.39 | 0 | 0 |
| entry | Global equities momentum 63d top 2 | 18 | +100% | +28% | +0% | +28% | 0.39 | 0 | 0 |
| entry | SMA 50/200 cross | 307 | +99% | +28% | +0% | +28% | 0.34 | 0 | 0 |
| entry | SMA 20/100 cross | 310 | +100% | +27% | +0% | +27% | 0.34 | 0 | 0 |
| entry | Sector breadth 6 of 9 above 200d | 195 | +100% | +26% | +0% | +26% | 0.33 | 0 | 0 |
| entry | TSMOM 21/126 agreement | 193 | +98% | +26% | +0% | +26% | 0.33 | 0 | 0 |
| entry | 3/10 oscillator momentum | 155 | +99% | +25% | +0% | +25% | 0.23 | 7 | 4 |
| entry | Ichimoku 9/26/52 above cloud | 149 | +100% | +15% | +0% | +15% | 0.29 | 1 | 0 |
| entry | Sector momentum 12-1 top 3 | 20 | +100% | +15% | +0% | +15% | 0.26 | 0 | 0 |
| entry | Donchian 55/20 breakout | 309 | +100% | +15% | +0% | +15% | 0.28 | 0 | 0 |
| entry | TSMOM 12-1 month | 195 | +100% | +14% | +0% | +14% | 0.25 | 0 | 0 |
| entry | Keltner 20/2 ATR breakout | 198 | +100% | +13% | +0% | +13% | 0.27 | 0 | 0 |
| entry | Volatility-contraction breakout | 193 | +100% | +6% | +0% | +6% | 0.22 | 0 | 0 |
| entry | TSMOM 252d | 306 | +100% | +6% | +0% | +6% | 0.21 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 1 | 18 | +89% | +6% | +0% | +6% | 0.29 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 2 | 18 | +100% | +6% | +0% | +6% | 0.29 | 0 | 0 |
| entry | ADX(14) above 25 with +DI over -DI | 155 | +100% | +4% | +0% | +4% | 0.19 | 0 | 0 |
| entry | Bollinger squeeze 126d low breakout | 155 | +100% | +1% | +0% | +1% | 0.09 | 0 | 0 |
| entry | Dual momentum 252d vs IEF | 173 | +100% | +1% | +0% | +1% | 0.17 | 0 | 0 |
| entry | 52-week high breakout | 307 | +100% | +0% | +0% | +0% | -0.10 | 0 | 0 |
| entry | RSI(2) dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.19 | 0 | 0 |
| entry | IBS dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.24 | 0 | 0 |
| entry | Global equities momentum 252d top 1 | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Global equities momentum 252d top 2 | 18 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| entry | Global equities momentum 252d top 3 | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 3 | 18 | +100% | +0% | +0% | +0% | 0.28 | 0 | 0 |
| entry | Relative strength 63d top 1 + absolute momentum | 18 | +78% | +0% | +0% | +0% | 0.17 | 0 | 0 |
| entry | Relative strength 63d top 2 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.20 | 0 | 0 |
| entry | Relative strength 63d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.22 | 0 | 0 |
| entry | Relative strength 126d top 1 + absolute momentum | 18 | +89% | +0% | +0% | +0% | 0.06 | 0 | 0 |
| entry | Relative strength 126d top 2 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.20 | 0 | 0 |
| entry | Relative strength 126d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.21 | 0 | 0 |
| entry | Relative strength 252d top 1 + absolute momentum | 18 | +100% | +0% | +0% | +0% | -0.05 | 0 | 0 |
| entry | Relative strength 252d top 2 + absolute momentum | 18 | +100% | +0% | +0% | +0% | -0.04 | 0 | 0 |
| entry | Relative strength 252d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | -0.04 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 1 + absolute momentum | 18 | +56% | +0% | +0% | +0% | 0.06 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 2 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.07 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.09 | 0 | 0 |
| entry | GTAA 63d top 1 above 10-month SMA | 18 | +61% | +0% | +0% | +0% | 0.03 | 0 | 0 |
| entry | GTAA 63d top 2 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.06 | 0 | 0 |
| entry | GTAA 63d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.08 | 0 | 0 |
| entry | GTAA 126d top 1 above 10-month SMA | 18 | +72% | +0% | +0% | +0% | 0.03 | 0 | 0 |
| entry | GTAA 126d top 2 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | GTAA 126d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| entry | GTAA 252d top 1 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | -0.05 | 0 | 0 |
| entry | GTAA 252d top 2 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | -0.06 | 0 | 0 |
| entry | GTAA 252d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.04 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 1 above 10-month SMA | 18 | +78% | +0% | +0% | +0% | 0.07 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 2 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.05 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | 0.08 | 0 | 0 |
| entry | VWO/AGG canary 63d top 1 | 18 | +100% | +0% | +0% | +0% | 0.26 | 0 | 0 |
| entry | VWO/AGG canary 63d top 2 | 18 | +100% | +0% | +0% | +0% | 0.24 | 0 | 0 |
| entry | VWO/AGG canary 63d top 3 | 18 | +100% | +0% | +0% | +0% | 0.23 | 0 | 0 |
| entry | VWO/AGG canary 126d top 1 | 18 | +100% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | VWO/AGG canary 126d top 2 | 18 | +100% | +0% | +0% | +0% | 0.23 | 0 | 0 |
| entry | VWO/AGG canary 126d top 3 | 18 | +100% | +0% | +0% | +0% | 0.19 | 0 | 0 |
| entry | VWO/AGG canary 252d top 1 | 18 | +100% | +0% | +0% | +0% | -0.04 | 0 | 0 |
| entry | VWO/AGG canary 252d top 2 | 18 | +100% | +0% | +0% | +0% | 0.01 | 0 | 0 |
| entry | VWO/AGG canary 252d top 3 | 18 | +100% | +0% | +0% | +0% | 0.03 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 1 | 18 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 2 | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 3 | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Asset-class trend 63d all assets | 18 | +100% | +0% | +0% | +0% | 0.18 | 0 | 0 |
| entry | Asset-class trend 126d all assets | 18 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Asset-class trend 252d all assets | 18 | +100% | +0% | +0% | +0% | -0.09 | 0 | 0 |
| entry | Asset-class trend 1-3-6-12 blend all assets | 18 | +100% | +0% | +0% | +0% | 0.04 | 0 | 0 |
| entry | All assets held (no timing) | 18 | +100% | +0% | +0% | +0% | 0.16 | 0 | 0 |
| entry | Within 5% of 52-week high | 154 | +100% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | Turn of the month in uptrend | 55 | +100% | +0% | +0% | +0% | 0.20 | 0 | 0 |
| entry | Double 7s dip in uptrend | 56 | +100% | +0% | +0% | +0% | 0.19 | 0 | 0 |
| filter | VIX below VIX3M | 1180 | +100% | +44% | +0% | +44% | 0.39 | 56 | 33 |
| filter | HYG/IEF above 50d SMA | 1199 | +100% | +29% | +0% | +29% | 0.32 | 19 | 15 |
| filter | SPY 20d vol below 1y median | 851 | +100% | +25% | +0% | +25% | 0.29 | 16 | 2 |
| filter | no filter | 1958 | +98% | +18% | +0% | +18% | 0.21 | 9 | 0 |
| filter | SPY above 200d SMA | 1125 | +100% | +14% | +0% | +14% | 0.26 | 0 | 0 |
| filter | SPY within 10% of 1y high | 915 | +100% | +1% | +0% | +1% | 0.08 | 0 | 0 |
| sizing | ATR risk 2% | 1532 | +100% | +29% | +0% | +29% | 0.32 | 27 | 16 |
| sizing | vol target 20% | 1734 | +100% | +27% | +0% | +27% | 0.29 | 33 | 17 |
| sizing | vol target 10% | 1711 | +100% | +25% | +0% | +25% | 0.28 | 30 | 14 |
| sizing | equal weight | 1918 | +97% | +13% | +0% | +13% | 0.15 | 10 | 3 |
| sizing | inverse vol 63d | 333 | +100% | +6% | +0% | +6% | 0.14 | 0 | 0 |
| exit | profit-take 15% then trail | 836 | +100% | +38% | +0% | +38% | 0.35 | 40 | 23 |
| exit | time stop | 1061 | +100% | +28% | +0% | +28% | 0.28 | 22 | 11 |
| exit | signal flip | 1087 | +99% | +25% | +0% | +25% | 0.29 | 11 | 7 |
| exit | ATR trail 3x | 1249 | +100% | +24% | +0% | +24% | 0.27 | 15 | 6 |
| exit | chandelier 3x ATR(22) | 794 | +99% | +17% | +0% | +17% | 0.21 | 4 | 1 |
| exit | drawdown floor 25% | 1247 | +100% | +17% | +0% | +17% | 0.24 | 8 | 2 |
| exit | safe asset cash | 330 | +98% | +10% | +0% | +10% | 0.18 | 0 | 0 |
| exit | safe asset IEF | 312 | +96% | +6% | +0% | +6% | 0.13 | 0 | 0 |
| exit | safe asset TLT | 312 | +96% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| vehicle | sector ETFs | 95 | +100% | +60% | +0% | +60% | 0.44 | 0 | 0 |
| vehicle | QQQ shares | 727 | +100% | +42% | +0% | +42% | 0.38 | 28 | 17 |
| vehicle | 2x QQQ (QLD) | 542 | +100% | +39% | +0% | +39% | 0.37 | 17 | 10 |
| vehicle | 3x QQQ (TQQQ) | 448 | +100% | +37% | +0% | +37% | 0.34 | 15 | 9 |
| vehicle | 2x QQQ (QLD) + covered call | 350 | +100% | +27% | +0% | +27% | 0.31 | 8 | 1 |
| vehicle | SPY shares | 727 | +100% | +27% | +0% | +27% | 0.31 | 9 | 6 |
| vehicle | 2x SPY (SSO) | 540 | +100% | +26% | +0% | +26% | 0.29 | 8 | 4 |
| vehicle | 3x SPY (UPRO) | 438 | +100% | +24% | +0% | +24% | 0.30 | 6 | 3 |
| vehicle | QQQ + covered call | 465 | +100% | +22% | +0% | +22% | 0.29 | 8 | 0 |
| vehicle | SPY + covered call | 585 | +100% | +20% | +0% | +20% | 0.29 | 1 | 0 |
| vehicle | QQQ + call spread overlay | 464 | +100% | +7% | +0% | +7% | 0.17 | 0 | 0 |
| vehicle | 4-asset rotation (SPY/EFA/TLT/GLD) | 318 | +100% | +7% | +0% | +7% | 0.19 | 0 | 0 |
| vehicle | 6-asset rotation (SPY/EFA/IWM/TLT/GLD/DBC) | 318 | +95% | +6% | +0% | +6% | 0.09 | 0 | 0 |
| vehicle | 8-asset rotation (SPY/IWM/EFA/EEM/VNQ/TLT/GLD/DBC) | 318 | +95% | +4% | +0% | +4% | 0.13 | 0 | 0 |
| vehicle | QQQ deep ITM call | 506 | +98% | +2% | +0% | +2% | 0.04 | 0 | 0 |
| vehicle | SPY deep ITM call | 387 | +98% | +0% | +0% | +0% | -0.07 | 0 | 0 |
| cadence | weekly check + 21d min hold | 1020 | +100% | +36% | +0% | +36% | 0.33 | 46 | 28 |
| cadence | check every 2 weeks | 1344 | +99% | +25% | +0% | +25% | 0.26 | 38 | 4 |
| cadence | daily check | 3200 | +100% | +19% | +0% | +19% | 0.25 | 7 | 9 |
| cadence | weekly check | 1346 | +99% | +19% | +0% | +19% | 0.21 | 9 | 9 |
| cadence | monthly check | 318 | +100% | +7% | +0% | +7% | 0.14 | 0 | 0 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + … | 0.75 | +12% | +46% | 0.12 |
| gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekl… | 0.72 | +11% | +34% | 0.08 |
| gen_6416 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly c… | 0.72 | +14% | +48% | 0.04 |
| gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min… | 0.71 | +12% | +39% | 0.11 |
| gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 0.71 | +8% | +22% | 0.12 |
| gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 0.70 | +9% | +28% | 0.05 |
| gen_6265 | SuperTrend 10/3 ATR trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekl… | 0.69 | +9% | +33% | 0.04 |
| gen_6706 | NR7 narrow-range breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check… | 0.69 | +10% | +47% | 0.02 |
| gen_6245 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 0.69 | +7% | +17% | 0.07 |
| gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min… | 0.69 | +7% | +20% | 0.06 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
