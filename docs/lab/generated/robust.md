# Survivor robustness on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. The 50 survivors were picked by their out-of-sample Sharpe on the 120 paths of part 1 (`bm-lab generate`'s full seeds), so part 1 is not out of sample for that choice: it asks whether nearby settings would have done as well. The chained paths of part 2 come from a new generator and seeds 5001-5050 that no earlier run used: the survivors were picked on other synthetic paths, so these paths are fresh for them (and for the blends and templates).

Command: `bm-lab generate --robust` (128 s)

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
- **Chained rows**: buy-and-hold SPY and QQQ, the 50 survivors alone, the 7 survivor blends of `blends.md` (same members; the decorrelated pick read from `blends.csv`), and the 19 allocator templates (`bm_blend::templates`); blends and templates run on the app's allocating-blend engine, as in `blends.md`. **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median over paths; **worst DD** the deepest drawdown of any path; a **blow-up** is a path with a drawdown of 75% or more; **under water** the share of bars 10% or more below the running peak (median over paths), and the **longest wait** for a new high (the longest stretch below the running peak, any depth) on any path.

## Summary (SYNTHETIC scenarios)

- **50 of 50 survivors are stable** (median neighbour keeps at least 75% of the own OOS Sharpe, no neighbour blows up). 0 fail the 75% test; 0 have a neighbour that blows up.
- Median neighbour over own OOS Sharpe across survivors: median 100%, lowest 91%, highest 102%.
- Self-check: the survivors rerun through the override path with no override match `survivors.csv` (largest OOS Sharpe difference 0.0000).
- The single worst neighbour: `gen_0067` with lookback 63 → 88 keeps 72% of its own OOS Sharpe (0.36 vs 0.51); the largest one-parameter moves (x0.6 / x1.4 windows) cost most, as the table by parameter shows.
- The chained mix is harsh: 4 of the 6 regimes are crashes or shocks and regimes are drawn evenly, so hold SPY's median CAGR over 20 years is +1% with 14 of 50 paths below a 75% drawdown at some point. Read the chained numbers against SPY and QQQ on the same paths, not against history.
- Chained paths, reference: `hold-spy` CAGR median +1% / p10 -4%, Sharpe 0.03, worst DD -93%, 14 blow-ups.
- Chained paths, reference: `hold-qqq` CAGR median -0% / p10 -4%, Sharpe 0.04, worst DD -94%, 16 blow-ups.
- Chained paths, best survivor by CAGR p10: `gen_2240` CAGR median +6% / p10 +4%, Sharpe 0.37, worst DD -50%, 0 blow-ups.
- Chained paths, best blend by CAGR p10: `gen-top-5` CAGR median +5% / p10 +3%, Sharpe 0.35, worst DD -30%, 0 blow-ups.
- Chained paths, best template by CAGR p10: `generated-survivors-core-and-satellite-60-40` CAGR median +2% / p10 +1%, Sharpe 0.10, worst DD -33%, 0 blow-ups.
- Against hold SPY on the chained paths, 50 survivors: 50 have a higher CAGR p10, 50 a higher median CAGR, 50 a higher median Sharpe, 50 a shallower worst drawdown; 1 blew up on some path.
- Against hold SPY on the chained paths, 7 blends: 7 have a higher CAGR p10, 7 a higher median CAGR, 6 a higher median Sharpe, 7 a shallower worst drawdown; 0 blew up on some path.
- Against hold SPY on the chained paths, 19 templates: 10 have a higher CAGR p10, 8 a higher median CAGR, 9 a higher median Sharpe, 13 a shallower worst drawdown; 10 blew up on some path.
- Every survivor passes the stability test, so the chained paths cannot compare stable with unstable survivors; the survivors' median CAGR p10 there is +2%.

## Parameter neighbourhood (SYNTHETIC scenarios, 120 paths)

Own: the survivor's OOS Sharpe rerun here (`survivors.csv` in brackets when it differs by 0.005 or more). Keep: median neighbour over own. A rule reads entry · filter · sizing · exit · vehicle.

