# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **6197 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_6197`, labels `entry | filter | sizing | exit | vehicle`, plus ` | cadence` for the low-turnover rules from `gen_2683`). Blocks: 21 entries (time-series momentum in six forms, SMA 20/100 and 50/200 crosses, MACD, Donchian, 52-week, Keltner and volatility-contraction breakouts, sector breadth, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d, 126d and 12-1), 6 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA, SPY vol below its 1-year median, SPY within 10% of its 1-year high), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 6 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor, chandelier, profit-take then trail), 13 vehicles (SPY, QQQ, their 2x and 3x funds, covered calls on SPY, QQQ and QLD, deep ITM SPY and QQQ calls, QQQ with a call spread overlay, sector ETFs) and 4 cadences (daily for `gen_0001` to `gen_2682`; weekly, every 2 weeks, or weekly with a 21-day minimum hold for their low-turnover twins, three in five of the non-dip rules). No puts. Latin squares of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded. From `gen_5244` (round 20): multi-asset rotation, 53 entries (global equities momentum, relative strength with an absolute-momentum filter, GTAA above the 10-month SMA and the VWO/AGG canary, each over 63, 126 or 252 days or the 1-3-6-12 month blend and holding the top 1, 2 or 3; asset-class trend over the same lookbacks; every fund always), no filter, equal or inverse-vol weights, a safe asset (cash, IEF or TLT) in the exit slot, a 4, 6 or 8-fund universe in the vehicle slot and a weekly, two-weekly or monthly check; long only, unlevered, at most 100% gross.
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 6197 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.96e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0524 (0.83 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **6031 of 6197 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 6197); 1144 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 1144 do both with no blow-up.
- **Finalists** (189 rules on the full seeds): 189 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.51. Median out-of-sample Sharpe of the in-sample top 100: 0.27, of all rules: 0.23.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.43 | +6% | +70% | 0 |
| hold SPY (screen seeds) | 36 | -0.07 | 0.41 | +5% | +68% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.43 | +6% | +70% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +4% | +68% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 6197 rules on the screening seeds. DSR on the full seeds (N = 6197).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 10 | 0.76 | +13% | +42% | 0/120 | 0.03 |
| 2 | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check | 236 | 0.75 | +12% | +36% | 0/120 | 0.04 |
| 3 | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min hold | 432 | 0.72 | +12% | +43% | 0/120 | 0.04 |
| 4 | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 27 | 0.71 | +9% | +27% | 0/120 | 0.01 |
| 5 | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 179 | 0.71 | +8% | +22% | 0/120 | 0.03 |
| 6 | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 172 | 0.71 | +7% | +20% | 0/120 | 0.01 |
| 7 | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min hold | 80 | 0.70 | +7% | +20% | 0/120 | 0.01 |
| 8 | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check + 21d min hold | 323 | 0.69 | +7% | +24% | 0/120 | 0.01 |
| 9 | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 36 | 0.67 | +11% | +44% | 0/120 | 0.00 |
| 10 | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · 2x SPY (SSO) · weekly check + 21d min hold | 465 | 0.66 | +13% | +45% | 0/120 | 0.00 |
| 11 | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop · 3x SPY (UPRO) · weekly check + 21d min hold | 256 | 0.66 | +8% | +27% | 0/120 | 0.00 |
| 12 | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x SPY (SSO) · weekly check + 21d min hold | 136 | 0.66 | +7% | +24% | 0/120 | 0.00 |
| 13 | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · weekly check + 21d min hold | 112 | 0.66 | +10% | +43% | 0/120 | 0.00 |
| 14 | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · check every 2 weeks | 847 | 0.66 | +6% | +24% | 0/120 | 0.00 |
| 15 | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 31 | 0.65 | +9% | +40% | 0/120 | 0.00 |
| 16 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 413 | 0.65 | +6% | +20% | 0/120 | 0.00 |
| 17 | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR trail 3x · 3x QQQ (TQQQ) · weekly check | 262 | 0.64 | +6% | +23% | 0/120 | 0.01 |
| 18 | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 34 | 0.64 | +6% | +24% | 0/120 | 0.00 |
| 19 | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) + covered call · weekly check + 21d min hold | 39 | 0.64 | +6% | +23% | 0/120 | 0.00 |
| 20 | gen_4947 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% · signal flip · SPY shares · weekly check + 21d min hold | 153 | 0.64 | +7% | +27% | 0/120 | 0.00 |
| 21 | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x SPY (SSO) · weekly check + 21d min hold | 240 | 0.63 | +12% | +41% | 0/120 | 0.00 |
| 22 | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 72 | 0.63 | +7% | +24% | 0/120 | 0.00 |
| 23 | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check | 59 | 0.63 | +10% | +37% | 0/120 | 0.00 |
| 24 | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 10% · ATR trail 3x · 2x QQQ (QLD) · weekly check + 21d min hold | 773 | 0.62 | +6% | +18% | 0/120 | 0.00 |
| 25 | gen_4847 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop · 3x QQQ (TQQQ) · weekly check + 21d min hold | 92 | 0.62 | +8% | +24% | 0/120 | 0.00 |

