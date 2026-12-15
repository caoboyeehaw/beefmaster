# Walk-forward pools on fresh paths (round 25, SYNTHETIC scenarios, not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths that no earlier run used; none has been checked on real bars. The pools pick from each path's past only; the static survivor rows are the exception, chosen with hindsight on other synthetic paths (`bm-lab generate`).

Command: `bm-lab generate --walk-forward --fresh` (1692 s)

## Setup (SYNTHETIC scenarios, fixed before the first run)

- **Paths**: 50 chained-regime 20-year paths, seeds 31001-31050, the generator of `walkforward.md` (`generated_robust::chain`). No earlier run used these seeds: `generate` uses 1 and up and 1001 and up, `--robust` 5001-5050, `--walk-forward` 7001-7050, `--costs` 9001 and up, `--holdout` 13001 and 17001 up, `--holdout --fresh` 23001 and 27001 up.
- **Machinery**: the same as `walkforward.md` (`generated_wf`): all 7228 generated rules run once over each whole path; each year from the third, each pool is refit from the trailing window only and held at equal weight for the year at 10 bps per unit of turnover; the "+10 bps" columns charge every held rule 10 bps per side on its own trading.
- **Computed**: the round-23 pools (`wf-net-sharpe-pool-30`, `wf-net-sharpe-5y-cap-pool-30`), the round-24 pools (`wf-persist-5y-cap-pool-30`, `wf-shrunk-5y-cap-pool-30`, `wf-net-sharpe-exp-cap-pool-30`, `wf-net-sharpe-5y-cap-pool-60`, `wf-growth-5y-cap-pool-30`), the round-25 pools (`wf-combo-5y-cap-pool-30`, `wf-shrunk60-5y-cap-pool-30`), `static-50` and `static-top-10` (the 50 survivors of `survivors.csv`, picked with hindsight on other paths), `all-rules`, `hold-spy` and `hold-qqq`. The round-17 and round-18 top-k families and the consensus rules are not scored, so nothing else can be read off these paths.
- **Round 25 pools**: `wf-combo-5y-cap-pool-30` averages each rule's ranks under `shrunk-5y-cap` and `net-sharpe-exp-cap` (rules ranked by both, under 300% turnover a year); `wf-shrunk60-5y-cap-pool-30` is the shrunk pool with d / (d + 60) instead of d / (d + 20), to show how sensitive the shrunk result is to the shrink strength. Both were chosen **after** seeing round 24, which is why they are judged on these paths and not on seeds 7001 and up.

## Pre-registered checks (written before any result)

Only these three checks count; everything else below is descriptive. Sharpe is the median over paths of the held years' Sharpe over cash, at the engine's costs.

**(a)** Round 24's best no-hindsight pool, `wf-shrunk-5y-cap-pool-30`, beats round 23's `wf-net-sharpe-5y-cap-pool-30` (round 24 on seeds 7001-7050: median held-year Sharpe 0.23 vs 0.19, the best of five pools tried there).

- Measured: The median over paths of the held years' Sharpe over cash of each pool at the engine's costs, and the difference of the medians; and per path the shrunk pool's Sharpe minus round 23's, the mean over paths with a 95% paired bootstrap interval (10,000 resamples of the paths) and a one-sided p-value.
- Holds if the shrunk pool's median Sharpe is above round 23's and the 95% interval of the mean per-path difference is above zero.

**(b)** Without hindsight a pool still beats holding every rule and SPY (round 24: the pools other than growth 0.13 to 0.23, all-rules 0.06, SPY 0.02).

- Measured: The median held-year Sharpe at the engine's costs of the eight no-hindsight pools other than `wf-growth-5y-cap-pool-30` (the two round-23 pools, `persist`, `shrunk`, `net-sharpe-exp-cap`, the pool of 60, and the two round-25 pools) against `all-rules` and `hold-spy`.
- Holds if every one of the eight pools has a median Sharpe above both `all-rules` and `hold-spy`.

**(c)** The survivor pool picked with hindsight on other paths stays ahead of every pool picked without it (round 24: `static-50` 0.34, the best no-hindsight pool 0.23).

- Measured: The median held-year Sharpe at the engine's costs of `static-50` against the highest median of the nine no-hindsight pools (growth included).
- Holds if `static-50`'s median Sharpe is above the best no-hindsight pool's.

## Results (SYNTHETIC scenarios, 50 paths, 18 held years each)

