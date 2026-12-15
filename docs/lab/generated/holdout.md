# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The 7 round-19 shapes (seeds 13001-13012) and the 5 round-20 shapes (seeds 17001-17012) below were fixed from first principles before their first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.

Command: `bm-lab generate --holdout` (1915 s)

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
- **Rows**: buy-and-hold SPY and QQQ; the 50 survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the 19 allocator templates; the 5 consensus catalog rules; the control: 50 rules drawn at random from all 6197 generated rules (seed `0x4f1d202600190050`, drawn once, 0 of them survivors); and every generated rule. The survivors, the random 50 and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every 21 bars, no cost beyond each rule's own. The pool-size study adds equal-weight pools of [1, 3, 5, 10, 20, 50] rules (see below).
- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of 75% or more). The "median survivor" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).
- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape 10000 times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the paths, and the survivors' mean is set against 10000 random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.

## Summary (SYNTHETIC scenarios)

- **Survivors vs the random 50, rule by rule**: median holdout Sharpe 0.29 (median survivor) vs 0.04 (median random rule) vs 0.07 (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **0.24** (95% interval 0.22 to 0.26, one-sided p < 0.001): outside noise.
- **As portfolios**: equal-weight survivors Sharpe 0.36 (CAGR +5% median, -1% p10), random 50 -0.03 (+3% / -1%), all rules -0.05 (+2% / -2%). Per path the survivors' portfolio beats the random one by 0.34 Sharpe (95% interval 0.31 to 0.37, p < 0.001): outside noise.
- **Against every random 50**: the survivors' mean holdout Sharpe 0.28 sits against random 50-rule subsets of all rules at a median of 0.04 (95% of subsets between -0.02 and 0.09); p = < 0.001 that a random subset does at least as well. The random 50 drawn for the control: 0.05 (p 0.310).
- **Regression to the mean**: on the screen the survivors' median percentile among all rules is 99 (they were picked from the top); on the holdout it is 95, and 34 of 50 stay in the top 10%.
- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe 0.23 for the top 50, 0.25 for the top 100, 0.23 for the top 500, 0.21 for the top 1000, -0.04 for the bottom half. Holdout Sharpe above hold SPY's (0.13): 48 of 50 survivors, 17 of 50 random rules, 2159 of 6197 rules.
- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: 0.73 over the survivors and the random 50, 0.69 over all 6197 rules, 0.14 within the survivors, 0.66 within the random 50.
- Reference: `hold-spy` Sharpe 0.13, CAGR +3% / p10 -9%, worst DD 85%, 20 blow-ups.
- Reference: `hold-qqq` Sharpe 0.07, CAGR +2% / p10 -9%, worst DD 89%, 21 blow-ups.
- Holdout best survivor blend: `gen-top-20` Sharpe 0.37, CAGR +5% / p10 -1%, worst DD 32%, 0 blow-ups.
- Holdout best template: `slow-levered-trend-rider` Sharpe 0.01, CAGR -2% / p10 -17%, worst DD 95%, 30 blow-ups.
- Holdout best consensus rule: `consensus_lev_braked` Sharpe 0.13, CAGR +3% / p10 -6%, worst DD 83%, 1 blow-ups.
- Holdout best survivor: `gen_4982` Sharpe 0.41, CAGR +6% / p10 +0%, worst DD 36%, 0 blow-ups.
- Holdout best random rule: `gen_2435` Sharpe 0.40, CAGR +7% / p10 -4%, worst DD 62%, 0 blow-ups.

## By shape group (SYNTHETIC scenarios)

Every shape sits in a group fixed by design: rising `whipsaw_bull`, `nineties_bull`, `low_vol_grind`, `recovery_bull`, `rising_rates_bull`, `rotation_led`; flat `sideways_decade`, `trend_flip_yearly`; falling `stagflation_grind`, `meltup_collapse`, `slow_bleed_bear`, `japan_decline`. "Round-19 shapes" are the 84 paths of round 19 (they reproduce its numbers); the noise check is the round-19 shapes with the in-phase noise on fresh seeds (not in "all shapes").

Median Sharpe (over the cash yield, median over paths; the best blend, template and consensus rule by all shapes):

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.13 | -0.10 | 0.65 | 0.58 | 0.03 | -0.39 | -0.12 |
| `hold-qqq` | 0.07 | -0.11 | 0.62 | 0.53 | 0.04 | -0.39 | -0.11 |
| `ew-survivors` | 0.36 | 0.07 | 0.67 | 0.76 | 0.19 | -0.19 | -0.10 |
| `ew-random-50` | -0.03 | -0.15 | 0.29 | 0.21 | -0.12 | -0.37 | -0.33 |
| `ew-all-rules` | -0.05 | -0.18 | 0.27 | 0.18 | -0.14 | -0.44 | -0.37 |
| `gen-top-20` | 0.37 | 0.06 | 0.66 | 0.79 | 0.19 | -0.17 | -0.11 |
| `slow-levered-trend-rider` | 0.01 | 0.00 | 0.12 | 0.31 | 0.04 | -0.24 | -0.16 |
| `consensus_lev_braked` | 0.13 | -0.03 | 0.36 | 0.34 | 0.11 | -0.15 | -0.06 |
| `group-survivors` | 0.29 | 0.06 | 0.57 | 0.62 | 0.14 | -0.10 | -0.05 |
| `group-random-50` | 0.04 | -0.09 | 0.27 | 0.26 | -0.03 | -0.18 | -0.11 |
| `group-all-rules` | 0.07 | -0.07 | 0.29 | 0.28 | -0.02 | -0.19 | -0.13 |

CAGR median / 10th percentile, and the worst drawdown of any path:

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | +3% / -9%, DD 85% | -3% / -10%, DD 85% | +9% / +6%, DD 45% | +11% / +6%, DD 45% | +1% / -1%, DD 49% | -5% / -12%, DD 85% | -3% / -9%, DD 81% |
| `hold-qqq` | +2% / -9%, DD 89% | -4% / -11%, DD 89% | +8% / +2%, DD 49% | +11% / +2%, DD 49% | +1% / -1%, DD 50% | -6% / -13%, DD 89% | -3% / -10%, DD 87% |
| `ew-survivors` | +5% / -1%, DD 29% | +4% / -2%, DD 29% | +8% / +3%, DD 19% | +9% / +3%, DD 19% | +3% / +1%, DD 19% | +1% / -2%, DD 29% | +2% / -2%, DD 37% |
| `ew-random-50` | +3% / -1%, DD 29% | +1% / -2%, DD 29% | +4% / +1%, DD 14% | +3% / +1%, DD 19% | +1% / -0%, DD 29% | +1% / -2%, DD 24% | +1% / -2%, DD 28% |
| `group-survivors` | +5% / -1%, DD 78% | +3% / -2%, DD 78% | +7% / +2%, DD 48% | +8% / +2%, DD 48% | +3% / +0%, DD 62% | +2% / -2%, DD 78% | +2% / -3%, DD 71% |
| `group-random-50` | +3% / -2%, DD 81% | +2% / -2%, DD 81% | +4% / +0%, DD 71% | +4% / +0%, DD 81% | +2% / -1%, DD 78% | +1% / -3%, DD 79% | +2% / -2%, DD 91% |

Survivors vs random by path set (paired path bootstrap, 95% interval; random-subset p; Spearman of screen and holdout Sharpe):

| test | all shapes | round-19 shapes | round-20 shapes | rising | flat | falling | noise check |
|---|---:|---:|---:|---:|---:|---:|---:|
| survivors - random 50, mean Sharpe per path | +0.24 (+0.22 to +0.26) | +0.20 (+0.17 to +0.22) | +0.30 (+0.27 to +0.33) | +0.33 (+0.30 to +0.35) | +0.20 (+0.15 to +0.25) | +0.13 (+0.09 to +0.16) | +0.14 (+0.12 to +0.17) |
| equal-weight survivors - equal-weight random 50 | +0.34 (+0.31 to +0.37) | +0.33 (+0.29 to +0.36) | +0.36 (+0.32 to +0.40) | +0.42 (+0.38 to +0.45) | +0.29 (+0.22 to +0.36) | +0.25 (+0.20 to +0.30) | +0.32 (+0.29 to +0.35) |
| survivors' mean holdout Sharpe (random subsets' median), p | 0.28 (0.04), p < 0.001 | 0.07 (-0.10), p < 0.001 | 0.56 (0.25), p < 0.001 | 0.60 (0.24), p < 0.001 | 0.15 (-0.05), p < 0.001 | -0.11 (-0.22), p < 0.001 | -0.05 (-0.16), p < 0.001 |
| Spearman, all rules | 0.69 | 0.63 | 0.61 | 0.67 | 0.65 | 0.44 | 0.52 |
| Spearman, within the survivors | 0.14 | -0.05 | -0.02 | 0.09 | -0.06 | 0.06 | 0.17 |
| median holdout Sharpe, top 50 / bottom half by screen | 0.23 / -0.04 | 0.07 / -0.16 | 0.50 / 0.15 | 0.54 / 0.12 | 0.14 / -0.11 | -0.13 / -0.26 | -0.08 / -0.22 |
| median rule's holdout Sharpe (all rules) | 0.07 | -0.07 | 0.29 | 0.28 | -0.02 | -0.19 | -0.13 |

