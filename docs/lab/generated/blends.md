# Survivor blends on SYNTHETIC scenarios (not market data)

> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars. The survivors were chosen by their out-of-sample Sharpe on these same paths, so no number below is out of sample for that choice.

Command: `bm-lab generate --blend`

## Setup (SYNTHETIC scenarios)

- **Survivors**: the 50 rules of `survivors.csv` (`bm-lab generate`: no blow-up on the full seeds, out-of-sample Sharpe above 0 and above buy-and-hold SPY), best first. Families by entry block (`bm_blend::family`): momentum 4, trend 41, breakout 5.
- **Worlds**: 12 scenarios (steady_bull, slow_crash_2008, v_crash_2020, rates_2022, sideways_chop, tech_crash, bumpy_bull, fast_crash_2008, slow_deep_v, rates_shock_2022, volatile_chop, tech_contagion), 10 seeds each from seed 1 (the six of `stress.md`, as `bm-lab stress` runs them) and from seed 1001 (the six perturbed shapes of `unseen.md`): 120 paths, the full-seed paths of `bm-lab generate`.
- **Engine**: blends and the template run with the app's allocating-blend engine (`bm_blend::alloc::run`), as `stress_blends` crash-tests the templates; single rules and buy-and-hold with `bm_backtest::run`, as `generate` does. Every row starts trading on the same bar.
- **Scores**: each path's trading window is cut in half, in-sample then out-of-sample, as in `generated.md`. **Sharpe** annualised over the cash yield, averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole window; a **blow-up** is a path with a drawdown of 75% or more; **worst-scenario DD** the deepest per-scenario median max drawdown (what the `stress_templates` chart ranks templates by).
- **Deflated Sharpe** of each row's pooled out-of-sample daily excess returns with N = 7240 trials (every generated rule plus these 12 blends) and the per-day Sharpe variance of the generated rules (1.69e-4, from `generated.csv`); a pass is DSR >= 0.95.
- **Decorrelated pick**: start from the best survivor, then add the survivor with the lowest mean correlation of out-of-sample daily returns (pooled over every path) to those already picked, up to 8. Mean pairwise correlation: all 50 survivors 0.70, the pick 0.61.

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
| `gen-family` | blend | 3 | yes | one per entry family (momentum gen_4957, trend gen_5157, breakout gen_6706), family weighting, always on, monthly |
| `gen-decorrelated` | blend | 8 | yes | greedy lowest OOS return correlation (gen_4957, gen_4207, gen_6318, gen_3469, gen_6372, gen_6726, gen_6203, gen_6416), equal weight, always on, monthly |
| `gen-risk-off` | blend | 11 | yes | the decorrelated pick behind SPY > 200d SMA and VIX < 30, else the risk-off side of Aggressive with diversified risk-off |
| `gen-core-satellite` | blend | 12 | yes | Crash-aware core and satellite (60/40) with the satellite replaced by gen_4957, gen_4207, gen_6318, gen_3469 at 10% each |
| `gen-shares` | blend | 10 | yes | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_6219, gen_6375, gen_5097, gen_4501, gen_6218, gen_6515), equal weight, always on, monthly; unlevered |
| `gen-lev2` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_6219, gen_6375, gen_5097, gen_4501, gen_6218, gen_6515), equal weight, always on, monthly; leverage: 2x |
| `gen-lev2-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_6219, gen_6375, gen_5097, gen_4501, gen_6218, gen_6515), equal weight, always on, monthly; leverage: 2x, brake to 1x at 20%… |
| `gen-vol25-brake` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_6219, gen_6375, gen_5097, gen_4501, gen_6218, gen_6515), equal weight, always on, monthly; leverage: vol target 25% up to 2… |
| `gen-vol20` | blend | 10 | no, leverage needs margin | top 10 share-vehicle survivors (gen_4957, gen_5115, gen_5113, gen_5111, gen_6219, gen_6375, gen_5097, gen_4501, gen_6218, gen_6515), equal weight, always on, monthly; leverage: vol target 20% up to 2x |

## Results (SYNTHETIC scenarios, 120 paths)

| row | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups | worst-scenario median DD | DSR |
|---|---:|---:|---:|---:|---:|---|---:|
| `hold-spy` | -0.04 | 0.41 | +5% | -69% | 0/120 | -66% (slow_crash_2008) | 0.00 |
| `hold-qqq` | -0.04 | 0.42 | +6% | -71% | 0/120 | -67% (slow_crash_2008) | 0.00 |
| `gen_4957` | 0.25 | 0.75 | +12% | -46% | 0/120 | -24% (fast_crash_2008) | 0.12 |
| `crash-aware-core-and-satellite-60-40` | 0.05 | 0.36 | +8% | -34% | 0/120 | -24% (volatile_chop) | 0.00 |
| `gen-top-5` | 0.26 | 0.79 | +12% | -26% | 0/120 | -19% (sideways_chop) | 0.41 |
| `gen-top-10` | 0.27 | 0.80 | +11% | -21% | 0/120 | -15% (sideways_chop) | 0.42 |
| `gen-top-20` | 0.26 | 0.79 | +10% | -21% | 0/120 | -12% (sideways_chop) | 0.39 |
| `gen-family` | 0.28 | 0.80 | +13% | -31% | 0/120 | -19% (sideways_chop) | 0.35 |
| `gen-decorrelated` | 0.27 | 0.78 | +9% | -24% | 0/120 | -13% (sideways_chop) | 0.32 |
| `gen-risk-off` | 0.28 | 0.32 | +5% | -27% | 0/120 | -20% (sideways_chop) | 0.00 |
| `gen-core-satellite` | 0.07 | 0.30 | +5% | -22% | 0/120 | -16% (rates_shock_2022) | 0.00 |
| `gen-shares` | 0.24 | 0.77 | +10% | -19% | 0/120 | -11% (sideways_chop) | 0.34 |
| `gen-lev2` | 0.17 | 0.71 | +16% | -38% | 0/120 | -25% (sideways_chop) | 0.12 |
| `gen-lev2-brake` | 0.17 | 0.70 | +16% | -39% | 0/120 | -24% (sideways_chop) | 0.09 |
| `gen-vol25-brake` | 0.18 | 0.69 | +15% | -39% | 0/120 | -24% (sideways_chop) | 0.08 |
| `gen-vol20` | 0.19 | 0.71 | +16% | -38% | 0/120 | -25% (sideways_chop) | 0.11 |

## Against the references (SYNTHETIC scenarios)

- **Hold SPY** (OOS Sharpe 0.41, worst DD -69%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`); 12 had a shallower worst drawdown.
- **Hold QQQ** (OOS Sharpe 0.42, worst DD -71%): 10 of 12 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`, `gen-lev2`, `gen-lev2-brake`, `gen-vol25-brake`, `gen-vol20`).
- **Best single survivor** `gen_4957` (OOS Sharpe 0.75, OOS CAGR +12%, worst DD -46%): 6 blends had a higher OOS Sharpe (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-shares`); 6 a higher OOS CAGR; 12 a shallower worst drawdown.
- **Crash-aware core and satellite (60/40)** template `crash-aware-core-and-satellite-60-40` (OOS Sharpe 0.36, OOS CAGR +8%, worst-scenario median DD -24% in volatile_chop, 0 blow-ups): 8 blends had a shallower worst-scenario median drawdown with no blow-up (`gen-top-5`, `gen-top-10`, `gen-top-20`, `gen-family`, `gen-decorrelated`, `gen-risk-off`, `gen-core-satellite`, `gen-shares`); 10 a higher OOS Sharpe.
- **Template candidate** (`gen-core-satellite`, Generated survivors core and satellite (60/40)): worst-scenario median DD -16% vs the template's -24%, 0 blow-ups: beats it (shallower, no blow-up).
- Deflated Sharpe: 0 of 16 rows reach 0.95 (N = 7240); the best is `gen-top-10` at 0.42.
- Blow-ups: 0 of 12 blends had a path with a drawdown of 75% or more; the blends' worst drawdowns ran from -19% to -39%.

