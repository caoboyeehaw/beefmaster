### highrisk

Symbols: COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.55 | 24.5% | 17.9% | 28.6% | 64.3% | 6/9 | 8/9 | 6/9 |
| 2 | vol_target | 10 | 0.57 | 0.57 | 0.45 | 13.0% | 15.3% | 22.6% | 69.6% | 4/10 | 7/10 | 7/10 |
| 3 | macd | 10 | 0.44 | 0.57 | 0.54 | 11.9% | 15.3% | 55.9% | 69.6% | 2/10 | 3/10 | 4/10 |
| 4 | covered_call † | 9 | 0.40 | 0.57 | 0.36 | 8.2% | 17.9% | 34.1% | 64.3% | 1/9 | 3/9 | 3/9 |
| 5 | sell_in_may | 10 | 0.39 | 0.57 | 0.47 | 8.2% | 15.3% | 75.1% | 69.6% | 2/10 | 4/10 | 6/10 |
| 6 | golden_cross | 10 | 0.36 | 0.57 | 0.34 | 6.9% | 15.3% | 76.6% | 69.6% | 0/10 | 3/10 | 6/10 |
| 7 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 9.4% | 17.9% | 42.6% | 64.3% | 0/9 | 2/9 | 6/9 |
| 8 | donchian | 10 | 0.29 | 0.57 | 0.28 | 6.3% | 15.3% | 17.0% | 69.6% | 1/10 | 8/10 | 6/10 |
| 9 | rsi2 | 10 | 0.07 | 0.57 | 0.23 | 0.8% | 15.3% | 41.3% | 69.6% | 0/10 | 2/10 | 3/10 |
| 10 | bollinger | 10 | 0.04 | 0.57 | -0.25 | 3.1% | 15.3% | 33.7% | 69.6% | 0/10 | 3/10 | 5/10 |
| 11 | turn_of_month | 10 | 0.03 | 0.57 | 0.00 | -3.9% | 15.3% | 78.0% | 69.6% | 1/10 | 2/10 | 4/10 |
| 12 | collar † | 9 | -0.36 | 0.57 | 0.02 | 0.2% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 13 | long_straddle † | 9 | -0.38 | 0.57 | -0.24 | 1.7% | 17.9% | 5.1% | 64.3% | 1/9 | 6/9 | 6/9 |
| 14 | bull_put_spread † | 9 | -1.16 | 0.57 | -1.85 | 1.4% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 6/9 |
| 15 | iron_condor † | 9 | -1.70 | 0.57 | -2.23 | -2.0% | 17.9% | 10.7% | 64.3% | 0/9 | 3/9 | 7/9 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 0.46 | 0.13 | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| turn_of_month | MARA | 10 | 21 | 0.68 | 0.57 | 31.1% | -5.3% | 80.0% | 98.5% | 0.39 | -0.05 | 80.0% | `days_after=2;days_before=6` (50.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.65 | 0.57 | 24.9% | 18.9% | 74.1% | 84.8% | 0.34 | 0.22 | 46.7% | `end_month=5;start_month=11` (46.7%) |
| macd | MARA | 10 | 55 | 0.55 | 0.57 | 17.9% | -5.3% | 89.1% | 98.5% | 0.20 | -0.05 | 70.0% | `fast=16;signal=9;slow=26;trend_filter=0` (30.0%) |
| vol_target | SMCI | 15 | 37 | 0.55 | 0.57 | 11.6% | 18.9% | 38.3% | 84.8% | 0.30 | 0.22 | 60.0% | `band=0.25;lambda=0.94;target_vol=0.1` (33.3%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.53 | 0.55 | 13.3% | 17.9% | 54.1% | 89.3% | 0.25 | 0.20 | 50.0% | `delta=0.4;dte=30` (25.0%) |
| donchian | MSTR | 22 | 91 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 0.18 | 0.13 | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| golden_cross | MARA | 10 | 21 | 0.46 | 0.57 | 4.8% | -5.3% | 95.3% | 98.5% | 0.05 | -0.05 | 40.0% | `fast=20;slow=100` (30.0%) |
| golden_cross | MSTR | 22 | 21 | 0.45 | 0.45 | 12.5% | 11.6% | 90.8% | 89.3% | 0.14 | 0.13 | 45.5% | `fast=10;slow=100` (18.2%) |
| sell_in_may | MSTR | 22 | 10 | 0.43 | 0.45 | 11.7% | 11.6% | 85.9% | 89.3% | 0.14 | 0.13 | 40.9% | `end_month=3;start_month=9` (22.7%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.77 | 0.74 | 42.0% | 36.2% | 71.0% | 76.4% | `lookback_months=3;top_n=2` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.77 | 0.74 | 32.8% | 36.2% | 56.5% | 76.4% | `lookback_months=12` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.8% | 36.2% | 70.8% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.61 | 0.64 | 22.4% | 19.6% | 75.6% | 53.1% | `lookback_months=6` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.25 | 0.44 | 7.0% | 14.4% | 44.3% | 48.3% | `lookback_months=9` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 17 | -0.03 | 0.44 | -17.4% | 14.4% | 73.3% | 48.3% | `default` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.55 | 24.5% | 17.9% | 26.3% | 64.3% | 5/9 | 7/9 | 5/9 |
| 2 | sell_in_may | 10 | 0.41 | 0.57 | 0.47 | 11.6% | 15.3% | 75.3% | 69.6% | 1/10 | 3/10 | 6/10 |
| 3 | vol_target | 10 | 0.41 | 0.57 | 0.45 | 7.9% | 15.3% | 19.1% | 69.6% | 1/10 | 8/10 | 5/10 |
| 4 | golden_cross | 10 | 0.38 | 0.57 | 0.34 | 8.7% | 15.3% | 68.9% | 69.6% | 0/10 | 2/10 | 6/10 |
| 5 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 8.8% | 17.9% | 37.2% | 64.3% | 0/9 | 3/9 | 6/9 |
| 6 | macd | 10 | 0.29 | 0.57 | 0.54 | 5.6% | 15.3% | 61.1% | 69.6% | 3/10 | 3/10 | 4/10 |
| 7 | covered_call † | 9 | 0.26 | 0.57 | 0.36 | 8.0% | 17.9% | 23.5% | 64.3% | 1/9 | 3/9 | 3/9 |
| 8 | donchian | 10 | 0.25 | 0.57 | 0.28 | 6.1% | 15.3% | 13.8% | 69.6% | 2/10 | 6/10 | 4/10 |
| 9 | bollinger | 10 | 0.03 | 0.57 | -0.25 | 4.1% | 15.3% | 28.5% | 69.6% | 0/10 | 2/10 | 5/10 |
| 10 | turn_of_month | 10 | -0.00 | 0.57 | 0.00 | -9.8% | 15.3% | 74.7% | 69.6% | 0/10 | 0/10 | 4/10 |
| 11 | rsi2 | 10 | -0.11 | 0.57 | 0.23 | -0.2% | 15.3% | 41.6% | 69.6% | 0/10 | 3/10 | 2/10 |
| 12 | collar † | 9 | -0.34 | 0.57 | 0.02 | 0.7% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 13 | long_straddle † | 9 | -0.38 | 0.57 | -0.24 | 1.7% | 17.9% | 5.1% | 64.3% | 0/9 | 6/9 | 5/9 |
| 14 | bull_put_spread † | 9 | -1.08 | 0.57 | -1.85 | 1.7% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 4/9 |
| 15 | iron_condor † | 9 | -1.97 | 0.57 | -2.23 | -1.2% | 17.9% | 9.7% | 64.3% | 0/9 | 2/9 | 6/9 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.75 | 0.45 | 28.2% | 11.6% | 63.2% | 89.3% | 0.45 | 0.13 | 50.0% | `fast=8;signal=9;slow=35;trend_filter=0` (22.7%) |
| macd | MARA | 10 | 55 | 0.63 | 0.57 | 26.4% | -5.3% | 75.6% | 98.5% | 0.35 | -0.05 | 70.0% | `fast=8;signal=7;slow=21;trend_filter=1` (20.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.57 | 0.57 | 19.5% | 18.9% | 74.4% | 84.8% | 0.26 | 0.22 | 46.7% | `end_month=5;start_month=11` (33.3%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.50 | 0.55 | 13.0% | 17.9% | 68.2% | 89.3% | 0.19 | 0.20 | 50.0% | `delta=0.25;dte=30` (25.0%) |
| donchian | MSTR | 22 | 91 | 0.49 | 0.45 | 8.1% | 11.6% | 47.5% | 89.3% | 0.17 | 0.13 | 45.5% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| golden_cross | SMCI | 15 | 21 | 0.46 | 0.57 | 13.5% | 18.9% | 79.7% | 84.8% | 0.17 | 0.22 | 26.7% | `fast=10;slow=100` (13.3%) |
| golden_cross | MARA | 10 | 21 | 0.46 | 0.57 | 3.9% | -5.3% | 96.1% | 98.5% | 0.04 | -0.05 | 40.0% | `fast=20;slow=100` (30.0%) |
| vol_target | SMCI | 15 | 37 | 0.45 | 0.57 | 7.7% | 18.9% | 38.3% | 84.8% | 0.20 | 0.22 | 53.3% | `band=0.25;lambda=0.94;target_vol=0.1` (40.0%) |
| sell_in_may | MSTR | 22 | 10 | 0.40 | 0.45 | 10.3% | 11.6% | 85.9% | 89.3% | 0.12 | 0.13 | 36.4% | `end_month=5;start_month=9` (22.7%) |
| long_straddle † | MARA | 10 | 55 | 0.40 | 0.57 | 5.0% | -5.3% | 7.5% | 98.5% | 0.67 | -0.05 | 80.0% | `close_dte=7;dte=60;profit_take=2;stop_mult=0.5` (40.0%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.79 | 0.74 | 34.7% | 36.2% | 56.5% | 76.4% | `lookback_months=6` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.9% | 36.2% | 70.5% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.67 | 0.64 | 26.3% | 19.6% | 68.9% | 53.1% | `lookback_months=6` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.65 | 0.74 | 28.6% | 36.2% | 87.8% | 76.4% | `lookback_months=3;top_n=2` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 17 | 0.42 | 0.44 | 8.3% | 14.4% | 73.3% | 48.3% | `default` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.10 | 0.44 | 1.7% | 14.4% | 47.9% | 48.3% | `default` |

