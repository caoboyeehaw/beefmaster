### custom

Symbols: IWM, IJR, VB, IWN, IWO, SCHA, MDY, IJH, DIA, SPY, QQQ, XLU, XLP, XLV, XLF, XLE, XLI, XLB, XLK, KRE, XRT, XBI, EEM, EFA, FXI, EWZ, GLD, SLV, TLT, HYG

#### Strategies by median out-of-sample result (selected on sharpe)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | collar † | 30 | 0.06 | 0.42 | 0.13 | 2.0% | 9.2% | 36.8% | 55.1% | 0/30 | 0/30 | 11/30 |
| 2 | jade_lizard † | 30 | 0.01 | 0.42 | -0.20 | 1.4% | 9.2% | 36.9% | 55.1% | 3/30 | 4/30 | 28/30 |
| 3 | bull_put_spread † | 30 | -0.52 | 0.42 | -0.80 | 0.7% | 9.2% | 7.0% | 55.1% | 0/30 | 12/30 | 23/30 |
| 4 | calendar_spread † | 30 | -0.64 | 0.42 | -1.80 | -0.9% | 9.2% | 35.9% | 55.1% | 0/30 | 2/30 | 30/30 |
| 5 | iron_condor † | 30 | -0.83 | 0.42 | -1.98 | -0.1% | 9.2% | 16.9% | 55.1% | 0/30 | 2/30 | 30/30 |
| 6 | filtered_iron_condor † | 30 | -1.06 | 0.42 | -2.07 | 0.0% | 9.2% | 18.3% | 55.1% | 1/30 | 2/30 | 23/30 |

#### Best strategy/symbol pairs (selected on sharpe, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| jade_lizard † | TLT | 19 | 145 | 0.84 | 0.16 | 5.0% | 2.8% | 9.1% | 48.4% | 0.55 | 0.06 | 47.4% | `call_delta=0.3;delta=0.15;dte=30;profit_take=0.75;trend=0;width_pct=0.02` (15.8%) |
| jade_lizard † | GLD | 17 | 145 | 0.82 | 0.36 | 5.1% | 6.4% | 9.1% | 45.6% | 0.57 | 0.14 | 47.1% | `call_delta=0.3;delta=0.25;dte=30;profit_take=0.5;trend=100;width_pct=0.02` (17.6%) |
| filtered_iron_condor † | SPY | 22 | 217 | 0.78 | 0.53 | 2.6% | 10.5% | 4.7% | 55.2% | 0.56 | 0.19 | 18.2% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.08` (18.2%) |
| collar † | XLK | 10 | 55 | 0.65 | 0.80 | 11.5% | 21.8% | 22.9% | 33.6% | 0.50 | 0.65 | 20.0% | `call_dte=30;call_pct=1.05;put_dte=60;put_pct=0.95` (30.0%) |
| jade_lizard † | XBI | 16 | 145 | 0.56 | 0.52 | 7.9% | 13.9% | 20.9% | 63.9% | 0.38 | 0.22 | 37.5% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=0;width_pct=0.02` (25.0%) |
| collar † | QQQ | 22 | 55 | 0.40 | 0.65 | 6.1% | 14.5% | 29.8% | 53.4% | 0.20 | 0.27 | 13.6% | `call_dte=14;call_pct=1.05;put_dte=90;put_pct=0.9` (13.6%) |
| jade_lizard † | MDY | 22 | 145 | 0.38 | 0.44 | 4.0% | 9.4% | 23.6% | 55.3% | 0.17 | 0.17 | 40.9% | `call_delta=0.15;delta=0.15;dte=30;profit_take=0.75;trend=100;width_pct=0.02` (13.6%) |
| collar † | DIA | 22 | 55 | 0.35 | 0.51 | 5.0% | 9.7% | 28.9% | 51.9% | 0.17 | 0.19 | 9.1% | `call_dte=45;call_pct=1.05;put_dte=90;put_pct=0.9` (13.6%) |
| collar † | XLV | 22 | 55 | 0.31 | 0.58 | 4.7% | 10.5% | 28.2% | 39.2% | 0.17 | 0.27 | 13.6% | `call_dte=45;call_pct=1.03;put_dte=60;put_pct=0.97` (13.6%) |
| jade_lizard † | XRT | 14 | 145 | 0.28 | 0.38 | 4.1% | 8.5% | 29.6% | 47.0% | 0.14 | 0.18 | 57.1% | `call_delta=0.3;delta=0.35;dte=45;profit_take=0.5;trend=100;width_pct=0.02` (21.4%) |

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|

