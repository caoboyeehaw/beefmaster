### highvol

Symbols: SPY, NVDA, QQQ, MU, AMD, AAPL, TSLA, META, MSFT, AMZN, GOOGL, INTC, AVGO, IWM, VOO

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vix_term_structure | 3 | 0.68 | 0.80 | 0.68 | 9.6% | 14.5% | 36.8% | 35.1% | 0/3 | 0/3 | 2/3 |
| 2 | ibs_reversion | 15 | 0.65 | 0.65 | 0.52 | 9.6% | 17.1% | 37.7% | 60.9% | 5/15 | 8/15 | 9/15 |
| 3 | vrp_timing | 3 | 0.61 | 0.53 | 0.61 | 10.4% | 10.5% | 37.7% | 55.2% | 2/3 | 2/3 | 3/3 |
| 4 | golden_cross | 15 | 0.61 | 0.65 | 0.55 | 13.3% | 17.1% | 45.4% | 60.9% | 5/15 | 9/15 | 8/15 |
| 5 | wheel † | 15 | 0.60 | 0.62 | 0.59 | 9.1% | 17.1% | 38.8% | 56.1% | 5/15 | 8/15 | 9/15 |
| 6 | vol_target | 15 | 0.59 | 0.65 | 0.68 | 10.8% | 17.1% | 30.4% | 60.9% | 7/15 | 10/15 | 6/15 |
| 7 | trend_ensemble | 15 | 0.56 | 0.65 | 0.65 | 11.2% | 17.1% | 32.9% | 60.9% | 3/15 | 10/15 | 4/15 |
| 8 | cash_secured_put † | 15 | 0.55 | 0.62 | 0.72 | 9.2% | 17.1% | 29.3% | 56.1% | 6/15 | 7/15 | 5/15 |
| 9 | vrp_put_write † | 3 | 0.53 | 0.53 | 0.45 | 4.7% | 10.5% | 22.3% | 55.2% | 1/3 | 1/3 | 2/3 |
| 10 | covered_call † | 15 | 0.49 | 0.62 | 0.48 | 8.5% | 17.1% | 35.9% | 56.1% | 1/15 | 5/15 | 8/15 |
| 11 | kama_trend | 15 | 0.49 | 0.65 | 0.39 | 10.6% | 17.1% | 44.8% | 60.9% | 1/15 | 5/15 | 11/15 |
| 12 | double_sevens | 15 | 0.46 | 0.65 | 0.51 | 7.7% | 17.1% | 43.2% | 60.9% | 2/15 | 3/15 | 6/15 |
| 13 | rsi2 | 15 | 0.45 | 0.65 | 0.40 | 5.3% | 17.1% | 27.3% | 60.9% | 3/15 | 6/15 | 8/15 |
| 14 | donchian | 15 | 0.42 | 0.65 | 0.49 | 5.1% | 17.1% | 15.0% | 60.9% | 1/15 | 7/15 | 6/15 |
| 15 | turn_of_month | 15 | 0.42 | 0.65 | 0.43 | 8.2% | 17.1% | 48.9% | 60.9% | 2/15 | 5/15 | 9/15 |
| 16 | protective_put † | 15 | 0.41 | 0.62 | 0.37 | 9.0% | 17.1% | 42.5% | 56.1% | 0/15 | 1/15 | 8/15 |
| 17 | sell_in_may | 15 | 0.39 | 0.65 | 0.42 | 8.9% | 17.1% | 61.2% | 60.9% | 1/15 | 2/15 | 8/15 |
| 18 | vix_spike_reversion | 3 | 0.36 | 0.53 | 0.18 | 4.5% | 10.5% | 17.7% | 55.2% | 0/3 | 1/3 | 2/3 |
| 19 | keltner_breakout | 15 | 0.35 | 0.65 | 0.39 | 6.4% | 17.1% | 34.5% | 60.9% | 1/15 | 1/15 | 4/15 |
| 20 | macd | 15 | 0.31 | 0.65 | 0.43 | 5.5% | 17.1% | 48.1% | 60.9% | 2/15 | 3/15 | 2/15 |
| 21 | leaps_trend_call † | 15 | 0.30 | 0.62 | 0.38 | 4.7% | 17.1% | 72.7% | 56.1% | 1/15 | 1/15 | 9/15 |
| 22 | collar † | 15 | 0.29 | 0.62 | 0.29 | 6.1% | 17.1% | 33.2% | 56.1% | 0/15 | 1/15 | 6/15 |
| 23 | long_straddle † | 15 | 0.26 | 0.62 | 0.17 | 2.7% | 17.1% | 7.4% | 56.1% | 0/15 | 7/15 | 9/15 |
| 24 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 4.4% | 17.1% | 26.9% | 60.9% | 1/15 | 4/15 | 8/15 |
| 25 | jade_lizard † | 15 | 0.19 | 0.62 | 0.04 | 3.1% | 17.1% | 38.9% | 56.1% | 2/15 | 3/15 | 12/15 |
| 26 | momentum_calls † | 15 | 0.10 | 0.62 | 0.10 | -6.0% | 17.1% | 91.8% | 56.1% | 0/15 | 0/15 | 0/15 |
| 27 | call_debit_spread † | 15 | -0.10 | 0.62 | -0.63 | 0.8% | 17.1% | 28.0% | 56.1% | 0/15 | 0/15 | 15/15 |
| 28 | vol_regime_spreads † | 15 | -0.12 | 0.62 | -0.83 | 0.9% | 17.1% | 32.3% | 56.1% | 0/15 | 1/15 | 14/15 |
| 29 | pmcc † | 15 | -0.14 | 0.62 | -0.33 | 1.1% | 17.1% | 28.0% | 56.1% | 0/15 | 2/15 | 12/15 |
| 30 | calendar_spread † | 15 | -0.28 | 0.62 | -1.63 | 0.3% | 17.1% | 28.3% | 56.1% | 0/15 | 1/15 | 15/15 |
| 31 | breakdown_puts † | 15 | -0.48 | 0.62 | -0.48 | -13.5% | 17.1% | 95.6% | 56.1% | 0/15 | 0/15 | 0/15 |
| 32 | trend_put_spread † | 15 | -0.55 | 0.62 | -2.30 | 0.5% | 17.1% | 17.9% | 56.1% | 0/15 | 1/15 | 15/15 |
| 33 | bull_put_spread † | 15 | -0.87 | 0.62 | -1.95 | 0.4% | 17.1% | 7.9% | 56.1% | 0/15 | 3/15 | 13/15 |
| 34 | filtered_iron_condor † | 15 | -0.96 | 0.62 | -1.42 | 0.0% | 17.1% | 18.0% | 56.1% | 1/15 | 2/15 | 11/15 |
| 35 | iron_fly † | 15 | -1.07 | 0.62 | -2.04 | -4.8% | 17.1% | 61.1% | 56.1% | 0/15 | 0/15 | 15/15 |
| 36 | call_butterfly † | 15 | -1.18 | 0.62 | -1.99 | -7.0% | 17.1% | 63.7% | 56.1% | 0/15 | 0/15 | 15/15 |
| 37 | iron_condor † | 15 | -1.27 | 0.62 | -2.39 | -1.5% | 17.1% | 22.1% | 56.1% | 0/15 | 1/15 | 14/15 |
| 38 | broken_wing_butterfly † | 15 | -1.30 | 0.62 | -3.00 | -4.6% | 17.1% | 50.9% | 56.1% | 0/15 | 0/15 | 14/15 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.00 | 0.96 | 21.9% | 43.3% | 44.0% | 48.3% | 0.50 | 0.90 | 28.6% | `default` (28.6%) |
| trend_ensemble | AAPL | 22 | 19 | 0.99 | 0.95 | 16.4% | 31.0% | 34.4% | 60.9% | 0.48 | 0.51 | 22.7% | `l1=21;l2=126;l3=252;target_vol=0.12` (18.2%) |
| covered_call † | AVGO | 7 | 21 | 0.96 | 0.96 | 23.6% | 43.3% | 37.0% | 48.3% | 0.64 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |
| wheel † | AAPL | 12 | 55 | 0.96 | 0.82 | 15.6% | 23.9% | 23.8% | 38.5% | 0.65 | 0.62 | 33.3% | `above_basis=1;call_delta=0.3;dte=30;put_delta=0.15` (16.7%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| golden_cross | AAPL | 22 | 21 | 0.93 | 0.95 | 25.4% | 31.0% | 45.4% | 60.9% | 0.56 | 0.51 | 45.5% | `fast=10;slow=150` (27.3%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.92 | 0.67 | 10.5% | 20.8% | 19.6% | 56.1% | 0.54 | 0.37 | 20.0% | `default` (40.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| xs_momentum | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 19 | 1.05 | 0.99 | 44.2% | 29.7% | 46.6% | 41.1% | `lookback_months=9;skip_months=0;top_frac=0.2` |
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.96 | 0.99 | 21.9% | 29.7% | 33.2% | 41.1% | `lookback_months=6` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 17 | 0.93 | 0.99 | 44.8% | 29.7% | 62.8% | 41.1% | `lookback_months=3;top_n=5` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.91 | 0.99 | 24.3% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| high52_momentum | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 7 | 0.84 | 0.99 | 22.9% | 29.7% | 37.3% | 41.1% | `top_frac=0.3;window=126` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.79 | 1.00 | 25.7% | 22.0% | 51.4% | 37.6% | `default` |
| low_vol_stocks | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 10 | 0.69 | 0.99 | 15.6% | 29.7% | 33.5% | 41.1% | `top_frac=0.3;window=60` |
| st_reversal | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 49 | 0.69 | 0.99 | 23.3% | 29.7% | 58.7% | 41.1% | `hold=5;lookback=3;top_frac=0.2;trend_filter=0` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | wheel † | 15 | 0.71 | 0.62 | 0.59 | 12.0% | 17.1% | 38.3% | 56.1% | 8/15 | 7/15 | 9/15 |
| 2 | vix_term_structure | 3 | 0.69 | 0.80 | 0.68 | 10.6% | 14.5% | 36.8% | 35.1% | 0/3 | 0/3 | 2/3 |
| 3 | vol_target | 15 | 0.63 | 0.65 | 0.68 | 9.7% | 17.1% | 30.2% | 60.9% | 4/15 | 10/15 | 3/15 |
| 4 | vrp_timing | 3 | 0.63 | 0.53 | 0.61 | 10.7% | 10.5% | 30.6% | 55.2% | 2/3 | 3/3 | 3/3 |
| 5 | ibs_reversion | 15 | 0.60 | 0.65 | 0.52 | 9.1% | 17.1% | 37.7% | 60.9% | 5/15 | 7/15 | 11/15 |
| 6 | trend_ensemble | 15 | 0.59 | 0.65 | 0.65 | 9.9% | 17.1% | 28.9% | 60.9% | 3/15 | 8/15 | 5/15 |
| 7 | golden_cross | 15 | 0.56 | 0.65 | 0.55 | 14.0% | 17.1% | 45.4% | 60.9% | 6/15 | 9/15 | 7/15 |
| 8 | cash_secured_put † | 15 | 0.55 | 0.62 | 0.72 | 10.5% | 17.1% | 31.4% | 56.1% | 7/15 | 7/15 | 6/15 |
| 9 | kama_trend | 15 | 0.48 | 0.65 | 0.39 | 11.8% | 17.1% | 49.3% | 60.9% | 2/15 | 5/15 | 11/15 |
| 10 | covered_call † | 15 | 0.48 | 0.62 | 0.48 | 8.2% | 17.1% | 33.1% | 56.1% | 2/15 | 5/15 | 6/15 |
| 11 | rsi2 | 15 | 0.48 | 0.65 | 0.40 | 6.1% | 17.1% | 26.8% | 60.9% | 3/15 | 7/15 | 12/15 |
| 12 | double_sevens | 15 | 0.46 | 0.65 | 0.51 | 7.9% | 17.1% | 43.5% | 60.9% | 4/15 | 5/15 | 7/15 |
| 13 | donchian | 15 | 0.43 | 0.65 | 0.49 | 4.8% | 17.1% | 16.0% | 60.9% | 0/15 | 10/15 | 4/15 |
| 14 | vrp_put_write † | 3 | 0.42 | 0.53 | 0.45 | 4.6% | 10.5% | 21.9% | 55.2% | 1/3 | 2/3 | 2/3 |
| 15 | protective_put † | 15 | 0.37 | 0.62 | 0.37 | 8.4% | 17.1% | 40.1% | 56.1% | 0/15 | 2/15 | 7/15 |
| 16 | sell_in_may | 15 | 0.37 | 0.65 | 0.42 | 8.8% | 17.1% | 59.7% | 60.9% | 0/15 | 2/15 | 7/15 |
| 17 | macd | 15 | 0.37 | 0.65 | 0.43 | 6.4% | 17.1% | 45.1% | 60.9% | 2/15 | 4/15 | 4/15 |
| 18 | keltner_breakout | 15 | 0.33 | 0.65 | 0.39 | 6.6% | 17.1% | 33.0% | 60.9% | 1/15 | 3/15 | 3/15 |
| 19 | turn_of_month | 15 | 0.32 | 0.65 | 0.43 | 6.5% | 17.1% | 42.6% | 60.9% | 3/15 | 3/15 | 6/15 |
| 20 | vix_spike_reversion | 3 | 0.31 | 0.53 | 0.18 | 4.0% | 10.5% | 14.7% | 55.2% | 0/3 | 2/3 | 2/3 |
| 21 | leaps_trend_call † | 15 | 0.25 | 0.62 | 0.38 | 4.3% | 17.1% | 74.3% | 56.1% | 0/15 | 1/15 | 7/15 |
| 22 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 3.8% | 17.1% | 27.2% | 60.9% | 1/15 | 4/15 | 8/15 |
| 23 | collar † | 15 | 0.22 | 0.62 | 0.29 | 4.9% | 17.1% | 32.3% | 56.1% | 0/15 | 2/15 | 7/15 |
| 24 | jade_lizard † | 15 | 0.17 | 0.62 | 0.04 | 3.5% | 17.1% | 38.2% | 56.1% | 1/15 | 2/15 | 12/15 |
| 25 | long_straddle † | 15 | 0.16 | 0.62 | 0.17 | 2.8% | 17.1% | 8.8% | 56.1% | 0/15 | 5/15 | 9/15 |
| 26 | momentum_calls † | 15 | 0.10 | 0.62 | 0.10 | -6.0% | 17.1% | 91.8% | 56.1% | 0/15 | 0/15 | 0/15 |
| 27 | pmcc † | 15 | -0.06 | 0.62 | -0.33 | 1.7% | 17.1% | 28.3% | 56.1% | 0/15 | 3/15 | 13/15 |
| 28 | call_debit_spread † | 15 | -0.11 | 0.62 | -0.63 | 0.8% | 17.1% | 25.7% | 56.1% | 0/15 | 0/15 | 15/15 |
| 29 | vol_regime_spreads † | 15 | -0.14 | 0.62 | -0.83 | 0.7% | 17.1% | 29.5% | 56.1% | 0/15 | 1/15 | 14/15 |
| 30 | calendar_spread † | 15 | -0.23 | 0.62 | -1.63 | 0.5% | 17.1% | 26.4% | 56.1% | 0/15 | 1/15 | 15/15 |
| 31 | breakdown_puts † | 15 | -0.48 | 0.62 | -0.48 | -13.5% | 17.1% | 95.6% | 56.1% | 0/15 | 0/15 | 0/15 |
| 32 | trend_put_spread † | 15 | -0.60 | 0.62 | -2.30 | 0.2% | 17.1% | 15.8% | 56.1% | 0/15 | 0/15 | 15/15 |
| 33 | bull_put_spread † | 15 | -0.81 | 0.62 | -1.95 | 0.7% | 17.1% | 7.7% | 56.1% | 0/15 | 3/15 | 14/15 |
| 34 | filtered_iron_condor † | 15 | -0.96 | 0.62 | -1.42 | 0.7% | 17.1% | 15.2% | 56.1% | 0/15 | 2/15 | 9/15 |
| 35 | call_butterfly † | 15 | -1.09 | 0.62 | -1.99 | -6.1% | 17.1% | 65.2% | 56.1% | 0/15 | 0/15 | 15/15 |
| 36 | iron_condor † | 15 | -1.14 | 0.62 | -2.39 | -0.3% | 17.1% | 18.1% | 56.1% | 0/15 | 1/15 | 13/15 |
| 37 | iron_fly † | 15 | -1.15 | 0.62 | -2.04 | -4.4% | 17.1% | 51.0% | 56.1% | 0/15 | 0/15 | 15/15 |
| 38 | broken_wing_butterfly † | 15 | -1.63 | 0.62 | -3.00 | -1.7% | 17.1% | 32.9% | 56.1% | 0/15 | 0/15 | 13/15 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| covered_call † | AVGO | 7 | 21 | 1.05 | 0.96 | 26.8% | 43.3% | 35.4% | 48.3% | 0.76 | 0.90 | 42.9% | `delta=0.4;dte=45` (28.6%) |
| cash_secured_put † | MSFT | 22 | 21 | 1.00 | 0.62 | 11.4% | 16.0% | 19.2% | 57.9% | 0.59 | 0.28 | 31.8% | `default` (40.9%) |
| ibs_reversion | META | 10 | 37 | 0.99 | 0.53 | 22.3% | 17.1% | 32.0% | 76.7% | 0.70 | 0.22 | 50.0% | `ibs_entry=0.3;ibs_exit=0.6;max_days=5;trend=0` (30.0%) |
| vol_target | AVGO | 12 | 37 | 0.97 | 1.08 | 18.4% | 44.1% | 26.8% | 48.3% | 0.69 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (25.0%) |
| wheel † | GOOGL | 16 | 55 | 0.97 | 0.82 | 13.2% | 22.6% | 24.1% | 44.3% | 0.55 | 0.51 | 37.5% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (25.0%) |
| cash_secured_put † | AVGO | 7 | 21 | 0.97 | 0.96 | 22.3% | 43.3% | 44.0% | 48.3% | 0.51 | 0.90 | 28.6% | `delta=0.25;dte=45` (28.6%) |
| wheel † | AAPL | 12 | 55 | 0.96 | 0.82 | 15.9% | 23.9% | 21.7% | 38.5% | 0.73 | 0.62 | 33.3% | `above_basis=1;call_delta=0.2;dte=45;put_delta=0.2` (33.3%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.3% | 31.0% | 27.8% | 60.9% | 0.69 | 0.51 | 22.7% | `fast=8;signal=12;slow=21;trend_filter=1` (18.2%) |
| trend_ensemble | NVDA | 22 | 19 | 0.94 | 0.82 | 22.8% | 35.0% | 34.4% | 85.1% | 0.66 | 0.41 | 31.8% | `l1=21;l2=63;l3=126;target_vol=0.12` (31.8%) |
| vol_target | AAPL | 22 | 37 | 0.93 | 0.95 | 15.6% | 31.0% | 30.2% | 60.9% | 0.52 | 0.51 | 22.7% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| xs_momentum | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 19 | 1.16 | 0.99 | 49.7% | 29.7% | 46.6% | 41.1% | `lookback_months=6;skip_months=1;top_frac=0.2` |
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.98 | 0.99 | 21.7% | 29.7% | 30.2% | 41.1% | `lookback_months=6` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.91 | 0.99 | 24.2% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 17 | 0.89 | 0.99 | 42.3% | 29.7% | 71.4% | 41.1% | `lookback_months=6;top_n=1` |
| high52_momentum | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 7 | 0.84 | 0.99 | 22.5% | 29.7% | 33.4% | 41.1% | `top_frac=0.4;window=126` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.80 | 1.00 | 26.6% | 22.0% | 51.4% | 37.6% | `default` |
| low_vol_stocks | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 10 | 0.70 | 0.99 | 15.7% | 29.7% | 33.9% | 41.1% | `top_frac=0.1;window=60` |
| st_reversal | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 49 | 0.55 | 0.99 | 17.0% | 29.7% | 47.8% | 41.1% | `hold=21;lookback=5;top_frac=0.1;trend_filter=1` |

