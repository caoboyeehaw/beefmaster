### highrisk

Symbols: COIN, MSTR, PLTR, SMCI, MARA, RIOT, SOFI, RIVN, UPST, AFRM

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.77 | 24.5% | 17.9% | 28.6% | 64.3% | 6/9 | 8/9 | 4/9 |
| 2 | vol_target | 10 | 0.57 | 0.57 | 0.45 | 13.0% | 15.3% | 22.6% | 69.6% | 4/10 | 7/10 | 7/10 |
| 3 | wheel † | 9 | 0.57 | 0.57 | 0.82 | 22.7% | 17.9% | 39.2% | 64.3% | 4/9 | 6/9 | 3/9 |
| 4 | macd | 10 | 0.44 | 0.57 | 0.54 | 11.9% | 15.3% | 55.9% | 69.6% | 2/10 | 3/10 | 4/10 |
| 5 | trend_ensemble | 10 | 0.41 | 0.57 | 0.35 | 11.8% | 15.3% | 49.9% | 69.6% | 1/10 | 4/10 | 7/10 |
| 6 | covered_call † | 9 | 0.40 | 0.57 | 0.36 | 8.2% | 17.9% | 34.1% | 64.3% | 1/9 | 3/9 | 3/9 |
| 7 | sell_in_may | 10 | 0.39 | 0.57 | 0.47 | 8.2% | 15.3% | 75.1% | 69.6% | 2/10 | 4/10 | 6/10 |
| 8 | keltner_breakout | 10 | 0.37 | 0.57 | 0.37 | 9.8% | 15.3% | 43.5% | 69.6% | 1/10 | 4/10 | 6/10 |
| 9 | golden_cross | 10 | 0.36 | 0.57 | 0.34 | 6.9% | 15.3% | 76.6% | 69.6% | 0/10 | 3/10 | 6/10 |
| 10 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 9.4% | 17.9% | 42.6% | 64.3% | 0/9 | 2/9 | 6/9 |
| 11 | kama_trend | 10 | 0.32 | 0.57 | 0.26 | 1.5% | 15.3% | 64.8% | 69.6% | 1/10 | 1/10 | 3/10 |
| 12 | donchian | 10 | 0.29 | 0.57 | 0.28 | 6.3% | 15.3% | 17.0% | 69.6% | 1/10 | 8/10 | 6/10 |
| 13 | double_sevens | 10 | 0.08 | 0.57 | 0.36 | -2.3% | 15.3% | 52.0% | 69.6% | 0/10 | 1/10 | 5/10 |
| 14 | rsi2 | 10 | 0.07 | 0.57 | 0.23 | 0.8% | 15.3% | 41.3% | 69.6% | 0/10 | 2/10 | 3/10 |
| 15 | bollinger | 10 | 0.04 | 0.57 | -0.25 | 3.1% | 15.3% | 33.7% | 69.6% | 0/10 | 3/10 | 5/10 |
| 16 | turn_of_month | 10 | 0.03 | 0.57 | 0.00 | -3.9% | 15.3% | 78.0% | 69.6% | 1/10 | 2/10 | 4/10 |
| 17 | leaps_trend_call † | 9 | -0.14 | 0.57 | -0.24 | -13.9% | 17.9% | 78.0% | 64.3% | 0/9 | 0/9 | 5/9 |
| 18 | jade_lizard † | 9 | -0.22 | 0.57 | -0.40 | -4.1% | 17.9% | 30.3% | 64.3% | 0/9 | 2/9 | 8/9 |
| 19 | ibs_reversion | 10 | -0.23 | 0.57 | 0.10 | -8.8% | 15.3% | 61.2% | 69.6% | 0/10 | 2/10 | 4/10 |
| 20 | pmcc † | 9 | -0.29 | 0.57 | -1.08 | 2.4% | 17.9% | 11.1% | 64.3% | 0/9 | 4/9 | 7/9 |
| 21 | long_straddle † | 9 | -0.32 | 0.57 | -0.24 | 1.8% | 17.9% | 5.1% | 64.3% | 1/9 | 6/9 | 6/9 |
| 22 | collar † | 9 | -0.36 | 0.57 | 0.02 | 0.2% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 23 | momentum_calls † | 9 | -0.65 | 0.57 | -0.65 | -28.2% | 17.9% | 77.0% | 64.3% | 0/9 | 0/9 | 0/9 |
| 24 | call_debit_spread † | 9 | -1.01 | 0.57 | -1.51 | -5.8% | 17.9% | 26.5% | 64.3% | 0/9 | 0/9 | 8/9 |
| 25 | bull_put_spread † | 9 | -1.05 | 0.57 | -1.82 | 1.5% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 6/9 |
| 26 | calendar_spread † | 9 | -1.17 | 0.57 | -2.44 | -0.2% | 17.9% | 15.9% | 64.3% | 0/9 | 2/9 | 9/9 |
| 27 | vol_regime_spreads † | 9 | -1.37 | 0.57 | -3.26 | -7.1% | 17.9% | 29.7% | 64.3% | 0/9 | 0/9 | 8/9 |
| 28 | filtered_iron_condor † | 9 | -1.52 | 0.57 | -3.63 | -3.6% | 17.9% | 20.0% | 64.3% | 0/9 | 0/9 | 7/9 |
| 29 | iron_condor † | 9 | -1.53 | 0.57 | -2.18 | -1.6% | 17.9% | 10.7% | 64.3% | 0/9 | 3/9 | 7/9 |
| 30 | breakdown_puts † | 9 | -1.64 | 0.57 | -1.64 | -38.9% | 17.9% | 84.5% | 64.3% | 0/9 | 0/9 | 0/9 |
| 31 | trend_put_spread † | 9 | -1.81 | 0.57 | -3.97 | -3.8% | 17.9% | 22.8% | 64.3% | 0/9 | 0/9 | 9/9 |
| 32 | iron_fly † | 9 | -1.98 | 0.57 | -0.82 | -16.3% | 17.9% | 47.1% | 64.3% | 0/9 | 0/9 | 2/9 |
| 33 | broken_wing_butterfly † | 9 | -2.01 | 0.57 | -3.48 | -23.6% | 17.9% | 61.1% | 64.3% | 0/9 | 0/9 | 9/9 |
| 34 | call_butterfly † | 9 | -2.07 | 0.57 | -2.59 | -25.2% | 17.9% | 62.2% | 64.3% | 0/9 | 1/9 | 8/9 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.74 | 0.45 | 27.8% | 11.6% | 59.8% | 89.3% | 0.46 | 0.13 | 54.5% | `fast=16;signal=12;slow=35;trend_filter=0` (22.7%) |
| turn_of_month | MARA | 10 | 21 | 0.68 | 0.57 | 31.1% | -5.3% | 80.0% | 98.5% | 0.39 | -0.05 | 80.0% | `days_after=2;days_before=6` (50.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.65 | 0.57 | 24.9% | 18.9% | 74.1% | 84.8% | 0.34 | 0.22 | 46.7% | `end_month=5;start_month=11` (46.7%) |
| trend_ensemble | MARA | 10 | 19 | 0.64 | 0.57 | 29.3% | -5.3% | 83.0% | 98.5% | 0.35 | -0.05 | 70.0% | `l1=42;l2=63;l3=126;target_vol=0` (50.0%) |
| macd | MARA | 10 | 55 | 0.55 | 0.57 | 17.9% | -5.3% | 89.1% | 98.5% | 0.20 | -0.05 | 70.0% | `fast=16;signal=9;slow=26;trend_filter=0` (30.0%) |
| vol_target | SMCI | 15 | 37 | 0.55 | 0.57 | 11.6% | 18.9% | 38.3% | 84.8% | 0.30 | 0.22 | 60.0% | `band=0.25;lambda=0.94;target_vol=0.1` (33.3%) |
| keltner_breakout | MSTR | 22 | 19 | 0.55 | 0.45 | 14.9% | 11.6% | 73.2% | 89.3% | 0.20 | 0.13 | 31.8% | `atr_n=10;ema_n=40;mult=3` (22.7%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.53 | 0.55 | 13.2% | 17.9% | 53.7% | 89.3% | 0.25 | 0.20 | 50.0% | `delta=0.4;dte=30` (25.0%) |
| donchian | MSTR | 22 | 91 | 0.52 | 0.45 | 8.7% | 11.6% | 47.5% | 89.3% | 0.18 | 0.13 | 40.9% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| keltner_breakout | SMCI | 15 | 19 | 0.48 | 0.57 | 12.1% | 18.9% | 60.2% | 84.8% | 0.20 | 0.22 | 46.7% | `atr_n=20;ema_n=10;mult=3` (33.3%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| low_vol_stocks | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 10 | 0.88 | 0.44 | 43.4% | 14.4% | 50.5% | 48.3% | `top_frac=0.2;window=60` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.77 | 0.74 | 42.0% | 36.2% | 71.0% | 76.4% | `lookback_months=3;top_n=2` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.77 | 0.74 | 32.8% | 36.2% | 56.5% | 76.4% | `lookback_months=12` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.8% | 36.2% | 70.8% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.61 | 0.64 | 22.4% | 19.6% | 75.6% | 53.1% | `lookback_months=6` |
| high52_momentum | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 7 | 0.58 | 0.44 | 23.0% | 14.4% | 47.3% | 48.3% | `top_frac=0.4;window=252` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.25 | 0.44 | 7.0% | 14.4% | 44.3% | 48.3% | `lookback_months=9` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| st_reversal | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 49 | 0.08 | 0.44 | -13.5% | 14.4% | 84.6% | 48.3% | `hold=21;lookback=5;top_frac=0.1;trend_filter=0` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 17 | -0.03 | 0.44 | -17.4% | 14.4% | 73.3% | 48.3% | `default` |
| xs_momentum | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 19 | -0.20 | 0.44 | -23.3% | 14.4% | 77.6% | 48.3% | `lookback_months=6;skip_months=0;top_frac=0.3` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 9 | 0.77 | 0.57 | 0.77 | 24.5% | 17.9% | 26.3% | 64.3% | 5/9 | 7/9 | 4/9 |
| 2 | wheel † | 9 | 0.63 | 0.57 | 0.82 | 22.0% | 17.9% | 47.5% | 64.3% | 3/9 | 5/9 | 3/9 |
| 3 | sell_in_may | 10 | 0.41 | 0.57 | 0.47 | 11.6% | 15.3% | 75.3% | 69.6% | 1/10 | 3/10 | 6/10 |
| 4 | vol_target | 10 | 0.41 | 0.57 | 0.45 | 7.9% | 15.3% | 19.1% | 69.6% | 1/10 | 8/10 | 5/10 |
| 5 | golden_cross | 10 | 0.38 | 0.57 | 0.34 | 8.7% | 15.3% | 68.9% | 69.6% | 0/10 | 2/10 | 6/10 |
| 6 | keltner_breakout | 10 | 0.35 | 0.57 | 0.37 | 9.3% | 15.3% | 38.8% | 69.6% | 2/10 | 4/10 | 6/10 |
| 7 | trend_ensemble | 10 | 0.32 | 0.57 | 0.35 | 7.1% | 15.3% | 33.2% | 69.6% | 1/10 | 3/10 | 4/10 |
| 8 | protective_put † | 9 | 0.32 | 0.57 | 0.15 | 8.8% | 17.9% | 37.2% | 64.3% | 0/9 | 3/9 | 6/9 |
| 9 | macd | 10 | 0.29 | 0.57 | 0.54 | 5.6% | 15.3% | 61.1% | 69.6% | 3/10 | 3/10 | 4/10 |
| 10 | covered_call † | 9 | 0.26 | 0.57 | 0.36 | 8.0% | 17.9% | 23.5% | 64.3% | 1/9 | 3/9 | 3/9 |
| 11 | kama_trend | 10 | 0.26 | 0.57 | 0.26 | 3.6% | 15.3% | 67.3% | 69.6% | 1/10 | 2/10 | 4/10 |
| 12 | donchian | 10 | 0.25 | 0.57 | 0.28 | 6.1% | 15.3% | 13.8% | 69.6% | 2/10 | 6/10 | 4/10 |
| 13 | double_sevens | 10 | 0.10 | 0.57 | 0.36 | -2.3% | 15.3% | 52.0% | 69.6% | 0/10 | 2/10 | 4/10 |
| 14 | bollinger | 10 | 0.03 | 0.57 | -0.25 | 4.1% | 15.3% | 28.5% | 69.6% | 0/10 | 2/10 | 5/10 |
| 15 | leaps_trend_call † | 9 | 0.02 | 0.57 | -0.24 | -12.8% | 17.9% | 75.6% | 64.3% | 0/9 | 0/9 | 3/9 |
| 16 | turn_of_month | 10 | -0.00 | 0.57 | 0.00 | -9.8% | 15.3% | 74.7% | 69.6% | 0/10 | 0/10 | 4/10 |
| 17 | rsi2 | 10 | -0.11 | 0.57 | 0.23 | -0.2% | 15.3% | 41.6% | 69.6% | 0/10 | 3/10 | 2/10 |
| 18 | ibs_reversion | 10 | -0.20 | 0.57 | 0.10 | -7.6% | 15.3% | 55.7% | 69.6% | 0/10 | 1/10 | 4/10 |
| 19 | pmcc † | 9 | -0.29 | 0.57 | -1.08 | 2.0% | 17.9% | 9.9% | 64.3% | 0/9 | 4/9 | 7/9 |
| 20 | long_straddle † | 9 | -0.32 | 0.57 | -0.24 | 1.8% | 17.9% | 5.1% | 64.3% | 0/9 | 6/9 | 5/9 |
| 21 | jade_lizard † | 9 | -0.32 | 0.57 | -0.40 | -6.2% | 17.9% | 34.9% | 64.3% | 0/9 | 1/9 | 6/9 |
| 22 | collar † | 9 | -0.34 | 0.57 | 0.02 | 0.7% | 17.9% | 21.0% | 64.3% | 0/9 | 2/9 | 3/9 |
| 23 | momentum_calls † | 9 | -0.65 | 0.57 | -0.65 | -28.2% | 17.9% | 77.0% | 64.3% | 0/9 | 0/9 | 0/9 |
| 24 | call_debit_spread † | 9 | -0.87 | 0.57 | -1.51 | -5.7% | 17.9% | 24.3% | 64.3% | 0/9 | 0/9 | 7/9 |
| 25 | vol_regime_spreads † | 9 | -1.05 | 0.57 | -3.26 | -4.8% | 17.9% | 21.4% | 64.3% | 0/9 | 0/9 | 8/9 |
| 26 | bull_put_spread † | 9 | -1.05 | 0.57 | -1.82 | 1.7% | 17.9% | 5.4% | 64.3% | 0/9 | 4/9 | 4/9 |
| 27 | calendar_spread † | 9 | -1.06 | 0.57 | -2.44 | -0.5% | 17.9% | 14.5% | 64.3% | 0/9 | 3/9 | 9/9 |
| 28 | breakdown_puts † | 9 | -1.64 | 0.57 | -1.64 | -38.9% | 17.9% | 84.5% | 64.3% | 0/9 | 0/9 | 0/9 |
| 29 | trend_put_spread † | 9 | -1.91 | 0.57 | -3.97 | -2.6% | 17.9% | 21.0% | 64.3% | 0/9 | 0/9 | 9/9 |
| 30 | call_butterfly † | 9 | -1.92 | 0.57 | -2.59 | -25.8% | 17.9% | 63.1% | 64.3% | 0/9 | 0/9 | 8/9 |
| 31 | iron_condor † | 9 | -1.96 | 0.57 | -2.18 | -0.8% | 17.9% | 9.5% | 64.3% | 0/9 | 2/9 | 6/9 |
| 32 | broken_wing_butterfly † | 9 | -2.01 | 0.57 | -3.48 | -14.7% | 17.9% | 44.4% | 64.3% | 0/9 | 0/9 | 9/9 |
| 33 | iron_fly † | 9 | -2.03 | 0.57 | -0.82 | -16.0% | 17.9% | 46.3% | 64.3% | 0/9 | 0/9 | 2/9 |
| 34 | filtered_iron_condor † | 9 | -2.31 | 0.57 | -3.63 | -4.6% | 17.9% | 23.5% | 64.3% | 0/9 | 0/9 | 7/9 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| macd | MSTR | 22 | 55 | 0.75 | 0.45 | 28.2% | 11.6% | 63.2% | 89.3% | 0.45 | 0.13 | 50.0% | `fast=8;signal=9;slow=35;trend_filter=0` (22.7%) |
| macd | MARA | 10 | 55 | 0.63 | 0.57 | 26.4% | -5.3% | 75.6% | 98.5% | 0.35 | -0.05 | 70.0% | `fast=8;signal=7;slow=21;trend_filter=1` (20.0%) |
| sell_in_may | SMCI | 15 | 10 | 0.57 | 0.57 | 19.5% | 18.9% | 74.4% | 84.8% | 0.26 | 0.22 | 46.7% | `end_month=5;start_month=11` (33.3%) |
| keltner_breakout | MSTR | 22 | 19 | 0.54 | 0.45 | 14.1% | 11.6% | 63.0% | 89.3% | 0.22 | 0.13 | 36.4% | `atr_n=10;ema_n=20;mult=3` (22.7%) |
| cash_secured_put † | MSTR | 12 | 21 | 0.50 | 0.55 | 12.9% | 17.9% | 68.0% | 89.3% | 0.19 | 0.20 | 50.0% | `delta=0.25;dte=30` (25.0%) |
| kama_trend | MARA | 10 | 25 | 0.49 | 0.57 | 6.2% | -5.3% | 93.1% | 98.5% | 0.07 | -0.05 | 60.0% | `band=0.005;er_n=20;fast=2;slow=30` (40.0%) |
| donchian | MSTR | 22 | 91 | 0.49 | 0.45 | 8.1% | 11.6% | 47.5% | 89.3% | 0.17 | 0.13 | 45.5% | `atr_n=10;entry=20;exit=10;stop_atr=2` (13.6%) |
| golden_cross | SMCI | 15 | 21 | 0.46 | 0.57 | 13.5% | 18.9% | 79.7% | 84.8% | 0.17 | 0.22 | 26.7% | `fast=10;slow=100` (13.3%) |
| golden_cross | MARA | 10 | 21 | 0.46 | 0.57 | 3.9% | -5.3% | 96.1% | 98.5% | 0.04 | -0.05 | 40.0% | `fast=20;slow=100` (30.0%) |
| keltner_breakout | SMCI | 15 | 19 | 0.45 | 0.57 | 11.2% | 18.9% | 58.6% | 84.8% | 0.19 | 0.22 | 46.7% | `atr_n=20;ema_n=10;mult=3` (26.7%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | all | PLTR MSTR AGG | 4 | 4 | 1.12 | 1.23 | 80.8% | 61.5% | 48.5% | 45.3% | `lookback_months=6` |
| low_vol_stocks | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 10 | 0.88 | 0.44 | 43.4% | 14.4% | 50.5% | 48.3% | `top_frac=0.2;window=60` |
| faber_gtaa | core | MSTR SMCI MARA | 10 | 5 | 0.79 | 0.74 | 34.7% | 36.2% | 56.5% | 76.4% | `lookback_months=6` |
| risk_parity | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 34.9% | 36.2% | 70.5% | 76.4% | `vol_window=20` |
| tsmom | core | MSTR SMCI MARA | 10 | 5 | 0.75 | 0.74 | 35.0% | 36.2% | 68.1% | 76.4% | `lookback_months=3` |
| equal_weight | core | MSTR SMCI MARA | 10 | 1 | 0.74 | 0.74 | 36.2% | 36.2% | 76.4% | 76.4% | `default` |
| dual_momentum | core | MSTR SMCI AGG | 15 | 4 | 0.67 | 0.64 | 26.3% | 19.6% | 68.9% | 53.1% | `lookback_months=6` |
| sector_rotation | core | MSTR SMCI MARA | 10 | 13 | 0.65 | 0.74 | 28.6% | 36.2% | 87.8% | 76.4% | `lookback_months=3;top_n=2` |
| high52_momentum | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 7 | 0.58 | 0.44 | 23.0% | 14.4% | 47.3% | 48.3% | `top_frac=0.4;window=252` |
| risk_parity | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.52 | 0.44 | 19.3% | 14.4% | 46.6% | 48.3% | `vol_window=126` |
| st_reversal | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 49 | 0.45 | 0.44 | 8.3% | 14.4% | 84.6% | 48.3% | `hold=21;lookback=5;top_frac=0.1;trend_filter=0` |
| equal_weight | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 1 | 0.44 | 0.44 | 14.4% | 14.4% | 48.3% | 48.3% | `default` |
| sector_rotation | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 17 | 0.42 | 0.44 | 8.3% | 14.4% | 73.3% | 48.3% | `default` |
| faber_gtaa | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.23 | 0.44 | 6.7% | 14.4% | 38.0% | 48.3% | `default` |
| tsmom | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 5 | 0.10 | 0.44 | 1.7% | 14.4% | 47.9% | 48.3% | `default` |
| xs_momentum | all | COIN MSTR PLTR SMCI MARA RIOT SOFI RIVN UPST AFRM | 3 | 19 | -0.02 | 0.44 | -16.5% | 14.4% | 78.1% | 48.3% | `lookback_months=6;skip_months=0;top_frac=0.3` |