| # | id | rule | own OOS Sharpe | neighbours | median neighbour | keep | worst neighbour | neighbour blow-ups | stable |
|---:|---|---|---:|---:|---:|---:|---|---:|---|
| 1 | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take… | 0.65 | 16 | 0.64 | 99% | sma_fast 12 → 7 (0.59) | 0 | yes |
| 2 | gen_2700 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly c… | 0.60 | 6 | 0.59 | 100% | lookback 63 → 88 (0.54) | 0 | yes |
| 3 | gen_2240 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ… | 0.59 | 8 | 0.59 | 100% | lookback 63 → 88 (0.55) | 0 | yes |
| 4 | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trai… | 0.59 | 12 | 0.59 | 100% | lookback 126 → 101 (0.54) | 0 | yes |
| 5 | gen_0028 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares | 0.59 | 6 | 0.59 | 100% | lookback 63 → 88 (0.53) | 0 | yes |
| 6 | gen_2714 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) · check ev… | 0.58 | 10 | 0.58 | 100% | time_stop 63 → 38 (0.48) | 0 | yes |
| 7 | gen_2725 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQQ) · weekl… | 0.57 | 6 | 0.57 | 99% | lookback 63 → 88 (0.52) | 0 | yes |
| 8 | gen_3485 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 20% · profit-take… | 0.57 | 16 | 0.57 | 100% | filter_sma 252 → 353 (0.53) | 0 | yes |
| 9 | gen_2255 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x … | 0.57 | 8 | 0.57 | 99% | lookback 63 → 88 (0.48) | 0 | yes |
| 10 | gen_3487 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-take 15% t… | 0.57 | 16 | 0.56 | 99% | sma_fast 12 → 17 (0.53) | 0 | yes |
| 11 | gen_0069 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQQQ) | 0.57 | 10 | 0.56 | 99% | lookback 63 → 88 (0.47) | 0 | yes |
| 12 | gen_2698 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares · weekly … | 0.57 | 10 | 0.56 | 99% | time_stop 63 → 38 (0.45) | 0 | yes |
| 13 | gen_3404 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-take 15% the… | 0.57 | 8 | 0.57 | 101% | lookback 63 → 76 (0.48) | 0 | yes |
| 14 | gen_0055 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x QQQ (QLD) | 0.57 | 14 | 0.55 | 98% | lookback 63 → 88 (0.46) | 0 | yes |
| 15 | gen_3488 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · drawdown fl… | 0.57 | 16 | 0.56 | 98% | sma_fast 12 → 7 (0.52) | 0 | yes |
| 16 | gen_0053 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) | 0.57 | 10 | 0.57 | 100% | time_stop 63 → 38 (0.46) | 0 | yes |
| 17 | gen_3460 | MACD 12/26/9 trend · VIX below VIX3M · equal weight · time stop · SPY shares · … | 0.56 | 12 | 0.57 | 101% | time_stop 63 → 38 (0.54) | 0 | yes |
| 18 | gen_0026 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares | 0.56 | 10 | 0.56 | 100% | time_stop 63 → 38 (0.46) | 0 | yes |
| 19 | gen_3506 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% t… | 0.56 | 16 | 0.56 | 101% | sma_fast 12 → 7 (0.49) | 0 | yes |
| 20 | gen_0027 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares | 0.56 | 8 | 0.55 | 99% | lookback 63 → 88 (0.50) | 0 | yes |
| 21 | gen_2251 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail… | 0.55 | 12 | 0.56 | 101% | lookback 63 → 88 (0.51) | 0 | yes |
| 22 | gen_3393 | TSMOM 63d accelerating · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shar… | 0.55 | 6 | 0.55 | 100% | lookback 63 → 76 (0.51) | 0 | yes |
| 23 | gen_0029 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 0.55 | 12 | 0.53 | 96% | lookback 63 → 88 (0.44) | 0 | yes |
| 24 | gen_3513 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · drawdown floor 25… | 0.54 | 16 | 0.54 | 100% | sma_fast 12 → 7 (0.47) | 0 | yes |
| 25 | gen_3949 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail · 2x QQQ (Q… | 0.54 | 8 | 0.54 | 101% | lookback 63 → 88 (0.44) | 0 | yes |
| 26 | gen_2250 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail · 2x QQQ (Q… | 0.54 | 8 | 0.54 | 102% | lookback 63 → 88 (0.46) | 0 | yes |
| 27 | gen_1812 | Sector breadth 6 of 9 above 200d · SPY above 200d SMA · vol target 20% · profit… | 0.53 | 12 | 0.50 | 94% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 28 | gen_3478 | MACD 12/26/9 trend · no filter · ATR risk 2% · signal flip · 2x QQQ (QLD) · wee… | 0.53 | 10 | 0.52 | 99% | sma_fast 12 → 10 (0.48) | 0 | yes |
| 29 | gen_3955 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then… | 0.53 | 12 | 0.53 | 100% | lookback 63 → 88 (0.42) | 0 | yes |
| 30 | gen_2699 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ shares · chec… | 0.52 | 8 | 0.52 | 99% | lookback 63 → 76 (0.45) | 0 | yes |
| 31 | gen_0023 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · QQQ shares | 0.52 | 14 | 0.48 | 93% | lookback 63 → 88 (0.38) | 0 | yes |
| 32 | gen_3392 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · drawdown floor 25% … | 0.52 | 8 | 0.50 | 98% | lookback 63 → 88 (0.42) | 0 | yes |
| 33 | gen_3468 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · ATR trail 3x · QQ… | 0.51 | 16 | 0.51 | 100% | sma_fast 12 → 17 (0.48) | 0 | yes |
| 34 | gen_2778 | TSMOM 126d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (QLD) · we… | 0.51 | 6 | 0.52 | 101% | lookback 126 → 101 (0.49) | 0 | yes |
| 35 | gen_1814 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · ATR risk 2% · signal flip … | 0.51 | 6 | 0.51 | 99% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 36 | gen_3512 | MACD 12/26/9 trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) +… | 0.51 | 14 | 0.50 | 98% | sma_slow 26 → 16 (0.47) | 0 | yes |
| 37 | gen_0067 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · 3x QQQ (TQQQ) | 0.51 | 14 | 0.47 | 93% | lookback 63 → 88 (0.36) | 0 | yes |
| 38 | gen_3947 | TSMOM 63d · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then… | 0.50 | 12 | 0.49 | 97% | lookback 63 → 88 (0.38) | 0 | yes |
| 39 | gen_3144 | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.50 | 6 | 0.46 | 91% | lookback 126 → 101 (0.38) | 0 | yes |
| 40 | gen_2790 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x QQQ (TQQ… | 0.50 | 10 | 0.50 | 100% | lookback 126 → 101 (0.45) | 0 | yes |
| 41 | gen_2763 | TSMOM 126d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly … | 0.49 | 6 | 0.49 | 100% | lookback 126 → 101 (0.46) | 0 | yes |
| 42 | gen_3505 | MACD 12/26/9 trend · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ + co… | 0.49 | 12 | 0.48 | 97% | sma_slow 26 → 16 (0.45) | 0 | yes |
| 43 | gen_2759 | TSMOM 126d · no filter · ATR risk 2% · time stop · QQQ shares · weekly check + … | 0.49 | 10 | 0.50 | 102% | time_stop 63 → 50 (0.44) | 0 | yes |
| 44 | gen_3390 | TSMOM 63d accelerating · no filter · vol target 10% · ATR trail 3x · QQQ shares… | 0.49 | 8 | 0.48 | 98% | lookback 63 → 76 (0.41) | 0 | yes |
| 45 | gen_3685 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · ATR risk 2% · signal flip … | 0.49 | 6 | 0.49 | 101% | uptrend_sma 200 → 280 (0.45) | 0 | yes |
| 46 | gen_0341 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · QQQ shares | 0.49 | 18 | 0.49 | 100% | sma_slow 100 → 140 (0.39) | 0 | yes |
| 47 | gen_3967 | TSMOM 126d · no filter · vol target 20% · profit-take 15% then trail · QQQ shar… | 0.49 | 8 | 0.49 | 101% | lookback 126 → 101 (0.44) | 0 | yes |
| 48 | gen_4048 | SMA 50/200 cross · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% the… | 0.49 | 16 | 0.49 | 101% | sma_slow 200 → 280 (0.47) | 0 | yes |
| 49 | gen_0912 | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · QQQ s… | 0.49 | 6 | 0.45 | 92% | lookback 126 → 101 (0.38) | 0 | yes |
| 50 | gen_3510 | MACD 12/26/9 trend · no filter · vol target 10% · drawdown floor 25% · 2x QQQ (… | 0.48 | 12 | 0.47 | 98% | sma_fast 12 → 7 (0.38) | 0 | yes |

### By parameter and step (SYNTHETIC scenarios)

Each neighbour's OOS Sharpe over its survivor's own, pooled over survivors.

| parameter | step | neighbours | median keep | lowest keep | below 75% | blow-ups |
|---|---|---:|---:|---:|---:|---:|
| atr_risk | x0.8 | 14 | 99% | 96% | 0 | 0 |
| atr_risk | x1.2 | 14 | 100% | 98% | 0 | 0 |
| atr_trail | 2.5 | 21 | 100% | 90% | 0 | 0 |
| atr_trail | 3.5 | 21 | 101% | 94% | 0 | 0 |
| dd_floor | 20% | 4 | 98% | 98% | 0 | 0 |
| dd_floor | 30% | 4 | 101% | 100% | 0 | 0 |
| filter_sma | x0.6 | 19 | 98% | 88% | 0 | 0 |
| filter_sma | x0.8 | 19 | 99% | 92% | 0 | 0 |
| filter_sma | x1.2 | 19 | 100% | 96% | 0 | 0 |
| filter_sma | x1.4 | 19 | 97% | 86% | 0 | 0 |
| lookback | x0.6 | 33 | 111% | 89% | 0 | 0 |
| lookback | x0.8 | 33 | 101% | 76% | 0 | 0 |
| lookback | x1.2 | 33 | 94% | 79% | 0 | 0 |
| lookback | x1.4 | 33 | 88% | 72% | 3 | 0 |
| sma_fast | x0.6 | 14 | 95% | 79% | 0 | 0 |
| sma_fast | x0.8 | 14 | 96% | 89% | 0 | 0 |
| sma_fast | x1.2 | 14 | 98% | 95% | 0 | 0 |
| sma_fast | x1.4 | 14 | 100% | 92% | 0 | 0 |
| sma_slow | x0.6 | 14 | 95% | 84% | 0 | 0 |
| sma_slow | x0.8 | 14 | 96% | 90% | 0 | 0 |
| sma_slow | x1.2 | 14 | 101% | 87% | 0 | 0 |
| sma_slow | x1.4 | 14 | 100% | 79% | 0 | 0 |
| time_stop | x0.6 | 13 | 83% | 80% | 0 | 0 |
| time_stop | x0.8 | 13 | 93% | 83% | 0 | 0 |
| time_stop | x1.2 | 13 | 101% | 100% | 0 | 0 |
| time_stop | x1.4 | 13 | 104% | 93% | 0 | 0 |
| uptrend_sma | x0.6 | 3 | 109% | 90% | 0 | 0 |
| uptrend_sma | x0.8 | 3 | 106% | 92% | 0 | 0 |
| uptrend_sma | x1.2 | 3 | 92% | 91% | 0 | 0 |
| uptrend_sma | x1.4 | 3 | 88% | 85% | 0 | 0 |
| vol_target | x0.8 | 34 | 100% | 96% | 0 | 0 |
| vol_target | x1.2 | 34 | 100% | 98% | 0 | 0 |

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
| 1 | `gen_2240` | survivor | yes | +6% | +4% | 0.37 | -50% | -28% | 0/50 | 39% | 12.9 y |
| 2 | `gen_0028` | survivor | yes | +5% | +4% | 0.37 | -35% | -16% | 0/50 | 13% | 9.8 y |
| 3 | `gen_0027` | survivor | yes | +6% | +3% | 0.32 | -42% | -26% | 0/50 | 41% | 15.6 y |
| 4 | `gen_0912` | survivor | yes | +5% | +3% | 0.35 | -42% | -19% | 0/50 | 17% | 19.5 y |
| 5 | `gen-top-5` | blend |  | +5% | +3% | 0.35 | -30% | -16% | 0/50 | 10% | 9.3 y |
| 6 | `gen_2251` | survivor | yes | +4% | +3% | 0.37 | -29% | -14% | 0/50 | 4% | 10.8 y |
| 7 | `gen_3144` | survivor | yes | +5% | +3% | 0.35 | -44% | -19% | 0/50 | 18% | 19.5 y |
| 8 | `gen-family` | blend |  | +4% | +3% | 0.36 | -30% | -14% | 0/50 | 8% | 12.3 y |
| 9 | `gen_2725` | survivor | yes | +5% | +3% | 0.30 | -33% | -19% | 0/50 | 21% | 16.5 y |
| 10 | `gen_0055` | survivor | yes | +6% | +3% | 0.30 | -46% | -29% | 0/50 | 47% | 12.0 y |
| 11 | `gen_0026` | survivor | yes | +4% | +3% | 0.29 | -34% | -15% | 0/50 | 8% | 16.7 y |
| 12 | `gen-top-20` | blend |  | +4% | +3% | 0.32 | -28% | -15% | 0/50 | 8% | 10.9 y |
| 13 | `gen_0053` | survivor | yes | +4% | +3% | 0.31 | -33% | -15% | 0/50 | 10% | 11.6 y |
| 14 | `gen_0069` | survivor | yes | +4% | +3% | 0.29 | -33% | -15% | 0/50 | 8% | 10.7 y |
| 15 | `gen-top-10` | blend |  | +4% | +3% | 0.33 | -29% | -15% | 0/50 | 9% | 11.3 y |
| 16 | `gen_1814` | survivor | yes | +4% | +3% | 0.30 | -29% | -17% | 0/50 | 19% | 14.2 y |
| 17 | `gen-decorrelated` | blend |  | +4% | +3% | 0.29 | -23% | -12% | 0/50 | 3% | 9.1 y |
| 18 | `gen_2763` | survivor | yes | +4% | +3% | 0.26 | -31% | -18% | 0/50 | 22% | 13.2 y |
| 19 | `gen_3969` | survivor | yes | +4% | +3% | 0.27 | -33% | -18% | 0/50 | 17% | 15.7 y |
| 20 | `gen_2699` | survivor | yes | +5% | +2% | 0.25 | -52% | -26% | 0/50 | 41% | 16.0 y |
| 21 | `gen_2698` | survivor | yes | +4% | +2% | 0.31 | -31% | -15% | 0/50 | 8% | 10.4 y |
| 22 | `gen_4048` | survivor | yes | +4% | +2% | 0.29 | -33% | -17% | 0/50 | 12% | 12.3 y |
| 23 | `gen_2790` | survivor | yes | +5% | +2% | 0.26 | -58% | -37% | 0/50 | 63% | 16.0 y |
| 24 | `gen_0029` | survivor | yes | +5% | +2% | 0.28 | -51% | -31% | 0/50 | 46% | 16.1 y |
| 25 | `gen_2700` | survivor | yes | +4% | +2% | 0.30 | -36% | -21% | 0/50 | 22% | 13.2 y |
| 26 | `gen_2778` | survivor | yes | +4% | +2% | 0.25 | -32% | -19% | 0/50 | 22% | 13.1 y |
| 27 | `gen_2250` | survivor | yes | +5% | +2% | 0.25 | -61% | -31% | 0/50 | 52% | 18.9 y |
| 28 | `gen_3955` | survivor | yes | +5% | +2% | 0.23 | -48% | -27% | 0/50 | 36% | 19.0 y |
| 29 | `gen_3685` | survivor | yes | +4% | +2% | 0.27 | -36% | -19% | 0/50 | 23% | 14.0 y |
| 30 | `gen_0067` | survivor | yes | +4% | +2% | 0.19 | -55% | -31% | 0/50 | 54% | 16.2 y |
| 31 | `gen_0023` | survivor | yes | +3% | +2% | 0.18 | -50% | -27% | 0/50 | 42% | 15.0 y |
| 32 | `gen_2255` | survivor | yes | +3% | +2% | 0.21 | -36% | -13% | 0/50 | 5% | 13.7 y |
| 33 | `gen_3468` | survivor | yes | +4% | +2% | 0.24 | -55% | -26% | 0/50 | 33% | 20.0 y |
| 34 | `gen_2714` | survivor | yes | +4% | +2% | 0.21 | -34% | -19% | 0/50 | 17% | 15.0 y |
| 35 | `gen_3469` | survivor | yes | +4% | +2% | 0.26 | -35% | -19% | 0/50 | 16% | 14.3 y |
| 36 | `gen_3488` | survivor | yes | +4% | +2% | 0.24 | -31% | -17% | 0/50 | 18% | 15.0 y |
| 37 | `gen_0341` | survivor | yes | +4% | +2% | 0.19 | -46% | -26% | 0/50 | 36% | 19.0 y |
| 38 | `gen_1812` | survivor | yes | +3% | +1% | 0.13 | -54% | -33% | 0/50 | 63% | 18.9 y |
| 39 | `gen_3949` | survivor | yes | +4% | +1% | 0.22 | -57% | -36% | 0/50 | 54% | 16.1 y |
| 40 | `gen_3487` | survivor | yes | +4% | +1% | 0.18 | -81% | -30% | 1/50 | 36% | 18.0 y |
| 41 | `gen_3390` | survivor | yes | +3% | +1% | 0.17 | -28% | -17% | 0/50 | 11% | 15.6 y |
| 42 | `gen_3393` | survivor | yes | +3% | +1% | 0.17 | -33% | -20% | 0/50 | 22% | 16.2 y |
| 43 | `gen_3404` | survivor | yes | +3% | +1% | 0.15 | -31% | -19% | 0/50 | 16% | 16.1 y |
| 44 | `gen-risk-off` | blend |  | +3% | +1% | 0.12 | -35% | -18% | 0/50 | 15% | 19.9 y |
| 45 | `gen_2759` | survivor | yes | +3% | +1% | 0.11 | -30% | -18% | 0/50 | 21% | 19.1 y |
| 46 | `generated-survivors-core-and-satellite-60-40 (Generated survivors core and satellite (60/40))` | template |  | +2% | +1% | 0.10 | -33% | -19% | 0/50 | 27% | 14.3 y |
| 47 | `gen_3485` | survivor | yes | +4% | +1% | 0.21 | -57% | -36% | 0/50 | 45% | 19.5 y |
| 48 | `gen_3512` | survivor | yes | +3% | +1% | 0.10 | -49% | -18% | 0/50 | 16% | 17.2 y |
| 49 | `slow-generated-survivors-core-and-satellite (Slow generated survivors core and satellite)` | template |  | +2% | +1% | 0.09 | -33% | -21% | 0/50 | 31% | 13.2 y |
| 50 | `gen_3392` | survivor | yes | +3% | +1% | 0.12 | -39% | -15% | 0/50 | 13% | 15.6 y |
| 51 | `gen_3947` | survivor | yes | +3% | +1% | 0.14 | -34% | -19% | 0/50 | 17% | 14.2 y |
| 52 | `gen_3505` | survivor | yes | +3% | +1% | 0.15 | -53% | -24% | 0/50 | 31% | 19.0 y |
| 53 | `gen_3478` | survivor | yes | +3% | +1% | 0.15 | -45% | -24% | 0/50 | 28% | 18.2 y |
| 54 | `gen_3967` | survivor | yes | +3% | +1% | 0.17 | -53% | -36% | 0/50 | 66% | 19.9 y |
| 55 | `gen_3506` | survivor | yes | +3% | +1% | 0.10 | -34% | -16% | 0/50 | 9% | 16.6 y |
| 56 | `guarded-core-and-satellite-60-40 (Guarded core and satellite (60/40))` | template |  | +3% | +1% | 0.09 | -71% | -43% | 0/50 | 82% | 20.5 y |
| 57 | `gen_3513` | survivor | yes | +3% | +1% | 0.14 | -63% | -28% | 0/50 | 46% | 16.6 y |
| 58 | `gen-core-satellite` | blend |  | +2% | +1% | 0.02 | -32% | -18% | 0/50 | 19% | 19.4 y |
| 59 | `gen_3510` | survivor | yes | +2% | +0% | 0.06 | -41% | -18% | 0/50 | 17% | 18.9 y |
| 60 | `crash-aware-core-and-satellite-60-40 (Crash-aware core and satellite (60/40))` | template |  | +2% | -0% | 0.03 | -46% | -31% | 0/50 | 67% | 19.3 y |
| 61 | `gen_3460` | survivor | yes | +3% | -0% | 0.10 | -74% | -41% | 0/50 | 55% | 19.3 y |
| 62 | `crash-aware-leverage (Crash-aware leverage)` | template |  | +2% | -0% | 0.07 | -65% | -42% | 0/50 | 75% | 20.4 y |
| 63 | `core-and-satellite-60-40 (Core and satellite (60/40))` | template |  | +2% | -1% | 0.05 | -75% | -52% | 0/50 | 88% | 20.3 y |
| 64 | `crash-aware-capped (Crash-aware capped)` | template |  | +1% | -2% | -0.04 | -68% | -40% | 0/50 | 76% | 20.4 y |
| 65 | `slow-family-balanced-aggressive (Slow family-balanced aggressive)` | template |  | +0% | -2% | 0.01 | -73% | -54% | 0/50 | 87% | 19.8 y |
| 66 | `family-balanced-aggressive (Family-balanced aggressive)` | template |  | +1% | -3% | -0.00 | -76% | -56% | 1/50 | 86% | 19.8 y |
| 67 | `call-overwriter (Call overwriter)` | template |  | -1% | -3% | -0.13 | -74% | -56% | 0/50 | 91% | 20.3 y |
| 68 | `hold-spy` | reference |  | +1% | -4% | 0.03 | -93% | -68% | 14/50 | 80% | 20.5 y |
| 69 | `credit-confirmed-trend (Credit-confirmed trend)` | template |  | -0% | -4% | 0.01 | -85% | -64% | 10/50 | 91% | 20.5 y |
| 70 | `aggressive-with-diversified-risk-off (Aggressive with diversified risk-off)` | template |  | +1% | -4% | 0.15 | -93% | -75% | 25/50 | 93% | 20.0 y |
| 71 | `hold-qqq` | reference |  | -0% | -4% | 0.04 | -94% | -70% | 16/50 | 85% | 20.5 y |
| 72 | `slow-levered-trend-rider (Slow levered trend rider)` | template |  | -0% | -5% | 0.13 | -95% | -79% | 33/50 | 95% | 20.3 y |
| 73 | `levered-trend-rider (Levered trend rider)` | template |  | +0% | -6% | 0.11 | -94% | -78% | 31/50 | 95% | 20.5 y |
| 74 | `guarded-aggressive (Guarded aggressive)` | template |  | +1% | -6% | 0.11 | -94% | -73% | 21/50 | 94% | 20.5 y |
| 75 | `capped-family-balanced (Capped family-balanced)` | template |  | -4% | -6% | -0.20 | -88% | -69% | 16/50 | 94% | 20.5 y |
| 76 | `three-state-market-regime (Three-state market regime)` | template |  | -3% | -8% | -0.04 | -95% | -74% | 21/50 | 94% | 20.3 y |
| 77 | `momentum-basket (Momentum basket)` | template |  | -4% | -8% | -0.14 | -96% | -80% | 35/50 | 96% | 20.5 y |
| 78 | `risk-balanced-momentum (Risk-balanced momentum)` | template |  | -6% | -9% | -0.29 | -92% | -79% | 33/50 | 95% | 20.5 y |

Chart: `docs/lab/report/robust.svg` (left: own vs median neighbour OOS Sharpe with the 75% line; right: chained-path CAGR p10 vs worst drawdown).
