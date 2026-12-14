# Trading costs and execution delay (SYNTHETIC)

**SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (the `bm-lab stress` scenarios, the `unseen` shapes and chained regimes); none has been checked on real bars. Paper backtests only.

Command: `bm-lab generate --costs` (147 s). Rows: buy-and-hold SPY and QQQ, 50 survivors, 7 survivor blends, 19 allocator templates.

## How

- **Paths.** `screen`: the 120 paths the survivors were chosen on (12 scenarios x 10 seeds), each scored on its out-of-sample second half, mean Sharpe over paths (the number `survivors.csv` reports). `chained`: 20 fresh 20-year chained-regime paths (seeds 9001-9020), median Sharpe over the whole window.
- **Costs.** +0, +5, +10, +25 and +50 bps per side are added to every stock trade as commission, on top of the engine's 2 bps slippage that every earlier run already paid (totals 2, 7, 12, 27, 52 bps). So +0 is exactly the earlier numbers. Blends pay slippage plus commission on every dollar the allocator moves between strategies, as the app's blend engine does. Option premiums keep their per-contract commission and half-spread (the added cost reaches stock legs only).
- **Delay.** The engine has no delay setting, so a wrapper in `bm-lab` does it without changing engine semantics: each strategy runs once on time while its holdings are recorded, then a replay strategy places, at each close, the target weights the on-time run traded to `d` days earlier; they fill at the next open, `d` days late. It reads nothing after the bar it is on (a test changes every price after a bar and checks the delayed equity up to it is unchanged; another checks a zero-day replay reproduces the on-time run). A blend's allocator moves are applied `d` closes late over its strategies' delayed runs. Option combos cannot be replayed as weights: a rule that trades options gets no delayed number, and a blend keeps such a strategy on time (`kept_on_time` in the CSV).
- **Turnover** is buys plus sells over equity, per year (100% = the whole account traded once a year), at +0 bps and on time. Cost drag is roughly turnover x total bps per side. **Break-even** is the added cost at which a row's Sharpe falls to buy-and-hold SPY's at the same cost (linear between grid points; `~` = extrapolated past +50 from the last segment; `below` = under SPY already at +0; `never` = not falling).

## Reproduction check (+0 bps, on time)

- `survivors.csv` `full_oos_sharpe`: 50 survivors compared, largest difference 0.0000
- `blends.csv` `oos_sharpe` (SPY, QQQ, the best survivor, the crash-aware template, the blends): 11 rows compared, largest difference 0.0000

## Screening paths (out-of-sample halves, mean Sharpe)

Group medians: Sharpe at each added cost (on time), Sharpe lost to a 1- and 2-day delay (+0 bps), turnover and break-even.

