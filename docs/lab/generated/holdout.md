# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The 7 round-19 shapes (seeds 13001-13012) and the 5 round-20 shapes (seeds 17001-17012) below were fixed from first principles before their first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.

Command: `bm-lab generate --holdout` (2326 s)

## Setup (SYNTHETIC scenarios)

- **Paths**: 12 shapes x 12 seeds = 144 paths ("all shapes"): the 7 shapes of round 19 exactly as round 19 ran them (seeds from 13001), and 5 round-20 shapes that rise or are mixed (seeds from 17001). Each seed jitters its shape: every phase's length and its factor moves (log) times a factor in [0.8, 1.2), drawn from the seed, so seeds are variants of the shape. Each path starts with `stress`'s 440-bar calm warm-up; trading starts 126 bars before it ends; every number is over the whole trading window (5.4 to 11.3 years, median 8.2).
- **Randomness inside phases (round-20 shapes only)**: each phase is cut into stretches of 21 to 84 bars. A stretch's market and tech drift wander around the phase mean (an AR(1) from stretch to stretch with lag correlation 0.6, 1 x the phase vol a year per unit), and its vol switches between a calm and a stormy regime (x0.8 and x1.7 before the phase's average variance is restored; 20% chance a stretch turns stormy, 40% that a stormy one calms; stormy stretches drift 1 unit lower). The stretches of a phase still sum to its moves; yields and the spread still move in a straight line to its end levels; a phase shorter than 42 bars stays whole. The noise would change the round-19 paths, so the round-19 shapes run without it (their numbers reproduce round 19); the noise check below runs them with it on the fresh seeds.
- **Shape groups** (fixed by design, by the market factor's net move): rising `whipsaw_bull`, `nineties_bull`, `low_vol_grind`, `recovery_bull`, `rising_rates_bull`, `rotation_led`; flat `sideways_decade`, `trend_flip_yearly`; falling `stagflation_grind`, `meltup_collapse`, `slow_bleed_bear`, `japan_decline`.
  - `sideways_decade` (Sideways decade with sharp rallies; round 19, flat; 2500 bars before jitter): Ten years, five cycles of a 400-bar fade (market -15%, 17% vol, spread to 4.5%) and a 100-bar rally (+18%, 20% vol) that undoes it: the market ends where it started.
  - `stagflation_grind` (1970s-style stagflation grind; round 19, falling; 2050 bars before jitter): Eight years of rising inflation: the 10-year yield 4% to 9%, bills 3% to 9.5%, commodities about +80% net, stocks -5%, -35%, +30%, +5%, -15% in five legs (about -28% nominal), tech lagging; long bonds lose.
  - `meltup_collapse` (Melt-up, then a 1929/2000-style collapse; round 19, falling; 2260 bars before jitter): A bull, a 500-bar melt-up (market +80%, tech +60%, spread to 2.5%), a -22% crack, a +25% sucker rally, a 500-bar collapse (market -65%, tech -50%, bills to 1%, spread to 10%), a dead-cat bounce, a final -25% leg and a slow base: SPY about -70% peak to trough.
  - `whipsaw_bull` (Whipsaw high-vol bull; round 19, rising; 1470 bars before jitter): About six years, seven cycles of a 140-bar +28% rise at 24% vol, a 30-bar -14% drop at 45% vol and a 40-bar flat chop at 30% vol: about +95% in all, with a sharp shakeout every ten months.
  - `slow_bleed_bear` (Slow-bleed bear; round 19, falling; 1500 bars before jitter): Six years, five 200-bar -15% legs at 18% vol with 60-bar +6% relief rallies, then a flat base: the market about -40%, spread 3.5% to 7%, the 10-year yield 3.5% to 2%, bills to 0.5%. No panic for a crash guard to see.
  - `japan_decline` (Japan-style long decline; round 19, falling; 2550 bars before jitter): About ten years: the bubble bursts (-40%), then four cycles of a 150-bar +25% bear rally and a 350-bar -28% decline, then a final -20% leg (about -68% in all); bills at zero, the 10-year yield 5% to 1%, bonds rally.
  - `trend_flip_yearly` (Trend that flips every year; round 19, flat; 2016 bars before jitter): Eight years alternating a +25% up year (16% vol) and a -20% down year (22% vol, spread to 5.5%): each year a clean trend, the market ends flat; a one-year lookback is always a year late.
  - `nineties_bull` (1990s-style long bull with a sharp correction; round 20, in-phase noise, rising; 1865 bars before jitter): About 7.4 years: an early bull (+30%), a flat rate-scare year (the 10-year yield 6.5% to 7.8%, bonds lose), a long steady bull (+75% at 12% vol), a sharp 45-bar -20% correction (32% vol, spread to 5%), a V recovery (+25%) and a tech-led late bull (+30%, tech +40%): the market about +195%.
  - `low_vol_grind` (Low-vol grind up; round 20, in-phase noise, rising; 1575 bars before jitter): About 6.3 years: five 260-bar +15% legs at 9% vol, each followed by a 25-bar -6% dip at 16% vol, then a last +10% leg; the 10-year yield 2.5% to 3%, bills 1% to 1.75%: the market about +60%, its designed dips no deeper than about 6% (the noise and daily moves can deepen them).
  - `recovery_bull` (2009-2021-style recovery bull with V dips; round 20, in-phase noise, rising; 2045 bars before jitter): About 8.1 years after a crash: a relief rally (+55% at 24% vol, spread 8% to 5%), three V dips of -17% to -19% each recovered within months, a QE bull (+45% at 12% vol), a 25-bar -33% crash at 75% vol and a stimulus bull (+75%); bills near zero, tech leading: the market about +235%.
  - `rising_rates_bull` (Bull market with rising rates; round 20, in-phase noise, rising; 1360 bars before jitter): About 5.4 years of hikes: the 10-year yield 3% to 6.2%, bills 1% to 5.8%; stocks rise in three legs (+18%, +22%, +25%) broken by two rate jumps (-10%, -12% at 22-24% vol) and end on a flat plateau (about +48% in all); rate-sensitive tech lags, commodities rise, long bonds lose.
  - `rotation_led` (Rotation: small caps and value lead, QQQ lags; round 20, in-phase noise, rising; 1460 bars before jitter): About 5.8 years after a tech peak: a tech unwind (market -12%, tech -25%, spread to 7%), then a value rally, a small-cap run and broad value gains (market +30%, +25%, +22% with one -10% wobble) while the tech factor keeps falling (about -41% in all) and the spread narrows 7% to 3%: the market about +57%, QQQ only about +14%, credit-sensitive small caps, financials and REITs lead.
- **Noise check** (not in "all shapes"): the 7 round-19 shapes again with the in-phase noise, 12 seeds each from 17001 (`<id>_noisy`, 84 paths).
- **Rows**: buy-and-hold SPY and QQQ; the 50 survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the 26 allocator templates; the 6 consensus catalog rules; the control: 50 rules drawn at random from all 7228 generated rules (seed `0x4f1d202600190050`, drawn once, 1 of them survivors); and every generated rule. The survivors, the random 50 and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every 21 bars, no cost beyond each rule's own. The pool-size study adds equal-weight pools of [1, 3, 5, 10, 20, 50] rules (see below).
- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of 75% or more). The "median survivor" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).
- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape 10000 times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the paths, and the survivors' mean is set against 10000 random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.

