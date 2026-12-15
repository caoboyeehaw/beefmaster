# Survivor blends on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars. The survivors were chosen by their out-of-sample Sharpe on these same paths, so no number below is out of sample for that choice.

Command: `bm-lab generate --blend`

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv` (`bm-lab generate`: no blow-up on the full seeds, out-of-sample Sharpe above 0 and above buy-and-hold SPY), best first. Families by entry block (`bm_blend::family`): momentum 9, trend 38, breakout 2, rotation 1.
- **Worlds**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each from seed 1 (the six of `stress.md`, as `bm-lab stress` runs them) and from seed 1001 (the six perturbed shapes of `unseen.md`): 120 paths, the full-seed paths of `bm-lab generate`.
- **Engine**: blends and the template run with the app's allocating-blend engine (`bm_blend::alloc::run`), as `stress_blends` crash-tests the templates; single rules and buy-and-hold with `bm_backtest::run`, as `generate` does. Every row starts trading on the same bar.
- **Scores**: each path's trading window is cut in half, in-sample then out-of-sample, as in `generated.md`. **Sharpe** annualised over the cash yield, averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole window; a **blow-up** is a path with a drawdown of 75% or more; **worst-scenario DD** the deepest per-scenario median max drawdown (what the `stress_templates` chart ranks templates by).
- **Deflated Sharpe** of each row's pooled out-of-sample daily excess returns with N = 6209 trials (every generated rule plus these 12 blends) and the per-day Sharpe variance of the generated rules (1.67e-4, from `generated.csv`); a pass is DSR >= 0.95.
- **Decorrelated pick**: start from the best survivor, then add the survivor with the lowest mean correlation of out-of-sample daily returns (pooled over every path) to those already picked, up to 8. Mean pairwise correlation: all 50 survivors 0.67, the pick 0.54.

## Rows (SYNTHETIC scenarios)

| row | kind | strategies | app | how |
|---|---|---:|---|---|
| `hold-spy` | reference | 1 | yes | buy and hold SPY |
| `hold-qqq` | reference | 1 | yes | buy and hold QQQ |
| `gen_4957` | survivor | 1 | yes | best single survivor: 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold |
| `crash-aware-core-and-satellite-60-40` | template | 12 | yes | the existing allocator template |
| `gen-top-5` | blend | 5 | yes | top 5 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-10` | blend | 10 | yes | top 10 by OOS Sharpe, equal weight, always on, monthly |
| `gen-top-20` | blend | 20 | yes | top 20 by OOS Sharpe, equal weight, always on, monthly |
| `gen-family` | blend | 4 | yes | one per entry family (momentum gen_4957, trend gen_5157, breakout gen_4178, rotation gen_3224), family weighting, always on, monthly |
| `gen-decorrelated` | blend | 8 | yes | greedy lowest OOS return correlation (gen_4957, gen_4516, gen_3506, gen_4956, gen_3950, gen_5149, gen_4178, gen_5197), equal weight, always on, monthly |
| `gen-risk-off` | blend | 11 | yes | the decorrelated pick behind SPY > 200d SMA and VIX < 30, else the risk-off side of Aggressive with diversified risk-off |
| `gen-core-satellite` | blend | 12 | yes | Crash-aware core and satellite (60/40) with the satellite replaced by gen_4957, gen_4516, gen_3506, gen_4956 at 10% each |
| `gen-shares` | blend | 10 | yes | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4501, gen_4178, gen_3469, gen_5112, gen_4500), equal weight, always on, monthly; unlevered |
| `gen-lev2` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4501, gen_4178, gen_3469, gen_5112, gen_4500), equal weight, always on, monthly; leverage: 2x |
| `gen-lev2-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4501, gen_4178, gen_3469, gen_5112, gen_4500), equal weight, always on, monthly; leverage: 2x, brake to 1x at 20%… |
| `gen-vol25-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4501, gen_4178, gen_3469, gen_5112, gen_4500), equal weight, always on, monthly; leverage: vol target 25% up to 2… |
| `gen-vol20` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_5097, gen_4501, gen_4178, gen_3469, gen_5112, gen_4500), equal weight, always on, monthly; leverage: vol target 20% up to 2x |

