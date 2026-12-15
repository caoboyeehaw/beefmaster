# Trading costs and execution delay (SYNTHETIC)

**SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (the `bm-lab stress` scenarios, the `unseen` shapes and chained regimes); none has been checked on real bars. Paper backtests only.

Command: `bm-lab generate --costs` (167 s). Rows: buy-and-hold SPY and QQQ, 50 survivors, 12 survivor blends, 20 allocator templates.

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
| SPY, QQQ | 2 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.00 | -0.00 | 35% | - |
| top 5 survivors (screen) | 5 | 0.71 | 0.69 | 0.67 | 0.57 | 0.39 | 0.01 | 0.01 | 882% | 48 |
| all survivors | 50 | 0.62 | 0.60 | 0.58 | 0.51 | 0.40 | 0.01 | 0.01 | 469% | 49 |
| survivor blends | 12 | 0.74 | 0.69 | 0.64 | 0.49 | 0.24 | -0.00 | 0.01 | 1276% | 37 |
| allocator templates | 20 | 0.38 | 0.29 | 0.18 | -0.04 | -0.42 | 0.01 | 0.01 | 2906% | 0 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-qqq | reference | 0.42 | 0.42 | 0.42 | 0.42 | 0.42 | 0.42 | 0.42 | 35% | >200 | hold QQQ |
| hold-spy | reference | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 0.41 | 35% | ref | hold SPY |
| gen_4957 | survivor | 0.75 | 0.72 | 0.68 | 0.57 | 0.39 | 0.74 | 0.72 | 1034% | 48 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… |
| gen_5157 | survivor | 0.72 | 0.70 | 0.68 | 0.63 | 0.53 | 0.73 | 0.72 | 497% | ~81 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5115 | survivor | 0.71 | 0.68 | 0.65 | 0.54 | 0.38 | 0.69 | 0.68 | 903% | 45 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5113 | survivor | 0.71 | 0.66 | 0.60 | 0.45 | 0.19 | 0.70 | 0.69 | 882% | 29 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5135 | survivor | 0.70 | 0.69 | 0.67 | 0.63 | 0.56 | 0.69 | 0.72 | 289% | ~102 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5111 | survivor | 0.69 | 0.65 | 0.62 | 0.52 | 0.35 | 0.67 | 0.69 | 544% | 42 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… |
| gen_4982 | survivor | 0.68 | 0.66 | 0.64 | 0.59 | 0.49 | 0.67 | 0.63 | 294% | ~73 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… |
| gen_5160 | survivor | 0.68 | 0.67 | 0.66 | 0.63 | 0.59 | 0.66 | 0.68 | 160% | ~145 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_5097 | survivor | 0.68 | 0.64 | 0.61 | 0.51 | 0.35 | 0.66 | 0.67 | 919% | 41 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… |
| gen_4501 | survivor | 0.67 | 0.63 | 0.58 | 0.45 | 0.24 | 0.64 | 0.62 | 718% | 30 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_4534 | survivor | 0.67 | 0.65 | 0.64 | 0.61 | 0.55 | 0.64 | 0.63 | 327% | ~114 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… |
| gen_4990 | survivor | 0.66 | 0.65 | 0.64 | 0.60 | 0.54 | 0.68 | 0.67 | 235% | ~106 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … |
| gen_4178 | survivor | 0.65 | 0.62 | 0.59 | 0.50 | 0.35 | 0.65 | 0.65 | 667% | 41 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_4544 | survivor | 0.65 | 0.64 | 0.62 | 0.58 | 0.52 | 0.63 | 0.60 | 234% | ~93 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_3224 | survivor | 0.65 | 0.62 | 0.58 | 0.49 | 0.34 | 0.64 | 0.65 | 865% | 39 | Sector momentum 63d top 3 · VIX below VIX3M · vol target 20% · signal… |
| gen_5125 | survivor | 0.64 | 0.63 | 0.61 | 0.56 | 0.47 | 0.64 | 0.64 | 273% | ~68 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_4973 | survivor | 0.64 | 0.62 | 0.60 | 0.53 | 0.42 | 0.64 | 0.66 | 702% | ~52 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… |
| gen_4525 | survivor | 0.64 | 0.61 | 0.59 | 0.51 | 0.38 | 0.61 | 0.61 | 755% | 44 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_4816 | survivor | 0.64 | 0.62 | 0.60 | 0.53 | 0.43 | 0.64 | 0.65 | 709% | ~54 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… |
| gen_4526 | survivor | 0.64 | 0.62 | 0.60 | 0.55 | 0.45 | 0.61 | 0.60 | 495% | ~62 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_3469 | survivor | 0.64 | 0.61 | 0.57 | 0.48 | 0.32 | 0.63 | 0.64 | 411% | 36 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… |
| gen_5154 | survivor | 0.63 | 0.62 | 0.60 | 0.55 | 0.47 | 0.63 | 0.62 | 271% | ~68 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… |
| gen_5134 | survivor | 0.63 | 0.61 | 0.59 | 0.53 | 0.44 | 0.62 | 0.64 | 275% | ~59 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… |
| gen_5112 | survivor | 0.63 | 0.50 | 0.38 | 0.01 | -0.59 | 0.63 | 0.66 | 2023% | 9 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5138 | survivor | 0.62 | 0.61 | 0.59 | 0.54 | 0.45 | 0.59 | 0.60 | 249% | ~63 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4207 | survivor | 0.62 | 0.60 | 0.59 | 0.54 | 0.45 | 0.62 | 0.60 | 214% | ~64 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… |
| gen_4679 | survivor | 0.61 | 0.60 | 0.59 | 0.55 | 0.48 | 0.60 | 0.60 | 376% | ~77 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… |
| gen_5210 | survivor | 0.61 | 0.60 | 0.58 | 0.52 | 0.43 | - | - | 289% | ~55 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5197 | survivor | 0.61 | 0.56 | 0.52 | 0.40 | 0.18 | - | - | 537% | 24 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_5155 | survivor | 0.61 | 0.57 | 0.53 | 0.42 | 0.23 | 0.60 | 0.63 | 649% | 26 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_4970 | survivor | 0.61 | 0.59 | 0.57 | 0.51 | 0.41 | 0.62 | 0.62 | 311% | ~52 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… |
| gen_4500 | survivor | 0.60 | 0.58 | 0.55 | 0.46 | 0.32 | 0.60 | 0.63 | 436% | 35 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_5116 | survivor | 0.60 | 0.55 | 0.49 | 0.32 | 0.05 | 0.61 | 0.61 | 691% | 17 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4956 | survivor | 0.60 | 0.55 | 0.50 | 0.36 | 0.11 | 0.61 | 0.61 | 1156% | 20 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… |
| gen_3506 | survivor | 0.59 | 0.54 | 0.50 | 0.37 | 0.14 | - | - | 489% | 20 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-… |
| gen_2700 | survivor | 0.59 | 0.57 | 0.56 | 0.51 | 0.42 | 0.59 | 0.59 | 338% | ~54 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares … |
| gen_4502 | survivor | 0.59 | 0.57 | 0.54 | 0.47 | 0.34 | 0.59 | 0.60 | 448% | 37 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_4496 | survivor | 0.59 | 0.56 | 0.53 | 0.44 | 0.29 | 0.56 | 0.55 | 569% | 30 | Aroon(25) up over down · no filter · ATR risk 2% · signal flip · QQQ … |
| gen_4846 | survivor | 0.59 | 0.57 | 0.56 | 0.51 | 0.43 | 0.58 | 0.58 | 200% | ~57 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… |
| gen_4545 | survivor | 0.59 | 0.58 | 0.57 | 0.54 | 0.50 | 0.58 | 0.58 | 177% | ~97 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_5114 | survivor | 0.59 | 0.55 | 0.51 | 0.40 | 0.22 | 0.57 | 0.56 | 938% | 24 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… |
| gen_5108 | survivor | 0.59 | 0.55 | 0.51 | 0.40 | 0.21 | 0.57 | 0.56 | 714% | 24 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… |
| gen_5118 | survivor | 0.58 | 0.54 | 0.51 | 0.40 | 0.23 | 0.57 | 0.58 | 450% | 24 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_3950 | survivor | 0.58 | 0.57 | 0.55 | 0.51 | 0.45 | 0.56 | 0.53 | 176% | ~67 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% … |
| gen_5096 | survivor | 0.58 | 0.54 | 0.50 | 0.39 | 0.21 | 0.58 | 0.61 | 971% | 23 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · equal weight · time sto… |
| gen_2725 | survivor | 0.58 | 0.57 | 0.56 | 0.54 | 0.51 | 0.57 | 0.57 | 144% | ~116 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQ… |
| gen_4516 | survivor | 0.58 | 0.56 | 0.54 | 0.49 | 0.40 | 0.55 | 0.54 | 405% | 49 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 20%… |
| gen_5195 | survivor | 0.58 | 0.53 | 0.49 | 0.36 | 0.14 | - | - | 927% | 19 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · ATR tr… |
| gen_5106 | survivor | 0.57 | 0.54 | 0.50 | 0.40 | 0.22 | 0.55 | 0.56 | 619% | 23 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… |
| gen_5149 | survivor | 0.57 | 0.56 | 0.54 | 0.50 | 0.43 | 0.58 | 0.57 | 318% | ~57 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen-family | blend | 0.80 | 0.77 | 0.73 | 0.62 | 0.45 | 0.80 | 0.79 | 781% | ~55 | Survivors family-balanced |
| gen-top-5 | blend | 0.78 | 0.75 | 0.71 | 0.61 | 0.44 | 0.77 | 0.76 | 732% | ~55 | Survivors top 5, equal weight |
| gen-top-10 | blend | 0.78 | 0.74 | 0.71 | 0.61 | 0.44 | 0.76 | 0.76 | 635% | ~55 | Survivors top 10, equal weight |
| gen-top-20 | blend | 0.77 | 0.74 | 0.71 | 0.62 | 0.47 | 0.76 | 0.76 | 589% | ~61 | Survivors top 20, equal weight |
| gen-shares | blend | 0.77 | 0.72 | 0.67 | 0.52 | 0.28 | 0.76 | 0.76 | 864% | 37 | Survivors (shares) at 1x |
| gen-decorrelated | blend | 0.76 | 0.72 | 0.68 | 0.57 | 0.37 | 0.76 | 0.75 | 612% | 45 | Survivors decorrelated |
| gen-lev2 | blend | 0.71 | 0.66 | 0.61 | 0.46 | 0.21 | 0.76 | 0.76 | 1753% | 30 | Survivors (shares) at 2x |
| gen-vol20 | blend | 0.71 | 0.66 | 0.60 | 0.45 | 0.19 | 0.76 | 0.76 | 1746% | 29 | Survivors (shares), vol target 20% |
| gen-lev2-brake | blend | 0.69 | 0.64 | 0.59 | 0.41 | 0.15 | 0.74 | 0.74 | 1761% | 25 | Survivors (shares) at 2x, braked |
| gen-vol25-brake | blend | 0.68 | 0.64 | 0.59 | 0.42 | 0.15 | 0.73 | 0.74 | 1744% | 26 | Survivors (shares), vol target 25%, braked |
| gen-core-satellite | blend | 0.32 | 0.21 | 0.11 | -0.20 | -0.69 | 0.32 | 0.32 | 1688% | below | Generated survivors core and satellite (60/40) |
| gen-risk-off | blend | 0.27 | 0.10 | -0.07 | -0.54 | -1.23 | 0.29 | 0.25 | 2631% | below | Survivors with diversified risk-off |
| survivor-pool-top-30-equal-weight | template | 0.76 | 0.73 | 0.70 | 0.60 | 0.44 | 0.75 | 0.75 | 572% | ~54 | Survivor pool (top 30, equal weight) |
| capped-family-balanced | template | 0.58 | 0.51 | 0.44 | 0.25 | -0.06 | 0.54 | 0.54 | 2735% | 13 | Capped family-balanced |
| risk-balanced-momentum | template | 0.57 | 0.51 | 0.44 | 0.23 | -0.09 | 0.54 | 0.54 | 3110% | 12 | Risk-balanced momentum |
| family-balanced-aggressive | template | 0.49 | 0.41 | 0.33 | 0.08 | -0.31 | 0.44 | 0.44 | 3170% | 5 | Family-balanced aggressive |
| three-state-market-regime | template | 0.46 | 0.31 | 0.16 | -0.29 | -1.02 | 0.52 | 0.49 | 8380% | 2 | Three-state market regime |
| slow-family-balanced-aggressive | template | 0.45 | 0.41 | 0.37 | 0.24 | 0.04 | 0.44 | 0.43 | 1603% | 5 | Slow family-balanced aggressive |
| credit-confirmed-trend | template | 0.43 | 0.34 | 0.26 | 0.00 | -0.41 | 0.41 | 0.42 | 4129% | 1 | Credit-confirmed trend |
| momentum-basket | template | 0.41 | 0.35 | 0.29 | 0.11 | -0.18 | 0.42 | 0.39 | 2958% | 0 | Momentum basket |
| call-overwriter | template | 0.40 | 0.37 | 0.34 | 0.26 | 0.12 | 0.38 | 0.38 | 1060% | below | Call overwriter |
| levered-trend-rider | template | 0.38 | 0.26 | 0.15 | -0.16 | -0.65 | 0.37 | 0.36 | 8281% | below | Levered trend rider |
| slow-levered-trend-rider | template | 0.38 | 0.35 | 0.32 | 0.24 | 0.10 | 0.38 | 0.39 | 1984% | below | Slow levered trend rider |
| crash-aware-core-and-satellite-60-40 | template | 0.36 | 0.28 | 0.20 | -0.03 | -0.42 | 0.35 | 0.36 | 1823% | below | Crash-aware core and satellite (60/40) |
| core-and-satellite-60-40 | template | 0.35 | 0.24 | 0.12 | -0.22 | -0.77 | 0.34 | 0.33 | 4416% | below | Core and satellite (60/40) |
| generated-survivors-core-and-satellite-60-40 | template | 0.32 | 0.22 | 0.12 | -0.17 | -0.64 | 0.32 | 0.31 | 1704% | below | Generated survivors core and satellite (60/40) |
| aggressive-with-diversified-risk-off | template | 0.32 | 0.20 | 0.08 | -0.26 | -0.77 | 0.32 | 0.31 | 8385% | below | Aggressive with diversified risk-off |
| crash-aware-capped | template | 0.31 | 0.20 | 0.09 | -0.24 | -0.76 | 0.31 | 0.31 | 2854% | below | Crash-aware capped |
| slow-generated-survivors-core-and-satellite | template | 0.31 | 0.23 | 0.16 | -0.06 | -0.41 | 0.31 | 0.31 | 1259% | below | Slow generated survivors core and satellite |
| guarded-core-and-satellite-60-40 | template | 0.29 | 0.19 | 0.09 | -0.21 | -0.69 | 0.29 | 0.29 | 3495% | below | Guarded core and satellite (60/40) |
| crash-aware-leverage | template | 0.27 | 0.16 | 0.06 | -0.24 | -0.71 | 0.25 | 0.25 | 2778% | below | Crash-aware leverage |
| guarded-aggressive | template | 0.22 | 0.12 | 0.02 | -0.26 | -0.71 | 0.22 | 0.20 | 6368% | below | Guarded aggressive |

