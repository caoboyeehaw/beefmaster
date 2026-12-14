# Generated rules on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number in this file comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars.

Command: `bm-lab generate`

## Setup (SYNTHETIC scenarios)

- **1064 rules** from the grammar in `crates/bm-backtest/src/strategies/generated.rs` (ids `gen_0001` to `gen_1064`, labels `entry | filter | sizing | exit | vehicle`). Blocks: 13 entries (time-series momentum 63/126/252d, SMA 20/100 and 50/200 crosses, Donchian 55/20 and 52-week breakouts, RSI(2) and IBS dips in an uptrend, dual momentum 126/252d vs IEF, sector momentum 63d top 3 and 126d top 2), 4 filters (none, SPY above its 200d SMA, VIX below VIX3M, HYG/IEF above its 50d SMA), 4 sizings (equal, vol target 10% and 20%, ATR risk 2%), 4 exits on top of the signal (none, ATR trail 3x, time stop, 25% drawdown floor) and 9 vehicles (SPY, QQQ, SSO, QLD, UPRO, TQQQ, SPY with covered calls, a deep ITM QQQ call, sector ETFs). No puts. A 4 x 4 Latin square of filter x sizing x exit per (entry, vehicle) cell; 3x funds always carry a filter and vol or ATR sizing, 2x funds vol or ATR sizing; equivalent combinations are folded.
- **Paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), the six of `docs/lab/stress/stress.md` from seed 1 and the six perturbed shapes of `unseen.md` from seed 1001. Screening: every rule on 3 seeds per scenario (36 paths). Finalists (the in-sample top 100 and the out-of-sample top 100 of the screen): 10 seeds per scenario (120 paths, the screening seeds included).
- **In-sample / out-of-sample**: each path's trading window is cut in half; the first half ranks (in-sample), the second is reported (out-of-sample). In the crash scenarios most of the crash falls in the second half. The rules have no fitted parameters.
- **Sharpe** is annualised over the cash yield (^IRX), averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole trading window; a **blow-up** is a path with a drawdown of 75% or more.
- **Multiple testing**: deflated Sharpe ratio (Bailey and Lopez de Prado 2014) of each rule's out-of-sample daily excess returns pooled over the screening paths, with N = 1064 trials (every generated rule) and the variance of the per-day Sharpe across rules (1.15e-4): the best of N skill-less rules would show a per-day Sharpe of about 0.0350 (0.56 annualised) by luck. A rule passes at DSR >= 0.95.

## Summary (SYNTHETIC scenarios)

