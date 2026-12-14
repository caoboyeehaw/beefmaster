# Survivor robustness on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. The 50 survivors were picked by their out-of-sample Sharpe on the 120 paths of part 1 (`bm-lab generate`'s full seeds), so part 1 is not out of sample for that choice: it asks whether nearby settings would have done as well. The chained paths of part 2 come from a new generator and seeds 5001-5050 that no earlier run used: the survivors were picked on other synthetic paths, so these paths are fresh for them (and for the blends and templates).

Command: `bm-lab generate --robust` (85 s)

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv`, best out-of-sample Sharpe first.
- **Neighbours**: each numeric parameter the rule's blocks read, nudged one at a time with the blocks fixed (`GenSpec::build_with`): entry windows (momentum lookback, SMA fast and slow, breakout and exit windows, the dips' uptrend SMA) and the filter's SMA (200 or 50 bars) and the time stop (63 or 5 bars) at x0.6, x0.8, x1.2 and x1.4, rounded to whole bars; the vol target and the ATR risk per trade (2%) at x0.8 and x1.2; the ATR trail at 2.5 and 3.5 (from 3); the drawdown floor at 20% and 30% (from 25%). The VIX filter, equal weight and the signal-flip exit have no number. 530 neighbours in all.
- **Neighbourhood paths**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each (120 paths), the paths `generate` scored its finalists on. Sharpe is the out-of-sample (second-half) Sharpe over the cash yield, averaged over paths, as in `survivors.csv`; the survivor itself is rerun through the same override path with no override (column `csv_oos_sharpe` holds what `survivors.csv` reported).
- **Stable**: the median neighbour keeps at least 75% of the survivor's own out-of-sample Sharpe, and no neighbour blows up (a path with a drawdown of 75% or more over its whole trading window).
- **Chained paths**: 50 seeds from 5001 (`chained_regimes`, the `stress` five-factor generator with a new phase list): after the usual 440-bar calm warm-up, 20 years (5040 bars) of regimes drawn at random, never the same twice in a row, each at its base length times [0.6, 1.6) and crash depths (log moves) times [0.75, 1.25); yields and the spread carry over from one regime to the next. Trading starts 126 bars before the warm-up ends, as in `stress`; every number is over the whole trading window.
  - `bull` (base 504 bars): market +7% to +15% a year at 12-16% vol; yields and the spread drift halfway back to 3.5% / 2.5% / 3.2%.
  - `chop` (base 380 bars): +10% / -9.1% swings (amplitude x depth factor) about every 95 bars at 20% vol, ending flat.
  - `slow_crash` (base 740 bars): 2008-like: rollover, decline, panic and final leg (about -57% x depth factor), yields down, bills to zero, spread to 17%, then a recovery.
  - `v_crash` (base 323 bars): 2020-like: melt-up, -34% (x depth) in about 23 bars at 85% vol, rebound and recovery, bills to zero.
  - `rates_shock` (base 505 bars): 2022-like: stocks -28% in three legs (x depth) while the 10-year rises 2.7 points and bills 4 to 5, then a recovery.
  - `tech_crash` (base 700 bars): tech run-up, tech factor -41% (x depth) while the market factor falls 10%, then a rotation.
- **Chained rows**: buy-and-hold SPY and QQQ, the 50 survivors alone, the 7 survivor blends of `blends.md` (same members; the decorrelated pick read from `blends.csv`), and the 16 allocator templates (`bm_blend::templates`); blends and templates run on the app's allocating-blend engine, as in `blends.md`. **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median over paths; **worst DD** the deepest drawdown of any path; a **blow-up** is a path with a drawdown of 75% or more; **under water** the share of bars 10% or more below the running peak (median over paths), and the **longest wait** for a new high (the longest stretch below the running peak, any depth) on any path.

## Summary (SYNTHETIC scenarios)

- **50 of 50 survivors are stable** (median neighbour keeps at least 75% of the own OOS Sharpe, no neighbour blows up). 0 fail the 75% test; 0 have a neighbour that blows up.
- Median neighbour over own OOS Sharpe across survivors: median 99%, lowest 92%, highest 102%.
- Self-check: the survivors rerun through the override path with no override match `survivors.csv` (largest OOS Sharpe difference 0.0000).
- The single worst neighbour: `gen_0067` with lookback 63 → 88 keeps 72% of its own OOS Sharpe (0.36 vs 0.51); the largest one-parameter moves (x0.6 / x1.4 windows) cost most, as the table by parameter shows.
- The chained mix is harsh: 4 of the 6 regimes are crashes or shocks and regimes are drawn evenly, so hold SPY's median CAGR over 20 years is +1% with 14 of 50 paths below a 75% drawdown at some point. Read the chained numbers against SPY and QQQ on the same paths, not against history.
- Chained paths, reference: `hold-spy` CAGR median +1% / p10 -4%, Sharpe 0.03, worst DD -93%, 14 blow-ups.
- Chained paths, reference: `hold-qqq` CAGR median -0% / p10 -4%, Sharpe 0.04, worst DD -94%, 16 blow-ups.
- Chained paths, best survivor by CAGR p10: `gen_0031` CAGR median +6% / p10 +4%, Sharpe 0.37, worst DD -43%, 0 blow-ups.
- Chained paths, best blend by CAGR p10: `gen-top-5` CAGR median +6% / p10 +4%, Sharpe 0.40, worst DD -43%, 0 blow-ups.
- Chained paths, best template by CAGR p10: `generated-survivors-core-and-satellite-60-40` CAGR median +2% / p10 +1%, Sharpe 0.10, worst DD -33%, 0 blow-ups.
- Against hold SPY on the chained paths, 50 survivors: 50 have a higher CAGR p10, 50 a higher median CAGR, 50 a higher median Sharpe, 50 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 7 blends: 7 have a higher CAGR p10, 7 a higher median CAGR, 7 a higher median Sharpe, 7 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 16 templates: 8 have a higher CAGR p10, 7 a higher median CAGR, 7 a higher median Sharpe, 11 a shallower worst drawdown; 9 blew up on some path.
- Every survivor passes the stability test, so the chained paths cannot compare stable with unstable survivors; the survivors' median CAGR p10 there is +2%.

## Parameter neighbourhood (SYNTHETIC scenarios, 120 paths)

Own: the survivor's OOS Sharpe rerun here (`survivors.csv` in brackets when it differs by 0.005 or more). Keep: median neighbour over own. A rule reads entry · filter · sizing · exit · vehicle.

| # | id | rule | own OOS Sharpe | neighbours | median neighbour | keep | worst neighbour | neighbour blow-ups | stable |
|---:|---|---|---:|---:|---:|---:|---|---:|---|
| 1 | gen_0346 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.61 | 10 | 0.60 | 97% | sma_slow 100 → 140 (0.53) | 0 | yes |
| 2 | gen_2371 | SMA 20/100 cross · VIX below VIX3M · vol target 20% · profit-take 15% then trai… | 0.60 | 12 | 0.60 | 99% | sma_slow 100 → 140 (0.53) | 0 | yes |
| 3 | gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ… | 0.59 | 8 | 0.59 | 100% | lookback 63 → 88 (0.55) | 0 | yes |
| 4 | gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.59 | 6 | 0.59 | 100% | lookback 63 → 88 (0.53) | 0 | yes |
| 5 | gen_2261 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then… | 0.58 | 12 | 0.57 | 98% | lookback 63 → 88 (0.45) | 0 | yes |
| 6 | gen_0071 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) | 0.58 | 6 | 0.58 | 100% | lookback 63 → 88 (0.52) | 0 | yes |
| 7 | gen_0051 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) | 0.57 | 6 | 0.57 | 100% | lookback 63 → 88 (0.51) | 0 | yes |
| 8 | gen_0073 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQQ) | 0.57 | 10 | 0.56 | 98% | lookback 63 → 88 (0.49) | 0 | yes |
| 9 | gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x … | 0.57 | 8 | 0.57 | 99% | lookback 63 → 88 (0.48) | 0 | yes |
| 10 | gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 0.57 | 10 | 0.56 | 99% | lookback 63 → 88 (0.47) | 0 | yes |
| 11 | gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQQ shares | 0.57 | 10 | 0.56 | 98% | lookback 63 → 88 (0.50) | 0 | yes |
| 12 | gen_0055 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 0.57 | 14 | 0.55 | 98% | lookback 63 → 88 (0.46) | 0 | yes |
| 13 | gen_0053 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 0.57 | 10 | 0.57 | 100% | time_stop 63 → 38 (0.46) | 0 | yes |
| 14 | gen_0026 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 0.56 | 10 | 0.56 | 100% | time_stop 63 → 38 (0.46) | 0 | yes |
| 15 | gen_0027 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares | 0.56 | 8 | 0.55 | 99% | lookback 63 → 88 (0.50) | 0 | yes |
| 16 | gen_2251 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail… | 0.55 | 12 | 0.56 | 101% | lookback 63 → 88 (0.51) | 0 | yes |
| 17 | gen_2382 | SMA 20/100 cross · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% the… | 0.55 | 16 | 0.56 | 101% | sma_slow 100 → 120 (0.50) | 0 | yes |
| 18 | gen_0029 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 0.55 | 12 | 0.53 | 96% | lookback 63 → 88 (0.44) | 0 | yes |
| 19 | gen_1467 | MACD 12/26/9 trend · VIX below VIX3M · vol target 10% · profit-take 15% then tr… | 0.54 | 12 | 0.54 | 100% | sma_fast 12 → 7 (0.51) | 0 | yes |
| 20 | gen_1484 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% t… | 0.54 | 16 | 0.54 | 100% | filter_sma 50 → 30 (0.51) | 0 | yes |
| 21 | gen_0072 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · ATR trail 3x · 3x QQQ (TQQ… | 0.54 | 12 | 0.53 | 99% | lookback 63 → 88 (0.47) | 0 | yes |
| 22 | gen_0070 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · 3x QQQ (TQQQ) | 0.54 | 8 | 0.54 | 100% | lookback 63 → 88 (0.46) | 0 | yes |
| 23 | gen_2250 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail · 2x QQQ (Q… | 0.54 | 8 | 0.54 | 102% | lookback 63 → 88 (0.46) | 0 | yes |
| 24 | gen_1812 | Sector breadth 6 of 9 above 200d · SPY above 200d SMA · vol target 20% · profit… | 0.53 | 12 | 0.50 | 94% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 25 | gen_0020 | TSMOM 63d · no filter · ATR risk 2% · time stop · QQQ shares | 0.53 | 10 | 0.52 | 100% | lookback 63 → 88 (0.41) | 0 | yes |
| 26 | gen_0023 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · QQQ shares | 0.52 | 14 | 0.48 | 93% | lookback 63 → 88 (0.38) | 0 | yes |
| 27 | gen_1850 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.52 | 12 | 0.52 | 101% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 28 | gen_1814 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · ATR risk 2% · signal flip … | 0.51 | 6 | 0.51 | 99% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 29 | gen_1948 | TSMOM 63d · HYG/IEF above 50d SMA · ATR risk 2% · time stop · 2x QQQ (QLD) + co… | 0.51 | 14 | 0.50 | 97% | lookback 63 → 88 (0.40) | 0 | yes |
| 30 | gen_0045 | TSMOM 63d · no filter · vol target 10% · time stop · 2x QQQ (QLD) | 0.51 | 10 | 0.52 | 102% | lookback 63 → 88 (0.39) | 0 | yes |
| 31 | gen_0067 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · 3x QQQ (TQQQ) | 0.51 | 14 | 0.47 | 93% | lookback 63 → 88 (0.36) | 0 | yes |
| 32 | gen_0583 | Donchian 55/20 breakout · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (Q… | 0.51 | 14 | 0.48 | 96% | entry_window 55 → 77 (0.41) | 0 | yes |
| 33 | gen_2471 | Donchian 55/20 breakout · VIX below VIX3M · vol target 20% · profit-take 15% th… | 0.51 | 12 | 0.51 | 101% | entry_window 55 → 77 (0.41) | 0 | yes |
| 34 | gen_0060 | TSMOM 63d · VIX below VIX3M · vol target 10% · ATR trail 3x · 3x SPY (UPRO) | 0.50 | 8 | 0.49 | 97% | lookback 63 → 88 (0.40) | 0 | yes |
| 35 | gen_0599 | Donchian 55/20 breakout · VIX below VIX3M · vol target 10% · time stop · 3x QQQ… | 0.50 | 14 | 0.48 | 96% | entry_window 55 → 77 (0.41) | 0 | yes |
| 36 | gen_0041 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · ATR trail 3x · 2x SPY (SSO) | 0.50 | 8 | 0.49 | 98% | lookback 63 → 88 (0.39) | 0 | yes |
| 37 | gen_0009 | TSMOM 63d · VIX below VIX3M · equal weight · time stop · SPY shares | 0.49 | 8 | 0.49 | 99% | lookback 63 → 88 (0.37) | 0 | yes |
| 38 | gen_0341 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · QQQ shares | 0.49 | 18 | 0.49 | 100% | sma_slow 100 → 140 (0.39) | 0 | yes |
| 39 | gen_0912 | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.49 | 6 | 0.45 | 92% | lookback 126 → 101 (0.38) | 0 | yes |
| 40 | gen_1362 | TSMOM 63d accelerating · HYG/IEF above 50d SMA · vol target 20% · profit-take 1… | 0.48 | 12 | 0.46 | 96% | lookback 63 → 76 (0.42) | 0 | yes |
| 41 | gen_2632 | Dual momentum 126d vs IEF · VIX below VIX3M · vol target 20% · profit-take 15% … | 0.48 | 8 | 0.47 | 98% | lookback 126 → 101 (0.38) | 0 | yes |
| 42 | gen_1345 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-take 15% the… | 0.48 | 8 | 0.48 | 100% | lookback 63 → 76 (0.44) | 0 | yes |
| 43 | gen_1816 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target 20% · ATR… | 0.48 | 12 | 0.47 | 99% | uptrend_sma 200 → 280 (0.43) | 0 | yes |
| 44 | gen_2259 | TSMOM 63d · SPY above 200d SMA · vol target 10% · profit-take 15% then trail · … | 0.48 | 12 | 0.48 | 101% | filter_sma 200 → 280 (0.38) | 0 | yes |
| 45 | gen_0550 | Donchian 55/20 breakout · no filter · ATR risk 2% · time stop · QQQ shares | 0.48 | 14 | 0.47 | 98% | entry_window 55 → 77 (0.40) | 0 | yes |
| 46 | gen_1833 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% · profit-ta… | 0.47 | 8 | 0.48 | 101% | uptrend_sma 200 → 280 (0.43) | 0 | yes |
| 47 | gen_1802 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 20% · profit-ta… | 0.47 | 8 | 0.47 | 98% | uptrend_sma 200 → 280 (0.42) | 0 | yes |
| 48 | gen_0385 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · 3x QQQ (TQ… | 0.47 | 18 | 0.47 | 101% | sma_slow 100 → 140 (0.36) | 0 | yes |
| 49 | gen_1326 | TSMOM 63d accelerating · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shar… | 0.47 | 6 | 0.47 | 100% | lookback 63 → 76 (0.44) | 0 | yes |
| 50 | gen_1813 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% · drawdown … | 0.47 | 8 | 0.47 | 99% | uptrend_sma 200 → 280 (0.41) | 0 | yes |

### By parameter and step (SYNTHETIC scenarios)

Each neighbour's OOS Sharpe over its survivor's own, pooled over survivors.

| parameter | step | neighbours | median keep | lowest keep | below 75% | blow-ups |
|---|---|---:|---:|---:|---:|---:|
| atr_risk | x0.8 | 12 | 100% | 96% | 0 | 0 |
| atr_risk | x1.2 | 12 | 100% | 95% | 0 | 0 |
| atr_trail | 2.5 | 24 | 99% | 80% | 0 | 0 |
| atr_trail | 3.5 | 24 | 101% | 96% | 0 | 0 |
| dd_floor | 20% | 1 | 97% | 97% | 0 | 0 |
| dd_floor | 30% | 1 | 101% | 101% | 0 | 0 |
| entry_window | x0.6 | 4 | 115% | 111% | 0 | 0 |
| entry_window | x0.8 | 4 | 103% | 99% | 0 | 0 |
| entry_window | x1.2 | 4 | 86% | 85% | 0 | 0 |
| entry_window | x1.4 | 4 | 82% | 81% | 0 | 0 |
| exit_window | x0.6 | 4 | 86% | 86% | 0 | 0 |
| exit_window | x0.8 | 4 | 89% | 88% | 0 | 0 |
| exit_window | x1.2 | 4 | 105% | 103% | 0 | 0 |
| exit_window | x1.4 | 4 | 105% | 104% | 0 | 0 |
| filter_sma | x0.6 | 19 | 97% | 85% | 0 | 0 |
| filter_sma | x0.8 | 19 | 99% | 92% | 0 | 0 |
| filter_sma | x1.2 | 19 | 98% | 93% | 0 | 0 |
| filter_sma | x1.4 | 19 | 96% | 80% | 0 | 0 |
| lookback | x0.6 | 32 | 114% | 91% | 0 | 0 |
| lookback | x0.8 | 32 | 102% | 77% | 0 | 0 |
| lookback | x1.2 | 32 | 94% | 86% | 0 | 0 |
| lookback | x1.4 | 32 | 85% | 72% | 2 | 0 |
| sma_fast | x0.6 | 7 | 100% | 94% | 0 | 0 |
| sma_fast | x0.8 | 7 | 100% | 97% | 0 | 0 |
| sma_fast | x1.2 | 7 | 99% | 97% | 0 | 0 |
| sma_fast | x1.4 | 7 | 102% | 96% | 0 | 0 |
| sma_slow | x0.6 | 7 | 98% | 95% | 0 | 0 |
| sma_slow | x0.8 | 7 | 102% | 97% | 0 | 0 |
| sma_slow | x1.2 | 7 | 90% | 86% | 0 | 0 |
| sma_slow | x1.4 | 7 | 89% | 78% | 0 | 0 |
| time_stop | x0.6 | 16 | 84% | 81% | 0 | 0 |
| time_stop | x0.8 | 16 | 93% | 82% | 0 | 0 |
| time_stop | x1.2 | 16 | 102% | 94% | 0 | 0 |
| time_stop | x1.4 | 16 | 103% | 93% | 0 | 0 |
| uptrend_sma | x0.6 | 7 | 109% | 90% | 0 | 0 |
| uptrend_sma | x0.8 | 7 | 104% | 92% | 0 | 0 |
| uptrend_sma | x1.2 | 7 | 91% | 89% | 0 | 0 |
| uptrend_sma | x1.4 | 7 | 88% | 85% | 0 | 0 |
| vol_target | x0.8 | 36 | 100% | 98% | 0 | 0 |
| vol_target | x1.2 | 36 | 100% | 98% | 0 | 0 |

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
| 1 | `gen_0031` | survivor | yes | +6% | +4% | 0.37 | -43% | -28% | 0/50 | 42% | 11.6 y |
| 2 | `gen_0073` | survivor | yes | +7% | +4% | 0.36 | -49% | -32% | 0/50 | 57% | 11.8 y |
| 3 | `gen_2240` | survivor | yes | +6% | +4% | 0.37 | -50% | -28% | 0/50 | 39% | 12.9 y |
| 4 | `gen-top-5` | blend |  | +6% | +4% | 0.40 | -43% | -20% | 0/50 | 25% | 12.9 y |
| 5 | `gen-top-10` | blend |  | +5% | +4% | 0.38 | -39% | -18% | 0/50 | 17% | 12.9 y |
| 6 | `gen_2371` | survivor | yes | +6% | +4% | 0.37 | -52% | -29% | 0/50 | 39% | 13.0 y |
| 7 | `gen-top-20` | blend |  | +5% | +4% | 0.39 | -34% | -17% | 0/50 | 14% | 10.8 y |
| 8 | `gen_0071` | survivor | yes | +5% | +4% | 0.36 | -34% | -17% | 0/50 | 15% | 10.6 y |
| 9 | `gen_0028` | survivor | yes | +5% | +4% | 0.37 | -35% | -16% | 0/50 | 13% | 9.8 y |
| 10 | `gen_2261` | survivor | yes | +6% | +3% | 0.35 | -70% | -25% | 0/50 | 28% | 17.7 y |
| 11 | `gen-family` | blend |  | +5% | +3% | 0.41 | -28% | -14% | 0/50 | 8% | 8.9 y |
| 12 | `gen_0346` | survivor | yes | +5% | +3% | 0.35 | -32% | -17% | 0/50 | 14% | 13.2 y |
| 13 | `gen_0051` | survivor | yes | +5% | +3% | 0.35 | -35% | -16% | 0/50 | 12% | 11.0 y |
| 14 | `gen-decorrelated` | blend |  | +4% | +3% | 0.40 | -26% | -13% | 0/50 | 7% | 10.5 y |
| 15 | `gen_0027` | survivor | yes | +6% | +3% | 0.32 | -42% | -26% | 0/50 | 41% | 15.6 y |
| 16 | `gen_2382` | survivor | yes | +5% | +3% | 0.38 | -29% | -13% | 0/50 | 5% | 9.4 y |
| 17 | `gen_0072` | survivor | yes | +5% | +3% | 0.35 | -25% | -14% | 0/50 | 7% | 11.1 y |
| 18 | `gen_0912` | survivor | yes | +5% | +3% | 0.35 | -42% | -19% | 0/50 | 17% | 19.5 y |
| 19 | `gen_2632` | survivor | yes | +6% | +3% | 0.35 | -63% | -31% | 0/50 | 44% | 19.4 y |
| 20 | `gen_2251` | survivor | yes | +4% | +3% | 0.37 | -29% | -14% | 0/50 | 4% | 10.8 y |
| 21 | `gen_0055` | survivor | yes | +6% | +3% | 0.30 | -46% | -29% | 0/50 | 47% | 12.0 y |
| 22 | `gen_0026` | survivor | yes | +4% | +3% | 0.29 | -34% | -15% | 0/50 | 8% | 16.7 y |
| 23 | `gen_0053` | survivor | yes | +4% | +3% | 0.31 | -33% | -15% | 0/50 | 10% | 11.6 y |
| 24 | `gen_0069` | survivor | yes | +4% | +3% | 0.29 | -33% | -15% | 0/50 | 8% | 10.7 y |
| 25 | `gen_0070` | survivor | yes | +6% | +3% | 0.33 | -57% | -31% | 0/50 | 51% | 15.6 y |
| 26 | `gen_1814` | survivor | yes | +4% | +3% | 0.30 | -29% | -17% | 0/50 | 19% | 14.2 y |
| 27 | `gen_1850` | survivor | yes | +5% | +3% | 0.29 | -46% | -28% | 0/50 | 43% | 13.2 y |
| 28 | `gen_1813` | survivor | yes | +4% | +2% | 0.29 | -26% | -15% | 0/50 | 12% | 14.0 y |
| 29 | `gen_0029` | survivor | yes | +5% | +2% | 0.28 | -51% | -31% | 0/50 | 46% | 16.1 y |
| 30 | `gen_2250` | survivor | yes | +5% | +2% | 0.25 | -61% | -31% | 0/50 | 52% | 18.9 y |
| 31 | `gen_0067` | survivor | yes | +4% | +2% | 0.19 | -55% | -31% | 0/50 | 54% | 16.2 y |
| 32 | `gen_1948` | survivor | yes | +3% | +2% | 0.21 | -26% | -13% | 0/50 | 5% | 12.4 y |
| 33 | `gen_0023` | survivor | yes | +3% | +2% | 0.18 | -50% | -27% | 0/50 | 42% | 15.0 y |
| 34 | `gen_2255` | survivor | yes | +3% | +2% | 0.21 | -36% | -13% | 0/50 | 5% | 13.7 y |
| 35 | `gen_0020` | survivor | yes | +3% | +2% | 0.21 | -41% | -18% | 0/50 | 16% | 13.9 y |
| 36 | `gen_0045` | survivor | yes | +3% | +2% | 0.20 | -40% | -17% | 0/50 | 12% | 13.9 y |
| 37 | `gen_1484` | survivor | yes | +5% | +2% | 0.27 | -39% | -26% | 0/50 | 28% | 12.8 y |
| 38 | `gen_1362` | survivor | yes | +4% | +2% | 0.22 | -36% | -24% | 0/50 | 33% | 15.8 y |
| 39 | `gen_2259` | survivor | yes | +3% | +2% | 0.23 | -25% | -13% | 0/50 | 6% | 12.5 y |
| 40 | `gen_1816` | survivor | yes | +4% | +2% | 0.26 | -42% | -29% | 0/50 | 50% | 18.2 y |
| 41 | `gen_0041` | survivor | yes | +4% | +2% | 0.20 | -36% | -17% | 0/50 | 12% | 19.2 y |
| 42 | `gen_1326` | survivor | yes | +4% | +2% | 0.25 | -25% | -13% | 0/50 | 6% | 12.4 y |
| 43 | `gen_1833` | survivor | yes | +4% | +2% | 0.28 | -28% | -16% | 0/50 | 12% | 14.7 y |
| 44 | `gen_0583` | survivor | yes | +4% | +2% | 0.28 | -30% | -14% | 0/50 | 9% | 16.7 y |
| 45 | `gen_1802` | survivor | yes | +4% | +2% | 0.21 | -52% | -30% | 0/50 | 54% | 18.9 y |
| 46 | `gen_0550` | survivor | yes | +3% | +2% | 0.20 | -34% | -16% | 0/50 | 14% | 19.8 y |
| 47 | `gen_0599` | survivor | yes | +4% | +2% | 0.28 | -27% | -13% | 0/50 | 5% | 16.6 y |
| 48 | `gen_1467` | survivor | yes | +3% | +2% | 0.22 | -22% | -13% | 0/50 | 7% | 13.8 y |
| 49 | `gen_2471` | survivor | yes | +4% | +2% | 0.25 | -54% | -28% | 0/50 | 39% | 20.5 y |
| 50 | `gen-risk-off` | blend |  | +3% | +2% | 0.17 | -39% | -19% | 0/50 | 19% | 19.9 y |
| 51 | `gen_1345` | survivor | yes | +3% | +2% | 0.23 | -22% | -13% | 0/50 | 4% | 12.4 y |
| 52 | `gen_0341` | survivor | yes | +4% | +2% | 0.19 | -46% | -26% | 0/50 | 36% | 19.0 y |
| 53 | `gen_0060` | survivor | yes | +4% | +1% | 0.20 | -38% | -15% | 0/50 | 11% | 19.2 y |
| 54 | `gen_1812` | survivor | yes | +3% | +1% | 0.13 | -54% | -33% | 0/50 | 63% | 18.9 y |
| 55 | `gen-core-satellite` | blend |  | +2% | +1% | 0.09 | -32% | -20% | 0/50 | 28% | 15.5 y |
| 56 | `generated-survivors-core-and-satellite-60-40 (Generated survivors core and satellite (60/40))` | template |  | +2% | +1% | 0.10 | -33% | -19% | 0/50 | 27% | 14.3 y |
| 57 | `gen_0385` | survivor | yes | +4% | +1% | 0.22 | -50% | -28% | 0/50 | 44% | 20.4 y |
| 58 | `gen_0009` | survivor | yes | +4% | +1% | 0.23 | -50% | -32% | 0/50 | 43% | 16.4 y |
| 59 | `guarded-core-and-satellite-60-40 (Guarded core and satellite (60/40))` | template |  | +3% | +1% | 0.09 | -71% | -43% | 0/50 | 82% | 20.5 y |
| 60 | `crash-aware-core-and-satellite-60-40 (Crash-aware core and satellite (60/40))` | template |  | +2% | -0% | 0.03 | -46% | -31% | 0/50 | 67% | 19.3 y |
| 61 | `crash-aware-leverage (Crash-aware leverage)` | template |  | +2% | -0% | 0.07 | -65% | -42% | 0/50 | 75% | 20.4 y |
| 62 | `core-and-satellite-60-40 (Core and satellite (60/40))` | template |  | +2% | -1% | 0.05 | -75% | -52% | 0/50 | 88% | 20.3 y |
| 63 | `crash-aware-capped (Crash-aware capped)` | template |  | +1% | -2% | -0.04 | -68% | -40% | 0/50 | 76% | 20.4 y |
| 64 | `family-balanced-aggressive (Family-balanced aggressive)` | template |  | +1% | -3% | -0.00 | -76% | -56% | 1/50 | 86% | 19.8 y |
| 65 | `call-overwriter (Call overwriter)` | template |  | -1% | -3% | -0.13 | -74% | -56% | 0/50 | 91% | 20.3 y |
| 66 | `hold-spy` | reference |  | +1% | -4% | 0.03 | -93% | -68% | 14/50 | 80% | 20.5 y |
| 67 | `credit-confirmed-trend (Credit-confirmed trend)` | template |  | -0% | -4% | 0.01 | -85% | -64% | 10/50 | 91% | 20.5 y |
| 68 | `aggressive-with-diversified-risk-off (Aggressive with diversified risk-off)` | template |  | +1% | -4% | 0.15 | -93% | -75% | 25/50 | 93% | 20.0 y |
| 69 | `hold-qqq` | reference |  | -0% | -4% | 0.04 | -94% | -70% | 16/50 | 85% | 20.5 y |
| 70 | `levered-trend-rider (Levered trend rider)` | template |  | +0% | -6% | 0.11 | -94% | -78% | 31/50 | 95% | 20.5 y |
| 71 | `guarded-aggressive (Guarded aggressive)` | template |  | +1% | -6% | 0.11 | -94% | -73% | 21/50 | 94% | 20.5 y |
| 72 | `capped-family-balanced (Capped family-balanced)` | template |  | -4% | -6% | -0.20 | -88% | -69% | 16/50 | 94% | 20.5 y |
| 73 | `three-state-market-regime (Three-state market regime)` | template |  | -3% | -8% | -0.04 | -95% | -74% | 21/50 | 94% | 20.3 y |
| 74 | `momentum-basket (Momentum basket)` | template |  | -4% | -8% | -0.14 | -96% | -80% | 35/50 | 96% | 20.5 y |
| 75 | `risk-balanced-momentum (Risk-balanced momentum)` | template |  | -6% | -9% | -0.29 | -92% | -79% | 33/50 | 95% | 20.5 y |

Chart: `docs/lab/report/robust.svg` (left: own vs median neighbour OOS Sharpe with the 75% line; right: chained-path CAGR p10 vs worst drawdown).
