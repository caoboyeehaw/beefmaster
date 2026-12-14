# Survivor blends on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars. The survivors were chosen by their out-of-sample Sharpe on these same paths, so no number below is out of sample for that choice.

Command: `bm-lab generate --blend`

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv` (`bm-lab generate`: no blow-up on the full seeds, out-of-sample Sharpe above 0 and above buy-and-hold SPY), best first. Families by entry block (`bm_blend::family`): trend 17, momentum 31, rotation 2.
- **Worlds**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each from seed 1 (the six of `stress.md`, as `bm-lab stress` runs them) and from seed 1001 (the six perturbed shapes of `unseen.md`): 120 paths, the full-seed paths of `bm-lab generate`.
- **Engine**: blends and the template run with the app's allocating-blend engine (`bm_blend::alloc::run`), as `stress_blends` crash-tests the templates; single rules and buy-and-hold with `bm_backtest::run`, as `generate` does. Every row starts trading on the same bar.
- **Scores**: each path's trading window is cut in half, in-sample then out-of-sample, as in `generated.md`. **Sharpe** annualised over the cash yield, averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole window; a **blow-up** is a path with a drawdown of 75% or more; **worst-scenario DD** the deepest per-scenario median max drawdown (what the `stress_templates` chart ranks templates by).
- **Deflated Sharpe** of each row's pooled out-of-sample daily excess returns with N = 4177 trials (every generated rule plus these 7 blends) and the per-day Sharpe variance of the generated rules (1.46e-4, from `generated.csv`); a pass is DSR >= 0.95.
- **Decorrelated pick**: start from the best survivor, then add the survivor with the lowest mean correlation of out-of-sample daily returns (pooled over every path) to those already picked, up to 8. Mean pairwise correlation: all 50 survivors 0.62, the pick 0.48.

## Rows (SYNTHETIC scenarios)

| row | kind | strategies | app | how |
|---|---|---:|---|---|
| `hold-spy` | reference | 1 | yes | buy and hold SPY |
| `hold-qqq` | reference | 1 | yes | buy and hold QQQ |
| `gen_3469` | survivor | 1 | yes | best single survivor: MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold |
| `crash-aware-core-and-satellite-60-40` | template | 12 | yes | the existing allocator template |
| `gen-top-5` | blend | 5 | yes | top 5 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-10` | blend | 10 | yes | top 10 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-20` | blend | 20 | no, over 12 | top 20 by OOS Sharpe, equal weight, always on, monthly |
| `gen-family` | blend | 3 | yes | one per entry family (trend gen_3469, momentum gen_2700, rotation gen_3144), family weighting, always on, monthly |
| `gen-decorrelated` | blend | 8 | yes | greedy lowest OOS return correlation (gen_3469, gen_2759, gen_3144, gen_3505, gen_3947, gen_0029, gen_4048, gen_3392), equal weight, always on, monthly |
| `gen-risk-off` | blend | 11 | yes | the decorrelated pick behind SPY > 200d SMA and VIX < 30, else the risk-off side of Aggressive with diversified risk-off |
| `gen-core-satellite` | blend | 12 | yes | Crash-aware core and satellite (60/40) with the satellite replaced by gen_3469, gen_2759, gen_3144, gen_3505 at 10% each |

## Results (SYNTHETIC scenarios, 120 paths)

| row | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups | worst-scenario median DD | DSR |
|---|---:|---:|---:|---:|---:|---|---:|
| `hold-spy` | -0.04 | 0.41 | +4% | -68% | 0/120 | -65% (slow_crash_2008) | 0.00 |
| `hold-qqq` | -0.04 | 0.43 | +6% | -70% | 0/120 | -67% (slow_crash_2008) | 0.00 |
| `gen_3469` | 0.20 | 0.65 | +6% | -20% | 0/120 | -10% (slow_deep_v) | 0.07 |
| `crash-aware-core-and-satellite-60-40` | -0.16 | 0.16 | +5% | -39% | 0/120 | -30% (volatile_chop) | 0.00 |
| `gen-top-5` | 0.23 | 0.65 | +8% | -17% | 0/120 | -10% (sideways_chop) | 0.22 |
| `gen-top-10` | 0.23 | 0.68 | +9% | -15% | 0/120 | -10% (sideways_chop) | 0.32 |
| `gen-top-20` | 0.23 | 0.68 | +8% | -15% | 0/120 | -11% (sideways_chop) | 0.24 |
| `gen-family` | 0.22 | 0.65 | +8% | -16% | 0/120 | -13% (sideways_chop) | 0.31 |
| `gen-decorrelated` | 0.19 | 0.69 | +7% | -14% | 0/120 | -9% (sideways_chop) | 0.23 |
| `gen-risk-off` | 0.20 | 0.18 | +4% | -36% | 0/120 | -22% (volatile_chop) | 0.00 |
| `gen-core-satellite` | -0.07 | 0.18 | +4% | -27% | 0/120 | -18% (volatile_chop) | 0.00 |

## Against the references (SYNTHETIC scenarios)

- **Hold SPY** (OOS Sharpe 0.41, worst DD -68%): 5 of 7 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`); 7 had a shallower worst drawdown.
- **Hold QQQ** (OOS Sharpe 0.43, worst DD -70%): 5 of 7 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`).
- **Best single survivor** `gen_3469` (OOS Sharpe 0.65, OOS CAGR +6%, worst DD -20%): 5 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`); 5 a higher OOS CAGR; 5 a shallower worst drawdown.
- **Crash-aware core and satellite (60/40)** template `crash-aware-core-and-satellite-60-40` (OOS Sharpe 0.16, OOS CAGR +5%, worst-scenario median DD -30% in volatile_chop, 0 blow-ups): 7 blends had a shallower worst-scenario median drawdown with no blow-up (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-risk-off`, `gen-core-satellite`); 7 a higher OOS Sharpe.
- **Template candidate** (`gen-core-satellite`, Generated survivors core and satellite (60/40)): worst-scenario median DD -18% vs the template's -30%, 0 blow-ups: beats it (shallower, no blow-up).
- Deflated Sharpe: 0 of 11 rows reach 0.95 (N = 4177); the best is `gen-top-10` at 0.32.
- Blow-ups: 0 of 7 blends had a path with a drawdown of 75% or more; the blends' worst drawdowns ran from -14% to -36%.

## Per scenario (SYNTHETIC scenarios): median return / median max drawdown (crash-window return)

Median over seeds of each path's whole trading window, as in `stress_blends.csv`; `!` = a blow-up on some seed.

| row | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | bumpy_bull | fast_crash_2008 | slow_deep_v | rates_shock_2022 | volatile_chop | tech_contagion |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `hold-spy` | +44% / -15% | -32% / -65% (-65%) | +39% / -41% (-41%) | -9% / -36% (-36%) | +8% / -24% | +13% / -33% (-30%) | +59% / -24% | -32% / -64% (-64%) | +16% / -49% (-49%) | -6% / -41% (-41%) | -1% / -31% | +3% / -51% (-50%) |
| `hold-qqq` | +53% / -15% | -30% / -67% (-66%) | +54% / -40% (-40%) | -9% / -41% (-41%) | +9% / -24% | +0% / -44% (-44%) | +66% / -25% | -31% / -65% (-65%) | +27% / -49% (-48%) | -4% / -46% (-45%) | +2% / -32% | -10% / -61% (-61%) |
| `gen_3469` | +21% / -9% | +19% / -7% (-1%) | +18% / -8% (+0%) | +13% / -8% (-1%) | +5% / -10% | +12% / -7% (+1%) | +18% / -7% | +14% / -5% (+1%) | +11% / -10% (-5%) | +9% / -7% (+1%) | +11% / -8% | +18% / -7% (+1%) |
| `crash-aware-core-and-satellite-60-40` | +17% / -11% | +23% / -11% (-2%) | +11% / -19% (-15%) | -4% / -19% (-15%) | -16% / -28% | +5% / -15% (-6%) | +24% / -15% | +23% / -10% (+6%) | +11% / -17% (-11%) | -6% / -21% (-17%) | -24% / -30% | +8% / -16% (-10%) |
| `gen-top-5` | +21% / -8% | +19% / -8% (-4%) | +29% / -8% (-2%) | +14% / -7% (-5%) | +3% / -10% | +15% / -9% (-3%) | +31% / -8% | +12% / -6% (-2%) | +18% / -8% (-6%) | +13% / -8% (-6%) | +5% / -8% | +25% / -7% (-3%) |
| `gen-top-10` | +25% / -8% | +16% / -7% (-3%) | +26% / -7% (-3%) | +12% / -7% (-5%) | +6% / -10% | +16% / -8% (-3%) | +32% / -8% | +12% / -6% (-4%) | +17% / -9% (-7%) | +10% / -7% (-4%) | +7% / -8% | +26% / -6% (-3%) |
| `gen-top-20` | +21% / -8% | +15% / -7% (-3%) | +24% / -7% (-3%) | +13% / -8% (-5%) | +6% / -11% | +15% / -8% (-4%) | +32% / -7% | +12% / -6% (-4%) | +19% / -8% (-7%) | +9% / -8% (-5%) | +6% / -8% | +27% / -6% (-3%) |
| `gen-family` | +19% / -9% | +24% / -6% (+2%) | +25% / -7% (-3%) | +9% / -7% (-5%) | +1% / -13% | +16% / -7% (-1%) | +23% / -8% | +17% / -5% (+4%) | +16% / -9% (-7%) | +10% / -9% (-5%) | +1% / -8% | +21% / -7% (-2%) |
| `gen-decorrelated` | +18% / -6% | +17% / -4% (+1%) | +20% / -6% (-4%) | +9% / -7% (-4%) | +1% / -9% | +16% / -5% (-2%) | +22% / -6% | +16% / -4% (+1%) | +13% / -7% (-5%) | +11% / -6% (-3%) | -0% / -8% | +19% / -5% (-2%) |
| `gen-risk-off` | +17% / -8% | +20% / -8% (+8%) | +20% / -7% (-1%) | +4% / -10% (-8%) | -8% / -19% | +11% / -8% (+3%) | +16% / -8% | +22% / -8% (+15%) | +13% / -8% (-3%) | +5% / -9% (-5%) | -20% / -22% | +12% / -9% (-4%) |
| `gen-core-satellite` | +14% / -8% | +23% / -9% (+6%) | +7% / -16% (-13%) | -5% / -13% (-11%) | -6% / -15% | +9% / -8% (-2%) | +15% / -8% | +21% / -7% (+8%) | +11% / -13% (-8%) | -3% / -17% (-15%) | -12% / -18% | +9% / -11% (-5%) |

## Decorrelated pick (SYNTHETIC scenarios)

| # | id | family | rule | OOS Sharpe (generate) |
|---:|---|---|---|---:|
| 1 | gen_3469 | trend | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.65 |
| 2 | gen_2759 | momentum | TSMOM 126d · no filter · ATR risk 2% · time stop · QQQ shares · weekly check + 21d min hold | 0.49 |
| 3 | gen_3144 | rotation | Dual momentum 126d vs IEF · VIX below VIX3M · ATR risk 2% · signal flip · QQQ shares · weekly check | 0.50 |
| 4 | gen_3505 | trend | MACD 12/26/9 trend · VIX below VIX3M · vol target 20% · ATR trail 3x · QQQ + covered call · check every 2 weeks | 0.49 |
| 5 | gen_3947 | momentum | TSMOM 63d · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · 2x SPY (SSO) · check every 2 weeks | 0.50 |
| 6 | gen_0029 | momentum | TSMOM 63d · HYG/IEF above 50d SMA · equal weight · time stop · QQQ shares | 0.55 |
| 7 | gen_4048 | trend | SMA 50/200 cross · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ shares · check every 2 weeks | 0.49 |
| 8 | gen_3392 | momentum | TSMOM 63d accelerating · VIX below VIX3M · vol target 10% · drawdown floor 25% · QQQ shares · check every 2 weeks | 0.52 |

## Caveats (SYNTHETIC scenarios)

- Generated prices from a five-factor model with hand-made crash shapes, not market data. The survivors were selected on the out-of-sample halves of these same paths and the decorrelated pick reads their out-of-sample returns, so the blends' out-of-sample numbers are in-sample for those choices. The DSR column deflates for the 4177 trials; no row reaching 0.95 means none of these out-of-sample Sharpes is distinguishable from the best of that many skill-less rules.
- Most survivors are QQQ trend and momentum rules with a VIX term-structure or credit filter: they hold the same asset at the same times, so mixing them diversifies little.
- Rows marked `no, over 12` hold more strategies than the app allows in one blend (`MAX_SLEEVES` = 12); they run in the lab only.