## Summary (SYNTHETIC scenarios)

- **Survivors vs the random 50, rule by rule**: median holdout Sharpe 0.27 (median survivor) vs 0.07 (median random rule) vs 0.09 (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **0.24** (95% interval 0.22 to 0.26, one-sided p < 0.001): outside noise.
- **As portfolios**: equal-weight survivors Sharpe 0.32 (CAGR +5% median, -1% p10), random 50 0.02 (+3% / -1%), all rules 0.02 (+3% / -1%). Per path the survivors' portfolio beats the random one by 0.32 Sharpe (95% interval 0.29 to 0.34, p < 0.001): outside noise.
- **Against every random 50**: the survivors' mean holdout Sharpe 0.28 sits against random 50-rule subsets of all rules at a median of 0.07 (95% of subsets between 0.02 and 0.11); p = < 0.001 that a random subset does at least as well. The random 50 drawn for the control: 0.07 (p 0.553).
- **Regression to the mean**: on the screen the survivors' median percentile among all rules is 99 (they were picked from the top); on the holdout it is 92, and 30 of 50 stay in the top 10%.
- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe 0.25 for the top 50, 0.25 for the top 100, 0.24 for the top 500, 0.22 for the top 1000, 0.02 for the bottom half. Holdout Sharpe above hold SPY's (0.14): 50 of 50 survivors, 17 of 50 random rules, 2621 of 7228 rules.
- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: 0.73 over the survivors and the random 50, 0.61 over all 7228 rules, 0.07 within the survivors, 0.43 within the random 50.
- Reference: `hold-spy` Sharpe 0.14, CAGR +3% / p10 -9%, worst DD 86%, 18 blow-ups.
- Reference: `hold-qqq` Sharpe 0.06, CAGR +2% / p10 -9%, worst DD 90%, 20 blow-ups.
- Leverage without margin (round 21): `consensus_itm_calls` Sharpe -0.11, CAGR -2% / p10 -12%, worst DD 87%, 10 blow-ups; `gen-lev2-brake` Sharpe 0.23, CAGR +5% / p10 -5%, worst DD 62%, 0 blow-ups; `consensus_trend` Sharpe 0.09, CAGR +4% / p10 -1%, worst DD 32%, 0 blow-ups. The calls are paid in full from cash (valid in the app); `gen-lev2-brake` borrows (lab only).
- Holdout best survivor blend: `gen-family` Sharpe 0.37, CAGR +6% / p10 -2%, worst DD 55%, 0 blow-ups.
- Holdout best template: `levered-survivor-pool-braked` Sharpe 0.35, CAGR +6% / p10 -1%, worst DD 31%, 0 blow-ups.
- Holdout best consensus rule: `consensus_trend` Sharpe 0.09, CAGR +4% / p10 -1%, worst DD 32%, 0 blow-ups.
- Holdout best survivor: `gen_6388` Sharpe 0.40, CAGR +6% / p10 -2%, worst DD 47%, 0 blow-ups.
- Holdout best random rule: `gen_2423` Sharpe 0.31, CAGR +6% / p10 -3%, worst DD 53%, 0 blow-ups.

## By shape group (SYNTHETIC scenarios)

Every shape sits in a group fixed by design: rising `whipsaw_bull`, `nineties_bull`, `low_vol_grind`, `recovery_bull`, `rising_rates_bull`, `rotation_led`; flat `sideways_decade`, `trend_flip_yearly`; falling `stagflation_grind`, `meltup_collapse`, `slow_bleed_bear`, `japan_decline`. "Round-19 shapes" are the 84 paths of round 19 (they reproduce its numbers); the noise check is the round-19 shapes with the in-phase noise on fresh seeds (not in "all shapes").

Median Sharpe (over the cash yield, median over paths; the best blend, template and consensus rule by all shapes):

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.14 | -0.11 | 0.67 | 0.60 | 0.02 | -0.39 | -0.12 |
| `hold-qqq` | 0.06 | -0.14 | 0.71 | 0.53 | 0.03 | -0.38 | -0.12 |
| `ew-survivors` | 0.32 | 0.08 | 0.68 | 0.77 | 0.18 | -0.19 | -0.05 |
| `ew-random-50` | 0.02 | -0.14 | 0.44 | 0.32 | -0.14 | -0.41 | -0.31 |
| `ew-all-rules` | 0.02 | -0.14 | 0.45 | 0.37 | -0.10 | -0.41 | -0.27 |
| `gen-family` | 0.37 | 0.07 | 0.72 | 0.84 | 0.17 | -0.13 | 0.01 |
| `levered-survivor-pool-braked` | 0.35 | 0.11 | 0.67 | 0.79 | 0.18 | -0.20 | -0.09 |
| `consensus_trend` | 0.09 | -0.06 | 0.59 | 0.40 | 0.02 | -0.27 | -0.12 |
| `group-survivors` | 0.27 | 0.09 | 0.55 | 0.63 | 0.16 | -0.10 | -0.04 |
| `group-random-50` | 0.07 | -0.07 | 0.30 | 0.30 | -0.03 | -0.21 | -0.12 |
| `group-all-rules` | 0.09 | -0.06 | 0.33 | 0.30 | -0.00 | -0.18 | -0.11 |

CAGR median / 10th percentile, and the worst drawdown of any path:

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | +3% / -9%, DD 86% | -3% / -10%, DD 86% | +9% / +6%, DD 45% | +11% / +6%, DD 45% | +1% / -1%, DD 48% | -6% / -12%, DD 86% | -3% / -9%, DD 81% |
| `hold-qqq` | +2% / -9%, DD 90% | -4% / -10%, DD 90% | +10% / +2%, DD 50% | +11% / +2%, DD 50% | +1% / -2%, DD 53% | -7% / -13%, DD 90% | -3% / -11%, DD 87% |
| `ew-survivors` | +5% / -1%, DD 31% | +4% / -2%, DD 31% | +8% / +3%, DD 18% | +9% / +3%, DD 18% | +3% / +1%, DD 22% | +2% / -3%, DD 31% | +2% / -3%, DD 33% |
| `ew-random-50` | +3% / -1%, DD 29% | +2% / -2%, DD 29% | +4% / +2%, DD 14% | +4% / +2%, DD 18% | +1% / -0%, DD 24% | +0% / -3%, DD 29% | +1% / -2%, DD 30% |
| `group-survivors` | +5% / -1%, DD 78% | +3% / -2%, DD 78% | +7% / +2%, DD 49% | +8% / +2%, DD 49% | +3% / +0%, DD 61% | +2% / -3%, DD 78% | +2% / -3%, DD 74% |
| `group-random-50` | +3% / -2%, DD 95% | +2% / -2%, DD 95% | +5% / +1%, DD 64% | +5% / +0%, DD 78% | +2% / -1%, DD 80% | +1% / -3%, DD 95% | +1% / -2%, DD 95% |

Survivors vs random by path set (paired path bootstrap, 95% interval; random-subset p; Spearman of screen and holdout Sharpe):

| test | all shapes | round-19 shapes | round-20 shapes | rising | flat | falling | noise check |
|---|---:|---:|---:|---:|---:|---:|---:|
| survivors - random 50, mean Sharpe per path | +0.24 (+0.22 to +0.26) | +0.22 (+0.20 to +0.25) | +0.27 (+0.24 to +0.30) | +0.31 (+0.29 to +0.34) | +0.20 (+0.15 to +0.24) | +0.16 (+0.12 to +0.19) | +0.14 (+0.12 to +0.17) |
| equal-weight survivors - equal-weight random 50 | +0.32 (+0.29 to +0.34) | +0.34 (+0.31 to +0.38) | +0.28 (+0.24 to +0.31) | +0.34 (+0.31 to +0.37) | +0.28 (+0.22 to +0.34) | +0.30 (+0.25 to +0.34) | +0.27 (+0.24 to +0.30) |
| survivors' mean holdout Sharpe (random subsets' median), p | 0.28 (0.07), p < 0.001 | 0.09 (-0.07), p < 0.001 | 0.57 (0.31), p < 0.001 | 0.62 (0.30), p < 0.001 | 0.17 (-0.02), p < 0.001 | -0.10 (-0.20), p < 0.001 | -0.04 (-0.12), p < 0.001 |
| Spearman, all rules | 0.61 | 0.56 | 0.52 | 0.62 | 0.59 | 0.34 | 0.39 |
| Spearman, within the survivors | 0.07 | -0.09 | 0.42 | 0.39 | -0.27 | 0.04 | 0.13 |
| median holdout Sharpe, top 50 / bottom half by screen | 0.25 / 0.02 | 0.07 / -0.12 | 0.53 / 0.25 | 0.58 / 0.21 | 0.13 / -0.07 | -0.11 / -0.22 | -0.07 / -0.16 |
| median rule's holdout Sharpe (all rules) | 0.09 | -0.06 | 0.33 | 0.30 | -0.00 | -0.18 | -0.11 |

