# Survivor robustness on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. The 50 survivors were picked by their out-of-sample Sharpe on the 120 paths of part 1 (`bm-lab generate`'s full seeds), so part 1 is not out of sample for that choice: it asks whether nearby settings would have done as well. The chained paths of part 2 come from a new generator and seeds 5001-5050 that no earlier run used: the survivors were picked on other synthetic paths, so these paths are fresh for them (and for the blends and templates).

Command: `bm-lab generate --robust` (264 s)

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv`, best out-of-sample Sharpe first.
- **Neighbours**: each numeric parameter the rule's blocks read, nudged one at a time with the blocks fixed (`GenSpec::build_with`): entry windows (momentum lookback, SMA fast and slow, breakout and exit windows, the dips' uptrend SMA) and the filter's SMA (200 or 50 bars) and the time stop (63 or 5 bars) at x0.6, x0.8, x1.2 and x1.4, rounded to whole bars; the vol target and the ATR risk per trade (2%) at x0.8 and x1.2; the ATR trail at 2.5 and 3.5 (from 3); the drawdown floor at 20% and 30% (from 25%). The VIX filter, equal weight and the signal-flip exit have no number. 513 neighbours in all.
- **Neighbourhood paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each (120 paths), the paths `generate` scored its finalists on. Sharpe is the out-of-sample (second-half) Sharpe over the cash yield, averaged over paths, as in `survivors.csv`; the survivor itself is rerun through the same override path with no override (column `csv_oos_sharpe` holds what `survivors.csv` reported).
- **Stable**: the median neighbour keeps at least 75% of the survivor's own out-of-sample Sharpe, and no neighbour blows up (a path with a drawdown of 75% or more over its whole trading window).
- **Chained paths**: 50 seeds from 5001 (`chained_regimes`, the `stress` five-factor generator with a new phase list): after the usual 440-bar calm warm-up, 20 years (5040 bars) of regimes drawn at random, never the same twice in a row, each at its base length times [0.6, 1.6) and crash depths (log moves) times [0.75, 1.25); yields and the spread carry over from one regime to the next. Trading starts 126 bars before the warm-up ends, as in `stress`; every number is over the whole trading window.
  - `bull` (base 504 bars): market +7% to +15% a year at 12-16% vol; yields and the spread drift halfway back to 3.5% / 2.5% / 3.2%.
  - `chop` (base 380 bars): +10% / -9.1% swings (amplitude x depth factor) about every 95 bars at 20% vol, ending flat.
  - `slow_crash` (base 740 bars): 2008-like: rollover, decline, panic and final leg (about -57% x depth factor), yields down, bills to zero, spread to 17%, then a recovery.
  - `v_crash` (base 323 bars): 2020-like: melt-up, -34% (x depth) in about 23 bars at 85% vol, rebound and recovery, bills to zero.
  - `rates_shock` (base 505 bars): 2022-like: stocks -28% in three legs (x depth) while the 10-year rises 2.7 points and bills 4 to 5, then a recovery.
  - `tech_crash` (base 700 bars): tech run-up, tech factor -41% (x depth) while the market factor falls 10%, then a rotation.
- **Chained rows**: buy-and-hold SPY and QQQ, the 50 survivors alone, the 7 survivor blends of `blends.md` (same members; the decorrelated pick read from `blends.csv`), and the 19 allocator templates (`bm_blend::templates`); blends and templates run on the app's allocating-blend engine, as in `blends.md`. **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median over paths; **worst DD** the deepest drawdown of any path; a **blow-up** is a path with a drawdown of 75% or more; **under water** the share of bars 10% or more below the running peak (median over paths), and the **longest wait** for a new high (the longest stretch below the running peak, any depth) on any path.

## Summary (SYNTHETIC scenarios)

- **50 of 50 survivors are stable** (median neighbour keeps at least 75% of the own OOS Sharpe, no neighbour blows up). 0 fail the 75% test; 0 have a neighbour that blows up.
- Median neighbour over own OOS Sharpe across survivors: median 100%, lowest 96%, highest 103%.
- Self-check: the survivors rerun through the override path with no override match `survivors.csv` (largest OOS Sharpe difference 0.0000).
- The single worst neighbour: `gen_4249` with entry_window 20 → 28 keeps 79% of its own OOS Sharpe (0.49 vs 0.61); the largest one-parameter moves (x0.6 / x1.4 windows) cost most, as the table by parameter shows.
- The chained mix is harsh: 4 of the 6 regimes are crashes or shocks and regimes are drawn evenly, so hold SPY's median CAGR over 20 years is +1% with 14 of 50 paths below a 75% drawdown at some point. Read the chained numbers against SPY and QQQ on the same paths, not against history.
- Chained paths, reference: `hold-spy` CAGR median +1% / p10 -4%, Sharpe 0.03, worst DD -93%, 14 blow-ups.
- Chained paths, reference: `hold-qqq` CAGR median -0% / p10 -4%, Sharpe 0.04, worst DD -94%, 16 blow-ups.
- Chained paths, best survivor by CAGR p10: `gen_5115` CAGR median +5% / p10 +3%, Sharpe 0.31, worst DD -47%, 0 blow-ups.
- Chained paths, best blend by CAGR p10: `gen-top-5` CAGR median +5% / p10 +3%, Sharpe 0.32, worst DD -35%, 0 blow-ups.
- Chained paths, best template by CAGR p10: `generated-survivors-core-and-satellite-60-40` CAGR median +2% / p10 +1%, Sharpe 0.10, worst DD -33%, 0 blow-ups.
- Against hold SPY on the chained paths, 50 survivors: 50 have a higher CAGR p10, 50 a higher median CAGR, 49 a higher median Sharpe, 50 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 12 blends: 12 have a higher CAGR p10, 12 a higher median CAGR, 12 a higher median Sharpe, 12 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 19 templates: 10 have a higher CAGR p10, 8 a higher median CAGR, 9 a higher median Sharpe, 13 a shallower worst drawdown; 10 blew up on some path.
- Every survivor passes the stability test, so the chained paths cannot compare stable with unstable survivors; the survivors' median CAGR p10 there is +2%.

## Parameter neighbourhood (SYNTHETIC scenarios, 120 paths)

Own: the survivor's OOS Sharpe rerun here (`survivors.csv` in brackets when it differs by 0.005 or more). Keep: median neighbour over own. A rule reads entry · filter · sizing · exit · vehicle.

| # | id | rule | own OOS Sharpe | neighbours | median neighbour | keep | worst neighbour | neighbour blow-ups | stable |
|---:|---|---|---:|---:|---:|---:|---|---:|---|
| 1 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% t… | 0.76 | 10 | 0.75 | 100% | sma_slow 10 → 14 (0.71) | 0 | yes |
| 2 | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-tak… | 0.75 | 12 | 0.74 | 99% | lookback 10 → 14 (0.68) | 0 | yes |
| 3 | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail … | 0.72 | 12 | 0.72 | 99% | filter_sma 50 → 30 (0.68) | 0 | yes |
| 4 | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.71 | 10 | 0.71 | 99% | time_stop 63 → 38 (0.66) | 0 | yes |
| 5 | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.71 | 6 | 0.70 | 99% | lookback 10 → 14 (0.66) | 0 | yes |
| 6 | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take… | 0.71 | 14 | 0.69 | 98% | filter_sma 50 → 60 (0.64) | 0 | yes |
| 7 | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 2… | 0.70 | 8 | 0.69 | 100% | lookback 10 → 12 (0.67) | 0 | yes |
| 8 | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal … | 0.69 | 10 | 0.66 | 96% | filter_sma 252 → 151 (0.62) | 0 | yes |
| 9 | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% … | 0.67 | 8 | 0.67 | 99% | lookback 10 → 14 (0.65) | 0 | yes |
| 10 | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3… | 0.66 | 14 | 0.63 | 96% | sma_slow 10 → 14 (0.56) | 0 | yes |
| 11 | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop · 3x SPY (… | 0.66 | 12 | 0.66 | 100% | sma_slow 10 → 14 (0.61) | 0 | yes |
| 12 | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-tak… | 0.66 | 12 | 0.65 | 99% | filter_sma 50 → 70 (0.62) | 0 | yes |
| 13 | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-take 15% the… | 0.66 | 8 | 0.66 | 100% | entry_window 25 → 30 (0.61) | 0 | yes |
| 14 | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit-take 15% … | 0.66 | 8 | 0.66 | 101% | lookback 10 → 14 (0.63) | 0 | yes |
| 15 | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.65 | 8 | 0.64 | 97% | entry_window 20 → 28 (0.54) | 0 | yes |
| 16 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take… | 0.65 | 16 | 0.64 | 99% | sma_fast 12 → 7 (0.59) | 0 | yes |
| 17 | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR trail 3x · 3… | 0.64 | 8 | 0.65 | 100% | lookback 10 → 14 (0.59) | 0 | yes |
| 18 | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.64 | 10 | 0.64 | 100% | entry_window 25 → 35 (0.62) | 0 | yes |
| 19 | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.64 | 10 | 0.63 | 99% | lookback 10 → 12 (0.59) | 0 | yes |
| 20 | gen_4947 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% · signal f… | 0.64 | 12 | 0.64 | 100% | filter_sma 252 → 302 (0.61) | 0 | yes |
| 21 | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.63 | 7 | 0.64 | 101% | entry_window 3 → 4 (0.61) | 0 | yes |
| 22 | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (… | 0.63 | 6 | 0.62 | 99% | entry_window 25 → 35 (0.60) | 0 | yes |
| 23 | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 1… | 0.63 | 12 | 0.63 | 100% | entry_window 25 → 30 (0.60) | 0 | yes |
| 24 | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 10% · ATR … | 0.62 | 12 | 0.62 | 99% | filter_sma 252 → 151 (0.55) | 0 | yes |
| 25 | gen_4847 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop · 3x QQQ (T… | 0.62 | 9 | 0.62 | 100% | entry_window 3 → 4 (0.60) | 0 | yes |
| 26 | gen_4943 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · time stop · S… | 0.62 | 14 | 0.61 | 99% | sma_slow 10 → 14 (0.55) | 0 | yes |
| 27 | gen_5116 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 10% · prof… | 0.62 | 12 | 0.61 | 100% | lookback 10 → 14 (0.57) | 0 | yes |
| 28 | gen_5114 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · chandelier 3… | 0.62 | 10 | 0.61 | 100% | atr_trail 3 → 2.5 (0.55) | 0 | yes |
| 29 | gen_4249 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.61 | 8 | 0.59 | 96% | entry_window 20 → 28 (0.49) | 0 | yes |
| 30 | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.61 | 6 | 0.62 | 101% | atr_risk 0.02 → 0.016 (0.61) | 0 | yes |
| 31 | gen_5118 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · time st… | 0.61 | 14 | 0.61 | 100% | filter_sma 252 → 151 (0.54) | 0 | yes |
| 32 | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · profit-take … | 0.61 | 12 | 0.61 | 100% | entry_window 20 → 12 (0.52) | 0 | yes |
| 33 | gen_5197 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-tak… | 0.61 | 12 | 0.60 | 98% | lookback 10 → 12 (0.56) | 0 | yes |
| 34 | gen_4679 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · profit-take 1… | 0.60 | 12 | 0.60 | 100% | sma_slow 26 → 36 (0.52) | 0 | yes |
| 35 | gen_5137 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · drawdown f… | 0.60 | 12 | 0.59 | 98% | lookback 10 → 14 (0.57) | 0 | yes |
| 36 | gen_4500 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-take 15% the… | 0.60 | 8 | 0.61 | 102% | entry_window 25 → 30 (0.60) | 0 | yes |
| 37 | gen_4956 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop · QQQ sha… | 0.60 | 10 | 0.60 | 100% | sma_fast 3 → 4 (0.55) | 0 | yes |
| 38 | gen_4970 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdown floor 25… | 0.60 | 10 | 0.59 | 99% | sma_slow 10 → 14 (0.55) | 0 | yes |
| 39 | gen_5171 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · signal flip ·… | 0.60 | 10 | 0.59 | 99% | lookback 10 → 6 (0.57) | 0 | yes |
| 40 | gen_5108 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x ATR(22) · Q… | 0.59 | 8 | 0.59 | 99% | lookback 10 → 14 (0.57) | 0 | yes |
| 41 | gen_5155 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelier 3x ATR(2… | 0.59 | 8 | 0.60 | 101% | atr_trail 3 → 2.5 (0.56) | 0 | yes |
| 42 | gen_5106 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x · QQQ sha… | 0.59 | 8 | 0.59 | 100% | lookback 10 → 14 (0.56) | 0 | yes |
| 43 | gen_4502 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares… | 0.59 | 10 | 0.59 | 100% | entry_window 25 → 30 (0.57) | 0 | yes |
| 44 | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-take 15% th… | 0.59 | 7 | 0.61 | 103% | entry_window 3 → 4 (0.49) | 0 | yes |
| 45 | gen_5156 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelier 3x ATR(2… | 0.59 | 8 | 0.59 | 100% | atr_trail 3 → 2.5 (0.55) | 0 | yes |
| 46 | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trai… | 0.59 | 12 | 0.59 | 100% | lookback 126 → 101 (0.54) | 0 | yes |
| 47 | gen_4993 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 10% · ATR t… | 0.59 | 14 | 0.58 | 99% | atr_trail 3 → 2.5 (0.53) | 0 | yes |
| 48 | gen_5100 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · signal flip ·… | 0.59 | 10 | 0.58 | 99% | lookback 10 → 6 (0.57) | 0 | yes |
| 49 | gen_5211 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · drawdown f… | 0.59 | 12 | 0.59 | 100% | lookback 10 → 14 (0.56) | 0 | yes |
| 50 | gen_5149 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 20% · prof… | 0.58 | 12 | 0.57 | 98% | filter_sma 252 → 151 (0.53) | 0 | yes |

### By parameter and step (SYNTHETIC scenarios)

Each neighbour's OOS Sharpe over its survivor's own, pooled over survivors.

| parameter | step | neighbours | median keep | lowest keep | below 75% | blow-ups |
|---|---|---:|---:|---:|---:|---:|
| atr_risk | x0.8 | 17 | 100% | 99% | 0 | 0 |
| atr_risk | x1.2 | 17 | 100% | 100% | 0 | 0 |
| atr_trail | 2.5 | 30 | 100% | 88% | 0 | 0 |
| atr_trail | 3.5 | 30 | 101% | 95% | 0 | 0 |
| dd_floor | 20% | 4 | 97% | 96% | 0 | 0 |
| dd_floor | 30% | 4 | 102% | 101% | 0 | 0 |
| entry_window | x0.6 | 12 | 105% | 85% | 0 | 0 |
| entry_window | x0.8 | 9 | 103% | 92% | 0 | 0 |
| entry_window | x1.2 | 9 | 96% | 86% | 0 | 0 |
| entry_window | x1.4 | 12 | 96% | 79% | 0 | 0 |
| exit_window | x1.4 | 3 | 112% | 112% | 0 | 0 |
| filter_sma | x0.6 | 23 | 95% | 88% | 0 | 0 |
| filter_sma | x0.8 | 23 | 100% | 94% | 0 | 0 |
| filter_sma | x1.2 | 23 | 98% | 90% | 0 | 0 |
| filter_sma | x1.4 | 23 | 99% | 91% | 0 | 0 |
| lookback | x0.6 | 27 | 101% | 95% | 0 | 0 |
| lookback | x0.8 | 27 | 102% | 91% | 0 | 0 |
| lookback | x1.2 | 27 | 98% | 92% | 0 | 0 |
| lookback | x1.4 | 27 | 95% | 91% | 0 | 0 |
| sma_fast | x0.6 | 11 | 100% | 91% | 0 | 0 |
| sma_fast | x0.8 | 2 | 99% | 96% | 0 | 0 |
| sma_fast | x1.2 | 2 | 97% | 95% | 0 | 0 |
| sma_fast | x1.4 | 11 | 100% | 92% | 0 | 0 |
| sma_slow | x0.6 | 11 | 99% | 93% | 0 | 0 |
| sma_slow | x0.8 | 11 | 101% | 96% | 0 | 0 |
| sma_slow | x1.2 | 11 | 98% | 90% | 0 | 0 |
| sma_slow | x1.4 | 11 | 93% | 84% | 0 | 0 |
| time_stop | x0.6 | 9 | 99% | 93% | 0 | 0 |
| time_stop | x0.8 | 9 | 99% | 97% | 0 | 0 |
| time_stop | x1.2 | 9 | 100% | 99% | 0 | 0 |
| time_stop | x1.4 | 9 | 100% | 97% | 0 | 0 |
| vol_target | x0.8 | 30 | 100% | 98% | 0 | 0 |
| vol_target | x1.2 | 30 | 100% | 98% | 0 | 0 |

## Chained regime paths (SYNTHETIC scenarios, 50 paths of 20 years)

### Regime coverage (SYNTHETIC scenarios)

| regime | paths with it | occurrences | median length (bars) | share of all bars |
|---|---:|---:|---:|---:|
| `bull` | 44 | 88 | 486 | 17% |
| `chop` | 42 | 70 | 408 | 12% |
| `slow_crash` | 42 | 69 | 840 | 22% |
| `v_crash` | 40 | 73 | 361 | 10% |
| `rates_shock` | 45 | 82 | 498 | 17% |
| `tech_crash` | 42 | 71 | 768 | 22% |

Regimes per path: median 9, from 7 to 11.

### Results (SYNTHETIC scenarios, best CAGR p10 first)

| # | row | kind | stable | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | >10% under water | longest wait for a new high |
|---:|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | `gen_5115` | survivor | yes | +5% | +3% | 0.31 | -47% | -29% | 0/50 | 45% | 17.1 y |
| 2 | `gen-top-5` | blend |  | +5% | +3% | 0.32 | -35% | -23% | 0/50 | 29% | 12.5 y |
| 3 | `gen_5114` | survivor | yes | +6% | +3% | 0.29 | -54% | -32% | 0/50 | 46% | 15.7 y |
| 4 | `gen-top-10` | blend |  | +5% | +3% | 0.32 | -33% | -20% | 0/50 | 21% | 12.5 y |
| 5 | `gen_4973` | survivor | yes | +5% | +3% | 0.27 | -46% | -34% | 0/50 | 53% | 12.5 y |
| 6 | `gen-shares` | blend |  | +5% | +3% | 0.31 | -32% | -19% | 0/50 | 17% | 12.7 y |
| 7 | `gen_4544` | survivor | yes | +4% | +3% | 0.33 | -45% | -19% | 0/50 | 19% | 15.4 y |
| 8 | `gen_5112` | survivor | yes | +5% | +3% | 0.30 | -28% | -17% | 0/50 | 13% | 9.5 y |
| 9 | `gen-top-20` | blend |  | +5% | +3% | 0.30 | -30% | -18% | 0/50 | 14% | 12.5 y |
| 10 | `gen_4847` | survivor | yes | +4% | +3% | 0.29 | -34% | -23% | 0/50 | 26% | 11.2 y |
| 11 | `gen_5155` | survivor | yes | +5% | +3% | 0.32 | -27% | -17% | 0/50 | 14% | 13.3 y |
| 12 | `gen_5113` | survivor | yes | +4% | +3% | 0.29 | -30% | -17% | 0/50 | 14% | 12.8 y |
| 13 | `gen_5137` | survivor | yes | +5% | +3% | 0.21 | -55% | -30% | 0/50 | 53% | 16.7 y |
| 14 | `gen_4982` | survivor | yes | +5% | +3% | 0.32 | -27% | -19% | 0/50 | 16% | 11.1 y |
| 15 | `gen-family` | blend |  | +5% | +3% | 0.30 | -43% | -25% | 0/50 | 32% | 12.7 y |
| 16 | `gen_3969` | survivor | yes | +4% | +3% | 0.27 | -33% | -18% | 0/50 | 17% | 15.7 y |
| 17 | `gen_4501` | survivor | yes | +5% | +2% | 0.33 | -42% | -18% | 0/50 | 15% | 15.2 y |
| 18 | `gen_5156` | survivor | yes | +4% | +2% | 0.28 | -27% | -17% | 0/50 | 16% | 12.3 y |
| 19 | `gen_4947` | survivor | yes | +4% | +2% | 0.26 | -32% | -18% | 0/50 | 18% | 10.9 y |
| 20 | `gen_4993` | survivor | yes | +4% | +2% | 0.25 | -31% | -17% | 0/50 | 14% | 9.9 y |
| 21 | `gen_5154` | survivor | yes | +4% | +2% | 0.26 | -25% | -17% | 0/50 | 13% | 13.7 y |
| 22 | `gen_4502` | survivor | yes | +4% | +2% | 0.25 | -36% | -21% | 0/50 | 22% | 16.5 y |
| 23 | `gen_5135` | survivor | yes | +4% | +2% | 0.26 | -37% | -21% | 0/50 | 26% | 15.4 y |
| 24 | `gen_5160` | survivor | yes | +4% | +2% | 0.29 | -37% | -20% | 0/50 | 19% | 14.7 y |
| 25 | `gen_5125` | survivor | yes | +4% | +2% | 0.25 | -38% | -20% | 0/50 | 17% | 15.4 y |
| 26 | `gen_5138` | survivor | yes | +4% | +2% | 0.26 | -33% | -16% | 0/50 | 13% | 14.7 y |
| 27 | `gen-decorrelated` | blend |  | +4% | +2% | 0.24 | -29% | -18% | 0/50 | 14% | 14.6 y |
| 28 | `gen_4957` | survivor | yes | +5% | +2% | 0.29 | -57% | -36% | 0/50 | 49% | 18.2 y |
| 29 | `gen_5157` | survivor | yes | +5% | +2% | 0.32 | -46% | -30% | 0/50 | 36% | 15.0 y |
| 30 | `gen-lev2-brake` | blend |  | +5% | +2% | 0.26 | -63% | -40% | 0/50 | 65% | 20.3 y |
| 31 | `gen-vol25-brake` | blend |  | +5% | +2% | 0.27 | -63% | -39% | 0/50 | 65% | 20.3 y |
| 32 | `gen-vol20` | blend |  | +5% | +2% | 0.25 | -59% | -38% | 0/50 | 63% | 20.3 y |
| 33 | `gen-lev2` | blend |  | +5% | +2% | 0.26 | -59% | -41% | 0/50 | 65% | 20.3 y |
| 34 | `gen_5116` | survivor | yes | +4% | +2% | 0.25 | -31% | -16% | 0/50 | 11% | 15.3 y |
| 35 | `gen_4500` | survivor | yes | +4% | +2% | 0.25 | -40% | -20% | 0/50 | 19% | 15.1 y |
| 36 | `gen_4526` | survivor | yes | +6% | +2% | 0.37 | -47% | -28% | 0/50 | 37% | 19.1 y |
| 37 | `gen_5108` | survivor | yes | +4% | +2% | 0.24 | -37% | -21% | 0/50 | 23% | 15.3 y |
| 38 | `gen_4990` | survivor | yes | +4% | +2% | 0.24 | -43% | -22% | 0/50 | 25% | 20.3 y |
| 39 | `gen_5134` | survivor | yes | +4% | +2% | 0.26 | -36% | -16% | 0/50 | 13% | 14.6 y |
| 40 | `gen_5111` | survivor | yes | +4% | +2% | 0.27 | -33% | -18% | 0/50 | 20% | 14.7 y |
| 41 | `gen_3469` | survivor | yes | +4% | +2% | 0.26 | -35% | -19% | 0/50 | 16% | 14.3 y |
| 42 | `gen_5210` | survivor | yes | +3% | +2% | 0.16 | -33% | -20% | 0/50 | 20% | 15.8 y |
| 43 | `gen_5118` | survivor | yes | +4% | +2% | 0.26 | -41% | -19% | 0/50 | 15% | 14.7 y |
| 44 | `gen_4943` | survivor | yes | +4% | +2% | 0.18 | -59% | -42% | 0/50 | 53% | 19.7 y |
| 45 | `gen_4846` | survivor | yes | +3% | +2% | 0.22 | -34% | -16% | 0/50 | 11% | 14.7 y |
| 46 | `gen_4970` | survivor | yes | +3% | +2% | 0.20 | -34% | -19% | 0/50 | 20% | 18.8 y |
| 47 | `gen_5106` | survivor | yes | +4% | +2% | 0.21 | -34% | -19% | 0/50 | 21% | 15.3 y |
| 48 | `gen_4534` | survivor | yes | +5% | +1% | 0.24 | -67% | -37% | 0/50 | 46% | 20.5 y |
| 49 | `gen_5100` | survivor | yes | +4% | +1% | 0.19 | -39% | -20% | 0/50 | 20% | 15.9 y |
| 50 | `gen_4816` | survivor | yes | +5% | +1% | 0.24 | -58% | -41% | 0/50 | 56% | 19.8 y |
| 51 | `gen_5211` | survivor | yes | +3% | +1% | 0.14 | -56% | -29% | 0/50 | 48% | 17.1 y |
| 52 | `gen_5149` | survivor | yes | +4% | +1% | 0.20 | -72% | -31% | 0/50 | 43% | 15.4 y |
| 53 | `generated-survivors-core-and-satellite-60-40 (Generated survivors core and satellite (60/40))` | template |  | +2% | +1% | 0.10 | -33% | -19% | 0/50 | 27% | 14.3 y |
| 54 | `gen_4679` | survivor | yes | +4% | +1% | 0.25 | -59% | -34% | 0/50 | 52% | 19.7 y |
| 55 | `gen_4207` | survivor | yes | +4% | +1% | 0.18 | -40% | -18% | 0/50 | 14% | 16.2 y |
| 56 | `slow-generated-survivors-core-and-satellite (Slow generated survivors core and satellite)` | template |  | +2% | +1% | 0.09 | -33% | -21% | 0/50 | 31% | 13.2 y |
| 57 | `gen_5171` | survivor | yes | +3% | +1% | 0.14 | -38% | -18% | 0/50 | 19% | 17.0 y |
| 58 | `gen_5197` | survivor | yes | +3% | +1% | 0.09 | -36% | -18% | 0/50 | 16% | 19.8 y |
| 59 | `gen_4956` | survivor | yes | +4% | +1% | 0.16 | -58% | -34% | 0/50 | 43% | 18.1 y |
| 60 | `gen-risk-off` | blend |  | +3% | +1% | 0.12 | -38% | -19% | 0/50 | 21% | 19.9 y |
| 61 | `gen_5097` | survivor | yes | +4% | +1% | 0.21 | -57% | -36% | 0/50 | 51% | 20.4 y |
| 62 | `gen-core-satellite` | blend |  | +2% | +1% | 0.06 | -34% | -20% | 0/50 | 28% | 17.4 y |
| 63 | `guarded-core-and-satellite-60-40 (Guarded core and satellite (60/40))` | template |  | +3% | +1% | 0.09 | -71% | -43% | 0/50 | 82% | 20.5 y |
| 64 | `gen_4178` | survivor | yes | +4% | +0% | 0.15 | -59% | -32% | 0/50 | 40% | 19.4 y |
| 65 | `crash-aware-core-and-satellite-60-40 (Crash-aware core and satellite (60/40))` | template |  | +2% | -0% | 0.03 | -46% | -31% | 0/50 | 67% | 19.3 y |
| 66 | `gen_4249` | survivor | yes | +2% | -0% | 0.03 | -57% | -29% | 0/50 | 44% | 20.0 y |
| 67 | `crash-aware-leverage (Crash-aware leverage)` | template |  | +2% | -0% | 0.07 | -65% | -42% | 0/50 | 75% | 20.4 y |
| 68 | `core-and-satellite-60-40 (Core and satellite (60/40))` | template |  | +2% | -1% | 0.05 | -75% | -52% | 0/50 | 88% | 20.3 y |
| 69 | `crash-aware-capped (Crash-aware capped)` | template |  | +1% | -2% | -0.04 | -68% | -40% | 0/50 | 76% | 20.4 y |
| 70 | `slow-family-balanced-aggressive (Slow family-balanced aggressive)` | template |  | +0% | -2% | 0.01 | -73% | -54% | 0/50 | 87% | 19.8 y |
| 71 | `family-balanced-aggressive (Family-balanced aggressive)` | template |  | +1% | -3% | -0.00 | -76% | -56% | 1/50 | 86% | 19.8 y |
| 72 | `call-overwriter (Call overwriter)` | template |  | -1% | -3% | -0.13 | -74% | -56% | 0/50 | 91% | 20.3 y |
| 73 | `hold-spy` | reference |  | +1% | -4% | 0.03 | -93% | -68% | 14/50 | 80% | 20.5 y |
| 74 | `credit-confirmed-trend (Credit-confirmed trend)` | template |  | -0% | -4% | 0.01 | -85% | -64% | 10/50 | 91% | 20.5 y |
| 75 | `aggressive-with-diversified-risk-off (Aggressive with diversified risk-off)` | template |  | +1% | -4% | 0.15 | -93% | -75% | 25/50 | 93% | 20.0 y |
| 76 | `hold-qqq` | reference |  | -0% | -4% | 0.04 | -94% | -70% | 16/50 | 85% | 20.5 y |
| 77 | `slow-levered-trend-rider (Slow levered trend rider)` | template |  | -0% | -5% | 0.13 | -95% | -79% | 33/50 | 95% | 20.3 y |
| 78 | `levered-trend-rider (Levered trend rider)` | template |  | +0% | -6% | 0.11 | -94% | -78% | 31/50 | 95% | 20.5 y |
| 79 | `guarded-aggressive (Guarded aggressive)` | template |  | +1% | -6% | 0.11 | -94% | -73% | 21/50 | 94% | 20.5 y |
| 80 | `capped-family-balanced (Capped family-balanced)` | template |  | -4% | -6% | -0.20 | -88% | -69% | 16/50 | 94% | 20.5 y |
| 81 | `three-state-market-regime (Three-state market regime)` | template |  | -3% | -8% | -0.04 | -95% | -74% | 21/50 | 94% | 20.3 y |
| 82 | `momentum-basket (Momentum basket)` | template |  | -4% | -8% | -0.14 | -96% | -80% | 35/50 | 96% | 20.5 y |
| 83 | `risk-balanced-momentum (Risk-balanced momentum)` | template |  | -6% | -9% | -0.29 | -92% | -79% | 33/50 | 95% | 20.5 y |

Chart: `docs/lab/report/robust.svg` (left: own vs median neighbour OOS Sharpe with the 75% line; right: chained-path CAGR p10 vs worst drawdown).