- **1058 of 1064 rules had no blow-up** on the screening paths; **0 pass the deflated Sharpe test** (N = 1064); 271 beat buy-and-hold SPY's out-of-sample Sharpe (0.41); 271 do both with no blow-up.
- **Finalists** (190 rules on the full seeds): 190 with no blow-up, 0 pass the DSR, **50 survivors** (no blow-up, out-of-sample Sharpe above 0 and above SPY's 0.41; `survivors.csv`, at most 50).
- **Does in-sample rank predict out-of-sample?** Spearman rank correlation of in-sample and out-of-sample Sharpe across rules: 0.32. Median out-of-sample Sharpe of the in-sample top 100: 0.23, of all rules: 0.31.

### Buy-and-hold references (SYNTHETIC scenarios)

| reference | paths | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold QQQ (screen seeds) | 36 | -0.08 | 0.43 | +6% | +70% | 0 |
| hold SPY (screen seeds) | 36 | -0.07 | 0.41 | +5% | +68% | 0 |
| hold QQQ (full seeds) | 120 | -0.04 | 0.43 | +6% | +70% | 0 |
| hold SPY (full seeds) | 120 | -0.04 | 0.41 | +4% | +68% | 0 |

## Top 25 by out-of-sample Sharpe (SYNTHETIC scenarios, full seeds)

Finalists ranked by their out-of-sample Sharpe on the full seeds; a rule reads entry · filter · sizing · exit · vehicle. IS rank: rank by in-sample Sharpe among all 1064 rules on the screening seeds. DSR on the full seeds (N = 1064).

| # | id | rule | IS rank | OOS Sharpe | OOS CAGR | worst DD | blow-ups | DSR |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | gen_0346 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 98 | 0.61 | +8% | +21% | 0/120 | 0.81 |
| 2 | gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 132 | 0.59 | +8% | +17% | 0/120 | 0.70 |
| 3 | gen_0389 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 117 | 0.59 | +8% | +20% | 0/120 | 0.76 |
| 4 | gen_0071 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 145 | 0.58 | +8% | +18% | 0/120 | 0.70 |
| 5 | gen_0051 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) | 169 | 0.57 | +7% | +18% | 0/120 | 0.65 |
| 6 | gen_0073 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQQ) | 237 | 0.57 | +12% | +39% | 0/120 | 0.68 |
| 7 | gen_0371 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 92 | 0.57 | +5% | +20% | 0/120 | 0.35 |
| 8 | gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 130 | 0.57 | +6% | +18% | 0/120 | 0.38 |
| 9 | gen_0344 | SMA 20/100 cross · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 84 | 0.57 | +5% | +18% | 0/120 | 0.29 |
| 10 | gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQQ shares | 256 | 0.57 | +11% | +38% | 0/120 | 0.63 |
| 11 | gen_0055 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 180 | 0.57 | +11% | +39% | 0/120 | 0.29 |
| 12 | gen_0053 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 97 | 0.57 | +7% | +18% | 0/120 | 0.37 |
| 13 | gen_0026 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 114 | 0.56 | +6% | +18% | 0/120 | 0.31 |
| 14 | gen_0387 | SMA 20/100 cross · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 89 | 0.56 | +5% | +19% | 0/120 | 0.28 |
| 15 | gen_0027 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares | 167 | 0.56 | +9% | +32% | 0/120 | 0.52 |
| 16 | gen_0029 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 205 | 0.55 | +9% | +41% | 0/120 | 0.11 |
| 17 | gen_0072 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · ATR trail 3x · 3x QQQ (TQQQ) | 267 | 0.54 | +6% | +17% | 0/120 | 0.51 |
| 18 | gen_0373 | SMA 20/100 cross · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 86 | 0.54 | +9% | +44% | 0/120 | 0.10 |
| 19 | gen_0070 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · 3x QQQ (TQQQ) | 186 | 0.54 | +10% | +35% | 0/120 | 0.49 |
| 20 | gen_0347 | SMA 20/100 cross · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 69 | 0.54 | +8% | +52% | 0/120 | 0.01 |
| 21 | gen_0018 | TSMOM 63d · no filter · vol target 10% · signal flip · QQQ shares | 390 | 0.54 | +7% | +22% | 0/120 | 0.35 |
| 22 | gen_0074 | TSMOM 63d · HYG/IEF above 50d SMA · ATR risk 2% · drawdown floor 25% · 3x QQQ (TQQQ) | 297 | 0.53 | +8% | +18% | 0/120 | 0.59 |
| 23 | gen_0011 | TSMOM 63d · VIX below VIX3M · vol target 20% · signal flip · SPY shares | 403 | 0.53 | +9% | +38% | 0/120 | 0.41 |
| 24 | gen_0047 | TSMOM 63d · no filter · ATR risk 2% · signal flip · 2x QQQ (QLD) | 405 | 0.53 | +8% | +23% | 0/120 | 0.31 |
| 25 | gen_0020 | TSMOM 63d · no filter · ATR risk 2% · time stop · QQQ shares | 190 | 0.53 | +5% | +23% | 0/120 | 0.09 |

## The in-sample top 10 out of sample (SYNTHETIC scenarios, full seeds)

