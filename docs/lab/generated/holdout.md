# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The 7 round-19 shapes (seeds 13001-13012) and the 5 round-20 shapes (seeds 17001-17012) below were fixed from first principles before their first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.

Command: `bm-lab generate --holdout` (1922 s)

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
- **Rows**: buy-and-hold SPY and QQQ; the 50 survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the 20 allocator templates; the 6 consensus catalog rules; the control: 50 rules drawn at random from all 6197 generated rules (seed `0x4f1d202600190050`, drawn once, 0 of them survivors); and every generated rule. The survivors, the random 50 and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every 21 bars, no cost beyond each rule's own. The pool-size study adds equal-weight pools of [1, 3, 5, 10, 20, 50] rules (see below).
- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of 75% or more). The "median survivor" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).
- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape 10000 times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the paths, and the survivors' mean is set against 10000 random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.

## Summary (SYNTHETIC scenarios)

- **Survivors vs the random 50, rule by rule**: median holdout Sharpe 0.29 (median survivor) vs 0.12 (median random rule) vs 0.09 (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **0.19** (95% interval 0.17 to 0.21, one-sided p < 0.001): outside noise.
- **As portfolios**: equal-weight survivors Sharpe 0.32 (CAGR +5% median, -1% p10), random 50 0.09 (+3% / -1%), all rules 0.02 (+3% / -1%). Per path the survivors' portfolio beats the random one by 0.24 Sharpe (95% interval 0.21 to 0.27, p < 0.001): outside noise.
- **Against every random 50**: the survivors' mean holdout Sharpe 0.27 sits against random 50-rule subsets of all rules at a median of 0.07 (95% of subsets between 0.02 and 0.11); p = < 0.001 that a random subset does at least as well. The random 50 drawn for the control: 0.10 (p 0.076).
- **Regression to the mean**: on the screen the survivors' median percentile among all rules is 99 (they were picked from the top); on the holdout it is 95, and 34 of 50 stay in the top 10%.
- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe 0.24 for the top 50, 0.24 for the top 100, 0.23 for the top 500, 0.20 for the top 1000, 0.01 for the bottom half. Holdout Sharpe above hold SPY's (0.14): 47 of 50 survivors, 23 of 50 random rules, 2240 of 6197 rules.
- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: 0.61 over the survivors and the random 50, 0.61 over all 6197 rules, -0.16 within the survivors, 0.60 within the random 50.
- Reference: `hold-spy` Sharpe 0.14, CAGR +3% / p10 -9%, worst DD 86%, 18 blow-ups.
- Reference: `hold-qqq` Sharpe 0.06, CAGR +2% / p10 -9%, worst DD 90%, 20 blow-ups.
- Leverage without margin (round 21): `consensus_itm_calls` Sharpe -0.11, CAGR -2% / p10 -12%, worst DD 87%, 10 blow-ups; `gen-lev2-brake` Sharpe 0.27, CAGR +5% / p10 -5%, worst DD 58%, 0 blow-ups; `consensus_trend` Sharpe 0.09, CAGR +4% / p10 -1%, worst DD 32%, 0 blow-ups. The calls are paid in full from cash (valid in the app); `gen-lev2-brake` borrows (lab only).
- Holdout best survivor blend: `gen-top-10` Sharpe 0.34, CAGR +5% / p10 -1%, worst DD 32%, 0 blow-ups.
- Holdout best template: `survivor-pool-top-30-equal-weight` Sharpe 0.31, CAGR +5% / p10 -1%, worst DD 30%, 0 blow-ups.
- Holdout best consensus rule: `consensus_trend` Sharpe 0.09, CAGR +4% / p10 -1%, worst DD 32%, 0 blow-ups.
- Holdout best survivor: `gen_4816` Sharpe 0.44, CAGR +8% / p10 -6%, worst DD 79%, 1 blow-ups.
- Holdout best random rule: `gen_4808` Sharpe 0.35, CAGR +5% / p10 -0%, worst DD 34%, 0 blow-ups.

## By shape group (SYNTHETIC scenarios)

Every shape sits in a group fixed by design: rising `whipsaw_bull`, `nineties_bull`, `low_vol_grind`, `recovery_bull`, `rising_rates_bull`, `rotation_led`; flat `sideways_decade`, `trend_flip_yearly`; falling `stagflation_grind`, `meltup_collapse`, `slow_bleed_bear`, `japan_decline`. "Round-19 shapes" are the 84 paths of round 19 (they reproduce its numbers); the noise check is the round-19 shapes with the in-phase noise on fresh seeds (not in "all shapes").

Median Sharpe (over the cash yield, median over paths; the best blend, template and consensus rule by all shapes):

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.14 | -0.11 | 0.67 | 0.60 | 0.02 | -0.39 | -0.12 |
| `hold-qqq` | 0.06 | -0.14 | 0.71 | 0.53 | 0.03 | -0.38 | -0.12 |
| `ew-survivors` | 0.32 | 0.05 | 0.68 | 0.76 | 0.17 | -0.19 | -0.09 |
| `ew-random-50` | 0.09 | -0.07 | 0.45 | 0.39 | -0.04 | -0.33 | -0.15 |
| `ew-all-rules` | 0.02 | -0.14 | 0.43 | 0.35 | -0.10 | -0.41 | -0.27 |
| `gen-top-10` | 0.34 | 0.04 | 0.68 | 0.77 | 0.10 | -0.15 | -0.03 |
| `survivor-pool-top-30-equal-weight` | 0.31 | 0.04 | 0.66 | 0.78 | 0.15 | -0.19 | -0.09 |
| `consensus_trend` | 0.09 | -0.06 | 0.59 | 0.40 | 0.02 | -0.27 | -0.12 |
| `group-survivors` | 0.29 | 0.08 | 0.58 | 0.63 | 0.15 | -0.11 | -0.05 |
| `group-random-50` | 0.12 | -0.03 | 0.36 | 0.29 | 0.01 | -0.18 | -0.08 |
| `group-all-rules` | 0.09 | -0.06 | 0.33 | 0.30 | -0.00 | -0.18 | -0.11 |

CAGR median / 10th percentile, and the worst drawdown of any path:

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | +3% / -9%, DD 86% | -3% / -10%, DD 86% | +9% / +6%, DD 45% | +11% / +6%, DD 45% | +1% / -1%, DD 48% | -6% / -12%, DD 86% | -3% / -9%, DD 81% |
| `hold-qqq` | +2% / -9%, DD 90% | -4% / -10%, DD 90% | +10% / +2%, DD 50% | +11% / +2%, DD 50% | +1% / -2%, DD 53% | -7% / -13%, DD 90% | -3% / -11%, DD 87% |
| `ew-survivors` | +5% / -1%, DD 29% | +3% / -2%, DD 29% | +8% / +3%, DD 19% | +8% / +3%, DD 19% | +3% / +1%, DD 18% | +1% / -2%, DD 29% | +2% / -2%, DD 31% |
| `ew-random-50` | +3% / -1%, DD 25% | +2% / -1%, DD 25% | +5% / +2%, DD 13% | +5% / +2%, DD 16% | +2% / +0%, DD 25% | +1% / -2%, DD 21% | +2% / -1%, DD 23% |
| `group-survivors` | +5% / -1%, DD 79% | +3% / -2%, DD 79% | +7% / +2%, DD 51% | +8% / +2%, DD 51% | +3% / +0%, DD 63% | +2% / -3%, DD 79% | +2% / -3%, DD 71% |
| `group-random-50` | +3% / -1%, DD 82% | +2% / -2%, DD 82% | +5% / +1%, DD 61% | +5% / +0%, DD 82% | +2% / -1%, DD 74% | +1% / -3%, DD 78% | +2% / -2%, DD 79% |

Survivors vs random by path set (paired path bootstrap, 95% interval; random-subset p; Spearman of screen and holdout Sharpe):

| test | all shapes | round-19 shapes | round-20 shapes | rising | flat | falling | noise check |
|---|---:|---:|---:|---:|---:|---:|---:|
| survivors - random 50, mean Sharpe per path | +0.19 (+0.17 to +0.21) | +0.17 (+0.15 to +0.20) | +0.22 (+0.20 to +0.25) | +0.26 (+0.24 to +0.29) | +0.17 (+0.12 to +0.21) | +0.10 (+0.07 to +0.14) | +0.09 (+0.06 to +0.11) |
| equal-weight survivors - equal-weight random 50 | +0.24 (+0.21 to +0.27) | +0.26 (+0.22 to +0.29) | +0.22 (+0.18 to +0.26) | +0.29 (+0.25 to +0.32) | +0.21 (+0.15 to +0.27) | +0.18 (+0.14 to +0.23) | +0.17 (+0.14 to +0.21) |
| survivors' mean holdout Sharpe (random subsets' median), p | 0.27 (0.07), p < 0.001 | 0.07 (-0.08), p < 0.001 | 0.57 (0.31), p < 0.001 | 0.60 (0.29), p < 0.001 | 0.15 (-0.02), p < 0.001 | -0.11 (-0.20), p < 0.001 | -0.05 (-0.12), p 0.002 |
| Spearman, all rules | 0.61 | 0.56 | 0.50 | 0.60 | 0.59 | 0.35 | 0.43 |
| Spearman, within the survivors | -0.16 | -0.14 | -0.11 | -0.12 | -0.06 | -0.02 | -0.03 |
| median holdout Sharpe, top 50 / bottom half by screen | 0.24 / 0.01 | 0.06 / -0.13 | 0.52 / 0.26 | 0.54 / 0.21 | 0.13 / -0.08 | -0.11 / -0.22 | -0.07 / -0.17 |
| median rule's holdout Sharpe (all rules) | 0.09 | -0.06 | 0.33 | 0.30 | -0.00 | -0.18 | -0.11 |

