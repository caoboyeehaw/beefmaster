# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The 7 shapes below and seeds 13001-13012 were fixed from first principles before the first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.

Command: `bm-lab generate --holdout` (679 s)

## Setup (SYNTHETIC scenarios)

- **Paths**: 7 shapes x 12 seeds = 84 paths. Each seed jitters its shape: every phase's length and its factor moves (log) times a factor in [0.8, 1.2), drawn from the seed, so seeds are variants of the shape. Each path starts with `stress`'s 440-bar calm warm-up; trading starts 126 bars before it ends; every number is over the whole trading window (5.9 to 11.3 years, median 8.7).
  - `sideways_decade` (Sideways decade with sharp rallies; 2500 bars before jitter): Ten years, five cycles of a 400-bar fade (market -15%, 17% vol, spread to 4.5%) and a 100-bar rally (+18%, 20% vol) that undoes it: the market ends where it started.
  - `stagflation_grind` (1970s-style stagflation grind; 2050 bars before jitter): Eight years of rising inflation: the 10-year yield 4% to 9%, bills 3% to 9.5%, commodities about +80% net, stocks -5%, -35%, +30%, +5%, -15% in five legs (about -28% nominal), tech lagging; long bonds lose.
  - `meltup_collapse` (Melt-up, then a 1929/2000-style collapse; 2260 bars before jitter): A bull, a 500-bar melt-up (market +80%, tech +60%, spread to 2.5%), a -22% crack, a +25% sucker rally, a 500-bar collapse (market -65%, tech -50%, bills to 1%, spread to 10%), a dead-cat bounce, a final -25% leg and a slow base: SPY about -70% peak to trough.
  - `whipsaw_bull` (Whipsaw high-vol bull; 1470 bars before jitter): About six years, seven cycles of a 140-bar +28% rise at 24% vol, a 30-bar -14% drop at 45% vol and a 40-bar flat chop at 30% vol: about +95% in all, with a sharp shakeout every ten months.
  - `slow_bleed_bear` (Slow-bleed bear; 1500 bars before jitter): Six years, five 200-bar -15% legs at 18% vol with 60-bar +6% relief rallies, then a flat base: the market about -40%, spread 3.5% to 7%, the 10-year yield 3.5% to 2%, bills to 0.5%. No panic for a crash guard to see.
  - `japan_decline` (Japan-style long decline; 2550 bars before jitter): About ten years: the bubble bursts (-40%), then four cycles of a 150-bar +25% bear rally and a 350-bar -28% decline, then a final -20% leg (about -68% in all); bills at zero, the 10-year yield 5% to 1%, bonds rally.
  - `trend_flip_yearly` (Trend that flips every year; 2016 bars before jitter): Eight years alternating a +25% up year (16% vol) and a -20% down year (22% vol, spread to 5.5%): each year a clean trend, the market ends flat; a one-year lookback is always a year late.
- **Rows**: buy-and-hold SPY and QQQ; the 50 survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the 19 allocator templates; the 5 consensus catalog rules; the control: 50 rules drawn at random from all 5243 generated rules (seed `0x4f1d202600190050`, drawn once, 2 of them survivors); and every generated rule. The survivors, the random 50 and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every 21 bars, no cost beyond each rule's own.
- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of 75% or more). The "median survivor" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).
- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape 10000 times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the 84 paths, and the survivors' mean is set against 10000 random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.

## Summary (SYNTHETIC scenarios)