## Pool size (SYNTHETIC scenarios)

How many survivors should an equal-weight pool hold? Each pool holds equal money in k rules, traded back every 21 bars. `top k`: the first k survivors by screen score (`survivors.csv` order: the screen's full-seed out-of-sample Sharpe, best first). `family k`: k survivors round-robin across entry families (the best of each family, then the second best, ...). `random survivors`: 200 pools of k survivors drawn at random. `random k`: 200 pools of k rules drawn at random from all 6197 rules. A random kind shows the median over its draws, with the 10th to 90th percentile of the draws' median Sharpe in brackets. Over all 144 paths.

| k | top k: Sharpe median (p10) | top k: CAGR median / p10 | top k: worst DD | family k: Sharpe | random survivors: Sharpe (draws p10 to p90) | random k: Sharpe (draws p10 to p90) | random k: CAGR median / p10 | random k: worst DD |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.29 (-0.37) | +5% / -4% | 72% | 0.29 | 0.29 (0.18 to 0.35) | 0.08 (-0.28 to 0.27) | +3% / -2% | 43% |
| 3 | 0.28 (-0.30) | +5% / -1% | 48% | 0.28 | 0.32 (0.25 to 0.39) | 0.03 (-0.22 to 0.19) | +3% / -2% | 36% |
| 5 | 0.32 (-0.31) | +5% / -1% | 41% | 0.30 | 0.33 (0.28 to 0.39) | -0.01 (-0.20 to 0.15) | +2% / -2% | 34% |
| 10 | 0.36 (-0.32) | +6% / -1% | 36% | 0.33 | 0.34 (0.30 to 0.38) | -0.04 (-0.18 to 0.11) | +2% / -2% | 31% |
| 20 | 0.37 (-0.34) | +5% / -1% | 32% | 0.36 | 0.35 (0.32 to 0.37) | -0.02 (-0.13 to 0.08) | +2% / -2% | 29% |
| 50 | 0.36 (-0.38) | +5% / -1% | 29% | 0.36 | 0.36 | -0.04 (-0.12 to 0.04) | +2% / -2% | 28% |

Paired margins in Sharpe per path (95% bootstrap interval, paths resampled within shape; all 144 paths):

| k | top k - random k | family k - random k | random survivors - random k | top k - random survivors |
|---:|---:|---:|---:|---:|
| 1 | +0.27 (+0.23 to +0.30) | +0.27 (+0.23 to +0.30) | +0.24 (+0.22 to +0.26) | +0.02 (-0.01 to +0.05) |
| 3 | +0.35 (+0.32 to +0.37) | +0.33 (+0.30 to +0.35) | +0.32 (+0.30 to +0.34) | +0.03 (+0.01 to +0.04) |
| 5 | +0.35 (+0.33 to +0.38) | +0.35 (+0.32 to +0.37) | +0.34 (+0.31 to +0.36) | +0.01 (+0.00 to +0.03) |
| 10 | +0.38 (+0.35 to +0.40) | +0.35 (+0.32 to +0.37) | +0.36 (+0.34 to +0.38) | +0.02 (+0.01 to +0.03) |
| 20 | +0.37 (+0.35 to +0.40) | +0.35 (+0.33 to +0.37) | +0.35 (+0.33 to +0.38) | +0.02 (+0.01 to +0.03) |
| 50 | +0.36 (+0.34 to +0.39) | +0.36 (+0.34 to +0.39) | +0.36 (+0.34 to +0.39) | +0.00 (+0.00 to +0.00) |

By shape group: median Sharpe of the top k and of the random k (median draw), and the margin top k - random k (95% interval):

| k | rising (72 paths): top / random | rising: top - random | flat (24 paths): top / random | flat: top - random | falling (48 paths): top / random | falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.77 / 0.30 | +0.44 (+0.39 to +0.48) | 0.19 / -0.02 | +0.17 (+0.08 to +0.25) | -0.18 / -0.18 | +0.06 (+0.01 to +0.11) |
| 3 | 0.79 / 0.24 | +0.42 (+0.39 to +0.46) | 0.21 / -0.08 | +0.33 (+0.26 to +0.41) | -0.15 / -0.30 | +0.24 (+0.19 to +0.29) |
| 5 | 0.77 / 0.25 | +0.42 (+0.39 to +0.46) | 0.16 / -0.10 | +0.33 (+0.26 to +0.40) | -0.17 / -0.35 | +0.26 (+0.21 to +0.31) |
| 10 | 0.76 / 0.21 | +0.46 (+0.43 to +0.49) | 0.15 / -0.13 | +0.34 (+0.27 to +0.42) | -0.16 / -0.38 | +0.28 (+0.23 to +0.33) |
| 20 | 0.79 / 0.22 | +0.45 (+0.42 to +0.49) | 0.19 / -0.12 | +0.32 (+0.25 to +0.38) | -0.17 / -0.40 | +0.27 (+0.23 to +0.32) |
| 50 | 0.76 / 0.21 | +0.43 (+0.40 to +0.46) | 0.19 / -0.14 | +0.31 (+0.25 to +0.37) | -0.19 / -0.42 | +0.29 (+0.24 to +0.33) |

Chart: `docs/lab/report/gen_holdout_pools.svg` (left: median Sharpe by pool size for each kind, with the random draws' 10th-90th percentile; right: the margin top k - random k by shape group, with its 95% interval).

Noise check of the pool study: the round-19 shapes as round 19 ran them, against the same shapes with the in-phase noise on fresh seeds:

| k | round-19 shapes (84 paths): top / random | round-19 shapes: top - random | noise check (84 paths): top / random | noise check: top - random | noise check, rising (12 paths): top / random | noise check, rising: top - random | noise check, flat (24 paths): top / random | noise check, flat: top - random | noise check, falling (48 paths): top / random | noise check, falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | -0.05 / -0.06 | +0.19 (+0.15 to +0.23) | -0.05 / -0.12 | +0.16 (+0.12 to +0.21) | 0.80 / 0.28 | +0.50 (+0.37 to +0.62) | 0.02 / -0.11 | +0.15 (+0.09 to +0.21) | -0.21 / -0.25 | +0.09 (+0.02 to +0.15) |
| 3 | 0.13 / -0.14 | +0.34 (+0.30 to +0.38) | -0.05 / -0.23 | +0.28 (+0.24 to +0.32) | 0.79 / 0.18 | +0.63 (+0.56 to +0.70) | -0.01 / -0.20 | +0.25 (+0.18 to +0.33) | -0.24 / -0.37 | +0.20 (+0.15 to +0.25) |
| 5 | 0.09 / -0.17 | +0.35 (+0.31 to +0.39) | -0.07 / -0.27 | +0.30 (+0.26 to +0.34) | 0.83 / 0.20 | +0.62 (+0.56 to +0.70) | -0.04 / -0.24 | +0.27 (+0.20 to +0.35) | -0.26 / -0.40 | +0.23 (+0.18 to +0.28) |
| 10 | 0.07 / -0.19 | +0.37 (+0.33 to +0.40) | -0.07 / -0.33 | +0.33 (+0.30 to +0.37) | 0.77 / 0.16 | +0.66 (+0.59 to +0.73) | -0.05 / -0.30 | +0.31 (+0.24 to +0.38) | -0.27 / -0.47 | +0.26 (+0.21 to +0.31) |
| 20 | 0.06 / -0.18 | +0.35 (+0.32 to +0.39) | -0.11 / -0.33 | +0.31 (+0.28 to +0.35) | 0.78 / 0.19 | +0.63 (+0.55 to +0.71) | -0.02 / -0.28 | +0.27 (+0.22 to +0.33) | -0.31 / -0.49 | +0.25 (+0.21 to +0.30) |
| 50 | 0.07 / -0.19 | +0.35 (+0.32 to +0.38) | -0.10 / -0.36 | +0.32 (+0.29 to +0.35) | 0.72 / 0.19 | +0.60 (+0.53 to +0.70) | -0.04 / -0.29 | +0.28 (+0.23 to +0.33) | -0.31 / -0.50 | +0.27 (+0.23 to +0.31) |

## Results (SYNTHETIC scenarios, 144 holdout paths, best median Sharpe first)

| # | row | kind | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| 1 | `gen-top-20` | blend | 0.37 (-0.34 to 1.15) | +5% | -1% | 32% | 11% | 0/144 |
| 2 | `gen-top-10` | blend | 0.36 (-0.32 to 1.15) | +6% | -1% | 36% | 13% | 0/144 |
| 3 | `ew-survivors` (the 50 survivors, equal weight) | ew | 0.36 (-0.38 to 1.10) | +5% | -1% | 29% | 10% | 0/144 |
| 4 | `gen-decorrelated` | blend | 0.34 (-0.42 to 1.09) | +5% | -1% | 37% | 10% | 0/144 |
| 5 | `gen-top-5` | blend | 0.32 (-0.31 to 1.15) | +5% | -1% | 41% | 15% | 0/144 |
| 6 | `gen-shares` | blend | 0.30 (-0.36 to 1.16) | +5% | -1% | 35% | 12% | 0/144 |
| 7 | `group-survivors` (median survivor (50 rules)) | group | 0.29 (-0.33 to 1.00) | +5% | -1% | 78% | 13% | 1 of 50 rules |
| 8 | `gen-family` | blend | 0.28 (-0.34 to 1.10) | +5% | -2% | 47% | 17% | 0/144 |
| 9 | `gen-lev2` | blend | 0.25 (-0.42 to 1.11) | +6% | -6% | 67% | 28% | 0/144 |
| 10 | `gen-lev2-brake` | blend | 0.25 (-0.42 to 1.11) | +6% | -5% | 66% | 26% | 0/144 |
| 11 | `gen-vol20` | blend | 0.25 (-0.42 to 1.12) | +6% | -6% | 64% | 27% | 0/144 |
| 12 | `gen-vol25-brake` | blend | 0.24 (-0.43 to 1.11) | +5% | -5% | 65% | 26% | 0/144 |
| 13 | `hold-spy` | reference | 0.13 (-0.44 to 0.84) | +3% | -9% | 85% | 37% | 20/144 |
| 14 | `consensus_lev_braked` | consensus | 0.13 (-0.50 to 0.89) | +3% | -6% | 83% | 37% | 1/144 |
| 15 | `consensus_lev` | consensus | 0.12 (-0.50 to 0.86) | +2% | -8% | 89% | 41% | 3/144 |
| 16 | `consensus_trend` | consensus | 0.11 (-0.48 to 0.86) | +4% | -2% | 34% | 12% | 0/144 |
| 17 | `consensus_slow` | consensus | 0.08 (-0.40 to 0.74) | +3% | -2% | 56% | 18% | 0/144 |
| 18 | `hold-qqq` | reference | 0.07 (-0.45 to 0.93) | +2% | -9% | 89% | 39% | 21/144 |
| 19 | `group-all-rules` (median rule (all 6197)) | group | 0.07 (-0.49 to 0.68) | +3% | -2% | 98% | 15% | 584 of 6197 rules |
| 20 | `group-random-50` (median random rule (50 rules)) | group | 0.04 (-0.50 to 0.67) | +3% | -2% | 81% | 15% | 7 of 50 rules |
| 21 | `consensus_calls` | consensus | 0.02 (-0.57 to 0.76) | +2% | -3% | 63% | 22% | 0/144 |
| 22 | `slow-levered-trend-rider` (Slow levered trend rider) | template | 0.01 (-0.53 to 0.73) | -2% | -17% | 95% | 64% | 30/144 |
| 23 | `slow-family-balanced-aggressive` (Slow family-balanced aggressive) | template | 0.01 (-0.51 to 0.68) | +1% | -6% | 74% | 38% | 0/144 |
| 24 | `levered-trend-rider` (Levered trend rider) | template | -0.00 (-0.53 to 0.68) | -3% | -16% | 94% | 60% | 27/144 |
| 25 | `family-balanced-aggressive` (Family-balanced aggressive) | template | -0.01 (-0.53 to 0.69) | +0% | -6% | 76% | 38% | 1/144 |
| 26 | `slow-generated-survivors-core-and-satellite` (Slow generated survivors core and satellite) | template | -0.02 (-0.66 to 0.74) | +2% | -1% | 33% | 13% | 0/144 |
| 27 | `gen-risk-off` | blend | -0.02 (-0.61 to 0.82) | +2% | -2% | 38% | 13% | 0/144 |
| 28 | `generated-survivors-core-and-satellite-60-40` (Generated survivors core and satellite (60/40)) | template | -0.02 (-0.66 to 0.76) | +2% | -1% | 32% | 13% | 0/144 |
| 29 | `ew-random-50` (the random 50, equal weight) | ew | -0.03 (-0.64 to 0.71) | +3% | -1% | 29% | 10% | 0/144 |
| 30 | `credit-confirmed-trend` (Credit-confirmed trend) | template | -0.04 (-0.60 to 0.56) | -1% | -9% | 81% | 46% | 3/144 |
| 31 | `gen-core-satellite` | blend | -0.04 (-0.62 to 0.73) | +2% | -2% | 32% | 13% | 0/144 |
| 32 | `aggressive-with-diversified-risk-off` (Aggressive with diversified risk-off) | template | -0.05 (-0.57 to 0.78) | -3% | -16% | 94% | 58% | 30/144 |
| 33 | `ew-all-rules` (all 6197 rules, equal weight) | ew | -0.05 (-0.67 to 0.66) | +2% | -2% | 27% | 10% | 0/144 |
| 34 | `three-state-market-regime` (Three-state market regime) | template | -0.06 (-0.72 to 0.62) | -2% | -14% | 93% | 53% | 19/144 |
| 35 | `core-and-satellite-60-40` (Core and satellite (60/40)) | template | -0.10 (-0.60 to 0.61) | -1% | -7% | 74% | 37% | 0/144 |
| 36 | `guarded-core-and-satellite-60-40` (Guarded core and satellite (60/40)) | template | -0.12 (-0.65 to 0.66) | -1% | -7% | 68% | 33% | 0/144 |
| 37 | `guarded-aggressive` (Guarded aggressive) | template | -0.15 (-0.80 to 0.53) | -5% | -19% | 90% | 64% | 34/144 |
| 38 | `capped-family-balanced` (Capped family-balanced) | template | -0.21 (-0.67 to 0.48) | -3% | -9% | 76% | 46% | 2/144 |
| 39 | `crash-aware-core-and-satellite-60-40` (Crash-aware core and satellite (60/40)) | template | -0.21 (-0.78 to 0.50) | -0% | -4% | 44% | 22% | 0/144 |
| 40 | `crash-aware-leverage` (Crash-aware leverage) | template | -0.21 (-0.72 to 0.67) | -1% | -6% | 66% | 29% | 0/144 |
| 41 | `call-overwriter` (Call overwriter) | template | -0.25 (-0.71 to 0.67) | -2% | -9% | 75% | 37% | 0/144 |
| 42 | `momentum-basket` (Momentum basket) | template | -0.29 (-0.80 to 0.29) | -6% | -14% | 86% | 58% | 12/144 |
| 43 | `risk-balanced-momentum` (Risk-balanced momentum) | template | -0.37 (-0.82 to 0.16) | -6% | -11% | 83% | 52% | 4/144 |
| 44 | `crash-aware-capped` (Crash-aware capped) | template | -0.38 (-0.94 to 0.43) | -2% | -8% | 60% | 36% | 0/144 |

## Median Sharpe by shape (SYNTHETIC scenarios)

| row | sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.03 | -0.39 | -0.10 | 0.46 | -0.43 | -0.45 | 0.03 | 0.80 | 0.66 | 0.85 | 0.29 | 0.26 |
| `hold-qqq` | 0.05 | -0.40 | -0.11 | 0.45 | -0.42 | -0.45 | 0.04 | 0.93 | 0.62 | 0.94 | 0.19 | 0.08 |
| `ew-survivors` | -0.00 | -0.24 | 0.60 | 0.82 | -0.44 | -0.20 | 0.47 | 0.98 | 0.69 | 1.45 | 0.23 | 0.13 |
| `ew-random-50` | -0.30 | -0.63 | 0.32 | 0.13 | -0.82 | -0.15 | 0.17 | 0.66 | 0.27 | 1.07 | -0.13 | -0.10 |
| `ew-all-rules` | -0.32 | -0.64 | 0.35 | 0.18 | -0.91 | -0.27 | 0.13 | 0.64 | 0.27 | 1.09 | -0.15 | -0.17 |
| `gen-top-20` | 0.00 | -0.21 | 0.62 | 0.84 | -0.39 | -0.15 | 0.46 | 0.98 | 0.71 | 1.41 | 0.26 | 0.16 |
| `slow-levered-trend-rider` | -0.07 | -0.35 | 0.62 | 0.49 | -0.67 | -0.22 | 0.22 | 0.56 | 0.12 | 0.75 | -0.28 | -0.32 |
| `consensus_lev_braked` | -0.19 | -0.24 | 0.41 | 0.23 | -0.64 | -0.08 | 0.30 | 0.83 | 0.36 | 1.13 | 0.04 | -0.03 |
| `group-survivors` | -0.03 | -0.22 | 0.48 | 0.72 | -0.36 | -0.10 | 0.35 | 0.82 | 0.53 | 1.21 | 0.19 | 0.13 |
| `group-random-50` | -0.19 | -0.28 | 0.23 | 0.18 | -0.47 | -0.13 | 0.16 | 0.53 | 0.17 | 0.79 | -0.06 | -0.00 |
| `group-all-rules` | -0.17 | -0.33 | 0.25 | 0.25 | -0.52 | -0.16 | 0.14 | 0.51 | 0.28 | 0.80 | -0.06 | -0.06 |

Paired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):

| sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| +0.20 | +0.13 | +0.23 | +0.47 | +0.15 | +0.00 | +0.21 | +0.29 | +0.34 | +0.37 | +0.30 | +0.17 |

## Survivors vs random: tests (SYNTHETIC scenarios)

| test | value | 95% interval | p | outside noise |
|---|---:|---|---:|---|
| paired path bootstrap, mean Sharpe (survivors - random 50) | +0.239 | +0.219 to +0.259 | < 0.001 | yes |
| paired path bootstrap, equal-weight Sharpe (survivors - random 50) | +0.341 | +0.314 to +0.369 | < 0.001 | yes |
| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | 0.279 | subsets -0.021 to 0.089 (median 0.036) | < 0.001 | yes |
| the same for the random 50 (sanity check) | 0.051 | subsets -0.020 to 0.088 | 0.310 | no |
| Spearman screen vs holdout, survivors + random 50 | 0.73 | | | |
| Spearman screen vs holdout, all rules | 0.69 | | | |
| Spearman screen vs holdout, survivors only | 0.14 | | | |
| Spearman screen vs holdout, random 50 only | 0.66 | | | |

The paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the 12 seeds of a shape as independent draws of it; with only 12 shapes the interval says nothing about shapes this test does not include.

## The survivors and the random 50 (SYNTHETIC scenarios)

Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the 144 paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.

| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| survivor | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… | 0.74 | 100 | 0.29 | 94 | +5% | 72% | 0/144 |
| survivor | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.75 | 100 | 0.32 | 97 | +6% | 45% | 0/144 |
| survivor | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.73 | 100 | 0.18 | 78 | +4% | 47% | 0/144 |
| survivor | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.79 | 100 | 0.24 | 89 | +5% | 45% | 0/144 |
| survivor | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.74 | 100 | 0.33 | 98 | +5% | 34% | 0/144 |
| survivor | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… | 0.64 | 99 | 0.41 | 100 | +6% | 36% | 0/144 |
| survivor | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… | 0.81 | 100 | 0.30 | 95 | +5% | 35% | 0/144 |
| survivor | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.72 | 100 | 0.35 | 98 | +5% | 40% | 0/144 |
| survivor | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… | 0.72 | 100 | 0.27 | 93 | +5% | 63% | 0/144 |
| survivor | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… | 0.75 | 100 | 0.40 | 100 | +7% | 54% | 0/144 |
| survivor | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … | 0.71 | 100 | 0.35 | 98 | +6% | 47% | 0/144 |
| survivor | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.68 | 99 | 0.37 | 99 | +5% | 32% | 0/144 |
| survivor | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… | 0.77 | 100 | 0.31 | 96 | +6% | 66% | 0/144 |
| survivor | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… | 0.84 | 100 | 0.30 | 95 | +5% | 37% | 0/144 |
| survivor | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.71 | 100 | 0.18 | 77 | +4% | 54% | 0/144 |
| survivor | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… | 0.74 | 100 | 0.33 | 98 | +5% | 33% | 0/144 |
| survivor | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.67 | 99 | 0.30 | 95 | +5% | 31% | 0/144 |
| survivor | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.65 | 99 | 0.29 | 94 | +5% | 30% | 0/144 |
| survivor | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.68 | 99 | 0.14 | 68 | +4% | 45% | 0/144 |
| survivor | gen_4947 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% … | 0.62 | 99 | 0.37 | 99 | +5% | 38% | 0/144 |
| survivor | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… | 0.62 | 99 | 0.36 | 99 | +7% | 78% | 1/144 |
| survivor | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.57 | 97 | 0.29 | 95 | +5% | 33% | 0/144 |
| survivor | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.54 | 96 | 0.30 | 95 | +5% | 48% | 0/144 |
| survivor | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.63 | 99 | 0.34 | 98 | +5% | 33% | 0/144 |
| survivor | gen_4847 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop ·… | 0.57 | 98 | 0.29 | 95 | +5% | 47% | 0/144 |
| survivor | gen_4943 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · tim… | 0.62 | 99 | 0.27 | 93 | +5% | 66% | 0/144 |
| survivor | gen_5116 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.66 | 99 | 0.34 | 98 | +5% | 22% | 0/144 |
| survivor | gen_5114 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… | 0.64 | 99 | 0.21 | 83 | +4% | 47% | 0/144 |
| survivor | gen_4249 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.60 | 98 | 0.12 | 61 | +3% | 52% | 0/144 |
| survivor | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.64 | 99 | 0.22 | 85 | +4% | 45% | 0/144 |
| survivor | gen_5118 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.76 | 100 | 0.30 | 95 | +5% | 27% | 0/144 |
| survivor | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.66 | 99 | 0.21 | 84 | +4% | 29% | 0/144 |
| survivor | gen_5197 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.67 | 99 | 0.11 | 59 | +3% | 34% | 0/144 |
| survivor | gen_4679 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… | 0.64 | 99 | 0.31 | 96 | +5% | 59% | 0/144 |
| survivor | gen_5137 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.63 | 99 | 0.24 | 89 | +5% | 45% | 0/144 |
| survivor | gen_4500 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… | 0.61 | 99 | 0.27 | 93 | +5% | 32% | 0/144 |
| survivor | gen_4956 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… | 0.72 | 100 | 0.20 | 81 | +4% | 58% | 0/144 |
| survivor | gen_4970 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… | 0.62 | 99 | 0.34 | 98 | +5% | 36% | 0/144 |
| survivor | gen_5171 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.30 | 95 | +4% | 30% | 0/144 |
| survivor | gen_5108 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… | 0.63 | 99 | 0.19 | 79 | +4% | 38% | 0/144 |
| survivor | gen_5155 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.59 | 98 | 0.27 | 92 | +4% | 45% | 0/144 |
| survivor | gen_5106 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… | 0.70 | 100 | 0.24 | 89 | +4% | 41% | 0/144 |
| survivor | gen_4502 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.64 | 99 | 0.29 | 94 | +5% | 37% | 0/144 |
| survivor | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.67 | 99 | 0.24 | 88 | +4% | 30% | 0/144 |
| survivor | gen_5156 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.65 | 99 | 0.21 | 82 | +4% | 36% | 0/144 |
| survivor | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… | 0.65 | 99 | 0.33 | 98 | +5% | 29% | 0/144 |
| survivor | gen_4993 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… | 0.61 | 99 | 0.30 | 95 | +5% | 32% | 0/144 |
| survivor | gen_5100 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.29 | 95 | +5% | 33% | 0/144 |
| survivor | gen_5211 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.61 | 99 | 0.21 | 83 | +4% | 42% | 0/144 |
| survivor | gen_5149 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.75 | 100 | 0.32 | 97 | +6% | 48% | 0/144 |
| random | gen_0165 | TSMOM 126d · SPY above 200d SMA · ATR risk 2% · signal flip · 3x SPY … | 0.41 | 81 | 0.09 | 54 | +3% | 34% | 0/144 |
| random | gen_0371 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ… | 0.50 | 92 | 0.30 | 95 | +4% | 30% | 0/144 |
| random | gen_0736 | 52-week high breakout · VIX below VIX3M · vol target 10% · signal fli… | -0.16 | 8 | -0.05 | 27 | +2% | 40% | 0/144 |
| random | gen_0966 | Dual momentum 252d vs IEF · SPY above 200d SMA · ATR risk 2% · time s… | -0.04 | 15 | 0.17 | 75 | +3% | 29% | 0/144 |
| random | gen_1058 | Sector momentum 126d top 2 · VIX below VIX3M · vol target 10% · time … | 0.45 | 87 | 0.05 | 47 | +3% | 44% | 0/144 |
| random | gen_1148 | TSMOM 21/126 agreement · VIX below VIX3M · equal weight · chandelier … | 0.25 | 53 | -0.04 | 29 | +2% | 34% | 0/144 |
| random | gen_1224 | TSMOM 12-1 month · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ… | 0.38 | 75 | 0.24 | 89 | +4% | 36% | 0/144 |
| random | gen_1555 | Keltner 20/2 ATR breakout · SPY above 200d SMA · vol target 10% · ATR… | 0.22 | 49 | 0.04 | 43 | +3% | 25% | 0/144 |
| random | gen_1641 | Keltner 20/2 ATR breakout · SPY 20d vol below 1y median · vol target … | 0.24 | 52 | -0.08 | 23 | +2% | 31% | 0/144 |
| random | gen_1762 | Volatility-contraction breakout · SPY 20d vol below 1y median · equal… | 0.13 | 35 | -0.07 | 25 | +2% | 28% | 0/144 |
| random | gen_1816 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… | 0.51 | 94 | 0.20 | 80 | +4% | 52% | 0/144 |
| random | gen_1843 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · ATR risk 2… | 0.35 | 71 | 0.26 | 91 | +5% | 34% | 0/144 |
| random | gen_2011 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… | 0.22 | 49 | -0.00 | 35 | +2% | 44% | 0/144 |
| random | gen_2079 | SMA 20/100 cross · SPY within 10% of 1y high · vol target 10% · ATR t… | 0.13 | 35 | -0.00 | 35 | +3% | 26% | 0/144 |
| random | gen_2241 | TSMOM 63d · SPY 20d vol below 1y median · equal weight · chandelier 3… | 0.44 | 86 | 0.27 | 93 | +5% | 46% | 0/144 |
| random | gen_2435 | SMA 50/200 cross · VIX below VIX3M · vol target 20% · profit-take 15%… | 0.64 | 99 | 0.40 | 100 | +7% | 62% | 0/144 |
| random | gen_2437 | SMA 50/200 cross · SPY within 10% of 1y high · vol target 10% · profi… | 0.32 | 65 | 0.25 | 90 | +4% | 34% | 0/144 |
| random | gen_2464 | Donchian 55/20 breakout · no filter · vol target 10% · profit-take 15… | 0.48 | 90 | 0.16 | 72 | +4% | 26% | 0/144 |
| random | gen_2814 | TSMOM 252d · SPY above 200d SMA · vol target 10% · time stop · SPY sh… | 0.12 | 34 | 0.12 | 63 | +3% | 25% | 0/144 |
| random | gen_2897 | SMA 20/100 cross · VIX below VIX3M · vol target 10% · drawdown floor … | 0.42 | 83 | 0.31 | 97 | +5% | 30% | 0/144 |
| random | gen_3066 | 52-week high breakout · no filter · vol target 20% · time stop · SPY … | -0.03 | 16 | 0.03 | 42 | +2% | 49% | 0/144 |
| random | gen_3202 | Dual momentum 252d vs IEF · SPY above 200d SMA · vol target 20% · tim… | 0.16 | 40 | 0.19 | 79 | +4% | 47% | 0/144 |
| random | gen_3334 | TSMOM 12-1 month · VIX below VIX3M · vol target 20% · drawdown floor … | 0.31 | 63 | 0.25 | 90 | +5% | 56% | 0/144 |
| random | gen_3363 | TSMOM 12-1 month · SPY above 200d SMA · vol target 20% · ATR trail 3x… | 0.30 | 61 | -0.04 | 29 | +2% | 48% | 0/144 |
| random | gen_3404 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-ta… | 0.65 | 99 | 0.29 | 94 | +5% | 33% | 0/144 |
| random | gen_3577 | Keltner 20/2 ATR breakout · SPY within 10% of 1y high · vol target 20… | -0.33 | 2 | -0.20 | 12 | +1% | 42% | 0/144 |
| random | gen_3621 | Volatility-contraction breakout · SPY within 10% of 1y high · vol tar… | -0.07 | 13 | 0.06 | 49 | +3% | 18% | 0/144 |
| random | gen_3788 | TSMOM 126d · SPY within 10% of 1y high · equal weight · chandelier 3x… | -0.02 | 17 | -0.07 | 25 | +2% | 47% | 0/144 |
| random | gen_3914 | 52-week high breakout · VIX below VIX3M · ATR risk 2% · signal flip ·… | 0.07 | 27 | -0.06 | 27 | +2% | 27% | 0/144 |
| random | gen_4006 | TSMOM 252d · SPY 20d vol below 1y median · ATR risk 2% · time stop · … | 0.11 | 32 | 0.21 | 82 | +4% | 34% | 0/144 |
| random | gen_4039 | SMA 20/100 cross · SPY 20d vol below 1y median · ATR risk 2% · signal… | 0.15 | 39 | 0.27 | 93 | +4% | 23% | 0/144 |
| random | gen_4110 | 52-week high breakout · SPY 20d vol below 1y median · vol target 10% … | -0.01 | 18 | 0.11 | 59 | +3% | 19% | 0/144 |
| random | gen_4527 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 10%… | 0.48 | 91 | 0.25 | 90 | +4% | 25% | 0/144 |
| random | gen_4614 | Aroon(25) up over down · SPY 20d vol below 1y median · equal weight ·… | -0.05 | 15 | -0.31 | 6 | -1% | 77% | 2/144 |
| random | gen_4755 | Ichimoku 9/26/52 above cloud · no filter · vol target 10% · ATR trail… | 0.11 | 33 | -0.09 | 23 | +2% | 44% | 0/144 |
| random | gen_4808 | Heikin-Ashi 3-bar trend · SPY 20d vol below 1y median · ATR risk 2% ·… | 0.57 | 97 | 0.35 | 99 | +5% | 32% | 0/144 |
| random | gen_4988 | 3/10 oscillator momentum · SPY above 200d SMA · vol target 20% · ATR … | 0.02 | 22 | 0.12 | 61 | +4% | 44% | 0/144 |
| random | gen_5033 | 3/10 oscillator momentum · SPY 20d vol below 1y median · equal weight… | 0.13 | 36 | 0.12 | 63 | +3% | 77% | 2/144 |
| random | gen_5309 | Global equities momentum 126d top 1 · no filter · equal weight · safe… | 0.29 | 60 | 0.02 | 40 | +1% | 79% | 1/144 |
| random | gen_5369 | Global equities momentum 252d top 1 · no filter · equal weight · safe… | -0.11 | 11 | -0.09 | 23 | -1% | 78% | 1/144 |
| random | gen_5431 | Global equities momentum 1-3-6-12 blend top 2 · no filter · inverse v… | 0.23 | 51 | -0.08 | 24 | +1% | 68% | 0/144 |
| random | gen_5443 | Global equities momentum 1-3-6-12 blend top 3 · no filter · inverse v… | 0.32 | 64 | 0.01 | 36 | +3% | 44% | 0/144 |
| random | gen_5460 | Relative strength 63d top 1 + absolute momentum · no filter · equal w… | 0.04 | 24 | -0.26 | 9 | -3% | 70% | 0/144 |
| random | gen_5556 | Relative strength 126d top 3 + absolute momentum · no filter · equal … | 0.14 | 36 | -0.29 | 7 | -2% | 74% | 0/144 |
| random | gen_5686 | GTAA 63d top 1 above 10-month SMA · no filter · equal weight · safe a… | -0.27 | 3 | -0.34 | 4 | -5% | 81% | 4/144 |
| random | gen_5727 | GTAA 63d top 3 above 10-month SMA · no filter · inverse vol 63d · saf… | -0.04 | 16 | -0.32 | 5 | -3% | 75% | 1/144 |
| random | gen_5879 | GTAA 1-3-6-12 blend top 3 above 10-month SMA · no filter · inverse vo… | -0.05 | 15 | 0.01 | 38 | +1% | 55% | 0/144 |
| random | gen_5996 | VWO/AGG canary 126d top 3 · no filter · equal weight · safe asset IEF… | 0.04 | 24 | -0.12 | 19 | +0% | 65% | 0/144 |
| random | gen_6065 | VWO/AGG canary 1-3-6-12 blend top 1 · no filter · equal weight · safe… | -0.02 | 18 | -0.16 | 15 | -1% | 80% | 1/144 |
| random | gen_6160 | Asset-class trend 252d all assets · no filter · equal weight · safe a… | -0.14 | 9 | 0.05 | 44 | +1% | 53% | 0/144 |

Chart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).