## Results (SYNTHETIC scenarios, 120 paths)

| row | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups | worst-scenario median DD | DSR |
|---|---:|---:|---:|---:|---:|---|---:|
| `hold-spy` | -0.04 | 0.41 | +5% | -69% | 0/120 | -66% (slow_crash_2008) | 0.00 |
| `hold-qqq` | -0.04 | 0.42 | +6% | -71% | 0/120 | -67% (slow_crash_2008) | 0.00 |
| `gen_4957` | 0.25 | 0.75 | +12% | -46% | 0/120 | -24% (fast_crash_2008) | 0.16 |
| `crash-aware-core-and-satellite-60-40` | 0.05 | 0.36 | +8% | -34% | 0/120 | -24% (volatile_chop) | 0.00 |
| `gen-top-5` | 0.23 | 0.78 | +11% | -23% | 0/120 | -15% (sideways_chop) | 0.43 |
| `gen-top-10` | 0.23 | 0.78 | +10% | -21% | 0/120 | -14% (sideways_chop) | 0.41 |
| `gen-top-20` | 0.23 | 0.77 | +11% | -21% | 0/120 | -13% (sideways_chop) | 0.38 |
| `gen-family` | 0.23 | 0.80 | +11% | -27% | 0/120 | -16% (sideways_chop) | 0.55 |
| `gen-decorrelated` | 0.17 | 0.76 | +8% | -23% | 0/120 | -10% (slow_deep_v) | 0.27 |
| `gen-risk-off` | 0.25 | 0.27 | +5% | -23% | 0/120 | -17% (sideways_chop) | 0.00 |
| `gen-core-satellite` | 0.06 | 0.32 | +5% | -22% | 0/120 | -16% (rates_shock_2022) | 0.00 |
| `gen-shares` | 0.23 | 0.77 | +9% | -21% | 0/120 | -12% (sideways_chop) | 0.39 |
| `gen-lev2` | 0.17 | 0.71 | +15% | -42% | 0/120 | -26% (sideways_chop) | 0.14 |
| `gen-lev2-brake` | 0.17 | 0.69 | +15% | -39% | 0/120 | -23% (sideways_chop) | 0.11 |
| `gen-vol25-brake` | 0.18 | 0.68 | +15% | -39% | 0/120 | -23% (sideways_chop) | 0.09 |
| `gen-vol20` | 0.18 | 0.71 | +15% | -41% | 0/120 | -25% (sideways_chop) | 0.11 |

## Against the references (SYNTHETIC scenarios)

- **Hold SPY** (OOS Sharpe 0.41, worst DD -69%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`); 12 had a shallower worst drawdown.
- **Hold QQQ** (OOS Sharpe 0.42, worst DD -71%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`).
- **Best single survivor** `gen_4957` (OOS Sharpe 0.75, OOS CAGR +12%, worst DD -46%): 6 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`); 4 a higher OOS CAGR; 12 a shallower worst drawdown.
- **Crash-aware core and satellite (60/40)** template `crash-aware-core-and-satellite-60-40` (OOS Sharpe 0.36, OOS CAGR +8%, worst-scenario median DD -24% in volatile_chop, 0 blow-ups): 10 blends had a shallower worst-scenario median drawdown with no blow-up (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-risk-off`, `gen-core-satellite`, `gen-shares`, `gen-lev2-brake`, `gen-vol25-brake`); 10 a higher OOS Sharpe.
- **Template candidate** (`gen-core-satellite`, Generated survivors core and satellite (60/40)): worst-scenario median DD -16% vs the template's -24%, 0 blow-ups: beats it (shallower, no blow-up).
- Deflated Sharpe: 0 of 16 rows reach 0.95 (N = 6209); the best is `gen-family` at 0.55.
- Blow-ups: 0 of 12 blends had a path with a drawdown of 75% or more; the blends' worst drawdowns ran from -21% to -42%.

## Per scenario (SYNTHETIC scenarios): median return / median max drawdown (crash-window return)

Median over seeds of each path's whole trading window, as in `stress_blends.csv`; `!` = a blow-up on some seed.