| IS rank | id | rule | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|
| 1 | gen_0986 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.30 | 0.18 | +3% | +22% | 0/120 |
| 2 | gen_1009 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · time stop · 2x QQQ (QLD) | 0.28 | 0.16 | +3% | +22% | 0/120 |
| 3 | gen_1029 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · time stop · 3x QQQ (TQQQ) | 0.30 | 0.16 | +3% | +22% | 0/120 |
| 4 | gen_0984 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · signal flip · QQQ shares | 0.30 | 0.29 | +4% | +25% | 0/120 |
| 5 | gen_1027 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 10% · signal flip · 3x QQQ (TQQQ) | 0.31 | 0.28 | +4% | +25% | 0/120 |
| 6 | gen_1011 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · 2x QQQ (QLD) | 0.30 | 0.28 | +4% | +26% | 0/120 |
| 7 | gen_0969 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · time stop · SPY shares | 0.26 | 0.19 | +3% | +32% | 0/120 |
| 8 | gen_1019 | Dual momentum 252d vs IEF · VIX below VIX3M · vol target 20% · time stop · 3x SPY (UPRO) | 0.26 | 0.20 | +3% | +34% | 0/120 |
| 9 | gen_0976 | Dual momentum 252d vs IEF · no filter · vol target 10% · time stop · QQQ shares | 0.25 | 0.15 | +3% | +24% | 0/120 |
| 10 | gen_0970 | Dual momentum 252d vs IEF · VIX below VIX3M · ATR risk 2% · ATR trail 3x · SPY shares | 0.19 | 0.19 | +4% | +26% | 0/120 |

## Which blocks win (SYNTHETIC scenarios): per-block survival

Screening paths, all rules. *Survive screen*: no blow-up and an out-of-sample Sharpe above 0 and above buy-and-hold SPY. Values sorted by survival rate within each block. Blocks are not independent (3x funds always carry a filter, options only ride trend entries), so read a row as the record of the rules that used that value, not its isolated effect.