## The in-sample top 10 out of sample (SYNTHETIC scenarios, full seeds)

| IS rank | id | rule | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|
| 1 | gen_0986 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.30 | 0.18 | +3% | +22% | 0/120 |
| 2 | gen_3204 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · 2x QQQ (QLD) · weekly check | 0.27 | 0.31 | +5% | +24% | 0/120 |
| 3 | gen_3330 | TSMOM 12-1 month · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check | 0.29 | 0.42 | +4% | +24% | 0/120 |
| 4 | gen_3189 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares · check every 2 weeks | 0.26 | 0.23 | +3% | +21% | 0/120 |
| 5 | gen_1009 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · time stop · 2x QQQ (QLD) | 0.28 | 0.16 | +3% | +22% | 0/120 |
| 6 | gen_2665 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) | 0.33 | 0.35 | +6% | +45% | 0/120 |
| 7 | gen_1029 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · 3x QQQ (TQQQ) | 0.30 | 0.16 | +3% | +22% | 0/120 |
| 8 | gen_4003 | TSMOM 252d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 0.29 | 0.47 | +6% | +39% | 0/120 |
| 9 | gen_3179 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · ATR trail 3x · SPY shares · weekly check | 0.21 | 0.19 | +4% | +22% | 0/120 |
| 10 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.26 | 0.76 | +13% | +42% | 0/120 |

## Which blocks win (SYNTHETIC scenarios): per-block survival

Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.

| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| entry | Kaufman AMA 10/2/30 trend | 153 | +99% | +51% | +0% | +51% | 0.43 | 37 | 26 |
| entry | TSMOM 126d | 311 | +98% | +49% | +0% | +49% | 0.41 | 8 | 1 |
| entry | TSMOM 63d | 309 | +100% | +40% | +0% | +40% | 0.37 | 3 | 0 |
| entry | Aroon(25) up over down | 153 | +100% | +40% | +0% | +40% | 0.37 | 5 | 6 |
| entry | Global equities momentum 126d top 3 | 18 | +100% | +39% | +0% | +39% | 0.38 | 0 | 0 |
| entry | MACD 12/26/9 trend | 192 | +100% | +35% | +0% | +35% | 0.35 | 15 | 1 |
| entry | Global equities momentum 126d top 2 | 18 | +100% | +33% | +0% | +33% | 0.39 | 0 | 0 |
| entry | Bollinger 20/2 breakout | 154 | +100% | +33% | +0% | +33% | 0.33 | 7 | 3 |
| entry | TSMOM 63d accelerating | 198 | +100% | +33% | +0% | +33% | 0.35 | 2 | 0 |
| entry | SMA 50/200 cross | 307 | +99% | +31% | +0% | +31% | 0.36 | 4 | 0 |
| entry | SMA 20/100 cross | 310 | +100% | +25% | +0% | +25% | 0.32 | 1 | 0 |
| entry | 3/10 oscillator momentum | 155 | +99% | +25% | +0% | +25% | 0.23 | 14 | 9 |
| entry | Dual momentum 126d vs IEF | 171 | +100% | +24% | +0% | +24% | 0.36 | 0 | 0 |
| entry | TSMOM 21/126 agreement | 193 | +98% | +24% | +0% | +24% | 0.33 | 0 | 0 |
| entry | Sector breadth 6 of 9 above 200d | 195 | +99% | +24% | +0% | +24% | 0.31 | 1 | 0 |
| entry | Heikin-Ashi 3-bar trend | 154 | +99% | +23% | +0% | +23% | 0.25 | 2 | 3 |
| entry | Global equities momentum 63d top 3 | 18 | +100% | +17% | +0% | +17% | 0.32 | 0 | 0 |
| entry | Donchian 55/20 breakout | 309 | +100% | +14% | +0% | +14% | 0.28 | 0 | 0 |
| entry | Sector momentum 126d top 2 | 37 | +100% | +14% | +0% | +14% | 0.30 | 0 | 0 |
| entry | Ichimoku 9/26/52 above cloud | 149 | +100% | +13% | +0% | +13% | 0.27 | 1 | 1 |
| entry | Global equities momentum 63d top 2 | 18 | +100% | +11% | +0% | +11% | 0.29 | 0 | 0 |
| entry | TSMOM 12-1 month | 195 | +99% | +11% | +0% | +11% | 0.24 | 0 | 0 |
| entry | Keltner 20/2 ATR breakout | 198 | +100% | +10% | +0% | +10% | 0.24 | 0 | 0 |
| entry | Sector momentum 63d top 3 | 38 | +100% | +8% | +0% | +8% | 0.28 | 0 | 0 |
| entry | TSMOM 252d | 306 | +100% | +7% | +0% | +7% | 0.23 | 0 | 0 |
| entry | Volatility-contraction breakout | 193 | +100% | +6% | +0% | +6% | 0.19 | 0 | 0 |
| entry | ADX(14) above 25 with +DI over -DI | 155 | +100% | +4% | +0% | +4% | 0.20 | 0 | 0 |
| entry | 52-week high breakout | 307 | +100% | +0% | +0% | +0% | -0.09 | 0 | 0 |
| entry | RSI(2) dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.17 | 0 | 0 |
| entry | IBS dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.22 | 0 | 0 |
| entry | Dual momentum 252d vs IEF | 173 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Sector momentum 12-1 top 3 | 20 | +100% | +0% | +0% | +0% | 0.18 | 0 | 0 |
| entry | Global equities momentum 63d top 1 | 18 | +94% | +0% | +0% | +0% | 0.22 | 0 | 0 |
| entry | Global equities momentum 126d top 1 | 18 | +100% | +0% | +0% | +0% | 0.29 | 0 | 0 |
| entry | Global equities momentum 252d top 1 | 18 | +89% | +0% | +0% | +0% | 0.01 | 0 | 0 |
| entry | Global equities momentum 252d top 2 | 18 | +100% | +0% | +0% | +0% | 0.07 | 0 | 0 |
| entry | Global equities momentum 252d top 3 | 18 | +100% | +0% | +0% | +0% | 0.09 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 1 | 18 | +83% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 2 | 18 | +94% | +0% | +0% | +0% | 0.18 | 0 | 0 |
| entry | Global equities momentum 1-3-6-12 blend top 3 | 18 | +100% | +0% | +0% | +0% | 0.21 | 0 | 0 |
| entry | Relative strength 63d top 1 + absolute momentum | 18 | +44% | +0% | +0% | +0% | -0.03 | 0 | 0 |
| entry | Relative strength 63d top 2 + absolute momentum | 18 | +83% | +0% | +0% | +0% | 0.04 | 0 | 0 |
| entry | Relative strength 63d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.09 | 0 | 0 |
| entry | Relative strength 126d top 1 + absolute momentum | 18 | +33% | +0% | +0% | +0% | -0.09 | 0 | 0 |
| entry | Relative strength 126d top 2 + absolute momentum | 18 | +89% | +0% | +0% | +0% | 0.00 | 0 | 0 |
| entry | Relative strength 126d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | 0.06 | 0 | 0 |
| entry | Relative strength 252d top 1 + absolute momentum | 18 | +33% | +0% | +0% | +0% | -0.32 | 0 | 0 |
| entry | Relative strength 252d top 2 + absolute momentum | 18 | +100% | +0% | +0% | +0% | -0.25 | 0 | 0 |
| entry | Relative strength 252d top 3 + absolute momentum | 18 | +100% | +0% | +0% | +0% | -0.21 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 1 + absolute momentum | 18 | +11% | +0% | +0% | +0% | -0.24 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 2 + absolute momentum | 18 | +33% | +0% | +0% | +0% | -0.17 | 0 | 0 |
| entry | Relative strength 1-3-6-12 blend top 3 + absolute momentum | 18 | +67% | +0% | +0% | +0% | -0.06 | 0 | 0 |
| entry | GTAA 63d top 1 above 10-month SMA | 18 | +44% | +0% | +0% | +0% | -0.12 | 0 | 0 |
| entry | GTAA 63d top 2 above 10-month SMA | 18 | +67% | +0% | +0% | +0% | -0.07 | 0 | 0 |
| entry | GTAA 63d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | -0.03 | 0 | 0 |
| entry | GTAA 126d top 1 above 10-month SMA | 18 | +28% | +0% | +0% | +0% | -0.12 | 0 | 0 |
| entry | GTAA 126d top 2 above 10-month SMA | 18 | +94% | +0% | +0% | +0% | -0.07 | 0 | 0 |
| entry | GTAA 126d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | -0.02 | 0 | 0 |
| entry | GTAA 252d top 1 above 10-month SMA | 18 | +44% | +0% | +0% | +0% | -0.35 | 0 | 0 |
| entry | GTAA 252d top 2 above 10-month SMA | 18 | +89% | +0% | +0% | +0% | -0.24 | 0 | 0 |
| entry | GTAA 252d top 3 above 10-month SMA | 18 | +100% | +0% | +0% | +0% | -0.15 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 1 above 10-month SMA | 18 | +33% | +0% | +0% | +0% | -0.25 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 2 above 10-month SMA | 18 | +50% | +0% | +0% | +0% | -0.15 | 0 | 0 |
| entry | GTAA 1-3-6-12 blend top 3 above 10-month SMA | 18 | +94% | +0% | +0% | +0% | -0.06 | 0 | 0 |
| entry | VWO/AGG canary 63d top 1 | 18 | +100% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | VWO/AGG canary 63d top 2 | 18 | +100% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | VWO/AGG canary 63d top 3 | 18 | +100% | +0% | +0% | +0% | 0.11 | 0 | 0 |
| entry | VWO/AGG canary 126d top 1 | 18 | +100% | +0% | +0% | +0% | 0.05 | 0 | 0 |
| entry | VWO/AGG canary 126d top 2 | 18 | +100% | +0% | +0% | +0% | 0.11 | 0 | 0 |
| entry | VWO/AGG canary 126d top 3 | 18 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| entry | VWO/AGG canary 252d top 1 | 18 | +100% | +0% | +0% | +0% | -0.21 | 0 | 0 |
| entry | VWO/AGG canary 252d top 2 | 18 | +100% | +0% | +0% | +0% | -0.11 | 0 | 0 |
| entry | VWO/AGG canary 252d top 3 | 18 | +100% | +0% | +0% | +0% | -0.07 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 1 | 18 | +78% | +0% | +0% | +0% | -0.03 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 2 | 18 | +100% | +0% | +0% | +0% | 0.01 | 0 | 0 |
| entry | VWO/AGG canary 1-3-6-12 blend top 3 | 18 | +100% | +0% | +0% | +0% | 0.07 | 0 | 0 |
| entry | Asset-class trend 63d all assets | 18 | +100% | +0% | +0% | +0% | 0.10 | 0 | 0 |
| entry | Asset-class trend 126d all assets | 18 | +100% | +0% | +0% | +0% | 0.06 | 0 | 0 |
| entry | Asset-class trend 252d all assets | 18 | +100% | +0% | +0% | +0% | -0.20 | 0 | 0 |
| entry | Asset-class trend 1-3-6-12 blend all assets | 18 | +100% | +0% | +0% | +0% | -0.08 | 0 | 0 |
| entry | All assets held (no timing) | 18 | +100% | +0% | +0% | +0% | 0.14 | 0 | 0 |
| filter | VIX below VIX3M | 1006 | +100% | +40% | +0% | +40% | 0.37 | 46 | 25 |
| filter | HYG/IEF above 50d SMA | 1019 | +100% | +25% | +0% | +25% | 0.31 | 23 | 15 |
| filter | SPY 20d vol below 1y median | 677 | +100% | +20% | +0% | +20% | 0.27 | 15 | 8 |
| filter | no filter | 1803 | +91% | +13% | +0% | +13% | 0.13 | 13 | 2 |
| filter | SPY above 200d SMA | 957 | +100% | +13% | +0% | +13% | 0.26 | 3 | 0 |
| filter | SPY within 10% of 1y high | 735 | +100% | +0% | +0% | +0% | 0.07 | 0 | 0 |
| sizing | vol target 20% | 1451 | +100% | +25% | +0% | +25% | 0.29 | 36 | 14 |
| sizing | ATR risk 2% | 1285 | +100% | +24% | +0% | +24% | 0.31 | 28 | 17 |
| sizing | vol target 10% | 1429 | +100% | +22% | +0% | +22% | 0.28 | 27 | 16 |
| sizing | equal weight | 1699 | +91% | +9% | +0% | +9% | 0.09 | 9 | 3 |
| sizing | inverse vol 63d | 333 | +94% | +3% | +0% | +3% | 0.03 | 0 | 0 |
| exit | profit-take 15% then trail | 668 | +100% | +36% | +0% | +36% | 0.35 | 33 | 20 |
| exit | time stop | 907 | +100% | +26% | +0% | +26% | 0.28 | 21 | 9 |
| exit | signal flip | 930 | +99% | +22% | +0% | +22% | 0.29 | 13 | 7 |
| exit | ATR trail 3x | 1050 | +100% | +21% | +0% | +21% | 0.27 | 16 | 6 |
| exit | drawdown floor 25% | 1049 | +100% | +14% | +0% | +14% | 0.24 | 10 | 4 |
| exit | chandelier 3x ATR(22) | 639 | +99% | +12% | +0% | +12% | 0.19 | 7 | 4 |
| exit | safe asset cash | 330 | +86% | +4% | +0% | +4% | 0.05 | 0 | 0 |
| exit | safe asset IEF | 312 | +85% | +2% | +0% | +2% | -0.02 | 0 | 0 |
| exit | safe asset TLT | 312 | +82% | +0% | +0% | +0% | -0.03 | 0 | 0 |
| vehicle | QQQ shares | 613 | +100% | +40% | +0% | +40% | 0.38 | 27 | 16 |
| vehicle | 2x QQQ (QLD) | 458 | +100% | +38% | +0% | +38% | 0.37 | 14 | 7 |
| vehicle | 3x QQQ (TQQQ) | 374 | +100% | +35% | +0% | +35% | 0.35 | 10 | 8 |
| vehicle | 2x QQQ (QLD) + covered call | 281 | +100% | +24% | +0% | +24% | 0.31 | 7 | 2 |
| vehicle | SPY shares | 613 | +100% | +23% | +0% | +23% | 0.32 | 10 | 5 |
| vehicle | 3x SPY (UPRO) | 370 | +100% | +23% | +0% | +23% | 0.30 | 9 | 4 |
| vehicle | 2x SPY (SSO) | 453 | +100% | +23% | +0% | +23% | 0.30 | 9 | 5 |
| vehicle | SPY + covered call | 495 | +100% | +17% | +0% | +17% | 0.29 | 8 | 2 |
| vehicle | QQQ + covered call | 375 | +100% | +17% | +0% | +17% | 0.28 | 6 | 1 |
| vehicle | sector ETFs | 95 | +100% | +8% | +0% | +8% | 0.28 | 0 | 0 |
| vehicle | QQQ + call spread overlay | 374 | +100% | +3% | +0% | +3% | 0.15 | 0 | 0 |
| vehicle | 4-asset rotation (SPY/EFA/TLT/GLD) | 318 | +98% | +3% | +0% | +3% | 0.05 | 0 | 0 |
| vehicle | 6-asset rotation (SPY/EFA/IWM/TLT/GLD/DBC) | 318 | +83% | +3% | +0% | +3% | -0.01 | 0 | 0 |
| vehicle | QQQ deep ITM call | 430 | +98% | +1% | +0% | +1% | 0.04 | 0 | 0 |
| vehicle | 8-asset rotation (SPY/IWM/EFA/EEM/VNQ/TLT/GLD/DBC) | 318 | +73% | +0% | +0% | +0% | -0.04 | 0 | 0 |
| vehicle | SPY deep ITM call | 312 | +97% | +0% | +0% | +0% | -0.10 | 0 | 0 |
| cadence | weekly check + 21d min hold | 776 | +100% | +33% | +0% | +33% | 0.33 | 46 | 28 |
| cadence | check every 2 weeks | 1100 | +95% | +18% | +0% | +18% | 0.21 | 37 | 13 |
| cadence | daily check | 2901 | +100% | +18% | +0% | +18% | 0.25 | 10 | 4 |
| cadence | weekly check | 1102 | +95% | +15% | +0% | +15% | 0.18 | 7 | 5 |
| cadence | monthly check | 318 | +90% | +3% | +0% | +3% | 0.01 | 0 | 0 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + … | 0.76 | +13% | +42% | 0.03 |
| gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekl… | 0.75 | +12% | +36% | 0.04 |
| gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQQ shares · weekly check + 21d min… | 0.72 | +12% | +43% | 0.04 |
| gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · weekly check + 21d min hold | 0.71 | +9% | +27% | 0.01 |
| gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 0.71 | +8% | +22% | 0.03 |
| gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly … | 0.71 | +7% | +20% | 0.01 |
| gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · weekly check + 21d min… | 0.70 | +7% | +20% | 0.01 |
| gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check + 21… | 0.69 | +7% | +24% | 0.01 |
| gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check +… | 0.67 | +11% | +44% | 0.00 |
| gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · 2x SPY (SSO) · weekly check + 21d mi… | 0.66 | +13% | +45% | 0.00 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
