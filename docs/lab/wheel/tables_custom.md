### custom

Symbols: IWM, IJR, VB, IWN, IWO, SCHA, MDY, IJH, DIA, SPY, QQQ, XLU, XLP, XLV, XLF, XLE, XLI, XLB, XLK, KRE, XRT, XBI, EEM, EFA, FXI, EWZ, GLD, SLV, TLT, HYG

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | cash_secured_put † | 30 | 0.52 | 0.42 | 0.69 | 6.5% | 9.2% | 27.8% | 55.1% | 23/30 | 23/30 | 9/30 |
| 2 | wheel † | 30 | 0.51 | 0.42 | 0.59 | 7.2% | 9.2% | 33.9% | 55.1% | 21/30 | 21/30 | 10/30 |
| 3 | covered_call † | 30 | 0.36 | 0.42 | 0.35 | 4.9% | 9.2% | 33.6% | 55.1% | 8/30 | 14/30 | 15/30 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | TLT | 19 | 21 | 2.81 | 0.16 | 8.1% | 2.8% | 3.5% | 48.4% | 2.36 | 0.06 | 52.6% | `delta=0.15;dte=14` (68.4%) |
| cash_secured_put † | GLD | 17 | 21 | 2.20 | 0.36 | 7.0% | 6.4% | 6.4% | 45.6% | 1.09 | 0.14 | 47.1% | `delta=0.15;dte=60` (58.8%) |
| wheel † | XRT | 14 | 55 | 0.95 | 0.38 | 12.9% | 8.5% | 32.6% | 47.0% | 0.40 | 0.18 | 71.4% | `above_basis=1;call_delta=0.2;dte=30;put_delta=0.15` (21.4%) |
| cash_secured_put † | FXI | 17 | 21 | 0.89 | 0.12 | 8.0% | 1.0% | 15.5% | 60.8% | 0.51 | 0.02 | 64.7% | `delta=0.15;dte=45` (52.9%) |
| wheel † | GLD | 17 | 55 | 0.89 | 0.36 | 6.5% | 6.4% | 23.3% | 45.6% | 0.28 | 0.14 | 47.1% | `above_basis=0;call_delta=0.4;dte=14;put_delta=0.15` (23.5%) |
| wheel † | XLV | 22 | 55 | 0.79 | 0.58 | 8.3% | 10.5% | 20.3% | 39.2% | 0.41 | 0.27 | 50.0% | `above_basis=0;call_delta=0.4;dte=45;put_delta=0.15` (27.3%) |
| cash_secured_put † | XLV | 22 | 21 | 0.79 | 0.58 | 6.7% | 10.5% | 17.5% | 39.2% | 0.38 | 0.27 | 45.5% | `delta=0.15;dte=45` (40.9%) |
| wheel † | IWO | 21 | 55 | 0.73 | 0.40 | 10.1% | 9.0% | 36.7% | 57.6% | 0.28 | 0.16 | 52.4% | `above_basis=1;call_delta=0.3;dte=45;put_delta=0.15` (14.3%) |
| wheel † | FXI | 17 | 55 | 0.70 | 0.12 | 9.4% | 1.0% | 29.5% | 60.8% | 0.32 | 0.02 | 70.6% | `above_basis=1;call_delta=0.3;dte=45;put_delta=0.15` (17.6%) |
| cash_secured_put † | XBI | 16 | 21 | 0.70 | 0.52 | 8.5% | 13.9% | 18.4% | 63.9% | 0.46 | 0.22 | 43.8% | `delta=0.15;dte=14` (37.5%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | wheel † | 30 | 0.52 | 0.42 | 0.59 | 7.7% | 9.2% | 36.7% | 55.1% | 21/30 | 21/30 | 8/30 |
| 2 | cash_secured_put † | 30 | 0.50 | 0.42 | 0.69 | 6.0% | 9.2% | 29.9% | 55.1% | 20/30 | 21/30 | 3/30 |
| 3 | covered_call † | 30 | 0.34 | 0.42 | 0.35 | 5.2% | 9.2% | 33.5% | 55.1% | 5/30 | 13/30 | 13/30 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | TLT | 19 | 21 | 1.80 | 0.16 | 8.5% | 2.8% | 7.1% | 48.4% | 1.20 | 0.06 | 63.2% | `delta=0.15;dte=14` (42.1%) |
| cash_secured_put † | XLK | 10 | 21 | 0.87 | 0.80 | 13.3% | 21.8% | 19.9% | 33.6% | 0.67 | 0.65 | 30.0% | `delta=0.15;dte=14` (30.0%) |
| wheel † | XRT | 14 | 55 | 0.80 | 0.38 | 11.5% | 8.5% | 33.6% | 47.0% | 0.34 | 0.18 | 64.3% | `above_basis=0;call_delta=0.2;dte=45;put_delta=0.15` (21.4%) |
| wheel † | FXI | 17 | 55 | 0.79 | 0.12 | 10.3% | 1.0% | 22.8% | 60.8% | 0.45 | 0.02 | 76.5% | `above_basis=0;call_delta=0.4;dte=30;put_delta=0.15` (23.5%) |
| cash_secured_put † | XLV | 22 | 21 | 0.78 | 0.58 | 7.8% | 10.5% | 20.8% | 39.2% | 0.38 | 0.27 | 45.5% | `delta=0.15;dte=14` (13.6%) |
| cash_secured_put † | SCHA | 6 | 21 | 0.74 | 0.52 | 10.7% | 12.8% | 15.9% | 30.8% | 0.67 | 0.42 | 33.3% | `delta=0.25;dte=45` (33.3%) |
| wheel † | XLP | 17 | 55 | 0.73 | 0.70 | 6.8% | 10.5% | 17.2% | 24.5% | 0.39 | 0.43 | 23.5% | `above_basis=1;call_delta=0.4;dte=30;put_delta=0.15` (17.6%) |
| cash_secured_put † | XBI | 16 | 21 | 0.69 | 0.52 | 8.7% | 13.9% | 18.4% | 63.9% | 0.47 | 0.22 | 50.0% | `delta=0.15;dte=45` (31.2%) |
| cash_secured_put † | HYG | 15 | 21 | 0.68 | 0.37 | 4.9% | 4.4% | 15.4% | 22.0% | 0.32 | 0.20 | 60.0% | `delta=0.3;dte=30` (20.0%) |
| cash_secured_put † | FXI | 17 | 21 | 0.67 | 0.12 | 7.9% | 1.0% | 22.3% | 60.8% | 0.36 | 0.02 | 64.7% | `delta=0.15;dte=45` (29.4%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|

