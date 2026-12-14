# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **4170 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_4170`, labels `entry | filter | sizing | exit | vehicle`, plus ` | cadence` for the low-turnover rules from `gen_2683`). Blocks: 21 entries (time-series momentum in six forms, SMA 20/100 and 50/200 crosses, MACD, Donchian, 52-week, Keltner and volatility-contraction breakouts, sector breadth, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d, 126d and 12-1), 6 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA, SPY vol below its 1-year median, SPY within 10% of its 1-year high), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 6 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor, chandelier, profit-take then trail), 13 vehicles (SPY, QQQ, their 2x and 3x funds, covered calls on SPY, QQQ and QLD, deep ITM SPY and QQQ calls, QQQ with a call spread overlay, sector ETFs) and 4 cadences (daily for `gen_0001` to `gen_2682`; weekly, every 2 weeks, or weekly with a 21-day minimum hold for their low-turnover twins, three in five of the non-dip rules). No puts. Latin squares of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded.
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 4170 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.46e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0440 (0.70 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **4155 of 4170 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 4170); 837 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 837 do both with no blow-up.
- **Finalists** (198 rules on the full seeds): 198 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.46. Median out-of-sample Sharpe of the in-sample top 100: 0.22, of all rules: 0.27.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.43 | +6% | +70% | 0 |
| hold SPY (screen seeds) | 36 | -0.07 | 0.41 | +5% | +68% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.43 | +6% | +70% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +4% | +68% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 4170 rules on the screening seeds. DSR on the full seeds (N = 4170).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 291 | 0.65 | +6% | +20% | 0/120 | 0.07 |
| 2 | gen_2700 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check + 21d min hold | 251 | 0.60 | +8% | +23% | 0/120 | 0.06 |
| 3 | gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 258 | 0.59 | +10% | +31% | 0/120 | 0.05 |
| 4 | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 919 | 0.59 | +8% | +28% | 0/120 | 0.01 |
| 5 | gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 384 | 0.59 | +8% | +17% | 0/120 | 0.08 |
| 6 | gen_2714 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · check every 2 weeks | 431 | 0.58 | +6% | +21% | 0/120 | 0.02 |
| 7 | gen_2725 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check | 667 | 0.57 | +8% | +23% | 0/120 | 0.10 |
| 8 | gen_3485 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · weekly check + 21d min hold | 164 | 0.57 | +9% | +38% | 0/120 | 0.00 |
| 9 | gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x SPY (UPRO) | 786 | 0.57 | +6% | +19% | 0/120 | 0.02 |
| 10 | gen_3487 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · check every 2 weeks | 231 | 0.57 | +7% | +35% | 0/120 | 0.01 |
| 11 | gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 380 | 0.57 | +6% | +18% | 0/120 | 0.01 |
| 12 | gen_2698 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares · weekly check | 223 | 0.57 | +6% | +17% | 0/120 | 0.01 |
| 13 | gen_3404 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check + 21d min hold | 249 | 0.57 | +5% | +20% | 0/120 | 0.00 |
| 14 | gen_0055 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 534 | 0.57 | +11% | +39% | 0/120 | 0.01 |
| 15 | gen_3488 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · drawdown floor 25% · 3x QQQ (TQQQ) · weekly check + 21d min hold | 424 | 0.57 | +6% | +16% | 0/120 | 0.04 |
| 16 | gen_0053 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 287 | 0.57 | +7% | +18% | 0/120 | 0.01 |
| 17 | gen_3460 | MACD 12/26/9 trend · VIX below VIX3M · equal weight · time stop · SPY shares · weekly check + 21d min hold | 166 | 0.56 | +8% | +47% | 0/120 | 0.00 |
| 18 | gen_0026 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 330 | 0.56 | +6% | +18% | 0/120 | 0.01 |
| 19 | gen_3506 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ + covered call · weekly check + 21d min hold | 869 | 0.56 | +5% | +19% | 0/120 | 0.00 |
| 20 | gen_0027 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares | 484 | 0.56 | +9% | +32% | 0/120 | 0.03 |
| 21 | gen_2251 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) | 401 | 0.55 | +6% | +18% | 0/120 | 0.01 |
| 22 | gen_3393 | TSMOM 63d accelerating · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check + 21d min hold | 219 | 0.55 | +6% | +26% | 0/120 | 0.00 |
| 23 | gen_0029 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 645 | 0.55 | +9% | +41% | 0/120 | 0.00 |
| 24 | gen_3513 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · drawdown floor 25% · 2x QQQ (QLD) + covered call · weekly check + 21d min hold | 1324 | 0.54 | +7% | +39% | 0/120 | 0.00 |
| 25 | gen_3949 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail · 2x QQQ (QLD) · weekly check | 860 | 0.54 | +9% | +35% | 0/120 | 0.00 |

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
| 10 | gen_2834 | TSMOM 252d · VIX below VIX3M · vol target 20% · time stop · 2x SPY (SSO) · weekly check | 0.29 | 0.24 | +3% | +42% | 0/120 |