## Exposure and capture vs SPY (SYNTHETIC scenarios)

Round 22. Time in market is the capital-weighted share of the row in strategies holding a position at each close (mean over paths). Up / down capture: over the 21-bar months in which SPY rose (fell), the row's summed return over SPY's, pooled over the group's paths. Beta: of daily returns to SPY's, median over paths. The survivor-pool rows are the pool template and round 22's variants (a 40% SPY or SPY covered-call core, the pool's idle money in a 10-month SPY trend rule, the levered-fund survivors with a 25% drawdown brake) and round 23's (the pool with idle money shared among the survivors holding a position, each at most 2x its share; SPY shares at 0%, 50% or 100% by the share of the top 30 survivors holding a position), fixed before this run.

Time in market / up capture / down capture / beta:

| row | all shapes (144 paths) | rising (72 paths) | flat (24 paths) | falling (48 paths) |
|---|---:|---:|---:|---:|
| hold SPY | 100% / 100% / 100% / 1.00 | 100% / 100% / 100% / 1.00 | 100% / 100% / 100% / 1.00 | 100% / 100% / 100% / 1.00 |
| hold QQQ | 100% / 106% / 106% / 1.03 | 100% / 108% / 108% / 1.05 | 100% / 103% / 103% / 1.02 | 100% / 105% / 105% / 1.03 |
| the 50 survivors, equal weight | 50% / 42% / 27% / 0.33 | 55% / 50% / 32% / 0.39 | 47% / 39% / 29% / 0.33 | 44% / 35% / 22% / 0.27 |
| Survivor pool (top 30, equal weight) | 53% / 45% / 29% / 0.35 | 58% / 52% / 34% / 0.41 | 50% / 42% / 31% / 0.35 | 47% / 37% / 25% / 0.29 |
| Survivor pool with SPY core (40/60) | 72% / 67% / 57% / 0.61 | 75% / 71% / 61% / 0.65 | 70% / 65% / 59% / 0.61 | 68% / 62% / 55% / 0.57 |
| Survivor pool, idle cash in SPY trend (top 30) | 78% / 65% / 57% / 0.58 | 87% / 77% / 78% / 0.73 | 72% / 60% / 56% / 0.57 | 67% / 53% / 45% / 0.45 |
| Levered survivor pool (braked) | 50% / 43% / 26% / 0.32 | 56% / 52% / 34% / 0.41 | 46% / 38% / 28% / 0.32 | 43% / 34% / 21% / 0.26 |
| Survivor pool with covered-call core (40/60) | 72% / 56% / 49% / 0.51 | 75% / 61% / 53% / 0.54 | 70% / 53% / 51% / 0.50 | 68% / 50% / 46% / 0.47 |
| Survivor pool, concentrated (top 30, cap 2x) | 72% / 61% / 45% / 0.52 | 76% / 69% / 50% / 0.58 | 69% / 58% / 50% / 0.52 | 66% / 51% / 40% / 0.42 |
| Survivor breadth-timed SPY (top 30) | 64% / 66% / 51% / 0.57 | 70% / 70% / 54% / 0.60 | 61% / 66% / 54% / 0.60 | 57% / 62% / 48% / 0.53 |

CAGR median / Sharpe median (over cash) / worst drawdown of any path:

| row | all shapes (144 paths) | rising (72 paths) | flat (24 paths) | falling (48 paths) |
|---|---:|---:|---:|---:|
| hold SPY | +3% / 0.14 / 86% | +11% / 0.60 / 45% | +1% / 0.02 / 48% | -6% / -0.39 / 86% |
| hold QQQ | +2% / 0.06 / 90% | +11% / 0.53 / 50% | +1% / 0.03 / 53% | -7% / -0.38 / 90% |
| the 50 survivors, equal weight | +5% / 0.32 / 31% | +9% / 0.77 / 18% | +3% / 0.18 / 22% | +2% / -0.19 / 31% |
| Survivor pool (top 30, equal weight) | +6% / 0.34 / 34% | +10% / 0.80 / 19% | +3% / 0.18 / 25% | +1% / -0.17 / 34% |
| Survivor pool with SPY core (40/60) | +4% / 0.20 / 56% | +10% / 0.66 / 27% | +3% / 0.10 / 30% | -1% / -0.35 / 56% |
| Survivor pool, idle cash in SPY trend (top 30) | +3% / 0.12 / 58% | +7% / 0.51 / 42% | +1% / -0.05 / 39% | -2% / -0.32 / 58% |
| Levered survivor pool (braked) | +6% / 0.35 / 31% | +9% / 0.79 / 19% | +3% / 0.18 / 24% | +2% / -0.20 / 31% |
| Survivor pool with covered-call core (40/60) | +4% / 0.16 / 55% | +8% / 0.66 / 26% | +1% / -0.04 / 29% | -1% / -0.45 / 55% |
| Survivor pool, concentrated (top 30, cap 2x) | +6% / 0.31 / 54% | +11% / 0.80 / 25% | +3% / 0.15 / 36% | -0% / -0.22 / 54% |
| Survivor breadth-timed SPY (top 30) | +6% / 0.28 / 62% | +10% / 0.68 / 32% | +4% / 0.23 / 45% | +0% / -0.18 / 62% |

## Pool size (SYNTHETIC scenarios)

