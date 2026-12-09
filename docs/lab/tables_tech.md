### tech

Symbols: AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | vol_target | 10 | 0.67 | 0.75 | 0.71 | 14.0% | 27.4% | 32.1% | 69.4% | 5/10 | 6/10 | 4/10 |
| 2 | cash_secured_put † | 10 | 0.67 | 0.64 | 0.71 | 10.3% | 21.7% | 33.5% | 57.0% | 6/10 | 4/10 | 4/10 |
| 3 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.8% | 27.4% | 54.8% | 69.4% | 3/10 | 6/10 | 6/10 |
| 4 | covered_call † | 10 | 0.53 | 0.64 | 0.55 | 9.3% | 21.7% | 37.0% | 57.0% | 1/10 | 2/10 | 5/10 |
| 5 | sell_in_may | 10 | 0.49 | 0.75 | 0.46 | 12.5% | 27.4% | 66.3% | 69.4% | 0/10 | 1/10 | 6/10 |
| 6 | turn_of_month | 10 | 0.47 | 0.75 | 0.48 | 10.7% | 27.4% | 52.4% | 69.4% | 2/10 | 2/10 | 6/10 |
| 7 | rsi2 | 10 | 0.44 | 0.75 | 0.37 | 7.5% | 27.4% | 40.2% | 69.4% | 1/10 | 2/10 | 5/10 |
| 8 | macd | 10 | 0.43 | 0.75 | 0.46 | 11.3% | 27.4% | 48.9% | 69.4% | 2/10 | 3/10 | 3/10 |
| 9 | donchian | 10 | 0.43 | 0.75 | 0.58 | 5.3% | 27.4% | 18.4% | 69.4% | 1/10 | 3/10 | 3/10 |
| 10 | protective_put † | 10 | 0.41 | 0.64 | 0.36 | 10.3% | 21.7% | 42.9% | 57.0% | 0/10 | 1/10 | 8/10 |
| 11 | collar † | 10 | 0.32 | 0.64 | 0.28 | 7.2% | 21.7% | 32.8% | 57.0% | 0/10 | 1/10 | 5/10 |
| 12 | bollinger | 10 | 0.24 | 0.75 | 0.28 | 4.2% | 27.4% | 27.4% | 69.4% | 0/10 | 1/10 | 5/10 |
| 13 | long_straddle † | 10 | 0.21 | 0.64 | 0.29 | 3.2% | 21.7% | 6.7% | 57.0% | 0/10 | 5/10 | 3/10 |
| 14 | bull_put_spread † | 10 | -1.01 | 0.64 | -2.69 | -0.1% | 21.7% | 11.0% | 57.0% | 0/10 | 1/10 | 9/10 |
| 15 | iron_condor † | 10 | -1.46 | 0.64 | -2.63 | -1.4% | 21.7% | 20.5% | 57.0% | 0/10 | 0/10 | 9/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| vol_target | AVGO | 12 | 37 | 1.19 | 1.08 | 21.6% | 44.1% | 21.7% | 48.3% | 1.00 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (50.0%) |
| vol_target | AAPL | 22 | 37 | 1.05 | 0.95 | 18.0% | 31.0% | 29.7% | 60.9% | 0.61 | 0.51 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | AVGO | 7 | 21 | 1.01 | 0.96 | 22.0% | 43.3% | 44.1% | 48.3% | 0.50 | 0.90 | 28.6% | `delta=0.15;dte=30` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.8% | 31.0% | 27.3% | 60.9% | 0.72 | 0.51 | 22.7% | `fast=16;signal=12;slow=35;trend_filter=0` (18.2%) |
| cash_secured_put † | MSFT | 22 | 21 | 0.95 | 0.62 | 10.0% | 16.0% | 19.1% | 57.9% | 0.52 | 0.28 | 40.9% | `delta=0.15;dte=30` (50.0%) |
| vol_target | NVDA | 22 | 37 | 0.94 | 0.82 | 20.1% | 35.0% | 34.3% | 85.1% | 0.59 | 0.41 | 31.8% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| covered_call † | AVGO | 7 | 21 | 0.94 | 0.96 | 23.1% | 43.3% | 37.1% | 48.3% | 0.62 | 0.90 | 28.6% | `delta=0.7;dte=30` (42.9%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.93 | 0.67 | 10.6% | 20.8% | 20.2% | 56.1% | 0.52 | 0.37 | 20.0% | `delta=0.15;dte=30` (40.0%) |
| golden_cross | AAPL | 22 | 21 | 0.93 | 0.95 | 25.4% | 31.0% | 45.4% | 60.9% | 0.56 | 0.51 | 45.5% | `fast=10;slow=150` (27.3%) |
| golden_cross | NFLX | 20 | 21 | 0.91 | 0.76 | 33.2% | 30.6% | 54.0% | 82.0% | 0.62 | 0.37 | 20.0% | `fast=20;slow=150` (30.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 17 | 1.12 | 1.04 | 47.9% | 34.1% | 53.5% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.07 | 1.04 | 26.8% | 34.1% | 31.8% | 46.6% | `lookback_months=6` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 25.4% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 31.1% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.98 | 0.98 | 43.0% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 10 | 0.70 | 0.64 | 0.71 | 11.5% | 21.7% | 34.9% | 57.0% | 6/10 | 4/10 | 6/10 |
| 2 | vol_target | 10 | 0.70 | 0.75 | 0.71 | 12.8% | 27.4% | 34.1% | 69.4% | 2/10 | 4/10 | 3/10 |
| 3 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.0% | 27.4% | 54.8% | 69.4% | 5/10 | 6/10 | 6/10 |
| 4 | sell_in_may | 10 | 0.50 | 0.75 | 0.46 | 12.3% | 27.4% | 64.5% | 69.4% | 0/10 | 1/10 | 5/10 |
| 5 | macd | 10 | 0.49 | 0.75 | 0.46 | 13.1% | 27.4% | 47.0% | 69.4% | 2/10 | 3/10 | 3/10 |
| 6 | rsi2 | 10 | 0.45 | 0.75 | 0.37 | 6.8% | 27.4% | 36.1% | 69.4% | 0/10 | 3/10 | 8/10 |
| 7 | donchian | 10 | 0.44 | 0.75 | 0.58 | 5.6% | 27.4% | 18.0% | 69.4% | 0/10 | 5/10 | 2/10 |
| 8 | covered_call † | 10 | 0.41 | 0.64 | 0.55 | 8.8% | 21.7% | 35.5% | 57.0% | 1/10 | 3/10 | 3/10 |
| 9 | turn_of_month | 10 | 0.38 | 0.75 | 0.48 | 9.3% | 27.4% | 49.5% | 69.4% | 1/10 | 2/10 | 3/10 |
| 10 | protective_put † | 10 | 0.37 | 0.64 | 0.36 | 9.5% | 21.7% | 38.6% | 57.0% | 0/10 | 2/10 | 6/10 |
| 11 | collar † | 10 | 0.23 | 0.64 | 0.28 | 5.0% | 21.7% | 33.4% | 57.0% | 0/10 | 1/10 | 4/10 |
| 12 | bollinger | 10 | 0.20 | 0.75 | 0.28 | 3.3% | 27.4% | 25.7% | 69.4% | 0/10 | 1/10 | 6/10 |
| 13 | long_straddle † | 10 | 0.17 | 0.64 | 0.29 | 3.1% | 21.7% | 7.7% | 57.0% | 0/10 | 3/10 | 3/10 |
| 14 | bull_put_spread † | 10 | -0.85 | 0.64 | -2.69 | 0.7% | 21.7% | 7.1% | 57.0% | 0/10 | 1/10 | 10/10 |
| 15 | iron_condor † | 10 | -1.49 | 0.64 | -2.63 | -0.6% | 21.7% | 18.3% | 57.0% | 0/10 | 0/10 | 9/10 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | MSFT | 22 | 21 | 1.14 | 0.62 | 12.4% | 16.0% | 19.1% | 57.9% | 0.65 | 0.28 | 36.4% | `delta=0.15;dte=30` (45.5%) |
| covered_call † | AVGO | 7 | 21 | 1.03 | 0.96 | 26.5% | 43.3% | 35.4% | 48.3% | 0.75 | 0.90 | 42.9% | `delta=0.4;dte=45` (28.6%) |
| vol_target | AVGO | 12 | 37 | 0.97 | 1.08 | 18.4% | 44.1% | 26.8% | 48.3% | 0.69 | 0.91 | 16.7% | `band=0.25;lambda=0.94;target_vol=0.1` (25.0%) |
| cash_secured_put † | AVGO | 7 | 21 | 0.97 | 0.96 | 22.4% | 43.3% | 44.1% | 48.3% | 0.51 | 0.90 | 28.6% | `delta=0.25;dte=45` (28.6%) |
| macd | AAPL | 22 | 55 | 0.95 | 0.95 | 19.3% | 31.0% | 27.8% | 60.9% | 0.69 | 0.51 | 22.7% | `fast=8;signal=12;slow=21;trend_filter=1` (18.2%) |
| vol_target | AAPL | 22 | 37 | 0.93 | 0.95 | 15.6% | 31.0% | 30.2% | 60.9% | 0.52 | 0.51 | 22.7% | `band=0.25;lambda=0.9;target_vol=0.15` (13.6%) |
| cash_secured_put † | AMZN | 10 | 21 | 0.93 | 0.67 | 10.6% | 20.8% | 20.2% | 56.1% | 0.52 | 0.37 | 20.0% | `delta=0.15;dte=30` (40.0%) |
| donchian | AAPL | 22 | 91 | 0.92 | 0.95 | 10.3% | 31.0% | 14.3% | 60.9% | 0.72 | 0.51 | 22.7% | `atr_n=20;entry=40;exit=10;stop_atr=2` (13.6%) |
| golden_cross | AAPL | 22 | 21 | 0.92 | 0.95 | 24.8% | 31.0% | 45.4% | 60.9% | 0.55 | 0.51 | 40.9% | `fast=10;slow=150` (22.7%) |
| cash_secured_put † | GOOGL | 16 | 21 | 0.91 | 0.82 | 10.5% | 22.6% | 24.0% | 44.3% | 0.44 | 0.51 | 18.8% | `delta=0.15;dte=14` (37.5%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 17 | 1.18 | 1.04 | 55.6% | 34.1% | 56.0% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.05 | 1.04 | 26.0% | 34.1% | 31.8% | 46.6% | `lookback_months=3` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 25.5% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 30.9% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.91 | 0.98 | 36.6% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |

