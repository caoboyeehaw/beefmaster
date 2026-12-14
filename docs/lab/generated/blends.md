# Survivor blends on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars. The survivors were chosen by their out-of-sample Sharpe on these same paths, so no number below is out of sample for that choice.

Command: `bm-lab generate --blend`

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv` (`bm-lab generate`: no blow-up on the full seeds, out-of-sample Sharpe above 0 and above buy-and-hold SPY), best first. Families by entry block (`bm_blend::family`): momentum 10, trend 37, breakout 3.
- **Worlds**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each from seed 1 (the six of `stress.md`, as `bm-lab stress` runs them) and from seed 1001 (the six perturbed shapes of `unseen.md`): 120 paths, the full-seed paths of `bm-lab generate`.
- **Engine**: blends and the template run with the app's allocating-blend engine (`bm_blend::alloc::run`), as `stress_blends` crash-tests the templates; single rules and buy-and-hold with `bm_backtest::run`, as `generate` does. Every row starts trading on the same bar.
- **Scores**: each path's trading window is cut in half, in-sample then out-of-sample, as in `generated.md`. **Sharpe** annualised over the cash yield, averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole window; a **blow-up** is a path with a drawdown of 75% or more; **worst-scenario DD** the deepest per-scenario median max drawdown (what the `stress_templates` chart ranks templates by).
- **Deflated Sharpe** of each row's pooled out-of-sample daily excess returns with N = 5255 trials (every generated rule plus these 12 blends) and the per-day Sharpe variance of the generated rules (1.66e-4, from `generated.csv`); a pass is DSR >= 0.95.
- **Decorrelated pick**: start from the best survivor, then add the survivor with the lowest mean correlation of out-of-sample daily returns (pooled over every path) to those already picked, up to 8. Mean pairwise correlation: all 50 survivors 0.67, the pick 0.55.

## Rows (SYNTHETIC scenarios)

| row | kind | strategies | app | how |
|---|---|---:|---|---|
| `hold-spy` | reference | 1 | yes | buy and hold SPY |
| `hold-qqq` | reference | 1 | yes | buy and hold QQQ |
| `gen_4957` | survivor | 1 | yes | best single survivor: 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold |
| `crash-aware-core-and-satellite-60-40` | template | 12 | yes | the existing allocator template |
| `gen-top-5` | blend | 5 | yes | top 5 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-10` | blend | 10 | yes | top 10 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-20` | blend | 20 | no, over 12 | top 20 by OOS Sharpe, equal weight, always on, monthly |
| `gen-family` | blend | 3 | yes | one per entry family (momentum gen_4957, trend gen_5157, breakout gen_4178), family weighting, always on, monthly |
| `gen-decorrelated` | blend | 8 | yes | greedy lowest OOS return correlation (gen_4957, gen_4249, gen_5149, gen_3969, gen_4956, gen_5197, gen_3469, gen_4846), equal weight, always on, monthly |
| `gen-risk-off` | blend | 11 | yes | the decorrelated pick behind SPY > 200d SMA and VIX < 30, else the risk-off side of Aggressive with diversified risk-off |
| `gen-core-satellite` | blend | 12 | yes | Crash-aware core and satellite (60/40) with the satellite replaced by gen_4957, gen_4249, gen_5149, gen_3969 at 10% each |
| `gen-shares` | blend | 10 | yes | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943), equal weight, always on, monthly; unlevered |
| `gen-lev2` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943), equal weight, always on, monthly; leverage: 2x |
| `gen-lev2-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943), equal weight, always on, monthly; leverage: 2x, brake to 1x at 20%… |
| `gen-vol25-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943), equal weight, always on, monthly; leverage: vol target 25% up to 2… |
| `gen-vol20` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4178, gen_3469, gen_4501, gen_4947, gen_4943), equal weight, always on, monthly; leverage: vol target 20% up to 2x |

## Results (SYNTHETIC scenarios, 120 paths)

| row | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups | worst-scenario median DD | DSR |
|---|---:|---:|---:|---:|---:|---|---:|
| `hold-spy` | -0.04 | 0.41 | +4% | -68% | 0/120 | -65% (slow_crash_2008) | 0.00 |
| `hold-qqq` | -0.04 | 0.43 | +6% | -70% | 0/120 | -67% (slow_crash_2008) | 0.00 |
| `gen_4957` | 0.26 | 0.76 | +13% | -42% | 0/120 | -24% (slow_crash_2008) | 0.20 |
| `crash-aware-core-and-satellite-60-40` | -0.16 | 0.16 | +5% | -39% | 0/120 | -30% (volatile_chop) | 0.00 |
| `gen-top-5` | 0.24 | 0.79 | +11% | -24% | 0/120 | -14% (sideways_chop) | 0.55 |
| `gen-top-10` | 0.21 | 0.78 | +11% | -22% | 0/120 | -14% (sideways_chop) | 0.50 |
| `gen-top-20` | 0.22 | 0.78 | +10% | -20% | 0/120 | -11% (sideways_chop) | 0.47 |
| `gen-family` | 0.25 | 0.81 | +11% | -29% | 0/120 | -15% (fast_crash_2008) | 0.61 |
| `gen-decorrelated` | 0.17 | 0.77 | +8% | -20% | 0/120 | -10% (slow_crash_2008) | 0.33 |
| `gen-risk-off` | 0.15 | 0.19 | +4% | -35% | 0/120 | -22% (volatile_chop) | 0.00 |
| `gen-core-satellite` | -0.09 | 0.22 | +5% | -27% | 0/120 | -18% (volatile_chop) | 0.00 |
| `gen-shares` | 0.20 | 0.77 | +10% | -20% | 0/120 | -13% (sideways_chop) | 0.43 |
| `gen-lev2` | 0.14 | 0.72 | +16% | -41% | 0/120 | -29% (sideways_chop) | 0.18 |
| `gen-lev2-brake` | 0.13 | 0.68 | +16% | -42% | 0/120 | -29% (sideways_chop) | 0.10 |
| `gen-vol25-brake` | 0.13 | 0.69 | +17% | -42% | 0/120 | -29% (sideways_chop) | 0.12 |
| `gen-vol20` | 0.16 | 0.72 | +16% | -41% | 0/120 | -28% (sideways_chop) | 0.14 |

## Against the references (SYNTHETIC scenarios)

- **Hold SPY** (OOS Sharpe 0.41, worst DD -68%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`); 12 had a shallower worst drawdown.
- **Hold QQQ** (OOS Sharpe 0.43, worst DD -70%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`).
- **Best single survivor** `gen_4957` (OOS Sharpe 0.76, OOS CAGR +13%, worst DD -42%): 6 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`); 4 a higher OOS CAGR; 12 a shallower worst drawdown.
- **Crash-aware core and satellite (60/40)** template `crash-aware-core-and-satellite-60-40` (OOS Sharpe 0.16, OOS CAGR +5%, worst-scenario median DD -30% in volatile_chop, 0 blow-ups): 12 blends had a shallower worst-scenario median drawdown with no blow-up (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-risk-off`, `gen-core-satellite`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`); 12 a higher OOS Sharpe.
- **Template candidate** (`gen-core-satellite`, Generated survivors core and satellite (60/40)): worst-scenario median DD -18% vs the template's -30%, 0 blow-ups: beats it (shallower, no blow-up).
- Deflated Sharpe: 0 of 16 rows reach 0.95 (N = 5255); the best is `gen-family` at 0.61.
- Blow-ups: 0 of 12 blends had a path with a drawdown of 75% or more; the blends' worst drawdowns ran from -20% to -42%.

