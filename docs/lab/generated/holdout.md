# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The 7 round-19 shapes (seeds 13001-13012) and the 5 round-20 shapes (seeds 17001-17012) below were fixed from first principles before their first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.

Command: `bm-lab generate --holdout` (1827 s)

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
- **Rows**: buy-and-hold SPY and QQQ; the 50 survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the 19 allocator templates; the 5 consensus catalog rules; the control: 50 rules drawn at random from all 5243 generated rules (seed `0x4f1d202600190050`, drawn once, 2 of them survivors); and every generated rule. The survivors, the random 50 and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every 21 bars, no cost beyond each rule's own. The pool-size study adds equal-weight pools of [1, 3, 5, 10, 20, 50] rules (see below).
- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of 75% or more). The "median survivor" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).
- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape 10000 times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the paths, and the survivors' mean is set against 10000 random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.

## Summary (SYNTHETIC scenarios)

- **Survivors vs the random 50, rule by rule**: median holdout Sharpe 0.29 (median survivor) vs 0.12 (median random rule) vs 0.10 (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **0.22** (95% interval 0.21 to 0.24, one-sided p < 0.001): outside noise.
- **As portfolios**: equal-weight survivors Sharpe 0.36 (CAGR +5% median, -1% p10), random 50 0.05 (+3% / -2%), all rules 0.05 (+3% / -1%). Per path the survivors' portfolio beats the random one by 0.31 Sharpe (95% interval 0.29 to 0.33, p < 0.001): outside noise.
- **Against every random 50**: the survivors' mean holdout Sharpe 0.28 sits against random 50-rule subsets of all rules at a median of 0.07 (95% of subsets between 0.02 and 0.12); p = < 0.001 that a random subset does at least as well. The random 50 drawn for the control: 0.07 (p 0.540).
- **Regression to the mean**: on the screen the survivors' median percentile among all rules is 99 (they were picked from the top); on the holdout it is 94, and 34 of 50 stay in the top 10%.
- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe 0.23 for the top 50, 0.25 for the top 100, 0.23 for the top 500, 0.21 for the top 1000, 0.02 for the bottom half. Holdout Sharpe above hold SPY's (0.13): 48 of 50 survivors, 24 of 50 random rules, 2110 of 5243 rules.
- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: 0.72 over the survivors and the random 50, 0.63 over all 5243 rules, 0.14 within the survivors, 0.57 within the random 50.
- Reference: `hold-spy` Sharpe 0.13, CAGR +3% / p10 -9%, worst DD 85%, 20 blow-ups.
- Reference: `hold-qqq` Sharpe 0.07, CAGR +2% / p10 -9%, worst DD 89%, 21 blow-ups.
- Holdout best survivor blend: `gen-top-20` Sharpe 0.37, CAGR +5% / p10 -1%, worst DD 32%, 0 blow-ups.
- Holdout best template: `slow-levered-trend-rider` Sharpe 0.01, CAGR -2% / p10 -17%, worst DD 95%, 30 blow-ups.
- Holdout best consensus rule: `consensus_lev_braked` Sharpe 0.13, CAGR +3% / p10 -6%, worst DD 83%, 1 blow-ups.
- Holdout best survivor: `gen_4982` Sharpe 0.41, CAGR +6% / p10 +0%, worst DD 36%, 0 blow-ups.
- Holdout best random rule: `gen_3313` Sharpe 0.31, CAGR +5% / p10 -0%, worst DD 33%, 0 blow-ups.

## By shape group (SYNTHETIC scenarios)

Every shape sits in a group fixed by design: rising `whipsaw_bull`, `nineties_bull`, `low_vol_grind`, `recovery_bull`, `rising_rates_bull`, `rotation_led`; flat `sideways_decade`, `trend_flip_yearly`; falling `stagflation_grind`, `meltup_collapse`, `slow_bleed_bear`, `japan_decline`. "Round-19 shapes" are the 84 paths of round 19 (they reproduce its numbers); the noise check is the round-19 shapes with the in-phase noise on fresh seeds (not in "all shapes").

Median Sharpe (over the cash yield, median over paths; the best blend, template and consensus rule by all shapes):

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | 0.13 | -0.10 | 0.65 | 0.58 | 0.03 | -0.39 | -0.12 |
| `hold-qqq` | 0.07 | -0.11 | 0.62 | 0.53 | 0.04 | -0.39 | -0.11 |
| `ew-survivors` | 0.36 | 0.07 | 0.67 | 0.76 | 0.19 | -0.19 | -0.10 |
| `ew-random-50` | 0.05 | -0.16 | 0.37 | 0.42 | -0.14 | -0.47 | -0.40 |
| `ew-all-rules` | 0.05 | -0.17 | 0.39 | 0.40 | -0.11 | -0.42 | -0.26 |
| `gen-top-20` | 0.37 | 0.06 | 0.66 | 0.79 | 0.19 | -0.17 | -0.11 |
| `slow-levered-trend-rider` | 0.01 | 0.00 | 0.12 | 0.31 | 0.04 | -0.24 | -0.16 |
| `consensus_lev_braked` | 0.13 | -0.03 | 0.36 | 0.34 | 0.11 | -0.15 | -0.06 |
| `group-survivors` | 0.29 | 0.06 | 0.57 | 0.62 | 0.14 | -0.10 | -0.05 |
| `group-random-50` | 0.12 | -0.03 | 0.33 | 0.35 | 0.03 | -0.19 | -0.09 |
| `group-all-rules` | 0.10 | -0.05 | 0.33 | 0.31 | -0.01 | -0.18 | -0.11 |

CAGR median / 10th percentile, and the worst drawdown of any path:

| row | all shapes (12 shapes, 144 paths) | round-19 shapes (7 shapes, 84 paths) | round-20 shapes (5 shapes, 60 paths) | rising (6 shapes, 72 paths) | flat (2 shapes, 24 paths) | falling (4 shapes, 48 paths) | noise check (7 shapes, 84 paths) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `hold-spy` | +3% / -9%, DD 85% | -3% / -10%, DD 85% | +9% / +6%, DD 45% | +11% / +6%, DD 45% | +1% / -1%, DD 49% | -5% / -12%, DD 85% | -3% / -9%, DD 81% |
| `hold-qqq` | +2% / -9%, DD 89% | -4% / -11%, DD 89% | +8% / +2%, DD 49% | +11% / +2%, DD 49% | +1% / -1%, DD 50% | -6% / -13%, DD 89% | -3% / -10%, DD 87% |
| `ew-survivors` | +5% / -1%, DD 29% | +4% / -2%, DD 29% | +8% / +3%, DD 19% | +9% / +3%, DD 19% | +3% / +1%, DD 19% | +1% / -2%, DD 29% | +2% / -2%, DD 37% |
| `ew-random-50` | +3% / -2%, DD 27% | +2% / -2%, DD 27% | +4% / +1%, DD 15% | +5% / +1%, DD 15% | +1% / -0%, DD 25% | +0% / -3%, DD 27% | +1% / -2%, DD 31% |
| `group-survivors` | +5% / -1%, DD 78% | +3% / -2%, DD 78% | +7% / +2%, DD 48% | +8% / +2%, DD 48% | +3% / +0%, DD 62% | +2% / -2%, DD 78% | +2% / -3%, DD 71% |
| `group-random-50` | +3% / -1%, DD 89% | +2% / -2%, DD 89% | +5% / +1%, DD 71% | +5% / +1%, DD 71% | +2% / -1%, DD 81% | +2% / -3%, DD 89% | +2% / -2%, DD 89% |

Survivors vs random by path set (paired path bootstrap, 95% interval; random-subset p; Spearman of screen and holdout Sharpe):

| test | all shapes | round-19 shapes | round-20 shapes | rising | flat | falling | noise check |
|---|---:|---:|---:|---:|---:|---:|---:|
| survivors - random 50, mean Sharpe per path | +0.22 (+0.21 to +0.24) | +0.18 (+0.16 to +0.20) | +0.28 (+0.26 to +0.31) | +0.29 (+0.27 to +0.31) | +0.20 (+0.16 to +0.24) | +0.14 (+0.11 to +0.17) | +0.15 (+0.12 to +0.17) |
| equal-weight survivors - equal-weight random 50 | +0.31 (+0.29 to +0.33) | +0.30 (+0.28 to +0.33) | +0.32 (+0.29 to +0.35) | +0.34 (+0.31 to +0.36) | +0.29 (+0.23 to +0.34) | +0.28 (+0.24 to +0.33) | +0.29 (+0.26 to +0.32) |
| survivors' mean holdout Sharpe (random subsets' median), p | 0.28 (0.07), p < 0.001 | 0.07 (-0.08), p < 0.001 | 0.56 (0.30), p < 0.001 | 0.60 (0.30), p < 0.001 | 0.15 (-0.02), p < 0.001 | -0.11 (-0.21), p < 0.001 | -0.05 (-0.12), p 0.003 |
| Spearman, all rules | 0.63 | 0.58 | 0.51 | 0.59 | 0.62 | 0.42 | 0.43 |
| Spearman, within the survivors | 0.14 | -0.05 | -0.02 | 0.09 | -0.06 | 0.06 | 0.17 |
| median holdout Sharpe, top 50 / bottom half by screen | 0.23 / 0.02 | 0.07 / -0.12 | 0.50 / 0.24 | 0.54 / 0.21 | 0.14 / -0.09 | -0.13 / -0.24 | -0.08 / -0.17 |
| median rule's holdout Sharpe (all rules) | 0.10 | -0.05 | 0.33 | 0.31 | -0.01 | -0.18 | -0.11 |

