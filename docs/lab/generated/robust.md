# Survivor robustness on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. The 50 survivors were picked by their out-of-sample Sharpe on the 120 paths of part 1 (`bm-lab generate`'s full seeds), so part 1 is not out of sample for that choice: it asks whether nearby settings would have done as well. The chained paths of part 2 come from a new generator and seeds 5001-5050 that no earlier run used: the survivors were picked on other synthetic paths, so these paths are fresh for them (and for the blends and templates).

Command: `bm-lab generate --robust` (136 s)

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv`, best out-of-sample Sharpe first.
- **Neighbours**: each numeric parameter the rule's blocks read, nudged one at a time with the blocks fixed (`GenSpec::build_with`): entry windows (momentum lookback, SMA fast and slow, breakout and exit windows, the dips' uptrend SMA) and the filter's SMA (200 or 50 bars) and the time stop (63 or 5 bars) at x0.6, x0.8, x1.2 and x1.4, rounded to whole bars; the vol target and the ATR risk per trade (2%) at x0.8 and x1.2; the ATR trail at 2.5 and 3.5 (from 3); the drawdown floor at 20% and 30% (from 25%). The VIX filter, equal weight and the signal-flip exit have no number. 466 neighbours in all.
- **Neighbourhood paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each (120 paths), the paths `generate` scored its finalists on. Sharpe is the out-of-sample (second-half) Sharpe over the cash yield, averaged over paths, as in `survivors.csv`; the survivor itself is rerun through the same override path with no override (column `csv_oos_sharpe` holds what `survivors.csv` reported).
- **Stable**: the median neighbour keeps at least 75% of the survivor's own out-of-sample Sharpe, and no neighbour blows up (a path with a drawdown of 75% or more over its whole trading window).
- **Chained paths**: 50 seeds from 5001 (`chained_regimes`, the `stress` five-factor generator with a new phase list): after the usual 440-bar calm warm-up, 20 years (5040 bars) of regimes drawn at random, never the same twice in a row, each at its base length times [0.6, 1.6) and crash depths (log moves) times [0.75, 1.25); yields and the spread carry over from one regime to the next. Trading starts 126 bars before the warm-up ends, as in `stress`; every number is over the whole trading window.
  - `bull` (base 504 bars): market +7% to +15% a year at 12-16% vol; yields and the spread drift halfway back to 3.5% / 2.5% / 3.2%.
  - `chop` (base 380 bars): +10% / -9.1% swings (amplitude x depth factor) about every 95 bars at 20% vol, ending flat.
  - `slow_crash` (base 740 bars): 2008-like: rollover, decline, panic and final leg (about -57% x depth factor), yields down, bills to zero, spread to 17%, then a recovery.
  - `v_crash` (base 323 bars): 2020-like: melt-up, -34% (x depth) in about 23 bars at 85% vol, rebound and recovery, bills to zero.
  - `rates_shock` (base 505 bars): 2022-like: stocks -28% in three legs (x depth) while the 10-year rises 2.7 points and bills 4 to 5, then a recovery.
  - `tech_crash` (base 700 bars): tech run-up, tech factor -41% (x depth) while the market factor falls 10%, then a rotation.
- **Chained rows**: buy-and-hold SPY and QQQ, the 50 survivors alone, the 7 survivor blends of `blends.md` (same members; the decorrelated pick read from `blends.csv`), and the 26 allocator templates (`bm_blend::templates`); blends and templates run on the app's allocating-blend engine, as in `blends.md`. **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median over paths; **worst DD** the deepest drawdown of any path; a **blow-up** is a path with a drawdown of 75% or more; **under water** the share of bars 10% or more below the running peak (median over paths), and the **longest wait** for a new high (the longest stretch below the running peak, any depth) on any path.

## Summary (SYNTHETIC scenarios)

- **50 of 50 survivors are stable** (median neighbour keeps at least 75% of the own OOS Sharpe, no neighbour blows up). 0 fail the 75% test; 0 have a neighbour that blows up.
- Median neighbour over own OOS Sharpe across survivors: median 100%, lowest 97%, highest 101%.
- Self-check: the survivors rerun through the override path with no override match `survivors.csv` (largest OOS Sharpe difference 0.0000).
- The single worst neighbour: `gen_4178` with entry_window 20 → 28 keeps 86% of its own OOS Sharpe (0.56 vs 0.65); the largest one-parameter moves (x0.6 / x1.4 windows) cost most, as the table by parameter shows.
- The chained mix is harsh: 4 of the 6 regimes are crashes or shocks and regimes are drawn evenly, so hold SPY's median CAGR over 20 years is +1% with 14 of 50 paths below a 75% drawdown at some point. Read the chained numbers against SPY and QQQ on the same paths, not against history.
- Chained paths, reference: `hold-spy` CAGR median +1% / p10 -4%, Sharpe 0.04, worst DD -92%, 14 blow-ups.
- Chained paths, reference: `hold-qqq` CAGR median +0% / p10 -4%, Sharpe 0.03, worst DD -94%, 21 blow-ups.
- Chained paths, best survivor by CAGR p10: `gen_4973` CAGR median +5% / p10 +3%, Sharpe 0.26, worst DD -51%, 0 blow-ups.
- Chained paths, best blend by CAGR p10: `gen-top-5` CAGR median +6% / p10 +4%, Sharpe 0.34, worst DD -37%, 0 blow-ups.
- Chained paths, best template by CAGR p10: `survivor-pool-top-30-equal-weight` CAGR median +5% / p10 +3%, Sharpe 0.32, worst DD -29%, 0 blow-ups.
- Against hold SPY on the chained paths, 50 survivors: 50 have a higher CAGR p10, 50 a higher median CAGR, 50 a higher median Sharpe, 50 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 12 blends: 12 have a higher CAGR p10, 12 a higher median CAGR, 12 a higher median Sharpe, 12 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 26 templates: 25 have a higher CAGR p10, 26 a higher median CAGR, 26 a higher median Sharpe, 25 a shallower worst drawdown; 7 blew up on some path.
- Every survivor passes the stability test, so the chained paths cannot compare stable with unstable survivors; the survivors' median CAGR p10 there is +2%.

## Parameter neighbourhood (SYNTHETIC scenarios, 120 paths)

Own: the survivor's OOS Sharpe rerun here (`survivors.csv` in brackets when it differs by 0.005 or more). Keep: median neighbour over own. A rule reads entry · filter · sizing · exit · vehicle.

| # | id | rule | own OOS Sharpe | neighbours | median neighbour | keep | worst neighbour | neighbour blow-ups | stable |
|---:|---|---|---:|---:|---:|---:|---|---:|---|
| 1 | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% t… | 0.75 | 10 | 0.75 | 100% | sma_slow 10 → 14 (0.71) | 0 | yes |
| 2 | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · profit-tak… | 0.72 | 12 | 0.72 | 100% | lookback 10 → 14 (0.65) | 0 | yes |
| 3 | gen_6416 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · profit-take 1… | 0.72 | 4 | 0.72 | 100% | vol_target 0.2 → 0.16 (0.72) | 0 | yes |
| 4 | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail … | 0.71 | 12 | 0.71 | 99% | filter_sma 50 → 30 (0.68) | 0 | yes |
| 5 | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.71 | 6 | 0.70 | 99% | lookback 10 → 14 (0.65) | 0 | yes |
| 6 | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.70 | 10 | 0.70 | 100% | time_stop 63 → 38 (0.64) | 0 | yes |
| 7 | gen_6265 | SuperTrend 10/3 ATR trend · HYG/IEF above 50d SMA · vol target 20% · profit-tak… | 0.69 | 12 | 0.69 | 100% | entry_window 10 → 6 (0.65) | 0 | yes |
| 8 | gen_6706 | NR7 narrow-range breakout · VIX below VIX3M · vol target 20% · profit-take 15% … | 0.69 | 12 | 0.68 | 99% | entry_window 7 → 10 (0.63) | 0 | yes |
| 9 | gen_6245 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.69 | 10 | 0.68 | 99% | time_stop 63 → 38 (0.64) | 0 | yes |
| 10 | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdown floor 2… | 0.69 | 8 | 0.68 | 100% | lookback 10 → 14 (0.67) | 0 | yes |
| 11 | gen_6219 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.68 | 6 | 0.67 | 99% | entry_window 10 → 6 (0.64) | 0 | yes |
| 12 | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · profit-take… | 0.68 | 14 | 0.67 | 98% | filter_sma 50 → 30 (0.66) | 0 | yes |
| 13 | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2% · signal … | 0.68 | 10 | 0.66 | 97% | filter_sma 252 → 151 (0.61) | 0 | yes |
| 14 | gen_6375 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · vol target 10% · profit-… | 0.68 | 8 | 0.68 | 101% | vol_target 0.1 → 0.08 (0.67) | 0 | yes |
| 15 | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit-take 15% … | 0.68 | 8 | 0.67 | 99% | lookback 10 → 14 (0.66) | 0 | yes |
| 16 | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.67 | 10 | 0.66 | 98% | entry_window 25 → 35 (0.62) | 0 | yes |
| 17 | gen_6244 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · profit-take 15% … | 0.67 | 8 | 0.66 | 99% | entry_window 10 → 6 (0.61) | 0 | yes |
| 18 | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-take 15% the… | 0.67 | 8 | 0.66 | 99% | entry_window 25 → 30 (0.60) | 0 | yes |
| 19 | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop · 3x SPY (… | 0.66 | 12 | 0.66 | 100% | sma_slow 10 → 14 (0.62) | 0 | yes |
| 20 | gen_6218 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · drawdown floor 2… | 0.66 | 8 | 0.64 | 97% | dd_floor 0.25 → 0.2 (0.63) | 0 | yes |
| 21 | gen_6388 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x S… | 0.66 | 6 | 0.66 | 100% | time_stop 63 → 38 (0.65) | 0 | yes |
| 22 | gen_6726 | NR7 narrow-range breakout · HYG/IEF above 50d SMA · vol target 10% · profit-tak… | 0.66 | 16 | 0.66 | 100% | entry_window 7 → 10 (0.60) | 0 | yes |
| 23 | gen_6515 | Vortex(14) VI+ over VI- · HYG/IEF above 50d SMA · vol target 10% · profit-take … | 0.66 | 12 | 0.66 | 100% | entry_window 14 → 20 (0.62) | 0 | yes |
| 24 | gen_6681 | NR7 narrow-range breakout · VIX below VIX3M · equal weight · signal flip · QQQ … | 0.66 | 8 | 0.64 | 97% | entry_window 7 → 10 (0.57) | 0 | yes |
| 25 | gen_6246 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.65 | 10 | 0.64 | 99% | time_stop 63 → 38 (0.61) | 0 | yes |
| 26 | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.65 | 8 | 0.63 | 97% | entry_window 20 → 28 (0.56) | 0 | yes |
| 27 | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (… | 0.65 | 6 | 0.63 | 97% | entry_window 25 → 35 (0.61) | 0 | yes |
| 28 | gen_6372 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · equal weight · chandelier 3x A… | 0.65 | 2 | 0.64 | 98% | atr_trail 3 → 2.5 (0.62) | 0 | yes |
| 29 | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-tak… | 0.64 | 12 | 0.65 | 101% | atr_trail 3 → 2.5 (0.61) | 0 | yes |
| 30 | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3… | 0.64 | 14 | 0.63 | 98% | sma_slow 10 → 14 (0.55) | 0 | yes |
| 31 | gen_4525 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 1… | 0.64 | 12 | 0.64 | 101% | entry_window 25 → 35 (0.60) | 0 | yes |
| 32 | gen_6529 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · time stop · QQQ share… | 0.64 | 10 | 0.65 | 101% | atr_risk 0.02 → 0.016 (0.64) | 0 | yes |
| 33 | gen_6205 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 20% · profit-take 15% … | 0.64 | 8 | 0.64 | 100% | vol_target 0.2 → 0.16 (0.63) | 0 | yes |
| 34 | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · profit-take 1… | 0.64 | 12 | 0.64 | 101% | entry_window 25 → 35 (0.61) | 0 | yes |
| 35 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take… | 0.64 | 16 | 0.64 | 100% | filter_sma 252 → 151 (0.57) | 0 | yes |
| 36 | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR trail 3x · 3… | 0.63 | 8 | 0.64 | 101% | lookback 10 → 14 (0.58) | 0 | yes |
| 37 | gen_6561 | Vortex(14) VI+ over VI- · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.63 | 8 | 0.63 | 100% | entry_window 14 → 20 (0.59) | 0 | yes |
| 38 | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit-take 15% … | 0.63 | 8 | 0.64 | 101% | lookback 10 → 14 (0.62) | 0 | yes |
| 39 | gen_6528 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · time stop · QQQ shares | 0.63 | 10 | 0.63 | 100% | entry_window 14 → 17 (0.60) | 0 | yes |
| 40 | gen_6203 | SuperTrend 10/3 ATR trend · VIX below VIX3M · equal weight · time stop · SPY sh… | 0.63 | 8 | 0.62 | 99% | time_stop 63 → 38 (0.61) | 0 | yes |
| 41 | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.63 | 6 | 0.63 | 101% | atr_risk 0.02 → 0.024 (0.62) | 0 | yes |
| 42 | gen_6373 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · ATR trail 3x … | 0.62 | 4 | 0.62 | 100% | atr_trail 3 → 2.5 (0.61) | 0 | yes |
| 43 | gen_6376 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · ATR risk 2% · time stop … | 0.62 | 10 | 0.63 | 100% | time_stop 63 → 38 (0.61) | 0 | yes |
| 44 | gen_6318 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ … | 0.62 | 10 | 0.60 | 98% | time_stop 63 → 38 (0.57) | 0 | yes |
| 45 | gen_6361 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · vol target 20% · ATR tra… | 0.62 | 8 | 0.62 | 100% | filter_sma 50 → 30 (0.57) | 0 | yes |
| 46 | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · profit-take … | 0.62 | 12 | 0.61 | 99% | entry_window 20 → 12 (0.55) | 0 | yes |
| 47 | gen_6527 | Vortex(14) VI+ over VI- · VIX below VIX3M · vol target 10% · profit-take 15% th… | 0.62 | 8 | 0.61 | 99% | entry_window 14 → 11 (0.59) | 0 | yes |
| 48 | gen_6571 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ … | 0.62 | 6 | 0.60 | 98% | entry_window 14 → 17 (0.58) | 0 | yes |
| 49 | gen_6262 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · ATR trail 3x · 3… | 0.62 | 8 | 0.61 | 100% | entry_window 10 → 6 (0.59) | 0 | yes |
| 50 | gen_6552 | Vortex(14) VI+ over VI- · HYG/IEF above 50d SMA · vol target 20% · profit-take … | 0.62 | 12 | 0.61 | 100% | entry_window 14 → 11 (0.60) | 0 | yes |

### By parameter and step (SYNTHETIC scenarios)

Each neighbour's OOS Sharpe over its survivor's own, pooled over survivors.

| parameter | step | neighbours | median keep | lowest keep | below 75% | blow-ups |
|---|---|---:|---:|---:|---:|---:|
| atr_risk | x0.8 | 16 | 99% | 98% | 0 | 0 |
| atr_risk | x1.2 | 16 | 100% | 98% | 0 | 0 |
| atr_trail | 2.5 | 30 | 100% | 90% | 0 | 0 |
| atr_trail | 3.5 | 30 | 100% | 95% | 0 | 0 |
| dd_floor | 20% | 2 | 97% | 95% | 0 | 0 |
| dd_floor | 30% | 2 | 100% | 100% | 0 | 0 |
| entry_window | x0.6 | 27 | 98% | 90% | 0 | 0 |
| entry_window | x0.8 | 27 | 97% | 94% | 0 | 0 |
| entry_window | x1.2 | 27 | 98% | 90% | 0 | 0 |
| entry_window | x1.4 | 27 | 96% | 86% | 0 | 0 |
| exit_window | x0.6 | 3 | 93% | 93% | 0 | 0 |
| exit_window | x0.8 | 3 | 97% | 96% | 0 | 0 |
| exit_window | x1.2 | 3 | 96% | 95% | 0 | 0 |
| exit_window | x1.4 | 3 | 100% | 94% | 0 | 0 |
| filter_sma | x0.6 | 17 | 99% | 90% | 0 | 0 |
| filter_sma | x0.8 | 17 | 100% | 96% | 0 | 0 |
| filter_sma | x1.2 | 17 | 102% | 99% | 0 | 0 |
| filter_sma | x1.4 | 17 | 102% | 92% | 0 | 0 |
| lookback | x0.6 | 11 | 101% | 97% | 0 | 0 |
| lookback | x0.8 | 11 | 102% | 97% | 0 | 0 |
| lookback | x1.2 | 11 | 99% | 96% | 0 | 0 |
| lookback | x1.4 | 11 | 96% | 91% | 0 | 0 |
| sma_fast | x0.6 | 5 | 98% | 95% | 0 | 0 |
| sma_fast | x0.8 | 1 | 96% | 96% | 0 | 0 |
| sma_fast | x1.2 | 1 | 102% | 102% | 0 | 0 |
| sma_fast | x1.4 | 5 | 100% | 96% | 0 | 0 |
| sma_slow | x0.6 | 5 | 99% | 95% | 0 | 0 |
| sma_slow | x0.8 | 5 | 101% | 97% | 0 | 0 |
| sma_slow | x1.2 | 5 | 97% | 93% | 0 | 0 |
| sma_slow | x1.4 | 5 | 94% | 86% | 0 | 0 |
| time_stop | x0.6 | 11 | 98% | 92% | 0 | 0 |
| time_stop | x0.8 | 11 | 99% | 96% | 0 | 0 |
| time_stop | x1.2 | 11 | 100% | 98% | 0 | 0 |
| time_stop | x1.4 | 11 | 101% | 99% | 0 | 0 |
| vol_target | x0.8 | 31 | 99% | 98% | 0 | 0 |
| vol_target | x1.2 | 31 | 100% | 97% | 0 | 0 |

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
| 1 | `gen-top-5` | blend |  | +6% | +4% | 0.34 | -37% | -24% | 0/50 | 32% | 8.7 y |
| 2 | `gen-family` | blend |  | +6% | +3% | 0.33 | -47% | -28% | 0/50 | 39% | 12.8 y |
| 3 | `gen-top-10` | blend |  | +5% | +3% | 0.33 | -33% | -21% | 0/50 | 24% | 9.3 y |
| 4 | `gen_4973` | survivor | yes | +5% | +3% | 0.26 | -51% | -34% | 0/50 | 54% | 12.9 y |
| 5 | `gen_5115` | survivor | yes | +6% | +3% | 0.32 | -52% | -29% | 0/50 | 46% | 15.4 y |
| 6 | `gen-shares` | blend |  | +5% | +3% | 0.33 | -29% | -18% | 0/50 | 15% | 12.3 y |
| 7 | `survivor-pool-top-30-equal-weight (Survivor pool (top 30, equal weight))` | template |  | +5% | +3% | 0.32 | -29% | -18% | 0/50 | 17% | 8.0 y |
| 8 | `crash-aware-capped (Crash-aware capped)` | template |  | +6% | +3% | 0.27 | -52% | -30% | 0/50 | 56% | 19.7 y |
| 9 | `gen_6552` | survivor | yes | +6% | +3% | 0.38 | -46% | -27% | 0/50 | 37% | 12.9 y |
| 10 | `gen-decorrelated` | blend |  | +5% | +3% | 0.31 | -27% | -20% | 0/50 | 16% | 8.0 y |
| 11 | `survivor-pool-concentrated-top-30-cap-2x (Survivor pool, concentrated (top 30, cap 2x))` | template |  | +5% | +3% | 0.29 | -42% | -26% | 0/50 | 36% | 11.0 y |
| 12 | `levered-survivor-pool-braked (Levered survivor pool (braked))` | template |  | +5% | +3% | 0.34 | -29% | -17% | 0/50 | 14% | 9.3 y |
| 13 | `gen-top-20` | blend |  | +5% | +3% | 0.33 | -29% | -18% | 0/50 | 16% | 9.3 y |
| 14 | `gen_6372` | survivor | yes | +6% | +3% | 0.30 | -50% | -32% | 0/50 | 41% | 11.7 y |
| 15 | `gen_6219` | survivor | yes | +4% | +3% | 0.33 | -36% | -16% | 0/50 | 14% | 14.3 y |
| 16 | `gen_5157` | survivor | yes | +5% | +3% | 0.36 | -49% | -29% | 0/50 | 37% | 14.0 y |
| 17 | `gen_4544` | survivor | yes | +5% | +3% | 0.33 | -40% | -19% | 0/50 | 19% | 11.4 y |
| 18 | `gen-vol25-brake` | blend |  | +5% | +3% | 0.30 | -51% | -37% | 0/50 | 63% | 19.5 y |
| 19 | `gen_6571` | survivor | yes | +4% | +3% | 0.32 | -33% | -17% | 0/50 | 14% | 12.8 y |
| 20 | `gen_6375` | survivor | yes | +5% | +3% | 0.33 | -30% | -20% | 0/50 | 19% | 14.6 y |
| 21 | `survivor-breadth-timed-spy-top-30 (Survivor breadth-timed SPY (top 30))` | template |  | +5% | +3% | 0.28 | -58% | -36% | 0/50 | 49% | 16.0 y |
| 22 | `gen-lev2-brake` | blend |  | +5% | +3% | 0.30 | -51% | -37% | 0/50 | 64% | 19.5 y |
| 23 | `gen_6416` | survivor | yes | +6% | +3% | 0.30 | -61% | -36% | 0/50 | 48% | 15.8 y |
| 24 | `gen_6529` | survivor | yes | +4% | +3% | 0.29 | -41% | -22% | 0/50 | 24% | 19.5 y |
| 25 | `gen_6361` | survivor | yes | +5% | +3% | 0.27 | -46% | -31% | 0/50 | 47% | 11.8 y |
| 26 | `gen_6265` | survivor | yes | +5% | +3% | 0.34 | -55% | -27% | 0/50 | 32% | 15.0 y |
| 27 | `gen_6726` | survivor | yes | +4% | +3% | 0.28 | -33% | -17% | 0/50 | 11% | 12.2 y |
| 28 | `gen-vol20` | blend |  | +5% | +3% | 0.26 | -55% | -38% | 0/50 | 61% | 19.5 y |
| 29 | `gen_4525` | survivor | yes | +6% | +3% | 0.35 | -47% | -29% | 0/50 | 40% | 19.3 y |
| 30 | `crash-aware-core-and-satellite-60-40 (Crash-aware core and satellite (60/40))` | template |  | +4% | +3% | 0.21 | -38% | -24% | 0/50 | 48% | 14.0 y |
| 31 | `gen_5112` | survivor | yes | +5% | +2% | 0.32 | -27% | -17% | 0/50 | 12% | 13.3 y |
| 32 | `gen_5113` | survivor | yes | +4% | +2% | 0.29 | -29% | -17% | 0/50 | 13% | 12.8 y |
| 33 | `gen_6515` | survivor | yes | +4% | +2% | 0.24 | -33% | -20% | 0/50 | 19% | 14.8 y |
| 34 | `gen_6528` | survivor | yes | +4% | +2% | 0.29 | -32% | -16% | 0/50 | 12% | 12.3 y |
| 35 | `gen_6245` | survivor | yes | +4% | +2% | 0.33 | -31% | -16% | 0/50 | 14% | 15.1 y |
| 36 | `crash-aware-leverage (Crash-aware leverage)` | template |  | +4% | +2% | 0.22 | -54% | -36% | 0/50 | 65% | 16.7 y |
| 37 | `gen_6262` | survivor | yes | +4% | +2% | 0.29 | -28% | -14% | 0/50 | 12% | 11.6 y |
| 38 | `gen_5160` | survivor | yes | +4% | +2% | 0.31 | -41% | -19% | 0/50 | 21% | 14.6 y |
| 39 | `gen_5125` | survivor | yes | +4% | +2% | 0.26 | -37% | -19% | 0/50 | 15% | 15.4 y |
| 40 | `guarded-core-and-satellite-60-40 (Guarded core and satellite (60/40))` | template |  | +6% | +2% | 0.25 | -65% | -38% | 0/50 | 76% | 18.8 y |
| 41 | `gen_6376` | survivor | yes | +4% | +2% | 0.31 | -28% | -17% | 0/50 | 12% | 11.0 y |
| 42 | `gen_6373` | survivor | yes | +5% | +2% | 0.29 | -47% | -30% | 0/50 | 40% | 13.5 y |
| 43 | `gen-lev2` | blend |  | +5% | +2% | 0.27 | -55% | -39% | 0/50 | 64% | 19.6 y |
| 44 | `gen_4501` | survivor | yes | +5% | +2% | 0.34 | -38% | -17% | 0/50 | 15% | 13.7 y |
| 45 | `generated-survivors-core-and-satellite-60-40 (Generated survivors core and satellite (60/40))` | template |  | +3% | +2% | 0.18 | -30% | -17% | 0/50 | 20% | 13.7 y |
| 46 | `gen_4982` | survivor | yes | +5% | +2% | 0.33 | -35% | -19% | 0/50 | 16% | 11.1 y |
| 47 | `gen_5154` | survivor | yes | +4% | +2% | 0.27 | -26% | -17% | 0/50 | 12% | 14.0 y |
| 48 | `gen_6203` | survivor | yes | +4% | +2% | 0.23 | -62% | -31% | 0/50 | 48% | 16.9 y |
| 49 | `slow-generated-survivors-core-and-satellite (Slow generated survivors core and satellite)` | template |  | +3% | +2% | 0.17 | -31% | -18% | 0/50 | 23% | 13.7 y |
| 50 | `gen_4957` | survivor | yes | +5% | +2% | 0.31 | -60% | -34% | 0/50 | 49% | 18.2 y |
| 51 | `gen_6218` | survivor | yes | +4% | +2% | 0.29 | -29% | -17% | 0/50 | 15% | 13.7 y |
| 52 | `gen_5135` | survivor | yes | +4% | +2% | 0.28 | -40% | -22% | 0/50 | 26% | 15.7 y |
| 53 | `gen_6561` | survivor | yes | +5% | +2% | 0.25 | -56% | -35% | 0/50 | 52% | 20.3 y |
| 54 | `gen-risk-off` | blend |  | +4% | +2% | 0.22 | -35% | -20% | 0/50 | 19% | 17.2 y |
| 55 | `gen_5111` | survivor | yes | +4% | +2% | 0.27 | -34% | -17% | 0/50 | 19% | 14.6 y |
| 56 | `gen_4526` | survivor | yes | +6% | +2% | 0.38 | -51% | -29% | 0/50 | 36% | 18.9 y |
| 57 | `gen_6527` | survivor | yes | +4% | +2% | 0.26 | -41% | -19% | 0/50 | 15% | 13.7 y |
| 58 | `gen_6246` | survivor | yes | +4% | +2% | 0.28 | -37% | -19% | 0/50 | 23% | 15.2 y |
| 59 | `gen-core-satellite` | blend |  | +3% | +2% | 0.16 | -32% | -17% | 0/50 | 15% | 13.2 y |
| 60 | `gen_5134` | survivor | yes | +4% | +2% | 0.24 | -38% | -16% | 0/50 | 12% | 14.6 y |
| 61 | `gen_4990` | survivor | yes | +4% | +2% | 0.24 | -46% | -21% | 0/50 | 25% | 20.3 y |
| 62 | `gen_3469` | survivor | yes | +4% | +2% | 0.27 | -41% | -19% | 0/50 | 16% | 14.7 y |
| 63 | `gen_4534` | survivor | yes | +5% | +2% | 0.23 | -63% | -37% | 0/50 | 46% | 20.5 y |
| 64 | `gen_6388` | survivor | yes | +4% | +2% | 0.18 | -36% | -22% | 0/50 | 30% | 17.3 y |
| 65 | `gen_6244` | survivor | yes | +4% | +1% | 0.30 | -34% | -16% | 0/50 | 8% | 14.8 y |
| 66 | `gen_5097` | survivor | yes | +4% | +1% | 0.22 | -58% | -35% | 0/50 | 52% | 20.2 y |
| 67 | `survivor-pool-with-spy-core-40-60 (Survivor pool with SPY core (40/60))` | template |  | +3% | +1% | 0.16 | -57% | -39% | 0/50 | 45% | 18.9 y |
| 68 | `gen_4207` | survivor | yes | +4% | +1% | 0.21 | -42% | -17% | 0/50 | 11% | 16.2 y |
| 69 | `gen_6706` | survivor | yes | +6% | +1% | 0.29 | -62% | -39% | 0/50 | 53% | 20.0 y |
| 70 | `gen_6681` | survivor | yes | +5% | +1% | 0.24 | -66% | -46% | 0/50 | 64% | 18.9 y |
| 71 | `gen_6318` | survivor | yes | +3% | +1% | 0.17 | -38% | -18% | 0/50 | 16% | 15.3 y |
| 72 | `gen_6205` | survivor | yes | +4% | +1% | 0.21 | -71% | -35% | 0/50 | 49% | 19.7 y |
| 73 | `guarded-aggressive (Guarded aggressive)` | template |  | +7% | +0% | 0.30 | -92% | -66% | 9/50 | 89% | 20.5 y |
| 74 | `gen_4178` | survivor | yes | +4% | +0% | 0.16 | -54% | -32% | 0/50 | 42% | 19.4 y |
| 75 | `capped-family-balanced (Capped family-balanced)` | template |  | +4% | +0% | 0.19 | -68% | -50% | 0/50 | 81% | 19.6 y |
| 76 | `survivor-pool-with-covered-call-core-40-60 (Survivor pool with covered-call core (40/60))` | template |  | +2% | +0% | 0.05 | -58% | -34% | 0/50 | 43% | 20.0 y |
| 77 | `survivor-pool-idle-cash-in-spy-trend-top-30 (Survivor pool, idle cash in SPY trend (top 30))` | template |  | +3% | +0% | 0.12 | -65% | -38% | 0/50 | 65% | 19.9 y |
| 78 | `core-and-satellite-60-40 (Core and satellite (60/40))` | template |  | +3% | -0% | 0.13 | -68% | -47% | 0/50 | 84% | 20.4 y |
| 79 | `risk-balanced-momentum (Risk-balanced momentum)` | template |  | +3% | -0% | 0.15 | -73% | -54% | 0/50 | 82% | 20.5 y |
| 80 | `family-balanced-aggressive (Family-balanced aggressive)` | template |  | +2% | -1% | 0.11 | -73% | -50% | 0/50 | 81% | 19.7 y |
| 81 | `slow-family-balanced-aggressive (Slow family-balanced aggressive)` | template |  | +2% | -1% | 0.09 | -71% | -48% | 0/50 | 82% | 18.8 y |
| 82 | `call-overwriter (Call overwriter)` | template |  | +2% | -1% | 0.06 | -63% | -46% | 0/50 | 85% | 20.3 y |
| 83 | `momentum-basket (Momentum basket)` | template |  | +4% | -1% | 0.20 | -88% | -59% | 5/50 | 87% | 20.5 y |
| 84 | `credit-confirmed-trend (Credit-confirmed trend)` | template |  | +3% | -2% | 0.14 | -80% | -56% | 3/50 | 85% | 20.2 y |
| 85 | `aggressive-with-diversified-risk-off (Aggressive with diversified risk-off)` | template |  | +3% | -2% | 0.18 | -91% | -72% | 19/50 | 91% | 20.0 y |
| 86 | `three-state-market-regime (Three-state market regime)` | template |  | +3% | -2% | 0.15 | -87% | -61% | 6/50 | 89% | 20.3 y |
| 87 | `slow-levered-trend-rider (Slow levered trend rider)` | template |  | +3% | -4% | 0.19 | -92% | -77% | 28/50 | 94% | 20.3 y |
| 88 | `hold-spy` | reference |  | +1% | -4% | 0.04 | -92% | -67% | 14/50 | 80% | 20.5 y |
| 89 | `hold-qqq` | reference |  | +0% | -4% | 0.03 | -94% | -72% | 21/50 | 84% | 20.5 y |
| 90 | `levered-trend-rider (Levered trend rider)` | template |  | +2% | -5% | 0.16 | -93% | -75% | 24/50 | 94% | 20.5 y |

Chart: `docs/lab/report/robust.svg` (left: own vs median neighbour OOS Sharpe with the 75% line; right: chained-path CAGR p10 vs worst drawdown).