| row | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | bumpy_bull | fast_crash_2008 | slow_deep_v | rates_shock_2022 | volatile_chop | tech_contagion |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `hold-spy` | +45% / -15% | -33% / -66% (-66%) | +41% / -40% (-40%) | -9% / -36% (-36%) | +10% / -23% | +10% / -33% (-31%) | +58% / -24% | -31% / -63% (-63%) | +17% / -48% (-48%) | -5% / -41% (-41%) | -1% / -31% | +1% / -51% (-50%) |
| `hold-qqq` | +49% / -16% | -30% / -67% (-67%) | +55% / -39% (-39%) | -8% / -43% (-42%) | +10% / -23% | +1% / -44% (-44%) | +68% / -24% | -33% / -65% (-65%) | +32% / -49% (-49%) | -7% / -46% (-45%) | +7% / -32% | -9% / -62% (-62%) |
| `gen_4957` | +26% / -17% | +24% / -24% (-19%) | +33% / -17% (-11%) | +22% / -14% (-10%) | +13% / -22% | +22% / -17% (-13%) | +68% / -14% | +7% / -24% (-20%) | +39% / -13% (-9%) | +25% / -16% (-8%) | +24% / -17% | +30% / -18% (-13%) |
| `crash-aware-core-and-satellite-60-40` | +19% / -10% | +29% / -10% (+2%) | +18% / -19% (-14%) | -1% / -19% (-15%) | -4% / -20% | +12% / -13% (-6%) | +31% / -13% | +28% / -9% (+5%) | +23% / -16% (-10%) | -3% / -21% (-18%) | -12% / -24% | +21% / -14% (-9%) |
| `gen-top-5` | +28% / -13% | +23% / -13% (-9%) | +29% / -13% (-6%) | +18% / -10% (-7%) | +8% / -15% | +15% / -12% (-9%) | +41% / -11% | +20% / -11% (-9%) | +23% / -12% (-8%) | +22% / -10% (-5%) | +18% / -9% | +29% / -10% (-8%) |
| `gen-top-10` | +24% / -11% | +23% / -11% (-9%) | +27% / -10% (-5%) | +14% / -10% (-7%) | +7% / -14% | +14% / -11% (-9%) | +39% / -9% | +17% / -10% (-8%) | +20% / -11% (-8%) | +20% / -9% (-5%) | +17% / -8% | +26% / -8% (-5%) |
| `gen-top-20` | +28% / -11% | +21% / -11% (-9%) | +28% / -9% (-5%) | +14% / -10% (-7%) | +6% / -13% | +16% / -10% (-8%) | +45% / -8% | +17% / -10% (-8%) | +23% / -11% (-8%) | +20% / -10% (-6%) | +15% / -9% | +25% / -9% (-6%) |
| `gen-family` | +29% / -11% | +23% / -15% (-11%) | +34% / -10% (-5%) | +20% / -9% (-6%) | +6% / -16% | +20% / -12% (-9%) | +46% / -10% | +18% / -13% (-11%) | +28% / -12% (-9%) | +22% / -11% (-6%) | +18% / -11% | +29% / -11% (-8%) |
| `gen-decorrelated` | +22% / -8% | +19% / -9% (-6%) | +20% / -9% (-6%) | +12% / -10% (-5%) | +4% / -9% | +14% / -8% (-7%) | +31% / -7% | +13% / -8% (-5%) | +16% / -10% (-8%) | +17% / -8% (-2%) | +14% / -7% | +24% / -7% (-5%) |
| `gen-risk-off` | +21% / -9% | +24% / -9% (+10%) | +20% / -9% (-1%) | +7% / -12% (-6%) | -6% / -17% | +14% / -9% (+2%) | +20% / -9% | +21% / -9% (+12%) | +14% / -10% (-4%) | +5% / -9% (-5%) | -11% / -17% | +12% / -10% (-5%) |
| `gen-core-satellite` | +16% / -8% | +28% / -8% (+8%) | +12% / -16% (-12%) | -4% / -14% (-13%) | -3% / -13% | +10% / -9% (-4%) | +17% / -9% | +24% / -7% (+8%) | +18% / -12% (-7%) | -1% / -16% (-15%) | -2% / -15% | +12% / -10% (-5%) |
| `gen-shares` | +25% / -9% | +20% / -10% (-7%) | +24% / -8% (-4%) | +15% / -9% (-4%) | +7% / -12% | +16% / -9% (-7%) | +39% / -7% | +13% / -11% (-9%) | +18% / -10% (-8%) | +18% / -8% (-5%) | +14% / -7% | +25% / -8% (-5%) |
| `gen-lev2` | +37% / -19% | +28% / -22% (-19%) | +45% / -16% (-7%) | +20% / -19% (-11%) | +1% / -26% | +20% / -21% (-16%) | +69% / -16% | +18% / -23% (-21%) | +30% / -22% (-15%) | +24% / -19% (-14%) | +15% / -16% | +42% / -18% (-12%) |
| `gen-lev2-brake` | +37% / -19% | +25% / -21% (-18%) | +45% / -16% (-7%) | +20% / -19% (-13%) | -1% / -23% | +18% / -20% (-16%) | +69% / -16% | +19% / -22% (-20%) | +29% / -22% (-14%) | +20% / -19% (-14%) | +12% / -16% | +45% / -18% (-12%) |
| `gen-vol25-brake` | +36% / -19% | +26% / -21% (-18%) | +46% / -16% (-6%) | +21% / -18% (-11%) | -4% / -23% | +19% / -20% (-16%) | +67% / -16% | +15% / -22% (-19%) | +29% / -21% (-14%) | +20% / -19% (-14%) | +12% / -14% | +47% / -18% (-12%) |
| `gen-vol20` | +36% / -19% | +27% / -22% (-18%) | +46% / -15% (-5%) | +20% / -18% (-11%) | -2% / -25% | +21% / -20% (-15%) | +63% / -15% | +21% / -23% (-18%) | +31% / -21% (-16%) | +21% / -19% (-14%) | +12% / -14% | +42% / -17% (-11%) |