## Per scenario (SYNTHETIC scenarios): median return / median max drawdown (crash-window return)

Median over seeds of each path's whole trading window, as in `stress_blends.csv`; `!` = a blow-up on some seed.

| row | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | bumpy_bull | fast_crash_2008 | slow_deep_v | rates_shock_2022 | volatile_chop | tech_contagion |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `hold-spy` | +44% / -15% | -32% / -65% (-65%) | +39% / -41% (-41%) | -9% / -36% (-36%) | +8% / -24% | +13% / -33% (-30%) | +59% / -24% | -32% / -64% (-64%) | +16% / -49% (-49%) | -6% / -41% (-41%) | -1% / -31% | +3% / -51% (-50%) |
| `hold-qqq` | +53% / -15% | -30% / -67% (-66%) | +54% / -40% (-40%) | -9% / -41% (-41%) | +9% / -24% | +0% / -44% (-44%) | +66% / -25% | -31% / -65% (-65%) | +27% / -49% (-48%) | -4% / -46% (-45%) | +2% / -32% | -10% / -61% (-61%) |
| `gen_4957` | +30% / -18% | +17% / -24% (-20%) | +34% / -14% (-6%) | +21% / -15% (-10%) | +13% / -22% | +22% / -18% (-11%) | +64% / -15% | +11% / -23% (-21%) | +35% / -14% (-9%) | +24% / -15% (-7%) | +29% / -18% | +29% / -18% (-13%) |
| `crash-aware-core-and-satellite-60-40` | +17% / -11% | +23% / -11% (-2%) | +11% / -19% (-15%) | -4% / -19% (-15%) | -16% / -28% | +5% / -15% (-6%) | +24% / -15% | +23% / -10% (+6%) | +11% / -17% (-11%) | -6% / -21% (-17%) | -24% / -30% | +8% / -16% (-10%) |
| `gen-top-5` | +31% / -13% | +26% / -12% (-9%) | +28% / -12% (-5%) | +16% / -10% (-8%) | +4% / -14% | +14% / -13% (-8%) | +42% / -11% | +20% / -11% (-8%) | +22% / -11% (-8%) | +22% / -9% (-5%) | +18% / -9% | +27% / -10% (-8%) |
| `gen-top-10` | +26% / -12% | +24% / -11% (-9%) | +28% / -10% (-5%) | +13% / -12% (-9%) | +2% / -14% | +13% / -12% (-9%) | +40% / -10% | +19% / -10% (-7%) | +21% / -12% (-8%) | +20% / -9% (-5%) | +16% / -9% | +25% / -9% (-6%) |
| `gen-top-20` | +26% / -10% | +21% / -10% (-8%) | +24% / -8% (-5%) | +12% / -10% (-7%) | +6% / -11% | +15% / -9% (-7%) | +38% / -8% | +15% / -9% (-7%) | +17% / -10% (-8%) | +18% / -8% (-6%) | +14% / -8% | +23% / -8% (-5%) |
| `gen-family` | +33% / -12% | +25% / -15% (-12%) | +33% / -11% (-5%) | +24% / -10% (-5%) | +6% / -14% | +19% / -13% (-8%) | +43% / -11% | +14% / -15% (-11%) | +24% / -12% (-7%) | +23% / -11% (-6%) | +24% / -11% | +27% / -13% (-7%) |
| `gen-decorrelated` | +22% / -8% | +17% / -10% (-6%) | +19% / -8% (-3%) | +13% / -9% (-4%) | +4% / -9% | +12% / -9% (-6%) | +27% / -7% | +12% / -8% (-6%) | +15% / -9% (-7%) | +16% / -7% (-2%) | +13% / -7% | +22% / -6% (-4%) |
| `gen-risk-off` | +16% / -9% | +21% / -8% (+9%) | +22% / -7% (-1%) | +5% / -12% (-8%) | -12% / -21% | +9% / -8% (+3%) | +19% / -8% | +21% / -9% (+14%) | +14% / -8% (-4%) | +5% / -9% (-5%) | -19% / -22% | +10% / -10% (-5%) |
| `gen-core-satellite` | +17% / -8% | +24% / -9% (+6%) | +9% / -16% (-14%) | -5% / -15% (-12%) | -8% / -17% | +7% / -9% (-3%) | +20% / -9% | +21% / -7% (+8%) | +12% / -13% (-9%) | -4% / -17% (-15%) | -12% / -18% | +9% / -11% (-6%) |
| `gen-shares` | +25% / -10% | +22% / -11% (-9%) | +25% / -10% (-8%) | +13% / -10% (-6%) | +4% / -13% | +13% / -10% (-8%) | +38% / -8% | +17% / -11% (-8%) | +19% / -11% (-9%) | +20% / -9% (-7%) | +14% / -9% | +27% / -8% (-5%) |
| `gen-lev2` | +37% / -20% | +30% / -26% (-23%) | +46% / -20% (-15%) | +15% / -21% (-16%) | -4% / -29% | +13% / -23% (-18%) | +67% / -16% | +26% / -23% (-18%) | +33% / -23% (-17%) | +26% / -21% (-16%) | +13% / -19% | +45% / -19% (-12%) |
| `gen-lev2-brake` | +35% / -20% | +33% / -25% (-21%) | +46% / -20% (-15%) | +15% / -21% (-16%) | -9% / -29% | +15% / -23% (-18%) | +67% / -16% | +18% / -22% (-18%) | +33% / -22% (-16%) | +20% / -23% (-17%) | +12% / -19% | +47% / -19% (-12%) |
| `gen-vol25-brake` | +37% / -20% | +35% / -24% (-21%) | +50% / -18% (-11%) | +14% / -20% (-17%) | -12% / -29% | +13% / -23% (-18%) | +66% / -16% | +19% / -22% (-17%) | +31% / -22% (-15%) | +19% / -23% (-17%) | +13% / -18% | +49% / -19% (-12%) |
| `gen-vol20` | +38% / -20% | +30% / -25% (-22%) | +46% / -17% (-10%) | +18% / -19% (-15%) | -5% / -28% | +16% / -22% (-18%) | +60% / -16% | +24% / -22% (-17%) | +31% / -21% (-16%) | +22% / -21% (-16%) | +14% / -18% | +44% / -19% (-12%) |

