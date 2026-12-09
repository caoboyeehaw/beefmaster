### tech

Symbols: AAPL, MSFT, NVDA, GOOGL, AMZN, META, TSLA, AMD, AVGO, NFLX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | wheel † | 10 | 0.72 | 0.64 | 0.74 | 12.8% | 21.7% | 41.4% | 57.0% | 4/10 | 5/10 | 5/10 |
| 2 | vol_target | 10 | 0.67 | 0.75 | 0.71 | 14.0% | 27.4% | 32.1% | 69.4% | 5/10 | 6/10 | 4/10 |
| 3 | trend_ensemble | 10 | 0.64 | 0.75 | 0.67 | 14.1% | 27.4% | 33.7% | 69.4% | 4/10 | 6/10 | 3/10 |
| 4 | cash_secured_put † | 10 | 0.64 | 0.64 | 0.84 | 10.0% | 21.7% | 33.5% | 57.0% | 5/10 | 4/10 | 5/10 |
| 5 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.8% | 27.4% | 54.8% | 69.4% | 3/10 | 6/10 | 6/10 |
| 6 | ibs_reversion | 10 | 0.61 | 0.75 | 0.65 | 13.2% | 27.4% | 40.6% | 69.4% | 2/10 | 5/10 | 3/10 |
| 7 | kama_trend | 10 | 0.58 | 0.75 | 0.51 | 15.2% | 27.4% | 48.0% | 69.4% | 1/10 | 4/10 | 7/10 |
| 8 | double_sevens | 10 | 0.51 | 0.75 | 0.52 | 10.1% | 27.4% | 48.4% | 69.4% | 1/10 | 3/10 | 4/10 |
| 9 | covered_call † | 10 | 0.50 | 0.64 | 0.55 | 10.4% | 21.7% | 37.0% | 57.0% | 0/10 | 2/10 | 4/10 |
| 10 | sell_in_may | 10 | 0.49 | 0.75 | 0.46 | 12.5% | 27.4% | 66.3% | 69.4% | 0/10 | 1/10 | 6/10 |
| 11 | turn_of_month | 10 | 0.47 | 0.75 | 0.48 | 10.7% | 27.4% | 52.4% | 69.4% | 2/10 | 2/10 | 6/10 |
| 12 | rsi2 | 10 | 0.44 | 0.75 | 0.37 | 7.5% | 27.4% | 40.2% | 69.4% | 1/10 | 2/10 | 5/10 |
| 13 | macd | 10 | 0.43 | 0.75 | 0.46 | 11.3% | 27.4% | 48.9% | 69.4% | 2/10 | 3/10 | 3/10 |
| 14 | donchian | 10 | 0.43 | 0.75 | 0.58 | 5.3% | 27.4% | 18.4% | 69.4% | 1/10 | 3/10 | 3/10 |
| 15 | keltner_breakout | 10 | 0.42 | 0.75 | 0.38 | 9.4% | 27.4% | 36.4% | 69.4% | 1/10 | 1/10 | 3/10 |
| 16 | protective_put † | 10 | 0.41 | 0.64 | 0.36 | 10.6% | 21.7% | 42.9% | 57.0% | 0/10 | 0/10 | 8/10 |
| 17 | collar † | 10 | 0.33 | 0.64 | 0.29 | 7.3% | 21.7% | 33.8% | 57.0% | 0/10 | 1/10 | 5/10 |
| 18 | jade_lizard † | 10 | 0.31 | 0.64 | -0.04 | 5.3% | 21.7% | 39.1% | 57.0% | 2/10 | 3/10 | 9/10 |
| 19 | long_straddle † | 10 | 0.30 | 0.64 | 0.32 | 3.6% | 21.7% | 6.8% | 57.0% | 0/10 | 5/10 | 4/10 |
| 20 | leaps_trend_call † | 10 | 0.29 | 0.64 | 0.38 | 4.5% | 21.7% | 71.5% | 57.0% | 1/10 | 1/10 | 4/10 |
| 21 | bollinger | 10 | 0.24 | 0.75 | 0.28 | 4.2% | 27.4% | 27.4% | 69.4% | 0/10 | 1/10 | 5/10 |
| 22 | momentum_calls † | 10 | 0.17 | 0.64 | 0.17 | -2.9% | 21.7% | 82.1% | 57.0% | 0/10 | 0/10 | 0/10 |
| 23 | pmcc † | 10 | -0.15 | 0.64 | -0.35 | 0.6% | 21.7% | 29.9% | 57.0% | 0/10 | 0/10 | 7/10 |
| 24 | call_debit_spread † | 10 | -0.22 | 0.64 | -0.75 | -0.1% | 21.7% | 28.6% | 57.0% | 0/10 | 0/10 | 10/10 |
| 25 | vol_regime_spreads † | 10 | -0.22 | 0.64 | -0.99 | 0.5% | 21.7% | 26.6% | 57.0% | 0/10 | 1/10 | 9/10 |
| 26 | calendar_spread † | 10 | -0.32 | 0.64 | -1.68 | 0.1% | 21.7% | 28.9% | 57.0% | 0/10 | 0/10 | 9/10 |
| 27 | breakdown_puts † | 10 | -0.40 | 0.64 | -0.40 | -13.3% | 21.7% | 86.0% | 57.0% | 0/10 | 0/10 | 0/10 |
| 28 | trend_put_spread † | 10 | -0.61 | 0.64 | -2.07 | 0.3% | 21.7% | 17.9% | 57.0% | 0/10 | 0/10 | 10/10 |
| 29 | bull_put_spread † | 10 | -0.93 | 0.64 | -2.68 | 0.3% | 21.7% | 9.6% | 57.0% | 0/10 | 1/10 | 9/10 |
| 30 | filtered_iron_condor † | 10 | -0.97 | 0.64 | -1.67 | 0.0% | 21.7% | 18.3% | 57.0% | 0/10 | 1/10 | 8/10 |
| 31 | broken_wing_butterfly † | 10 | -1.35 | 0.64 | -3.20 | -6.3% | 21.7% | 54.3% | 57.0% | 0/10 | 0/10 | 9/10 |
| 32 | iron_condor † | 10 | -1.43 | 0.64 | -2.56 | -1.5% | 21.7% | 20.5% | 57.0% | 0/10 | 0/10 | 9/10 |
| 33 | iron_fly † | 10 | -1.45 | 0.64 | -2.16 | -7.5% | 21.7% | 55.5% | 57.0% | 0/10 | 0/10 | 10/10 |
| 34 | call_butterfly † | 10 | -1.59 | 0.64 | -2.01 | -8.8% | 21.7% | 74.8% | 57.0% | 0/10 | 0/10 | 10/10 |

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
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 17 | 1.12 | 1.04 | 47.9% | 34.1% | 53.5% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.07 | 1.04 | 26.8% | 34.1% | 31.8% | 46.6% | `lookback_months=6` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 25.4% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 31.1% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.98 | 0.98 | 43.0% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |
| high52_momentum | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 7 | 0.92 | 1.04 | 28.3% | 34.1% | 43.0% | 46.6% | `top_frac=0.3;window=126` |
| xs_momentum | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 19 | 0.91 | 1.04 | 35.2% | 34.1% | 51.1% | 46.6% | `lookback_months=6;skip_months=1;top_frac=0.2` |
| low_vol_stocks | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 10 | 0.89 | 1.04 | 25.1% | 34.1% | 37.8% | 46.6% | `top_frac=0.1;window=60` |
| st_reversal | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 49 | 0.51 | 1.04 | 16.1% | 34.1% | 75.5% | 46.6% | `hold=5;lookback=3;top_frac=0.1;trend_filter=0` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | wheel † | 10 | 0.82 | 0.64 | 0.74 | 13.8% | 21.7% | 38.8% | 57.0% | 6/10 | 6/10 | 6/10 |
| 2 | vol_target | 10 | 0.70 | 0.75 | 0.71 | 12.8% | 27.4% | 34.1% | 69.4% | 2/10 | 4/10 | 3/10 |
| 3 | cash_secured_put † | 10 | 0.66 | 0.64 | 0.84 | 11.0% | 21.7% | 34.9% | 57.0% | 6/10 | 4/10 | 4/10 |
| 4 | golden_cross | 10 | 0.64 | 0.75 | 0.63 | 22.0% | 27.4% | 54.8% | 69.4% | 5/10 | 6/10 | 6/10 |
| 5 | trend_ensemble | 10 | 0.63 | 0.75 | 0.67 | 11.4% | 27.4% | 30.3% | 69.4% | 2/10 | 6/10 | 5/10 |
| 6 | kama_trend | 10 | 0.60 | 0.75 | 0.51 | 15.3% | 27.4% | 51.3% | 69.4% | 1/10 | 4/10 | 7/10 |
| 7 | double_sevens | 10 | 0.58 | 0.75 | 0.52 | 11.2% | 27.4% | 48.4% | 69.4% | 2/10 | 4/10 | 4/10 |
| 8 | ibs_reversion | 10 | 0.53 | 0.75 | 0.65 | 10.6% | 27.4% | 45.4% | 69.4% | 2/10 | 3/10 | 5/10 |
| 9 | sell_in_may | 10 | 0.50 | 0.75 | 0.46 | 12.3% | 27.4% | 64.5% | 69.4% | 0/10 | 1/10 | 5/10 |
| 10 | macd | 10 | 0.49 | 0.75 | 0.46 | 13.1% | 27.4% | 47.0% | 69.4% | 2/10 | 3/10 | 3/10 |
| 11 | covered_call † | 10 | 0.45 | 0.64 | 0.55 | 9.1% | 21.7% | 35.4% | 57.0% | 1/10 | 3/10 | 3/10 |
| 12 | rsi2 | 10 | 0.45 | 0.75 | 0.37 | 6.8% | 27.4% | 36.1% | 69.4% | 0/10 | 3/10 | 8/10 |
| 13 | keltner_breakout | 10 | 0.44 | 0.75 | 0.38 | 9.1% | 27.4% | 35.1% | 69.4% | 1/10 | 1/10 | 3/10 |
| 14 | donchian | 10 | 0.44 | 0.75 | 0.58 | 5.6% | 27.4% | 18.0% | 69.4% | 0/10 | 5/10 | 2/10 |
| 15 | protective_put † | 10 | 0.39 | 0.64 | 0.36 | 9.5% | 21.7% | 38.3% | 57.0% | 0/10 | 2/10 | 6/10 |
| 16 | turn_of_month | 10 | 0.38 | 0.75 | 0.48 | 9.3% | 27.4% | 49.5% | 69.4% | 1/10 | 2/10 | 3/10 |
| 17 | jade_lizard † | 10 | 0.30 | 0.64 | -0.04 | 4.6% | 21.7% | 39.1% | 57.0% | 1/10 | 2/10 | 8/10 |
| 18 | long_straddle † | 10 | 0.25 | 0.64 | 0.32 | 3.3% | 21.7% | 7.1% | 57.0% | 0/10 | 4/10 | 4/10 |
| 19 | collar † | 10 | 0.22 | 0.64 | 0.29 | 4.8% | 21.7% | 33.3% | 57.0% | 0/10 | 1/10 | 4/10 |
| 20 | leaps_trend_call † | 10 | 0.21 | 0.64 | 0.38 | 3.0% | 21.7% | 70.5% | 57.0% | 0/10 | 0/10 | 3/10 |
| 21 | bollinger | 10 | 0.20 | 0.75 | 0.28 | 3.3% | 27.4% | 25.7% | 69.4% | 0/10 | 1/10 | 6/10 |
| 22 | momentum_calls † | 10 | 0.17 | 0.64 | 0.17 | -2.9% | 21.7% | 82.1% | 57.0% | 0/10 | 0/10 | 0/10 |
| 23 | pmcc † | 10 | -0.10 | 0.64 | -0.35 | 0.9% | 21.7% | 28.4% | 57.0% | 0/10 | 1/10 | 9/10 |
| 24 | vol_regime_spreads † | 10 | -0.21 | 0.64 | -0.99 | 0.4% | 21.7% | 25.9% | 57.0% | 0/10 | 1/10 | 9/10 |
| 25 | call_debit_spread † | 10 | -0.32 | 0.64 | -0.75 | -0.7% | 21.7% | 27.6% | 57.0% | 0/10 | 0/10 | 10/10 |
| 26 | calendar_spread † | 10 | -0.38 | 0.64 | -1.68 | -0.0% | 21.7% | 28.4% | 57.0% | 0/10 | 0/10 | 9/10 |
| 27 | breakdown_puts † | 10 | -0.40 | 0.64 | -0.40 | -13.3% | 21.7% | 86.0% | 57.0% | 0/10 | 0/10 | 0/10 |
| 28 | trend_put_spread † | 10 | -0.61 | 0.64 | -2.07 | 0.4% | 21.7% | 16.3% | 57.0% | 0/10 | 1/10 | 10/10 |
| 29 | bull_put_spread † | 10 | -0.89 | 0.64 | -2.68 | 0.4% | 21.7% | 7.5% | 57.0% | 0/10 | 2/10 | 10/10 |
| 30 | filtered_iron_condor † | 10 | -0.99 | 0.64 | -1.67 | 0.6% | 21.7% | 15.4% | 57.0% | 0/10 | 1/10 | 6/10 |
| 31 | iron_fly † | 10 | -1.36 | 0.64 | -2.16 | -6.1% | 21.7% | 49.8% | 57.0% | 0/10 | 0/10 | 10/10 |
| 32 | iron_condor † | 10 | -1.46 | 0.64 | -2.56 | -0.5% | 21.7% | 17.4% | 57.0% | 0/10 | 0/10 | 9/10 |
| 33 | call_butterfly † | 10 | -1.53 | 0.64 | -2.01 | -7.9% | 21.7% | 68.0% | 57.0% | 0/10 | 0/10 | 10/10 |
| 34 | broken_wing_butterfly † | 10 | -1.96 | 0.64 | -3.20 | -2.4% | 21.7% | 36.7% | 57.0% | 0/10 | 0/10 | 9/10 |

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
| sector_rotation | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 17 | 1.18 | 1.04 | 55.6% | 34.1% | 56.0% | 46.6% | `default` |
| tsmom | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.05 | 1.04 | 26.0% | 34.1% | 31.8% | 46.6% | `lookback_months=3` |
| equal_weight | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 1 | 1.04 | 1.04 | 34.1% | 34.1% | 46.6% | 46.6% | `default` |
| faber_gtaa | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 25.5% | 34.1% | 30.0% | 46.6% | `lookback_months=12` |
| risk_parity | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 5 | 1.01 | 1.04 | 30.9% | 34.1% | 45.4% | 46.6% | `vol_window=20` |
| high52_momentum | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 7 | 0.96 | 1.04 | 29.5% | 34.1% | 38.6% | 46.6% | `top_frac=0.4;window=126` |
| dual_momentum | core | NVDA AMD AGG | 18 | 4 | 0.91 | 0.98 | 36.6% | 31.4% | 58.9% | 51.8% | `lookback_months=9` |
| low_vol_stocks | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 10 | 0.88 | 1.04 | 24.5% | 34.1% | 37.8% | 46.6% | `top_frac=0.1;window=60` |
| xs_momentum | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 19 | 0.86 | 1.04 | 33.8% | 34.1% | 53.1% | 46.6% | `lookback_months=6;skip_months=1;top_frac=0.2` |
| st_reversal | core | AAPL MSFT NVDA GOOGL AMZN META TSLA AMD AVGO NFLX | 10 | 49 | 0.58 | 1.04 | 20.1% | 34.1% | 55.9% | 46.6% | `hold=21;lookback=5;top_frac=0.1;trend_filter=1` |