## Per scenario (SYNTHETIC scenarios): median return / median max drawdown (crash-window return)

Median over seeds of each path's whole trading window, as in `stress_blends.csv`; `!` = a blow-up on some seed.

| row | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | bumpy_bull | fast_crash_2008 | slow_deep_v | rates_shock_2022 | volatile_chop | tech_contagion |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `hold-spy` | +45% / -15% | -33% / -66% (-66%) | +41% / -40% (-40%) | -9% / -36% (-36%) | +10% / -23% | +10% / -33% (-31%) | +58% / -24% | -31% / -63% (-63%) | +17% / -48% (-48%) | -5% / -41% (-41%) | -1% / -31% | +1% / -51% (-50%) |
| `hold-qqq` | +49% / -16% | -30% / -67% (-67%) | +55% / -39% (-39%) | -8% / -43% (-42%) | +10% / -23% | +1% / -44% (-44%) | +68% / -24% | -33% / -65% (-65%) | +32% / -49% (-49%) | -7% / -46% (-45%) | +7% / -32% | -9% / -62% (-62%) |
| `gen_4957` | +26% / -17% | +24% / -24% (-19%) | +33% / -17% (-11%) | +22% / -14% (-10%) | +13% / -22% | +22% / -17% (-13%) | +68% / -14% | +7% / -24% (-20%) | +39% / -13% (-9%) | +25% / -16% (-8%) | +24% / -17% | +30% / -18% (-13%) |
| `crash-aware-core-and-satellite-60-40` | +19% / -10% | +29% / -10% (+2%) | +18% / -19% (-14%) | -1% / -19% (-15%) | -4% / -20% | +12% / -13% (-6%) | +31% / -13% | +28% / -9% (+5%) | +23% / -16% (-10%) | -3% / -21% (-18%) | -12% / -24% | +21% / -14% (-9%) |
| `gen-top-5` | +29% / -14% | +24% / -13% (-8%) | +32% / -12% (-6%) | +18% / -12% (-10%) | +9% / -19% | +17% / -13% (-9%) | +46% / -10% | +22% / -12% (-11%) | +29% / -12% (-8%) | +21% / -12% (-6%) | +18% / -10% | +29% / -11% (-9%) |
| `gen-top-10` | +31% / -12% | +23% / -12% (-7%) | +28% / -10% (-6%) | +17% / -12% (-9%) | +9% / -15% | +19% / -12% (-9%) | +43% / -9% | +20% / -11% (-9%) | +26% / -12% (-8%) | +20% / -10% (-6%) | +19% / -9% | +27% / -10% (-7%) |
| `gen-top-20` | +28% / -10% | +20% / -9% (-6%) | +26% / -8% (-5%) | +13% / -11% (-7%) | +7% / -12% | +18% / -10% (-8%) | +44% / -8% | +17% / -9% (-8%) | +23% / -11% (-8%) | +19% / -8% (-5%) | +16% / -8% | +24% / -8% (-5%) |
| `gen-family` | +36% / -15% | +25% / -15% (-10%) | +36% / -13% (-6%) | +25% / -13% (-5%) | +9% / -19% | +27% / -14% (-11%) | +52% / -11% | +22% / -15% (-12%) | +31% / -14% (-9%) | +25% / -12% (-8%) | +26% / -12% | +33% / -13% (-9%) |
| `gen-decorrelated` | +22% / -9% | +17% / -10% (-7%) | +27% / -8% (-5%) | +15% / -10% (-7%) | +9% / -13% | +16% / -10% (-6%) | +44% / -7% | +18% / -10% (-8%) | +23% / -9% (-6%) | +19% / -9% (-6%) | +12% / -9% | +26% / -8% (-6%) |
| `gen-risk-off` | +19% / -10% | +20% / -10% (+8%) | +25% / -8% (-1%) | +8% / -12% (-8%) | -4% / -20% | +12% / -10% (+2%) | +28% / -9% | +18% / -9% (+11%) | +20% / -9% (-4%) | +7% / -10% (-6%) | -12% / -18% | +16% / -10% (-6%) |
| `gen-core-satellite` | +16% / -7% | +28% / -8% (+7%) | +12% / -14% (-12%) | -4% / -13% (-12%) | -1% / -13% | +10% / -9% (-4%) | +17% / -9% | +22% / -7% (+8%) | +15% / -11% (-7%) | -2% / -16% (-14%) | -3% / -14% | +12% / -10% (-5%) |
| `gen-shares` | +26% / -9% | +20% / -10% (-7%) | +25% / -8% (-5%) | +13% / -10% (-7%) | +7% / -11% | +16% / -10% (-8%) | +39% / -8% | +16% / -9% (-8%) | +21% / -10% (-7%) | +19% / -8% (-5%) | +16% / -7% | +24% / -8% (-5%) |
| `gen-lev2` | +40% / -19% | +27% / -22% (-20%) | +46% / -16% (-9%) | +15% / -20% (-16%) | +3% / -25% | +19% / -21% (-18%) | +69% / -16% | +24% / -22% (-19%) | +38% / -21% (-14%) | +25% / -19% (-15%) | +19% / -16% | +39% / -18% (-12%) |
| `gen-lev2-brake` | +40% / -19% | +29% / -21% (-19%) | +46% / -16% (-9%) | +12% / -20% (-18%) | +3% / -24% | +18% / -20% (-18%) | +69% / -16% | +17% / -21% (-18%) | +35% / -21% (-13%) | +23% / -19% (-15%) | +18% / -16% | +38% / -18% (-12%) |
| `gen-vol25-brake` | +38% / -19% | +30% / -21% (-19%) | +47% / -16% (-6%) | +15% / -19% (-16%) | +1% / -24% | +19% / -20% (-18%) | +67% / -16% | +21% / -20% (-18%) | +35% / -22% (-13%) | +21% / -19% (-15%) | +16% / -15% | +43% / -18% (-12%) |
| `gen-vol20` | +38% / -19% | +28% / -22% (-19%) | +48% / -15% (-5%) | +16% / -19% (-16%) | +3% / -25% | +21% / -21% (-16%) | +65% / -16% | +26% / -21% (-18%) | +37% / -21% (-14%) | +21% / -19% (-14%) | +15% / -15% | +43% / -18% (-11%) |