| method | round | Sharpe | Sharpe +10 bps | CAGR median / p10 | CAGR +10 bps | worst DD | worst DD +10 bps | median DD | rule turnover / yr | survivors held |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wf-net-sharpe-pool-30` | 23 | 0.13 | 0.05 | +3% / +1% | +2% | -32% | -32% | -18% | 525% | 1% |
| `wf-net-sharpe-5y-cap-pool-30` | 23 | 0.21 | 0.17 | +3% / +1% | +2% | -26% | -28% | -12% | 219% | 2% |
| `wf-persist-5y-cap-pool-30` | 24 | 0.16 | 0.12 | +3% / +1% | +3% | -37% | -38% | -13% | 232% | 2% |
| `wf-shrunk-5y-cap-pool-30` | 24 | 0.27 | 0.23 | +3% / +1% | +3% | -19% | -20% | -11% | 266% | 3% |
| `wf-net-sharpe-exp-cap-pool-30` | 24 | 0.22 | 0.18 | +3% / +1% | +3% | -25% | -26% | -12% | 194% | 3% |
| `wf-net-sharpe-5y-cap-pool-60` | 24 | 0.22 | 0.18 | +3% / +1% | +2% | -25% | -26% | -12% | 213% | 2% |
| `wf-growth-5y-cap-pool-30` | 24 | 0.05 | 0.03 | +2% / -0% | +2% | -52% | -53% | -29% | 168% | 1% |
| `wf-combo-5y-cap-pool-30` | 25 | 0.27 | 0.23 | +3% / +2% | +3% | -20% | -21% | -11% | 224% | 4% |
| `wf-shrunk60-5y-cap-pool-30` | 25 | 0.26 | 0.20 | +3% / +2% | +3% | -20% | -20% | -11% | 279% | 4% |
| `hold-spy` | - | 0.07 | 0.07 | +0% / -3% | +0% | -82% | -82% | -69% | 0% | n/a |
| `hold-qqq` | - | 0.07 | 0.07 | -0% / -4% | -0% | -84% | -84% | -71% | 0% | n/a |
| `static-top-10` | - | 0.40 | 0.35 | +5% / +3% | +5% | -31% | -32% | -20% | 547% | 100% |
| `static-50` | - | 0.38 | 0.31 | +5% / +2% | +4% | -28% | -29% | -17% | 567% | 100% |
| `all-rules` | - | 0.13 | 0.04 | +2% / +1% | +2% | -29% | -34% | -14% | 511% | 1% |

"Survivors held" is the share of held rule-years in the 50 survivors. Round 25's pools were chosen after round 24; the other pools were declared before round 24's run.

## Checks

- **(a) holds**: median Sharpe `wf-shrunk-5y-cap-pool-30` 0.27 vs `wf-net-sharpe-5y-cap-pool-30` 0.21 (difference of medians +0.06); per path the shrunk pool minus round 23's averages +0.061 (95% interval +0.037 to +0.085, one-sided p < 0.001, 50 paths).
- **(b) holds**: the 8 pools other than growth have median Sharpe 0.13 to 0.27, against `all-rules` 0.13 and `hold-spy` 0.07.
- **(c) holds**: `static-50` (hindsight) 0.38 vs the best no-hindsight pool, `wf-shrunk-5y-cap-pool-30` 0.27.

| check | holds if | verdict |
|---|---|---|
| (a) | the shrunk pool's median Sharpe is above round 23's and the 95% interval of the mean per-path difference is above zero. | holds |
| (b) | every one of the eight pools has a median Sharpe above both `all-rules` and `hold-spy`. | holds |
| (c) | `static-50`'s median Sharpe is above the best no-hindsight pool's. | holds |

## Descriptive: every pool against round 23 (not pre-registered)

Per path, each pool's held-year Sharpe minus `wf-net-sharpe-5y-cap-pool-30`'s, the mean over paths with a 95% paired bootstrap interval. 8 intervals, so one may miss zero by luck alone; none of them is a check.

| pool | round | mean per-path difference | 95% interval | one-sided p |
|---|---:|---:|---:|---:|
| `wf-net-sharpe-pool-30` | 23 | -0.028 | -0.074 to +0.017 | 0.885 |
| `wf-persist-5y-cap-pool-30` | 24 | -0.007 | -0.038 to +0.025 | 0.661 |
| `wf-shrunk-5y-cap-pool-30` | 24 | +0.061 | +0.036 to +0.085 | < 0.001 |
| `wf-net-sharpe-exp-cap-pool-30` | 24 | +0.064 | +0.033 to +0.096 | < 0.001 |
| `wf-net-sharpe-5y-cap-pool-60` | 24 | +0.004 | -0.009 to +0.018 | 0.272 |
| `wf-growth-5y-cap-pool-30` | 24 | -0.119 | -0.143 to -0.094 | 1.000 |
| `wf-combo-5y-cap-pool-30` | 25 | +0.097 | +0.066 to +0.129 | < 0.001 |
| `wf-shrunk60-5y-cap-pool-30` | 25 | +0.066 | +0.037 to +0.094 | < 0.001 |

## Notes

- These are SYNTHETIC paths drawn from six regimes in random order, four of them crashes or shocks, so SPY's numbers are harsher than history. Compare rows with each other on the same paths, not with real markets.
- Fresh paths, same generator: this tests fresh draws of the same chained-regime model, not a new market model, and it says nothing about real prices.
- Once a later round picks, tunes or drops anything by these numbers, these paths are spent too. Per-path rows are in `walkforward_fresh.csv` (`part` = path).
