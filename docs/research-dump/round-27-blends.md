# Wave 2: blends that hold up when every choice uses past data only

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Research note for beefmaster, 2026-12-17. Nothing in the repo was changed. Scripts are in `wave2/scripts/`, and all outputs are in `/tmp/wave2-blend/` (`out/variants.csv` has every variant).

**What the numbers are.** These are real-price walk-forward fold results: the yearly out-of-sample folds in `docs/lab/*_folds.csv` (Yahoo daily prices, after the lab's costs). Each January from 2008 to 2026, every choice reads only folds of earlier years: which rows, their weights, and the leverage. The test runs from 2008-01-04 to 2026-12-08, which is 18 full years plus a partial 2026. The universes are today's survivor lists. Put and call rows (†) use model-priced options.

**Backtests do not guarantee live returns.**

## TL;DR

1. **The allocator matters less than the sleeve pool and the leverage.**
   - Across 25 selection rules, equal weight, with or without a half-Kelly cap, had the best or tied-best median excess Sharpe in every pool.
   - Cluster-equal-risk (CERC, a port of `bm_blend::cluster::risk_budget` at ρ ≥ 0.7) doubles the effective number of bets (ENB 2.2 → 4.6 on the no-put pool). It also lowers the excess Sharpe (0.81 → 0.75) and the CAGR (10.2% → 7.2%), because the "independent" clusters it funds are low-return ones.
   - Inverse vol lands in between.
   - A 10% vol-target overlay estimated on yearly data hurt everywhere.
2. **Ranking helps a little; picking among variants mostly does not.**
   - Top-N by expanding trailing Sharpe beat unranked equal weight by about +0.1 to +0.2 excess Sharpe. That gain is inside one standard error (about 0.3).
   - The probability of backtest overfitting (PBO, CSCV) across my variants was 0.50 to 0.90. Picking the best variant in-sample is about a coin flip out of sample.
3. **Leverage is where the CAGR comes from.** A half-Kelly cap allowed up to 2x (borrowing at the T-bill rate + 0.5%) roughly doubles CAGR at the same Sharpe. It puts the blends above SPY's 11.0% with about half of SPY's year-end drawdown.
4. **The results lean on survivors and model-priced options.**
   - Without the chip stocks, the no-option blends stay ahead of SPY.
   - Without today's ~20 mega-winners, or on ETF rows only, every blend falls to SPY's Sharpe or a little above it.
   - Put sleeves (†) lift the best Sharpe from about 0.9 to about 1.1 and carry 40% of that blend's return.

SPY buy-and-hold over the same folds: Sharpe 0.73 ± 0.37 (excess over T-bill 0.66 ± 0.36), CAGR 11.0%, max year-end drawdown 32.7%, Calmar 0.34, ENB 1. In 2021-26: excess Sharpe 0.66, CAGR 13.5%, drawdown 18.4%.

### The best three (real-price fold results, 2008-2026)

| Blend | Sleeves and allocator | Sharpe ± SE (excess) | CAGR | Max DD (year-end) | Calmar | ENB (avg / 2026) | DSR, N=906 / 4,530 | P(Sharpe > SPY's) | 2021-26 excess Sharpe / CAGR |
|---|---|---|---|---|---|---|---|---|---|
| **A. Stock core, half-Kelly to 2x** | Top 40 stock-only rows by expanding trailing Sharpe (at most 4 per symbol, 8 per strategy), equal weight, half-Kelly cap up to 2x | 0.97 ± 0.30 (0.90) | 16.4% | 17.5% | 0.94 | 3.1 / 2.4 | 0.92 / 0.88 | 0.79 | 0.73 / 19.1% |
| A unlevered | same rows, 1x | 1.05 ± 0.30 (0.92) | 9.5% | 7.5% | 1.27 | 3.1 / 2.4 | 0.93 / 0.89 | 0.81 | 0.75 / 12.0% |
| **B. Return choice (picked by the past-data meta-selector)** | Top 20 stock-only rows by expanding trailing CAGR, family-equal-risk weights (FERC; families from `bm_blend::family`) | 1.18 ± 0.34 (1.09) | 15.2% | 10.3% | 1.47 | 4.8 / 7.2 | 0.96 / 0.94 | 0.89 | 0.85 / 16.9% |
| **C. With put sleeves †** | Top 10 of all rows, puts included, by expanding trailing Sharpe, equal weight, half-Kelly cap up to 2x | 1.19 ± 0.27 (1.07) | 16.8% | 7.0% | 2.38 | 3.6 / 3.5 | 0.99 / 0.98 | 0.95 | 0.86 / 17.4% |
| SPY buy-and-hold | | 0.73 ± 0.37 (0.66) | 11.0% | 32.7% | 0.34 | 1 | PSR > 0: 0.97 (undeflated) | | 0.66 / 13.5% |

How to read the table:
- **DSR** is the deflated Sharpe on excess yearly returns.
  - N = 906 counts every variant scored here (900 grid variants plus 6 meta-selectors).
  - N = 4,530 also counts the 3,600 leave-out reruns.
  - Neither count deflates for the lab's own tuning of each row, or for the survivor universes.
- **P(Sharpe > SPY's)** is the probabilistic Sharpe against SPY's 0.66. It is not deflated.

Put plainly:
- **A** is the honest no-options pick. It has a near-SPY Sharpe advantage that is not statistically significant, and SPY-plus CAGR at about half of SPY's drawdown, bought with 2x leverage. It holds up without the chip stocks (0.89 / 15.3% / 15.6%), but not without today's mega-winners (0.57 / 10.5%).
- **B** is what the meta-selector (below) chose every year from 2011 on, after only three years of evidence. It depends on the chip stocks: without them it falls to 0.80 / 12.1% / 17.8%.
- **C** has the best numbers, and the best DSR (0.99), but 40% of its return comes from model-priced puts (wheel, cash-secured put, VRP put-write). The lab's own notes say these are likely overstated on single names, where the model prices options at 1.1x realised vol.

## Method

- **Data.** Loading uses the rules of `bm-lab fold-blend`: calendar-year folds only, duplicate rows counted once, returns floored at -100%. That gives 481 rows with a complete 2005-2026 panel: 226 stock rows, 84 call rows (†) and 171 put rows (†). Rerunning `fold-blend` and `study` with `--out /tmp/wave2-blend/...` reproduces the repo's numbers. My engine also reproduces them exactly: all-rows equal weight 528.7% total, 10.2% CAGR, Sharpe 0.90; Balanced 392.7%, 8.8%, 1.00.
- **Pools.**
  - `stock`: no options.
  - `nopt`: stock + calls†. This is the repo's blend default.
  - `all`: also puts†.
- **Selection rules** (rows from past folds only):
  - all rows;
  - rows with positive trailing shrunk Sharpe;
  - the best row of each correlation cluster;
  - top-N by trailing Sharpe (N = 5, 10, 20, 40, 80, 160);
  - top-N by trailing CAGR (N = 5, 10, 20, 40);
  - each over a 5-year or an expanding lookback.
  - Concentration caps for N ≤ 40: at most ⌈N/10⌉ rows per symbol and ⌈N/5⌉ per strategy.
- **Allocators:**
  - EW: equal weight.
  - IV: inverse vol.
  - CERC: cluster-equal-risk. Average-linkage clusters at ρ ≥ 0.7 on past yearly returns; equal risk per cluster; inverse vol inside each cluster.
  - FERC: the same, with the strategy families as the clusters.
- **Overlays:**
  - Kelly cap at 1x: the yearly analogue of `Lever.kelly = 0.5`. Each sleeve is held to at most 0.5 × its shrunk Sharpe divided by its volatility, with Sharpe shrunk by n/(n+5) years. The blend is held to the same limit, never above 1x, and the remainder sits in T-bills.
  - Kelly cap at 2x: the same limit, but up to 2x, borrowing at the T-bill rate + 0.5%. In practice the 2x limit always bound, so "Kelly 2x" is 2x leverage on the sleeves with a positive shrunk Sharpe.
  - 10% vol target: at most 2x.
- **Costs.** 10 bps per unit of weight moved, on top of the costs already inside the folds.
- **Grid size.** 300 variants per pool, 900 in total.
- **Statistics.**
  - Sharpe is the mean over the standard deviation of the 18 full years, as in the repo, with the Mertens standard error. "Excess" subtracts approximate yearly T-bill averages, which are hard-coded in `blend_wf.py`; the 2026 value is an estimate.
  - CAGR includes the partial 2026.
  - Drawdowns are year-end only. Drawdowns inside a year, especially at 2x, are deeper and are not measured.
  - ENB is Meucci's (same formula as `bm_blend::cluster::effective_bets`), on a Ledoit-Wolf constant-correlation-shrunk covariance of past yearly returns of the sleeves held. It is averaged over the 19 rebalances, plus the January 2026 value, which has 21 years of history.

## 1. Allocators compared

**On every row of the pool (no ranking), 2008-2026.**

| Pool | Allocator | Sharpe ± SE | Excess Sharpe | CAGR | Max DD | Calmar | ENB avg / 2026 |
|---|---|---|---|---|---|---|---|
| stock (226) | EW | 0.92 ± 0.24 | 0.81 | 11.0% | 8.0% | 1.37 | 2.1 / 3.5 |
| | IV | 1.04 ± 0.30 | 0.85 | 7.9% | 5.9% | 1.36 | 3.6 / 6.3 |
| | CERC | 0.91 ± 0.25 | 0.72 | 7.1% | 6.4% | 1.11 | 5.2 / 7.3 |
| | FERC | 1.02 ± 0.37 | 0.86 | 8.7% | 11.7% | 0.74 | 4.6 / 8.3 |
| | EW + Kelly 1x | 1.05 ± 0.30 | 0.92 | 8.9% | 7.6% | 1.17 | 2.2 / 3.5 |
| | EW + Kelly 2x | 0.90 ± 0.29 | 0.84 | 17.5% | 19.3% | 0.91 | 2.2 / 3.5 |
| | CERC + Kelly 2x | 0.80 ± 0.26 | 0.69 | 11.0% | 15.4% | 0.72 | 5.9 / 7.9 |
| nopt (310) | EW | 0.90 ± 0.26 | 0.78 | 10.2% | 8.9% | 1.15 | 2.6 / 4.9 |
| | IV | 0.93 ± 0.30 | 0.73 | 6.5% | 6.7% | 0.97 | 4.6 / 8.2 |
| | CERC | 0.81 ± 0.27 | 0.59 | 5.3% | 7.3% | 0.72 | 7.7 / 9.9 |
| | FERC | 0.88 ± 0.34 | 0.72 | 6.9% | 11.1% | 0.62 | 5.6 / 10.5 |
| | EW + Kelly 1x | 1.02 ± 0.29 | 0.87 | 8.2% | 7.2% | 1.14 | 2.6 / 4.8 |
| | EW + Kelly 2x | 0.89 ± 0.29 | 0.83 | 18.5% | 21.1% | 0.88 | 2.6 / 4.8 |
| | CERC + Kelly 2x | 0.81 ± 0.29 | 0.70 | 10.8% | 17.4% | 0.62 | 8.8 / 10.7 |
| all (481) | EW | 0.90 ± 0.27 | 0.74 | 7.4% | 7.2% | 1.04 | 3.2 / 5.4 |
| | CERC | 0.77 ± 0.30 | 0.42 | 3.0% | 5.6% | 0.54 | 9.7 / 11.0 |
| | EW + Kelly 2x | 0.94 ± 0.31 | 0.87 | 17.2% | 19.3% | 0.89 | 3.1 / 5.3 |

**Medians across all 25 selection rules, for each allocator.** Each cell gives median excess Sharpe / CAGR / max DD / ENB, then the number of rules out of 25 where that allocator had the best excess Sharpe.

| Allocator | stock | nopt | all |
|---|---|---|---|
| EW | 0.84 / 10.3% / 9.9% / 2.0, best in 5 | 0.81 / 10.2% / 9.7% / 2.2, best in 7 | 0.88 / 9.3% / 8.1% / 2.1, best in 2 |
| EW + Kelly 1x | 0.85 / 9.9% / 9.9% / 2.2, best in 8 | 0.82 / 9.8% / 9.5% / 2.3, best in 8 | 0.88 / 9.2% / 8.1% / 2.5, best in 3 |
| IV | 0.84 / 7.9% / 9.3% / 3.4, best in 1 | 0.79 / 7.4% / 9.7% / 3.6, best in 0 | 0.88 / 7.0% / 6.5% / 4.0, best in 2 |
| CERC | 0.78 / 7.2% / 9.1% / 4.7, best in 0 | 0.75 / 7.2% / 9.5% / 4.6, best in 0 | 0.90 / 6.9% / 5.7% / 5.4, best in 3 |
| FERC | 0.82 / 8.7% / 12.7% / 4.3, best in 8 | 0.80 / 8.0% / 12.0% / 4.5, best in 5 | 0.85 / 7.6% / 9.3% / 4.8, best in 5 |
| EW + Kelly 2x | 0.81 / 17.5% / 21.9% / 2.2 | 0.79 / 16.7% / 21.1% / 2.3 | 0.86 / 16.4% / 18.7% / 2.5 |
| CERC + Kelly 2x | 0.73 / 12.2% / 20.8% / 4.5 | 0.72 / 12.1% / 20.9% / 4.6 | 0.86 / 11.6% / 13.4% / 5.5 |
| any + 10% vol target | 0.67-0.76 | 0.66-0.74 | 0.81-0.86 |

What this shows:
- **More effective bets did not buy more Sharpe here.**
  - The 310 no-put sleeves hold only about 2-5 effective bets, because they are one equity-beta factor wearing many hats.
  - Cluster or family risk budgets spread risk into the low-volatility clusters (cash-like risk-managed rules, call overlays, allocation baskets), which earn less per unit of risk.
  - With puts in the pool, CERC catches up to EW, because the put rows are low-volatility sleeves with good modelled returns.
- **The Kelly cap at 1x works as a filter.** It moves sleeves with a negative shrunk Sharpe to cash. It raised the excess Sharpe slightly in every pool (0.78 → 0.87 on nopt) and gave up 1-2 points of CAGR.
- **At 2x, the cap is simply leverage.** The half-Kelly limit on these low-volatility blends is far above 2x.

## 2. Choosing the variant from past data only (meta-selection)

From 2011 on, each year the meta-selector held whichever of the pool's 300 variants had the best stitched excess Sharpe up to the year before. In 2008-2010 it held the pre-set default, all rows at equal weight.

| Meta-selector | Excess Sharpe | CAGR | Max DD | 2021-26 excess Sharpe / CAGR | What it chose |
|---|---|---|---|---|---|
| stock, any variant | 0.94 | 13.8% | 14.9% | 0.72 / 16.0% | Top-20 by CAGR with FERC (lookback 5, then expanding), every year from 2011 |
| nopt, any variant | 0.61 | 11.9% | 9.7% | 0.51 / 16.8% | Switched among 8 variants |
| all, any variant | 0.94 | 14.4% | 16.9% | 0.77 / 18.6% | Top-40 or top-20 by CAGR with FERC |
| stock, allocator only (all rows) | 0.89 | 9.7% | 7.6% | 0.66 / 10.6% | EW + Kelly 1x from 2014 |
| nopt, allocator only | 0.82 | 8.7% | 8.9% | 0.72 / 11.6% | EW + Kelly 1x from 2013 |
| all, allocator only | 0.72 | 6.8% | 7.2% | 0.43 / 7.2% | EW or CERC + Kelly |

In plain words:
- The honest "choose by the past" result is 0.6 to 0.94 excess Sharpe, against SPY's 0.66.
- Where the selector settled on one rule (stock: top-20 by CAGR with FERC; allocators: EW + Kelly 1x), it did about as well as that rule's own full-period number. Where it hopped between variants (nopt), it lost about a third of the Sharpe.
- PBO (CSCV, 6 blocks of 3 years, 20 splits): stock 0.55, nopt 0.90, all 0.70, every variant 0.50. The in-sample-best variant usually lands at or below the median out of sample. **Do not pick blends by their backtest rank.** Pick a simple rule in advance (equal weight on a broad pool, plus a Kelly or leverage choice) and keep it.

## 3. How many sleeves help

Random-N rows, re-drawn each January, equal weight: 300 draws for N < 150 and 100 draws above that. The table gives the median excess Sharpe [10th-90th percentile].

| N | stock | nopt | all |
|---|---|---|---|
| 1 | 0.32 [0.00-0.58] | 0.24 | 0.19 |
| 5 | 0.53 [0.34-0.75] | 0.41 | 0.32 |
| 10 | 0.61 [0.42-0.85] | 0.51 | 0.42 |
| 20 | 0.70 [0.49-0.89] | 0.59 | 0.50 |
| 30 | 0.71 [0.55-0.90] | 0.62 | 0.54 |
| 50 | 0.76 [0.64-0.90] | 0.66 | 0.60 |
| 100 | 0.79 [0.69-0.90] | 0.71 | 0.64 |
| 200 | 0.80 [0.78-0.85] | 0.76 | 0.69 |
| all | 0.81 (226) | 0.78 (310) | 0.74 (481) |

- Random-N median ENB rises to a peak of about 2.6 (stock, N = 15-30), 3.1 (nopt, N = 50) and 4.0 (all, N = 50), and then falls. Adding more rows of the same equity factor makes the blend less diverse, not more.
- **Without ranking, the gain is about 80% done by 30 sleeves (stock) or 50 (nopt) and flat after about 100.** Year-end drawdown falls from about 35-43% at N = 1 to about 10% at N = 20-30, and to 8-9% for all rows.
- **With ranking** (top-N by trailing Sharpe), the gain is flat from N ≈ 8-10. Raw Sharpe is about 0.95-1.05 for any N from 10 to 200, against about 0.9 for all rows.
- The ranked blends are concentrated: ENB is about 2-3 whatever N is. So for blending hundreds of strategies, the benefit of going past about 50-100 sleeves here is mostly a narrower spread of outcomes, not a higher median.

## 4. Do the option sleeves (†) carry it?

| Pool | Best simple blend | Excess Sharpe | CAGR | Max DD | Share of summed return from † |
|---|---|---|---|---|---|
| stock only | top-40 by expanding Sharpe, EW | 0.92 | 9.5% | 7.5% | 0% |
| stock only, 2x | the same + Kelly 2x | 0.90 | 16.4% | 17.5% | 0% |
| + calls† | top-40 by expanding Sharpe, EW | 0.98 | 9.4% | 7.5% | calls 4% |
| + calls† | all rows, EW | 0.78 | 10.2% | 8.9% | calls 21% |
| + puts† | top-10 by expanding Sharpe, EW | 1.11 | 9.5% | 2.3% | puts 40% |
| + puts† | top-10, Kelly 2x | 1.07 | 16.8% | 7.0% | puts 40% |

- **Calls† do not carry the result.**
  - In a ranked blend, calls† take about 4-7% of the weight and add nothing measurable (0.92 → 0.98).
  - Unranked, they dilute it (stock-only all rows 0.81 → with calls 0.78; ETF-only 0.78 → 0.60).
- **Puts† do carry the best Sharpe and the tiny drawdowns.** wheel, cash-secured put and vrp_put_write supplied 40% of blend C's return.
- Without any options, the best honest blend has an excess Sharpe of about 0.9, against SPY's 0.66 (±0.3). That is about 1 SE better. With puts it is about 1.1 (about 1.4 SE better).
- Until the put rows are checked against real option chains, use the stock-only number.

## 5. Survivor and winner dependence (leave-out reruns, pools rebuilt and every choice remade)

Each cell gives excess Sharpe / CAGR / max DD, and in brackets the 2021-26 excess Sharpe and CAGR. SPY: 0.66 / 11.0% / 32.7% (2021-26: 0.66, 13.5%).

The cuts:
- **No MU or NVDA:** remove rows that hold MU or NVDA.
- **No semis:** remove NVDA, AMD, MU, INTC, AVGO, QCOM, TXN and SMCI.
- **No winners:** the semis plus MSTR, AAPL, MSFT, AMZN, META, TSLA, GOOGL, NFLX, VRTX, REGN, LLY, COIN and PLTR.
- **ETF rows only.**

| Blend | As run | No MU or NVDA | No semis | No winners | ETF rows only |
|---|---|---|---|---|---|
| A: stock top-40 Sharpe, EW, Kelly 2x | 0.90 / 16.4% / 17.5% (0.73, 19.1%) | 0.83 / 13.3% / 15.2% (0.55, 12.8%) | 0.89 / 15.3% / 15.6% (0.71, 18.0%) | 0.57 / 10.5% / 15.7% (-0.16, 2.9%) | 0.76 / 11.0% / 18.3% (0.56, 12.9%) |
| A unlevered | 0.92 / 9.5% / 7.5% (0.75, 12.0%) | 0.87 / 7.9% / 6.4% | 0.92 / 8.9% / 6.9% | 0.58 / 6.6% / 6.9% | 0.80 / 6.7% / 7.9% |
| B: stock top-20 CAGR, FERC | 1.09 / 15.2% / 10.3% (0.85, 16.9%) | 0.79 / 11.9% / 16.8% | 0.80 / 12.1% / 17.8% (0.74, 15.9%) | 0.90 / 8.7% / 7.0% (0.61, 9.7%) | 0.74 / 7.7% / 9.5% |
| C: all top-10 Sharpe, EW, Kelly 2x | 1.07 / 16.8% / 7.1% (0.86, 17.4%) | 1.04 / 15.2% / 7.1% | 1.18 / 16.0% / 3.3% (1.37, 19.7%) | 0.46 / 7.3% / 18.0% (0.48, 9.1%) | 0.81 / 10.5% / 19.1% (0.71, 11.9%) |
| nopt all rows, EW | 0.78 / 10.2% / 8.9% (0.71, 12.1%) | 0.74 / 9.5% / 9.2% | 0.70 / 9.4% / 9.4% | 0.53 / 8.4% / 10.4% | 0.60 / 6.3% / 8.5% |
| Meta-selector, stock | 0.94 / 13.8% / 14.9% (0.72, 16.0%) | 0.55 / 10.7% / 27.4% | 0.79 / 17.0% / 25.3% | 0.56 / 6.3% / 9.1% | 0.78 / 8.0% / 12.5% |

What the cuts show:
- The no-winners cut uses hindsight on purpose, so it is harsher than anything a 2008 investor faced. Still, it shows that most of the edge over SPY's Sharpe comes from rows on names that are in the universe because they won.
- The ETF-only pool is the closest to survivor-free. There, the blends reach an excess Sharpe of 0.76-0.85 against SPY's 0.66, and with 2x leverage roughly SPY's CAGR at about 55-60% of SPY's year-end drawdown.

## Year by year (real-price folds)

| Year | SPY | A (stock, 2x) | B (stock, top-20 CAGR, FERC) | C (with puts, 2x) | nopt all rows, EW |
|---|---|---|---|---|---|
| 2008 | -32.7% | -12.3% | -6.1% | -3.8% | -8.9% |
| 2009 | 24.9% | 37.2% | 27.9% | 53.6% | 18.9% |
| 2010 | 14.2% | 2.5% | 12.6% | 12.4% | -1.5% |
| 2011 | 2.7% | 6.0% | 3.7% | 2.8% | 0.4% |
| 2012 | 16.7% | 22.9% | 29.7% | 14.0% | 9.4% |
| 2013 | 28.0% | 25.5% | 24.0% | 11.2% | 18.6% |
| 2014 | 12.4% | 13.6% | 8.2% | 19.8% | 3.4% |
| 2015 | 1.7% | 4.2% | 11.3% | 14.3% | 5.3% |
| 2016 | 14.4% | 24.2% | 15.9% | 11.2% | 10.9% |
| 2017 | 22.4% | 28.0% | 24.3% | 28.8% | 18.1% |
| 2018 | -4.9% | -3.3% | -2.8% | 6.0% | 4.8% |
| 2019 | 30.7% | 28.3% | 15.8% | 22.6% | 11.4% |
| 2020 | 16.1% | 33.9% | 31.7% | 31.5% | 37.7% |
| 2021 | 31.3% | 50.6% | 19.1% | 30.5% | 26.4% |
| 2022 | -18.4% | -17.5% | -10.3% | -7.0% | -7.8% |
| 2023 | 23.6% | 38.4% | 26.6% | 26.7% | 17.7% |
| 2024 | 28.3% | 34.3% | 34.6% | 10.7% | 16.2% |
| 2025 | 17.5% | 10.0% | 14.8% | 20.9% | 10.1% |
| 2026 (to Dec 8) | 6.2% | 10.8% | 20.7% | 25.9% | 12.3% |

Main contributors over 2008-2026 (sum of weight × return, split across a row's names):
- **A:** by name, NVDA, AAPL, REGN and QQQ; by strategy, vol_target, ibs_reversion, trend_ensemble and macd.
- **B:** by name, QQQ, MU, REGN and MSFT; by strategy, sector_rotation, vrp_timing and vol_target.
- **C:** by strategy, wheel, cash_secured_put, vrp_timing and macd.
- **What A held in January 2026:** 40 rows at 5% each, 2x gross. They include donchian and golden_cross on AAPL, MSFT and NVDA; ibs_reversion on DIA, MSFT and NVDA; double_sevens on SPY; and high52_momentum on the 50-name large-cap basket.

## Recommendations for blending hundreds of strategies

1. **Use equal weight with a 1x half-Kelly cap as the default allocator.** The cap's job is to send sleeves with a negative shrunk Sharpe to cash.
2. **Do not use CERC or IV for return.** Keep ENB as a diagnostic: below about 3 means "this is one equity bet". Cluster-equal-risk is worth it only for drawdown control on a pool with low-volatility diversifiers that earn their keep.
3. **Rank by expanding-window trailing Sharpe, not by a 5-year window.** The expanding window beat the 5-year one in 316 of 432 paired variants, with a median gain of +0.06 excess Sharpe. Don't rank by trailing CAGR either: it is the highest-CAGR rule, but it leans on the chip stocks.
4. **Past about 50-100 sleeves, more sleeves only narrow the spread of outcomes.** Ranked blends gain nothing past about 10.
5. **Get CAGR from explicit leverage on a diversified, Kelly-capped blend, never from concentration.** At yearly granularity, 2x with T-bill + 0.5% financing gave SPY-plus CAGR with about half of SPY's year-end drawdown. Intra-year drawdowns and margin risk are not measured here. Check them on daily bars (`bm-lab blend`/`zoo --daily`) before trusting this.
6. **Report DSR and PBO next to every blend.** On this grid, PBO of 0.5 to 0.9 means a variant's rank is mostly noise. DSR of 0.92-0.96 for the no-put candidates is below the 0.95 pass mark or just above it, even before deflating for the lab's own row tuning.

## Caveats

- These are survivor universes. A row is only eligible while its symbol trades, so delisted names never appear.
- Year-end drawdowns understate drawdowns inside a year, which matters most for the 2x variants.
- † option rows use Black-Scholes model prices, with no historical chains.
- T-bill yields are approximate yearly averages; 2026 is an estimate.
- Only 18 full years: every Sharpe has an SE of about 0.25-0.37.
- The Kelly cap is the yearly analogue of bm-blend's daily one, not the same code.
- The DSR counts my variants, not the thousands of lab configurations behind each row.

## Files

- Scripts (`/mnt/project-files/beefmaster-research/wave2/scripts/`):
  - `folds.py`: loader.
  - `blend_wf.py`: the walk-forward engine, allocators, CERC port, Ledoit-Wolf covariance, ENB and leave-out filters.
  - `analyze.py`: stats, DSR, PBO, meta-selection.
  - `sleeve_curve.py` and `curve_summary.py`: the sleeve-count study.
  - `robust_summary.py`: the leave-out tables.
  - `candidates.py`: the candidate details.
- Outputs (`/tmp/wave2-blend/`):
  - `out/variants.csv`: all 906 variants, with dev/holdout splits.
  - `out/analysis.json`, `out/candidates.json`, `out/robust_all.txt`, `out/curve.txt`.
  - `grid*/`: raw variant returns for each leave-out.
  - `fold-blend/` and `study/`: repo command reruns.