| group | rows | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | loss 1d | loss 2d | turnover / yr | break-even |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| SPY, QQQ | 2 | 0.42 | 0.42 | 0.42 | 0.42 | 0.42 | 0.00 | 0.00 | 35% | - |
| top 5 survivors (screen) | 5 | 0.59 | 0.56 | 0.53 | 0.45 | 0.30 | 0.02 | 0.03 | 778% | 33 |
| all survivors | 50 | 0.52 | 0.49 | 0.46 | 0.37 | 0.23 | 0.02 | 0.03 | 629% | 20 |
| survivor blends | 7 | 0.62 | 0.58 | 0.54 | 0.41 | 0.20 | 0.02 | 0.02 | 758% | 26 |
| allocator templates | 19 | 0.23 | 0.12 | 0.04 | -0.26 | -0.73 | 0.01 | 0.01 | 3082% | 0 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-qqq | reference | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 35% | >200 | hold QQQ |
| hold-spy | reference | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 35% | ref | hold SPY |
| gen_0346 | survivor | 0.61 | 0.59 | 0.56 | 0.48 | 0.34 | 0.60 | 0.58 | 492% | 38 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ … |
| gen_2371 | survivor | 0.60 | 0.57 | 0.54 | 0.45 | 0.30 | 0.58 | 0.57 | 778% | 33 | SMA 20/100 cross · VIX below VIX3M · vol target 20% · profit-take 15%… |
| gen_2240 | survivor | 0.59 | 0.53 | 0.47 | 0.30 | 0.02 | 0.57 | 0.57 | 1452% | 16 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then t… |
| gen_0028 | survivor | 0.59 | 0.53 | 0.48 | 0.32 | 0.06 | 0.57 | 0.57 | 932% | 17 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares |
| gen_2261 | survivor | 0.58 | 0.56 | 0.53 | 0.45 | 0.32 | 0.54 | 0.55 | 631% | 33 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-tak… |
| gen_0071 | survivor | 0.58 | 0.56 | 0.55 | 0.50 | 0.42 | 0.56 | 0.56 | 299% | ~54 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQ… |
| gen_0051 | survivor | 0.57 | 0.55 | 0.52 | 0.44 | 0.31 | 0.55 | 0.56 | 446% | 32 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (… |
| gen_0073 | survivor | 0.57 | 0.55 | 0.54 | 0.48 | 0.39 | 0.55 | 0.54 | 631% | 47 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x… |
| gen_2255 | survivor | 0.57 | 0.55 | 0.52 | 0.45 | 0.32 | 0.53 | 0.54 | 344% | 33 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then t… |
| gen_0069 | survivor | 0.57 | 0.55 | 0.53 | 0.48 | 0.39 | 0.53 | 0.55 | 278% | 45 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQ… |
| gen_0031 | survivor | 0.57 | 0.52 | 0.47 | 0.31 | 0.06 | 0.55 | 0.54 | 1461% | 16 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQ… |
| gen_0055 | survivor | 0.57 | 0.54 | 0.51 | 0.43 | 0.29 | 0.53 | 0.55 | 898% | 29 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x Q… |
| gen_0053 | survivor | 0.57 | 0.54 | 0.51 | 0.43 | 0.30 | 0.53 | 0.55 | 436% | 30 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) |
| gen_0026 | survivor | 0.56 | 0.50 | 0.44 | 0.27 | -0.02 | 0.53 | 0.55 | 888% | 13 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares |
| gen_0027 | survivor | 0.56 | 0.49 | 0.43 | 0.25 | -0.05 | 0.52 | 0.54 | 1543% | 12 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ sha… |
| gen_2251 | survivor | 0.55 | 0.52 | 0.49 | 0.39 | 0.23 | 0.52 | 0.51 | 476% | 23 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% … |
| gen_2382 | survivor | 0.55 | 0.53 | 0.51 | 0.45 | 0.35 | 0.51 | 0.50 | 327% | 37 | SMA 20/100 cross · HYG/IEF above 50d SMA · vol target 10% · profit-ta… |
| gen_0029 | survivor | 0.55 | 0.50 | 0.45 | 0.29 | 0.04 | 0.51 | 0.52 | 1453% | 14 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ sh… |
| gen_1467 | survivor | 0.54 | 0.50 | 0.46 | 0.34 | 0.13 | 0.54 | 0.54 | 475% | 17 | MACD 12/26/9 trend · VIX below VIX3M · vol target 10% · profit-take 1… |
| gen_1484 | survivor | 0.54 | 0.51 | 0.48 | 0.40 | 0.25 | 0.53 | 0.53 | 628% | 24 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-… |
| gen_0072 | survivor | 0.54 | 0.52 | 0.50 | 0.45 | 0.35 | 0.51 | 0.50 | 319% | 35 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · ATR trail 3x · 3… |
| gen_0070 | survivor | 0.54 | 0.52 | 0.50 | 0.44 | 0.33 | 0.52 | 0.54 | 666% | 32 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · 3x QQQ … |
| gen_2250 | survivor | 0.54 | 0.51 | 0.48 | 0.39 | 0.24 | 0.50 | 0.50 | 886% | 21 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail /… |
| gen_1812 | survivor | 0.53 | 0.50 | 0.47 | 0.37 | 0.22 | 0.53 | 0.52 | 889% | 20 | Sector breadth 6 of 9 above 200d · SPY above 200d SMA · vol target 20… |
| gen_0020 | survivor | 0.53 | 0.48 | 0.43 | 0.29 | 0.06 | 0.49 | 0.51 | 789% | 13 | TSMOM 63d · no filter · ATR risk 2% · time stop · QQQ shares |
| gen_0023 | survivor | 0.52 | 0.47 | 0.42 | 0.28 | 0.04 | 0.48 | 0.48 | 1161% | 12 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · QQQ sha… |
| gen_1850 | survivor | 0.52 | 0.50 | 0.48 | 0.43 | 0.33 | 0.49 | 0.47 | 533% | 30 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… |
| gen_1814 | survivor | 0.51 | 0.48 | 0.44 | 0.33 | 0.15 | 0.51 | 0.48 | 658% | 15 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · ATR risk 2% · si… |
| gen_1948 | survivor | 0.51 | 0.48 | 0.45 | 0.34 | 0.17 | - | - | 438% | 15 | TSMOM 63d · HYG/IEF above 50d SMA · ATR risk 2% · time stop · 2x QQQ … |
| gen_0045 | survivor | 0.51 | 0.49 | 0.46 | 0.39 | 0.27 | 0.48 | 0.50 | 378% | 22 | TSMOM 63d · no filter · vol target 10% · time stop · 2x QQQ (QLD) |
| gen_0067 | survivor | 0.51 | 0.49 | 0.48 | 0.43 | 0.34 | 0.47 | 0.47 | 500% | 31 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · 3x QQQ … |
| gen_0583 | survivor | 0.51 | 0.49 | 0.47 | 0.43 | 0.35 | 0.49 | 0.47 | 233% | 31 | Donchian 55/20 breakout · VIX below VIX3M · ATR risk 2% · time stop /… |
| gen_2471 | survivor | 0.51 | 0.48 | 0.46 | 0.40 | 0.30 | 0.50 | 0.48 | 491% | 24 | Donchian 55/20 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_0060 | survivor | 0.50 | 0.48 | 0.46 | 0.39 | 0.28 | 0.47 | 0.48 | 355% | 22 | TSMOM 63d · VIX below VIX3M · vol target 10% · ATR trail 3x · 3x SPY … |
| gen_0599 | survivor | 0.50 | 0.49 | 0.48 | 0.45 | 0.39 | 0.49 | 0.47 | 146% | 43 | Donchian 55/20 breakout · VIX below VIX3M · vol target 10% · time sto… |
| gen_0041 | survivor | 0.50 | 0.46 | 0.43 | 0.34 | 0.17 | 0.46 | 0.49 | 556% | 14 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · ATR trail 3x · 2x SPY (SS… |
| gen_0009 | survivor | 0.49 | 0.43 | 0.37 | 0.20 | -0.09 | 0.43 | 0.45 | 1531% | 7 | TSMOM 63d · VIX below VIX3M · equal weight · time stop · SPY shares |
| gen_0341 | survivor | 0.49 | 0.46 | 0.43 | 0.35 | 0.20 | 0.47 | 0.45 | 636% | 14 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · … |
| gen_0912 | survivor | 0.49 | 0.44 | 0.40 | 0.26 | 0.05 | 0.49 | 0.49 | 820% | 9 | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_1362 | survivor | 0.48 | 0.45 | 0.41 | 0.31 | 0.14 | 0.45 | 0.44 | 728% | 11 | TSMOM 63d accelerating · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_2632 | survivor | 0.48 | 0.45 | 0.42 | 0.33 | 0.19 | 0.48 | 0.48 | 784% | 13 | Dual momentum 126d vs IEF · VIX below VIX3M · vol target 20% · profit… |
| gen_1345 | survivor | 0.48 | 0.43 | 0.38 | 0.24 | -0.00 | 0.46 | 0.48 | 557% | 8 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_1816 | survivor | 0.48 | 0.43 | 0.38 | 0.24 | 0.00 | 0.44 | 0.43 | 1286% | 7 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… |
| gen_2259 | survivor | 0.48 | 0.46 | 0.43 | 0.37 | 0.27 | 0.43 | 0.44 | 264% | 17 | TSMOM 63d · SPY above 200d SMA · vol target 10% · profit-take 15% the… |
| gen_0550 | survivor | 0.48 | 0.45 | 0.43 | 0.35 | 0.23 | 0.46 | 0.44 | 367% | 14 | Donchian 55/20 breakout · no filter · ATR risk 2% · time stop · QQQ s… |
| gen_1833 | survivor | 0.47 | 0.45 | 0.43 | 0.36 | 0.25 | 0.46 | 0.42 | 341% | 15 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% /… |
| gen_1802 | survivor | 0.47 | 0.43 | 0.39 | 0.27 | 0.07 | 0.47 | 0.46 | 1035% | 8 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 20% /… |
| gen_0385 | survivor | 0.47 | 0.46 | 0.45 | 0.42 | 0.37 | 0.45 | 0.44 | 282% | 32 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · … |
| gen_1326 | survivor | 0.47 | 0.38 | 0.29 | 0.02 | -0.43 | 0.45 | 0.48 | 1196% | 3 | TSMOM 63d accelerating · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_1813 | survivor | 0.47 | 0.43 | 0.39 | 0.26 | 0.05 | 0.48 | 0.45 | 658% | 7 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% /… |
| gen-decorrelated | blend | 0.64 | 0.60 | 0.55 | 0.42 | 0.20 | 0.62 | 0.62 | 637% | 27 | Survivors decorrelated |
| gen-top-20 | blend | 0.64 | 0.60 | 0.56 | 0.43 | 0.23 | 0.60 | 0.61 | 752% | 28 | Survivors top 20, equal weight |
| gen-top-5 | blend | 0.62 | 0.58 | 0.54 | 0.41 | 0.21 | 0.60 | 0.59 | 865% | 26 | Survivors top 5, equal weight |
| gen-top-10 | blend | 0.62 | 0.59 | 0.55 | 0.46 | 0.29 | 0.59 | 0.59 | 636% | 32 | Survivors top 10, equal weight |
| gen-family | blend | 0.62 | 0.57 | 0.53 | 0.39 | 0.16 | 0.60 | 0.60 | 758% | 23 | Survivors family-balanced |
| gen-core-satellite | blend | 0.24 | 0.14 | 0.04 | -0.26 | -0.73 | 0.23 | 0.23 | 1712% | below | Generated survivors core and satellite (60/40) |
| gen-risk-off | blend | 0.21 | 0.04 | -0.13 | -0.60 | -1.29 | 0.20 | 0.18 | 2686% | below | Survivors with diversified risk-off |
| levered-trend-rider | template | 0.36 | 0.25 | 0.14 | -0.18 | -0.66 | 0.37 | 0.35 | 8323% | below | Levered trend rider |
| family-balanced-aggressive | template | 0.35 | 0.26 | 0.18 | -0.08 | -0.48 | 0.32 | 0.31 | 3240% | below | Family-balanced aggressive |
| slow-levered-trend-rider | template | 0.34 | 0.31 | 0.29 | 0.20 | 0.06 | 0.36 | 0.37 | 2027% | below | Slow levered trend rider |
| slow-family-balanced-aggressive | template | 0.33 | 0.29 | 0.25 | 0.12 | -0.10 | 0.34 | 0.34 | 1666% | below | Slow family-balanced aggressive |
| core-and-satellite-60-40 | template | 0.31 | 0.20 | 0.08 | -0.26 | -0.83 | 0.29 | 0.29 | 4464% | below | Core and satellite (60/40) |
| credit-confirmed-trend | template | 0.28 | 0.19 | 0.10 | -0.16 | -0.57 | 0.27 | 0.27 | 4233% | below | Credit-confirmed trend |
| aggressive-with-diversified-risk-off | template | 0.27 | 0.15 | 0.04 | -0.30 | -0.81 | 0.28 | 0.27 | 8410% | below | Aggressive with diversified risk-off |
| three-state-market-regime | template | 0.26 | 0.10 | -0.05 | -0.52 | -1.27 | 0.30 | 0.29 | 8601% | below | Three-state market regime |
| generated-survivors-core-and-satellite-60-40 | template | 0.24 | 0.14 | 0.04 | -0.26 | -0.73 | 0.23 | 0.24 | 1749% | below | Generated survivors core and satellite (60/40) |
| slow-generated-survivors-core-and-satellite | template | 0.23 | 0.15 | 0.07 | -0.15 | -0.51 | 0.21 | 0.23 | 1301% | below | Slow generated survivors core and satellite |
| guarded-core-and-satellite-60-40 | template | 0.16 | 0.06 | -0.04 | -0.35 | -0.85 | 0.16 | 0.19 | 3583% | below | Guarded core and satellite (60/40) |
| crash-aware-core-and-satellite-60-40 | template | 0.16 | 0.08 | 0.00 | -0.24 | -0.63 | 0.15 | 0.16 | 1871% | below | Crash-aware core and satellite (60/40) |
| call-overwriter | template | 0.15 | 0.12 | 0.09 | -0.00 | -0.15 | 0.12 | 0.12 | 1108% | below | Call overwriter |
| crash-aware-leverage | template | 0.11 | 0.01 | -0.09 | -0.40 | -0.87 | 0.09 | 0.09 | 2815% | below | Crash-aware leverage |
| momentum-basket | template | 0.03 | -0.03 | -0.09 | -0.28 | -0.59 | 0.02 | 0.02 | 3082% | below | Momentum basket |
| guarded-aggressive | template | 0.03 | -0.08 | -0.18 | -0.48 | -0.94 | 0.00 | 0.04 | 6550% | below | Guarded aggressive |
| capped-family-balanced | template | -0.02 | -0.09 | -0.17 | -0.38 | -0.73 | -0.04 | -0.03 | 2864% | below | Capped family-balanced |
| crash-aware-capped | template | -0.02 | -0.13 | -0.25 | -0.59 | -1.11 | -0.03 | -0.03 | 2894% | below | Crash-aware capped |
| risk-balanced-momentum | template | -0.12 | -0.19 | -0.27 | -0.50 | -0.86 | -0.15 | -0.13 | 3219% | below | Risk-balanced momentum |

## Chained 20-year paths (median Sharpe)

Group medians: Sharpe at each added cost (on time), Sharpe lost to a 1- and 2-day delay (+0 bps), turnover and break-even.

| group | rows | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | loss 1d | loss 2d | turnover / yr | break-even |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| SPY, QQQ | 2 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.00 | 0.00 | 5% | - |
| top 5 survivors (screen) | 5 | 0.30 | 0.25 | 0.23 | 0.14 | -0.01 | -0.02 | 0.00 | 749% | 45 |
| all survivors | 50 | 0.27 | 0.23 | 0.19 | 0.09 | -0.06 | -0.00 | 0.00 | 575% | 36 |
| survivor blends | 7 | 0.32 | 0.28 | 0.24 | 0.10 | -0.13 | -0.01 | 0.01 | 731% | 34 |
| allocator templates | 19 | 0.04 | -0.05 | -0.14 | -0.45 | -0.87 | 0.00 | 0.03 | 3067% | 1 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-qqq | reference | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.02 | 0.02 | 5% | >200 | hold QQQ |
| hold-spy | reference | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 5% | ref | hold SPY |
| gen_0069 | survivor | 0.31 | 0.29 | 0.27 | 0.20 | 0.09 | 0.33 | 0.29 | 271% | ~66 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · 3x QQQ (TQ… |
| gen_0026 | survivor | 0.31 | 0.24 | 0.17 | -0.03 | -0.36 | 0.33 | 0.25 | 863% | 21 | TSMOM 63d · VIX below VIX3M · vol target 10% · time stop · QQQ shares |
| gen_1326 | survivor | 0.31 | 0.22 | 0.13 | -0.16 | -0.61 | 0.25 | 0.21 | 1153% | 16 | TSMOM 63d accelerating · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_0912 | survivor | 0.31 | 0.27 | 0.23 | 0.09 | -0.13 | 0.30 | 0.26 | 751% | 33 | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_0346 | survivor | 0.30 | 0.27 | 0.24 | 0.14 | 0.02 | 0.30 | 0.32 | 440% | 50 | SMA 20/100 cross · VIX below VIX3M · ATR risk 2% · signal flip · QQQ … |
| gen_0599 | survivor | 0.30 | 0.29 | 0.28 | 0.25 | 0.19 | 0.26 | 0.27 | 132% | ~129 | Donchian 55/20 breakout · VIX below VIX3M · vol target 10% · time sto… |
| gen_2251 | survivor | 0.30 | 0.26 | 0.22 | 0.11 | -0.08 | 0.29 | 0.27 | 441% | 37 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% … |
| gen_0583 | survivor | 0.30 | 0.28 | 0.26 | 0.21 | 0.13 | 0.28 | 0.25 | 210% | ~84 | Donchian 55/20 breakout · VIX below VIX3M · ATR risk 2% · time stop /… |
| gen_2371 | survivor | 0.30 | 0.26 | 0.23 | 0.14 | -0.01 | 0.29 | 0.30 | 749% | 45 | SMA 20/100 cross · VIX below VIX3M · vol target 20% · profit-take 15%… |
| gen_0070 | survivor | 0.30 | 0.27 | 0.25 | 0.18 | 0.06 | 0.30 | 0.30 | 646% | ~59 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · 3x QQQ … |
| gen_0028 | survivor | 0.30 | 0.23 | 0.17 | -0.01 | -0.28 | 0.35 | 0.30 | 909% | 22 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares |
| gen_0031 | survivor | 0.29 | 0.24 | 0.18 | 0.00 | -0.29 | 0.29 | 0.29 | 1402% | 24 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · QQ… |
| gen_1814 | survivor | 0.29 | 0.26 | 0.22 | 0.12 | -0.06 | 0.25 | 0.25 | 594% | 39 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · ATR risk 2% · si… |
| gen_0009 | survivor | 0.29 | 0.22 | 0.16 | -0.04 | -0.37 | 0.22 | 0.30 | 1550% | 20 | TSMOM 63d · VIX below VIX3M · equal weight · time stop · SPY shares |
| gen_1484 | survivor | 0.29 | 0.26 | 0.23 | 0.15 | 0.01 | 0.29 | 0.27 | 572% | 49 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 20% · profit-… |
| gen_2240 | survivor | 0.29 | 0.22 | 0.16 | -0.03 | -0.34 | 0.34 | 0.28 | 1493% | 21 | TSMOM 63d · VIX below VIX3M · vol target 20% · profit-take 15% then t… |
| gen_0073 | survivor | 0.29 | 0.27 | 0.25 | 0.18 | 0.08 | 0.27 | 0.27 | 579% | ~64 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · signal flip · 3x… |
| gen_1813 | survivor | 0.29 | 0.24 | 0.21 | 0.10 | -0.09 | 0.25 | 0.25 | 579% | 36 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% /… |
| gen_1362 | survivor | 0.29 | 0.25 | 0.22 | 0.11 | -0.06 | 0.27 | 0.27 | 687% | 38 | TSMOM 63d accelerating · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_1345 | survivor | 0.28 | 0.24 | 0.19 | 0.05 | -0.19 | 0.23 | 0.22 | 539% | 28 | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_0053 | survivor | 0.28 | 0.25 | 0.22 | 0.12 | -0.05 | 0.32 | 0.25 | 425% | 40 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) |
| gen_2261 | survivor | 0.28 | 0.25 | 0.23 | 0.15 | 0.01 | 0.30 | 0.25 | 610% | 48 | TSMOM 63d · SPY 20d vol below 1y median · vol target 20% · profit-tak… |
| gen_1467 | survivor | 0.28 | 0.24 | 0.20 | 0.08 | -0.11 | 0.28 | 0.29 | 434% | 33 | MACD 12/26/9 trend · VIX below VIX3M · vol target 10% · profit-take 1… |
| gen_0071 | survivor | 0.27 | 0.25 | 0.23 | 0.17 | 0.09 | 0.32 | 0.30 | 293% | ~72 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQ… |
| gen_0550 | survivor | 0.27 | 0.24 | 0.22 | 0.15 | 0.03 | 0.22 | 0.17 | 328% | ~51 | Donchian 55/20 breakout · no filter · ATR risk 2% · time stop · QQQ s… |
| gen_0027 | survivor | 0.27 | 0.20 | 0.12 | -0.07 | -0.38 | 0.29 | 0.32 | 1572% | 18 | TSMOM 63d · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ sha… |
| gen_0051 | survivor | 0.26 | 0.23 | 0.20 | 0.12 | -0.01 | 0.33 | 0.30 | 437% | 44 | TSMOM 63d · VIX below VIX3M · vol target 10% · signal flip · 2x QQQ (… |
| gen_2471 | survivor | 0.26 | 0.25 | 0.23 | 0.17 | 0.07 | 0.29 | 0.26 | 442% | ~63 | Donchian 55/20 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_0055 | survivor | 0.26 | 0.23 | 0.19 | 0.08 | -0.09 | 0.30 | 0.29 | 829% | 34 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 20% · time stop · 2x Q… |
| gen_1850 | survivor | 0.26 | 0.24 | 0.22 | 0.15 | 0.05 | 0.22 | 0.21 | 465% | ~57 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… |
| gen_2382 | survivor | 0.25 | 0.23 | 0.21 | 0.15 | 0.04 | 0.28 | 0.30 | 272% | ~55 | SMA 20/100 cross · HYG/IEF above 50d SMA · vol target 10% · profit-ta… |
| gen_0072 | survivor | 0.25 | 0.23 | 0.21 | 0.14 | 0.03 | 0.26 | 0.26 | 299% | ~54 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · ATR trail 3x · 3… |
| gen_0029 | survivor | 0.23 | 0.18 | 0.12 | -0.07 | -0.37 | 0.27 | 0.27 | 1403% | 18 | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ sh… |
| gen_2255 | survivor | 0.23 | 0.20 | 0.18 | 0.10 | -0.04 | 0.18 | 0.22 | 336% | 39 | TSMOM 63d · VIX below VIX3M · vol target 10% · profit-take 15% then t… |
| gen_1802 | survivor | 0.22 | 0.18 | 0.13 | 0.01 | -0.19 | 0.23 | 0.23 | 1006% | 23 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 20% /… |
| gen_1833 | survivor | 0.22 | 0.20 | 0.17 | 0.10 | -0.02 | 0.19 | 0.26 | 316% | 42 | Sector breadth 6 of 9 above 200d · VIX below VIX3M · vol target 10% /… |
| gen_0045 | survivor | 0.22 | 0.18 | 0.15 | 0.06 | -0.10 | 0.24 | 0.23 | 378% | 31 | TSMOM 63d · no filter · vol target 10% · time stop · 2x QQQ (QLD) |
| gen_2250 | survivor | 0.21 | 0.17 | 0.14 | 0.05 | -0.12 | 0.21 | 0.21 | 886% | 29 | TSMOM 63d · no filter · vol target 20% · profit-take 15% then trail /… |
| gen_0020 | survivor | 0.21 | 0.15 | 0.09 | -0.08 | -0.37 | 0.26 | 0.24 | 791% | 17 | TSMOM 63d · no filter · ATR risk 2% · time stop · QQQ shares |
| gen_2632 | survivor | 0.21 | 0.18 | 0.15 | 0.08 | -0.06 | 0.25 | 0.24 | 750% | 35 | Dual momentum 126d vs IEF · VIX below VIX3M · vol target 20% · profit… |
| gen_0385 | survivor | 0.20 | 0.19 | 0.18 | 0.15 | 0.09 | 0.18 | 0.16 | 247% | ~84 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · … |
| gen_0060 | survivor | 0.20 | 0.17 | 0.15 | 0.07 | -0.05 | 0.18 | 0.17 | 343% | 36 | TSMOM 63d · VIX below VIX3M · vol target 10% · ATR trail 3x · 3x SPY … |
| gen_1948 | survivor | 0.19 | 0.15 | 0.11 | 0.00 | -0.15 | - | - | 403% | 23 | TSMOM 63d · HYG/IEF above 50d SMA · ATR risk 2% · time stop · 2x QQQ … |
| gen_1816 | survivor | 0.19 | 0.14 | 0.08 | -0.07 | -0.31 | 0.19 | 0.19 | 1179% | 16 | Sector breadth 6 of 9 above 200d · HYG/IEF above 50d SMA · vol target… |
| gen_2259 | survivor | 0.18 | 0.15 | 0.13 | 0.06 | -0.05 | 0.21 | 0.13 | 249% | 33 | TSMOM 63d · SPY above 200d SMA · vol target 10% · profit-take 15% the… |
| gen_0041 | survivor | 0.17 | 0.13 | 0.10 | -0.00 | -0.18 | 0.21 | 0.19 | 538% | 21 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · ATR trail 3x · 2x SPY (SS… |
| gen_0341 | survivor | 0.16 | 0.13 | 0.11 | 0.02 | -0.12 | 0.16 | 0.16 | 590% | 25 | SMA 20/100 cross · SPY above 200d SMA · vol target 20% · time stop · … |
| gen_1812 | survivor | 0.16 | 0.13 | 0.09 | -0.01 | -0.18 | 0.15 | 0.13 | 901% | 20 | Sector breadth 6 of 9 above 200d · SPY above 200d SMA · vol target 20… |
| gen_0023 | survivor | 0.15 | 0.10 | 0.04 | -0.11 | -0.36 | 0.17 | 0.16 | 1130% | 12 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · QQQ sha… |
| gen_0067 | survivor | 0.15 | 0.13 | 0.12 | 0.07 | -0.01 | 0.14 | 0.19 | 462% | 40 | TSMOM 63d · SPY above 200d SMA · vol target 20% · time stop · 3x QQQ … |
| gen-decorrelated | blend | 0.33 | 0.29 | 0.25 | 0.12 | -0.09 | 0.35 | 0.35 | 590% | 37 | Survivors decorrelated |
| gen-top-5 | blend | 0.33 | 0.29 | 0.25 | 0.12 | -0.11 | 0.34 | 0.32 | 848% | 36 | Survivors top 5, equal weight |
| gen-top-20 | blend | 0.32 | 0.28 | 0.24 | 0.10 | -0.13 | 0.33 | 0.33 | 725% | 34 | Survivors top 20, equal weight |
| gen-family | blend | 0.32 | 0.28 | 0.23 | 0.09 | -0.13 | 0.34 | 0.33 | 731% | 33 | Survivors family-balanced |
| gen-top-10 | blend | 0.32 | 0.28 | 0.25 | 0.13 | -0.05 | 0.34 | 0.31 | 619% | 41 | Survivors top 10, equal weight |
| gen-risk-off | blend | 0.21 | 0.02 | -0.18 | -0.76 | -1.55 | 0.19 | 0.14 | 2955% | 5 | Survivors with diversified risk-off |
| gen-core-satellite | blend | 0.09 | -0.01 | -0.12 | -0.44 | -0.94 | 0.08 | 0.06 | 1658% | 3 | Generated survivors core and satellite (60/40) |
| guarded-core-and-satellite-60-40 | template | 0.12 | 0.02 | -0.07 | -0.38 | -0.87 | 0.13 | 0.06 | 3415% | 5 | Guarded core and satellite (60/40) |
| levered-trend-rider | template | 0.11 | -0.00 | -0.12 | -0.47 | -0.88 | 0.18 | 0.07 | 8157% | 4 | Levered trend rider |
| slow-levered-trend-rider | template | 0.11 | 0.08 | 0.06 | -0.02 | -0.16 | 0.11 | 0.11 | 2013% | 17 | Slow levered trend rider |
| aggressive-with-diversified-risk-off | template | 0.09 | -0.03 | -0.14 | -0.48 | -0.94 | 0.16 | 0.10 | 8341% | 3 | Aggressive with diversified risk-off |
| guarded-aggressive | template | 0.08 | -0.02 | -0.12 | -0.42 | -0.90 | 0.06 | -0.01 | 6568% | 3 | Guarded aggressive |
| generated-survivors-core-and-satellite-60-40 | template | 0.07 | -0.03 | -0.13 | -0.45 | -0.96 | 0.07 | 0.04 | 1687% | 3 | Generated survivors core and satellite (60/40) |
| core-and-satellite-60-40 | template | 0.06 | -0.05 | -0.16 | -0.48 | -0.97 | 0.06 | 0.03 | 4156% | 2 | Core and satellite (60/40) |
| slow-generated-survivors-core-and-satellite | template | 0.06 | -0.01 | -0.08 | -0.29 | -0.66 | 0.05 | 0.05 | 1237% | 3 | Slow generated survivors core and satellite |
| crash-aware-leverage | template | 0.04 | -0.07 | -0.19 | -0.51 | -1.01 | 0.03 | 0.02 | 3066% | 1 | Crash-aware leverage |
| credit-confirmed-trend | template | 0.04 | -0.05 | -0.13 | -0.35 | -0.75 | 0.04 | 0.05 | 3919% | 1 | Credit-confirmed trend |
| family-balanced-aggressive | template | 0.02 | -0.06 | -0.14 | -0.39 | -0.80 | -0.01 | -0.04 | 3067% | 0 | Family-balanced aggressive |
| slow-family-balanced-aggressive | template | 0.01 | -0.02 | -0.06 | -0.18 | -0.37 | -0.01 | -0.01 | 1469% | below | Slow family-balanced aggressive |
| crash-aware-core-and-satellite-60-40 | template | 0.01 | -0.07 | -0.15 | -0.39 | -0.75 | 0.01 | 0.01 | 1789% | below | Crash-aware core and satellite (60/40) |
| three-state-market-regime | template | -0.00 | -0.15 | -0.30 | -0.76 | -1.51 | 0.04 | 0.02 | 8340% | below | Three-state market regime |
| crash-aware-capped | template | -0.04 | -0.16 | -0.28 | -0.66 | -1.23 | -0.04 | -0.09 | 3125% | below | Crash-aware capped |
| call-overwriter | template | -0.12 | -0.15 | -0.18 | -0.27 | -0.42 | -0.17 | -0.17 | 1068% | below | Call overwriter |
| momentum-basket | template | -0.12 | -0.19 | -0.26 | -0.45 | -0.76 | -0.09 | -0.15 | 3237% | below | Momentum basket |
| capped-family-balanced | template | -0.15 | -0.22 | -0.29 | -0.50 | -0.86 | -0.18 | -0.19 | 2730% | below | Capped family-balanced |
| risk-balanced-momentum | template | -0.22 | -0.31 | -0.39 | -0.60 | -0.97 | -0.25 | -0.25 | 3033% | below | Risk-balanced momentum |

## Turnover by source (screening paths, +0 bps, on time)

Turnover per year of each row with an allocator, split by where it comes from: `own` = its strategies' own trading, weighted by the capital each holds; the allocator's moves between strategies when the split is set: `trend` = a regime switch on SPY crossing its SMA, `vix` = on the VIX level, `signals` = on the credit, VIX term-structure or breadth filters or the three-state risk score, `rebalance` = a scheduled trade back to target, `guard` = the drawdown guard tripping or releasing. Parts add up to the total. Mean over paths.

| row | total | own | trend | vix | signals | rebalance | guard | own share |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| gen-decorrelated | 637% | 622% | 0% | 0% | 0% | 15% | 0% | 98% |
| gen-top-20 | 752% | 741% | 0% | 0% | 0% | 11% | 0% | 99% |
| gen-top-5 | 865% | 856% | 0% | 0% | 0% | 9% | 0% | 99% |
| gen-top-10 | 636% | 627% | 0% | 0% | 0% | 9% | 0% | 99% |
| gen-family | 758% | 747% | 0% | 0% | 0% | 11% | 0% | 99% |
| gen-core-satellite | 1712% | 925% | 768% | 0% | 0% | 19% | 0% | 54% |
| gen-risk-off | 2686% | 699% | 1459% | 442% | 0% | 85% | 0% | 26% |
| levered-trend-rider | 8323% | 6435% | 1454% | 434% | 0% | 0% | 0% | 77% |
| family-balanced-aggressive | 3240% | 1295% | 1919% | 0% | 0% | 25% | 0% | 40% |
| slow-levered-trend-rider | 2027% | 1145% | 672% | 209% | 0% | 0% | 0% | 56% |
| slow-family-balanced-aggressive | 1666% | 999% | 664% | 0% | 0% | 2% | 0% | 60% |
| core-and-satellite-60-40 | 4464% | 3664% | 758% | 0% | 0% | 43% | 0% | 82% |
| credit-confirmed-trend | 4233% | 1311% | 969% | 0% | 1944% | 0% | 10% | 31% |
| aggressive-with-diversified-risk-off | 8410% | 6432% | 1459% | 442% | 0% | 77% | 0% | 76% |
| three-state-market-regime | 8601% | 3018% | 0% | 0% | 5583% | 0% | 0% | 35% |
| generated-survivors-core-and-satellite-60-40 | 1749% | 963% | 768% | 0% | 0% | 19% | 0% | 55% |
| slow-generated-survivors-core-and-satellite | 1301% | 945% | 356% | 0% | 0% | 0% | 0% | 73% |
| guarded-core-and-satellite-60-40 | 3583% | 2776% | 765% | 0% | 0% | 41% | 0% | 77% |
| crash-aware-core-and-satellite-60-40 | 1871% | 1077% | 766% | 0% | 0% | 27% | 0% | 58% |
| call-overwriter | 1108% | 148% | 960% | 0% | 0% | 0% | 0% | 13% |
| crash-aware-leverage | 2815% | 818% | 1459% | 442% | 0% | 95% | 0% | 29% |
| momentum-basket | 3082% | 1193% | 1454% | 434% | 0% | 0% | 0% | 39% |
| guarded-aggressive | 6550% | 4572% | 1459% | 442% | 0% | 77% | 0% | 70% |
| capped-family-balanced | 2864% | 926% | 1919% | 0% | 0% | 19% | 0% | 32% |
| crash-aware-capped | 2894% | 900% | 1459% | 442% | 0% | 93% | 0% | 31% |
| risk-balanced-momentum | 3219% | 1237% | 1913% | 0% | 0% | 55% | 14% | 38% |

## Findings (SYNTHETIC)

- **screen** (hold SPY 0.41): top-5 survivors (picked on the screen) median Sharpe 0.59 at +0, 0.53 at +10, 0.45 at +25 bps, 0.57 one day late; best blend gen-decorrelated 0.64 / 0.55 / 0.42 / 0.62; best template levered-trend-rider 0.36 / 0.14 / -0.18 / 0.37. Above SPY: survivors 50 of 50 at +0, 43 at +10, 18 at +25; templates 0 of 19 at +0, 0 at +10.
- **chained** (hold SPY 0.02): top-5 survivors (picked on the screen) median Sharpe 0.30 at +0, 0.23 at +10, 0.14 at +25 bps, 0.30 one day late; best blend gen-decorrelated 0.33 / 0.25 / 0.12 / 0.35; best template levered-trend-rider 0.11 / -0.12 / -0.47 / 0.18. Above SPY: survivors 50 of 50 at +0, 50 at +10, 34 at +25; templates 11 of 19 at +0, 1 at +10.
- Break-even on the screen (added bps per side where Sharpe meets hold SPY's): survivors median 18 (range 3 to ~54). Turnover medians: survivors 629%, blends 758%, templates 3082% a year. Cost drag is about turnover x total bps per side.