## Decorrelated pick (SYNTHETIC scenarios)

| # | id | family | rule | OOS Sharpe (generate) |
|---:|---|---|---|---:|
| 1 | gen_4957 | momentum | 3/10 oscillator momentum · VIX below VIX3M · vol target 20% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.75 |
| 2 | gen_4207 | breakout | Bollinger 20/2 breakout · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 2x SPY (SSO) · weekly check + 21d min hold | 0.62 |
| 3 | gen_6318 | trend | SuperTrend 10/3 ATR trend · VIX below VIX3M · ATR risk 2% · time stop · 2x QQQ (QLD) + covered call · weekly check + 21d min hold | 0.62 |
| 4 | gen_3469 | trend | MACD 12/26/9 trend · SPY 20d vol below 1y median · vol target 10% · profit-take 15% then trail · QQQ shares · weekly check + 21d min hold | 0.64 |
| 5 | gen_6372 | trend | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · equal weight · chandelier 3x ATR(22) · QQQ shares · weekly check | 0.65 |
| 6 | gen_6726 | breakout | NR7 narrow-range breakout · HYG/IEF above 50d SMA · vol target 10% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check + 21d min hold | 0.66 |
| 7 | gen_6203 | trend | SuperTrend 10/3 ATR trend · VIX below VIX3M · equal weight · time stop · SPY shares | 0.63 |
| 8 | gen_6416 | trend | Parabolic SAR 0.02/0.2 trend · VIX below VIX3M · vol target 20% · profit-take 15% then trail · 3x QQQ (TQQQ) · weekly check + 21d min hold | 0.72 |

## Caveats (SYNTHETIC scenarios)

- Generated prices from a five-factor model with hand-made crash shapes, not market data. The survivors were selected on the out-of-sample halves of these same paths and the decorrelated pick reads their out-of-sample returns, so the blends' out-of-sample numbers are in-sample for those choices. The DSR column deflates for the 7240 trials; no row reaching 0.95 means none of these out-of-sample Sharpes is distinguishable from the best of that many skill-less rules.
- Most survivors are QQQ trend and momentum rules with a VIX term-structure or credit filter: they hold the same asset at the same times, so mixing them diversifies little.
- Rows marked `no, leverage needs margin` (round 19) scale their split above 1x. The paper broker refuses margin (cash after an order must stay at or above zero), so the app does not accept them; the lab models the leverage as borrowing at the cash yield plus 1% a year, about what holding the share members' index exposure through 2x funds (QLD, SSO) would cost. Daily-reset funds rebalance every day where the lab trues the multiple up weekly, so their volatility drag differs somewhat.