## Pool size (SYNTHETIC scenarios)

How many survivors should an equal-weight pool hold? Each pool holds equal money in k rules, traded back every 21 bars. `top k`: the first k survivors by screen score (`survivors.csv` order: the screen's full-seed out-of-sample Sharpe, best first). `family k`: k survivors round-robin across entry families (the best of each family, then the second best, ...). `random survivors`: 200 pools of k survivors drawn at random. `random k`: 200 pools of k rules drawn at random from all 6197 rules. A random kind shows the median over its draws, with the 10th to 90th percentile of the draws' median Sharpe in brackets. Over all 144 paths.

| k | top k: Sharpe median (p10) | top k: CAGR median / p10 | top k: worst DD | family k: Sharpe | random survivors: Sharpe (draws p10 to p90) | random k: Sharpe (draws p10 to p90) | random k: CAGR median / p10 | random k: worst DD |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.24 (-0.37) | +5% / -4% | 72% | 0.24 | 0.30 (0.19 to 0.36) | 0.11 (-0.08 to 0.27) | +3% / -1% | 43% |
| 3 | 0.26 (-0.28) | +5% / -1% | 47% | 0.26 | 0.30 (0.24 to 0.37) | 0.06 (-0.13 to 0.21) | +3% / -1% | 35% |
| 5 | 0.28 (-0.30) | +5% / -1% | 40% | 0.31 | 0.31 (0.26 to 0.38) | 0.06 (-0.10 to 0.17) | +3% / -1% | 33% |
| 10 | 0.34 (-0.29) | +5% / -1% | 32% | 0.31 | 0.32 (0.27 to 0.36) | 0.04 (-0.08 to 0.14) | +3% / -1% | 29% |
| 20 | 0.33 (-0.32) | +6% / -1% | 35% | 0.30 | 0.33 (0.29 to 0.35) | 0.05 (-0.04 to 0.13) | +3% / -1% | 27% |
| 50 | 0.32 (-0.38) | +5% / -1% | 29% | 0.32 | 0.32 | 0.04 (-0.03 to 0.09) | +3% / -1% | 26% |

Paired margins in Sharpe per path (95% bootstrap interval, paths resampled within shape; all 144 paths):

| k | top k - random k | family k - random k | random survivors - random k | top k - random survivors |
|---:|---:|---:|---:|---:|
| 1 | +0.21 (+0.18 to +0.25) | +0.21 (+0.18 to +0.25) | +0.21 (+0.19 to +0.23) | +0.01 (-0.03 to +0.04) |
| 3 | +0.30 (+0.27 to +0.32) | +0.27 (+0.25 to +0.30) | +0.27 (+0.25 to +0.29) | +0.03 (+0.01 to +0.05) |
| 5 | +0.30 (+0.27 to +0.32) | +0.30 (+0.27 to +0.32) | +0.29 (+0.26 to +0.31) | +0.01 (-0.00 to +0.03) |
| 10 | +0.31 (+0.28 to +0.34) | +0.30 (+0.27 to +0.32) | +0.30 (+0.27 to +0.32) | +0.01 (+0.00 to +0.03) |
| 20 | +0.30 (+0.28 to +0.33) | +0.30 (+0.27 to +0.32) | +0.29 (+0.27 to +0.31) | +0.01 (+0.01 to +0.02) |
| 50 | +0.30 (+0.28 to +0.32) | +0.30 (+0.28 to +0.32) | +0.30 (+0.28 to +0.32) | +0.00 (+0.00 to +0.00) |

By shape group: median Sharpe of the top k and of the random k (median draw), and the margin top k - random k (95% interval):

| k | rising (72 paths): top / random | rising: top - random | flat (24 paths): top / random | flat: top - random | falling (48 paths): top / random | falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.73 / 0.31 | +0.36 (+0.31 to +0.42) | 0.17 / 0.02 | +0.13 (+0.04 to +0.22) | -0.21 / -0.16 | +0.03 (-0.03 to +0.09) |
| 3 | 0.78 / 0.33 | +0.35 (+0.32 to +0.39) | 0.21 / -0.04 | +0.30 (+0.23 to +0.37) | -0.12 / -0.26 | +0.21 (+0.16 to +0.26) |
| 5 | 0.79 / 0.33 | +0.35 (+0.31 to +0.38) | 0.13 / -0.05 | +0.29 (+0.22 to +0.36) | -0.16 / -0.31 | +0.23 (+0.17 to +0.28) |
| 10 | 0.77 / 0.32 | +0.37 (+0.34 to +0.40) | 0.10 / -0.07 | +0.28 (+0.20 to +0.35) | -0.15 / -0.33 | +0.24 (+0.19 to +0.28) |
| 20 | 0.78 / 0.34 | +0.36 (+0.33 to +0.39) | 0.16 / -0.06 | +0.26 (+0.20 to +0.32) | -0.20 / -0.35 | +0.24 (+0.19 to +0.28) |
| 50 | 0.76 / 0.34 | +0.35 (+0.32 to +0.38) | 0.17 / -0.09 | +0.25 (+0.20 to +0.31) | -0.19 / -0.37 | +0.24 (+0.20 to +0.29) |

Chart: `docs/lab/report/gen_holdout_pools.svg` (left: median Sharpe by pool size for each kind, with the random draws' 10th-90th percentile; right: the margin top k - random k by shape group, with its 95% interval).

Noise check of the pool study: the round-19 shapes as round 19 ran them, against the same shapes with the in-phase noise on fresh seeds:

| k | round-19 shapes (84 paths): top / random | round-19 shapes: top - random | noise check (84 paths): top / random | noise check: top - random | noise check, rising (12 paths): top / random | noise check, rising: top - random | noise check, flat (24 paths): top / random | noise check, flat: top - random | noise check, falling (48 paths): top / random | noise check, falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | -0.01 / -0.05 | +0.16 (+0.11 to +0.20) | -0.06 / -0.09 | +0.10 (+0.06 to +0.15) | 0.76 / 0.27 | +0.47 (+0.34 to +0.59) | 0.00 / -0.07 | +0.07 (+0.01 to +0.14) | -0.19 / -0.19 | +0.03 (-0.03 to +0.09) |
| 3 | 0.12 / -0.10 | +0.31 (+0.27 to +0.35) | -0.05 / -0.17 | +0.21 (+0.17 to +0.24) | 0.80 / 0.22 | +0.59 (+0.54 to +0.65) | -0.03 / -0.15 | +0.17 (+0.09 to +0.24) | -0.22 / -0.30 | +0.13 (+0.08 to +0.18) |
| 5 | 0.07 / -0.12 | +0.31 (+0.28 to +0.35) | -0.03 / -0.18 | +0.22 (+0.18 to +0.26) | 0.78 / 0.25 | +0.58 (+0.51 to +0.64) | -0.01 / -0.16 | +0.18 (+0.10 to +0.26) | -0.25 / -0.34 | +0.15 (+0.10 to +0.20) |
| 10 | 0.04 / -0.12 | +0.32 (+0.28 to +0.35) | -0.02 / -0.22 | +0.24 (+0.21 to +0.28) | 0.79 / 0.24 | +0.58 (+0.52 to +0.65) | 0.01 / -0.18 | +0.21 (+0.15 to +0.28) | -0.25 / -0.37 | +0.17 (+0.12 to +0.22) |
| 20 | 0.06 / -0.12 | +0.30 (+0.27 to +0.34) | -0.12 / -0.22 | +0.23 (+0.20 to +0.26) | 0.87 / 0.27 | +0.59 (+0.52 to +0.67) | 0.01 / -0.17 | +0.18 (+0.13 to +0.25) | -0.30 / -0.38 | +0.16 (+0.12 to +0.20) |
| 50 | 0.05 / -0.13 | +0.30 (+0.27 to +0.33) | -0.09 / -0.24 | +0.23 (+0.20 to +0.26) | 0.81 / 0.28 | +0.55 (+0.48 to +0.64) | -0.00 / -0.16 | +0.18 (+0.13 to +0.23) | -0.32 / -0.40 | +0.17 (+0.13 to +0.21) |

## Results (SYNTHETIC scenarios, 144 holdout paths, best median Sharpe first)

| # | row | kind | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | `gen-top-10` | blend | 0.34 (-0.29 to 1.19) | +5% | -1% | 32% | 13% | 0/144 |
| 2 | `gen-top-20` | blend | 0.33 (-0.32 to 1.19) | +6% | -1% | 35% | 13% | 0/144 |
| 3 | `ew-survivors` (the 50 survivors, equal weight) | ew | 0.32 (-0.38 to 1.15) | +5% | -1% | 29% | 10% | 0/144 |
| 4 | `gen-decorrelated` | blend | 0.31 (-0.38 to 1.07) | +5% | -1% | 38% | 11% | 0/144 |
| 5 | `survivor-pool-top-30-equal-weight` (Survivor pool (top 30, equal weight)) | template | 0.31 (-0.35 to 1.18) | +5% | -1% | 30% | 11% | 0/144 |
| 6 | `gen-shares` | blend | 0.30 (-0.38 to 1.19) | +5% | -1% | 32% | 11% | 0/144 |
| 7 | `group-survivors` (median survivor (50 rules)) | group | 0.29 (-0.35 to 1.01) | +5% | -1% | 79% | 14% | 1 of 50 rules |
| 8 | `gen-family` | blend | 0.28 (-0.38 to 1.20) | +5% | -2% | 42% | 16% | 0/144 |
| 9 | `gen-top-5` | blend | 0.27 (-0.30 to 1.17) | +5% | -1% | 40% | 15% | 0/144 |
| 10 | `gen-lev2-brake` | blend | 0.27 (-0.46 to 1.14) | +5% | -5% | 58% | 24% | 0/144 |
| 11 | `gen-vol25-brake` | blend | 0.27 (-0.46 to 1.15) | +5% | -5% | 58% | 24% | 0/144 |
| 12 | `gen-lev2` | blend | 0.24 (-0.44 to 1.14) | +5% | -5% | 61% | 26% | 0/144 |
| 13 | `gen-vol20` | blend | 0.23 (-0.41 to 1.17) | +5% | -5% | 62% | 25% | 0/144 |
| 14 | `capped-family-balanced` (Capped family-balanced) | template | 0.20 (-0.32 to 0.92) | +4% | -4% | 71% | 36% | 0/144 |
| 15 | `momentum-basket` (Momentum basket) | template | 0.17 (-0.41 to 0.73) | +4% | -7% | 73% | 44% | 0/144 |
| 16 | `guarded-aggressive` (Guarded aggressive) | template | 0.17 (-0.45 to 0.80) | +4% | -11% | 88% | 50% | 11/144 |
| 17 | `risk-balanced-momentum` (Risk-balanced momentum) | template | 0.16 (-0.41 to 0.88) | +4% | -5% | 75% | 38% | 1/144 |
| 18 | `guarded-core-and-satellite-60-40` (Guarded core and satellite (60/40)) | template | 0.15 (-0.47 to 0.89) | +4% | -5% | 61% | 28% | 0/144 |
| 19 | `three-state-market-regime` (Three-state market regime) | template | 0.14 (-0.40 to 0.83) | +3% | -10% | 81% | 43% | 8/144 |
| 20 | `hold-spy` | reference | 0.14 (-0.45 to 0.85) | +3% | -9% | 86% | 37% | 18/144 |
| 21 | `slow-levered-trend-rider` (Slow levered trend rider) | template | 0.13 (-0.39 to 0.87) | +1% | -12% | 92% | 59% | 22/144 |
| 22 | `generated-survivors-core-and-satellite-60-40` (Generated survivors core and satellite (60/40)) | template | 0.13 (-0.56 to 0.94) | +3% | -1% | 30% | 12% | 0/144 |
| 23 | `slow-generated-survivors-core-and-satellite` (Slow generated survivors core and satellite) | template | 0.12 (-0.55 to 0.92) | +3% | -1% | 28% | 12% | 0/144 |
| 24 | `credit-confirmed-trend` (Credit-confirmed trend) | template | 0.12 (-0.49 to 0.84) | +3% | -7% | 81% | 41% | 1/144 |
| 25 | `group-random-50` (median random rule (50 rules)) | group | 0.12 (-0.45 to 0.69) | +3% | -1% | 82% | 15% | 3 of 50 rules |
| 26 | `crash-aware-core-and-satellite-60-40` (Crash-aware core and satellite (60/40)) | template | 0.11 (-0.49 to 0.82) | +3% | -2% | 42% | 17% | 0/144 |
| 27 | `gen-core-satellite` | blend | 0.11 (-0.51 to 0.79) | +3% | -1% | 27% | 12% | 0/144 |
| 28 | `consensus_trend` | consensus | 0.09 (-0.47 to 0.90) | +4% | -1% | 32% | 13% | 0/144 |
| 29 | `group-all-rules` (median rule (all 6197)) | group | 0.09 (-0.47 to 0.69) | +3% | -1% | 98% | 15% | 379 of 6197 rules |
| 30 | `crash-aware-capped` (Crash-aware capped) | template | 0.09 (-0.43 to 0.98) | +3% | -3% | 49% | 21% | 0/144 |
| 31 | `ew-random-50` (the random 50, equal weight) | ew | 0.09 (-0.57 to 0.84) | +3% | -1% | 25% | 9% | 0/144 |
| 32 | `family-balanced-aggressive` (Family-balanced aggressive) | template | 0.08 (-0.46 to 0.83) | +2% | -5% | 69% | 34% | 0/144 |
| 33 | `consensus_slow` | consensus | 0.08 (-0.45 to 0.77) | +4% | -2% | 53% | 18% | 0/144 |
| 34 | `slow-family-balanced-aggressive` (Slow family-balanced aggressive) | template | 0.08 (-0.43 to 0.80) | +2% | -5% | 69% | 36% | 0/144 |
| 35 | `consensus_lev_braked` | consensus | 0.08 (-0.49 to 0.90) | +3% | -7% | 82% | 37% | 1/144 |
| 36 | `levered-trend-rider` (Levered trend rider) | template | 0.08 (-0.48 to 0.79) | -0% | -16% | 94% | 57% | 20/144 |
| 37 | `consensus_lev` | consensus | 0.07 (-0.52 to 0.86) | +2% | -8% | 88% | 42% | 2/144 |
| 38 | `hold-qqq` | reference | 0.06 (-0.47 to 0.93) | +2% | -9% | 90% | 40% | 20/144 |
| 39 | `crash-aware-leverage` (Crash-aware leverage) | template | 0.06 (-0.52 to 0.95) | +3% | -4% | 58% | 23% | 0/144 |
| 40 | `aggressive-with-diversified-risk-off` (Aggressive with diversified risk-off) | template | 0.06 (-0.50 to 0.90) | -1% | -15% | 94% | 54% | 25/144 |
| 41 | `gen-risk-off` | blend | 0.04 (-0.51 to 0.84) | +3% | -1% | 33% | 13% | 0/144 |
| 42 | `core-and-satellite-60-40` (Core and satellite (60/40)) | template | 0.02 (-0.56 to 0.70) | +1% | -6% | 71% | 33% | 0/144 |
| 43 | `ew-all-rules` (all 6197 rules, equal weight) | ew | 0.02 (-0.63 to 0.74) | +3% | -1% | 25% | 9% | 0/144 |
| 44 | `consensus_calls` | consensus | -0.07 (-0.55 to 0.80) | +2% | -3% | 56% | 23% | 0/144 |
| 45 | `call-overwriter` (Call overwriter) | template | -0.08 (-0.51 to 0.81) | -0% | -6% | 68% | 33% | 0/144 |
| 46 | `consensus_itm_calls` | consensus | -0.11 (-0.71 to 0.45) | -2% | -12% | 87% | 48% | 10/144 |

## Median Sharpe by shape (SYNTHETIC scenarios)

| row | sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.02 | -0.40 | -0.11 | 0.46 | -0.44 | -0.44 | 0.03 | 0.79 | 0.69 | 0.86 | 0.29 | 0.27 |
| `hold-qqq` | 0.03 | -0.41 | -0.12 | 0.47 | -0.47 | -0.44 | 0.04 | 0.93 | 0.71 | 0.95 | 0.10 | 0.07 |
| `ew-survivors` | 0.02 | -0.26 | 0.70 | 0.83 | -0.43 | -0.19 | 0.43 | 0.98 | 0.74 | 1.50 | 0.21 | 0.15 |
| `ew-random-50` | -0.24 | -0.58 | 0.35 | 0.25 | -0.69 | -0.06 | 0.27 | 0.75 | 0.45 | 1.15 | -0.02 | 0.08 |
| `ew-all-rules` | -0.25 | -0.58 | 0.38 | 0.25 | -0.84 | -0.21 | 0.22 | 0.71 | 0.43 | 1.15 | -0.10 | -0.09 |
| `gen-top-10` | 0.03 | -0.24 | 0.67 | 0.93 | -0.42 | -0.17 | 0.46 | 0.98 | 0.73 | 1.42 | 0.15 | 0.07 |
| `survivor-pool-top-30-equal-weight` | 0.03 | -0.26 | 0.70 | 0.87 | -0.41 | -0.19 | 0.44 | 0.98 | 0.76 | 1.50 | 0.23 | 0.15 |
| `consensus_trend` | -0.10 | -0.34 | 0.46 | 0.25 | -0.76 | -0.16 | 0.33 | 0.84 | 0.59 | 1.00 | -0.00 | -0.12 |
| `group-survivors` | -0.03 | -0.21 | 0.53 | 0.74 | -0.39 | -0.08 | 0.34 | 0.82 | 0.59 | 1.22 | 0.17 | 0.08 |
| `group-random-50` | -0.15 | -0.27 | 0.28 | 0.23 | -0.48 | -0.12 | 0.17 | 0.58 | 0.38 | 0.81 | -0.06 | 0.08 |
| `group-all-rules` | -0.15 | -0.32 | 0.27 | 0.26 | -0.51 | -0.13 | 0.15 | 0.54 | 0.34 | 0.83 | -0.06 | 0.01 |

Paired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):

| sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| +0.15 | +0.10 | +0.23 | +0.45 | +0.10 | -0.02 | +0.18 | +0.26 | +0.24 | +0.36 | +0.20 | +0.07 |

## Survivors vs random: tests (SYNTHETIC scenarios)

| test | value | 95% interval | p | outside noise |
|---|---:|---|---:|---|
| paired path bootstrap, mean Sharpe (survivors - random 50) | +0.194 | +0.175 to +0.213 | < 0.001 | yes |
| paired path bootstrap, equal-weight Sharpe (survivors - random 50) | +0.239 | +0.214 to +0.265 | < 0.001 | yes |
| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | 0.274 | subsets 0.020 to 0.114 (median 0.069) | < 0.001 | yes |
| the same for the random 50 (sanity check) | 0.103 | subsets 0.020 to 0.114 | 0.076 | no |
| Spearman screen vs holdout, survivors + random 50 | 0.61 | | | |
| Spearman screen vs holdout, all rules | 0.61 | | | |
| Spearman screen vs holdout, survivors only | -0.16 | | | |
| Spearman screen vs holdout, random 50 only | 0.60 | | | |

The paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the 12 seeds of a shape as independent draws of it; with only 12 shapes the interval says nothing about shapes this test does not include.

## The survivors and the random 50 (SYNTHETIC scenarios)

Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the 144 paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.

| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| survivor | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… | 0.73 | 100 | 0.24 | 88 | +5% | 72% | 0/144 |
| survivor | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.78 | 100 | 0.35 | 98 | +7% | 45% | 0/144 |
| survivor | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.79 | 100 | 0.22 | 85 | +5% | 48% | 0/144 |
| survivor | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.78 | 100 | 0.33 | 97 | +5% | 31% | 0/144 |
| survivor | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.79 | 100 | 0.23 | 86 | +5% | 41% | 0/144 |
| survivor | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… | 0.82 | 100 | 0.25 | 88 | +5% | 37% | 0/144 |
| survivor | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… | 0.66 | 99 | 0.37 | 99 | +5% | 35% | 0/144 |
| survivor | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.72 | 100 | 0.32 | 97 | +5% | 39% | 0/144 |
| survivor | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… | 0.72 | 100 | 0.30 | 96 | +6% | 64% | 0/144 |
| survivor | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.72 | 100 | 0.27 | 92 | +5% | 29% | 0/144 |
| survivor | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… | 0.77 | 100 | 0.29 | 95 | +6% | 66% | 0/144 |
| survivor | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … | 0.73 | 100 | 0.35 | 98 | +5% | 48% | 0/144 |
| survivor | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.69 | 99 | 0.19 | 78 | +4% | 52% | 0/144 |
| survivor | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.65 | 99 | 0.26 | 91 | +5% | 32% | 0/144 |
| survivor | gen_3224 | Sector momentum 63d top 3 · VIX below VIX3M · vol target 20% · signal… | 0.64 | 99 | 0.34 | 98 | +6% | 62% | 0/144 |
| survivor | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.66 | 99 | 0.38 | 99 | +5% | 30% | 0/144 |
| survivor | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… | 0.71 | 99 | 0.36 | 99 | +7% | 56% | 0/144 |
| survivor | gen_4525 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.69 | 99 | 0.26 | 91 | +5% | 47% | 0/144 |
| survivor | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… | 0.64 | 99 | 0.44 | 100 | +8% | 79% | 1/144 |
| survivor | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.59 | 97 | 0.30 | 95 | +6% | 46% | 0/144 |
| survivor | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… | 0.78 | 100 | 0.30 | 95 | +5% | 31% | 0/144 |
| survivor | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.69 | 99 | 0.27 | 92 | +5% | 28% | 0/144 |
| survivor | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… | 0.90 | 100 | 0.30 | 95 | +5% | 36% | 0/144 |
| survivor | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.67 | 99 | 0.30 | 95 | +4% | 42% | 0/144 |
| survivor | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.65 | 99 | 0.32 | 97 | +5% | 32% | 0/144 |
| survivor | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.65 | 99 | 0.21 | 83 | +4% | 28% | 0/144 |
| survivor | gen_4679 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… | 0.73 | 100 | 0.31 | 96 | +6% | 62% | 0/144 |
| survivor | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.66 | 99 | 0.12 | 57 | +4% | 37% | 0/144 |
| survivor | gen_5197 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.70 | 99 | 0.12 | 57 | +4% | 29% | 0/144 |
| survivor | gen_5155 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.62 | 98 | 0.27 | 92 | +5% | 42% | 0/144 |
| survivor | gen_4970 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… | 0.64 | 99 | 0.36 | 99 | +5% | 37% | 0/144 |
| survivor | gen_4500 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… | 0.64 | 99 | 0.30 | 95 | +5% | 32% | 0/144 |
| survivor | gen_5116 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.69 | 99 | 0.34 | 98 | +5% | 22% | 0/144 |
| survivor | gen_4956 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… | 0.73 | 100 | 0.19 | 78 | +4% | 59% | 0/144 |
| survivor | gen_3506 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-… | 0.80 | 100 | 0.11 | 54 | +3% | 22% | 0/144 |
| survivor | gen_2700 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares … | 0.63 | 99 | 0.30 | 95 | +5% | 39% | 0/144 |
| survivor | gen_4502 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.65 | 99 | 0.29 | 94 | +5% | 36% | 0/144 |
| survivor | gen_4496 | Aroon(25) up over down · no filter · ATR risk 2% · signal flip · QQQ … | 0.63 | 98 | 0.19 | 78 | +4% | 35% | 0/144 |
| survivor | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.72 | 100 | 0.26 | 91 | +4% | 33% | 0/144 |
| survivor | gen_4545 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.60 | 98 | 0.27 | 92 | +5% | 35% | 0/144 |
| survivor | gen_5114 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… | 0.68 | 99 | 0.20 | 81 | +4% | 45% | 0/144 |
| survivor | gen_5108 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… | 0.66 | 99 | 0.17 | 72 | +5% | 36% | 0/144 |
| survivor | gen_5118 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.77 | 100 | 0.30 | 95 | +5% | 29% | 0/144 |
| survivor | gen_3950 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% … | 0.67 | 99 | 0.29 | 94 | +5% | 32% | 0/144 |
| survivor | gen_5096 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · equal weight · time sto… | 0.70 | 99 | 0.25 | 89 | +5% | 70% | 0/144 |
| survivor | gen_2725 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQ… | 0.63 | 98 | 0.32 | 97 | +6% | 38% | 0/144 |
| survivor | gen_4516 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 20%… | 0.69 | 99 | 0.31 | 97 | +6% | 50% | 0/144 |
| survivor | gen_5195 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · ATR tr… | 0.77 | 100 | 0.17 | 74 | +4% | 60% | 0/144 |
| survivor | gen_5106 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… | 0.75 | 100 | 0.22 | 83 | +4% | 39% | 0/144 |
| survivor | gen_5149 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.72 | 100 | 0.31 | 96 | +6% | 51% | 0/144 |
| random | gen_0165 | TSMOM 126d · SPY above 200d SMA · ATR risk 2% · signal flip · 3x SPY … | 0.40 | 76 | 0.11 | 54 | +4% | 37% | 0/144 |
| random | gen_0371 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ… | 0.48 | 90 | 0.34 | 98 | +4% | 29% | 0/144 |
| random | gen_0736 | 52-week high breakout · VIX below VIX3M · vol target 10% · signal fli… | -0.14 | 6 | -0.06 | 17 | +3% | 33% | 0/144 |
| random | gen_0966 | Dual momentum 252d vs IEF · SPY above 200d SMA · ATR risk 2% · time s… | -0.01 | 13 | 0.15 | 67 | +3% | 30% | 0/144 |
| random | gen_1058 | Sector momentum 126d top 2 · VIX below VIX3M · vol target 10% · time … | 0.52 | 94 | 0.34 | 98 | +5% | 41% | 0/144 |
| random | gen_1148 | TSMOM 21/126 agreement · VIX below VIX3M · equal weight · chandelier … | 0.30 | 58 | -0.04 | 20 | +2% | 33% | 0/144 |
| random | gen_1224 | TSMOM 12-1 month · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ… | 0.45 | 86 | 0.17 | 73 | +4% | 32% | 0/144 |
| random | gen_1555 | Keltner 20/2 ATR breakout · SPY above 200d SMA · vol target 10% · ATR… | 0.25 | 50 | 0.08 | 46 | +3% | 25% | 0/144 |
| random | gen_1641 | Keltner 20/2 ATR breakout · SPY 20d vol below 1y median · vol target … | 0.26 | 51 | -0.10 | 12 | +2% | 30% | 0/144 |
| random | gen_1762 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal… | 0.16 | 35 | -0.08 | 15 | +2% | 27% | 0/144 |
| random | gen_1816 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… | 0.48 | 90 | 0.24 | 88 | +5% | 54% | 0/144 |
| random | gen_1843 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · ATR risk 2… | 0.38 | 73 | 0.25 | 89 | +5% | 31% | 0/144 |
| random | gen_2011 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… | 0.18 | 38 | 0.01 | 29 | +3% | 42% | 0/144 |
| random | gen_2079 | SMA 20/100 cross · SPY within 10% of 1y high · vol target 10% · ATR t… | 0.17 | 36 | -0.04 | 20 | +3% | 24% | 0/144 |
| random | gen_2241 | TSMOM 63d · SPY 20d vol below 1y median · equal weight · chandelier 3… | 0.45 | 85 | 0.25 | 90 | +5% | 45% | 0/144 |
| random | gen_2435 | SMA 50/200 cross · VIX below VIX3M · vol target 20% · profit-take 15%… | 0.61 | 98 | 0.33 | 98 | +6% | 60% | 0/144 |
| random | gen_2437 | SMA 50/200 cross · SPY within 10% of 1y high · vol target 10% · profi… | 0.31 | 61 | 0.23 | 85 | +4% | 34% | 0/144 |
| random | gen_2464 | Donchian 55/20 breakout · no filter · vol target 10% · profit-take 15… | 0.48 | 89 | 0.18 | 74 | +4% | 26% | 0/144 |
| random | gen_2814 | TSMOM 252d · SPY above 200d SMA · vol target 10% · time stop · SPY sh… | 0.12 | 29 | 0.16 | 71 | +3% | 23% | 0/144 |
| random | gen_2897 | SMA 20/100 cross · VIX below VIX3M · vol target 10% · drawdown floor … | 0.41 | 78 | 0.33 | 97 | +5% | 29% | 0/144 |
| random | gen_3066 | 52-week high breakout · no filter · vol target 20% · time stop · SPY … | -0.05 | 10 | 0.03 | 35 | +3% | 48% | 0/144 |
| random | gen_3202 | Dual momentum 252d vs IEF · SPY above 200d SMA · vol target 20% · tim… | 0.24 | 48 | 0.18 | 76 | +4% | 45% | 0/144 |
| random | gen_3334 | TSMOM 12-1 month · VIX below VIX3M · vol target 20% · drawdown floor … | 0.33 | 63 | 0.23 | 86 | +5% | 55% | 0/144 |
| random | gen_3363 | TSMOM 12-1 month · SPY above 200d SMA · vol target 20% · ATR trail 3x… | 0.31 | 60 | -0.06 | 17 | +2% | 46% | 0/144 |
| random | gen_3404 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-ta… | 0.76 | 100 | 0.27 | 92 | +5% | 34% | 0/144 |
| random | gen_3577 | Keltner 20/2 ATR breakout · SPY within 10% of 1y high · vol target 20… | -0.25 | 2 | -0.18 | 7 | +1% | 42% | 0/144 |
| random | gen_3621 | Volatility-contraction breakout · SPY within 10% of 1y high · vol tar… | -0.05 | 10 | 0.08 | 47 | +3% | 20% | 0/144 |
| random | gen_3788 | TSMOM 126d · SPY within 10% of 1y high · equal weight · chandelier 3x… | 0.03 | 17 | -0.09 | 14 | +2% | 47% | 0/144 |
| random | gen_3914 | 52-week high breakout · VIX below VIX3M · ATR risk 2% · signal flip ·… | 0.11 | 27 | -0.00 | 27 | +2% | 31% | 0/144 |
| random | gen_4006 | TSMOM 252d · SPY 20d vol below 1y median · ATR risk 2% · time stop · … | 0.08 | 23 | 0.23 | 86 | +4% | 34% | 0/144 |
| random | gen_4039 | SMA 20/100 cross · SPY 20d vol below 1y median · ATR risk 2% · signal… | 0.15 | 33 | 0.32 | 97 | +4% | 24% | 0/144 |
| random | gen_4110 | 52-week high breakout · SPY 20d vol below 1y median · vol target 10% … | -0.04 | 11 | 0.13 | 60 | +3% | 23% | 0/144 |
| random | gen_4527 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 10%… | 0.50 | 92 | 0.26 | 91 | +4% | 25% | 0/144 |
| random | gen_4614 | Aroon(25) up over down · SPY 20d vol below 1y median · equal weight ·… | -0.06 | 10 | -0.31 | 3 | -1% | 77% | 2/144 |
| random | gen_4755 | Ichimoku 9/26/52 above cloud · no filter · vol target 10% · ATR trail… | 0.13 | 30 | -0.06 | 17 | +2% | 43% | 0/144 |
| random | gen_4808 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · ATR risk 2% ·… | 0.60 | 98 | 0.35 | 98 | +5% | 34% | 0/144 |
| random | gen_4988 | 3/10 oscillator momentum · SPY above 200d SMA · vol target 20% · ATR … | 0.00 | 14 | 0.14 | 65 | +4% | 41% | 0/144 |
| random | gen_5033 | 3/10 oscillator momentum · SPY 20d vol below 1y median · equal weight… | 0.17 | 36 | 0.11 | 55 | +3% | 78% | 2/144 |
| random | gen_5309 | Global equities momentum 126d top 1 · no filter · equal weight · safe… | 0.38 | 73 | 0.15 | 67 | +3% | 68% | 0/144 |
| random | gen_5369 | Global equities momentum 252d top 1 · no filter · equal weight · safe… | 0.03 | 17 | 0.13 | 62 | +3% | 74% | 0/144 |
| random | gen_5431 | Global equities momentum 1-3-6-12 blend top 2 · no filter · inverse v… | 0.33 | 64 | 0.06 | 42 | +3% | 67% | 0/144 |
| random | gen_5443 | Global equities momentum 1-3-6-12 blend top 3 · no filter · inverse v… | 0.33 | 63 | 0.02 | 32 | +3% | 47% | 0/144 |
| random | gen_5460 | Relative strength 63d top 1 + absolute momentum · no filter · equal w… | 0.31 | 60 | 0.05 | 39 | +2% | 72% | 0/144 |
| random | gen_5556 | Relative strength 126d top 3 + absolute momentum · no filter · equal … | 0.25 | 50 | -0.08 | 14 | +1% | 71% | 0/144 |
| random | gen_5686 | GTAA 63d top 1 above 10-month SMA · no filter · equal weight · safe a… | -0.09 | 8 | -0.09 | 14 | -0% | 82% | 1/144 |
| random | gen_5727 | GTAA 63d top 3 above 10-month SMA · no filter · inverse vol 63d · saf… | 0.07 | 22 | -0.03 | 22 | +1% | 61% | 0/144 |
| random | gen_5879 | GTAA 1-3-6-12 blend top 3 above 10-month SMA · no filter · inverse vo… | 0.08 | 23 | 0.19 | 79 | +3% | 49% | 0/144 |
| random | gen_5996 | VWO/AGG canary 126d top 3 · no filter · equal weight · safe asset IEF… | 0.16 | 35 | 0.03 | 35 | +2% | 58% | 0/144 |
| random | gen_6065 | VWO/AGG canary 1-3-6-12 blend top 1 · no filter · equal weight · safe… | 0.15 | 33 | 0.09 | 51 | +2% | 61% | 0/144 |
| random | gen_6160 | Asset-class trend 252d all assets · no filter · equal weight · safe a… | -0.04 | 11 | 0.15 | 66 | +3% | 43% | 0/144 |

Chart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).
