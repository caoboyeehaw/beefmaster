# Trading costs and execution delay (SYNTHETIC)

**SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (the `bm-lab stress` scenarios, the `unseen` shapes and chained regimes); none has been checked on real bars. Paper backtests only.

Command: `bm-lab generate --costs` (162 s). Rows: buy-and-hold SPY and QQQ, 50 survivors, 12 survivor blends, 19 allocator templates.

## How

- **Paths.** `screen`: the 120 paths the survivors were chosen on (12 scenarios x 10 seeds), each scored on its out-of-sample second half, mean Sharpe over paths (the number `survivors.csv` reports). `chained`: 20 fresh 20-year chained-regime paths (seeds 9001-9020), median Sharpe over the whole window.
- **Costs.** +0, +5, +10, +25 and +50 bps per side are added to every stock trade as commission, on top of the engine's 2 bps slippage that every earlier run already paid (totals 2, 7, 12, 27, 52 bps). So +0 is exactly the earlier numbers. Blends pay slippage plus commission on every dollar the allocator moves between strategies, as the app's blend engine does. Option premiums keep their per-contract commission and half-spread (the added cost reaches stock legs only).
- **Delay.** The engine has no delay setting, so a wrapper in `bm-lab` does it without changing engine semantics: each strategy runs once on time while its holdings are recorded, then a replay strategy places, at each close, the target weights the on-time run traded to `d` days earlier; they fill at the next open, `d` days late. It reads nothing after the bar it is on (a test changes every price after a bar and checks the delayed equity up to it is unchanged; another checks a zero-day replay reproduces the on-time run). A blend's allocator moves are applied `d` closes late over its strategies' delayed runs. Option combos cannot be replayed as weights: a rule that trades options gets no delayed number, and a blend keeps such a strategy on time (`kept_on_time` in the CSV).
- **Turnover** is buys plus sells over equity, per year (100% = the whole account traded once a year), at +0 bps and on time. Cost drag is roughly turnover x total bps per side. **Break-even** is the added cost at which a row's Sharpe falls to buy-and-hold SPY's at the same cost (linear between grid points; `~` = extrapolated past +50 from the last segment; `below` = under SPY already at +0; `never` = not falling).

## Reproduction check (+0 bps, on time)

- `survivors.csv` `full_oos_sharpe`: 50 survivors compared, largest difference 0.0000
- `blends.csv` `oos_sharpe` (SPY, QQQ, the best survivor, the crash-aware template, the blends): 16 rows compared, largest difference 0.0000

## Screening paths (out-of-sample halves, mean Sharpe)

Group medians: Sharpe at each added cost (on time), Sharpe lost to a 1- and 2-day delay (+0 bps), turnover and break-even.

