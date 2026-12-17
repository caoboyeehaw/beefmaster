# Round 28, theme `ensemble`: multi-sleeve strategies levered to a vol target

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Research note for beefmaster, 2026-12-17. Branch `claude/r28-ensemble` (worktree `/home/claude/wt28-ensemble`), commit `ef8d65f`, not pushed. Evaluator: `wave3/scripts/ensemble/` (Rust, uses the branch's `bm-backtest`). Outputs: `wave3/out/ensemble/`.

**Backtests do not guarantee live returns. Paper money only.**

## TL;DR

1. **Three new catalog strategies:**
   - `turbo_ensemble`: three equal-risk sleeves (vol targeting on SPY, a trend vote on QQQ, trend votes on TLT and GLD), levered to a 25% portfolio vol target. Exposure above 1x goes through UPRO, TQQQ, TMF and UGL, and only while SPY is calm. A Grossman-Zhou style drawdown brake sits on top.
   - `kelly_ensemble`: the same sleeves, each sized at half-Kelly from its own trailing three-year Sharpe, with the vol target as a cap.
   - `turbo_dip_ensemble`: the turbo book plus a fourth sleeve, an RSI(2) dip buy on SPY.
2. **Best result: `turbo_ensemble`.** Real underlyings with REAL-DERIVED leveraged funds, Dec 2007 to Sep 2026 (18.8 years), walk-forward OOS:
   - Walk-forward pick: Sharpe **0.84 ± 0.24**, CAGR 14.5%, max drawdown 23.6%.
   - Defaults, no selection: Sharpe 0.83, CAGR 13.3%, drawdown 18.4%.
   - SPY over the same days: 0.56, 11.0%, 53.9%. QQQ: 0.71, 15.9%, 51.2%.
   - At SPY's vol, turbo compounds **17.1–17.5%** a year against SPY's 11.0%. At 2x SPY's vol it compounds **29.9–30.8%**, against 16.8% for SPY on paper leverage and 15.2% for a real-derived 2x fund (SSO).
3. **The edge is not significant once trials are counted.**
   - Turbo's Sharpe over SPY is +0.29 ± 0.19, about 1.5 standard errors.
   - The deflated Sharpe against zero is 0.92 over 355 trials, below the 0.95 bar.
   - Without 2008 and 2022, QQQ buy-and-hold has the higher raw Sharpe (1.20 against 1.11).
   - On the bm-lab synthetic markets (8 seeds), turbo (median 0.29) ties plain `vol_target` (0.31-0.33) and beats SPY (0.17).
   - **This is a crash-avoidance edge on a hindsight-chosen tech index, not proven alpha.**
4. **Round 27's findings hold:**
   - Equal risk beats Kelly sizing. `kelly_ensemble` is worse everywhere: Sharpe 0.69 against 0.83 long, and 0.39 against 0.66 in 2022-26.
   - Leverage only scales CAGR. Every one of the 18 turbo grid settings lands at Sharpe 0.78-0.89, and CAGR runs from 8.8% to 22.8% with the target.
   - Choosing a setting in-sample does not help. PBO is 0.73, and the walk-forward pick is no better than the defaults.
5. **The four-sleeve dip version** matches turbo's Sharpe (0.83 at defaults) with a lower CAGR (11.9%) and a lower drawdown (16.2%). It is the best of the three on synthetic data (8 of 8 seeds above SPY, drawdown 29% against 39%).
   - I added it after seeing the first results, so treat it as snooped.

## Strategies added (exact ids)

| id | One line | Default symbols |
|---|---|---|
| `turbo_ensemble` | Equal-risk vol-target (SPY), trend (QQQ) and defensive-trend (TLT, GLD) sleeves, sized so that with every sleeve fully on the forecast vol is 25%. Gross is capped at 2x, levered only through the 3x/2x twins while SPY's 21-bar vol is under 25%, with a drawdown brake | SPY QQQ TLT GLD UPRO TQQQ TMF UGL |
| `kelly_ensemble` | The same sleeves, each at 0.5 x its trailing 756-bar Sharpe in vol units (losing sleeves get zero); the book's vol is capped at 25% | same |
| `turbo_dip_ensemble` | `turbo_ensemble` plus a fourth equal-risk sleeve: RSI(2) < 10 above the 200-bar SMA, out above the 5-bar SMA (as `rsi2`) | same |

How they are built (`crates/bm-backtest/src/strategies/ensemble.rs`):
- **Sleeves.** Every sleeve is computed inside the strategy from closes up to the current bar. There are no calls to other strategies or to the broker. Each sleeve is held at one unit of risk: its exposure is 1 / EWMA vol (λ = 0.94).
- **Sizing.** The book's forecast vol uses a 63-bar sample covariance. In `turbo` and `turbo_dip`, the scale is fixed by the book with every sleeve fully on. A sleeve that is off (trend down, no dip) leaves its risk unused, so a downtrend lowers gross exposure instead of piling the freed risk into the remaining sleeves.
- **Leverage through twins.** Long only, no margin. When gross exceeds 99% of equity, the same share of every exposure moves into its leveraged twin, the smallest share that fits.
- **A twin's multiple is read from the data:** the 63-bar slope of its daily returns on its underlying's, rounded to 0.5, with a minimum of 1.5. With only the four plain funds, or with SPY's 21-bar vol at or above `calm_vol`, the book stays at 0.99x or below.
- **Drawdown brake.** Exposure is multiplied by clamp(1 - drawdown / `dd_max`, 0.25, 1). The drawdown is measured from the strategy's own 252-bar equity peak, which is the Grossman-Zhou "exposure proportional to the cushion over a high-water-mark floor" rule. The rolling peak and the 0.25 floor keep it from sitting in cash forever.
- **Trading.** It trades when any weight moves by more than `band` (0.05), on a move to or from zero, and at month ends.

## Method

- **Engine.** The branch's `bm_backtest::run`: next-open fills (next-close on the flat long-history bars), 0.5 bp commission, 2 bp slippage (10 bp in the stress run), and cash at ^IRX.
- **Walk-forward.** Every config is run once over the whole calendar. Folds are 2 years in-sample and 1 year out-of-sample, rolling; 3 years in-sample as a robustness check. Each fold keeps the config with the best in-sample Sharpe (config 0 = defaults), and the kept OOS returns are stitched together. Standard errors are Mertens (`sharpe_se`).
- **Deflation.** DSR (`stats::dsr`) counts **all 355 configs of all 25 rows** in the run (strategies, catalog comparators, benchmarks and ablations), with the variance of OOS Sharpe across all of them. PBO (CSCV, `stats::pbo`) is computed within each grid on the OOS span.
- **Grids** come from `bm_backtest::grid::axes`:
  - each ensemble: `target_vol` {0.15, 0.25, 0.35} × `max_lev` {1, 2, 3} × `dd_max` {0, 0.25}, 18 configs;
  - catalog comparators: their own lab grids.
- **Matched risk.** "CAGR @ SPY vol" re-levers the stitched daily OOS excess returns so that their vol equals SPY's over the same days, with financing at the bill rate and no costs. That makes it a paper number. The tradable 2x comparison is the REAL-DERIVED SSO row.
- **Data:**
  - **REAL, long:** adjusted closes from iqueipopg/backtest-overfitting (MIT): SPY (1995), QQQ (1999), TLT (2002) and GLD (2004-11). These are flat bars, so signals fill at the next close. ^IRX is FRED DGS3MO. OOS runs 2007-12-06 to 2026-09-18.
  - **REAL, short:** the bm-data cache, OHLC, 2019-01-02 to 2026-08-28. OOS runs 2022-01-18 to 2026-08-28, only 4.6 years.
  - **REAL-DERIVED leveraged funds:** UPRO, SSO, TQQQ, TMF and UGL, rebuilt from the real underlyings. Each takes k x the daily return, less the expense ratio (0.84-0.95%), less (k-1) x (bill rate + 0.5% swap spread), accrued on calendar days. Opens, highs and lows are k x the move from the prior close.
  - **SYNTHETIC:** the bm-lab composite stress world (six stress scenarios and four ordinary stretches, shuffled per seed), 8 seeds. Its leveraged funds come from `bm_lab::stress::lever`, plus a 2x UGL built the same way.
- **Trials and revisions, counted honestly:**
  - 355 configs per run, the same set on every dataset.
  - Two design revisions after the first long run. First, `turbo_dip_ensemble` and two comparator rows were added (a snooping risk for the dip version). Second, a bug fix: a book at 0.99-1.0x could touch the twins while the market was not calm. The fix moved results by under 0.1 points.
  - Nothing else was tuned on the results. The defaults (25% target, 2x cap, 25% brake) were set before the first run.

## Results: REAL + REAL-DERIVED, Dec 2007 to Sep 2026 (18.8 years, IS 2y)

SPY OOS vol 19.7%. Trials 355.

| Strategy | Configs | WF OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR (355 trials) | PBO | CAGR @ SPY vol | CAGR @ 2x SPY vol | Sharpe − SPY ± SE |
|---|---|---|---|---|---|---|---|---|---|---|---|
| **turbo_ensemble** | 18 | **0.84 ± 0.24** | 14.5% | 15.9% | 23.6% | 0.62 | 0.92 | 0.73 | **17.5%** | **30.8%** | +0.29 ± 0.19 |
| kelly_ensemble | 18 | 0.72 ± 0.23 | 15.1% | 20.7% | 40.9% | 0.37 | 0.80 | 0.09 | 14.6% | 24.3% | +0.16 ± 0.22 |
| turbo_dip_ensemble | 18 | 0.78 ± 0.24 | 11.6% | 13.4% | 21.0% | 0.55 | 0.87 | 0.71 | 16.0% | 27.5% | +0.22 ± 0.17 |
| trend_ensemble (QQQ) | 18 | 0.72 ± 0.23 | 10.5% | 13.1% | 20.5% | 0.51 | 0.81 | 0.68 | 14.6% | 24.5% | +0.16 ± 0.19 |
| trend_ensemble (SPY) | 18 | 0.60 ± 0.24 | 7.2% | 10.0% | 19.1% | 0.37 | 0.64 | 0.83 | 11.9% | 18.7% | +0.04 ± 0.19 |
| vol_target (SPY) | 37 | 0.65 ± 0.23 | 9.5% | 13.1% | 24.1% | 0.40 | 0.72 | 0.38 | 13.1% | 21.2% | +0.10 ± 0.11 |
| vol_target (QQQ) | 37 | 0.81 ± 0.23 | 12.2% | 13.6% | 26.2% | 0.47 | 0.90 | 0.35 | 16.7% | 29.0% | +0.25 ± 0.14 |
| multi_tsmom_vol (SPY,QQQ,TLT,GLD) | 9 | 0.75 ± 0.23 | 7.4% | 8.1% | 13.2% | 0.56 | 0.84 | 0.91 | 15.3% | 26.1% | +0.19 ± 0.24 |
| multi_tsmom_vol (TLT,GLD) = defensive sleeve | 9 | 0.47 ± 0.23 | 5.7% | 9.7% | 19.6% | 0.29 | 0.42 | 0.51 | 9.1% | 12.8% | −0.09 ± 0.36 |
| rsi2 (SPY) = dip sleeve | 48 | 0.43 ± 0.23 | 4.1% | 6.5% | 17.5% | 0.24 | 0.36 | 0.33 | 8.3% | 11.0% | −0.13 ± 0.27 |
| lev_risk_parity (UPRO,TMF,UGL) | 36 | 0.53 ± 0.23 | 11.1% | 21.3% | 54.1% | 0.20 | 0.53 | 0.85 | 10.5% | 15.7% | −0.02 ± 0.26 |
| lev_tsmom_vol (QQQ,TQQQ) | 25 | 0.69 ± 0.23 | 17.4% | 26.4% | 41.1% | 0.42 | 0.77 | 0.50 | 13.9% | 22.9% | +0.13 ± 0.22 |
| vol_regime_leverage (SPY,UPRO) | 54 | 0.46 ± 0.23 | 10.9% | 28.0% | 45.2% | 0.24 | 0.41 | 0.77 | 8.9% | 12.4% | −0.10 ± 0.21 |
| **SPY buy-and-hold (1x)** | 1 | 0.56 ± 0.23 | 11.0% | 19.7% | 53.9% | 0.20 | 0.57 | – | 11.0% | 16.8% (paper 2x) | 0 |
| QQQ buy-and-hold | 1 | 0.71 ± 0.23 | 15.9% | 22.4% | 51.2% | 0.31 | 0.80 | – | 14.4% | 24.1% | +0.15 ± 0.09 |
| **SSO, 2x SPY (REAL-DERIVED)** | 1 | 0.52 ± 0.23 | 15.2% | 39.5% | 83.2% | 0.18 | 0.51 | – | 10.3% | 15.2% | −0.04 |
| UPRO, 3x SPY (REAL-DERIVED) | 1 | 0.52 ± 0.23 | 15.9% | 59.2% | 94.9% | 0.17 | 0.52 | – | 10.3% | 15.4% | −0.03 |
| 60/40 SPY/TLT | 1 | 0.63 ± 0.23 | 8.3% | 11.3% | 31.1% | 0.27 | 0.70 | – | 12.7% | 20.5% | +0.08 ± 0.13 |

### Defaults, no selection, and ablations (single fixed configs, same span)

| Row | OOS Sharpe | CAGR | Vol | Max DD | CAGR @ SPY vol | CAGR @ 2x SPY vol |
|---|---|---|---|---|---|---|
| **turbo_ensemble (defaults: 25%, 2x, brake 25%)** | **0.83** | 13.3% | 14.6% | 18.4% | 17.1% | 29.9% |
| turbo_dip_ensemble (defaults) | 0.83 | 11.9% | 12.9% | 16.2% | 17.1% | 29.9% |
| kelly_ensemble (defaults) | 0.69 | 11.5% | 15.5% | 22.6% | 13.9% | 22.9% |
| turbo, 1x only (`max_lev` 1) | 0.86 | 9.7% | 9.7% | 17.4% | 17.8% | 31.5% |
| turbo, no brake (`dd_max` 0) | 0.86 | 17.0% | 18.7% | 30.6% | 17.9% | 31.6% |
| turbo, 35% target, 3x cap | 0.79 | 15.6% | 18.9% | 22.6% | 16.2% | 27.8% |
| **turbo, 35%, 3x, no brake (grid point; the most aggressive)** | 0.87 | **22.8%** | n/a | 37.5% | 18.1% | n/a |
| turbo, always lever (`calm_vol` 2) | 0.77 | 12.5% | 14.8% | 19.1% | 15.9% | 27.2% |
| kelly, full Kelly | 0.70 | 11.8% | 15.6% | 22.7% | 14.2% | 23.5% |

What this shows:
- **Leverage scales CAGR, not Sharpe.** Turbo's Sharpe spans 0.78 to 0.89 across all 18 grid points, while its realised CAGR runs from 8.8% to 22.8%. The 1x-only book has the same Sharpe as the 2x book.
- **The real twins cost little.** The levered funds have decay, fees and a 0.5% swap spread built in, and the levered book's CAGR at matched vol (17.1%) is within 0.7 points of the 1x book's paper-levered figure (17.8%).
- **The calm gate helps a little.** Always levering cut Sharpe from 0.83 to 0.77.
- **The brake trades CAGR for drawdown at the same Sharpe on real data:** 17.0% / 30.6% without it against 13.3% / 18.4% with it, and Calmar 0.56 against 0.72. On synthetic data it costs Sharpe (0.31 against 0.26).
- **The sleeves are less diversifying than they look.** Daily correlations between the stand-alone sleeves, over OOS days:

| | vol_target SPY | trend QQQ | TLT/GLD trend | rsi2 SPY | SPY |
|---|---|---|---|---|---|
| vol_target SPY | 1 | 0.78 | −0.18 | 0.41 | 0.89 |
| trend QQQ | 0.78 | 1 | −0.09 | 0.32 | 0.59 |
| TLT/GLD trend | −0.18 | −0.09 | 1 | −0.12 | −0.21 |
| turbo_ensemble | 0.86 | 0.89 | 0.15 | 0.34 | 0.67 |

  The two equity sleeves correlate at 0.78. Only the defensive sleeve, which is weak on its own (Sharpe 0.47), and the dip sleeve (0.43) bring real diversification. In effect turbo is one levered equity bet with a trend brake and a bond/gold side; its beta to SPY is 0.54.

### Year by year (defaults, OOS; REAL + REAL-DERIVED)

| Year | turbo | turbo_dip | kelly | turbo no brake | trend_ens QQQ | vol_target SPY | SPY | QQQ | SSO 2x |
|---|---|---|---|---|---|---|---|---|---|
| 2008 | −11.4% | −9.9% | 14.2% | −21.0% | −5.7% | −17.2% | −36.8% | −41.7% | −67.3% |
| 2009 | 23.7% | 21.3% | −3.3% | 31.3% | 12.2% | 14.5% | 26.4% | 54.7% | 46.5% |
| 2010 | 31.2% | 22.3% | 21.8% | 37.3% | 11.9% | 13.2% | 15.1% | 20.1% | 26.2% |
| 2011 | 11.6% | 2.1% | 18.3% | 15.1% | 0.2% | −0.4% | 1.9% | 3.5% | −3.0% |
| 2013 | 39.6% | 34.6% | 39.5% | 49.3% | 23.6% | 28.6% | 32.3% | 36.6% | 70.4% |
| 2015 | −9.4% | −6.9% | −10.8% | −8.1% | −1.8% | −3.5% | 1.2% | 9.4% | −1.4% |
| 2017 | 41.4% | 41.1% | 40.9% | 44.2% | 26.3% | 20.8% | 21.7% | 32.7% | 44.1% |
| 2018 | −5.4% | −4.9% | −4.8% | −7.1% | 0.8% | −2.4% | −4.6% | −0.1% | −14.5% |
| 2020 | 16.5% | 13.6% | 17.4% | 25.4% | 17.9% | 7.3% | 18.3% | 48.4% | 22.5% |
| 2022 | −15.4% | −12.3% | −17.1% | −23.9% | −7.3% | −10.8% | −18.2% | −32.6% | −39.0% |
| 2023 | 27.3% | 25.0% | 27.8% | 37.2% | 24.1% | 20.6% | 26.2% | 54.9% | 46.5% |
| 2025 | 12.5% | 17.5% | −0.3% | 22.4% | 11.6% | 7.4% | 17.7% | 20.8% | 26.3% |

(All years: `out/ensemble/long_is2_yearly_default.md`.)

| Row (defaults) | Raw Sharpe, all | Without 2008 and 2022 | Without 2008 | Worst 21 days | 19 Feb to 23 Mar 2020 |
|---|---|---|---|---|---|
| turbo_ensemble | 0.93 | 1.11 | 1.01 | −15.5% | −14.2% |
| turbo_dip_ensemble | 0.94 | 1.12 | 1.02 | −15.3% | −14.1% |
| kelly_ensemble | 0.78 | 0.87 | 0.77 | −16.3% | −14.3% |
| turbo, no brake | 0.94 | 1.19 | 1.05 | −22.3% | −20.8% |
| trend_ensemble (QQQ) | 0.91 | 1.06 | 0.98 | −9.2% | −8.5% |
| SPY | 0.63 | 0.99 | 0.86 | −32.8% | −33.4% |
| QQQ | 0.77 | **1.20** | 1.00 | −30.2% | −27.2% |

Two weaknesses stand out. Turbo loses in sideways or whipsaw years (2015 −9.4%, 2018 −5.4%), when the trend votes flip and the levered book pays both ways. And in 2022, stocks and bonds fell together, so the defensive sleeve did not hedge.

## Robustness

**REAL + REAL-DERIVED, 3-year in-sample folds (OOS Dec 2008 to Sep 2026, which leaves out the 2008 crash):**

| Row | WF Sharpe ± SE | CAGR | Max DD | CAGR @ SPY vol | CAGR @ 2x | Defaults: Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|
| turbo_ensemble | 0.96 ± 0.24 | 15.2% | 20.3% | 18.5% | 34.0% | 0.92 / 15.0% / 18.4% |
| turbo_dip_ensemble | 0.84 ± 0.24 | 11.1% | 18.9% | 16.0% | 28.4% | 0.92 / 13.5% / 16.2% |
| kelly_ensemble | 0.69 ± 0.24 | 13.9% | 39.7% | 12.8% | 21.4% | 0.70 / 11.7% / 22.6% |
| SPY | 0.79 ± 0.24 | 15.0% | 33.7% | 15.0% | 26.2% | |
| QQQ | 0.94 ± 0.24 | 20.8% | 35.1% | 18.0% | 32.9% | |

Without 2008, turbo equals QQQ buy-and-hold on Sharpe (0.92-0.96 against 0.94) and on CAGR at matched risk.

**REAL OHLC + REAL-DERIVED, 2019-2026 (OOS Jan 2022 to Aug 2026, 4.6 years, next-open fills), defaults:**

| Row | Sharpe | CAGR | Max DD | CAGR @ SPY vol | CAGR @ 2x SPY vol |
|---|---|---|---|---|---|
| turbo_ensemble | 0.66 | 13.8% | 14.4% | 15.2% | 23.4% |
| turbo_dip_ensemble | 0.73 | 13.4% | 11.9% | 16.5% | 26.3% |
| kelly_ensemble | 0.39 | 9.7% | 18.8% | 9.9% | 12.4% |
| trend_ensemble (QQQ) | 0.82 | 12.0% | 8.0% | 18.5% | 30.6% |
| vol_target (SPY) | 0.54 | 10.2% | 13.4% | 12.8% | 18.3% |
| SPY | 0.58 | 13.5% | 22.1% | 13.5% | 19.9% |
| SSO (2x) | 0.54 | 18.2% | 42.5% | 12.7% | 18.2% |

The SE here is about 0.47, so this window settles nothing. Plain `trend_ensemble` on QQQ is the best row in it.

**Costs at 10 bp slippage (long, defaults):** turbo falls to 0.74 / 11.6% / 18.8%, turbo_dip to 0.71, and kelly to 0.59. The walk-forward pick is worse: 0.69 with a 36.6% drawdown. Turnover matters. A wider `band` would help, but I did not tune it.

**SYNTHETIC (bm-lab composite, 8 seeds; medians):**

| Row | WF Sharpe | CAGR | Max DD | CAGR @ SPY vol | Seeds WF Sharpe > SPY |
|---|---|---|---|---|---|
| turbo_ensemble | 0.29 | 5.5% | 39.1% | 6.3% | 7/8 |
| turbo_dip_ensemble | 0.30 | 5.3% | 29.1% | 6.4% | 8/8 |
| kelly_ensemble | 0.18 | 3.8% | 49.0% | 3.7% | 4/8 |
| vol_target (SPY / QQQ) | 0.31 / 0.33 | 5.6% / 5.9% | 31-34% | 6.9-7.1% | 8/8 |
| trend_ensemble (QQQ) | 0.31 | 4.9% | 25.8% | 6.7% | 5/8 |
| SPY / SSO / UPRO | 0.17 / 0.15 / 0.16 | 3.5% / −0.7% / −8.1% | 64% / 91% / 99% | 3.5% / 3.0% / 3.1% | – |

On generated markets, ensembling and leverage add nothing over a single vol-target rule. The best synthetic row is the existing `vol_regime_leverage` (0.35), which is among the weakest on real data (0.46). What survives is the vol-target effect, which is built into the generator (volatility clustering), and the avoided blow-ups of buy-and-hold on leveraged funds.

## Answer to the brief: CAGR at matched risk

Long REAL + REAL-DERIVED, Dec 2007 to Sep 2026, defaults with no selection; walk-forward pick in brackets:

| | At SPY's vol (19.7%) | At 2x SPY's vol (39.4%) |
|---|---|---|
| SPY | 11.0% | 16.8% (paper 2x at the bill rate); 15.2% real-derived SSO (DD 83%) |
| QQQ | 14.4% | 24.1% |
| **turbo_ensemble** | **17.1%** (17.5%) | **29.9%** (30.8%) |
| turbo_dip_ensemble | 17.1% (16.0%) | 29.9% (27.5%) |
| kelly_ensemble | 13.9% (14.6%) | 22.9% (24.3%) |
| trend_ensemble (QQQ) | 15.6% (14.6%) | 26.6% (24.5%) |
| vol_target (SPY) | 13.3% (13.1%) | 21.7% (21.2%) |

The matched-risk columns are paper re-scalings. The realised, tradable aggressive figure is the 35% / 3x / no-brake grid point: **22.8% CAGR with a 37.5% drawdown**, against SSO's 15.2% with 83%.

## Web evidence

- **Asness, Frazzini & Pedersen (2012), "Leverage Aversion and Risk Parity", FAJ 68(1).** Levered risk parity had a Sharpe of 0.53 against 0.40 for 60/40 over 1926-2010, at market-like vol. They argue that leverage-averse investors overprice risky assets, so levering safe assets pays. They also say the excess-return spread was not statistically significant, and they warn about forced deleveraging and financing costs. It is the case for levering diversified risk rather than concentrating it. In my test the defensive sleeve was too weak after 2008 (Sharpe 0.47, and the 2022 stock-bond crash) to carry that argument.
  - <https://www.aqr.com/Insights/Research/Journal-Article/Leverage-Aversion-and-Risk-Parity>
- **Harvey et al. (2018), "The Impact of Volatility Targeting", JPM 45(1).** Vol scaling lifts the equity Sharpe from 0.40 to about 0.48-0.51 (1927-2017) and cuts tails and max drawdown. Bonds, currencies and commodities gain little. For a 60/40 or risk-parity portfolio, a second, portfolio-level scaling step adds a little more. This fits what I found: the equity vol-target sleeve does the work.
  - <https://people.duke.edu/~charvey/Research/Published_Papers/P135_The_impact_of.pdf>
- **Cederburg, O'Doherty, Wang & Yan (2020), "On the performance of volatility-managed portfolios", JFE 138(1).** Over 103 strategies tested in real time, volatility management beats the unmanaged version in only 53 cases on Sharpe (8 significantly). The market factor itself underperforms (0.42 against 0.46). This is a caution that the vol-target edge is fragile out of sample.
  - <https://www.lehigh.edu/~xuy219/research/COWY.pdf>
- **Grossman & Zhou (1993), "Optimal Investment Strategies for Controlling Drawdowns", Math. Finance 3(3).** With wealth kept at or above α x its running maximum, the optimal risky holding is proportional to the cushion over that moving floor. My brake is a capped and floored version of that rule. I used a rolling 252-bar peak and a 0.25 floor so the book cannot lock itself in cash, which departs from the paper.
  - <https://ideas.repec.org/a/bla/mathfi/v3y1993i3p241-276.html>
- **Leveraged-ETF path dependence.** Background for the REAL-DERIVED construction and the calm gate: daily-reset funds lose roughly k(k−1)/2 x σ² a year to rebalancing (Cheng & Madhavan 2009; Avellaneda & Zhang).
  - <https://math.nyu.edu/~avellane/LeveragedETF20090515.pdf>
  - <https://link.springer.com/article/10.1057/jam.2010.16>

## Caveats

- **QQQ is a hindsight choice.** Its 1999-2026 return is a survivor and winner effect (round 27 measured about 11.7 points a year from survivor lists on mega-tech). The trend sleeve is on QQQ because round 27 found trend works there, so that choice also uses the past.
- **The 2008 crash carries much of the edge over QQQ.** With 3-year folds, which drop 2008, the edge over QQQ disappears.
- **The leveraged funds are rebuilt, not real.** Real UPRO and TQQQ started in 2009-2010, and real funds' tracking error, swap terms and intraday NAV gaps are not modelled. The financing spread (0.5%) is an assumption.
- **The long data are closes only.** Signals fill at the next close, with no gaps or opens. The 2019-2026 OHLC run (next-open fills) is consistent but short.
- **Gap risk remains.** A gap before the EWMA vol and the 21-bar calm test react can still cost 14-22% in a month (March 2020: −14% with the brake, −21% without).
- **`kelly_ensemble`'s trailing three-year Sharpe** has an SE near 0.6, so its sizes are mostly noise. Expect it to lag regime changes. It won 2008 (+14%) because the equity sleeves had a poor three-year record going in, then lost in 2009 for the same reason.
- **`turbo_dip_ensemble` was added after the first results** and is snooped. Its dip sleeve rule (RSI 10, 200-bar trend, 5-bar exit) is the catalog default, not tuned.
- **All trials are deflated together (N = 355),** but not the lab's or round 27's earlier search that picked these sleeve families.

## Files and integration notes

- **Code:** `crates/bm-backtest/src/strategies/ensemble.rs` (new). Small additive edits:
  - `strategies/mod.rs`: `mod ensemble;` and `d.extend(ensemble::defs())`.
  - `grid.rs`: three grid entries.
  - `source.rs`: the new file in `FILES`.
  - `tests.rs`: the round-28 block at the end. Also two existing lines changed:
    - The catalog-count assertion is now **103** (was 100). Other round-28 branches will conflict here; the integrator should set it to the final total.
    - `market()`'s seed grouping adds `ROUND28_ENSEMBLE` to the late group, so pinned baselines keep their paths.
- **Checks:** `cargo fmt --all --check`, `cargo clippy -j 2 -p bm-backtest --all-targets -D warnings` and `cargo test -j 2 -p bm-backtest` (247 passed) are clean. `bm-lab`, `bm-blend` and the app were not tested. `bm_blend::family` maps unknown ids to "other".
- **Evaluator:** `wave3/scripts/ensemble/src/main.rs` (with `synth.rs`, `synth_summary.py` and `yearly.py`). Run it as `ensemble-eval long <ext-csv-dir> <cache-dir> | short <cache-dir> | synth 8`, with the env vars `IS_Y`, `SLIP_BPS` and `SPREAD`.
- **Outputs** (`wave3/out/ensemble/`):
  - `long_is2_*`, `long_is3_*`, `short_is2_*` and `slip10/`: summaries, every config's OOS stats (`*_configs.csv`), and daily OOS returns with dates (`*_oos_daily.csv`);
  - `synth_*`: the synthetic runs;
  - `long_is2_yearly_*.md`: the yearly tables.
