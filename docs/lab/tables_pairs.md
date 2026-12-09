### pairs

Symbols: EWA, EWC, GLD, SLV, SPY, IWM, XLP, XLU, EFA, EEM, TLT, IEF

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| pairs_ratio_reversion | pair | XLP XLU | 22 | 37 | 0.40 | 0.55 | 6.4% | 9.4% | 32.6% | 39.4% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | SPY IWM | 22 | 37 | 0.33 | 0.47 | 6.1% | 9.8% | 42.7% | 56.7% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | EWA EWC | 22 | 37 | 0.30 | 0.36 | 5.3% | 7.6% | 34.0% | 63.2% | `entry_z=1.5;exit_z=0;stop_z=0;window=120` |
| pairs_ratio_reversion | pair | GLD SLV | 16 | 37 | 0.28 | 0.17 | 5.3% | 2.7% | 42.5% | 58.3% | `default` |
| pairs_ratio_reversion | pair | EFA EEM | 19 | 37 | 0.20 | 0.24 | 3.5% | 4.3% | 44.9% | 59.2% | `entry_z=2.5;exit_z=0;stop_z=0;window=30` |
| pairs_ratio_reversion | pair | TLT IEF | 19 | 37 | 0.15 | 0.20 | 2.3% | 3.1% | 21.9% | 37.1% | `entry_z=1.5;exit_z=0.5;stop_z=0;window=30` |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| pairs_ratio_reversion | pair | XLP XLU | 22 | 37 | 0.41 | 0.55 | 6.6% | 9.4% | 34.3% | 39.4% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | EWA EWC | 22 | 37 | 0.37 | 0.36 | 6.7% | 7.6% | 32.8% | 63.2% | `entry_z=1.5;exit_z=0;stop_z=0;window=30` |
| pairs_ratio_reversion | pair | GLD SLV | 16 | 37 | 0.32 | 0.17 | 6.0% | 2.7% | 42.1% | 58.3% | `entry_z=2;exit_z=0;stop_z=0;window=120` |
| pairs_ratio_reversion | pair | SPY IWM | 22 | 37 | 0.22 | 0.47 | 4.2% | 9.8% | 42.7% | 56.7% | `entry_z=2.5;exit_z=0;stop_z=0;window=60` |
| pairs_ratio_reversion | pair | EFA EEM | 19 | 37 | 0.14 | 0.24 | 2.4% | 4.3% | 42.6% | 59.2% | `entry_z=2.5;exit_z=0.5;stop_z=0;window=30` |
| pairs_ratio_reversion | pair | TLT IEF | 19 | 37 | 0.02 | 0.20 | 1.2% | 3.1% | 21.9% | 37.1% | `entry_z=2.5;exit_z=0.5;stop_z=0;window=30` |

