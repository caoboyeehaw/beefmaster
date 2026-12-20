# Research report: round 28, the most aggressive strategies that keep a high Sharpe

> Wave 3 research from 17 December 2026: seven parallel studies plus a data scout, each looking for the highest-return strategies that still keep a high Sharpe ratio (leverage, concentrated or volatile names, options and futures-style trend). Each study's full report is filed beside this one as `round-28-*`. Labels: **REAL** means real daily prices. **REAL-DERIVED** means a fund rebuilt from real index prices (a leveraged fund from its index with daily reset, fees and borrowing cost, or a VIX fund from real VIX futures settlements). **SYNTHETIC** means the lab's generated markets. **MODEL-PRICED** (†) means real underlying prices with option prices from the app's model and realistic costs. All results are out of sample (walk-forward, settings picked in-sample) unless marked.

## Summary

Leverage raises returns, but it never raises the Sharpe ratio, and nothing beats buy-and-hold by enough to rule out luck once every trial is counted. The seven studies ran 7,945 counted trials. The best risk-adjusted results come from rules that sidestep crashes (2008, 2022) and then lever up: a vol-targeted multi-asset book, a vol-targeted levered stock and bond mix, and model-priced put-writing. This round adds 24 strategies to the catalog, which now holds 124.

## What worked

The shortlist, best evidence first. All numbers are out of sample.

| # | Strategy | Evidence | Out-of-sample result | Against | Luck check |
|---|---|---|---|---|---|
| 1 | **Turbo ensemble** (`turbo_ensemble`): vol targeting on SPY, trend on QQQ, TLT and GLD, levered to 25% vol through UPRO, TQQQ, TMF and UGL only while SPY is calm | Real underlyings, REAL-DERIVED levered funds, Dec 2007 to Sep 2026 | Sharpe 0.84 ± 0.24, CAGR 14.5%, max drawdown 23.6%. At SPY's vol about 17.5% a year; at 2x SPY's vol about 30.8% | SPY 0.56, 11.0%, 53.9%; QQQ 0.71, 15.9%, 51.2% | Deflated Sharpe 0.92 over 355 trials. Edge over SPY +0.29 ± 0.19. Comes from 2008 and 2022: without them QQQ's raw Sharpe is higher |
| 2 | **Levered balanced vol target** (`lev_balanced_vol_target`): a 55/45 stock and bond mix levered to 20% vol, bonds to cash below their 200-day average | REAL-DERIVED, 2006 to 2026 | Sharpe 0.67 ± 0.23, CAGR 14.5%, max drawdown 37.5% | The classic 55/45 UPRO/TMF mix 0.57, 15.3%, 70.5%; SPY 0.56, 11.2%, 55.2% | Deflated Sharpe 0.81 over 661 trials. Same return as the classic mix with about half the drawdown |
| 3 | **Levered put-writing on SPY** (`levered_put_write`) † | Model-priced, 2000 to 2026 | Best fold picks: Sharpe 1.11 ± 0.26, CAGR 10.6%, max drawdown 35.4%. Fixed 3x: 1.02 ± 0.23, CAGR 16.5%, max drawdown 35.4% | SPY 0.40, 8.3%, 55.2% | Deflated Sharpe 0.97 to 0.98 over 460 trials, but the model beats Cboe's real PUT index by 1.4 points a year at 1x and 4.5 at 2x. Real 3x PUT lost 82% at worst. Don't trust it above 2x |
| 4 | **Adaptive Asset Allocation** (`adaptive_asset_allocation`), now in the app | Real, 2007 to 2026 | Sharpe 0.75 ± 0.23, CAGR 9.9%, max drawdown 20.9% | SPY 0.56, drawdown 53% | Deflated Sharpe 0.83 over 542 trials |
| 5 | **Residual momentum on tech stocks** (`residual_momentum`) | Real, 2022 to 2026 only | Sharpe 1.02 ± 0.46, CAGR 32.5%, max drawdown 30.0% | Equal-weight tech 0.90, 31.0%, 39.8% | Deflated Sharpe at most 0.34 over 1,556 trials. Today's survivor list inflates it: without NVDA and AVGO it is 0.82 and 23.2% |

Also worth knowing:

