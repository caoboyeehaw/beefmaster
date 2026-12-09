### assets

Symbols: SPY, EFA, IEF, VNQ, GLD, VTI, DBC, AGG, TLT, SHY, XLB, XLE, XLF, XLI, XLK, XLP, XLU, XLV, XLY

#### Multi-asset baskets (selected on sharpe)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| permanent_portfolio | default | SPY TLT GLD SHY | 17 | 1 | 0.67 | 0.68 | 6.3% | 6.3% | 18.5% | 18.8% | `default` |
| sixty_forty | default | SPY TLT | 19 | 1 | 0.64 | 0.62 | 8.3% | 7.5% | 31.3% | 28.8% | `default` |
| equal_weight | default | SPY EFA IEF VNQ GLD | 17 | 1 | 0.63 | 0.63 | 8.1% | 8.1% | 22.3% | 22.3% | `default` |
| risk_parity | default | SPY TLT IEF GLD | 17 | 5 | 0.57 | 0.65 | 5.4% | 6.6% | 22.3% | 21.9% | `vol_window=20` |
| tsmom | default | SPY EFA IEF TLT GLD | 17 | 5 | 0.50 | 0.64 | 4.5% | 6.7% | 8.1% | 22.9% | `lookback_months=3` |
| dual_momentum | default | SPY EFA AGG | 18 | 4 | 0.41 | 0.54 | 6.7% | 8.0% | 37.4% | 28.8% | `default` |
| sector_rotation | default | XLB XLE XLF XLI XLK XLP XLU XLV XLY | 22 | 17 | 0.40 | 0.54 | 7.6% | 10.4% | 33.0% | 53.5% | `lookback_months=9;top_n=1` |
| faber_gtaa | default | VTI EFA IEF VNQ DBC | 16 | 5 | 0.36 | 0.47 | 4.0% | 6.6% | 14.3% | 26.5% | `lookback_months=6` |

#### Multi-asset baskets (selected on calmar)

| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |
|---|---|---|---|---|---|---|---|---|---|---|---|
| permanent_portfolio | default | SPY TLT GLD SHY | 17 | 1 | 0.67 | 0.68 | 6.3% | 6.3% | 18.5% | 18.8% | `default` |
| sixty_forty | default | SPY TLT | 19 | 1 | 0.64 | 0.62 | 8.3% | 7.5% | 31.3% | 28.8% | `default` |
| equal_weight | default | SPY EFA IEF VNQ GLD | 17 | 1 | 0.63 | 0.63 | 8.1% | 8.1% | 22.3% | 22.3% | `default` |
| risk_parity | default | SPY TLT IEF GLD | 17 | 5 | 0.58 | 0.65 | 5.5% | 6.6% | 21.0% | 21.9% | `vol_window=20` |
| tsmom | default | SPY EFA IEF TLT GLD | 17 | 5 | 0.56 | 0.64 | 5.0% | 6.7% | 8.1% | 22.9% | `default` |
| sector_rotation | default | XLB XLE XLF XLI XLK XLP XLU XLV XLY | 22 | 17 | 0.48 | 0.54 | 9.8% | 10.4% | 33.6% | 53.5% | `lookback_months=9;top_n=1` |
| faber_gtaa | default | VTI EFA IEF VNQ DBC | 16 | 5 | 0.48 | 0.47 | 4.8% | 6.6% | 10.6% | 26.5% | `lookback_months=8` |
| dual_momentum | default | SPY EFA AGG | 18 | 4 | 0.41 | 0.54 | 6.7% | 8.0% | 37.4% | 28.8% | `default` |