## Decorrelated pick (SYNTHETIC scenarios)

| # | id | family | rule | OOS Sharpe (generate) |
|---:|---|---|---|---:|
| 1 | gen_4957 | momentum | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.75 |
| 2 | gen_4516 | trend | Aroon(25) up over down · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 2x SPY (SSO) · check every 2 weeks | 0.58 |
| 3 | gen_3506 | trend | MACD 12/26/9 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ + covered call · weekly check + 21d min hold | 0.59 |
| 4 | gen_4956 | momentum | 3/10 oscillator momentum · VIX below VIX3M · equal weight · time stop · QQQ shares · check every 2 weeks | 0.60 |
| 5 | gen_3950 | momentum | TSMOM 63d · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x QQQ (QLD) · check every 2 weeks | 0.58 |
| 6 | gen_5149 | trend | Kaufman AMA 10/2/30 trend · SPY 20d vol below 1y median · vol target 20% · profit-take 15% then trail · 3x SPY (UPRO) · check every 2 weeks | 0.57 |
| 7 | gen_4178 | breakout | Bollinger 20/2 breakout · VIX below VIX3M · vol target 20% · profit-take 15% then trail · SPY shares · weekly check + 21d min hold | 0.65 |
| 8 | gen_5197 | trend | Kaufman AMA 10/2/30 trend · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · QQQ + covered call · weekly check + 21d min hold | 0.61 |

## Caveats (SYNTHETIC scenarios)

- Generated prices from a five-factor model with hand-made crash shapes, not market data. The survivors were selected on the out-of-sample halves of these same paths and the decorrelated pick reads their out-of-sample returns, so the blends' out-of-sample numbers are in-sample for those choices. The DSR column deflates for the 6209 trials; no row reaching 0.95 means none of these out-of-sample Sharpes is distinguishable from the best of that many skill-less rules.
- Most survivors are QQQ trend and momentum rules with a VIX term-structure or credit filter: they hold the same asset at the same times, so mixing them diversifies little.
- Rows marked `no, leverage needs margin` (round 19) scale their split above 1x. The paper broker refuses margin (cash after an order must stay at or above zero), so the app does not accept them; the lab models the leverage as borrowing at the cash yield plus 1% a year, about what holding the share members' index exposure through 2x funds (QLD, SSO) would cost. Daily-reset funds rebalance every day where the lab trues the multiple up weekly, so their volatility drag differs somewhat.