| group | rows | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | loss 1d | loss 2d | turnover / yr | break-even |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| SPY, QQQ | 2 | 0.42 | 0.42 | 0.42 | 0.42 | 0.42 | 0.00 | 0.00 | 35% | - |
| top 5 survivors (screen) | 5 | 0.72 | 0.70 | 0.68 | 0.58 | 0.40 | 0.01 | 0.00 | 884% | 48 |
| all survivors | 50 | 0.62 | 0.59 | 0.57 | 0.51 | 0.40 | 0.00 | 0.00 | 450% | 48 |
| survivor blends | 12 | 0.75 | 0.70 | 0.66 | 0.53 | 0.32 | -0.00 | 0.00 | 1176% | 43 |
| allocator templates | 19 | 0.23 | 0.12 | 0.04 | -0.26 | -0.73 | 0.01 | 0.01 | 3082% | 0 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-qqq | reference | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 0.43 | 35% | >200 | hold QQQ |
| hold-spy | reference | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 35% | ref | hold SPY |
| gen_4957 | survivor | 0.76 | 0.72 | 0.68 | 0.58 | 0.40 | 0.74 | 0.72 | 1036% | 48 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… |
| gen_5157 | survivor | 0.75 | 0.73 | 0.71 | 0.65 | 0.56 | 0.76 | 0.74 | 494% | ~89 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5115 | survivor | 0.72 | 0.69 | 0.66 | 0.56 | 0.39 | 0.70 | 0.70 | 907% | 47 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5135 | survivor | 0.71 | 0.70 | 0.68 | 0.64 | 0.57 | 0.70 | 0.72 | 288% | ~107 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5113 | survivor | 0.71 | 0.66 | 0.61 | 0.45 | 0.20 | 0.71 | 0.70 | 884% | 29 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_4982 | survivor | 0.71 | 0.69 | 0.67 | 0.61 | 0.52 | 0.69 | 0.65 | 295% | ~80 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… |
| gen_5111 | survivor | 0.70 | 0.66 | 0.63 | 0.53 | 0.36 | 0.68 | 0.69 | 544% | 43 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… |
| gen_5160 | survivor | 0.69 | 0.68 | 0.67 | 0.64 | 0.60 | 0.67 | 0.68 | 160% | ~151 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_5097 | survivor | 0.67 | 0.64 | 0.61 | 0.51 | 0.35 | 0.66 | 0.66 | 919% | 41 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… |
| gen_4973 | survivor | 0.66 | 0.64 | 0.61 | 0.55 | 0.43 | 0.65 | 0.66 | 701% | ~56 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… |
| gen_4990 | survivor | 0.66 | 0.65 | 0.64 | 0.60 | 0.54 | 0.68 | 0.67 | 235% | ~104 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … |
| gen_5125 | survivor | 0.66 | 0.64 | 0.62 | 0.57 | 0.49 | 0.65 | 0.65 | 274% | ~72 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_4534 | survivor | 0.66 | 0.65 | 0.64 | 0.60 | 0.55 | 0.64 | 0.62 | 327% | ~111 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… |
| gen_5134 | survivor | 0.66 | 0.64 | 0.62 | 0.56 | 0.47 | 0.65 | 0.66 | 276% | ~66 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… |
| gen_4178 | survivor | 0.65 | 0.63 | 0.60 | 0.51 | 0.36 | 0.65 | 0.65 | 665% | 42 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_3469 | survivor | 0.65 | 0.62 | 0.58 | 0.49 | 0.33 | 0.64 | 0.65 | 411% | 38 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… |
| gen_5154 | survivor | 0.64 | 0.63 | 0.61 | 0.56 | 0.48 | 0.65 | 0.63 | 271% | ~73 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… |
| gen_4501 | survivor | 0.64 | 0.60 | 0.55 | 0.42 | 0.21 | 0.63 | 0.61 | 719% | 27 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_5210 | survivor | 0.64 | 0.62 | 0.60 | 0.54 | 0.45 | - | - | 288% | ~63 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_4947 | survivor | 0.64 | 0.60 | 0.57 | 0.46 | 0.28 | 0.65 | 0.65 | 526% | 33 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% … |
| gen_4816 | survivor | 0.63 | 0.61 | 0.59 | 0.53 | 0.43 | 0.65 | 0.66 | 710% | ~54 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… |
| gen_4544 | survivor | 0.63 | 0.61 | 0.60 | 0.56 | 0.50 | 0.62 | 0.60 | 235% | ~84 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_4526 | survivor | 0.63 | 0.61 | 0.59 | 0.54 | 0.44 | 0.60 | 0.61 | 492% | ~60 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_5138 | survivor | 0.62 | 0.61 | 0.59 | 0.54 | 0.45 | 0.60 | 0.60 | 249% | ~64 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4847 | survivor | 0.62 | 0.61 | 0.60 | 0.56 | 0.51 | 0.61 | 0.61 | 219% | ~95 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop /… |
| gen_4943 | survivor | 0.62 | 0.58 | 0.55 | 0.44 | 0.27 | 0.64 | 0.63 | 1021% | 30 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · tim… |
| gen_5116 | survivor | 0.62 | 0.56 | 0.51 | 0.34 | 0.07 | 0.64 | 0.63 | 690% | 19 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_5114 | survivor | 0.62 | 0.58 | 0.54 | 0.43 | 0.25 | 0.61 | 0.61 | 940% | 29 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… |
| gen_4249 | survivor | 0.61 | 0.58 | 0.53 | 0.41 | 0.21 | - | - | 667% | 26 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_5112 | survivor | 0.61 | 0.49 | 0.37 | 0.00 | -0.60 | 0.62 | 0.67 | 2031% | 8 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5118 | survivor | 0.61 | 0.58 | 0.54 | 0.44 | 0.27 | 0.61 | 0.61 | 449% | 30 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_4207 | survivor | 0.61 | 0.59 | 0.58 | 0.53 | 0.45 | 0.61 | 0.60 | 214% | ~62 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… |
| gen_5197 | survivor | 0.61 | 0.57 | 0.52 | 0.40 | 0.18 | - | - | 538% | 24 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_4679 | survivor | 0.60 | 0.59 | 0.58 | 0.54 | 0.47 | 0.59 | 0.59 | 380% | ~74 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… |
| gen_5137 | survivor | 0.60 | 0.58 | 0.57 | 0.52 | 0.44 | 0.60 | 0.63 | 421% | ~63 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_4500 | survivor | 0.60 | 0.57 | 0.54 | 0.46 | 0.32 | 0.60 | 0.63 | 435% | 34 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_4956 | survivor | 0.60 | 0.55 | 0.50 | 0.36 | 0.11 | 0.61 | 0.61 | 1158% | 20 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… |
| gen_4970 | survivor | 0.60 | 0.58 | 0.56 | 0.50 | 0.40 | 0.61 | 0.61 | 312% | 49 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… |
| gen_5171 | survivor | 0.60 | 0.55 | 0.51 | 0.39 | 0.17 | - | - | 567% | 22 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… |
| gen_5108 | survivor | 0.59 | 0.56 | 0.52 | 0.41 | 0.22 | 0.58 | 0.58 | 713% | 25 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… |
| gen_5155 | survivor | 0.59 | 0.56 | 0.52 | 0.41 | 0.22 | 0.59 | 0.64 | 653% | 25 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_5106 | survivor | 0.59 | 0.56 | 0.52 | 0.42 | 0.24 | 0.58 | 0.58 | 617% | 26 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… |
| gen_4502 | survivor | 0.59 | 0.57 | 0.54 | 0.47 | 0.34 | 0.60 | 0.62 | 450% | 37 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_4846 | survivor | 0.59 | 0.58 | 0.56 | 0.51 | 0.43 | 0.58 | 0.58 | 199% | ~59 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… |
| gen_5156 | survivor | 0.59 | 0.58 | 0.57 | 0.53 | 0.47 | 0.61 | 0.61 | 216% | ~74 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_3969 | survivor | 0.59 | 0.57 | 0.55 | 0.49 | 0.38 | 0.60 | 0.61 | 354% | 44 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… |
| gen_4993 | survivor | 0.59 | 0.57 | 0.56 | 0.52 | 0.46 | 0.59 | 0.58 | 183% | ~69 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… |
| gen_5100 | survivor | 0.59 | 0.55 | 0.52 | 0.41 | 0.24 | 0.58 | 0.59 | 567% | 26 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… |
| gen_5211 | survivor | 0.59 | 0.57 | 0.55 | 0.50 | 0.39 | - | - | 436% | 47 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5149 | survivor | 0.58 | 0.57 | 0.55 | 0.51 | 0.44 | 0.58 | 0.57 | 318% | ~61 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen-family | blend | 0.81 | 0.78 | 0.75 | 0.64 | 0.47 | 0.81 | 0.80 | 746% | ~60 | Survivors family-balanced |
| gen-top-5 | blend | 0.79 | 0.76 | 0.73 | 0.62 | 0.45 | 0.78 | 0.77 | 733% | ~57 | Survivors top 5, equal weight |
| gen-top-10 | blend | 0.78 | 0.75 | 0.72 | 0.63 | 0.47 | 0.77 | 0.77 | 635% | ~60 | Survivors top 10, equal weight |
| gen-top-20 | blend | 0.78 | 0.75 | 0.72 | 0.63 | 0.47 | 0.77 | 0.77 | 524% | ~61 | Survivors top 20, equal weight |
| gen-shares | blend | 0.77 | 0.73 | 0.69 | 0.56 | 0.35 | 0.77 | 0.76 | 776% | 43 | Survivors (shares) at 1x |
| gen-decorrelated | blend | 0.77 | 0.73 | 0.69 | 0.56 | 0.36 | 0.77 | 0.77 | 599% | 44 | Survivors decorrelated |
| gen-lev2 | blend | 0.72 | 0.68 | 0.63 | 0.50 | 0.29 | 0.77 | 0.77 | 1577% | 36 | Survivors (shares) at 2x |
| gen-vol20 | blend | 0.72 | 0.67 | 0.63 | 0.49 | 0.27 | 0.77 | 0.76 | 1580% | 35 | Survivors (shares), vol target 20% |
| gen-vol25-brake | blend | 0.69 | 0.64 | 0.60 | 0.44 | 0.23 | 0.74 | 0.74 | 1581% | 29 | Survivors (shares), vol target 25%, braked |
| gen-lev2-brake | blend | 0.68 | 0.64 | 0.60 | 0.44 | 0.23 | 0.73 | 0.73 | 1585% | 29 | Survivors (shares) at 2x, braked |
| gen-core-satellite | blend | 0.22 | 0.12 | 0.02 | -0.29 | -0.77 | 0.23 | 0.23 | 1691% | below | Generated survivors core and satellite (60/40) |
| gen-risk-off | blend | 0.19 | 0.01 | -0.16 | -0.66 | -1.37 | 0.21 | 0.19 | 2653% | below | Survivors with diversified risk-off |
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
| top 5 survivors (screen) | 5 | 0.27 | 0.25 | 0.22 | 0.09 | -0.08 | 0.01 | 0.01 | 835% | 35 |
| all survivors | 50 | 0.26 | 0.23 | 0.20 | 0.13 | 0.02 | 0.01 | 0.04 | 431% | 50 |
| survivor blends | 12 | 0.27 | 0.23 | 0.19 | 0.06 | -0.16 | -0.00 | 0.02 | 1166% | 33 |
| allocator templates | 19 | 0.04 | -0.05 | -0.14 | -0.45 | -0.87 | 0.00 | 0.03 | 3067% | 1 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-qqq | reference | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.02 | 0.02 | 5% | >200 | hold QQQ |
| hold-spy | reference | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | 5% | ref | hold SPY |
| gen_4501 | survivor | 0.37 | 0.32 | 0.27 | 0.12 | -0.11 | 0.37 | 0.35 | 685% | 35 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_5112 | survivor | 0.37 | 0.24 | 0.12 | -0.28 | -0.93 | 0.36 | 0.27 | 1952% | 14 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5116 | survivor | 0.36 | 0.31 | 0.25 | 0.10 | -0.17 | 0.34 | 0.33 | 662% | 33 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4846 | survivor | 0.36 | 0.34 | 0.33 | 0.28 | 0.20 | 0.34 | 0.29 | 190% | ~110 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… |
| gen_5154 | survivor | 0.35 | 0.33 | 0.31 | 0.26 | 0.18 | 0.34 | 0.32 | 256% | ~96 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… |
| gen_5155 | survivor | 0.34 | 0.31 | 0.27 | 0.16 | -0.03 | 0.34 | 0.28 | 623% | 43 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_5138 | survivor | 0.33 | 0.31 | 0.29 | 0.24 | 0.16 | 0.31 | 0.27 | 242% | ~95 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4544 | survivor | 0.33 | 0.31 | 0.30 | 0.26 | 0.19 | 0.38 | 0.35 | 223% | ~111 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_4526 | survivor | 0.32 | 0.31 | 0.29 | 0.23 | 0.14 | 0.26 | 0.23 | 455% | ~82 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_5113 | survivor | 0.32 | 0.27 | 0.22 | 0.06 | -0.20 | 0.33 | 0.32 | 835% | 29 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5135 | survivor | 0.32 | 0.31 | 0.29 | 0.25 | 0.17 | 0.28 | 0.24 | 271% | ~101 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5156 | survivor | 0.31 | 0.30 | 0.29 | 0.25 | 0.18 | 0.28 | 0.28 | 204% | ~108 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_5134 | survivor | 0.31 | 0.29 | 0.27 | 0.21 | 0.11 | 0.28 | 0.24 | 265% | ~71 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… |
| gen_5111 | survivor | 0.31 | 0.29 | 0.25 | 0.14 | -0.04 | 0.24 | 0.25 | 502% | 42 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… |
| gen_4993 | survivor | 0.31 | 0.30 | 0.28 | 0.24 | 0.17 | 0.25 | 0.23 | 185% | ~109 | 3/10 oscillator momentum · SPY 20d vol below 1y median · vol target 1… |
| gen_5149 | survivor | 0.31 | 0.29 | 0.27 | 0.23 | 0.15 | 0.30 | 0.23 | 310% | ~90 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4947 | survivor | 0.30 | 0.27 | 0.23 | 0.13 | -0.05 | 0.27 | 0.23 | 527% | 41 | 3/10 oscillator momentum · SPY 20d vol below 1y median · ATR risk 2% … |
| gen_5118 | survivor | 0.30 | 0.27 | 0.24 | 0.14 | -0.01 | 0.30 | 0.28 | 436% | 45 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_4500 | survivor | 0.29 | 0.27 | 0.24 | 0.16 | 0.02 | 0.30 | 0.26 | 419% | ~50 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_5160 | survivor | 0.29 | 0.28 | 0.27 | 0.25 | 0.21 | 0.28 | 0.23 | 152% | ~165 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_4502 | survivor | 0.29 | 0.26 | 0.24 | 0.16 | 0.03 | 0.28 | 0.28 | 425% | ~52 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_4982 | survivor | 0.28 | 0.26 | 0.24 | 0.19 | 0.10 | 0.27 | 0.28 | 284% | ~71 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… |
| gen_4956 | survivor | 0.27 | 0.22 | 0.17 | 0.02 | -0.23 | 0.26 | 0.24 | 1185% | 25 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… |
| gen_5157 | survivor | 0.27 | 0.25 | 0.23 | 0.17 | 0.07 | 0.26 | 0.28 | 473% | ~62 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_4847 | survivor | 0.26 | 0.25 | 0.24 | 0.21 | 0.16 | 0.27 | 0.19 | 203% | ~117 | Heikin-Ashi 3-bar trend · VIX below VIX3M · ATR risk 2% · time stop /… |
| gen_5108 | survivor | 0.26 | 0.22 | 0.18 | 0.06 | -0.13 | 0.25 | 0.18 | 685% | 30 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… |
| gen_5115 | survivor | 0.26 | 0.23 | 0.19 | 0.09 | -0.08 | 0.31 | 0.27 | 927% | 35 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5114 | survivor | 0.26 | 0.22 | 0.19 | 0.08 | -0.11 | 0.23 | 0.21 | 952% | 33 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… |
| gen_4957 | survivor | 0.25 | 0.22 | 0.19 | 0.08 | -0.09 | 0.21 | 0.24 | 1039% | 34 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… |
| gen_3469 | survivor | 0.25 | 0.22 | 0.19 | 0.11 | -0.03 | 0.27 | 0.30 | 396% | 40 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… |
| gen_4990 | survivor | 0.25 | 0.24 | 0.23 | 0.19 | 0.13 | 0.22 | 0.21 | 223% | ~98 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … |
| gen_4816 | survivor | 0.25 | 0.23 | 0.21 | 0.14 | 0.03 | 0.21 | 0.17 | 668% | ~53 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… |
| gen_5137 | survivor | 0.23 | 0.22 | 0.20 | 0.15 | 0.08 | 0.23 | 0.22 | 381% | ~71 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_4973 | survivor | 0.23 | 0.21 | 0.18 | 0.11 | -0.01 | 0.22 | 0.18 | 688% | 44 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… |
| gen_4679 | survivor | 0.22 | 0.21 | 0.19 | 0.15 | 0.08 | 0.19 | 0.17 | 359% | ~72 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… |
| gen_5211 | survivor | 0.22 | 0.20 | 0.18 | 0.14 | 0.05 | - | - | 392% | ~60 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5097 | survivor | 0.22 | 0.18 | 0.15 | 0.04 | -0.13 | 0.20 | 0.18 | 927% | 28 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… |
| gen_4970 | survivor | 0.21 | 0.19 | 0.17 | 0.12 | 0.04 | 0.16 | 0.16 | 287% | ~57 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… |
| gen_5106 | survivor | 0.21 | 0.17 | 0.12 | 0.00 | -0.19 | 0.19 | 0.18 | 598% | 23 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… |
| gen_5100 | survivor | 0.20 | 0.16 | 0.12 | 0.02 | -0.16 | 0.15 | 0.13 | 546% | 24 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… |
| gen_4207 | survivor | 0.19 | 0.18 | 0.16 | 0.11 | 0.03 | 0.14 | 0.12 | 209% | ~53 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… |
| gen_4943 | survivor | 0.19 | 0.16 | 0.13 | 0.03 | -0.13 | 0.18 | 0.20 | 1032% | 27 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · equal weight · tim… |
| gen_5210 | survivor | 0.19 | 0.17 | 0.15 | 0.10 | 0.02 | - | - | 272% | 50 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5125 | survivor | 0.19 | 0.17 | 0.15 | 0.10 | 0.02 | 0.20 | 0.22 | 266% | 49 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_4534 | survivor | 0.18 | 0.17 | 0.16 | 0.12 | 0.07 | 0.14 | 0.20 | 312% | ~71 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… |
| gen_5171 | survivor | 0.18 | 0.14 | 0.10 | -0.02 | -0.22 | - | - | 547% | 20 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · ATR risk 2% · sig… |
| gen_3969 | survivor | 0.17 | 0.15 | 0.13 | 0.07 | -0.04 | 0.18 | 0.14 | 313% | 37 | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15%… |
| gen_4178 | survivor | 0.15 | 0.12 | 0.09 | 0.01 | -0.14 | 0.11 | 0.12 | 684% | 23 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_5197 | survivor | 0.06 | 0.02 | -0.03 | -0.15 | -0.37 | - | - | 529% | 5 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_4249 | survivor | 0.04 | 0.00 | -0.03 | -0.14 | -0.33 | - | - | 685% | 2 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen-top-10 | blend | 0.34 | 0.30 | 0.27 | 0.17 | -0.01 | 0.30 | 0.30 | 623% | 46 | Survivors top 10, equal weight |
| gen-shares | blend | 0.33 | 0.28 | 0.24 | 0.11 | -0.12 | 0.29 | 0.30 | 769% | 34 | Survivors (shares) at 1x |
| gen-top-5 | blend | 0.32 | 0.29 | 0.25 | 0.15 | -0.02 | 0.33 | 0.31 | 721% | 44 | Survivors top 5, equal weight |
| gen-top-20 | blend | 0.32 | 0.28 | 0.25 | 0.16 | 0.01 | 0.29 | 0.29 | 512% | 48 | Survivors top 20, equal weight |
| gen-family | blend | 0.31 | 0.27 | 0.23 | 0.13 | -0.05 | 0.27 | 0.28 | 747% | 40 | Survivors family-balanced |
| gen-decorrelated | blend | 0.28 | 0.24 | 0.20 | 0.08 | -0.12 | 0.27 | 0.26 | 595% | 33 | Survivors decorrelated |
| gen-lev2 | blend | 0.26 | 0.22 | 0.17 | 0.04 | -0.19 | 0.28 | 0.30 | 1564% | 27 | Survivors (shares) at 2x |
| gen-vol20 | blend | 0.25 | 0.21 | 0.16 | 0.02 | -0.21 | 0.27 | 0.28 | 1573% | 25 | Survivors (shares), vol target 20% |
| gen-vol25-brake | blend | 0.25 | 0.20 | 0.15 | 0.01 | -0.20 | 0.28 | 0.28 | 1578% | 24 | Survivors (shares), vol target 25%, braked |
| gen-lev2-brake | blend | 0.24 | 0.20 | 0.15 | 0.01 | -0.21 | 0.28 | 0.28 | 1576% | 24 | Survivors (shares) at 2x, braked |
| gen-risk-off | blend | 0.11 | -0.09 | -0.31 | -0.85 | -1.66 | 0.15 | 0.06 | 2938% | 2 | Survivors with diversified risk-off |
| gen-core-satellite | blend | 0.04 | -0.05 | -0.16 | -0.47 | -0.98 | 0.04 | 0.03 | 1644% | 1 | Generated survivors core and satellite (60/40) |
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
| gen-family | 746% | 729% | 0% | 0% | 0% | 16% | 0% | 98% |
| gen-top-5 | 733% | 720% | 0% | 0% | 0% | 14% | 0% | 98% |
| gen-top-10 | 635% | 621% | 0% | 0% | 0% | 15% | 0% | 98% |
| gen-top-20 | 524% | 509% | 0% | 0% | 0% | 14% | 0% | 97% |
| gen-shares | 776% | 760% | 0% | 0% | 0% | 16% | 0% | 98% |
| gen-decorrelated | 599% | 584% | 0% | 0% | 0% | 15% | 0% | 97% |
| gen-lev2 | 1577% | 1521% | 0% | 0% | 0% | 56% | 0% | 96% |
| gen-vol20 | 1580% | 1435% | 0% | 0% | 0% | 145% | 0% | 91% |
| gen-vol25-brake | 1581% | 1445% | 0% | 0% | 0% | 93% | 43% | 91% |
| gen-lev2-brake | 1585% | 1485% | 0% | 0% | 0% | 53% | 47% | 94% |
| gen-core-satellite | 1691% | 904% | 768% | 0% | 0% | 19% | 0% | 53% |
| gen-risk-off | 2653% | 668% | 1459% | 442% | 0% | 84% | 0% | 25% |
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

- **screen** (hold SPY 0.41): top-5 survivors (picked on the screen) median Sharpe 0.72 at +0, 0.68 at +10, 0.58 at +25 bps, 0.71 one day late; best blend gen-family 0.81 / 0.75 / 0.64 / 0.81; best template levered-trend-rider 0.36 / 0.14 / -0.18 / 0.37. Above SPY: survivors 50 of 50 at +0, 49 at +10, 44 at +25; templates 0 of 19 at +0, 0 at +10.
- **chained** (hold SPY 0.02): top-5 survivors (picked on the screen) median Sharpe 0.27 at +0, 0.22 at +10, 0.09 at +25 bps, 0.28 one day late; best blend gen-family 0.31 / 0.23 / 0.13 / 0.27; best template levered-trend-rider 0.11 / -0.12 / -0.47 / 0.18. Above SPY: survivors 50 of 50 at +0, 48 at +10, 43 at +25; templates 11 of 19 at +0, 1 at +10.
- Break-even on the screen (added bps per side where Sharpe meets hold SPY's): survivors median 48 (range 8 to ~151). Turnover medians: survivors 450%, blends 1176%, templates 3082% a year. Cost drag is about turnover x total bps per side.
