# Research agent rounds, 2026-12-09

Four rounds of the in-app research crew (Lab tab): Atlas (Opus, medium) planned and reviewed,
Quill and Sage (Sonnet, high) ran the backtests. About 192K tokens in total, 16 performance
sheets; the sheets (with PDFs) live in the app's Library, not in this repo.

Window: 2020-12-10 to 2026-12-08, daily bars, costs on, options priced by the synthetic model.
Each sheet splits in-sample / out-of-sample at 2025-02-19 with the same parameters on both
halves (not a refit walk-forward; see [STRATEGY-LAB.md](../STRATEGY-LAB.md) for that).

| Strategy | Symbols | CAGR | Buy & hold | Sharpe | Max DD | Trades |
|---|---|---|---|---|---|---|
| wheel (put 0.15Δ, call 0.30Δ, 30 DTE) | IWM | 11.9% | 7.3% | 1.25 (B&H 0.28; IS 1.32 / OOS 1.19) | 13.0% | 66 |
| cash_secured_put (0.15Δ) | SPY | 7.1-7.8% | 10.5% | 0.51-0.70 | 6.2-9.2% | 38-53 |
| jade_lizard | SPY | 6.9% | 10.5% | 0.54 | 7.4% | 70 |
| jade_lizard | QQQ | 5.7% | 11.0% | 0.40 | 6.3% | 69 |
| levered_trend (TQQQ above QQQ 200d SMA) | QQQ, TQQQ | 17.3% | 11.0% | 0.51 | 37.7% | 44 |
| levered_trend | SMH, SOXL | 9.4% | 23.1% | 0.41 | 74.2% | 53 |
| wheel | QQQ | 8.2% | 14.4% | 0.51 | 17.9% | 67 |
| vol_target | SOXL | 13.9% | -13.1% | 0.45 | 41.5% | 1 |
| vol_target | UPRO | 8.3% | 11.1% | 0.29 | 38.8% | 1 |
| dual_momentum | SPY, EFA, AGG | 7.3% | 10.5% | 0.28 | 21.5% | 14 |
| risk_parity | SPY, IEF, GLD | 6.0% | 10.5% | 0.28 | 17.1% | 3 |
| risk_parity | SPY, TLT, GLD | 6.3% | 10.5% | 0.26 | 22.4% | 3 |
| sector_rotation | 9 SPDR sectors | 2.5% | 5.1% | -0.02 | 20.6% | 62 |
| filtered_iron_condor (lab's SPY pick) | SPY | 3.3% | 10.5% | -0.36 | 2.0% | 73 |
| filtered_iron_condor (same params) | QQQ | -0.7% | 11.0% | -1.61 | 9.0% | 91 |

Takeaways:
- The IWM wheel is the strongest and most stable result (Sharpe 1.32 in-sample, 1.19 out of
  sample). Atlas's review: trust with caution. IWM went mostly sideways, which flatters premium
  selling, modelled IV may overstate premiums, and it is one ticker with 66 trades.
- The lab's lone surviving iron condor did not replicate as a fixed config (-0.36 on SPY,
  -1.61 on QQQ). Condors stay a loser after costs.
- Trend-gating TQQQ kept a 17% CAGR with a 38% drawdown; the same gate on SOXL still fell 74%.
- Allocation strategies (dual momentum, risk parity, rotation) cut drawdown but trailed SPY.

## Rounds with Strike and Zefa (2026-12-09)

Six rounds, five researchers (Quill, Sage, Strike, Zefa and the lead's review), 801K tokens,
33 sheets; the Library now holds 53. Windows are the crew's default, 2021-12 to 2026-12, which
held no crash: put-selling Sharpes of 1.5 to 2.1 here are about 0.5 to 0.8 over 2006-2026
(see [wheel-etfs.md](wheel-etfs.md)). Ratings are relative to the best sheet (100).

| Goal | What the crew found |
|---|---|
| Puts on sector and country ETFs | Cash-secured puts beat holding on Sharpe on XLI (2.12), XRT (1.83), EEM (1.46), FXI (0.92); return trails holding where the ETF rose. |
| Put spreads vs naked puts | Every spread trailed the naked put; QQQ's best full-window spread fell to -0.39 out of sample. Wider spreads (width 40) behave like the naked put. |
| Timing premium selling | The VRP gate lost to always-on puts on SPY, on Sharpe and drawdown, at both thresholds tested. |
| Portfolio of survivors | Time-series momentum matched holding's Sharpe with about 70% less drawdown, and lower CAGR. Vol targeting and risk parity cut drawdown at a heavy return cost. |
| Mean reversion on SPY/QQQ/IWM/DIA | RSI(2) improved Sharpe on QQQ, IWM and DIA but decayed out of sample; IBS lost on QQQ and IWM. |
| Trend across asset classes | Donchian and TSMOM cut drawdown on SPY and GLD and gave up 30-50% of CAGR. |

Conclusion: nothing new beats the 15-delta cash-secured put. Spreads, VRP gating and short-term
mean reversion all fail the out-of-sample check; trend rules buy drawdown protection with return.