## Decorrelated pick (SYNTHETIC scenarios)

| # | id | family | rule | OOS Sharpe (generate) |
|---:|---|---|---|---:|
| 1 | gen_4957 | momentum | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.76 |
| 2 | gen_4249 | breakout | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY + covered call · weekly check + 21d min hold | 0.61 |
| 3 | gen_5149 | trend | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · check every 2 weeks | 0.58 |
| 4 | gen_3969 | momentum | TSMOM 126d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.59 |
| 5 | gen_4956 | momentum | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop · QQQ shares · check every 2 weeks | 0.60 |
| 6 | gen_5197 | trend | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ + covered call · weekly check + 21d min hold | 0.61 |
| 7 | gen_3469 | trend | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.65 |
| 8 | gen_4846 | trend | Heikin-Ashi 3-bar trend · VIX below VIX3M · vol target 10% · profit-take 15% then trail · 3x QQQ (TQQQ) · check every 2 weeks | 0.59 |

## Caveats (SYNTHETIC scenarios)

- Generated prices from a five-factor model with hand-made crash shapes, not market data. The survivors were selected on the out-of-sample halves of these same paths and the decorrelated pick reads their out-of-sample returns, so the blends' out-of-sample numbers are in-sample for those choices. The DSR column deflates for the 5255 trials; no row reaching 0.95 means none of these out-of-sample Sharpes is distinguishable from the best of that many skill-less rules.
- Most survivors are QQQ trend and momentum rules with a VIX term-structure or credit filter: they hold the same asset at the same times, so mixing them diversifies little.
- Rows marked `no, over 12` hold more strategies than the app allows in one blend (`MAX_SLEEVES` = 12); they run in the lab only.
- Rows marked `no, leverage needs margin` (round 19) scale their split above 1x. The paper broker refuses margin (cash after an order must stay at or above zero), so the app does not accept them; the lab models the leverage as borrowing at the cash yield plus 1% a year, about what holding the share members' index exposure through 2x funds (QLD, SSO) would cost. Daily-reset funds rebalance every day where the lab trues the multiple up weekly, so their volatility drag differs somewhat.