How many survivors should an equal-weight pool hold? Each pool holds equal money in k rules, traded back every 21 bars. `top k`: the first k survivors by screen score (`survivors.csv` order: the screen's full-seed out-of-sample Sharpe, best first). `family k`: k survivors round-robin across entry families (the best of each family, then the second best, ...). `random survivors`: 200 pools of k survivors drawn at random. `random k`: 200 pools of k rules drawn at random from all 7228 rules. A random kind shows the median over its draws, with the 10th to 90th percentile of the draws' median Sharpe in brackets. Over all 144 paths.

| k | top k: Sharpe median (p10) | top k: CAGR median / p10 | top k: worst DD | family k: Sharpe | random survivors: Sharpe (draws p10 to p90) | random k: Sharpe (draws p10 to p90) | random k: CAGR median / p10 | random k: worst DD |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.24 (-0.37) | +5% / -4% | 72% | 0.24 | 0.26 (0.21 to 0.35) | 0.12 (-0.10 to 0.26) | +3% / -1% | 37% |
| 3 | 0.35 (-0.35) | +7% / -2% | 57% | 0.37 | 0.30 (0.25 to 0.36) | 0.06 (-0.15 to 0.21) | +3% / -1% | 36% |
| 5 | 0.33 (-0.31) | +6% / -1% | 45% | 0.37 | 0.30 (0.26 to 0.35) | 0.08 (-0.05 to 0.20) | +3% / -1% | 31% |
| 10 | 0.34 (-0.31) | +6% / -1% | 39% | 0.36 | 0.31 (0.27 to 0.35) | 0.05 (-0.07 to 0.14) | +3% / -1% | 29% |
| 20 | 0.34 (-0.31) | +6% / -1% | 35% | 0.32 | 0.31 (0.28 to 0.34) | 0.04 (-0.03 to 0.12) | +3% / -1% | 26% |
| 50 | 0.32 (-0.33) | +5% / -1% | 31% | 0.32 | 0.32 | 0.04 (-0.02 to 0.10) | +3% / -1% | 25% |

Paired margins in Sharpe per path (95% bootstrap interval, paths resampled within shape; all 144 paths):

| k | top k - random k | family k - random k | random survivors - random k | top k - random survivors |
|---:|---:|---:|---:|---:|
| 1 | +0.22 (+0.18 to +0.25) | +0.22 (+0.18 to +0.25) | +0.22 (+0.20 to +0.24) | -0.00 (-0.04 to +0.03) |
| 3 | +0.35 (+0.32 to +0.38) | +0.34 (+0.31 to +0.37) | +0.29 (+0.27 to +0.32) | +0.05 (+0.03 to +0.07) |
| 5 | +0.30 (+0.27 to +0.32) | +0.32 (+0.29 to +0.34) | +0.26 (+0.24 to +0.28) | +0.03 (+0.02 to +0.05) |
| 10 | +0.33 (+0.30 to +0.35) | +0.32 (+0.30 to +0.35) | +0.30 (+0.27 to +0.32) | +0.03 (+0.02 to +0.04) |
| 20 | +0.32 (+0.30 to +0.35) | +0.31 (+0.29 to +0.33) | +0.30 (+0.27 to +0.32) | +0.03 (+0.02 to +0.03) |
| 50 | +0.30 (+0.28 to +0.32) | +0.30 (+0.28 to +0.32) | +0.30 (+0.28 to +0.32) | +0.00 (+0.00 to +0.00) |

By shape group: median Sharpe of the top k and of the random k (median draw), and the margin top k - random k (95% interval):

| k | rising (72 paths): top / random | rising: top - random | flat (24 paths): top / random | flat: top - random | falling (48 paths): top / random | falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.73 / 0.32 | +0.37 (+0.32 to +0.43) | 0.17 / 0.01 | +0.14 (+0.06 to +0.23) | -0.21 / -0.16 | +0.02 (-0.03 to +0.08) |
| 3 | 0.88 / 0.32 | +0.47 (+0.44 to +0.51) | 0.16 / -0.05 | +0.26 (+0.18 to +0.34) | -0.20 / -0.28 | +0.20 (+0.15 to +0.25) |
| 5 | 0.84 / 0.36 | +0.38 (+0.34 to +0.41) | 0.19 / -0.03 | +0.25 (+0.18 to +0.32) | -0.15 / -0.30 | +0.20 (+0.15 to +0.25) |
| 10 | 0.85 / 0.34 | +0.39 (+0.36 to +0.42) | 0.17 / -0.07 | +0.28 (+0.21 to +0.34) | -0.16 / -0.35 | +0.25 (+0.20 to +0.30) |
| 20 | 0.82 / 0.35 | +0.38 (+0.35 to +0.41) | 0.17 / -0.08 | +0.26 (+0.20 to +0.33) | -0.19 / -0.37 | +0.26 (+0.22 to +0.30) |
| 50 | 0.77 / 0.35 | +0.34 (+0.31 to +0.37) | 0.18 / -0.08 | +0.26 (+0.20 to +0.32) | -0.19 / -0.38 | +0.26 (+0.21 to +0.30) |

Chart: `docs/lab/report/gen_holdout_pools.svg` (left: median Sharpe by pool size for each kind, with the random draws' 10th-90th percentile; right: the margin top k - random k by shape group, with its 95% interval).

Noise check of the pool study: the round-19 shapes as round 19 ran them, against the same shapes with the in-phase noise on fresh seeds:

| k | round-19 shapes (84 paths): top / random | round-19 shapes: top - random | noise check (84 paths): top / random | noise check: top - random | noise check, rising (12 paths): top / random | noise check, rising: top - random | noise check, flat (24 paths): top / random | noise check, flat: top - random | noise check, falling (48 paths): top / random | noise check, falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | -0.01 / -0.04 | +0.16 (+0.11 to +0.20) | -0.06 / -0.07 | +0.10 (+0.06 to +0.15) | 0.76 / 0.28 | +0.45 (+0.33 to +0.58) | 0.00 / -0.07 | +0.07 (+0.01 to +0.15) | -0.19 / -0.20 | +0.03 (-0.03 to +0.09) |
| 3 | 0.05 / -0.11 | +0.30 (+0.26 to +0.34) | -0.01 / -0.18 | +0.27 (+0.24 to +0.31) | 0.87 / 0.23 | +0.66 (+0.55 to +0.77) | 0.05 / -0.17 | +0.25 (+0.18 to +0.31) | -0.16 / -0.32 | +0.19 (+0.14 to +0.25) |
| 5 | 0.09 / -0.08 | +0.29 (+0.25 to +0.32) | -0.01 / -0.19 | +0.23 (+0.19 to +0.27) | 0.83 / 0.28 | +0.57 (+0.50 to +0.65) | 0.02 / -0.14 | +0.19 (+0.13 to +0.26) | -0.20 / -0.34 | +0.16 (+0.11 to +0.21) |
| 10 | 0.06 / -0.13 | +0.32 (+0.29 to +0.36) | -0.00 / -0.24 | +0.28 (+0.25 to +0.32) | 0.89 / 0.28 | +0.61 (+0.53 to +0.70) | 0.05 / -0.19 | +0.24 (+0.18 to +0.30) | -0.22 / -0.40 | +0.22 (+0.17 to +0.27) |
| 20 | 0.05 / -0.13 | +0.32 (+0.29 to +0.35) | -0.03 / -0.25 | +0.27 (+0.23 to +0.30) | 0.88 / 0.29 | +0.58 (+0.50 to +0.67) | 0.03 / -0.18 | +0.22 (+0.17 to +0.27) | -0.27 / -0.40 | +0.21 (+0.17 to +0.25) |
| 50 | 0.08 / -0.13 | +0.31 (+0.28 to +0.34) | -0.05 / -0.25 | +0.24 (+0.21 to +0.27) | 0.90 / 0.30 | +0.57 (+0.49 to +0.65) | -0.01 / -0.17 | +0.20 (+0.15 to +0.25) | -0.34 / -0.42 | +0.18 (+0.14 to +0.22) |

## Results (SYNTHETIC scenarios, 144 holdout paths, best median Sharpe first)

| # | row | kind | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | `gen-family` | blend | 0.37 (-0.29 to 1.20) | +6% | -2% | 55% | 19% | 0/144 |
| 2 | `levered-survivor-pool-braked` (Levered survivor pool (braked)) | template | 0.35 (-0.31 to 1.12) | +6% | -1% | 31% | 12% | 0/144 |
| 3 | `survivor-pool-top-30-equal-weight` (Survivor pool (top 30, equal weight)) | template | 0.34 (-0.33 to 1.16) | +6% | -1% | 34% | 12% | 0/144 |
| 4 | `gen-top-20` | blend | 0.34 (-0.31 to 1.20) | +6% | -1% | 35% | 12% | 0/144 |
| 5 | `gen-top-10` | blend | 0.34 (-0.31 to 1.19) | +6% | -1% | 39% | 15% | 0/144 |
| 6 | `gen-top-5` | blend | 0.32 (-0.31 to 1.19) | +6% | -1% | 45% | 17% | 0/144 |
| 7 | `ew-survivors` (the 50 survivors, equal weight) | ew | 0.32 (-0.33 to 1.13) | +5% | -1% | 31% | 12% | 0/144 |
| 8 | `survivor-pool-concentrated-top-30-cap-2x` (Survivor pool, concentrated (top 30, cap 2x)) | template | 0.31 (-0.38 to 1.14) | +6% | -2% | 54% | 17% | 0/144 |
| 9 | `gen-decorrelated` | blend | 0.29 (-0.33 to 1.19) | +5% | -1% | 38% | 12% | 0/144 |
| 10 | `gen-shares` | blend | 0.28 (-0.31 to 1.20) | +5% | -1% | 33% | 11% | 0/144 |
| 11 | `survivor-breadth-timed-spy-top-30` (Survivor breadth-timed SPY (top 30)) | template | 0.28 (-0.33 to 0.99) | +6% | -3% | 62% | 24% | 0/144 |
| 12 | `group-survivors` (median survivor (50 rules)) | group | 0.27 (-0.31 to 1.02) | +5% | -1% | 78% | 14% | 1 of 50 rules |
| 13 | `gen-lev2-brake` | blend | 0.23 (-0.42 to 1.14) | +5% | -5% | 62% | 25% | 0/144 |
| 14 | `gen-vol20` | blend | 0.23 (-0.37 to 1.15) | +5% | -5% | 62% | 26% | 0/144 |
| 15 | `gen-lev2` | blend | 0.22 (-0.38 to 1.14) | +5% | -5% | 64% | 26% | 0/144 |
| 16 | `gen-vol25-brake` | blend | 0.22 (-0.41 to 1.13) | +5% | -5% | 58% | 25% | 0/144 |
| 17 | `survivor-pool-with-spy-core-40-60` (Survivor pool with SPY core (40/60)) | template | 0.20 (-0.40 to 1.00) | +4% | -4% | 56% | 21% | 0/144 |
| 18 | `capped-family-balanced` (Capped family-balanced) | template | 0.20 (-0.32 to 0.92) | +4% | -4% | 71% | 36% | 0/144 |
| 19 | `momentum-basket` (Momentum basket) | template | 0.17 (-0.41 to 0.73) | +4% | -7% | 73% | 44% | 0/144 |
| 20 | `guarded-aggressive` (Guarded aggressive) | template | 0.17 (-0.45 to 0.80) | +4% | -11% | 88% | 50% | 11/144 |
| 21 | `risk-balanced-momentum` (Risk-balanced momentum) | template | 0.16 (-0.41 to 0.88) | +4% | -5% | 75% | 38% | 1/144 |
| 22 | `survivor-pool-with-covered-call-core-40-60` (Survivor pool with covered-call core (40/60)) | template | 0.16 (-0.51 to 0.97) | +4% | -4% | 55% | 20% | 0/144 |
| 23 | `guarded-core-and-satellite-60-40` (Guarded core and satellite (60/40)) | template | 0.15 (-0.47 to 0.89) | +4% | -5% | 61% | 28% | 0/144 |
| 24 | `three-state-market-regime` (Three-state market regime) | template | 0.14 (-0.40 to 0.83) | +3% | -10% | 81% | 43% | 8/144 |
| 25 | `hold-spy` | reference | 0.14 (-0.45 to 0.85) | +3% | -9% | 86% | 37% | 18/144 |
| 26 | `slow-levered-trend-rider` (Slow levered trend rider) | template | 0.13 (-0.39 to 0.87) | +1% | -12% | 92% | 59% | 22/144 |
| 27 | `generated-survivors-core-and-satellite-60-40` (Generated survivors core and satellite (60/40)) | template | 0.13 (-0.56 to 0.94) | +3% | -1% | 30% | 12% | 0/144 |
| 28 | `slow-generated-survivors-core-and-satellite` (Slow generated survivors core and satellite) | template | 0.12 (-0.55 to 0.92) | +3% | -1% | 28% | 12% | 0/144 |
| 29 | `credit-confirmed-trend` (Credit-confirmed trend) | template | 0.12 (-0.49 to 0.84) | +3% | -7% | 81% | 41% | 1/144 |
| 30 | `survivor-pool-idle-cash-in-spy-trend-top-30` (Survivor pool, idle cash in SPY trend (top 30)) | template | 0.12 (-0.44 to 0.89) | +3% | -4% | 58% | 26% | 0/144 |
| 31 | `crash-aware-core-and-satellite-60-40` (Crash-aware core and satellite (60/40)) | template | 0.11 (-0.49 to 0.82) | +3% | -2% | 42% | 17% | 0/144 |
| 32 | `consensus_trend` | consensus | 0.09 (-0.47 to 0.90) | +4% | -1% | 32% | 13% | 0/144 |
| 33 | `group-all-rules` (median rule (all 7228)) | group | 0.09 (-0.47 to 0.69) | +3% | -1% | 98% | 15% | 445 of 7228 rules |
| 34 | `crash-aware-capped` (Crash-aware capped) | template | 0.09 (-0.43 to 0.98) | +3% | -3% | 49% | 21% | 0/144 |
| 35 | `family-balanced-aggressive` (Family-balanced aggressive) | template | 0.08 (-0.46 to 0.83) | +2% | -5% | 69% | 34% | 0/144 |
| 36 | `consensus_slow` | consensus | 0.08 (-0.45 to 0.77) | +4% | -2% | 53% | 18% | 0/144 |
| 37 | `slow-family-balanced-aggressive` (Slow family-balanced aggressive) | template | 0.08 (-0.43 to 0.80) | +2% | -5% | 69% | 36% | 0/144 |
| 38 | `consensus_lev_braked` | consensus | 0.08 (-0.49 to 0.90) | +3% | -7% | 82% | 37% | 1/144 |
| 39 | `levered-trend-rider` (Levered trend rider) | template | 0.08 (-0.48 to 0.79) | -0% | -16% | 94% | 57% | 20/144 |
| 40 | `gen-core-satellite` | blend | 0.08 (-0.56 to 0.81) | +3% | -1% | 26% | 11% | 0/144 |
| 41 | `group-random-50` (median random rule (50 rules)) | group | 0.07 (-0.47 to 0.69) | +3% | -2% | 95% | 15% | 4 of 50 rules |
| 42 | `gen-risk-off` | blend | 0.07 (-0.50 to 0.94) | +3% | -1% | 32% | 13% | 0/144 |
| 43 | `consensus_lev` | consensus | 0.07 (-0.52 to 0.86) | +2% | -8% | 88% | 42% | 2/144 |
| 44 | `hold-qqq` | reference | 0.06 (-0.47 to 0.93) | +2% | -9% | 90% | 40% | 20/144 |
| 45 | `crash-aware-leverage` (Crash-aware leverage) | template | 0.06 (-0.52 to 0.95) | +3% | -4% | 58% | 23% | 0/144 |
| 46 | `aggressive-with-diversified-risk-off` (Aggressive with diversified risk-off) | template | 0.06 (-0.50 to 0.90) | -1% | -15% | 94% | 54% | 25/144 |
| 47 | `core-and-satellite-60-40` (Core and satellite (60/40)) | template | 0.02 (-0.56 to 0.70) | +1% | -6% | 71% | 33% | 0/144 |
| 48 | `ew-random-50` (the random 50, equal weight) | ew | 0.02 (-0.62 to 0.75) | +3% | -1% | 29% | 10% | 0/144 |
| 49 | `ew-all-rules` (all 7228 rules, equal weight) | ew | 0.02 (-0.62 to 0.75) | +3% | -1% | 25% | 9% | 0/144 |
| 50 | `consensus_calls` | consensus | -0.07 (-0.55 to 0.80) | +2% | -3% | 56% | 23% | 0/144 |
| 51 | `call-overwriter` (Call overwriter) | template | -0.08 (-0.51 to 0.81) | -0% | -6% | 68% | 33% | 0/144 |
| 52 | `consensus_itm_calls` | consensus | -0.11 (-0.71 to 0.45) | -2% | -12% | 87% | 48% | 10/144 |

## Median Sharpe by shape (SYNTHETIC scenarios)

| row | sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.02 | -0.40 | -0.11 | 0.46 | -0.44 | -0.44 | 0.03 | 0.79 | 0.69 | 0.86 | 0.29 | 0.27 |
| `hold-qqq` | 0.03 | -0.41 | -0.12 | 0.47 | -0.47 | -0.44 | 0.04 | 0.93 | 0.71 | 0.95 | 0.10 | 0.07 |
| `ew-survivors` | 0.03 | -0.25 | 0.69 | 0.91 | -0.42 | -0.19 | 0.44 | 0.97 | 0.78 | 1.47 | 0.19 | 0.10 |
| `ew-random-50` | -0.24 | -0.59 | 0.28 | 0.25 | -0.86 | -0.30 | 0.16 | 0.73 | 0.44 | 1.14 | -0.08 | -0.05 |
| `ew-all-rules` | -0.25 | -0.57 | 0.39 | 0.28 | -0.84 | -0.24 | 0.22 | 0.72 | 0.45 | 1.18 | -0.09 | -0.09 |
| `gen-family` | 0.04 | -0.25 | 0.52 | 1.02 | -0.38 | -0.15 | 0.42 | 0.97 | 0.76 | 1.55 | 0.15 | 0.14 |
| `levered-survivor-pool-braked` | 0.02 | -0.24 | 0.70 | 0.87 | -0.38 | -0.20 | 0.42 | 0.96 | 0.82 | 1.54 | 0.25 | 0.12 |
| `consensus_trend` | -0.10 | -0.34 | 0.46 | 0.25 | -0.76 | -0.16 | 0.33 | 0.84 | 0.59 | 1.00 | -0.00 | -0.12 |
| `group-survivors` | -0.02 | -0.21 | 0.55 | 0.78 | -0.34 | -0.11 | 0.36 | 0.84 | 0.63 | 1.27 | 0.16 | 0.10 |
| `group-random-50` | -0.16 | -0.29 | 0.25 | 0.31 | -0.53 | -0.16 | 0.14 | 0.55 | 0.37 | 0.75 | -0.05 | 0.00 |
| `group-all-rules` | -0.15 | -0.32 | 0.26 | 0.26 | -0.50 | -0.14 | 0.15 | 0.54 | 0.35 | 0.83 | -0.04 | 0.01 |

Paired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):

| sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| +0.17 | +0.11 | +0.28 | +0.52 | +0.19 | +0.05 | +0.23 | +0.30 | +0.27 | +0.44 | +0.22 | +0.12 |

## Survivors vs random: tests (SYNTHETIC scenarios)

| test | value | 95% interval | p | outside noise |
|---|---:|---|---:|---|
| paired path bootstrap, mean Sharpe (survivors - random 50) | +0.241 | +0.222 to +0.260 | < 0.001 | yes |
| paired path bootstrap, equal-weight Sharpe (survivors - random 50) | +0.316 | +0.292 to +0.341 | < 0.001 | yes |
| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | 0.279 | subsets 0.024 to 0.115 (median 0.072) | < 0.001 | yes |
| the same for the random 50 (sanity check) | 0.068 | subsets 0.022 to 0.115 | 0.553 | no |
| Spearman screen vs holdout, survivors + random 50 | 0.73 | | | |
| Spearman screen vs holdout, all rules | 0.61 | | | |
| Spearman screen vs holdout, survivors only | 0.07 | | | |
| Spearman screen vs holdout, random 50 only | 0.43 | | | |

The paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the 12 seeds of a shape as independent draws of it; with only 12 shapes the interval says nothing about shapes this test does not include.

## The survivors and the random 50 (SYNTHETIC scenarios)

Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the 144 paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.

| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| survivor | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… | 0.73 | 100 | 0.24 | 88 | +5% | 72% | 0/144 |
| survivor | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.78 | 100 | 0.35 | 98 | +7% | 45% | 0/144 |
| survivor | gen_6416 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · pro… | 0.76 | 100 | 0.34 | 98 | +8% | 71% | 0/144 |
| survivor | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.79 | 100 | 0.22 | 84 | +5% | 48% | 0/144 |
| survivor | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.78 | 100 | 0.33 | 97 | +5% | 31% | 0/144 |
| survivor | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.79 | 100 | 0.23 | 86 | +5% | 41% | 0/144 |
| survivor | gen_6265 | SuperTrend 10/3 ATR trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.74 | 100 | 0.31 | 96 | +6% | 39% | 0/144 |
| survivor | gen_6706 | NR7 narrow-range breakout · VIX below VIX3M · vol target 20% · profit… | 0.75 | 100 | 0.33 | 98 | +7% | 68% | 0/144 |
| survivor | gen_6245 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.72 | 99 | 0.21 | 82 | +5% | 38% | 0/144 |
| survivor | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… | 0.82 | 100 | 0.25 | 88 | +5% | 37% | 0/144 |
| survivor | gen_6219 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.75 | 100 | 0.22 | 85 | +5% | 30% | 0/144 |
| survivor | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… | 0.66 | 99 | 0.37 | 99 | +5% | 35% | 0/144 |
| survivor | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.72 | 100 | 0.32 | 97 | +5% | 39% | 0/144 |
| survivor | gen_6375 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · vol target 10%… | 0.74 | 100 | 0.34 | 98 | +5% | 34% | 0/144 |
| survivor | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… | 0.72 | 99 | 0.30 | 95 | +6% | 64% | 0/144 |
| survivor | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.72 | 100 | 0.27 | 92 | +5% | 29% | 0/144 |
| survivor | gen_6244 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · profit… | 0.76 | 100 | 0.30 | 95 | +5% | 27% | 0/144 |
| survivor | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… | 0.77 | 100 | 0.29 | 95 | +6% | 66% | 0/144 |
| survivor | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … | 0.73 | 100 | 0.35 | 98 | +5% | 48% | 0/144 |
| survivor | gen_6218 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · drawdo… | 0.72 | 99 | 0.22 | 83 | +5% | 34% | 0/144 |
| survivor | gen_6388 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · ATR risk 2% · time s… | 0.68 | 99 | 0.40 | 100 | +6% | 47% | 0/144 |
| survivor | gen_6726 | NR7 narrow-range breakout · HYG/IEF above 50d SMA · vol target 10% · … | 0.60 | 97 | 0.36 | 99 | +5% | 33% | 0/144 |
| survivor | gen_6515 | Vortex(14) VI+ over VI- · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.62 | 98 | 0.27 | 92 | +5% | 34% | 0/144 |
| survivor | gen_6681 | NR7 narrow-range breakout · VIX below VIX3M · equal weight · signal f… | 0.69 | 99 | 0.21 | 82 | +5% | 73% | 0/144 |
| survivor | gen_6246 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.71 | 99 | 0.23 | 85 | +4% | 39% | 0/144 |
| survivor | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.69 | 99 | 0.19 | 78 | +4% | 52% | 0/144 |
| survivor | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.65 | 99 | 0.26 | 91 | +5% | 32% | 0/144 |
| survivor | gen_6372 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · equal weight · chand… | 0.63 | 98 | 0.25 | 89 | +5% | 64% | 0/144 |
| survivor | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.66 | 99 | 0.38 | 99 | +5% | 30% | 0/144 |
| survivor | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… | 0.71 | 99 | 0.36 | 99 | +7% | 56% | 0/144 |
| survivor | gen_4525 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.69 | 99 | 0.26 | 91 | +5% | 47% | 0/144 |
| survivor | gen_6529 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · time stop ·… | 0.74 | 100 | 0.27 | 91 | +5% | 52% | 0/144 |
| survivor | gen_6205 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 20% · profit… | 0.74 | 100 | 0.26 | 91 | +5% | 57% | 0/144 |
| survivor | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.59 | 97 | 0.30 | 95 | +6% | 46% | 0/144 |
| survivor | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… | 0.78 | 100 | 0.30 | 95 | +5% | 31% | 0/144 |
| survivor | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.69 | 99 | 0.27 | 92 | +5% | 28% | 0/144 |
| survivor | gen_6561 | Vortex(14) VI+ over VI- · VIX below VIX3M · vol target 20% · profit-t… | 0.72 | 99 | 0.36 | 99 | +7% | 78% | 1/144 |
| survivor | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… | 0.90 | 100 | 0.30 | 95 | +5% | 36% | 0/144 |
| survivor | gen_6528 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · time stop ·… | 0.68 | 99 | 0.23 | 85 | +4% | 30% | 0/144 |
| survivor | gen_6203 | SuperTrend 10/3 ATR trend · VIX below VIX3M · equal weight · time sto… | 0.68 | 99 | 0.25 | 89 | +5% | 56% | 0/144 |
| survivor | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.67 | 99 | 0.30 | 95 | +4% | 42% | 0/144 |
| survivor | gen_6373 | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · ATR… | 0.73 | 100 | 0.25 | 89 | +5% | 68% | 0/144 |
| survivor | gen_6376 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · ATR risk 2% · … | 0.66 | 99 | 0.27 | 92 | +4% | 24% | 0/144 |
| survivor | gen_6318 | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.68 | 99 | 0.16 | 69 | +4% | 37% | 0/144 |
| survivor | gen_6361 | Parabolic SAR 0.02/0.2 trend · HYG/IEF above 50d SMA · vol target 20%… | 0.67 | 99 | 0.25 | 89 | +5% | 44% | 0/144 |
| survivor | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.65 | 99 | 0.21 | 82 | +4% | 28% | 0/144 |
| survivor | gen_6527 | Vortex(14) VI+ over VI- · VIX below VIX3M · vol target 10% · profit-t… | 0.71 | 99 | 0.32 | 97 | +5% | 32% | 0/144 |
| survivor | gen_6571 | Vortex(14) VI+ over VI- · VIX below VIX3M · ATR risk 2% · signal flip… | 0.66 | 99 | 0.23 | 86 | +5% | 32% | 0/144 |
| survivor | gen_6262 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.68 | 99 | 0.19 | 78 | +5% | 27% | 0/144 |
| survivor | gen_6552 | Vortex(14) VI+ over VI- · HYG/IEF above 50d SMA · vol target 20% · pr… | 0.58 | 96 | 0.23 | 86 | +5% | 43% | 0/144 |
| random | gen_0188 | TSMOM 126d · SPY above 200d SMA · ATR risk 2% · time stop · SPY + cov… | 0.48 | 88 | 0.08 | 46 | +3% | 25% | 0/144 |
| random | gen_0429 | SMA 50/200 cross · SPY above 200d SMA · equal weight · drawdown floor… | 0.29 | 57 | 0.06 | 42 | +3% | 47% | 0/144 |
| random | gen_0853 | IBS dip in uptrend · VIX below VIX3M · vol target 20% · signal flip ·… | 0.28 | 55 | 0.22 | 83 | +5% | 47% | 0/144 |
| random | gen_1122 | TSMOM 21/126 agreement · no filter · equal weight · signal flip · SPY… | 0.33 | 64 | -0.09 | 12 | +2% | 48% | 0/144 |
| random | gen_1233 | TSMOM 12-1 month · HYG/IEF above 50d SMA · ATR risk 2% · chandelier 3… | 0.14 | 32 | 0.25 | 89 | +5% | 25% | 0/144 |
| random | gen_1335 | TSMOM 63d accelerating · SPY above 200d SMA · ATR risk 2% · signal fl… | 0.42 | 79 | 0.09 | 49 | +3% | 23% | 0/144 |
| random | gen_1421 | TSMOM 63d accelerating · SPY above 200d SMA · equal weight · signal f… | 0.09 | 24 | -0.28 | 3 | -1% | 66% | 0/144 |
| random | gen_1810 | Sector breadth 6 of 9 above 200d · no filter · ATR risk 2% · chandeli… | 0.46 | 85 | 0.17 | 71 | +4% | 34% | 0/144 |
| random | gen_1914 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… | 0.32 | 62 | 0.04 | 38 | +2% | 69% | 0/144 |
| random | gen_2054 | TSMOM 252d · HYG/IEF above 50d SMA · vol target 10% · drawdown floor … | -0.00 | 14 | -0.04 | 19 | +2% | 30% | 0/144 |
| random | gen_2117 | SMA 50/200 cross · SPY above 200d SMA · ATR risk 2% · chandelier 3x A… | 0.19 | 39 | -0.02 | 23 | +3% | 25% | 0/144 |
| random | gen_2148 | Donchian 55/20 breakout · SPY above 200d SMA · equal weight · chandel… | 0.24 | 48 | -0.07 | 15 | +2% | 34% | 0/144 |
| random | gen_2344 | TSMOM 252d · SPY above 200d SMA · vol target 20% · profit-take 15% th… | 0.21 | 43 | 0.12 | 59 | +4% | 51% | 0/144 |
| random | gen_2423 | SMA 50/200 cross · SPY within 10% of 1y high · vol target 20% · profi… | 0.25 | 50 | 0.31 | 96 | +6% | 53% | 0/144 |
| random | gen_2613 | Dual momentum 126d vs IEF · SPY 20d vol below 1y median · equal weigh… | 0.33 | 64 | 0.28 | 93 | +5% | 46% | 0/144 |
| random | gen_2836 | TSMOM 252d · HYG/IEF above 50d SMA · vol target 10% · time stop · 2x … | 0.14 | 32 | 0.19 | 77 | +4% | 28% | 0/144 |
| random | gen_2839 | TSMOM 252d · SPY above 200d SMA · vol target 10% · ATR trail 3x · 2x … | 0.23 | 47 | 0.07 | 43 | +3% | 33% | 0/144 |
| random | gen_2873 | TSMOM 252d · HYG/IEF above 50d SMA · vol target 20% · time stop · QQQ… | 0.28 | 54 | 0.10 | 51 | +3% | 62% | 0/144 |
| random | gen_3277 | TSMOM 21/126 agreement · SPY 20d vol below 1y median · vol target 20%… | 0.44 | 82 | 0.12 | 58 | +3% | 36% | 0/144 |
| random | gen_3376 | TSMOM 12-1 month · SPY above 200d SMA · equal weight · signal flip · … | 0.13 | 30 | -0.17 | 7 | -2% | 76% | 1/144 |
| random | gen_3574 | Keltner 20/2 ATR breakout · VIX below VIX3M · equal weight · signal f… | 0.19 | 40 | -0.08 | 13 | +2% | 58% | 0/144 |
| random | gen_3732 | Sector breadth 6 of 9 above 200d · SPY 20d vol below 1y median · ATR … | 0.32 | 62 | 0.19 | 78 | +4% | 23% | 0/144 |
| random | gen_3886 | Donchian 55/20 breakout · SPY above 200d SMA · vol target 20% · ATR t… | 0.16 | 35 | -0.00 | 27 | +2% | 34% | 0/144 |
| random | gen_3920 | 52-week high breakout · VIX below VIX3M · vol target 20% · ATR trail … | 0.01 | 15 | -0.01 | 26 | +2% | 45% | 0/144 |
| random | gen_3967 | TSMOM 126d · no filter · vol target 20% · profit-take 15% then trail … | 0.63 | 98 | 0.13 | 62 | +4% | 60% | 0/144 |
| random | gen_4172 | Bollinger 20/2 breakout · no filter · equal weight · signal flip · SP… | 0.34 | 65 | 0.07 | 45 | +3% | 61% | 0/144 |
| random | gen_4220 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 20% · dr… | 0.41 | 77 | 0.13 | 61 | +3% | 48% | 0/144 |
| random | gen_4418 | ADX(14) above 25 with +DI over -DI · VIX below VIX3M · vol target 20%… | 0.17 | 37 | -0.02 | 22 | +2% | 62% | 0/144 |
| random | gen_4565 | Aroon(25) up over down · SPY within 10% of 1y high · ATR risk 2% · ch… | 0.11 | 27 | 0.06 | 43 | +3% | 20% | 0/144 |
| random | gen_4672 | Ichimoku 9/26/52 above cloud · SPY 20d vol below 1y median · ATR risk… | 0.39 | 74 | 0.29 | 94 | +5% | 34% | 0/144 |
| random | gen_4709 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 10% · pro… | 0.33 | 64 | 0.19 | 77 | +4% | 29% | 0/144 |
| random | gen_4792 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · equal weight … | 0.28 | 55 | 0.24 | 87 | +4% | 48% | 0/144 |
| random | gen_5279 | Global equities momentum 63d top 2 · no filter · inverse vol 63d · sa… | 0.27 | 53 | 0.22 | 84 | +5% | 77% | 1/144 |
| random | gen_5381 | Global equities momentum 252d top 2 · no filter · inverse vol 63d · s… | 0.02 | 15 | 0.15 | 68 | +3% | 71% | 0/144 |
| random | gen_5544 | Relative strength 126d top 2 + absolute momentum · no filter · equal … | 0.23 | 47 | -0.06 | 16 | -0% | 69% | 0/144 |
| random | gen_5608 | Relative strength 252d top 3 + absolute momentum · no filter · equal … | 0.04 | 18 | 0.19 | 77 | +3% | 54% | 0/144 |
| random | gen_5816 | GTAA 252d top 2 above 10-month SMA · no filter · equal weight · safe … | -0.04 | 11 | 0.00 | 28 | +2% | 69% | 0/144 |
| random | gen_5869 | GTAA 1-3-6-12 blend top 2 above 10-month SMA · no filter · inverse vo… | 0.12 | 29 | -0.02 | 22 | +1% | 74% | 0/144 |
| random | gen_6192 | All assets held (no timing) · no filter · equal weight · safe asset c… | 0.19 | 39 | 0.14 | 65 | +3% | 72% | 0/144 |
| random | gen_6262 | SuperTrend 10/3 ATR trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.68 | 99 | 0.19 | 78 | +5% | 27% | 0/144 |
| random | gen_6335 | SuperTrend 10/3 ATR trend · SPY within 10% of 1y high · vol target 10… | -0.02 | 12 | -0.00 | 27 | +2% | 37% | 0/144 |
| random | gen_6347 | SuperTrend 10/3 ATR trend · SPY 20d vol below 1y median · vol target … | 0.43 | 81 | 0.02 | 32 | +3% | 34% | 0/144 |
| random | gen_6367 | Parabolic SAR 0.02/0.2 trend · no filter · equal weight · time stop ·… | 0.38 | 71 | 0.07 | 45 | +2% | 87% | 9/144 |
| random | gen_6480 | Parabolic SAR 0.02/0.2 trend · no filter · equal weight · time stop ·… | -0.40 | 1 | -0.60 | 1 | -8% | 95% | 32/144 |
| random | gen_6631 | Vortex(14) VI+ over VI- · SPY within 10% of 1y high · vol target 20% … | 0.18 | 38 | 0.06 | 42 | +3% | 41% | 0/144 |
| random | gen_6679 | NR7 narrow-range breakout · SPY above 200d SMA · ATR risk 2% · time s… | 0.39 | 74 | 0.15 | 68 | +4% | 29% | 0/144 |
| random | gen_6856 | Within 5% of 52-week high · VIX below VIX3M · ATR risk 2% · signal fl… | 0.20 | 41 | 0.20 | 80 | +4% | 30% | 0/144 |
| random | gen_6994 | Bollinger squeeze 126d low breakout · no filter · ATR risk 2% · chand… | -0.21 | 3 | 0.03 | 35 | +3% | 16% | 0/144 |
| random | gen_7074 | Bollinger squeeze 126d low breakout · SPY 20d vol below 1y median · A… | 0.28 | 56 | 0.09 | 48 | +3% | 11% | 0/144 |
| random | gen_7185 | Double 7s dip in uptrend · no filter · equal weight · time stop · QQQ… | 0.13 | 30 | -0.02 | 24 | +3% | 44% | 0/144 |

Chart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).
