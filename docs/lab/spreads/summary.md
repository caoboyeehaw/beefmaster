#### Every strategy across every symbol tested

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Median ΔSharpe | OOS Sharpe (Calmar-selected) | Default-params Sharpe | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | collar † | 30 | 0.06 | 0.42 | -0.33 | 0.04 | 0.13 | 36.8% | 55.1% | 0/30 | 0/30 | 11/30 |
| 2 | jade_lizard † | 30 | 0.01 | 0.42 | -0.40 | -0.02 | -0.20 | 36.9% | 55.1% | 3/30 | 4/30 | 28/30 |
| 3 | bull_put_spread † | 30 | -0.52 | 0.42 | -0.97 | -0.52 | -0.80 | 7.0% | 55.1% | 0/30 | 12/30 | 23/30 |
| 4 | calendar_spread † | 30 | -0.64 | 0.42 | -1.06 | -0.62 | -1.80 | 35.9% | 55.1% | 0/30 | 2/30 | 30/30 |
| 5 | iron_condor † | 30 | -0.83 | 0.42 | -1.35 | -0.94 | -1.98 | 16.9% | 55.1% | 0/30 | 2/30 | 30/30 |
| 6 | filtered_iron_condor † | 30 | -1.06 | 0.42 | -1.41 | -1.17 | -2.07 | 18.3% | 55.1% | 1/30 | 2/30 | 23/30 |

#### Pairs that pass every robustness gate (selected on sharpe)

| Strategy | Symbol | Folds | OOS trades | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Profitable folds | Beat B&H in folds | Most-chosen config (share) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| jade_lizard † | TLT | 19 | 251 | 0.84 | 0.16 | 5.0% | 2.8% | 9.1% | 48.4% | 89.5% | 47.4% | `call_delta=0.3;delta=0.15;dte=30;profit_take=0.75;trend=0;width_pct=0.02` (15.8%) |
| jade_lizard † | GLD | 17 | 204 | 0.82 | 0.36 | 5.1% | 6.4% | 9.1% | 45.6% | 94.1% | 47.1% | `call_delta=0.3;delta=0.25;dte=30;profit_take=0.5;trend=100;width_pct=0.02` (17.6%) |
| filtered_iron_condor † | SPY | 22 | 298 | 0.78 | 0.53 | 2.6% | 10.5% | 4.7% | 55.2% | 90.9% | 18.2% | `delta=0.07;dte=30;max_vol_rank=1;min_vol_rank=0;profit_take=0.75;width_pct=0.08` (18.2%) |
| jade_lizard † | XBI | 16 | 203 | 0.56 | 0.52 | 7.9% | 13.9% | 20.9% | 63.9% | 87.5% | 37.5% | `call_delta=0.15;delta=0.35;dte=45;profit_take=0.75;trend=0;width_pct=0.02` (25.0%) |