- **The 200-day leverage rotation** (`lrr_sma_leverage`, QQQ and TQQQ, REAL-DERIVED 2003 to 2026): Sharpe 0.66 ± 0.21 and CAGR 19.8%, the highest long-run return here, but its worst drawdown was 62.9%.
- **Century-of-trend on levered funds** (`lev_century_trend`): 0.61 ± 0.23, CAGR 12.6%, max drawdown 36.3%.
- **The levered dip buyer** (`lev_dip_buyer`, SPY into UPRO, REAL-DERIVED 2022 to 2026): 0.99, 0.74 and 0.69 at 0, 5 and 10 basis points of slippage, 15.5% CAGR at 10 bp.
- **VIX fund rules.** The best new one is `vrp_etp_switch` on SVXY as it really traded (REAL-DERIVED 2009 to 2026): 0.56 ± 0.27, CAGR 11.1%, max drawdown 41%. The existing `vrp_timing` on SPY does better: 0.84 ± 0.25 against SPY's 0.78.
- **Frog-in-the-pan momentum** (`frog_momentum`, real large caps 2022 to 2026): 0.89 ± 0.47, CAGR 20.7%, max drawdown 17.9%. It held up best when the biggest winners were removed.

## What didn't

- **More leverage.** Each step up scales CAGR and drawdown together. Kelly sizing (`kelly_vol_leverage`, `kelly_ensemble`) was worse than equal risk everywhere, as in round 27.
- **Short volatility timing.** No end-of-day rule avoided 5 February 2018, when the short-term VIX futures index rose 96% in one session. Every capped rule lost about its cap that day. The published VIX-fund rules, as published, had drawdowns of 89% to 97%. The term-structure gate cut slow blow-ups but did not add Sharpe.
- **Daily index reversion with next-open fills.** On SPY, QQQ, IWM and DIA, 84% of the edge after a weak close comes in the overnight gap, which a next-open fill gives up. `connors_rsi` on TQQQ scores 0.77 (deflated 0.95) only if orders fill at the signal close, which the engine cannot do yet. With next-close fills it scores 0.22.
- **Treasury carry** (`treasury_carry`): 0.34 ± 0.15.
- **Weekly put-writing †.** The model overstates it by about 5.4 points a year against Cboe's WPUT index.

## Evidence

- **Real.** A new offline cache built from GitHub-hosted copies of Yahoo, Cboe and FRED data: SPY from 1993, 25 ETFs and 64 stocks from their first bar, real TQQQ, UPRO, SSO and QLD, Cboe's VIX indexes, PUT and BXM, and the real 13-week bill rate. None of it is committed.
- **Real-derived.** Leveraged funds rebuilt from their index back to 1993 to 2002, and VIX funds rebuilt from real front and second-month VIX futures settlements from 2005. The rebuild matches the published 5 February 2018 move to the tenth of a point.
- **Synthetic.** bm-lab's generated markets, several seeds per study.
- **Model-priced.** The engine's option model with realistic costs, checked against Cboe's PUT, WPUT and BXM histories.
- **Statistics.** Sharpe standard errors, the deflated Sharpe counting every trial in each study's run, and the CAGR each rule would earn scaled to SPY's vol and to twice SPY's vol.

## Code

One pull request adds the 24 new strategies, each with citations, parameter bounds, sweep grids and tests:

- **Leverage:** `lrr_sma_leverage`, `kelly_vol_leverage`, `lev_balanced_vol_target`.
- **Allocation:** `adaptive_asset_allocation`, `treasury_carry`, `lev_century_trend`. The engine now also reads the 5-year and 30-year Treasury yields (`^FVX`, `^TYX`).
- **Volatility carry:** `short_vol_carry`, `vol_curve_switch`, `vrp_etp_switch`, each with a hard size cap.
- **Momentum:** `residual_momentum`, `risk_managed_momentum`, `dynamic_momentum`, `frog_momentum`.
- **Ensembles:** `turbo_ensemble`, `kelly_ensemble`, `turbo_dip_ensemble`.
- **Reversion:** `residual_reversal`, `lev_ibs_dip`, `three_day_hl`, `connors_rsi`, `ibs_rotation`.
- **Options:** `levered_put_write`, `vix_risk_reversal`, `vix_collar`.

## Next

1. Add a fill-at-close order type, so `connors_rsi` and the dip rules can be tested as they are meant to trade.
2. Calibrate the option model to Cboe's PUT and WPUT history, so put-writing above 1x stops looking better than it was.
3. Re-run the momentum rules on point-in-time stock lists, so today's winners don't inflate them.
4. Let the app's data layer fetch `^FVX`, `^TYX` and the longer leveraged-fund histories.

Backtests, synthetic tests and paper results don't guarantee live returns. Paper money only.