## Chained 20-year paths (median Sharpe)

Group medians: Sharpe at each added cost (on time), Sharpe lost to a 1- and 2-day delay (+0 bps), turnover and break-even.

| group | rows | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | loss 1d | loss 2d | turnover / yr | break-even |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| SPY, QQQ | 2 | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.00 | 0.00 | 5% | - |
| top 5 survivors (screen) | 5 | 0.30 | 0.28 | 0.26 | 0.16 | -0.01 | 0.02 | 0.04 | 837% | 44 |
| all survivors | 50 | 0.28 | 0.25 | 0.23 | 0.14 | 0.02 | 0.02 | 0.04 | 450% | 48 |
| survivor blends | 12 | 0.29 | 0.24 | 0.19 | 0.05 | -0.19 | 0.01 | 0.04 | 1242% | 30 |
| allocator templates | 20 | 0.19 | 0.10 | 0.02 | -0.24 | -0.66 | 0.01 | 0.04 | 2995% | 10 |

Every row (Sharpe; `Nd late` at +0 bps):

| row | kind | +0 bps | +5 bps | +10 bps | +25 bps | +50 bps | 1d late | 2d late | turnover / yr | break-even (added bps) | label |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| hold-spy | reference | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 5% | ref | hold SPY |
| hold-qqq | reference | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.03 | 0.02 | 5% | below | hold QQQ |
| gen_5116 | survivor | 0.39 | 0.33 | 0.28 | 0.13 | -0.14 | 0.33 | 0.34 | 663% | 34 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_5112 | survivor | 0.38 | 0.26 | 0.13 | -0.26 | -0.91 | 0.35 | 0.27 | 1949% | 14 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_4545 | survivor | 0.38 | 0.37 | 0.36 | 0.33 | 0.28 | 0.33 | 0.26 | 169% | ~174 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_5154 | survivor | 0.38 | 0.36 | 0.34 | 0.29 | 0.21 | 0.36 | 0.32 | 257% | ~102 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · ATR tr… |
| gen_4501 | survivor | 0.36 | 0.32 | 0.27 | 0.13 | -0.10 | 0.38 | 0.35 | 688% | 36 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_5118 | survivor | 0.36 | 0.33 | 0.29 | 0.18 | -0.00 | 0.36 | 0.35 | 440% | 45 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_5155 | survivor | 0.36 | 0.32 | 0.28 | 0.17 | -0.02 | 0.36 | 0.26 | 623% | 44 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · chandelie… |
| gen_4526 | survivor | 0.35 | 0.33 | 0.31 | 0.26 | 0.16 | 0.30 | 0.25 | 460% | ~85 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_4544 | survivor | 0.35 | 0.33 | 0.32 | 0.28 | 0.21 | 0.36 | 0.34 | 224% | ~113 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · signal flip … |
| gen_5113 | survivor | 0.35 | 0.30 | 0.24 | 0.09 | -0.17 | 0.31 | 0.31 | 837% | 30 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · signal fl… |
| gen_5149 | survivor | 0.34 | 0.33 | 0.31 | 0.27 | 0.20 | 0.31 | 0.27 | 310% | ~107 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_4846 | survivor | 0.34 | 0.32 | 0.31 | 0.27 | 0.19 | 0.32 | 0.25 | 190% | ~101 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-t… |
| gen_5138 | survivor | 0.34 | 0.32 | 0.30 | 0.25 | 0.16 | 0.32 | 0.28 | 241% | ~89 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target … |
| gen_5134 | survivor | 0.34 | 0.32 | 0.30 | 0.24 | 0.14 | 0.29 | 0.27 | 266% | ~76 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · profit… |
| gen_5115 | survivor | 0.34 | 0.30 | 0.27 | 0.16 | -0.01 | 0.36 | 0.28 | 918% | 44 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_2700 | survivor | 0.33 | 0.31 | 0.29 | 0.23 | 0.13 | 0.30 | 0.24 | 314% | ~75 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares … |
| gen_5160 | survivor | 0.33 | 0.32 | 0.31 | 0.28 | 0.24 | 0.28 | 0.25 | 152% | ~167 | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · ATR risk 2%… |
| gen_3224 | survivor | 0.32 | 0.29 | 0.25 | 0.16 | -0.01 | 0.33 | 0.31 | 856% | 44 | Sector momentum 63d top 3 · VIX below VIX3M · vol target 20% · signal… |
| gen_2725 | survivor | 0.32 | 0.31 | 0.30 | 0.28 | 0.24 | 0.31 | 0.28 | 138% | ~188 | TSMOM 63d · VIX below VIX3M · ATR risk 2% · signal flip · 3x QQQ (TQQ… |
| gen_4525 | survivor | 0.31 | 0.29 | 0.26 | 0.18 | 0.03 | 0.32 | 0.35 | 673% | ~51 | Aroon(25) up over down · HYG/IEF above 50d SMA · vol target 20% · pro… |
| gen_5111 | survivor | 0.31 | 0.27 | 0.24 | 0.15 | -0.01 | 0.29 | 0.25 | 502% | 43 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 10% · drawdo… |
| gen_5157 | survivor | 0.30 | 0.28 | 0.26 | 0.21 | 0.11 | 0.29 | 0.23 | 470% | ~71 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 20% · … |
| gen_5114 | survivor | 0.30 | 0.26 | 0.23 | 0.11 | -0.07 | 0.29 | 0.28 | 946% | 36 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · equal weight · ch… |
| gen_5135 | survivor | 0.29 | 0.28 | 0.26 | 0.22 | 0.15 | 0.28 | 0.26 | 271% | ~91 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_4500 | survivor | 0.29 | 0.26 | 0.23 | 0.15 | 0.00 | 0.28 | 0.28 | 417% | 45 | Aroon(25) up over down · VIX below VIX3M · vol target 10% · profit-ta… |
| gen_4502 | survivor | 0.28 | 0.25 | 0.23 | 0.15 | 0.02 | 0.23 | 0.22 | 426% | 48 | Aroon(25) up over down · VIX below VIX3M · ATR risk 2% · time stop · … |
| gen_4956 | survivor | 0.28 | 0.23 | 0.18 | 0.03 | -0.22 | 0.26 | 0.25 | 1186% | 25 | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop… |
| gen_4982 | survivor | 0.26 | 0.24 | 0.23 | 0.17 | 0.09 | 0.25 | 0.23 | 284% | ~67 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 10% · p… |
| gen_3950 | survivor | 0.26 | 0.24 | 0.23 | 0.19 | 0.12 | 0.23 | 0.22 | 164% | ~82 | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% … |
| gen_4679 | survivor | 0.26 | 0.25 | 0.23 | 0.19 | 0.13 | 0.22 | 0.15 | 358% | ~89 | Ichimoku 9/26/52 above cloud · VIX below VIX3M · vol target 20% · pro… |
| gen_4990 | survivor | 0.26 | 0.24 | 0.23 | 0.20 | 0.14 | 0.22 | 0.22 | 223% | ~95 | 3/10 oscillator momentum · VIX below VIX3M · ATR risk 2% · time stop … |
| gen_5096 | survivor | 0.26 | 0.22 | 0.18 | 0.07 | -0.11 | 0.22 | 0.22 | 970% | 31 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · equal weight · time sto… |
| gen_5108 | survivor | 0.25 | 0.21 | 0.17 | 0.04 | -0.16 | 0.24 | 0.20 | 684% | 26 | Kaufman AMA 10/2/30 trend · no filter · ATR risk 2% · chandelier 3x A… |
| gen_4816 | survivor | 0.24 | 0.22 | 0.20 | 0.14 | 0.03 | 0.20 | 0.16 | 669% | 49 | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 20% · profit-t… |
| gen_4973 | survivor | 0.24 | 0.22 | 0.20 | 0.13 | 0.02 | 0.23 | 0.20 | 686% | 48 | 3/10 oscillator momentum · HYG/IEF above 50d SMA · vol target 20% · A… |
| gen_4957 | survivor | 0.23 | 0.20 | 0.16 | 0.06 | -0.11 | 0.21 | 0.23 | 1040% | 29 | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-… |
| gen_3469 | survivor | 0.23 | 0.20 | 0.17 | 0.09 | -0.04 | 0.24 | 0.25 | 397% | 36 | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · p… |
| gen_5125 | survivor | 0.21 | 0.19 | 0.18 | 0.13 | 0.04 | 0.21 | 0.24 | 264% | ~53 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_5210 | survivor | 0.21 | 0.19 | 0.18 | 0.13 | 0.04 | - | - | 271% | ~54 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · ATR risk 2% · time stop… |
| gen_5106 | survivor | 0.21 | 0.17 | 0.13 | 0.02 | -0.16 | 0.19 | 0.15 | 597% | 24 | Kaufman AMA 10/2/30 trend · no filter · vol target 10% · ATR trail 3x… |
| gen_5195 | survivor | 0.21 | 0.16 | 0.11 | -0.03 | -0.26 | - | - | 930% | 19 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · ATR tr… |
| gen_4496 | survivor | 0.20 | 0.17 | 0.14 | 0.04 | -0.12 | 0.24 | 0.24 | 546% | 27 | Aroon(25) up over down · no filter · ATR risk 2% · signal flip · QQQ … |
| gen_4970 | survivor | 0.20 | 0.19 | 0.16 | 0.11 | 0.03 | 0.16 | 0.16 | 287% | 49 | 3/10 oscillator momentum · VIX below VIX3M · vol target 10% · drawdow… |
| gen_5097 | survivor | 0.19 | 0.16 | 0.13 | 0.03 | -0.14 | 0.21 | 0.19 | 925% | 25 | Kaufman AMA 10/2/30 trend · VIX below VIX3M · vol target 20% · profit… |
| gen_4516 | survivor | 0.18 | 0.16 | 0.15 | 0.10 | 0.02 | 0.17 | 0.12 | 402% | 48 | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 20%… |
| gen_4207 | survivor | 0.18 | 0.16 | 0.14 | 0.09 | 0.01 | 0.15 | 0.16 | 208% | 43 | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · pr… |
| gen_4178 | survivor | 0.17 | 0.14 | 0.11 | 0.01 | -0.13 | 0.13 | 0.15 | 685% | 22 | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-t… |
| gen_4534 | survivor | 0.16 | 0.15 | 0.14 | 0.10 | 0.05 | 0.16 | 0.19 | 314% | ~57 | Aroon(25) up over down · VIX below VIX3M · vol target 20% · profit-ta… |
| gen_5197 | survivor | 0.06 | 0.01 | -0.03 | -0.16 | -0.36 | - | - | 522% | 3 | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · … |
| gen_3506 | survivor | 0.04 | -0.01 | -0.05 | -0.18 | -0.36 | - | - | 467% | 1 | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-… |
| gen-top-5 | blend | 0.36 | 0.33 | 0.29 | 0.19 | 0.01 | 0.32 | 0.31 | 719% | 47 | Survivors top 5, equal weight |
| gen-shares | blend | 0.36 | 0.31 | 0.26 | 0.11 | -0.15 | 0.32 | 0.29 | 847% | 33 | Survivors (shares) at 1x |
| gen-top-10 | blend | 0.35 | 0.32 | 0.29 | 0.18 | 0.01 | 0.31 | 0.32 | 620% | 47 | Survivors top 10, equal weight |
| gen-family | blend | 0.34 | 0.31 | 0.27 | 0.16 | -0.02 | 0.31 | 0.31 | 779% | 43 | Survivors family-balanced |
| gen-top-20 | blend | 0.34 | 0.31 | 0.28 | 0.18 | 0.02 | 0.31 | 0.30 | 571% | 49 | Survivors top 20, equal weight |
| gen-lev2 | blend | 0.29 | 0.24 | 0.19 | 0.04 | -0.23 | 0.32 | 0.29 | 1719% | 25 | Survivors (shares) at 2x |
| gen-vol25-brake | blend | 0.29 | 0.22 | 0.15 | -0.01 | -0.24 | 0.32 | 0.30 | 1723% | 21 | Survivors (shares), vol target 25%, braked |
| gen-lev2-brake | blend | 0.29 | 0.22 | 0.15 | -0.00 | -0.23 | 0.32 | 0.31 | 1724% | 22 | Survivors (shares) at 2x, braked |
| gen-vol20 | blend | 0.28 | 0.23 | 0.18 | 0.03 | -0.24 | 0.31 | 0.28 | 1728% | 24 | Survivors (shares), vol target 20% |
| gen-decorrelated | blend | 0.28 | 0.24 | 0.20 | 0.07 | -0.13 | 0.26 | 0.24 | 612% | 30 | Survivors decorrelated |
| gen-risk-off | blend | 0.16 | -0.02 | -0.19 | -0.75 | -1.51 | 0.16 | 0.13 | 2902% | 4 | Survivors with diversified risk-off |
| gen-core-satellite | blend | 0.11 | 0.01 | -0.08 | -0.38 | -0.89 | 0.13 | 0.11 | 1637% | 4 | Generated survivors core and satellite (60/40) |
| survivor-pool-top-30-equal-weight | template | 0.34 | 0.31 | 0.27 | 0.17 | 0.00 | 0.30 | 0.29 | 554% | 46 | Survivor pool (top 30, equal weight) |
| crash-aware-capped | template | 0.27 | 0.15 | 0.04 | -0.32 | -0.90 | 0.25 | 0.22 | 3076% | 10 | Crash-aware capped |
| three-state-market-regime | template | 0.25 | 0.10 | -0.06 | -0.53 | -1.25 | 0.21 | 0.19 | 8099% | 7 | Three-state market regime |
| momentum-basket | template | 0.24 | 0.17 | 0.10 | -0.09 | -0.40 | 0.22 | 0.18 | 3094% | 16 | Momentum basket |
| guarded-aggressive | template | 0.23 | 0.14 | 0.04 | -0.25 | -0.71 | 0.23 | 0.19 | 6416% | 10 | Guarded aggressive |
| crash-aware-core-and-satellite-60-40 | template | 0.21 | 0.14 | 0.06 | -0.17 | -0.55 | 0.20 | 0.20 | 1738% | 12 | Crash-aware core and satellite (60/40) |
| capped-family-balanced | template | 0.21 | 0.16 | 0.11 | -0.10 | -0.45 | 0.20 | 0.15 | 2575% | 16 | Capped family-balanced |
| slow-generated-survivors-core-and-satellite | template | 0.19 | 0.11 | 0.04 | -0.19 | -0.54 | 0.17 | 0.16 | 1199% | 10 | Slow generated survivors core and satellite |
| guarded-core-and-satellite-60-40 | template | 0.19 | 0.10 | 0.01 | -0.27 | -0.75 | 0.22 | 0.15 | 3346% | 9 | Guarded core and satellite (60/40) |
| risk-balanced-momentum | template | 0.19 | 0.11 | 0.04 | -0.18 | -0.55 | 0.18 | 0.16 | 2905% | 10 | Risk-balanced momentum |
| generated-survivors-core-and-satellite-60-40 | template | 0.19 | 0.08 | -0.02 | -0.33 | -0.83 | 0.19 | 0.16 | 1633% | 7 | Generated survivors core and satellite (60/40) |
| credit-confirmed-trend | template | 0.16 | 0.09 | 0.01 | -0.23 | -0.61 | 0.17 | 0.14 | 3862% | 9 | Credit-confirmed trend |
| slow-levered-trend-rider | template | 0.16 | 0.13 | 0.11 | 0.03 | -0.10 | 0.17 | 0.14 | 1969% | 26 | Slow levered trend rider |
| core-and-satellite-60-40 | template | 0.15 | 0.04 | -0.07 | -0.41 | -0.89 | 0.13 | 0.11 | 4111% | 5 | Core and satellite (60/40) |
| crash-aware-leverage | template | 0.15 | 0.03 | -0.07 | -0.38 | -0.89 | 0.15 | 0.15 | 3015% | 5 | Crash-aware leverage |
| aggressive-with-diversified-risk-off | template | 0.14 | 0.02 | -0.11 | -0.46 | -0.90 | 0.19 | 0.13 | 8337% | 4 | Aggressive with diversified risk-off |
| levered-trend-rider | template | 0.14 | 0.02 | -0.09 | -0.42 | -0.86 | 0.21 | 0.12 | 8133% | 5 | Levered trend rider |
| slow-family-balanced-aggressive | template | 0.13 | 0.10 | 0.06 | -0.05 | -0.24 | 0.09 | 0.09 | 1412% | 14 | Slow family-balanced aggressive |
| family-balanced-aggressive | template | 0.13 | 0.04 | -0.05 | -0.31 | -0.72 | 0.11 | 0.07 | 2975% | 6 | Family-balanced aggressive |
| call-overwriter | template | 0.00 | -0.04 | -0.07 | -0.17 | -0.32 | -0.02 | -0.06 | 1014% | below | Call overwriter |

## Turnover by source (screening paths, +0 bps, on time)

Turnover per year of each row with an allocator, split by where it comes from: `own` = its strategies' own trading, weighted by the capital each holds; the allocator's moves between strategies when the split is set: `trend` = a regime switch on SPY crossing its SMA, `vix` = on the VIX level, `signals` = on the credit, VIX term-structure or breadth filters or the three-state risk score, `rebalance` = a scheduled trade back to target, `guard` = the drawdown guard tripping or releasing. Parts add up to the total. Mean over paths.

| row | total | own | trend | vix | signals | rebalance | guard | own share |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| gen-family | 781% | 763% | 0% | 0% | 0% | 18% | 0% | 98% |
| gen-top-5 | 732% | 719% | 0% | 0% | 0% | 14% | 0% | 98% |
| gen-top-10 | 635% | 622% | 0% | 0% | 0% | 13% | 0% | 98% |
| gen-top-20 | 589% | 573% | 0% | 0% | 0% | 16% | 0% | 97% |
| gen-shares | 864% | 851% | 0% | 0% | 0% | 14% | 0% | 98% |
| gen-decorrelated | 612% | 596% | 0% | 0% | 0% | 17% | 0% | 97% |
| gen-lev2 | 1753% | 1702% | 0% | 0% | 0% | 51% | 0% | 97% |
| gen-vol20 | 1746% | 1624% | 0% | 0% | 0% | 122% | 0% | 93% |
| gen-lev2-brake | 1761% | 1677% | 0% | 0% | 0% | 49% | 36% | 95% |
| gen-vol25-brake | 1744% | 1625% | 0% | 0% | 0% | 84% | 35% | 93% |
| gen-core-satellite | 1688% | 912% | 757% | 0% | 0% | 19% | 0% | 54% |
| gen-risk-off | 2631% | 667% | 1424% | 458% | 0% | 83% | 0% | 25% |
| survivor-pool-top-30-equal-weight | 572% | 557% | 0% | 0% | 0% | 15% | 0% | 97% |
| capped-family-balanced | 2735% | 822% | 1892% | 0% | 0% | 20% | 0% | 30% |
| risk-balanced-momentum | 3110% | 1169% | 1888% | 0% | 0% | 46% | 7% | 38% |
| family-balanced-aggressive | 3170% | 1253% | 1892% | 0% | 0% | 25% | 0% | 40% |
| three-state-market-regime | 8380% | 2880% | 0% | 0% | 5500% | 0% | 0% | 34% |
| slow-family-balanced-aggressive | 1603% | 949% | 652% | 0% | 0% | 2% | 0% | 59% |
| credit-confirmed-trend | 4129% | 1244% | 947% | 0% | 1933% | 0% | 5% | 30% |
| momentum-basket | 2958% | 1090% | 1419% | 449% | 0% | 0% | 0% | 37% |
| call-overwriter | 1060% | 114% | 946% | 0% | 0% | 0% | 0% | 11% |
| levered-trend-rider | 8281% | 6413% | 1419% | 449% | 0% | 0% | 0% | 77% |
| slow-levered-trend-rider | 1984% | 1111% | 658% | 215% | 0% | 0% | 0% | 56% |
| crash-aware-core-and-satellite-60-40 | 1823% | 1040% | 755% | 0% | 0% | 27% | 0% | 57% |
| core-and-satellite-60-40 | 4416% | 3626% | 747% | 0% | 0% | 43% | 0% | 82% |
| generated-survivors-core-and-satellite-60-40 | 1704% | 929% | 757% | 0% | 0% | 19% | 0% | 55% |
| aggressive-with-diversified-risk-off | 8385% | 6427% | 1424% | 458% | 0% | 75% | 0% | 77% |
| crash-aware-capped | 2854% | 881% | 1424% | 458% | 0% | 91% | 0% | 31% |
| slow-generated-survivors-core-and-satellite | 1259% | 909% | 350% | 0% | 0% | 0% | 0% | 72% |
| guarded-core-and-satellite-60-40 | 3495% | 2699% | 755% | 0% | 0% | 42% | 0% | 77% |
| crash-aware-leverage | 2778% | 802% | 1424% | 458% | 0% | 93% | 0% | 29% |
| guarded-aggressive | 6368% | 4411% | 1424% | 458% | 0% | 75% | 0% | 69% |

## Findings (SYNTHETIC)

- **screen** (hold SPY 0.41): top-5 survivors (picked on the screen) median Sharpe 0.71 at +0, 0.67 at +10, 0.57 at +25 bps, 0.70 one day late; best blend gen-family 0.80 / 0.73 / 0.62 / 0.80; best template survivor-pool-top-30-equal-weight 0.76 / 0.70 / 0.60 / 0.75. Above SPY: survivors 50 of 50 at +0, 49 at +10, 39 at +25; templates 8 of 20 at +0, 3 at +10.
- **chained** (hold SPY 0.03): top-5 survivors (picked on the screen) median Sharpe 0.30 at +0, 0.26 at +10, 0.16 at +25 bps, 0.29 one day late; best blend gen-family 0.34 / 0.27 / 0.16 / 0.31; best template survivor-pool-top-30-equal-weight 0.34 / 0.27 / 0.17 / 0.30. Above SPY: survivors 50 of 50 at +0, 48 at +10, 43 at +25; templates 19 of 20 at +0, 10 at +10.
- Break-even on the screen (added bps per side where Sharpe meets hold SPY's): survivors median 48 (range 9 to ~145). Turnover medians: survivors 469%, blends 1276%, templates 2906% a year. Cost drag is about turnover x total bps per side.