#### Strategies by median out-of-sample result (selected on calmar)

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | collar † | 30 | 0.04 | 0.42 | 0.13 | 1.4% | 9.2% | 34.9% | 55.1% | 0/30 | 1/30 | 6/30 |
| 2 | jade_lizard † | 30 | -0.02 | 0.42 | -0.20 | 0.9% | 9.2% | 33.6% | 55.1% | 3/30 | 4/30 | 24/30 |
| 3 | bull_put_spread † | 30 | -0.52 | 0.42 | -0.80 | 0.8% | 9.2% | 6.9% | 55.1% | 0/30 | 14/30 | 21/30 |
| 4 | calendar_spread † | 30 | -0.62 | 0.42 | -1.80 | -0.8% | 9.2% | 33.4% | 55.1% | 0/30 | 2/30 | 30/30 |
| 5 | iron_condor † | 30 | -0.94 | 0.42 | -1.98 | -0.0% | 9.2% | 14.2% | 55.1% | 0/30 | 2/30 | 29/30 |
| 6 | filtered_iron_condor † | 30 | -1.17 | 0.42 | -2.07 | -0.0% | 9.2% | 17.9% | 55.1% | 0/30 | 3/30 | 24/30 |

#### Best strategy/symbol pairs (selected on calmar, at least 5 folds)

| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| jade_lizard † | TLT | 19 | 145 | 0.75 | 0.16 | 5.0% | 2.8% | 10.0% | 48.4% | 0.50 | 0.06 | 47.4% | `call_delta=0.3;delta=0.15;dte=14;profit_take=0.75;trend=0;width_pct=0.04` (15.8%) |
| collar † | XLK | 10 | 55 | 0.70 | 0.80 | 11.0% | 21.8% | 23.0% | 33.6% | 0.48 | 0.65 | 20.0% | `call_dte=14;call_pct=1.05;put_dte=60;put_pct=0.95` (30.0%) |
| collar † | QQQ | 22 | 55 | 0.52 | 0.65 | 7.4% | 14.5% | 23.9% | 53.4% | 0.31 | 0.27 | 9.1% | `call_dte=14;call_pct=1.05;put_dte=90;put_pct=0.9` (9.1%) |
| jade_lizard † | GLD | 17 | 145 | 0.44 | 0.36 | 4.1% | 6.4% | 14.9% | 45.6% | 0.27 | 0.14 | 47.1% | `call_delta=0.3;delta=0.15;dte=14;profit_take=0.75;trend=0;width_pct=0.02` (11.8%) |
| filtered_iron_condor † | SPY | 22 | 217 | 0.39 | 0.53 | 2.4% | 10.5% | 8.0% | 55.2% | 0.30 | 0.19 | 22.7% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.05` (18.2%) |
| collar † | SPY | 22 | 55 | 0.38 | 0.53 | 5.0% | 10.5% | 30.9% | 55.2% | 0.16 | 0.19 | 9.1% | `call_dte=45;call_pct=1.03;put_dte=60;put_pct=0.97` (13.6%) |
| jade_lizard † | IWO | 21 | 145 | 0.36 | 0.40 | 4.3% | 9.0% | 19.0% | 57.6% | 0.22 | 0.16 | 38.1% | `call_delta=0.15;delta=0.25;dte=45;profit_take=0.75;trend=100;width_pct=0.02` (9.5%) |
| jade_lizard † | XBI | 16 | 145 | 0.36 | 0.52 | 5.1% | 13.9% | 27.3% | 63.9% | 0.19 | 0.22 | 37.5% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=0;width_pct=0.02` (18.8%) |
| collar † | DIA | 22 | 55 | 0.34 | 0.51 | 4.8% | 9.7% | 27.3% | 51.9% | 0.18 | 0.19 | 9.1% | `call_dte=45;call_pct=1.03;put_dte=60;put_pct=0.97` (22.7%) |
| collar † | XLP | 17 | 55 | 0.31 | 0.70 | 4.2% | 10.5% | 25.9% | 24.5% | 0.16 | 0.43 | 0.0% | `call_dte=14;call_pct=1.1;put_dte=60;put_pct=0.9` (11.8%) |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|

