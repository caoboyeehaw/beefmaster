### index

Symbols: SPY, QQQ, IWM, DIA

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 4 | 0.93 | 0.52 | 0.62 | 9.7% | 10.1% | 26.4% | 54.3% | 4/4 | 4/4 | 4/4 |
| 2 | vol_target | 4 | 0.59 | 0.52 | 0.61 | 8.3% | 10.1% | 28.4% | 54.3% | 2/4 | 4/4 | 1/4 |
| 3 | golden_cross | 4 | 0.48 | 0.52 | 0.50 | 7.5% | 10.1% | 31.7% | 54.3% | 1/4 | 3/4 | 2/4 |
| 4 | rsi2 | 4 | 0.48 | 0.52 | 0.36 | 4.9% | 10.1% | 10.8% | 54.3% | 2/4 | 3/4 | 3/4 |
| 5 | turn_of_month | 4 | 0.39 | 0.52 | 0.36 | 6.0% | 10.1% | 25.9% | 54.3% | 0/4 | 3/4 | 3/4 |
| 6 | covered_call † | 4 | 0.36 | 0.52 | 0.38 | 5.5% | 10.1% | 32.2% | 54.3% | 0/4 | 1/4 | 1/4 |
| 7 | sell_in_may | 4 | 0.32 | 0.52 | 0.40 | 5.7% | 10.1% | 51.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 8 | bollinger | 4 | 0.27 | 0.52 | 0.17 | 3.5% | 10.1% | 22.9% | 54.3% | 1/4 | 2/4 | 2/4 |
| 9 | donchian | 4 | 0.25 | 0.52 | 0.37 | 3.2% | 10.1% | 13.9% | 54.3% | 0/4 | 3/4 | 1/4 |
| 10 | macd | 4 | 0.23 | 0.52 | 0.37 | 3.6% | 10.1% | 35.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 11 | long_straddle † | 4 | 0.22 | 0.52 | 0.07 | 2.5% | 10.1% | 7.6% | 54.3% | 1/4 | 3/4 | 4/4 |
| 12 | protective_put † | 4 | 0.20 | 0.52 | 0.14 | 3.4% | 10.1% | 38.6% | 54.3% | 0/4 | 0/4 | 3/4 |
| 13 | collar † | 4 | 0.20 | 0.52 | 0.30 | 3.3% | 10.1% | 29.8% | 54.3% | 0/4 | 1/4 | 1/4 |
| 14 | bull_put_spread † | 4 | -0.30 | 0.52 | -2.60 | 1.3% | 10.1% | 7.4% | 54.3% | 0/4 | 2/4 | 4/4 |
| 15 | iron_condor † | 4 | -0.46 | 0.52 | -1.95 | 0.8% | 10.1% | 9.9% | 54.3% | 0/4 | 1/4 | 4/4 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | DIA | 22 | 21 | 1.42 | 0.51 | 10.1% | 9.7% | 23.1% | 51.9% | 0.44 | 0.19 | 45.5% | `delta=0.15;dte=14` (36.4%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.10 | 0.65 | 9.7% | 14.5% | 22.2% | 53.4% | 0.44 | 0.27 | 40.9% | `delta=0.15;dte=14` (31.8%) |
| long_straddle † | DIA | 22 | 55 | 0.88 | 0.51 | 5.3% | 9.7% | 6.3% | 51.9% | 0.84 | 0.19 | 27.3% | `close_dte=14;dte=60;profit_take=0.5;stop_mult=0.5` (27.3%) |
| cash_secured_put † | SPY | 22 | 21 | 0.77 | 0.53 | 7.7% | 10.5% | 29.8% | 55.2% | 0.26 | 0.19 | 40.9% | `delta=0.15;dte=30` (40.9%) |
| cash_secured_put † | IWM | 22 | 21 | 0.75 | 0.39 | 9.7% | 8.6% | 31.8% | 58.6% | 0.31 | 0.15 | 40.9% | `delta=0.15;dte=14` (27.3%) |
| rsi2 | SPY | 22 | 49 | 0.63 | 0.53 | 5.9% | 10.5% | 10.8% | 55.2% | 0.54 | 0.19 | 27.3% | `exit_sma=5;rsi_entry=15;trend=100` (18.2%) |
| bollinger | IWM | 22 | 73 | 0.62 | 0.39 | 5.4% | 8.6% | 13.0% | 58.6% | 0.41 | 0.15 | 50.0% | `k=1.5;max_days=10;period=10;trend=100` (13.6%) |
| vol_target | DIA | 22 | 37 | 0.61 | 0.51 | 8.4% | 9.7% | 24.7% | 51.9% | 0.34 | 0.19 | 22.7% | `band=0.1;lambda=0.94;target_vol=0.1` (13.6%) |
| vol_target | QQQ | 22 | 37 | 0.59 | 0.65 | 9.3% | 14.5% | 28.9% | 53.4% | 0.32 | 0.27 | 18.2% | `band=0.1;lambda=0.9;target_vol=0.1` (22.7%) |
| vol_target | SPY | 22 | 37 | 0.58 | 0.53 | 8.3% | 10.5% | 27.9% | 55.2% | 0.30 | 0.19 | 13.6% | `band=0.1;lambda=0.9;target_vol=0.1` (13.6%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| faber_gtaa | core | SPY QQQ IWM DIA | 22 | 5 | 0.61 | 0.55 | 8.9% | 11.2% | 18.7% | 54.1% | `default` |
| dual_momentum | core | SPY QQQ AGG | 18 | 4 | 0.60 | 0.79 | 10.9% | 11.9% | 34.0% | 25.3% | `lookback_months=6` |
| sector_rotation | core | SPY QQQ IWM DIA | 22 | 13 | 0.58 | 0.55 | 10.0% | 11.2% | 25.8% | 54.1% | `lookback_months=3;top_n=1` |
| risk_parity | core | SPY QQQ IWM DIA | 22 | 5 | 0.56 | 0.55 | 11.2% | 11.2% | 53.8% | 54.1% | `default` |
| equal_weight | core | SPY QQQ IWM DIA | 22 | 1 | 0.55 | 0.55 | 11.2% | 11.2% | 54.1% | 54.1% | `default` |
| tsmom | core | SPY QQQ IWM DIA | 22 | 5 | 0.44 | 0.55 | 7.0% | 11.2% | 38.4% | 54.1% | `lookback_months=3` |

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 4 | 1.28 | 0.52 | 0.62 | 10.7% | 10.1% | 26.4% | 54.3% | 4/4 | 4/4 | 4/4 |
| 2 | vol_target | 4 | 0.56 | 0.52 | 0.61 | 7.7% | 10.1% | 25.5% | 54.3% | 2/4 | 4/4 | 0/4 |
| 3 | rsi2 | 4 | 0.54 | 0.52 | 0.36 | 5.6% | 10.1% | 13.6% | 54.3% | 2/4 | 3/4 | 3/4 |
| 4 | golden_cross | 4 | 0.43 | 0.52 | 0.50 | 6.7% | 10.1% | 34.3% | 54.3% | 0/4 | 2/4 | 1/4 |
| 5 | covered_call † | 4 | 0.34 | 0.52 | 0.38 | 5.2% | 10.1% | 32.2% | 54.3% | 0/4 | 1/4 | 1/4 |
| 6 | sell_in_may | 4 | 0.34 | 0.52 | 0.40 | 6.2% | 10.1% | 51.0% | 54.3% | 0/4 | 0/4 | 0/4 |
| 7 | turn_of_month | 4 | 0.34 | 0.52 | 0.36 | 5.1% | 10.1% | 26.1% | 54.3% | 1/4 | 2/4 | 2/4 |
| 8 | bollinger | 4 | 0.31 | 0.52 | 0.17 | 4.0% | 10.1% | 23.1% | 54.3% | 1/4 | 2/4 | 2/4 |
| 9 | macd | 4 | 0.27 | 0.52 | 0.37 | 4.0% | 10.1% | 30.1% | 54.3% | 0/4 | 1/4 | 0/4 |
| 10 | collar † | 4 | 0.27 | 0.52 | 0.30 | 4.0% | 10.1% | 25.8% | 54.3% | 0/4 | 1/4 | 2/4 |
| 11 | donchian | 4 | 0.26 | 0.52 | 0.37 | 3.4% | 10.1% | 13.8% | 54.3% | 0/4 | 2/4 | 0/4 |
| 12 | protective_put † | 4 | 0.23 | 0.52 | 0.14 | 3.8% | 10.1% | 38.6% | 54.3% | 0/4 | 0/4 | 4/4 |
| 13 | long_straddle † | 4 | 0.16 | 0.52 | 0.07 | 2.4% | 10.1% | 8.9% | 54.3% | 1/4 | 2/4 | 3/4 |
| 14 | bull_put_spread † | 4 | -0.30 | 0.52 | -2.60 | 1.2% | 10.1% | 7.9% | 54.3% | 0/4 | 2/4 | 4/4 |
| 15 | iron_condor † | 4 | -0.48 | 0.52 | -1.95 | 0.8% | 10.1% | 12.5% | 54.3% | 0/4 | 1/4 | 4/4 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | DIA | 22 | 21 | 1.69 | 0.51 | 11.8% | 9.7% | 23.1% | 51.9% | 0.51 | 0.19 | 54.5% | `delta=0.15;dte=14` (63.6%) |
| cash_secured_put † | QQQ | 22 | 21 | 1.50 | 0.65 | 11.6% | 14.5% | 22.2% | 53.4% | 0.52 | 0.27 | 45.5% | `delta=0.15;dte=14` (59.1%) |
| cash_secured_put † | SPY | 22 | 21 | 1.07 | 0.53 | 9.8% | 10.5% | 29.8% | 55.2% | 0.33 | 0.19 | 45.5% | `delta=0.15;dte=14` (59.1%) |
| long_straddle † | DIA | 22 | 55 | 0.64 | 0.51 | 4.7% | 9.7% | 9.0% | 51.9% | 0.51 | 0.19 | 27.3% | `close_dte=7;dte=30;profit_take=0.5;stop_mult=0.8` (22.7%) |
| vol_target | QQQ | 22 | 37 | 0.63 | 0.65 | 9.7% | 14.5% | 28.4% | 53.4% | 0.34 | 0.27 | 13.6% | `band=0.1;lambda=0.9;target_vol=0.1` (22.7%) |
| cash_secured_put † | IWM | 22 | 21 | 0.62 | 0.39 | 8.3% | 8.6% | 31.7% | 58.6% | 0.26 | 0.15 | 45.5% | `delta=0.15;dte=14` (22.7%) |
| rsi2 | QQQ | 22 | 49 | 0.58 | 0.65 | 6.7% | 14.5% | 13.1% | 53.4% | 0.51 | 0.27 | 22.7% | `exit_sma=10;rsi_entry=5;trend=150` (18.2%) |
| vol_target | DIA | 22 | 37 | 0.57 | 0.51 | 7.7% | 9.7% | 22.6% | 51.9% | 0.34 | 0.19 | 22.7% | `band=0.25;lambda=0.94;target_vol=0.1` (22.7%) |
| rsi2 | SPY | 22 | 49 | 0.56 | 0.53 | 5.8% | 10.5% | 13.8% | 55.2% | 0.42 | 0.19 | 27.3% | `exit_sma=5;rsi_entry=20;trend=100` (18.2%) |
| vol_target | SPY | 22 | 37 | 0.56 | 0.53 | 7.6% | 10.5% | 22.1% | 55.2% | 0.34 | 0.19 | 13.6% | `band=0.05;lambda=0.9;target_vol=0.1` (22.7%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| dual_momentum | core | SPY QQQ AGG | 18 | 4 | 0.65 | 0.79 | 11.9% | 11.9% | 34.0% | 25.3% | `default` |
| faber_gtaa | core | SPY QQQ IWM DIA | 22 | 5 | 0.60 | 0.55 | 8.8% | 11.2% | 19.2% | 54.1% | `lookback_months=8` |
| tsmom | core | SPY QQQ IWM DIA | 22 | 5 | 0.57 | 0.55 | 8.3% | 11.2% | 18.8% | 54.1% | `lookback_months=3` |
| risk_parity | core | SPY QQQ IWM DIA | 22 | 5 | 0.56 | 0.55 | 11.3% | 11.2% | 53.8% | 54.1% | `default` |
| equal_weight | core | SPY QQQ IWM DIA | 22 | 1 | 0.55 | 0.55 | 11.2% | 11.2% | 54.1% | 54.1% | `default` |
| sector_rotation | core | SPY QQQ IWM DIA | 22 | 13 | 0.55 | 0.55 | 9.3% | 11.2% | 22.8% | 54.1% | `lookback_months=3;top_n=3` |

