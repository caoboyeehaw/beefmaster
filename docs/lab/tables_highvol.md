### highvol

Symbols: SPY, NVDA, QQQ, MU, AMD, AAPL, TSLA, META, MSFT, AMZN, GOOGL, INTC, AVGO, IWM, VOO

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 15 | 0.75 | 0.62 | 0.70 | 9.9% | 17.1% | 29.8% | 56.1% | 11/15 | 9/15 | 9/15 |
| 2 | golden_cross | 15 | 0.61 | 0.65 | 0.55 | 13.3% | 17.1% | 45.4% | 60.9% | 5/15 | 9/15 | 8/15 |
| 3 | vol_target | 15 | 0.59 | 0.65 | 0.68 | 10.8% | 17.1% | 30.4% | 60.9% | 7/15 | 10/15 | 6/15 |
| 4 | rsi2 | 15 | 0.45 | 0.65 | 0.40 | 5.3% | 17.1% | 27.3% | 60.9% | 3/15 | 6/15 | 8/15 |
| 5 | donchian | 15 | 0.42 | 0.65 | 0.49 | 5.1% | 17.1% | 15.0% | 60.9% | 1/15 | 7/15 | 6/15 |
| 6 | turn_of_month | 15 | 0.42 | 0.65 | 0.43 | 8.2% | 17.1% | 48.9% | 60.9% | 2/15 | 5/15 | 9/15 |
| 7 | covered_call † | 15 | 0.39 | 0.62 | 0.48 | 7.7% | 17.1% | 35.9% | 56.1% | 1/15 | 4/15 | 7/15 |
| 8 | protective_put † | 15 | 0.39 | 0.62 | 0.36 | 7.5% | 17.1% | 42.5% | 56.1% | 0/15 | 2/15 | 10/15 |
| 9 | sell_in_may | 15 | 0.39 | 0.65 | 0.42 | 8.9% | 17.1% | 61.2% | 60.9% | 1/15 | 2/15 | 8/15 |
| 10 | macd | 15 | 0.31 | 0.65 | 0.43 | 5.5% | 17.1% | 48.1% | 60.9% | 2/15 | 3/15 | 2/15 |
| 11 | collar † | 15 | 0.29 | 0.62 | 0.29 | 5.9% | 17.1% | 32.6% | 56.1% | 0/15 | 2/15 | 7/15 |
| 12 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 4.4% | 17.1% | 26.9% | 60.9% | 1/15 | 4/15 | 8/15 |
| 13 | long_straddle † | 15 | 0.19 | 0.62 | 0.23 | 2.9% | 17.1% | 8.4% | 56.1% | 1/15 | 8/15 | 8/15 |
| 14 | bull_put_spread † | 15 | -0.92 | 0.62 | -2.68 | 0.5% | 17.1% | 8.8% | 56.1% | 0/15 | 2/15 | 13/15 |
| 15 | iron_condor † | 15 | -1.29 | 0.62 | -2.37 | -1.3% | 17.1% | 21.9% | 56.1% | 0/15 | 1/15 | 14/15 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | VOO | 11 | 21 | 1.50 | 0.76 | 10.5% | 15.1% | 19.4% | 34.0% | 0.54 | 0.44 | 27.3% | `delta=0.15;dte=30` (72.7%) |
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.10 | 0.65 | 9.7% | 14.5% | 22.2% | 53.4% | 0.44 | 0.27 | 40.9% | `delta=0.15;dte=14` (31.8%) |
| long_straddle † | VOO | 11 | 55 | 1.09 | 0.76 | 6.0% | 15.1% | 3.0% | 34.0% | 1.98 | 0.44 | 9.1% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.01 | 0.96 | 22.0% | 43.3% | 44.1% | 48.3% | 0.50 | 0.90 | 28.6% | `delta=0.15;dte=30` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| cash_secured_put † | MSFT | 22 | 21 | 0.95 | 0.62 | 10.0% | 16.0% | 19.1% | 57.9% | 0.52 | 0.28 | 40.9% | `delta=0.15;dte=30` (50.0%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| covered_call † | AVGO | 7 | 21 | 0.94 | 0.96 | 23.1% | 43.3% | 37.1% | 48.3% | 0.62 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.96 | 0.99 | 21.9% | 29.7% | 33.2% | 41.1% | `lookback_months=6` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 17 | 0.93 | 0.99 | 44.8% | 29.7% | 62.8% | 41.1% | `lookback_months=3;top_n=5` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.91 | 0.99 | 24.3% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.79 | 1.00 | 25.7% | 22.0% | 51.4% | 37.6% | `default` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 15 | 0.72 | 0.62 | 0.70 | 11.6% | 17.1% | 29.8% | 56.1% | 10/15 | 10/15 | 12/15 |
| 2 | vol_target | 15 | 0.63 | 0.65 | 0.68 | 9.7% | 17.1% | 30.2% | 60.9% | 4/15 | 10/15 | 3/15 |
| 3 | golden_cross | 15 | 0.56 | 0.65 | 0.55 | 14.0% | 17.1% | 45.4% | 60.9% | 6/15 | 9/15 | 7/15 |
| 4 | rsi2 | 15 | 0.48 | 0.65 | 0.40 | 6.1% | 17.1% | 26.8% | 60.9% | 3/15 | 7/15 | 12/15 |
| 5 | donchian | 15 | 0.43 | 0.65 | 0.49 | 4.8% | 17.1% | 16.0% | 60.9% | 0/15 | 10/15 | 4/15 |
| 6 | covered_call † | 15 | 0.37 | 0.62 | 0.48 | 7.5% | 17.1% | 35.4% | 56.1% | 1/15 | 4/15 | 4/15 |
| 7 | sell_in_may | 15 | 0.37 | 0.65 | 0.42 | 8.8% | 17.1% | 59.7% | 60.9% | 0/15 | 2/15 | 7/15 |
| 8 | macd | 15 | 0.37 | 0.65 | 0.43 | 6.4% | 17.1% | 45.1% | 60.9% | 2/15 | 4/15 | 4/15 |
| 9 | protective_put † | 15 | 0.36 | 0.62 | 0.36 | 7.0% | 17.1% | 40.0% | 56.1% | 0/15 | 2/15 | 9/15 |
| 10 | turn_of_month | 15 | 0.32 | 0.65 | 0.43 | 6.5% | 17.1% | 42.6% | 60.9% | 3/15 | 3/15 | 6/15 |
| 11 | collar † | 15 | 0.25 | 0.62 | 0.29 | 4.5% | 17.1% | 32.3% | 56.1% | 0/15 | 2/15 | 6/15 |
| 12 | bollinger | 15 | 0.24 | 0.65 | 0.25 | 3.8% | 17.1% | 27.2% | 60.9% | 1/15 | 4/15 | 8/15 |
| 13 | long_straddle † | 15 | 0.13 | 0.62 | 0.23 | 2.6% | 17.1% | 8.7% | 56.1% | 0/15 | 5/15 | 6/15 |
| 14 | bull_put_spread † | 15 | -0.70 | 0.62 | -2.68 | 1.0% | 17.1% | 7.1% | 56.1% | 0/15 | 3/15 | 14/15 |
| 15 | iron_condor † | 15 | -1.31 | 0.62 | -2.37 | -0.3% | 17.1% | 18.2% | 56.1% | 0/15 | 1/15 | 13/15 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | VOO | 11 | 21 | 1.61 | 0.76 | 12.6% | 15.1% | 23.1% | 34.0% | 0.54 | 0.44 | 36.4% | `delta=0.15;dte=14` (54.5%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.50 | 0.65 | 11.6% | 14.5% | 22.2% | 53.4% | 0.52 | 0.27 | 45.5% | `delta=0.15;dte=14` (59.1%) |
| cash_secured_put † | MSFT | 22 | 21 | 1.14 | 0.62 | 12.4% | 16.0% | 19.1% | 57.9% | 0.65 | 0.28 | 36.4% | `delta=0.15;dte=30` (45.5%) |
| cash_secured_put † | SPY | 22 | 21 | 1.07 | 0.53 | 9.8% | 10.5% | 29.8% | 55.2% | 0.33 | 0.19 | 45.5% | `delta=0.15;dte=14` (59.1%) |
| covered_call † | AVGO | 7 | 21 | 1.03 | 0.96 | 26.5% | 43.3% | 35.4% | 48.3% | 0.75 | 0.90 | 42.9% | `delta=0.4;dte=45` (28.6%) |
| vol_target | AVGO | 12 | 37 | 0.97 | 1.08 | 18.4% | 44.1% | 26.8% | 48.3% | 0.69 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (25.0%) |
| cash_secured_put † | AVGO | 7 | 21 | 0.97 | 0.96 | 22.4% | 43.3% | 44.1% | 48.3% | 0.51 | 0.90 | 28.6% | `delta=0.25;dte=45` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.3% | 31.0% | 27.8% | 60.9% | 0.69 | 0.51 | 22.7% | `fast=8;signal=12;slow=21;trend_filter=1` (18.2%) |
| vol_target | AAPL | 22 | 37 | 0.93 | 0.95 | 15.6% | 31.0% | 30.2% | 60.9% | 0.52 | 0.51 | 22.7% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.93 | 0.67 | 10.6% | 20.8% | 20.2% | 56.1% | 0.52 | 0.37 | 20.0% | `delta=0.15;dte=30` (40.0%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| faber_gtaa | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 1.02 | 0.99 | 22.6% | 29.7% | 27.9% | 41.1% | `lookback_months=12` |
| equal_weight | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 1 | 0.99 | 0.99 | 29.7% | 29.7% | 41.1% | 41.1% | `default` |
| tsmom | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.98 | 0.99 | 21.7% | 29.7% | 30.2% | 41.1% | `lookback_months=6` |
| risk_parity | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 5 | 0.91 | 0.99 | 24.2% | 29.7% | 37.1% | 41.1% | `vol_window=20` |
| sector_rotation | core | SPY NVDA QQQ MU AMD AAPL TSLA META MSFT AMZN GOOGL INTC AVGO IWM VOO | 10 | 17 | 0.89 | 0.99 | 42.3% | 29.7% | 71.4% | 41.1% | `lookback_months=6;top_n=1` |
| dual_momentum | core | SPY NVDA AGG | 18 | 4 | 0.80 | 1.00 | 26.6% | 22.0% | 51.4% | 37.6% | `default` |

