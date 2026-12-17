# Research report: round 27, the best strategies after honest checks

> Wave 2 research from 17 December 2026: eight parallel studies, run after pull requests 16 to 22 added Sharpe error ranges, a luck test for sweep winners, point-in-time S&P 500 lists and realistic option costs. Each study's full report is filed beside this one as `round-27-*`. "Real" means real daily prices (Yahoo, via the lab's earlier walk-forward folds or an offline cache built from GitHub-hosted copies). "Synthetic" means the lab's generated markets. "Model-priced" (†) means real stock prices with option prices from the app's Black-Scholes model, not real option quotes.

## Summary

Nothing beats buy-and-hold by enough to rule out luck once every trial is counted. Over 916 real-price strategy and symbol pairs, built from 91,103 tried settings, none passes a false-discovery test or a deflated Sharpe test against buy-and-hold. The lab's 40 "robust gate" pairs don't survive either. What does hold up on real prices is smaller drawdowns at about the market's Sharpe, and one family, volatility targeting, that also beats buy-and-hold at the same risk, most clearly on index funds.

## What worked

The shortlist, best evidence first. All numbers are out of sample.

| # | Strategy | Evidence | Out-of-sample result | Against | Luck check |
|---|---|---|---|---|---|
| 1 | **Volatility targeting** (`vol_target`), clearest on index funds | Real, yearly folds 2005-2026 | Pooled across its 27 symbols, equal weight: Sharpe 0.86 ± 0.27, an edge of +0.35 ± 0.11. On index funds sized to SPY's risk, about +1.6 points a year | Same-weight buy-and-hold 0.51 | Edge holds without 2008 and 2022. Deflated Sharpe vs buy-and-hold 0.81 under the gentler null, 0.02 under the strict one |
| 2 | **Stock-only blend: top 40 sleeves by trailing Sharpe, equal weight, 1x** | Real folds 2008-2026, every pick from earlier folds | Sharpe 1.05 ± 0.30, CAGR 9.5%, worst year-end drawdown 7.5% | SPY 0.73, 11.0%, 32.7% | Deflated Sharpe 0.93 over 906 blend variants. Falls to about SPY's Sharpe without today's mega-cap winners |
| 3 | **Adaptive Asset Allocation** (momentum picks from SPY, EFA, TLT and GLD, minimum-variance weights; not in the app yet) | Real, 2007-2026 | Sharpe 0.75 ± 0.23; drawdown 21% | SPY 0.56, drawdown 53% | Deflated Sharpe 0.98 against zero. Synthetic: 0.25, level with 60/40 |
| 4 | **Trend on QQQ** (`trend_ensemble`; the generated Parabolic SAR, KAMA and SuperTrend rules are near-copies) | Real, 2020-2026 only, one path | `trend_ensemble` 0.92; generated rules about 0.70 with drawdowns near 9% | QQQ 0.76, drawdown 35% | Standard error about 0.39. Synthetic: best deflated Sharpe 0.27 over 7,228 rules, so not proven |
| 5 | **Index put-writing on SPY** (`cash_secured_put`, `vrp_put_write`) | Model-priced † | Realistic costs lift Sharpe about 0.05 on synthetic and real-price runs | Cboe's real PUT index: Sharpe 0.50 since 2007, against 0.59 for the S&P 500 | The model likely flatters it. Treat it as about market Sharpe with different crash risk |

How each was picked:

- **Blending.** Equal weight was best or tied in every pool. Cluster-equal-risk doubled the effective number of bets but lowered Sharpe and CAGR, because it funds low-return clusters. Gains flatten after about 10 ranked sleeves, or 30 to 50 random ones. At 2x the Kelly cap always binds, so it is plain leverage.
- **Volatile names.** No family earns more per unit of risk on volatile stocks once survivor lists are corrected and positions are sized to SPY's risk. Trend scored +0.16 Sharpe higher on mega-caps before the survivor correction and below the index version after it. Capped Kelly sizes for volatile names are small: NVDA 0.59, MSTR 0.19, MARA 0.08, and 0 for RIOT, UPST and RIVN.
- **Published evidence.** Expect about half of any published edge: returns are 26% lower out of sample and 58% lower after publication. The five families with the strongest evidence after costs are slow multi-asset trend, cross-sectional momentum, low volatility, quality and the index variance premium. The app has all of them but quality, which needs fundamentals.

## What didn't

- **Single-name option selling (†).** The edge comes from the model pricing single-name options at 1.1x realised vol. At 1.0x, the median cash-secured put falls to Sharpe 0.44 and the wheel to 0.39, against buy-and-hold's 0.42. The published evidence agrees: 0 of 24 option anomalies survive real spreads.
- **Option buying and multi-leg spreads.** These lose everywhere. Condors and verticals collapse at full-spread fills, and leveraged-ETF option rules lose 23% to 32% a year (synthetic).
- **The ~7,200 generated rules.** None reaches a deflated Sharpe of 0.95. Luck alone produces a best-of Sharpe near 0.78, and the synthetic ranking barely predicts real results (Spearman 0.11).
- **New candidates.** Bold and Flexible Asset Allocation, a downside-vol target and trend-filtered risk parity did not beat SPY or 60/40 by more than one standard error.
- **Dead after costs, per the literature.** Turn-of-month, pre-FOMC drift, overnight returns, earnings drift outside microcaps, simple pairs trading and raw short-term reversal in large caps.
- **Survivor lists inflate everything.** Of the 495 S&P 500 members on 3 January 2005, 272 have since left. Today's list adds about 11.7 points a year to mega-tech buy-and-hold and 4.7 to the 50-name large-cap basket.

## Evidence

- **Real, walk-forward.** These use the existing fold files in `docs/lab/*_folds.csv`: Yahoo daily prices, yearly out-of-sample folds, settings picked in-sample, and today's survivor universes.
- **Real, offline.** These use an offline cache of 115 US ETFs and large caps for 2019 to 2026 (Yahoo numbers via a public GitHub cache), ^VIX from Cboe's file, and FRED rates. A second public copy covers SPY back to 1999 and SPY, EFA, TLT and GLD back to 2007. None of this data is committed.
- **Synthetic.** These use the bm-lab stress scenarios and generated markets, with fresh seeds, holdouts, fat tails and overnight gaps.
- **Model-priced options.** These use the engine's option model, with and without the new realistic costs.
- **Statistics.** Sharpe standard error, the probabilistic and deflated Sharpe ratios, the chance a backtest is overfit, and Benjamini-Hochberg control across pairs.

## Code

- Pull request 23 fixes a bug the option re-check found. With realistic option costs on, sweeps and walk-forward measured cash at the raw `^IRX` discount rate while the engine paid the higher bond-equivalent yield. That made all-cash runs read Sharpe 39.
- Still open from the same check:
  - There is no wide-spread liquidity class for names like MSTR.
  - bm-lab has no flag to turn realistic costs on.
  - The four-leg fill share is generous.

## Next

1. Add Adaptive Asset Allocation, residual momentum and a Treasury carry rotation to the catalog.
2. Validate the option model against Cboe's PUT and BXM index history before any † result is blended.
3. Re-run the walk-forward folds on point-in-time S&P 500 universes, with daily series stored so blends can measure drawdowns inside each year.
4. Add the wide liquidity class and a bm-lab flag for realistic option costs.

Backtests, synthetic tests and paper results don't guarantee live returns. Paper money only.