- **Survivors vs the random 50, rule by rule**: median holdout Sharpe 0.06 (median survivor) vs -0.03 (median random rule) vs -0.05 (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **0.18** (95% interval 0.16 to 0.20, one-sided p < 0.001): outside noise.
- **As portfolios**: equal-weight survivors Sharpe 0.07 (CAGR +4% median, -2% p10), random 50 -0.16 (+2% / -2%), all rules -0.17 (+2% / -2%). Per path the survivors' portfolio beats the random one by 0.30 Sharpe (95% interval 0.28 to 0.33, p < 0.001): outside noise.
- **Against every random 50**: the survivors' mean holdout Sharpe 0.07 sits against random 50-rule subsets of all rules at a median of -0.08 (95% of subsets between -0.13 and -0.04); p = < 0.001 that a random subset does at least as well. The random 50 drawn for the control: -0.08 (p 0.477).
- **Regression to the mean**: on the screen the survivors' median percentile among all rules is 99 (they were picked from the top); on the holdout it is 83, and 19 of 50 stay in the top 10%.
- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe 0.07 for the top 50, 0.06 for the top 100, 0.06 for the top 500, 0.04 for the top 1000, -0.12 for the bottom half. Holdout Sharpe above hold SPY's (-0.10): 50 of 50 survivors, 31 of 50 random rules, 3312 of 5243 rules.
- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: 0.52 over the survivors and the random 50, 0.58 over all 5243 rules, -0.05 within the survivors, 0.55 within the random 50.
- Reference: `hold-spy` Sharpe -0.10, CAGR -3% / p10 -10%, worst DD 85%, 20 blow-ups.
- Reference: `hold-qqq` Sharpe -0.11, CAGR -4% / p10 -11%, worst DD 89%, 21 blow-ups.
- Holdout best survivor blend: `gen-top-5` Sharpe 0.09, CAGR +3% / p10 -3%, worst DD 41%, 0 blow-ups.
- Holdout best template: `slow-levered-trend-rider` Sharpe 0.00, CAGR -3% / p10 -17%, worst DD 95%, 27 blow-ups.
- Holdout best consensus rule: `consensus_lev_braked` Sharpe -0.03, CAGR +1% / p10 -8%, worst DD 83%, 1 blow-ups.
- Holdout best survivor: `gen_5157` Sharpe 0.21, CAGR +4% / p10 -1%, worst DD 45%, 0 blow-ups.
- Holdout best random rule: `gen_0031` Sharpe 0.21, CAGR +4% / p10 -3%, worst DD 45%, 0 blow-ups.

## Results (SYNTHETIC scenarios, 84 holdout paths, best median Sharpe first)

| # | row | kind | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | `gen-top-5` | blend | 0.09 (-0.40 to 0.84) | +3% | -3% | 41% | 19% | 0/84 |
| 2 | `gen-family` | blend | 0.08 (-0.43 to 0.82) | +4% | -3% | 47% | 21% | 0/84 |
| 3 | `gen-top-10` | blend | 0.07 (-0.38 to 0.80) | +3% | -2% | 36% | 17% | 0/84 |
| 4 | `ew-survivors` (the 50 survivors, equal weight) | ew | 0.07 (-0.44 to 0.79) | +4% | -2% | 29% | 12% | 0/84 |
| 5 | `group-survivors` (median survivor (50 rules)) | group | 0.06 (-0.42 to 0.69) | +3% | -2% | 78% | 15% | 1 of 50 rules |
| 6 | `gen-top-20` | blend | 0.06 (-0.39 to 0.81) | +4% | -2% | 32% | 14% | 0/84 |
| 7 | `gen-shares` | blend | 0.02 (-0.42 to 0.80) | +4% | -2% | 35% | 16% | 0/84 |
| 8 | `slow-levered-trend-rider` (Slow levered trend rider) | template | 0.00 (-0.64 to 0.61) | -3% | -17% | 95% | 68% | 27/84 |
| 9 | `gen-decorrelated` | blend | -0.01 (-0.49 to 0.72) | +3% | -2% | 37% | 12% | 0/84 |
| 10 | `consensus_lev_braked` | consensus | -0.03 (-0.59 to 0.45) | +1% | -8% | 83% | 44% | 1/84 |
| 11 | `group-random-50` (median random rule (50 rules)) | group | -0.03 (-0.55 to 0.48) | +2% | -2% | 89% | 16% | 5 of 50 rules |
| 12 | `gen-vol25-brake` | blend | -0.03 (-0.57 to 0.74) | +1% | -7% | 65% | 36% | 0/84 |
| 13 | `consensus_slow` | consensus | -0.03 (-0.55 to 0.50) | +2% | -2% | 56% | 20% | 0/84 |
| 14 | `gen-lev2-brake` | blend | -0.03 (-0.53 to 0.71) | +1% | -7% | 66% | 36% | 0/84 |
| 15 | `consensus_lev` | consensus | -0.03 (-0.69 to 0.53) | +0% | -10% | 89% | 51% | 3/84 |
| 16 | `gen-lev2` | blend | -0.04 (-0.49 to 0.75) | +1% | -7% | 67% | 37% | 0/84 |
| 17 | `levered-trend-rider` (Levered trend rider) | template | -0.04 (-0.59 to 0.58) | -6% | -16% | 94% | 66% | 25/84 |
| 18 | `gen-vol20` | blend | -0.05 (-0.50 to 0.80) | +1% | -7% | 64% | 36% | 0/84 |
| 19 | `group-all-rules` (median rule (all 5243)) | group | -0.05 (-0.56 to 0.47) | +2% | -2% | 98% | 15% | 258 of 5243 rules |
| 20 | `aggressive-with-diversified-risk-off` (Aggressive with diversified risk-off) | template | -0.08 (-0.62 to 0.75) | -4% | -16% | 94% | 65% | 27/84 |
| 21 | `consensus_trend` | consensus | -0.08 (-0.63 to 0.48) | +3% | -2% | 34% | 15% | 0/84 |
| 22 | `hold-spy` | reference | -0.10 (-0.48 to 0.41) | -3% | -10% | 85% | 49% | 20/84 |
| 23 | `guarded-core-and-satellite-60-40` (Guarded core and satellite (60/40)) | template | -0.11 (-0.85 to 0.49) | -1% | -7% | 68% | 38% | 0/84 |
| 24 | `guarded-aggressive` (Guarded aggressive) | template | -0.11 (-0.78 to 0.44) | -5% | -16% | 90% | 64% | 19/84 |
| 25 | `hold-qqq` | reference | -0.11 (-0.48 to 0.40) | -4% | -11% | 89% | 51% | 21/84 |
| 26 | `credit-confirmed-trend` (Credit-confirmed trend) | template | -0.13 (-0.72 to 0.35) | -3% | -10% | 81% | 53% | 3/84 |
| 27 | `generated-survivors-core-and-satellite-60-40` (Generated survivors core and satellite (60/40)) | template | -0.13 (-0.72 to 0.33) | +1% | -3% | 32% | 16% | 0/84 |
| 28 | `ew-random-50` (the random 50, equal weight) | ew | -0.16 (-0.86 to 0.47) | +2% | -2% | 27% | 12% | 0/84 |
| 29 | `slow-generated-survivors-core-and-satellite` (Slow generated survivors core and satellite) | template | -0.16 (-0.69 to 0.29) | +1% | -2% | 33% | 16% | 0/84 |
| 30 | `ew-all-rules` (all 5243 rules, equal weight) | ew | -0.17 (-0.84 to 0.44) | +2% | -2% | 24% | 10% | 0/84 |
| 31 | `consensus_calls` | consensus | -0.17 (-0.78 to 0.37) | +0% | -5% | 63% | 28% | 0/84 |
| 32 | `core-and-satellite-60-40` (Core and satellite (60/40)) | template | -0.17 (-0.74 to 0.30) | -2% | -7% | 74% | 43% | 0/84 |
| 33 | `family-balanced-aggressive` (Family-balanced aggressive) | template | -0.18 (-0.59 to 0.20) | -2% | -7% | 76% | 45% | 1/84 |
| 34 | `slow-family-balanced-aggressive` (Slow family-balanced aggressive) | template | -0.19 (-0.62 to 0.28) | -2% | -8% | 74% | 45% | 0/84 |
| 35 | `gen-core-satellite` | blend | -0.20 (-0.73 to 0.22) | +1% | -2% | 32% | 16% | 0/84 |
| 36 | `crash-aware-core-and-satellite-60-40` (Crash-aware core and satellite (60/40)) | template | -0.21 (-0.83 to 0.35) | -0% | -4% | 44% | 26% | 0/84 |
| 37 | `gen-risk-off` | blend | -0.23 (-0.80 to 0.38) | +1% | -3% | 38% | 16% | 0/84 |
| 38 | `crash-aware-leverage` (Crash-aware leverage) | template | -0.23 (-0.89 to 0.49) | -1% | -8% | 66% | 35% | 0/84 |
| 39 | `momentum-basket` (Momentum basket) | template | -0.26 (-0.77 to 0.26) | -6% | -13% | 86% | 62% | 10/84 |
| 40 | `crash-aware-capped` (Crash-aware capped) | template | -0.30 (-0.89 to 0.37) | -2% | -7% | 60% | 36% | 0/84 |
| 41 | `three-state-market-regime` (Three-state market regime) | template | -0.30 (-0.82 to 0.36) | -7% | -15% | 93% | 66% | 19/84 |
| 42 | `capped-family-balanced` (Capped family-balanced) | template | -0.35 (-0.79 to -0.02) | -6% | -10% | 76% | 55% | 2/84 |
| 43 | `risk-balanced-momentum` (Risk-balanced momentum) | template | -0.42 (-0.82 to -0.05) | -7% | -11% | 83% | 60% | 4/84 |
| 44 | `call-overwriter` (Call overwriter) | template | -0.43 (-0.86 to 0.10) | -5% | -10% | 75% | 47% | 0/84 |

## Median Sharpe by shape (SYNTHETIC scenarios)

| row | sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.03 | -0.39 | -0.10 | 0.46 | -0.43 | -0.45 | 0.03 |
| `hold-qqq` | 0.05 | -0.40 | -0.11 | 0.45 | -0.42 | -0.45 | 0.04 |
| `ew-survivors` | -0.00 | -0.24 | 0.60 | 0.82 | -0.44 | -0.20 | 0.47 |
| `ew-random-50` | -0.26 | -0.62 | 0.41 | 0.44 | -0.88 | -0.41 | 0.15 |
| `ew-all-rules` | -0.27 | -0.56 | 0.42 | 0.40 | -0.90 | -0.31 | 0.17 |
| `gen-top-5` | 0.05 | -0.28 | 0.62 | 0.86 | -0.38 | -0.11 | 0.46 |
| `slow-levered-trend-rider` | -0.07 | -0.35 | 0.62 | 0.49 | -0.67 | -0.22 | 0.22 |
| `consensus_lev_braked` | -0.19 | -0.24 | 0.41 | 0.23 | -0.64 | -0.08 | 0.30 |
| `group-survivors` | -0.03 | -0.22 | 0.48 | 0.72 | -0.36 | -0.10 | 0.35 |
| `group-random-50` | -0.15 | -0.30 | 0.29 | 0.42 | -0.49 | -0.19 | 0.15 |
| `group-all-rules` | -0.16 | -0.30 | 0.29 | 0.31 | -0.52 | -0.16 | 0.16 |

Paired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):

| sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly |
|---:|---:|---:|---:|---:|---:|---:|
| +0.17 | +0.14 | +0.20 | +0.33 | +0.16 | +0.06 | +0.23 |

## Survivors vs random: tests (SYNTHETIC scenarios)

| test | value | 95% interval | p | outside noise |
|---|---:|---|---:|---|
| paired path bootstrap, mean Sharpe (survivors - random 50) | +0.183 | +0.161 to +0.205 | < 0.001 | yes |
| paired path bootstrap, equal-weight Sharpe (survivors - random 50) | +0.304 | +0.276 to +0.334 | < 0.001 | yes |
| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | 0.065 | subsets -0.127 to -0.037 (median -0.077) | < 0.001 | yes |
| the same for the random 50 (sanity check) | -0.077 | subsets -0.126 to -0.036 | 0.477 | no |
| Spearman screen vs holdout, survivors + random 50 | 0.52 | | | |
| Spearman screen vs holdout, all rules | 0.58 | | | |
| Spearman screen vs holdout, survivors only | -0.05 | | | |
| Spearman screen vs holdout, random 50 only | 0.55 | | | |

The paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the 12 seeds of a shape as independent draws of it; with only 7 shapes the interval says nothing about shapes this test does not include.

## The survivors and the random 50 (SYNTHETIC scenarios)

Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the 84 paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.

| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| survivor | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… | 0.74 | 100 | -0.05 | 53 | +2% | 72% | 0/84 |
| survivor | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.75 | 100 | 0.21 | 100 | +4% | 45% | 0/84 |
| survivor | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.73 | 100 | 0.13 | 95 | +3% | 47% | 0/84 |
| survivor | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.79 | 100 | 0.01 | 69 | +3% | 45% | 0/84 |
| survivor | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.74 | 100 | 0.07 | 83 | +4% | 34% | 0/84 |
| survivor | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… | 0.64 | 99 | 0.14 | 96 | +4% | 36% | 0/84 |
| survivor | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… | 0.81 | 100 | 0.02 | 71 | +3% | 35% | 0/84 |
| survivor | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.72 | 100 | 0.02 | 72 | +3% | 40% | 0/84 |
| survivor | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… | 0.72 | 100 | 0.03 | 74 | +2% | 63% | 0/84 |
| survivor | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… | 0.75 | 100 | 0.13 | 96 | +4% | 54% | 0/84 |
| survivor | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … | 0.71 | 100 | -0.06 | 48 | +3% | 47% | 0/84 |
| survivor | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.68 | 99 | 0.12 | 94 | +4% | 32% | 0/84 |
| survivor | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… | 0.77 | 100 | 0.09 | 89 | +3% | 66% | 0/84 |
| survivor | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… | 0.84 | 100 | 0.12 | 94 | +4% | 37% | 0/84 |
| survivor | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.71 | 100 | 0.06 | 82 | +3% | 54% | 0/84 |
| survivor | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… | 0.74 | 100 | 0.11 | 92 | +3% | 33% | 0/84 |
| survivor | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.67 | 99 | 0.10 | 91 | +3% | 31% | 0/84 |
| survivor | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.65 | 99 | 0.14 | 96 | +4% | 30% | 0/84 |
| survivor | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.68 | 99 | -0.02 | 59 | +2% | 45% | 0/84 |
| survivor | gen_4947 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% … | 0.62 | 99 | 0.05 | 78 | +3% | 38% | 0/84 |
| survivor | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… | 0.62 | 99 | 0.01 | 67 | +2% | 78% | 1/84 |
| survivor | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.57 | 97 | 0.15 | 97 | +4% | 33% | 0/84 |
| survivor | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.54 | 95 | 0.20 | 99 | +4% | 48% | 0/84 |
| survivor | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.63 | 99 | 0.03 | 75 | +4% | 33% | 0/84 |
| survivor | gen_4847 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop ·… | 0.57 | 97 | 0.03 | 73 | +3% | 47% | 0/84 |
| survivor | gen_4943 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · tim… | 0.62 | 99 | 0.02 | 72 | +2% | 66% | 0/84 |
| survivor | gen_5116 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.66 | 99 | 0.12 | 94 | +3% | 22% | 0/84 |
| survivor | gen_5114 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… | 0.64 | 99 | 0.13 | 95 | +4% | 47% | 0/84 |
| survivor | gen_4249 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.60 | 98 | -0.10 | 38 | +2% | 52% | 0/84 |
| survivor | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.64 | 99 | 0.02 | 71 | +4% | 45% | 0/84 |
| survivor | gen_5118 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.76 | 100 | 0.11 | 92 | +3% | 27% | 0/84 |
| survivor | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.66 | 99 | 0.04 | 77 | +3% | 29% | 0/84 |
| survivor | gen_5197 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.67 | 99 | -0.08 | 44 | +2% | 34% | 0/84 |
| survivor | gen_4679 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… | 0.64 | 99 | 0.09 | 89 | +2% | 59% | 0/84 |
| survivor | gen_5137 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.63 | 99 | 0.19 | 99 | +4% | 45% | 0/84 |
| survivor | gen_4500 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… | 0.61 | 98 | 0.14 | 96 | +4% | 32% | 0/84 |
| survivor | gen_4956 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… | 0.72 | 100 | 0.04 | 76 | +2% | 58% | 0/84 |
| survivor | gen_4970 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… | 0.62 | 99 | -0.08 | 44 | +3% | 36% | 0/84 |
| survivor | gen_5171 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.03 | 72 | +3% | 30% | 0/84 |
| survivor | gen_5108 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… | 0.63 | 99 | 0.06 | 82 | +3% | 38% | 0/84 |
| survivor | gen_5155 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.59 | 98 | 0.10 | 91 | +3% | 45% | 0/84 |
| survivor | gen_5106 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… | 0.70 | 100 | 0.09 | 90 | +3% | 41% | 0/84 |
| survivor | gen_4502 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.64 | 99 | 0.04 | 77 | +3% | 37% | 0/84 |
| survivor | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.67 | 99 | 0.01 | 68 | +3% | 30% | 0/84 |
| survivor | gen_5156 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.65 | 99 | 0.06 | 83 | +3% | 36% | 0/84 |
| survivor | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… | 0.65 | 99 | 0.02 | 70 | +3% | 29% | 0/84 |
| survivor | gen_4993 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… | 0.61 | 98 | 0.03 | 73 | +3% | 32% | 0/84 |
| survivor | gen_5100 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.11 | 93 | +4% | 33% | 0/84 |
| survivor | gen_5211 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.61 | 98 | 0.16 | 97 | +3% | 42% | 0/84 |
| survivor | gen_5149 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.75 | 100 | 0.07 | 83 | +3% | 45% | 0/84 |
| random | gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQ… | 0.52 | 94 | 0.21 | 100 | +4% | 45% | 0/84 |
| random | gen_0144 | TSMOM 126d · SPY above 200d SMA · ATR risk 2% · time stop · 2x SPY (S… | 0.55 | 96 | -0.01 | 64 | +3% | 33% | 0/84 |
| random | gen_0318 | TSMOM 252d · HYG/IEF above 50d SMA · equal weight · ATR trail 3x · QQ… | -0.15 | 6 | -0.53 | 2 | -5% | 82% | 4/84 |
| random | gen_0628 | Donchian 55/20 breakout · SPY above 200d SMA · equal weight · drawdow… | 0.01 | 15 | -0.14 | 28 | -0% | 56% | 0/84 |
| random | gen_0822 | IBS dip in uptrend · VIX below VIX3M · equal weight · signal flip · S… | 0.25 | 47 | -0.11 | 36 | +2% | 41% | 0/84 |
| random | gen_0897 | Dual momentum 126d vs IEF · HYG/IEF above 50d SMA · equal weight · AT… | 0.37 | 70 | 0.10 | 92 | +3% | 45% | 0/84 |
| random | gen_0976 | Dual momentum 252d vs IEF · no filter · vol target 10% · time stop · … | 0.04 | 17 | 0.15 | 97 | +3% | 33% | 0/84 |
| random | gen_1041 | Sector momentum 63d top 3 · VIX below VIX3M · equal weight · time sto… | 0.42 | 80 | -0.13 | 31 | +0% | 70% | 0/84 |
| random | gen_1319 | TSMOM 63d accelerating · SPY within 10% of 1y high · vol target 10% ·… | 0.12 | 26 | 0.03 | 72 | +3% | 26% | 0/84 |
| random | gen_1389 | TSMOM 63d accelerating · no filter · vol target 20% · profit-take 15%… | 0.38 | 72 | -0.15 | 25 | +1% | 49% | 0/84 |
| random | gen_1492 | MACD 12/26/9 trend · VIX below VIX3M · equal weight · time stop · SPY… | 0.40 | 77 | -0.13 | 29 | +2% | 36% | 0/84 |
| random | gen_1537 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · equal weight · chandelie… | -0.28 | 2 | -0.62 | 1 | -7% | 78% | 1/84 |
| random | gen_1562 | Keltner 20/2 ATR breakout · SPY 20d vol below 1y median · vol target … | 0.32 | 59 | 0.04 | 77 | +3% | 33% | 0/84 |
| random | gen_1703 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target … | 0.37 | 69 | 0.01 | 68 | +3% | 15% | 0/84 |
| random | gen_1761 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2%… | 0.18 | 35 | -0.06 | 47 | +2% | 8% | 0/84 |
| random | gen_1896 | Sector breadth 6 of 9 above 200d · SPY within 10% of 1y high · vol ta… | 0.23 | 43 | -0.17 | 22 | +1% | 48% | 0/84 |
| random | gen_2065 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ … | 0.36 | 68 | -0.15 | 26 | +2% | 29% | 0/84 |
| random | gen_2085 | SMA 20/100 cross · VIX below VIX3M · equal weight · time stop · SPY d… | 0.17 | 34 | -0.28 | 10 | -2% | 74% | 0/84 |
| random | gen_2385 | SMA 20/100 cross · SPY within 10% of 1y high · ATR risk 2% · chandeli… | 0.09 | 23 | -0.02 | 59 | +2% | 29% | 0/84 |
| random | gen_2453 | Donchian 55/20 breakout · SPY 20d vol below 1y median · vol target 10… | 0.25 | 47 | 0.07 | 83 | +2% | 22% | 0/84 |
| random | gen_2597 | IBS dip in uptrend · SPY within 10% of 1y high · vol target 20% · ATR… | 0.04 | 17 | -0.09 | 41 | +2% | 48% | 0/84 |
| random | gen_2712 | TSMOM 63d · SPY above 200d SMA · vol target 20% · signal flip · 2x QQ… | 0.43 | 82 | 0.04 | 76 | +2% | 65% | 0/84 |
| random | gen_2822 | TSMOM 252d · no filter · ATR risk 2% · time stop · QQQ shares · weekl… | 0.30 | 56 | 0.03 | 73 | +3% | 30% | 0/84 |
| random | gen_2847 | TSMOM 252d · VIX below VIX3M · ATR risk 2% · drawdown floor 25% · 3x … | 0.29 | 53 | -0.09 | 40 | +3% | 35% | 0/84 |
| random | gen_2883 | SMA 20/100 cross · no filter · equal weight · ATR trail 3x · QQQ shar… | 0.32 | 60 | 0.05 | 78 | +2% | 59% | 0/84 |
| random | gen_3027 | Donchian 55/20 breakout · HYG/IEF above 50d SMA · vol target 20% · AT… | 0.34 | 64 | 0.05 | 79 | +2% | 47% | 0/84 |
| random | gen_3067 | 52-week high breakout · no filter · ATR risk 2% · ATR trail 3x · SPY … | -0.02 | 13 | -0.16 | 24 | +2% | 23% | 0/84 |
| random | gen_3205 | Dual momentum 252d vs IEF · HYG/IEF above 50d SMA · vol target 10% · … | 0.17 | 34 | 0.19 | 99 | +3% | 27% | 0/84 |
| random | gen_3313 | TSMOM 12-1 month · HYG/IEF above 50d SMA · ATR risk 2% · signal flip … | 0.33 | 61 | -0.01 | 62 | +3% | 33% | 0/84 |
| random | gen_3389 | TSMOM 63d accelerating · SPY within 10% of 1y high · ATR risk 2% · ti… | 0.12 | 26 | -0.05 | 52 | +3% | 27% | 0/84 |
| random | gen_3419 | TSMOM 63d accelerating · no filter · equal weight · signal flip · SPY… | 0.30 | 55 | -0.13 | 31 | +0% | 68% | 0/84 |
| random | gen_3478 | MACD 12/26/9 trend · no filter · ATR risk 2% · signal flip · 2x QQQ (… | 0.66 | 99 | 0.07 | 84 | +3% | 36% | 0/84 |
| random | gen_3831 | TSMOM 252d · SPY 20d vol below 1y median · equal weight · chandelier … | 0.00 | 14 | -0.20 | 19 | +1% | 62% | 0/84 |
| random | gen_3905 | Donchian 55/20 breakout · SPY above 200d SMA · vol target 10% · ATR t… | 0.12 | 27 | -0.01 | 64 | +2% | 43% | 0/84 |
| random | gen_4025 | SMA 20/100 cross · SPY within 10% of 1y high · ATR risk 2% · time sto… | 0.27 | 49 | -0.03 | 58 | +2% | 29% | 0/84 |
| random | gen_4068 | SMA 50/200 cross · SPY 20d vol below 1y median · vol target 20% · dra… | 0.29 | 53 | -0.04 | 55 | +2% | 53% | 0/84 |
| random | gen_4222 | Bollinger 20/2 breakout · SPY 20d vol below 1y median · ATR risk 2% ·… | 0.34 | 64 | 0.07 | 84 | +3% | 23% | 0/84 |
| random | gen_4259 | Bollinger 20/2 breakout · no filter · equal weight · chandelier 3x AT… | -0.01 | 14 | -0.34 | 6 | -4% | 77% | 1/84 |
| random | gen_4492 | Aroon(25) up over down · SPY within 10% of 1y high · vol target 10% ·… | 0.12 | 27 | -0.04 | 53 | +2% | 27% | 0/84 |
| random | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.57 | 97 | 0.15 | 97 | +4% | 33% | 0/84 |
| random | gen_4596 | Aroon(25) up over down · SPY above 200d SMA · vol target 20% · drawdo… | 0.15 | 31 | -0.11 | 36 | +1% | 39% | 0/84 |
| random | gen_4606 | Aroon(25) up over down · no filter · equal weight · signal flip · SPY… | 0.12 | 26 | -0.26 | 11 | -4% | 81% | 7/84 |
| random | gen_4620 | Aroon(25) up over down · SPY above 200d SMA · equal weight · time sto… | 0.18 | 35 | -0.16 | 24 | -1% | 71% | 0/84 |
| random | gen_4701 | Ichimoku 9/26/52 above cloud · SPY 20d vol below 1y median · vol targ… | 0.38 | 73 | 0.11 | 93 | +3% | 42% | 0/84 |
| random | gen_4810 | Heikin-Ashi 3-bar trend · SPY within 10% of 1y high · vol target 20% … | 0.09 | 22 | -0.12 | 32 | +1% | 44% | 0/84 |
| random | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.67 | 99 | 0.01 | 68 | +3% | 30% | 0/84 |
| random | gen_4974 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… | 0.23 | 44 | 0.08 | 87 | +3% | 24% | 0/84 |
| random | gen_5073 | 3/10 oscillator momentum · SPY 20d vol below 1y median · equal weight… | -0.92 | 0 | -0.95 | 0 | -7% | 89% | 14/84 |
| random | gen_5132 | Kaufman AMA 10/2/30 trend · SPY above 200d SMA · vol target 20% · ATR… | 0.46 | 86 | 0.02 | 70 | +2% | 60% | 0/84 |
| random | gen_5212 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.50 | 91 | -0.01 | 63 | +3% | 31% | 0/84 |

Chart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).
