#### Every strategy across every symbol tested

| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Median ΔSharpe | OOS Sharpe (Calmar-selected) | Default-params Sharpe | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | wheel † | 30 | 0.51 | 0.42 | +0.14 | 0.52 | 0.59 | 33.9% | 55.1% | 21/30 | 21/30 | 10/30 |
| 2 | cash_secured_put † | 30 | 0.52 | 0.42 | +0.12 | 0.50 | 0.69 | 27.8% | 55.1% | 23/30 | 23/30 | 9/30 |
| 3 | covered_call † | 30 | 0.36 | 0.42 | -0.07 | 0.34 | 0.35 | 33.6% | 55.1% | 8/30 | 14/30 | 15/30 |

#### Pairs that pass every robustness gate (selected on sharpe)

| Strategy | Symbol | Folds | OOS trades | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Profitable folds | Beat B&H in folds | Most-chosen config (share) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cash_secured_put † | TLT | 19 | 279 | 2.81 | 0.16 | 8.1% | 2.8% | 3.5% | 48.4% | 100.0% | 52.6% | `delta=0.15;dte=14` (68.4%) |
| cash_secured_put † | GLD | 17 | 140 | 2.20 | 0.36 | 7.0% | 6.4% | 6.4% | 45.6% | 100.0% | 47.1% | `delta=0.15;dte=60` (58.8%) |
| cash_secured_put † | FXI | 17 | 156 | 0.89 | 0.12 | 8.0% | 1.0% | 15.5% | 60.8% | 94.1% | 64.7% | `delta=0.15;dte=45` (52.9%) |
| wheel † | FXI | 17 | 169 | 0.70 | 0.12 | 9.4% | 1.0% | 29.5% | 60.8% | 82.4% | 70.6% | `above_basis=1;call_delta=0.3;dte=45;put_delta=0.15` (17.6%) |
| wheel † | XRT | 14 | 142 | 0.95 | 0.38 | 12.9% | 8.5% | 32.6% | 47.0% | 100.0% | 71.4% | `above_basis=1;call_delta=0.2;dte=30;put_delta=0.15` (21.4%) |
| wheel † | GLD | 17 | 228 | 0.89 | 0.36 | 6.5% | 6.4% | 23.3% | 45.6% | 94.1% | 47.1% | `above_basis=0;call_delta=0.4;dte=14;put_delta=0.15` (23.5%) |
| covered_call † | TLT | 19 | 242 | 0.65 | 0.16 | 4.6% | 2.8% | 12.3% | 48.4% | 78.9% | 52.6% | `delta=0.7;dte=14` (47.4%) |
| cash_secured_put † | EEM | 19 | 202 | 0.63 | 0.19 | 7.8% | 3.0% | 27.7% | 64.3% | 94.7% | 52.6% | `default` (26.3%) |
| wheel † | IWO | 21 | 241 | 0.73 | 0.40 | 10.1% | 9.0% | 36.7% | 57.6% | 90.5% | 52.4% | `above_basis=1;call_delta=0.3;dte=45;put_delta=0.15` (14.3%) |
| wheel † | TLT | 19 | 229 | 0.44 | 0.16 | 4.1% | 2.8% | 26.1% | 48.4% | 73.7% | 52.6% | `above_basis=0;call_delta=0.4;dte=45;put_delta=0.15` (31.6%) |
| wheel † | EEM | 19 | 199 | 0.44 | 0.19 | 8.1% | 3.0% | 47.4% | 64.3% | 89.5% | 68.4% | `default` (15.8%) |
| covered_call † | FXI | 17 | 124 | 0.35 | 0.12 | 3.8% | 1.0% | 16.5% | 60.8% | 82.4% | 41.2% | `delta=0.7;dte=60` (58.8%) |
| cash_secured_put † | XLU | 9 | 69 | 0.60 | 0.37 | 7.9% | 8.3% | 28.7% | 36.1% | 100.0% | 66.7% | `delta=0.15;dte=45` (33.3%) |
| cash_secured_put † | SLV | 16 | 122 | 0.31 | 0.09 | 4.8% | -0.9% | 36.5% | 76.1% | 75.0% | 75.0% | `delta=0.15;dte=45` (37.5%) |
| wheel † | XLV | 22 | 213 | 0.79 | 0.58 | 8.3% | 10.5% | 20.3% | 39.2% | 100.0% | 50.0% | `above_basis=0;call_delta=0.4;dte=45;put_delta=0.15` (27.3%) |
| wheel † | IWM | 22 | 216 | 0.60 | 0.39 | 9.1% | 8.6% | 37.2% | 58.6% | 86.4% | 50.0% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (18.2%) |
| cash_secured_put † | XLF | 20 | 193 | 0.48 | 0.27 | 6.1% | 5.2% | 29.4% | 82.7% | 95.0% | 45.0% | `default` (35.0%) |
| cash_secured_put † | EFA | 20 | 172 | 0.50 | 0.28 | 5.5% | 5.5% | 26.2% | 61.0% | 90.0% | 40.0% | `delta=0.15;dte=60` (45.0%) |
| cash_secured_put † | XLV | 22 | 197 | 0.79 | 0.58 | 6.7% | 10.5% | 17.5% | 39.2% | 95.5% | 45.5% | `delta=0.15;dte=45` (40.9%) |
| wheel † | EFA | 20 | 226 | 0.47 | 0.28 | 7.1% | 5.5% | 28.0% | 61.0% | 90.0% | 55.0% | `default` (35.0%) |
| cash_secured_put † | IWO | 21 | 223 | 0.59 | 0.40 | 7.6% | 9.0% | 24.0% | 57.6% | 85.7% | 42.9% | `delta=0.15;dte=14` (28.6%) |
| wheel † | SLV | 16 | 179 | 0.27 | 0.09 | 4.7% | -0.9% | 42.0% | 76.1% | 75.0% | 68.8% | `above_basis=0;call_delta=0.4;dte=14;put_delta=0.15` (18.8%) |
| wheel † | IJH | 13 | 143 | 0.66 | 0.48 | 9.9% | 10.1% | 36.2% | 42.2% | 92.3% | 53.8% | `above_basis=1;call_delta=0.3;dte=30;put_delta=0.15` (15.4%) |
| cash_secured_put † | XBI | 16 | 181 | 0.70 | 0.52 | 8.5% | 13.9% | 18.4% | 63.9% | 93.8% | 43.8% | `delta=0.15;dte=14` (37.5%) |
| cash_secured_put † | EWZ | 18 | 189 | 0.43 | 0.25 | 6.6% | 4.3% | 35.7% | 74.9% | 66.7% | 66.7% | `default` (44.4%) |
| wheel † | XLU | 9 | 102 | 0.54 | 0.37 | 8.4% | 8.3% | 33.3% | 36.1% | 88.9% | 33.3% | `above_basis=1;call_delta=0.4;dte=45;put_delta=0.2` (22.2%) |
| wheel † | HYG | 15 | 128 | 0.54 | 0.37 | 4.0% | 4.4% | 17.9% | 22.0% | 80.0% | 46.7% | `above_basis=0;call_delta=0.4;dte=45;put_delta=0.15` (26.7%) |
| wheel † | EWZ | 18 | 224 | 0.42 | 0.25 | 7.9% | 4.3% | 51.2% | 74.9% | 77.8% | 55.6% | `above_basis=0;call_delta=0.4;dte=30;put_delta=0.15` (22.2%) |
| wheel † | XLE | 18 | 249 | 0.57 | 0.41 | 9.2% | 9.4% | 53.8% | 71.3% | 77.8% | 44.4% | `above_basis=0;call_delta=0.4;dte=14;put_delta=0.3` (22.2%) |
| cash_secured_put † | HYG | 15 | 158 | 0.52 | 0.37 | 4.1% | 4.4% | 18.1% | 22.0% | 93.3% | 53.3% | `delta=0.15;dte=14` (26.7%) |
| covered_call † | EEM | 19 | 174 | 0.34 | 0.19 | 4.5% | 3.0% | 34.7% | 64.3% | 73.7% | 47.4% | `delta=0.7;dte=30` (31.6%) |
| cash_secured_put † | IWM | 22 | 214 | 0.53 | 0.39 | 7.1% | 8.6% | 29.7% | 58.6% | 81.8% | 40.9% | `delta=0.15;dte=45` (36.4%) |
| wheel † | XLI | 22 | 267 | 0.59 | 0.48 | 7.6% | 10.0% | 34.5% | 62.3% | 90.9% | 45.5% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (22.7%) |
| wheel † | DIA | 22 | 246 | 0.62 | 0.51 | 7.1% | 9.7% | 29.7% | 51.9% | 90.9% | 40.9% | `above_basis=0;call_delta=0.3;dte=45;put_delta=0.15` (18.2%) |
| cash_secured_put † | IWN | 21 | 210 | 0.45 | 0.36 | 5.6% | 7.8% | 30.6% | 61.5% | 90.5% | 52.4% | `delta=0.15;dte=45` (28.6%) |
| wheel † | KRE | 15 | 155 | 0.51 | 0.42 | 9.5% | 10.1% | 45.8% | 55.0% | 80.0% | 53.3% | `above_basis=1;call_delta=0.2;dte=30;put_delta=0.2` (26.7%) |
| cash_secured_put † | XRT | 14 | 125 | 0.46 | 0.38 | 6.8% | 8.5% | 32.7% | 47.0% | 92.9% | 64.3% | `default` (28.6%) |
| wheel † | IWN | 21 | 214 | 0.43 | 0.36 | 6.9% | 7.8% | 43.6% | 61.5% | 90.5% | 61.9% | `above_basis=1;call_delta=0.4;dte=45;put_delta=0.15` (19.0%) |
| cash_secured_put † | XLE | 18 | 149 | 0.48 | 0.41 | 6.5% | 9.4% | 48.9% | 71.3% | 88.9% | 44.4% | `delta=0.15;dte=60` (44.4%) |
| cash_secured_put † | IJH | 13 | 118 | 0.53 | 0.48 | 6.5% | 10.1% | 23.5% | 42.2% | 92.3% | 46.2% | `default` (46.2%) |
