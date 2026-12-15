# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **6197 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_6197`, labels `entry | filter | sizing | exit | vehicle`, plus ` | cadence` for the low-turnover rules from `gen_2683`). Blocks: 21 entries (time-series momentum in six forms, SMA 20/100 and 50/200 crosses, MACD, Donchian, 52-week, Keltner and volatility-contraction breakouts, sector breadth, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d, 126d and 12-1), 6 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA, SPY vol below its 1-year median, SPY within 10% of its 1-year high), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 6 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor, chandelier, profit-take then trail), 13 vehicles (SPY, QQQ, their 2x and 3x funds, covered calls on SPY, QQQ and QLD, deep ITM SPY and QQQ calls, QQQ with a call spread overlay, sector ETFs) and 4 cadences (daily for `gen_0001` to `gen_2682`; weekly, every 2 weeks, or weekly with a 21-day minimum hold for their low-turnover twins, three in five of the non-dip rules). No puts. Latin squares of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded. From `gen_5244` (round 20): multi-asset rotation, 53 entries (global equities momentum, relative strength with an absolute-momentum filter, GTAA above the 10-month SMA and the VWO/AGG canary, each over 63, 126 or 252 days or the 1-3-6-12 month blend and holding the top 1, 2 or 3; asset-class trend over the same lookbacks; every fund always), no filter, equal or inverse-vol weights, a safe asset (cash, IEF or TLT) in the exit slot, a 4, 6 or 8-fund universe in the vehicle slot and a weekly, two-weekly or monthly check; long only, unlevered, at most 100% gross.
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 6197 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.67e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0483 (0.77 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **6149 of 6197 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 6197); 1307 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 1307 do both with no blow-up.
- **Finalists** (187 rules on the full seeds): 187 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.36. Median out-of-sample Sharpe of the in-sample top 100: 0.44, of all rules: 0.25.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.44 | +10% | +71% | 0 |
| hold SPY (screen seeds) | 36 | -0.06 | 0.41 | +5% | +69% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.42 | +6% | +71% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +5% | +69% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 6197 rules on the screening seeds. DSR on the full seeds (N = 6197).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 5 | 0.75 | +12% | +46% | 0/120 | 0.16 |
| 2 | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check | 362 | 0.72 | +11% | +34% | 0/120 | 0.11 |
| 3 | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min hold | 695 | 0.71 | +12% | +39% | 0/120 | 0.15 |
| 4 | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 193 | 0.71 | +8% | +22% | 0/120 | 0.16 |
| 5 | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 47 | 0.70 | +9% | +28% | 0/120 | 0.07 |
| 6 | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min hold | 104 | 0.69 | +7% | +20% | 0/120 | 0.08 |
| 7 | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 105 | 0.68 | +7% | +21% | 0/120 | 0.03 |
| 8 | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check + 21d min hold | 671 | 0.68 | +8% | +24% | 0/120 | 0.07 |
| 9 | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 75 | 0.68 | +11% | +44% | 0/120 | 0.03 |
| 10 | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 36 | 0.67 | +7% | +24% | 0/120 | 0.05 |
| 11 | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · weekly check + 21d min hold | 127 | 0.67 | +10% | +45% | 0/120 | 0.00 |
| 12 | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop · 3x SPY (UPRO) · weekly check + 21d min hold | 263 | 0.66 | +9% | +27% | 0/120 | 0.03 |
| 13 | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 18 | 0.65 | +9% | +44% | 0/120 | 0.01 |
| 14 | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 73 | 0.65 | +7% | +25% | 0/120 | 0.06 |
| 15 | gen_3224 | Sector momentum 63d top 3 · VIX below VIX3M · vol target 20% · signal flip · sector ETFs · weekly check | 510 | 0.65 | +11% | +34% | 0/120 | 0.04 |
| 16 | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x SPY (SSO) · weekly check + 21d min hold | 100 | 0.64 | +7% | +19% | 0/120 | 0.01 |
| 17 | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · 2x SPY (SSO) · weekly check + 21d min hold | 601 | 0.64 | +13% | +44% | 0/120 | 0.02 |
| 18 | gen_4525 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) | 151 | 0.64 | +9% | +35% | 0/120 | 0.00 |
| 19 | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x SPY (SSO) · weekly check + 21d min hold | 145 | 0.64 | +12% | +41% | 0/120 | 0.01 |
| 20 | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check | 63 | 0.64 | +9% | +40% | 0/120 | 0.00 |
| 21 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 596 | 0.64 | +6% | +21% | 0/120 | 0.00 |
| 22 | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR trail 3x · 3x QQQ (TQQQ) · weekly check | 383 | 0.63 | +6% | +23% | 0/120 | 0.04 |
| 23 | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · check every 2 weeks | 853 | 0.63 | +6% | +24% | 0/120 | 0.00 |
| 24 | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 98 | 0.63 | +7% | +18% | 0/120 | 0.03 |
| 25 | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 10% · ATR trail 3x · 2x QQQ (QLD) · weekly check + 21d min hold | 1456 | 0.62 | +6% | +18% | 0/120 | 0.02 |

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
| entry | Sector momentum 63d top 3 | 38 | +100% | +76% | +0% | +76% | 0.45 | 1 | 1 |
| entry | Global equities momentum 126d top 2 | 18 | +100% | +72% | +0% | +72% | 0.45 | 0 | 0 |
| entry | Sector momentum 126d top 2 | 37 | +100% | +68% | +0% | +68% | 0.49 | 0 | 0 |
| entry | Global equities momentum 126d top 3 | 18 | +100% | +61% | +0% | +61% | 0.46 | 0 | 0 |
| entry | Kaufman AMA 10/2/30 trend | 153 | +99% | +54% | +0% | +54% | 0.44 | 34 | 23 |
| entry | Global equities momentum 126d top 1 | 18 | +100% | +50% | +0% | +50% | 0.42 | 0 | 0 |
| entry | TSMOM 126d | 311 | +98% | +48% | +0% | +48% | 0.40 | 8 | 0 |
| entry | MACD 12/26/9 trend | 192 | +100% | +45% | +0% | +45% | 0.39 | 16 | 2 |
| entry | Aroon(25) up over down | 153 | +100% | +44% | +0% | +44% | 0.39 | 9 | 10 |
| entry | TSMOM 63d | 309 | +100% | +43% | +0% | +43% | 0.39 | 7 | 3 |
| entry | Global equities momentum 63d top 3 | 18 | +100% | +39% | +0% | +39% | 0.39 | 0 | 0 |
| entry | TSMOM 63d accelerating | 198 | +100% | +35% | +0% | +35% | 0.36 | 4 | 0 |
| entry | Dual momentum 126d vs IEF | 171 | +100% | +32% | +0% | +32% | 0.37 | 0 | 0 |
| entry | Bollinger 20/2 breakout | 154 | +100% | +29% | +0% | +29% | 0.32 | 6 | 2 |
| entry | Heikin-Ashi 3-bar trend | 154 | +99% | +28% | +0% | +28% | 0.28 | 4 | 2 |
| entry | Global equities momentum 63d top 1 | 18 | +100% | +28% | +0% | +28% | 0.39 | 0 | 0 |
| entry | Global equities momentum 63d top 2 | 18 | +100% | +28% | +0% | +28% | 0.39 | 0 | 0 |
| entry | SMA 50/200 cross | 307 | +99% | +28% | +0% | +28% | 0.34 | 0 | 0 |
| entry | SMA 20/100 cross | 310 | +100% | +27% | +0% | +27% | 0.34 | 0 | 0 |
| entry | Sector breadth 6 of 9 above 200d | 195 | +100% | +26% | +0% | +26% | 0.33 | 1 | 0 |
| entry | TSMOM 21/126 agreement | 193 | +98% | +26% | +0% | +26% | 0.33 | 0 | 0 |
| entry | 3/10 oscillator momentum | 155 | +99% | +25% | +0% | +25% | 0.23 | 9 | 6 |
| entry | Ichimoku 9/26/52 above cloud | 149 | +100% | +15% | +0% | +15% | 0.29 | 1 | 1 |
| entry | Sector momentum 12-1 top 3 | 20 | +100% | +15% | +0% | +15% | 0.26 | 0 | 0 |
| entry | Donchian 55/20 breakout | 309 | +100% | +15% | +0% | +15% | 0.28 | 0 | 0 |
| entry | TSMOM 12-1 month | 195 | +100% | +14% | +0% | +14% | 0.25 | 0 | 0 |
| entry | Keltner 20/2 ATR breakout | 198 | +100% | +13% | +0% | +13% | 0.27 | 0 | 0 |
| entry | Volatility-contraction breakout | 193 | +100% | +6% | +0% | +6% | 0.22 | 0 | 0 |
| entry | TSMOM 252d | 306 | +100% | +6% | +0% | +6% | 0.21 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 1 | 18 | +89% | +6% | +0% | +6% | 0.29 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 2 | 18 | +100% | +6% | +0% | +6% | 0.29 | 0 | 0 |
| entry | ADX(14) above 25 with +DI over -DI | 155 | +100% | +4% | +0% | +4% | 0.19 | 0 | 0 |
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
| filter | VIX below VIX3M | 1006 | +100% | +44% | +0% | +44% | 0.39 | 48 | 28 |
| filter | HYG/IEF above 50d SMA | 1019 | +100% | +27% | +0% | +27% | 0.32 | 22 | 12 |
| filter | SPY 20d vol below 1y median | 677 | +100% | +22% | +0% | +22% | 0.28 | 14 | 7 |
| filter | no filter | 1803 | +98% | +17% | +0% | +17% | 0.21 | 14 | 3 |
| filter | SPY above 200d SMA | 957 | +100% | +14% | +0% | +14% | 0.27 | 2 | 0 |
| filter | SPY within 10% of 1y high | 735 | +100% | +1% | +0% | +1% | 0.07 | 0 | 0 |
| sizing | ATR risk 2% | 1285 | +100% | +27% | +0% | +27% | 0.32 | 25 | 16 |
| sizing | vol target 20% | 1451 | +100% | +27% | +0% | +27% | 0.30 | 35 | 15 |
| sizing | vol target 10% | 1429 | +100% | +24% | +0% | +24% | 0.29 | 31 | 16 |
| sizing | equal weight | 1699 | +97% | +12% | +0% | +12% | 0.15 | 9 | 3 |
| sizing | inverse vol 63d | 333 | +100% | +6% | +0% | +6% | 0.14 | 0 | 0 |
| exit | profit-take 15% then trail | 668 | +100% | +39% | +0% | +39% | 0.37 | 35 | 22 |
| exit | time stop | 907 | +100% | +28% | +0% | +28% | 0.29 | 18 | 8 |
| exit | signal flip | 930 | +99% | +24% | +0% | +24% | 0.30 | 14 | 9 |
| exit | ATR trail 3x | 1050 | +100% | +24% | +0% | +24% | 0.28 | 16 | 6 |
| exit | drawdown floor 25% | 1049 | +100% | +16% | +0% | +16% | 0.25 | 11 | 2 |
| exit | chandelier 3x ATR(22) | 639 | +99% | +15% | +0% | +15% | 0.21 | 6 | 3 |
| exit | safe asset cash | 330 | +98% | +10% | +0% | +10% | 0.18 | 0 | 0 |
| exit | safe asset IEF | 312 | +96% | +6% | +0% | +6% | 0.13 | 0 | 0 |
| exit | safe asset TLT | 312 | +96% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| vehicle | sector ETFs | 95 | +100% | +60% | +0% | +60% | 0.44 | 1 | 1 |
| vehicle | QQQ shares | 613 | +100% | +43% | +0% | +43% | 0.39 | 28 | 17 |
| vehicle | 2x QQQ (QLD) | 458 | +100% | +39% | +0% | +39% | 0.37 | 17 | 8 |
| vehicle | 3x QQQ (TQQQ) | 374 | +100% | +37% | +0% | +37% | 0.35 | 12 | 8 |
| vehicle | 2x SPY (SSO) | 453 | +100% | +26% | +0% | +26% | 0.30 | 8 | 6 |
| vehicle | SPY shares | 613 | +100% | +25% | +0% | +25% | 0.33 | 8 | 3 |
| vehicle | 2x QQQ (QLD) + covered call | 281 | +100% | +25% | +0% | +25% | 0.31 | 7 | 1 |
| vehicle | 3x SPY (UPRO) | 370 | +100% | +22% | +0% | +22% | 0.31 | 8 | 3 |
| vehicle | SPY + covered call | 495 | +100% | +19% | +0% | +19% | 0.30 | 3 | 0 |
| vehicle | QQQ + covered call | 375 | +100% | +19% | +0% | +19% | 0.28 | 8 | 3 |
| vehicle | 4-asset rotation (SPY/EFA/TLT/GLD) | 318 | +100% | +7% | +0% | +7% | 0.19 | 0 | 0 |
| vehicle | 6-asset rotation (SPY/EFA/IWM/TLT/GLD/DBC) | 318 | +95% | +6% | +0% | +6% | 0.09 | 0 | 0 |
| vehicle | QQQ + call spread overlay | 374 | +100% | +5% | +0% | +5% | 0.17 | 0 | 0 |
| vehicle | 8-asset rotation (SPY/IWM/EFA/EEM/VNQ/TLT/GLD/DBC) | 318 | +95% | +4% | +0% | +4% | 0.13 | 0 | 0 |
| vehicle | QQQ deep ITM call | 430 | +98% | +2% | +0% | +2% | 0.04 | 0 | 0 |
| vehicle | SPY deep ITM call | 312 | +97% | +0% | +0% | +0% | -0.09 | 0 | 0 |
| cadence | weekly check + 21d min hold | 776 | +100% | +36% | +0% | +36% | 0.34 | 43 | 24 |
| cadence | check every 2 weeks | 1100 | +98% | +22% | +0% | +22% | 0.26 | 38 | 12 |
| cadence | daily check | 2901 | +100% | +20% | +0% | +20% | 0.26 | 7 | 6 |
| cadence | weekly check | 1102 | +99% | +17% | +0% | +17% | 0.21 | 12 | 8 |
| cadence | monthly check | 318 | +100% | +7% | +0% | +7% | 0.14 | 0 | 0 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + … | 0.75 | +12% | +46% | 0.16 |
| gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekl… | 0.72 | +11% | +34% | 0.11 |
| gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min… | 0.71 | +12% | +39% | 0.15 |
| gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 0.71 | +8% | +22% | 0.16 |
| gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 0.70 | +9% | +28% | 0.07 |
| gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min… | 0.69 | +7% | +20% | 0.08 |
| gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly … | 0.68 | +7% | +21% | 0.03 |
| gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check + 21… | 0.68 | +8% | +24% | 0.07 |
| gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check +… | 0.68 | +11% | +44% | 0.03 |
| gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.67 | +7% | +24% | 0.05 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