| block | value | rules | 0 blow-ups | beat SPY OOS | pass DSR | survive screen | median OOS Sharpe | in OOS top 100 | in survivors |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| entry | TSMOM 126d | 106 | +97% | +70% | +0% | +70% | 0.47 | 39 | 1 |
| entry | TSMOM 63d | 106 | +100% | +57% | +0% | +57% | 0.44 | 29 | 28 |
| entry | SMA 50/200 cross | 106 | +98% | +41% | +0% | +41% | 0.38 | 13 | 1 |
| entry | SMA 20/100 cross | 106 | +100% | +40% | +0% | +40% | 0.38 | 11 | 10 |
| entry | Donchian 55/20 breakout | 106 | +100% | +22% | +0% | +22% | 0.36 | 5 | 6 |
| entry | Dual momentum 126d vs IEF | 74 | +100% | +19% | +0% | +19% | 0.36 | 1 | 4 |
| entry | Sector momentum 126d top 2 | 16 | +100% | +19% | +0% | +19% | 0.29 | 0 | 0 |
| entry | Sector momentum 63d top 3 | 16 | +100% | +12% | +0% | +12% | 0.28 | 0 | 0 |
| entry | TSMOM 252d | 106 | +99% | +9% | +0% | +9% | 0.24 | 2 | 0 |
| entry | 52-week high breakout | 106 | +100% | +0% | +0% | +0% | -0.12 | 0 | 0 |
| entry | RSI(2) dip in uptrend | 71 | +100% | +0% | +0% | +0% | 0.18 | 0 | 0 |
| entry | IBS dip in uptrend | 71 | +100% | +0% | +0% | +0% | 0.24 | 0 | 0 |
| entry | Dual momentum 252d vs IEF | 74 | +100% | +0% | +0% | +0% | 0.13 | 0 | 0 |
| filter | VIX below VIX3M | 284 | +100% | +39% | +0% | +39% | 0.37 | 49 | 28 |
| filter | no filter | 232 | +99% | +23% | +0% | +23% | 0.29 | 17 | 7 |
| filter | HYG/IEF above 50d SMA | 284 | +100% | +20% | +0% | +20% | 0.29 | 19 | 11 |
| filter | SPY above 200d SMA | 264 | +99% | +18% | +0% | +18% | 0.29 | 15 | 4 |
| sizing | ATR risk 2% | 276 | +100% | +31% | +0% | +31% | 0.34 | 33 | 20 |
| sizing | vol target 20% | 304 | +100% | +26% | +0% | +26% | 0.31 | 30 | 13 |
| sizing | vol target 10% | 304 | +100% | +23% | +0% | +23% | 0.30 | 26 | 13 |
| sizing | equal weight | 180 | +97% | +21% | +0% | +21% | 0.24 | 11 | 4 |
| exit | time stop | 262 | +99% | +34% | +0% | +34% | 0.31 | 47 | 24 |
| exit | signal flip | 269 | +99% | +28% | +0% | +28% | 0.31 | 26 | 17 |
| exit | ATR trail 3x | 270 | +100% | +27% | +0% | +27% | 0.34 | 20 | 7 |
| exit | drawdown floor 25% | 263 | +100% | +14% | +0% | +14% | 0.27 | 7 | 2 |
| vehicle | QQQ shares | 176 | +100% | +44% | +0% | +44% | 0.39 | 34 | 20 |
| vehicle | 3x QQQ (TQQQ) | 99 | +100% | +40% | +0% | +40% | 0.36 | 17 | 12 |
| vehicle | 2x QQQ (QLD) | 132 | +100% | +36% | +0% | +36% | 0.36 | 17 | 11 |
| vehicle | SPY shares | 176 | +100% | +24% | +0% | +24% | 0.32 | 12 | 4 |
| vehicle | 3x SPY (UPRO) | 93 | +100% | +19% | +0% | +19% | 0.33 | 6 | 1 |
| vehicle | SPY + covered call | 112 | +100% | +18% | +0% | +18% | 0.31 | 5 | 0 |
| vehicle | 2x SPY (SSO) | 132 | +100% | +17% | +0% | +17% | 0.29 | 9 | 2 |
| vehicle | sector ETFs | 32 | +100% | +16% | +0% | +16% | 0.28 | 0 | 0 |
| vehicle | QQQ deep ITM call | 112 | +95% | +0% | +0% | +0% | 0.06 | 0 | 0 |

## Survivors (SYNTHETIC scenarios, full seeds)

50 rules (all in `survivors.csv`); the first 10:

| id | rule | OOS Sharpe | OOS CAGR | worst DD | DSR |
|---|---|---:|---:|---:|---:|
| gen_0346 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.61 | +8% | +21% | 0.81 |
| gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.59 | +8% | +17% | 0.70 |
| gen_0389 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 0.59 | +8% | +20% | 0.76 |
| gen_0071 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 0.58 | +8% | +18% | 0.70 |
| gen_0051 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) | 0.57 | +7% | +18% | 0.65 |
| gen_0073 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQQ) | 0.57 | +12% | +39% | 0.68 |
| gen_0371 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 0.57 | +5% | +20% | 0.35 |
| gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 0.57 | +6% | +18% | 0.38 |
| gen_0344 | SMA 20/100 cross · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 0.57 | +5% | +18% | 0.29 |
| gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQQ shares | 0.57 | +11% | +38% | 0.63 |

## Caveats (SYNTHETIC scenarios)

- These are generated prices from a five-factor model with hand-made crash shapes (`crates/bm-lab/src/stress.rs`), not market data. A rule that survives here has survived the shapes someone wrote down, nothing more; run `bm-lab generate --real` where daily bars can be loaded before trusting any of it.
- Option prices are model prices (synthetic_option_prices), on synthetic paths.
- The finalists were picked on the screening seeds, which are among the full seeds, so their full-seed numbers are still partly in-sample for the pick; the DSR uses the trial count of every rule generated.