## Pool size (SYNTHETIC scenarios)

How many survivors should an equal-weight pool hold? Each pool holds equal money in k rules, traded back every 21 bars. `top k`: the first k survivors by screen score (`survivors.csv` order: the screen's full-seed out-of-sample Sharpe, best first). `family k`: k survivors round-robin across entry families (the best of each family, then the second best, ...). `random survivors`: 200 pools of k survivors drawn at random. `random k`: 200 pools of k rules drawn at random from all 5243 rules. A random kind shows the median over its draws, with the 10th to 90th percentile of the draws' median Sharpe in brackets. Over all 144 paths.

| k | top k: Sharpe median (p10) | top k: CAGR median / p10 | top k: worst DD | family k: Sharpe | random survivors: Sharpe (draws p10 to p90) | random k: Sharpe (draws p10 to p90) | random k: CAGR median / p10 | random k: worst DD |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.29 (-0.37) | +5% / -4% | 72% | 0.29 | 0.29 (0.18 to 0.35) | 0.09 (-0.11 to 0.26) | +3% / -1% | 36% |
| 3 | 0.28 (-0.30) | +5% / -1% | 48% | 0.28 | 0.32 (0.25 to 0.39) | 0.08 (-0.11 to 0.24) | +3% / -1% | 32% |
| 5 | 0.32 (-0.31) | +5% / -1% | 41% | 0.30 | 0.33 (0.28 to 0.39) | 0.09 (-0.10 to 0.21) | +3% / -1% | 29% |
| 10 | 0.36 (-0.32) | +6% / -1% | 36% | 0.33 | 0.34 (0.30 to 0.38) | 0.06 (-0.08 to 0.17) | +3% / -1% | 29% |
| 20 | 0.37 (-0.34) | +5% / -1% | 32% | 0.36 | 0.35 (0.32 to 0.37) | 0.06 (-0.05 to 0.15) | +3% / -1% | 26% |
| 50 | 0.36 (-0.38) | +5% / -1% | 29% | 0.36 | 0.36 | 0.06 (-0.01 to 0.12) | +3% / -1% | 25% |

Paired margins in Sharpe per path (95% bootstrap interval, paths resampled within shape; all 144 paths):

| k | top k - random k | family k - random k | random survivors - random k | top k - random survivors |
|---:|---:|---:|---:|---:|
| 1 | +0.23 (+0.20 to +0.27) | +0.23 (+0.20 to +0.27) | +0.21 (+0.19 to +0.23) | +0.02 (-0.01 to +0.05) |
| 3 | +0.28 (+0.25 to +0.30) | +0.26 (+0.23 to +0.29) | +0.25 (+0.23 to +0.27) | +0.03 (+0.01 to +0.04) |
| 5 | +0.28 (+0.25 to +0.30) | +0.27 (+0.25 to +0.30) | +0.26 (+0.24 to +0.28) | +0.01 (+0.00 to +0.03) |
| 10 | +0.31 (+0.28 to +0.33) | +0.27 (+0.25 to +0.30) | +0.29 (+0.26 to +0.31) | +0.02 (+0.01 to +0.03) |
| 20 | +0.31 (+0.29 to +0.33) | +0.29 (+0.26 to +0.31) | +0.29 (+0.27 to +0.31) | +0.02 (+0.01 to +0.03) |
| 50 | +0.29 (+0.27 to +0.31) | +0.29 (+0.27 to +0.31) | +0.29 (+0.27 to +0.31) | +0.00 (+0.00 to +0.00) |

By shape group: median Sharpe of the top k and of the random k (median draw), and the margin top k - random k (95% interval):

| k | rising (72 paths): top / random | rising: top - random | flat (24 paths): top / random | flat: top - random | falling (48 paths): top / random | falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 0.77 / 0.32 | +0.39 (+0.35 to +0.44) | 0.19 / 0.01 | +0.14 (+0.05 to +0.22) | -0.18 / -0.17 | +0.04 (-0.01 to +0.09) |
| 3 | 0.79 / 0.36 | +0.32 (+0.28 to +0.35) | 0.21 / -0.04 | +0.30 (+0.23 to +0.37) | -0.15 / -0.26 | +0.21 (+0.16 to +0.26) |
| 5 | 0.77 / 0.38 | +0.32 (+0.29 to +0.35) | 0.16 / -0.04 | +0.28 (+0.22 to +0.35) | -0.17 / -0.30 | +0.21 (+0.16 to +0.26) |
| 10 | 0.76 / 0.37 | +0.35 (+0.32 to +0.37) | 0.15 / -0.07 | +0.30 (+0.23 to +0.36) | -0.16 / -0.37 | +0.25 (+0.20 to +0.29) |
| 20 | 0.79 / 0.37 | +0.36 (+0.33 to +0.38) | 0.19 / -0.09 | +0.29 (+0.22 to +0.35) | -0.17 / -0.38 | +0.25 (+0.20 to +0.29) |
| 50 | 0.76 / 0.38 | +0.33 (+0.30 to +0.35) | 0.19 / -0.10 | +0.28 (+0.22 to +0.33) | -0.19 / -0.39 | +0.25 (+0.20 to +0.29) |

Chart: `docs/lab/report/gen_holdout_pools.svg` (left: median Sharpe by pool size for each kind, with the random draws' 10th-90th percentile; right: the margin top k - random k by shape group, with its 95% interval).

Noise check of the pool study: the round-19 shapes as round 19 ran them, against the same shapes with the in-phase noise on fresh seeds:

| k | round-19 shapes (84 paths): top / random | round-19 shapes: top - random | noise check (84 paths): top / random | noise check: top - random | noise check, rising (12 paths): top / random | noise check, rising: top - random | noise check, flat (24 paths): top / random | noise check, flat: top - random | noise check, falling (48 paths): top / random | noise check, falling: top - random |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | -0.05 / -0.04 | +0.16 (+0.12 to +0.20) | -0.05 / -0.11 | +0.12 (+0.08 to +0.17) | 0.80 / 0.31 | +0.43 (+0.30 to +0.55) | 0.02 / -0.11 | +0.10 (+0.04 to +0.17) | -0.21 / -0.23 | +0.05 (-0.01 to +0.12) |
| 3 | 0.13 / -0.10 | +0.29 (+0.25 to +0.32) | -0.05 / -0.18 | +0.19 (+0.15 to +0.23) | 0.79 / 0.36 | +0.44 (+0.36 to +0.51) | -0.01 / -0.16 | +0.17 (+0.10 to +0.25) | -0.24 / -0.33 | +0.14 (+0.08 to +0.19) |
| 5 | 0.09 / -0.11 | +0.28 (+0.25 to +0.32) | -0.07 / -0.19 | +0.20 (+0.16 to +0.24) | 0.83 / 0.37 | +0.44 (+0.37 to +0.51) | -0.04 / -0.17 | +0.18 (+0.11 to +0.25) | -0.26 / -0.34 | +0.16 (+0.10 to +0.21) |
| 10 | 0.07 / -0.15 | +0.30 (+0.27 to +0.34) | -0.07 / -0.24 | +0.23 (+0.20 to +0.27) | 0.77 / 0.37 | +0.45 (+0.38 to +0.52) | -0.05 / -0.18 | +0.20 (+0.14 to +0.26) | -0.27 / -0.40 | +0.19 (+0.15 to +0.24) |
| 20 | 0.06 / -0.16 | +0.30 (+0.27 to +0.33) | -0.11 / -0.26 | +0.22 (+0.19 to +0.25) | 0.78 / 0.37 | +0.44 (+0.36 to +0.52) | -0.02 / -0.20 | +0.18 (+0.13 to +0.23) | -0.31 / -0.42 | +0.19 (+0.15 to +0.23) |
| 50 | 0.07 / -0.16 | +0.29 (+0.26 to +0.32) | -0.10 / -0.27 | +0.21 (+0.18 to +0.24) | 0.72 / 0.37 | +0.40 (+0.33 to +0.50) | -0.04 / -0.21 | +0.18 (+0.13 to +0.22) | -0.31 / -0.43 | +0.18 (+0.14 to +0.22) |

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
| 16 | `group-random-50` (median random rule (50 rules)) | group | 0.12 (-0.45 to 0.73) | +3% | -1% | 89% | 14% | 5 of 50 rules |
| 17 | `consensus_trend` | consensus | 0.11 (-0.48 to 0.86) | +4% | -2% | 34% | 12% | 0/144 |
| 18 | `group-all-rules` (median rule (all 5243)) | group | 0.10 (-0.47 to 0.72) | +3% | -1% | 98% | 13% | 258 of 5243 rules |
| 19 | `consensus_slow` | consensus | 0.08 (-0.40 to 0.74) | +3% | -2% | 56% | 18% | 0/144 |
| 20 | `hold-qqq` | reference | 0.07 (-0.45 to 0.93) | +2% | -9% | 89% | 39% | 21/144 |
| 21 | `ew-all-rules` (all 5243 rules, equal weight) | ew | 0.05 (-0.59 to 0.74) | +3% | -1% | 24% | 8% | 0/144 |
| 22 | `ew-random-50` (the random 50, equal weight) | ew | 0.05 (-0.68 to 0.72) | +3% | -2% | 27% | 10% | 0/144 |
| 23 | `consensus_calls` | consensus | 0.02 (-0.57 to 0.76) | +2% | -3% | 63% | 22% | 0/144 |
| 24 | `slow-levered-trend-rider` (Slow levered trend rider) | template | 0.01 (-0.53 to 0.73) | -2% | -17% | 95% | 64% | 30/144 |
| 25 | `slow-family-balanced-aggressive` (Slow family-balanced aggressive) | template | 0.01 (-0.51 to 0.68) | +1% | -6% | 74% | 38% | 0/144 |
| 26 | `levered-trend-rider` (Levered trend rider) | template | -0.00 (-0.53 to 0.68) | -3% | -16% | 94% | 60% | 27/144 |
| 27 | `family-balanced-aggressive` (Family-balanced aggressive) | template | -0.01 (-0.53 to 0.69) | +0% | -6% | 76% | 38% | 1/144 |
| 28 | `slow-generated-survivors-core-and-satellite` (Slow generated survivors core and satellite) | template | -0.02 (-0.66 to 0.74) | +2% | -1% | 33% | 13% | 0/144 |
| 29 | `gen-risk-off` | blend | -0.02 (-0.61 to 0.82) | +2% | -2% | 38% | 13% | 0/144 |
| 30 | `generated-survivors-core-and-satellite-60-40` (Generated survivors core and satellite (60/40)) | template | -0.02 (-0.66 to 0.76) | +2% | -1% | 32% | 13% | 0/144 |
| 31 | `credit-confirmed-trend` (Credit-confirmed trend) | template | -0.04 (-0.60 to 0.56) | -1% | -9% | 81% | 46% | 3/144 |
| 32 | `gen-core-satellite` | blend | -0.04 (-0.62 to 0.73) | +2% | -2% | 32% | 13% | 0/144 |
| 33 | `aggressive-with-diversified-risk-off` (Aggressive with diversified risk-off) | template | -0.05 (-0.57 to 0.78) | -3% | -16% | 94% | 58% | 30/144 |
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
| `ew-random-50` | -0.26 | -0.62 | 0.41 | 0.44 | -0.88 | -0.41 | 0.15 | 0.65 | 0.38 | 1.17 | -0.06 | -0.12 |
| `ew-all-rules` | -0.27 | -0.56 | 0.42 | 0.40 | -0.90 | -0.31 | 0.17 | 0.68 | 0.39 | 1.21 | -0.02 | -0.14 |
| `gen-top-20` | 0.00 | -0.21 | 0.62 | 0.84 | -0.39 | -0.15 | 0.46 | 0.98 | 0.71 | 1.41 | 0.26 | 0.16 |
| `slow-levered-trend-rider` | -0.07 | -0.35 | 0.62 | 0.49 | -0.67 | -0.22 | 0.22 | 0.56 | 0.12 | 0.75 | -0.28 | -0.32 |
| `consensus_lev_braked` | -0.19 | -0.24 | 0.41 | 0.23 | -0.64 | -0.08 | 0.30 | 0.83 | 0.36 | 1.13 | 0.04 | -0.03 |
| `group-survivors` | -0.03 | -0.22 | 0.48 | 0.72 | -0.36 | -0.10 | 0.35 | 0.82 | 0.53 | 1.21 | 0.19 | 0.13 |
| `group-random-50` | -0.15 | -0.30 | 0.29 | 0.42 | -0.49 | -0.19 | 0.15 | 0.55 | 0.36 | 0.88 | 0.04 | -0.04 |
| `group-all-rules` | -0.16 | -0.30 | 0.29 | 0.31 | -0.52 | -0.16 | 0.16 | 0.54 | 0.33 | 0.86 | -0.02 | -0.03 |

Paired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):

| sideways_decade | stagflation_grind | meltup_collapse | whipsaw_bull | slow_bleed_bear | japan_decline | trend_flip_yearly | nineties_bull | low_vol_grind | recovery_bull | rising_rates_bull | rotation_led |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| +0.17 | +0.14 | +0.20 | +0.33 | +0.16 | +0.06 | +0.23 | +0.31 | +0.27 | +0.33 | +0.26 | +0.24 |

## Survivors vs random: tests (SYNTHETIC scenarios)

| test | value | 95% interval | p | outside noise |
|---|---:|---|---:|---|
| paired path bootstrap, mean Sharpe (survivors - random 50) | +0.225 | +0.209 to +0.241 | < 0.001 | yes |
| paired path bootstrap, equal-weight Sharpe (survivors - random 50) | +0.310 | +0.290 to +0.331 | < 0.001 | yes |
| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | 0.279 | subsets 0.017 to 0.116 (median 0.070) | < 0.001 | yes |
| the same for the random 50 (sanity check) | 0.067 | subsets 0.017 to 0.117 | 0.540 | no |
| Spearman screen vs holdout, survivors + random 50 | 0.72 | | | |
| Spearman screen vs holdout, all rules | 0.63 | | | |
| Spearman screen vs holdout, survivors only | 0.14 | | | |
| Spearman screen vs holdout, random 50 only | 0.57 | | | |

The paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the 12 seeds of a shape as independent draws of it; with only 12 shapes the interval says nothing about shapes this test does not include.

## The survivors and the random 50 (SYNTHETIC scenarios)

Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the 144 paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.

| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| survivor | gen_4957 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… | 0.74 | 100 | 0.29 | 93 | +5% | 72% | 0/144 |
| survivor | gen_5157 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.75 | 100 | 0.32 | 97 | +6% | 45% | 0/144 |
| survivor | gen_5115 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.73 | 100 | 0.18 | 74 | +4% | 47% | 0/144 |
| survivor | gen_5135 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.79 | 100 | 0.24 | 87 | +5% | 45% | 0/144 |
| survivor | gen_5113 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.74 | 100 | 0.33 | 98 | +5% | 34% | 0/144 |
| survivor | gen_4982 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… | 0.64 | 99 | 0.41 | 100 | +6% | 36% | 0/144 |
| survivor | gen_5111 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… | 0.81 | 100 | 0.30 | 95 | +5% | 35% | 0/144 |
| survivor | gen_5160 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.72 | 100 | 0.35 | 98 | +5% | 40% | 0/144 |
| survivor | gen_5097 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… | 0.72 | 100 | 0.27 | 92 | +5% | 63% | 0/144 |
| survivor | gen_4973 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… | 0.75 | 100 | 0.40 | 100 | +7% | 54% | 0/144 |
| survivor | gen_4990 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … | 0.71 | 100 | 0.35 | 98 | +6% | 47% | 0/144 |
| survivor | gen_5125 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.68 | 99 | 0.37 | 99 | +5% | 32% | 0/144 |
| survivor | gen_4534 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… | 0.77 | 100 | 0.31 | 95 | +6% | 66% | 0/144 |
| survivor | gen_5134 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… | 0.84 | 100 | 0.30 | 94 | +5% | 37% | 0/144 |
| survivor | gen_4178 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.71 | 100 | 0.18 | 73 | +4% | 54% | 0/144 |
| survivor | gen_3469 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… | 0.74 | 100 | 0.33 | 98 | +5% | 33% | 0/144 |
| survivor | gen_5154 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… | 0.67 | 99 | 0.30 | 95 | +5% | 31% | 0/144 |
| survivor | gen_4501 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.65 | 99 | 0.29 | 93 | +5% | 30% | 0/144 |
| survivor | gen_5210 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… | 0.68 | 99 | 0.14 | 63 | +4% | 45% | 0/144 |
| survivor | gen_4947 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% … | 0.62 | 99 | 0.37 | 99 | +5% | 38% | 0/144 |
| survivor | gen_4816 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… | 0.62 | 99 | 0.36 | 99 | +7% | 78% | 1/144 |
| survivor | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.57 | 97 | 0.29 | 94 | +5% | 33% | 0/144 |
| survivor | gen_4526 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… | 0.54 | 95 | 0.30 | 94 | +5% | 48% | 0/144 |
| survivor | gen_5138 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.63 | 99 | 0.34 | 98 | +5% | 33% | 0/144 |
| survivor | gen_4847 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop ·… | 0.57 | 97 | 0.29 | 94 | +5% | 47% | 0/144 |
| survivor | gen_4943 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · tim… | 0.62 | 99 | 0.27 | 92 | +5% | 66% | 0/144 |
| survivor | gen_5116 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.66 | 99 | 0.34 | 98 | +5% | 22% | 0/144 |
| survivor | gen_5114 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… | 0.64 | 99 | 0.21 | 80 | +4% | 47% | 0/144 |
| survivor | gen_4249 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… | 0.60 | 98 | 0.12 | 55 | +3% | 52% | 0/144 |
| survivor | gen_5112 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… | 0.64 | 99 | 0.22 | 82 | +4% | 45% | 0/144 |
| survivor | gen_5118 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… | 0.76 | 100 | 0.30 | 94 | +5% | 27% | 0/144 |
| survivor | gen_4207 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… | 0.66 | 99 | 0.21 | 81 | +4% | 29% | 0/144 |
| survivor | gen_5197 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … | 0.67 | 99 | 0.11 | 53 | +3% | 34% | 0/144 |
| survivor | gen_4679 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… | 0.64 | 99 | 0.31 | 95 | +5% | 59% | 0/144 |
| survivor | gen_5137 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.63 | 99 | 0.24 | 87 | +5% | 45% | 0/144 |
| survivor | gen_4500 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… | 0.61 | 98 | 0.27 | 91 | +5% | 32% | 0/144 |
| survivor | gen_4956 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… | 0.72 | 100 | 0.20 | 78 | +4% | 58% | 0/144 |
| survivor | gen_4970 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… | 0.62 | 99 | 0.34 | 98 | +5% | 36% | 0/144 |
| survivor | gen_5171 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.30 | 94 | +4% | 30% | 0/144 |
| survivor | gen_5108 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… | 0.63 | 99 | 0.19 | 76 | +4% | 38% | 0/144 |
| survivor | gen_5155 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.59 | 98 | 0.27 | 91 | +4% | 45% | 0/144 |
| survivor | gen_5106 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… | 0.70 | 100 | 0.24 | 87 | +4% | 41% | 0/144 |
| survivor | gen_4502 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … | 0.64 | 99 | 0.29 | 93 | +5% | 37% | 0/144 |
| survivor | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.67 | 99 | 0.24 | 86 | +4% | 30% | 0/144 |
| survivor | gen_5156 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… | 0.65 | 99 | 0.21 | 79 | +4% | 36% | 0/144 |
| survivor | gen_3969 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… | 0.65 | 99 | 0.33 | 98 | +5% | 29% | 0/144 |
| survivor | gen_4993 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… | 0.61 | 98 | 0.30 | 94 | +5% | 32% | 0/144 |
| survivor | gen_5100 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… | 0.62 | 99 | 0.29 | 94 | +5% | 33% | 0/144 |
| survivor | gen_5211 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … | 0.61 | 98 | 0.21 | 80 | +4% | 42% | 0/144 |
| survivor | gen_5149 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.75 | 100 | 0.32 | 96 | +6% | 48% | 0/144 |
| random | gen_0031 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQ… | 0.52 | 94 | 0.28 | 92 | +5% | 45% | 0/144 |
| random | gen_0144 | TSMOM 126d · SPY above 200d SMA · ATR risk 2% · time stop · 2x SPY (S… | 0.55 | 96 | 0.15 | 66 | +4% | 33% | 0/144 |
| random | gen_0318 | TSMOM 252d · HYG/IEF above 50d SMA · equal weight · ATR trail 3x · QQ… | -0.15 | 6 | -0.28 | 4 | -2% | 82% | 4/144 |
| random | gen_0628 | Donchian 55/20 breakout · SPY above 200d SMA · equal weight · drawdow… | 0.01 | 15 | -0.11 | 13 | +1% | 56% | 0/144 |
| random | gen_0822 | IBS dip in uptrend · VIX below VIX3M · equal weight · signal flip · S… | 0.25 | 47 | 0.18 | 72 | +4% | 41% | 0/144 |
| random | gen_0897 | Dual momentum 126d vs IEF · HYG/IEF above 50d SMA · equal weight · AT… | 0.37 | 70 | 0.18 | 74 | +3% | 45% | 0/144 |
| random | gen_0976 | Dual momentum 252d vs IEF · no filter · vol target 10% · time stop · … | 0.04 | 17 | 0.20 | 78 | +3% | 33% | 0/144 |
| random | gen_1041 | Sector momentum 63d top 3 · VIX below VIX3M · equal weight · time sto… | 0.42 | 80 | 0.05 | 38 | +2% | 70% | 0/144 |
| random | gen_1319 | TSMOM 63d accelerating · SPY within 10% of 1y high · vol target 10% ·… | 0.12 | 26 | 0.08 | 45 | +3% | 26% | 0/144 |
| random | gen_1389 | TSMOM 63d accelerating · no filter · vol target 20% · profit-take 15%… | 0.38 | 72 | -0.09 | 15 | +2% | 49% | 0/144 |
| random | gen_1492 | MACD 12/26/9 trend · VIX below VIX3M · equal weight · time stop · SPY… | 0.40 | 77 | -0.04 | 21 | +2% | 36% | 0/144 |
| random | gen_1537 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · equal weight · chandelie… | -0.28 | 2 | -0.63 | 1 | -5% | 78% | 1/144 |
| random | gen_1562 | Keltner 20/2 ATR breakout · SPY 20d vol below 1y median · vol target … | 0.32 | 59 | 0.11 | 52 | +3% | 33% | 0/144 |
| random | gen_1703 | Volatility-contraction breakout · HYG/IEF above 50d SMA · vol target … | 0.37 | 69 | 0.19 | 76 | +3% | 18% | 0/144 |
| random | gen_1761 | Volatility-contraction breakout · HYG/IEF above 50d SMA · ATR risk 2%… | 0.18 | 35 | 0.04 | 37 | +2% | 15% | 0/144 |
| random | gen_1896 | Sector breadth 6 of 9 above 200d · SPY within 10% of 1y high · vol ta… | 0.23 | 43 | 0.06 | 41 | +3% | 48% | 0/144 |
| random | gen_2065 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ … | 0.36 | 68 | 0.12 | 56 | +3% | 29% | 0/144 |
| random | gen_2085 | SMA 20/100 cross · VIX below VIX3M · equal weight · time stop · SPY d… | 0.17 | 34 | -0.02 | 24 | +1% | 74% | 0/144 |
| random | gen_2385 | SMA 20/100 cross · SPY within 10% of 1y high · ATR risk 2% · chandeli… | 0.09 | 23 | 0.13 | 58 | +3% | 29% | 0/144 |
| random | gen_2453 | Donchian 55/20 breakout · SPY 20d vol below 1y median · vol target 10… | 0.25 | 47 | 0.16 | 67 | +3% | 22% | 0/144 |
| random | gen_2597 | IBS dip in uptrend · SPY within 10% of 1y high · vol target 20% · ATR… | 0.04 | 17 | 0.14 | 62 | +4% | 48% | 0/144 |
| random | gen_2712 | TSMOM 63d · SPY above 200d SMA · vol target 20% · signal flip · 2x QQ… | 0.43 | 82 | 0.21 | 79 | +4% | 65% | 0/144 |
| random | gen_2822 | TSMOM 252d · no filter · ATR risk 2% · time stop · QQQ shares · weekl… | 0.30 | 56 | 0.20 | 77 | +4% | 30% | 0/144 |
| random | gen_2847 | TSMOM 252d · VIX below VIX3M · ATR risk 2% · drawdown floor 25% · 3x … | 0.29 | 53 | 0.22 | 82 | +5% | 35% | 0/144 |
| random | gen_2883 | SMA 20/100 cross · no filter · equal weight · ATR trail 3x · QQQ shar… | 0.32 | 60 | 0.09 | 48 | +3% | 59% | 0/144 |
| random | gen_3027 | Donchian 55/20 breakout · HYG/IEF above 50d SMA · vol target 20% · AT… | 0.34 | 64 | 0.15 | 64 | +4% | 47% | 0/144 |
| random | gen_3067 | 52-week high breakout · no filter · ATR risk 2% · ATR trail 3x · SPY … | -0.02 | 13 | -0.01 | 27 | +3% | 23% | 0/144 |
| random | gen_3205 | Dual momentum 252d vs IEF · HYG/IEF above 50d SMA · vol target 10% · … | 0.17 | 34 | 0.23 | 83 | +4% | 27% | 0/144 |
| random | gen_3313 | TSMOM 12-1 month · HYG/IEF above 50d SMA · ATR risk 2% · signal flip … | 0.33 | 61 | 0.31 | 96 | +5% | 33% | 0/144 |
| random | gen_3389 | TSMOM 63d accelerating · SPY within 10% of 1y high · ATR risk 2% · ti… | 0.12 | 26 | 0.14 | 63 | +3% | 27% | 0/144 |
| random | gen_3419 | TSMOM 63d accelerating · no filter · equal weight · signal flip · SPY… | 0.30 | 55 | 0.02 | 31 | +2% | 68% | 0/144 |
| random | gen_3478 | MACD 12/26/9 trend · no filter · ATR risk 2% · signal flip · 2x QQQ (… | 0.66 | 99 | 0.17 | 70 | +4% | 36% | 0/144 |
| random | gen_3831 | TSMOM 252d · SPY 20d vol below 1y median · equal weight · chandelier … | 0.00 | 14 | -0.01 | 26 | +2% | 62% | 0/144 |
| random | gen_3905 | Donchian 55/20 breakout · SPY above 200d SMA · vol target 10% · ATR t… | 0.12 | 27 | 0.00 | 28 | +2% | 43% | 0/144 |
| random | gen_4025 | SMA 20/100 cross · SPY within 10% of 1y high · ATR risk 2% · time sto… | 0.27 | 49 | 0.11 | 53 | +3% | 29% | 0/144 |
| random | gen_4068 | SMA 50/200 cross · SPY 20d vol below 1y median · vol target 20% · dra… | 0.29 | 53 | 0.27 | 91 | +5% | 53% | 0/144 |
| random | gen_4222 | Bollinger 20/2 breakout · SPY 20d vol below 1y median · ATR risk 2% ·… | 0.34 | 64 | 0.16 | 68 | +3% | 23% | 0/144 |
| random | gen_4259 | Bollinger 20/2 breakout · no filter · equal weight · chandelier 3x AT… | -0.01 | 14 | -0.31 | 3 | -2% | 77% | 1/144 |
| random | gen_4492 | Aroon(25) up over down · SPY within 10% of 1y high · vol target 10% ·… | 0.12 | 27 | 0.14 | 63 | +3% | 27% | 0/144 |
| random | gen_4544 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … | 0.57 | 97 | 0.29 | 94 | +5% | 33% | 0/144 |
| random | gen_4596 | Aroon(25) up over down · SPY above 200d SMA · vol target 20% · drawdo… | 0.15 | 31 | 0.05 | 38 | +2% | 39% | 0/144 |
| random | gen_4606 | Aroon(25) up over down · no filter · equal weight · signal flip · SPY… | 0.12 | 26 | -0.15 | 10 | -2% | 81% | 7/144 |
| random | gen_4620 | Aroon(25) up over down · SPY above 200d SMA · equal weight · time sto… | 0.18 | 35 | -0.09 | 15 | -0% | 71% | 0/144 |
| random | gen_4701 | Ichimoku 9/26/52 above cloud · SPY 20d vol below 1y median · vol targ… | 0.38 | 73 | 0.27 | 91 | +5% | 43% | 0/144 |
| random | gen_4810 | Heikin-Ashi 3-bar trend · SPY within 10% of 1y high · vol target 20% … | 0.09 | 22 | 0.02 | 32 | +3% | 44% | 0/144 |
| random | gen_4846 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… | 0.67 | 99 | 0.24 | 86 | +4% | 30% | 0/144 |
| random | gen_4974 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… | 0.23 | 44 | 0.25 | 88 | +4% | 24% | 0/144 |
| random | gen_5073 | 3/10 oscillator momentum · SPY 20d vol below 1y median · equal weight… | -0.92 | 0 | -0.81 | 0 | -5% | 89% | 14/144 |
| random | gen_5132 | Kaufman AMA 10/2/30 trend · SPY above 200d SMA · vol target 20% · ATR… | 0.46 | 86 | 0.11 | 52 | +3% | 60% | 0/144 |
| random | gen_5212 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … | 0.50 | 91 | 0.20 | 77 | +4% | 31% | 0/144 |

Chart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).
