### biotech

Symbols: XBI, IBB, MRNA, VRTX, REGN, BIIB, CRSP, NVAX, SRPT, BNTX

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 10 | 0.60 | 0.40 | 0.61 | 9.1% | 7.9% | 31.7% | 67.7% | 6/10 | 9/10 | 6/10 |
| 2 | covered_call † | 10 | 0.39 | 0.40 | 0.33 | 6.2% | 7.9% | 42.7% | 67.7% | 3/10 | 7/10 | 5/10 |
| 3 | vol_target | 10 | 0.34 | 0.40 | 0.37 | 7.5% | 7.9% | 38.5% | 67.7% | 3/10 | 6/10 | 3/10 |
| 4 | golden_cross | 10 | 0.24 | 0.40 | 0.29 | 3.8% | 7.9% | 70.9% | 67.7% | 1/10 | 3/10 | 4/10 |
| 5 | turn_of_month | 10 | 0.24 | 0.40 | 0.22 | 3.9% | 7.9% | 52.6% | 67.7% | 1/10 | 3/10 | 6/10 |
| 6 | macd | 10 | 0.23 | 0.40 | 0.20 | 2.9% | 7.9% | 62.8% | 67.7% | 2/10 | 3/10 | 6/10 |
| 7 | rsi2 | 10 | 0.13 | 0.40 | 0.30 | 2.7% | 7.9% | 29.0% | 67.7% | 0/10 | 5/10 | 2/10 |
| 8 | sell_in_may | 10 | 0.12 | 0.40 | 0.19 | -4.4% | 7.9% | 69.5% | 67.7% | 0/10 | 0/10 | 2/10 |
| 9 | protective_put † | 10 | 0.11 | 0.40 | 0.13 | 1.6% | 7.9% | 53.8% | 67.7% | 0/10 | 2/10 | 6/10 |
| 10 | donchian | 10 | 0.09 | 0.40 | 0.14 | 2.1% | 7.9% | 22.3% | 67.7% | 0/10 | 6/10 | 3/10 |
| 11 | collar † | 10 | 0.09 | 0.40 | 0.11 | 2.1% | 7.9% | 42.9% | 67.7% | 0/10 | 2/10 | 6/10 |
| 12 | bollinger | 10 | 0.08 | 0.40 | 0.04 | 2.0% | 7.9% | 24.8% | 67.7% | 0/10 | 4/10 | 6/10 |
| 13 | long_straddle † | 10 | 0.01 | 0.40 | 0.01 | 2.3% | 7.9% | 9.2% | 67.7% | 0/10 | 8/10 | 6/10 |
| 14 | bull_put_spread † | 10 | -0.77 | 0.40 | -2.72 | 0.8% | 7.9% | 8.4% | 67.7% | 0/10 | 3/10 | 9/10 |
| 15 | iron_condor † | 10 | -0.87 | 0.40 | -2.49 | 0.1% | 7.9% | 14.4% | 67.7% | 0/10 | 3/10 | 10/10 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | IBB | 21 | 21 | 1.16 | 0.49 | 8.5% | 11.0% | 14.7% | 39.8% | 0.58 | 0.28 | 42.9% | `delta=0.15;dte=30` (33.3%) |
| cash_secured_put † | VRTX | 22 | 21 | 0.94 | 0.58 | 13.3% | 19.8% | 23.0% | 67.7% | 0.58 | 0.29 | 40.9% | `delta=0.15;dte=14` (40.9%) |
| vol_target | REGN | 22 | 37 | 0.71 | 0.67 | 14.5% | 24.3% | 30.0% | 59.7% | 0.48 | 0.41 | 27.3% | `band=0.25;lambda=0.9;target_vol=0.1` (13.6%) |
| macd | REGN | 22 | 55 | 0.65 | 0.67 | 18.0% | 24.3% | 44.9% | 59.7% | 0.40 | 0.41 | 36.4% | `fast=8;signal=9;slow=21;trend_filter=0` (13.6%) |
| cash_secured_put † | XBI | 16 | 21 | 0.64 | 0.52 | 7.6% | 13.9% | 18.6% | 63.9% | 0.41 | 0.22 | 37.5% | `delta=0.15;dte=14` (37.5%) |
| cash_secured_put † | CRSP | 5 | 21 | 0.63 | 0.02 | 12.0% | -12.2% | 14.5% | 67.7% | 0.83 | -0.18 | 60.0% | `delta=0.15;dte=45` (60.0%) |
| cash_secured_put † | REGN | 22 | 21 | 0.56 | 0.67 | 9.7% | 24.3% | 44.9% | 59.7% | 0.21 | 0.41 | 31.8% | `delta=0.15;dte=14` (22.7%) |
| cash_secured_put † | BIIB | 22 | 21 | 0.54 | 0.33 | 9.7% | 7.1% | 41.2% | 76.2% | 0.24 | 0.09 | 59.1% | `delta=0.15;dte=14` (31.8%) |
| covered_call † | VRTX | 22 | 21 | 0.51 | 0.58 | 10.9% | 19.8% | 55.1% | 67.7% | 0.20 | 0.29 | 45.5% | `delta=0.7;dte=60` (31.8%) |
| covered_call † | IBB | 21 | 21 | 0.51 | 0.49 | 7.1% | 11.0% | 25.1% | 39.8% | 0.28 | 0.28 | 47.6% | `delta=0.7;dte=30` (19.0%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| risk_parity | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.73 | 0.71 | 19.8% | 22.2% | 42.4% | 46.5% | `default` |
| equal_weight | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 1 | 0.71 | 0.71 | 22.2% | 22.2% | 46.5% | 46.5% | `default` |
| dual_momentum | core | XBI REGN AGG | 16 | 4 | 0.60 | 0.72 | 16.8% | 15.2% | 45.6% | 31.0% | `default` |
| tsmom | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.55 | 0.71 | 13.0% | 22.2% | 46.9% | 46.5% | `lookback_months=6` |
| faber_gtaa | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.54 | 0.71 | 12.3% | 22.2% | 38.6% | 46.5% | `lookback_months=12` |
| risk_parity | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.49 | 0.46 | 15.3% | 15.6% | 38.3% | 46.2% | `vol_window=20` |
| equal_weight | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 1 | 0.46 | 0.46 | 15.6% | 15.6% | 46.2% | 46.2% | `default` |
| dual_momentum | all | MRNA XBI AGG | 4 | 4 | 0.44 | 0.43 | 20.9% | 16.2% | 66.8% | 49.3% | `default` |
| tsmom | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.42 | 0.46 | 11.7% | 15.6% | 14.5% | 46.2% | `lookback_months=3` |
| sector_rotation | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 17 | 0.37 | 0.46 | 9.0% | 15.6% | 58.5% | 46.2% | `lookback_months=3;top_n=2` |
| faber_gtaa | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.31 | 0.46 | 9.0% | 15.6% | 19.5% | 46.2% | `lookback_months=12` |
| sector_rotation | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 17 | 0.30 | 0.71 | 0.2% | 22.2% | 94.4% | 46.5% | `lookback_months=3;top_n=1` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 10 | 0.62 | 0.40 | 0.61 | 9.7% | 7.9% | 32.8% | 67.7% | 6/10 | 8/10 | 6/10 |
| 2 | vol_target | 10 | 0.30 | 0.40 | 0.37 | 5.8% | 7.9% | 33.9% | 67.7% | 2/10 | 7/10 | 1/10 |
| 3 | turn_of_month | 10 | 0.24 | 0.40 | 0.22 | 3.7% | 7.9% | 52.6% | 67.7% | 1/10 | 6/10 | 6/10 |
| 4 | covered_call † | 10 | 0.24 | 0.40 | 0.33 | 5.3% | 7.9% | 42.5% | 67.7% | 2/10 | 6/10 | 4/10 |
| 5 | golden_cross | 10 | 0.22 | 0.40 | 0.29 | 3.2% | 7.9% | 70.6% | 67.7% | 1/10 | 2/10 | 3/10 |
| 6 | rsi2 | 10 | 0.20 | 0.40 | 0.30 | 3.6% | 7.9% | 33.6% | 67.7% | 1/10 | 4/10 | 3/10 |
| 7 | protective_put † | 10 | 0.15 | 0.40 | 0.13 | 2.4% | 7.9% | 51.9% | 67.7% | 0/10 | 2/10 | 6/10 |
| 8 | macd | 10 | 0.14 | 0.40 | 0.20 | 2.3% | 7.9% | 56.9% | 67.7% | 2/10 | 3/10 | 5/10 |
| 9 | sell_in_may | 10 | 0.11 | 0.40 | 0.19 | -3.6% | 7.9% | 69.5% | 67.7% | 0/10 | 0/10 | 2/10 |
| 10 | donchian | 10 | 0.09 | 0.40 | 0.14 | 2.2% | 7.9% | 21.0% | 67.7% | 0/10 | 5/10 | 4/10 |
| 11 | bollinger | 10 | 0.08 | 0.40 | 0.04 | 2.1% | 7.9% | 24.9% | 67.7% | 0/10 | 5/10 | 6/10 |
| 12 | collar † | 10 | 0.07 | 0.40 | 0.11 | 1.8% | 7.9% | 40.0% | 67.7% | 0/10 | 2/10 | 3/10 |
| 13 | long_straddle † | 10 | -0.02 | 0.40 | 0.01 | 2.3% | 7.9% | 8.5% | 67.7% | 0/10 | 7/10 | 5/10 |
| 14 | bull_put_spread † | 10 | -0.74 | 0.40 | -2.72 | 0.6% | 7.9% | 10.5% | 67.7% | 0/10 | 3/10 | 9/10 |
| 15 | iron_condor † | 10 | -0.77 | 0.40 | -2.49 | 0.3% | 7.9% | 13.7% | 67.7% | 0/10 | 4/10 | 10/10 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | IBB | 21 | 21 | 1.03 | 0.49 | 8.4% | 11.0% | 14.7% | 39.8% | 0.57 | 0.28 | 42.9% | `delta=0.15;dte=45` (38.1%) |
| cash_secured_put † | VRTX | 22 | 21 | 0.74 | 0.58 | 12.0% | 19.8% | 43.9% | 67.7% | 0.27 | 0.29 | 40.9% | `delta=0.15;dte=14` (31.8%) |
| cash_secured_put † | BIIB | 22 | 21 | 0.72 | 0.33 | 11.3% | 7.1% | 25.2% | 76.2% | 0.45 | 0.09 | 59.1% | `delta=0.15;dte=14` (36.4%) |
| macd | REGN | 22 | 55 | 0.65 | 0.67 | 17.9% | 24.3% | 43.2% | 59.7% | 0.41 | 0.41 | 40.9% | `fast=8;signal=9;slow=21;trend_filter=0` (18.2%) |
| cash_secured_put † | REGN | 22 | 21 | 0.64 | 0.67 | 11.0% | 24.3% | 44.9% | 59.7% | 0.25 | 0.41 | 31.8% | `delta=0.15;dte=14` (27.3%) |
| vol_target | REGN | 22 | 37 | 0.61 | 0.67 | 11.1% | 24.3% | 36.1% | 59.7% | 0.31 | 0.41 | 22.7% | `band=0.25;lambda=0.9;target_vol=0.1` (13.6%) |
| cash_secured_put † | CRSP | 5 | 21 | 0.61 | 0.02 | 13.4% | -12.2% | 21.3% | 67.7% | 0.63 | -0.18 | 60.0% | `delta=0.15;dte=14` (40.0%) |
| cash_secured_put † | XBI | 16 | 21 | 0.57 | 0.52 | 7.3% | 13.9% | 18.6% | 63.9% | 0.39 | 0.22 | 43.8% | `delta=0.15;dte=45` (43.8%) |
| covered_call † | VRTX | 22 | 21 | 0.56 | 0.58 | 9.9% | 19.8% | 45.0% | 67.7% | 0.22 | 0.29 | 40.9% | `delta=0.7;dte=60` (31.8%) |
| covered_call † | IBB | 21 | 21 | 0.52 | 0.49 | 7.6% | 11.0% | 33.1% | 39.8% | 0.23 | 0.28 | 52.4% | `delta=0.2;dte=60` (19.0%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| risk_parity | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.74 | 0.71 | 20.4% | 22.2% | 42.5% | 46.5% | `vol_window=20` |
| equal_weight | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 1 | 0.71 | 0.71 | 22.2% | 22.2% | 46.5% | 46.5% | `default` |
| dual_momentum | core | XBI REGN AGG | 16 | 4 | 0.56 | 0.72 | 15.2% | 15.2% | 53.3% | 31.0% | `default` |
| faber_gtaa | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.54 | 0.71 | 12.2% | 22.2% | 42.2% | 46.5% | `lookback_months=8` |
| tsmom | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 5 | 0.53 | 0.71 | 12.2% | 22.2% | 46.9% | 46.5% | `lookback_months=6` |
| risk_parity | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.49 | 0.46 | 15.3% | 15.6% | 38.3% | 46.2% | `vol_window=20` |
| equal_weight | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 1 | 0.46 | 0.46 | 15.6% | 15.6% | 46.2% | 46.2% | `default` |
| dual_momentum | all | MRNA XBI AGG | 4 | 4 | 0.44 | 0.43 | 20.9% | 16.2% | 66.8% | 49.3% | `default` |
| faber_gtaa | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.31 | 0.46 | 9.0% | 15.6% | 19.5% | 46.2% | `lookback_months=12` |
| sector_rotation | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 17 | 0.16 | 0.46 | -1.0% | 15.6% | 56.1% | 46.2% | `lookback_months=3;top_n=2` |
| tsmom | all | XBI IBB MRNA VRTX REGN BIIB CRSP NVAX SRPT BNTX | 3 | 5 | 0.15 | 0.46 | 5.5% | 15.6% | 21.1% | 46.2% | `lookback_months=3` |
| sector_rotation | core | XBI IBB VRTX REGN BIIB NVAX SRPT | 16 | 17 | 0.14 | 0.71 | -8.9% | 22.2% | 95.9% | 46.5% | `lookback_months=3;top_n=1` |