## Which blocks win (SYNTHETIC scenarios): per-block survival

Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.

| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| entry | TSMOM 126d | 311 | +98% | +49% | +0% | +49% | 0.41 | 28 | 6 |
| entry | TSMOM 63d | 309 | +100% | +40% | +0% | +40% | 0.37 | 24 | 21 |
| entry | MACD 12/26/9 trend | 192 | +100% | +35% | +0% | +35% | 0.35 | 17 | 12 |
| entry | TSMOM 63d accelerating | 198 | +100% | +33% | +0% | +33% | 0.35 | 5 | 4 |
| entry | SMA 50/200 cross | 307 | +99% | +31% | +0% | +31% | 0.36 | 12 | 1 |
| entry | SMA 20/100 cross | 310 | +100% | +25% | +0% | +25% | 0.32 | 2 | 1 |
| entry | Dual momentum 126d vs IEF | 171 | +100% | +24% | +0% | +24% | 0.36 | 0 | 2 |
| entry | TSMOM 21/126 agreement | 193 | +98% | +24% | +0% | +24% | 0.33 | 4 | 0 |
| entry | Sector breadth 6 of 9 above 200d | 195 | +99% | +24% | +0% | +24% | 0.31 | 6 | 3 |
| entry | Donchian 55/20 breakout | 309 | +100% | +14% | +0% | +14% | 0.28 | 0 | 0 |
| entry | Sector momentum 126d top 2 | 37 | +100% | +14% | +0% | +14% | 0.30 | 0 | 0 |
| entry | TSMOM 12-1 month | 195 | +99% | +11% | +0% | +11% | 0.24 | 1 | 0 |
| entry | Keltner 20/2 ATR breakout | 198 | +100% | +10% | +0% | +10% | 0.24 | 0 | 0 |
| entry | Sector momentum 63d top 3 | 38 | +100% | +8% | +0% | +8% | 0.28 | 0 | 0 |
| entry | TSMOM 252d | 306 | +100% | +7% | +0% | +7% | 0.23 | 1 | 0 |
| entry | Volatility-contraction breakout | 193 | +100% | +6% | +0% | +6% | 0.19 | 0 | 0 |
| entry | 52-week high breakout | 307 | +100% | +0% | +0% | +0% | -0.09 | 0 | 0 |
| entry | RSI(2) dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.17 | 0 | 0 |
| entry | IBS dip in uptrend | 104 | +100% | +0% | +0% | +0% | 0.22 | 0 | 0 |
| entry | Dual momentum 252d vs IEF | 173 | +100% | +0% | +0% | +0% | 0.15 | 0 | 0 |
| entry | Sector momentum 12-1 top 3 | 20 | +100% | +0% | +0% | +0% | 0.18 | 0 | 0 |
| filter | VIX below VIX3M | 825 | +100% | +38% | +0% | +38% | 0.37 | 46 | 24 |
| filter | no filter | 692 | +99% | +24% | +0% | +24% | 0.31 | 13 | 7 |
| filter | HYG/IEF above 50d SMA | 832 | +100% | +22% | +0% | +22% | 0.30 | 20 | 10 |
| filter | SPY above 200d SMA | 775 | +100% | +14% | +0% | +14% | 0.27 | 11 | 4 |
| filter | SPY 20d vol below 1y median | 498 | +100% | +12% | +0% | +12% | 0.25 | 10 | 5 |
| filter | SPY within 10% of 1y high | 548 | +100% | +1% | +0% | +1% | 0.08 | 0 | 0 |
| sizing | vol target 20% | 1160 | +100% | +23% | +0% | +23% | 0.29 | 37 | 18 |
| sizing | ATR risk 2% | 1034 | +100% | +22% | +0% | +22% | 0.30 | 22 | 14 |
| sizing | vol target 10% | 1138 | +100% | +21% | +0% | +21% | 0.28 | 32 | 16 |
| sizing | equal weight | 838 | +98% | +12% | +0% | +12% | 0.17 | 9 | 2 |
| exit | profit-take 15% then trail | 497 | +100% | +34% | +0% | +34% | 0.35 | 31 | 16 |
| exit | time stop | 744 | +100% | +26% | +0% | +26% | 0.28 | 33 | 13 |
| exit | signal flip | 765 | +99% | +21% | +0% | +21% | 0.28 | 17 | 12 |
| exit | ATR trail 3x | 845 | +100% | +20% | +0% | +20% | 0.27 | 11 | 5 |
| exit | drawdown floor 25% | 843 | +100% | +12% | +0% | +12% | 0.24 | 7 | 4 |
| exit | chandelier 3x ATR(22) | 476 | +99% | +8% | +0% | +8% | 0.17 | 1 | 0 |
| vehicle | QQQ shares | 508 | +100% | +39% | +0% | +39% | 0.37 | 34 | 25 |
| vehicle | 2x QQQ (QLD) | 380 | +100% | +36% | +0% | +36% | 0.36 | 20 | 9 |
| vehicle | 3x QQQ (TQQQ) | 306 | +100% | +33% | +0% | +33% | 0.35 | 13 | 7 |
| vehicle | 3x SPY (UPRO) | 303 | +100% | +21% | +0% | +21% | 0.29 | 5 | 2 |
| vehicle | 2x SPY (SSO) | 375 | +100% | +21% | +0% | +21% | 0.30 | 7 | 1 |
| vehicle | SPY shares | 508 | +100% | +21% | +0% | +21% | 0.32 | 11 | 1 |
| vehicle | 2x QQQ (QLD) + covered call | 200 | +100% | +21% | +0% | +21% | 0.31 | 3 | 3 |
| vehicle | SPY + covered call | 390 | +100% | +15% | +0% | +15% | 0.29 | 2 | 0 |
| vehicle | QQQ + covered call | 270 | +100% | +14% | +0% | +14% | 0.27 | 5 | 2 |
| vehicle | sector ETFs | 95 | +100% | +8% | +0% | +8% | 0.28 | 0 | 0 |
| vehicle | QQQ + call spread overlay | 269 | +100% | +1% | +0% | +1% | 0.15 | 0 | 0 |
| vehicle | QQQ deep ITM call | 342 | +97% | +1% | +0% | +1% | 0.04 | 0 | 0 |
| vehicle | SPY deep ITM call | 224 | +98% | +0% | +0% | +0% | -0.11 | 0 | 0 |
| cadence | weekly check + 21d min hold | 491 | +100% | +31% | +0% | +31% | 0.32 | 32 | 15 |
| cadence | weekly check | 500 | +100% | +21% | +0% | +21% | 0.27 | 15 | 8 |
| cadence | check every 2 weeks | 497 | +100% | +21% | +0% | +21% | 0.28 | 18 | 10 |
| cadence | daily check | 2682 | +100% | +18% | +0% | +18% | 0.25 | 35 | 17 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly ch… | 0.65 | +6% | +20% | 0.07 |
| gen_2700 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check + 21d min hold | 0.60 | +8% | +23% | 0.06 |
| gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares | 0.59 | +10% | +31% | 0.05 |
| gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min … | 0.59 | +8% | +28% | 0.01 |
| gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.59 | +8% | +17% | 0.08 |
| gen_2714 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · check every 2 weeks | 0.58 | +6% | +21% | 0.02 |
| gen_2725 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekly check | 0.57 | +8% | +23% | 0.10 |
| gen_3485 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · weekly… | 0.57 | +9% | +38% | 0.00 |
| gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x SPY (UPRO) | 0.57 | +6% | +19% | 0.02 |
| gen_3487 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · check every … | 0.57 | +7% | +35% | 0.01 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
