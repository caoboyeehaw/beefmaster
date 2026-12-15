# Fresh sealed holdout of the generated survivors on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. The main holdout (`holdout.md`, seeds 13001 and 17001 up) was looked at in rounds 19 to 22 while choosing the pool size and the survivor pool template, so it is no longer untouched. This run replays its design on fresh seeds and reads only the comparisons below, fixed before the run.

Command: `bm-lab generate --holdout --fresh` (27 s)

## Pre-registered comparisons (fixed in code before the first run)

- **Paths**: the 12 shapes of `holdout.md` with the same treatment, 12 seeds each that no earlier step used: the 7 round-19 shapes with the per-seed jitter on seeds 23001-23012, the 5 round-20 shapes with the jitter and the in-phase noise on seeds 27001-27012 (144 paths). No noise check.
- **Computed**: hold SPY, the template "Survivor pool (top 30, equal weight)", the 50 survivors of `survivors.csv` and the main holdout's 50 random rules (seed `0x4f1d202600190050`) as equal-weight portfolios, and equal-weight pools of the top [5, 20, 50] survivors. Nothing else runs on these paths, so nothing else can be read off them.
- **Only these three comparisons count.** Everything is over all paths; Sharpe is over the cash yield per path; intervals resample paths within shape (10000 draws).
  - **(a)** Claim: The survivors beat rules drawn at random (the main holdout as round 22 reran it: equal-weight survivors minus equal-weight random 50, +0.32 Sharpe per path, 95% +0.29 to +0.34). Measure: On each path, the Sharpe over the cash yield of the equal-weight survivors (`ew-survivors`: equal money in the 50 survivors, traded back every 21 bars) minus that of the equal-weight random 50 (`ew-random-50`: the main holdout's control draw). Reported: the mean over all paths with a 95% paired bootstrap interval (paths resampled within shape, 10,000 draws) and a one-sided p-value. The claim holds if the 95% interval is above zero.
  - **(b)** Claim: The survivor pool template beats SPY with a far smaller drawdown (the main holdout as round 22 reran it: median Sharpe 0.345 vs 0.138, worst drawdown 34% vs 86%). Measure: "Survivor pool (top 30, equal weight)" minus hold SPY over all paths: median Sharpe of each and the difference of the medians; the worst drawdown on any path of each. Also reported: the mean per-path Sharpe difference with a 95% paired bootstrap interval. The claim holds if the pool's median Sharpe is above SPY's and its worst drawdown is below SPY's.
  - **(c)** Claim: Pool 20 to 50 survivors rather than 5 (round 20; the main holdout as round 22 reran it: median Sharpe 0.33 / 0.34 / 0.32 and worst drawdown 45% / 35% / 31% for the top 5 / 20 / 50). Measure: Equal-weight pools of the top 5, top 20 and top 50 survivors by screen order (traded back every 21 bars): median Sharpe and worst drawdown of each over all paths, and the mean per-path Sharpe differences top 20 - top 5, top 50 - top 5 and top 50 - top 20 with 95% paired bootstrap intervals. The claim holds if the top 20 and the top 50 each have a worst drawdown below the top 5's and a mean per-path Sharpe difference over the top 5 at or above zero.
- **Sealed**: no rule, blend, template, pool size or setting may be picked, tuned or dropped by these numbers. A round that does spends this holdout too.

## Results (SYNTHETIC scenarios, 144 paths)

| row | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |
|---|---:|---:|---:|---:|---:|---:|
| hold SPY | 0.08 (-0.43 to 0.85) | 2% | -8% | 83% | 39% | 16/144 |
| Survivor pool (top 30, equal weight) | 0.27 (-0.38 to 1.19) | 5% | -1% | 37% | 13% | 0/144 |
| survivors, equal weight | 0.26 (-0.42 to 1.16) | 5% | -1% | 37% | 12% | 0/144 |
| random 50, equal weight | 0.07 (-0.57 to 0.89) | 3% | -1% | 30% | 11% | 0/144 |
| top 5 survivors, equal weight | 0.27 (-0.30 to 1.17) | 5% | -1% | 49% | 18% | 0/144 |
| top 20 survivors, equal weight | 0.28 (-0.37 to 1.19) | 5% | -1% | 39% | 13% | 0/144 |
| top 50 survivors, equal weight | 0.26 (-0.42 to 1.16) | 5% | -1% | 37% | 12% | 0/144 |

| comparison | result | claim |
|---|---|---|
| (a) EW survivors - EW random 50, mean Sharpe per path | +0.27 (95% +0.25 to +0.30), p < 0.001 | **holds** |
| (b) pool (top 30) - SPY: median Sharpe; worst DD | 0.27 vs 0.08 (+0.19); worst DD 37% vs 83%; per path +0.17 (95% +0.14 to +0.20), p < 0.001 | **holds** |
| (c) pool size: median Sharpe / worst DD; mean Sharpe margins | top 5 0.27 / 49%, top 20 0.28 / 39%, top 50 0.26 / 37%; 20 - 5 -0.01 (95% -0.02 to +0.00), p 0.880; 50 - 5 -0.03 (95% -0.04 to -0.01), p 1.000; 50 - 20 -0.02 (95% -0.03 to -0.01), p 1.000 | **fails** |

Chart: `docs/lab/report/gen_holdout_fresh.svg`. The CSV (`holdout_fresh.csv`) holds the same numbers and nothing more.

Caveats: the same five-factor generator as the screen and the main holdout, so this tests fresh draws of the same 12 shapes, not a new market model; the bootstrap treats a shape's seeds as independent and says nothing about shapes outside these 12. None of this is market data.
