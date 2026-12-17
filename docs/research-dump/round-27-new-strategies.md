# New strategy candidates vs the app's best, under the same walk-forward (wave 2)

> Filed from the wave 2 research workspace on 17 December 2026. Scripts, CSVs and caches it names were in that workspace and are not in the repo; no price data is committed. The summary of this round is `round-27`.

Date: 2026-12-17. This is research only. Nothing in the repo was changed. The code is a scratch crate outside the repo, at `wave2/scripts/newstrats/`. It depends on `bm-backtest` and `bm-lab` by path, and every run goes through the engine's own `run_strategy` / `run`, so fills, costs and cash match the app. Outputs are in `wave2/out/newstrats/`.

**The short answer.** None of the six candidates beats buy-and-hold or 60/40 on Sharpe by more than its standard error, on synthetic or on real data. One is worth adding: **Adaptive Asset Allocation** (N1). It has the best real-data multi-asset result, and it is robust to costs. A second, the **trend core with a dip overlay** (N5), is optional. It cuts SPY's drawdown from 55% to 12% at buy-and-hold Sharpe, but on synthetic data it is weak, and the app can already build it as a blend. The rest duplicate what the catalog has or lose.

## 1. Which suggested ideas the app already has (so they were dropped)

| Suggested idea | Already in the catalog as |
|---|---|
| Multi-asset time-series momentum with vol targeting (1/3/12-month) | `multi_tsmom_vol` (21/63/126/252-bar votes x inverse vol), `managed_futures_trend` (EMA crosses, portfolio vol target), `trend_ensemble`, `tsmom` |
| Dual momentum with a T-bill filter | `dual_momentum` (GEM, ^IRX hurdle), `diversified_dual_momentum`, `lev_dual_momentum` |
| Inverse-vol risk parity with a trend filter | `risk_parity` (inverse vol), `multi_tsmom_vol` (inverse vol x trend), `lev_risk_parity` (trend + vol, levered) |
| VIX/VIX3M term-structure timing | `vix_term_structure` (plus the VIX-term exits in `lev_sector_momentum`, `lev_dip_contango`) |
| Short-term reversal on a trend core | Partly: `rsi2` and `ibs_reversion` (dip buys above an SMA, all-in or all-out), `lev_dip_buyer`. No version holds a trend core and adds to it on dips, so N5 tests that. |

## 2. Candidates built (published evidence, not in the catalog)

| Id | Rule (monthly unless noted) | Source |
|---|---|---|
| N1 `adaptive_asset_allocation` | Rank 9 ETFs (SPY IWM EFA EEM VNQ IEF TLT GLD DBC) by `lookback`-bar excess return. Take the `top_k`, optionally drop any with a return at or below cash. Weight them by **long-only minimum variance** on a `cov_window`-bar covariance, shrunk 10% to its diagonal. Empty slots stay in cash. | Butler, Philbrick, Gordillo & Varadi (2012), SSRN 2328254; Keller & Butler (2014), SSRN 2493465 |
| N2 `flexible_asset_allocation` | 7 ETFs (SPY EFA EEM SHY AGG DBC VNQ). Rank on momentum, volatility and average correlation over `lookback` bars. Total score = rank_mom + `w_vol` x rank_vol + `w_corr` x rank_corr. Hold the best `top_n` at 1/n each, and send a pick with non-positive excess momentum to cash. | Keller & van Putten (2012), SSRN 2193735 |
| N3 `bold_asset_allocation` | **Canary** SPY/EEM/EFA/BND, scored by 13612W. If any canary is negative (`breadth` 1), go fully defensive. Offensive: the top `off_top` of QQQ/EEM/EFA/BND by price over its 13-month-end SMA. Defensive: the top `def_top` of TIP/DBC/BIL/IEF/TLT/LQD/BND, where a pick below BIL becomes BIL. Real data uses the paper's tickers except EEM for VWO and EFA for VEA. Synthetic data uses AGG for BND, SHY for BIL and HYG for LQD, with no TIP. | Keller (2022), SSRN 4166845; Keller & Keuning (2018), SSRN 3212862 |
| N4 `trend_risk_parity` | 8 ETFs (SPY EFA EEM TLT IEF GLD DBC VNQ). Weights come from **covariance** risk parity: `method` 0 is ERC by cyclical coordinate descent, 1 is HRP, and 2 is inverse vol as a control. An asset below its `trend`-bar SMA is zeroed, and its weight goes to cash. | Maillard, Roncalli & Teiletche (2010), JPM 36(4); Lopez de Prado (2016), JPM 42(4); Clare, Seaton, Smith & Thomas (2016), JBEF 9 |
| N5 `trend_dip_overlay` | SPY, daily. Hold a core of `core` (0.6) while the close is above the SMA(`trend`). Add the remaining 1 - core on a dip (RSI(2) < `rsi_entry`, or IBS < `ibs_entry`) while still in the uptrend. Drop the overlay on a close above the prior high, after `max_hold` bars, or when the trend breaks. | Lehmann (1990) QJE; Jegadeesh (1990) JF; Connors & Alvarez (2009) |
| N6 `downside_vol_target` | SPY, daily. Weight = min(1, `target_vol` / downside semideviation x sqrt 2 over `window` bars), rebalanced past a band. | Wang & Yan (2021), J. Banking & Finance 131; Moreira & Muir (2017) |

Unit checks (`newstrats selftest`): the min-variance weights give equal marginal risk, ERC gives exactly equal risk contributions, and HRP gives the lowest-variance cluster the most weight.

## 3. Method (identical for new and existing strategies)

- Every config runs once over the whole history through the engine: signals at the close, fills at the next open, 0.5 bp commission, 2 bp slippage (the lab's liquid-ETF tier), and cash at ^IRX. Results are mapped onto SPY buy-and-hold's calendar.
- Walk-forward uses `bm_backtest::walkforward::{folds, walk_forward}`, the code the app uses. Folds are 3 years in-sample and 1 year out-of-sample, rolled yearly. Each fold keeps the best in-sample Sharpe, with config 0 (the defaults) winning ties, and only its out-of-sample returns are kept. One real set is also run at 2 y / 1 y so that the OOS window includes 2008, and the short cache at 2 y / 0.5 y, the app's own `WalkForwardSpec` default.
- Existing strategies are searched over their own lab grids from `bm_backtest::grid`. New ones get grids of 8 to 24 configs.
- Statistics:
  - **SE** is the Mertens/Opdyke Sharpe standard error of the stitched OOS excess returns, annualised.
  - **DSR own** is the Bailey and Lopez de Prado deflated Sharpe ratio over the strategy's own grid, computed exactly as `walk_forward_run` does.
  - **DSR all** counts **every config of every strategy in the run** as a trial: 227 on synthetic and the short real cache, 82 and 116 on the long real sets.
  - DSR tests "true Sharpe > 0 after the search", not "beats SPY". The beats-SPY question is the **Sharpe - SPY** and **Sharpe - 60/40** columns, paired on the same days, with Jobson-Korkie/Memmel SEs.

## 4. Results

### 4a. SYNTHETIC: 16 seeds of a composite world

The world is the six `bm-lab stress` scenarios (2008-like, 2020-like, 2022-like, chop, tech crash, steady bull) plus four ordinary stretches, in a seed-shuffled order after bm-lab's warm-up. That gives about 6,000 bars and 20 OOS folds per seed. Pooled = the mean over the 16 independent seeds, with SE = rms(SE)/4.

| Strategy | Configs | OOS Sharpe ± SE (median seed) | Pooled Sharpe ± SE | Max DD (median) | Pooled vs SPY | Pooled vs 60/40 | DSR all (median) |
|---|---|---|---|---|---|---|---|
| N1 adaptive_asset_allocation | 24 | 0.29 ± 0.22 | 0.25 ± 0.06 | 30.2% | +0.06 ± 0.06 | -0.01 ± 0.05 | 0.32 |
| N2 flexible_asset_allocation | 24 | 0.15 ± 0.22 | 0.14 ± 0.06 | 37.8% | -0.04 ± 0.05 | -0.12 ± 0.05 | 0.12 |
| N3 bold_asset_allocation | 8 | 0.25 ± 0.22 | 0.20 ± 0.06 | 38.5% | +0.01 ± 0.06 | -0.06 ± 0.05 | 0.20 |
| N4 trend_risk_parity | 18 | 0.09 ± 0.22 | 0.15 ± 0.06 | 18.8% | -0.04 ± 0.06 | -0.11 ± 0.04 | 0.15 |
| N5 trend_dip_overlay | 17 | 0.14 ± 0.22 | 0.16 ± 0.06 | 26.3% | -0.02 ± 0.05 | -0.09 ± 0.05 | 0.18 |
| N6 downside_vol_target | 10 | 0.32 ± 0.22 | 0.31 ± 0.06 | 34.7% | **+0.13 ± 0.02** | +0.06 ± 0.03 | 0.38 |
| E vol_target | 37 | 0.32 ± 0.22 | 0.32 ± 0.06 | 30.7% | **+0.14 ± 0.02** | +0.06 ± 0.03 | 0.39 |
| E managed_futures_trend | 19 | 0.28 ± 0.22 | 0.29 ± 0.06 | 23.0% | +0.10 ± 0.05 | +0.03 ± 0.04 | 0.30 |
| E risk_parity | 4 | 0.25 ± 0.22 | 0.25 ± 0.06 | 27.5% | +0.07 ± 0.04 | 0.00 ± 0.03 | 0.29 |
| E trend_ensemble | 6 | 0.21 ± 0.22 | 0.24 ± 0.06 | 23.4% | +0.06 ± 0.04 | -0.02 ± 0.05 | 0.30 |
| E multi_tsmom_vol | 9 | 0.19 ± 0.22 | 0.19 ± 0.06 | 16.6% | +0.01 ± 0.06 | -0.07 ± 0.05 | 0.18 |
| E rsi2 | 8 | 0.09 ± 0.22 | 0.10 ± 0.05 | 16.8% | -0.08 ± 0.07 | -0.16 ± 0.07 | 0.09 |
| E dual_momentum / diversified / vaa / faber | 3-18 | 0.06-0.12 | 0.05-0.12 | 26-53% | -0.06 to -0.13 | -0.14 to -0.21 | <0.11 |
| B 60/40 SPY/TLT | 1 | 0.25 ± 0.22 | 0.26 ± 0.06 | 36.7% | +0.07 ± 0.02 | 0 | 0.30 |
| B 1/N (AAA set) | 1 | 0.21 ± 0.22 | 0.23 ± 0.06 | 47.1% | +0.04 ± 0.02 | -0.03 ± 0.02 | 0.23 |
| B SPY buy-and-hold | 1 | 0.18 ± 0.22 | 0.18 ± 0.06 | 63.8% | 0 | | |

The synthetic world is harsh, with SPY at 3.7% CAGR. Each phase's volatility is fixed, so vol-managed rules (N6, `vol_target`) get the only significant edge, and that is a property of the generator. Full tables: `out/newstrats/synth/synth_summary.md`, `synth_per_seed.md` and `synth_rows.csv`.

### 4b. REAL, long history (adjusted closes only)

The source is `iqueipopg/backtest-overfitting` (MIT): `data/{SPY,QQQ,EFA,TLT,GLD}.csv`, Date and adjusted close, from 1995 (SPY) and 2004-11 (GLD). Over the 1,925 common days its daily returns match the other helper's brownbear cache to within 0.01 bp, with 0 days off by more than 5 bp. SPY falls 55.2% from 2007-10-09 to 2009-03-09, as it should. The files are stored as fetched in `out/newstrats/ext-iqueipopg/`. The bars are flat, with no open, high or low, so fills land at the next close and the IBS variant cannot run. ^IRX is the FRED DGS3MO stand-in from the cache.

**SPY strategies, OOS 1999-02 to 2026-09 (28 folds, 82 trials):**

| Strategy | OOS Sharpe ± SE | CAGR | Max DD | vs SPY | DSR all | At 10 bp slippage: Sharpe / DD |
|---|---|---|---|---|---|---|
| N5 trend_dip_overlay (RSI2) | **0.54 ± 0.19** | 6.0% | **12.4%** | +0.12 ± 0.17 | 0.99 | 0.42 / 13.6% |
| N6 downside_vol_target | 0.39 ± 0.19 | 6.5% | 44.3% | -0.03 ± 0.08 | 0.95 | 0.39 / 44.6% |
| E vol_target | 0.39 ± 0.19 | 6.7% | 46.7% | -0.03 ± 0.08 | 0.95 | 0.40 / 48.5% |
| E trend_ensemble | 0.37 ± 0.19 | 5.2% | 22.4% | -0.05 ± 0.15 | 0.93 | 0.27 / 25.0% |
| E rsi2 | 0.59 ± 0.19 | 5.8% | 8.3% | +0.17 ± 0.22 | 1.00 | **0.29** / 12.1% |
| E golden_cross | 0.49 ± 0.19 | 7.8% | 30.0% | +0.06 ± 0.15 | 0.98 | 0.48 / 30.1% |
| B SPY buy-and-hold | 0.42 ± 0.19 | 8.7% | 55.2% | | | 0.42 / 55.2% |

**SPY / EFA / TLT / GLD, 2 y / 1 y folds, OOS 2007-12 to 2026-09 (19 folds, 116 trials):**

| Strategy | OOS Sharpe ± SE | CAGR | Max DD | Calmar | vs SPY | vs 60/40 | DSR all | 10 bp: Sharpe |
|---|---|---|---|---|---|---|---|---|
| N1 adaptive_asset_allocation (top 2-3 of 4) | **0.75 ± 0.23** | 9.9% | 20.9% | 0.47 | +0.19 ± 0.25 | +0.10 ± 0.21 | 0.98 | 0.71 |
| N4 trend_risk_parity | 0.51 ± 0.23 | 5.7% | 23.4% | 0.25 | -0.05 ± 0.23 | -0.13 ± 0.19 | 0.87 | 0.49 |
| N6 downside_vol_target (SPY) | 0.52 ± 0.23 | 8.1% | 27.6% | 0.29 | -0.04 ± 0.10 | -0.12 ± 0.15 | 0.87 | 0.52 |
| E risk_parity | 0.67 ± 0.23 | 8.0% | 23.7% | 0.34 | +0.11 ± 0.18 | +0.03 ± 0.13 | 0.96 | 0.66 |
| E vol_target (SPY) | 0.62 ± 0.23 | 9.1% | 24.1% | 0.38 | +0.06 ± 0.11 | -0.02 ± 0.16 | 0.94 | 0.60 |
| E faber_gtaa | 0.63 ± 0.23 | 6.2% | 12.2% | 0.51 | +0.08 ± 0.27 | -0.01 ± 0.24 | 0.95 | 0.61 |
| E multi_tsmom_vol | 0.56 ± 0.23 | 5.6% | 16.0% | 0.35 | 0.00 ± 0.26 | -0.08 ± 0.22 | 0.90 | 0.54 |
| E tsmom / dual_momentum | 0.45 / 0.26 | 4.8% / 4.5% | 18.0% / 33.7% | | -0.11 / -0.30 | | 0.80 / 0.51 | |
| B 60/40 | 0.64 ± 0.23 | 8.4% | 30.3% | 0.28 | +0.08 ± 0.13 | 0 | 0.95 | 0.64 |
| B 1/N | 0.59 ± 0.23 | 7.7% | 28.7% | 0.27 | | | 0.93 | |
| B SPY buy-and-hold | 0.56 ± 0.23 | 11.1% | 53.4% | 0.21 | | | | 0.56 |

With 3 y / 1 y folds (OOS 2008-12 to 2026-09, which misses the 2008 fall), the order changes: SPY 0.80 ± 0.24, 60/40 0.81, N6 0.76, `vol_target` 0.75, 1/N 0.76, `risk_parity` 0.72, N1 0.70 (DD 21.8% vs 33.7%), N4 0.66. **Without a bear market in the OOS window, nothing beats buy-and-hold.** The case for every one of these is a lower drawdown at similar Sharpe. Files: `out/newstrats/long/`, `long/is2/`, `long/slip10*/`.

### 4c. REAL, the other helper's cache (all strategies, 2019-01 to 2026-08 only)

These numbers come from `wave2/data/bm-home/cache`, read directly. VTV and HYG are missing, so DIA stands in for VTV in `vaa_breadth` and `diversified_dual_momentum`. The OOS window is only 4.5 or 3.6 years and almost all bull market, so the SEs are about 0.5 and no row is distinguishable from another.

| Strategy | 2 y / 0.5 y, OOS 2022-02..2026-08: Sharpe ± SE, Max DD | 3 y / 1 y, OOS 2023-02..2026-08: Sharpe ± SE, Max DD |
|---|---|---|
| N1 AAA | 0.23 ± 0.47, 22.4% | 0.54 ± 0.54, 12.6% |
| N2 FAA | 0.21 ± 0.47, 8.9% | 0.26 ± 0.53, 8.9% |
| N3 BAA | 0.17 ± 0.47, 19.8% | 0.18 ± 0.53, 19.8% |
| N4 trend risk parity | 0.47 ± 0.47, 7.1% | 0.53 ± 0.53, 5.7% |
| N5 trend + dip overlay | 0.84 ± 0.47, 5.6% | 0.98 ± 0.54, 5.4% |
| N6 downside vol target | 0.69 ± 0.47, 17.3% | 0.87 ± 0.53, 13.9% |
| E rsi2 | 1.16 ± 0.45, 2.9% | 1.35 ± 0.51, 2.9% |
| E vol_target | 0.59 ± 0.48, 17.3% | 0.91 ± 0.54, 12.2% |
| E multi_tsmom_vol | 0.63 ± 0.48, 11.2% | 0.82 ± 0.54, 8.5% |
| E trend_ensemble | 0.49 ± 0.48, 14.4% | 0.94 ± 0.54, 8.1% |
| E vaa_breadth / managed_futures_trend | -0.11 / 0.10 | 0.02 / 0.44 |
| B 60/40 | 0.14 ± 0.47, 23.6% | 0.58 ± 0.53, 12.8% |
| B SPY buy-and-hold | 0.62 ± 0.47, 22.1% | 1.03 ± 0.52, 18.8% |

On this cache, DSR over all 227 trials ranges from 0.01 to 0.73; nothing reaches 0.95. Files: `out/newstrats/real/is2_oos0.5/`, `real/is3_oos1/`.

## 5. Verdicts

| Candidate | Verdict | Why |
|---|---|---|
| **N1 Adaptive Asset Allocation** | **Add** | It is the best multi-asset result on long real data: 0.75 ± 0.23 against SPY 0.56 and 60/40 0.64, with drawdown 21% against 53%. It is nearly unchanged at 10 bp, and the defaults alone score 0.74, so the result does not depend on the search. On synthetic data it equals 60/40 (0.25 vs 0.26), so the edge is not significant anywhere. Of the risk-weighting candidates, min-variance weighting is the only genuinely new mechanism. |
| N5 trend core + dip overlay | Optional, low priority | Long real: 0.54 ± 0.19 with drawdown 12.4% against 55%. Unlike `rsi2` (0.59, falling to 0.29 at 10 bp), it holds up at 10 bp: 0.42 with 13.6% drawdown. On synthetic data it is weak (0.16, below 60/40). Blend mode can already make it from `golden_cross` or `faber` plus `rsi2`. |
| N6 downside vol target | Don't add as a new id | It matches `vol_target` within 0.01 Sharpe everywhere. At most, add a `downside` switch to `vol_target`. |
| N4 trend-filtered ERC/HRP | Don't add | ERC and HRP add nothing over the inverse vol in `risk_parity` and `multi_tsmom_vol`. At most, add a `method` parameter to `risk_parity`. |
| N3 Bold Asset Allocation | Don't add | On synthetic data it is below 60/40 (-0.06 ± 0.05). On the real cache it scores 0.17 to 0.18, against SPY 0.62 to 1.03. Which canary switches caused that was not traced. |
| N2 Flexible Asset Allocation | Don't add | It is the worst candidate on synthetic data (-0.12 ± 0.05 vs 60/40). |

For context, the best existing strategies under this same test:

- Synthetic: `vol_target` (0.32) and `managed_futures_trend` (0.29).
- Long real SPY set: `rsi2` (0.59, but cost-fragile) and `golden_cross` (0.49).
- Long real 4-asset set: `risk_parity` (0.67) and `faber_gtaa` (0.63, drawdown 12%).

## 6. How each would be added to the catalog (sketches, not applied)

All of them go in `crates/bm-backtest/src/strategies/diversifiers.rs`, or N1 to N4 in a new `allocation.rs` registered in `mod.rs::defs()`. Each needs a `grid.rs` entry and a `docs/STRATEGY-LAB.md` row.

**N1 (recommended)**

```rust
fn aaa_info() -> StrategyInfo {
    equity_info(Meta { id: "adaptive_asset_allocation",
        name: "Adaptive Asset Allocation (momentum picks, minimum-variance weights)",
        citation: "Butler, Philbrick, Gordillo & Varadi (2012), SSRN 2328254; Keller & Butler (2014), SSRN 2493465",
        description: "Month end: rank by lookback-bar excess return, keep top_k (abs_filter: drop non-positive, slot to cash), weight by long-only minimum variance on a cov_window-bar covariance shrunk 10% to its diagonal." },
      vec![p("lookback","Momentum lookback (bars)",126.0,21.0,252.0), p("top_k","Assets held",5.0,1.0,9.0),
           p("cov_window","Covariance window (bars)",60.0,20.0,252.0), p("abs_filter","Cash filter (0/1)",1.0,0.0,1.0),
           p("band","Rebalance band",0.03,0.0,0.3)],
      &["SPY","IWM","EFA","EEM","VNQ","IEF","TLT","GLD","DBC"], (2, 20))
}
// on_bar: rebalance_due -> scored excess momentum -> top(k) -> min_var(&shrunk_cov(picks, cov_window))
//         -> w[i] = mv * kept/k -> apply(ctx, syms, &w, band)    (min_var: projected gradient on the simplex,
//            ~40 lines, as in wave2/scripts/newstrats/src/strats.rs)
// grid.rs: "adaptive_asset_allocation" => vec![("lookback", vec![63.0,126.0,189.0]),
//          ("top_k", slots(&[2.0,3.0,5.0], ctx.n_symbols)), ("cov_window", vec![60.0,126.0]), ("abs_filter", vec![0.0,1.0])],
```

**N5 (optional)**

```rust
// trend_dip_overlay, symbols &["SPY"], (1,1); params trend 200 [50,300], core 0.6 [0,1], signal 0 (RSI2) / 1 (IBS),
// rsi_entry 10 [2,30], ibs_entry 0.2 [0.05,0.4], max_hold 5 [1,20]. State: overlay_from: Option<usize>, target: f64.
// Each bar: up = close > sma(trend); start overlay if up && dip; end it on close > prior high, max_hold, or !up;
// target = if up {core} else {0} + if overlay {1-core} else {0}; set_weight only when the target changes.
```

**N6, N4: options on existing ids**

```rust
// vol_target: p("downside","Downside semideviation (0/1)",0.0,0.0,1.0); when 1, var uses min(r,0)^2 * 2.
// risk_parity: p("method","0 inverse vol, 1 ERC, 2 HRP",0.0,0.0,2.0), p("trend","SMA filter (0 = off)",0.0,0.0,300.0).
```

**N3, N2 (not recommended)**

`bold_asset_allocation` needs fixed roles: canary SPY,VWO,VEA,BND; offensive QQQ,VWO,VEA,BND; defensive TIP,DBC,BIL,IEF,TLT,LQD,BND. The universe is their union, with params `n_canary`/`n_off` or a fixed symbol layout, and required symbols SPY QQQ VWO VEA BND TIP DBC BIL IEF TLT LQD. `flexible_asset_allocation` uses symbols SPY EFA EEM SHY AGG DBC VNQ, with params lookback 84, top_n 3, w_vol 0.5 and w_corr 0.5.

## 7. Caveats

- **Synthetic** data comes from bm-lab's generator. Its phase drifts and fixed volatility favour trend and vol-scaling, and its idiosyncratic noise is a random walk, so cross-sectional picks only work through factor loadings.
- **Real long** data is adjusted closes only, with five ETFs (today's survivors). Fills land at the next close instead of the next open, and there is no IBS. Fold timing matters: with OOS starting in Dec 2007, N1 beats SPY by 0.19; starting in Dec 2008, it trails by 0.10.
- **Real short** cache: 7.7 years, mostly bull market. Treat it as one regime.
- DSR near 1 on the long real sets means "Sharpe > 0 survives the search", not "beats SPY". No paired Sharpe difference against SPY or 60/40 is significant at 2 SE on real data.

## 8. Reproduce

```sh
cd /mnt/project-files/beefmaster-research/wave2/scripts/newstrats
CARGO_TARGET_DIR=/home/claude/scratch-newstrats-target ORT_SKIP_DOWNLOAD=1 cargo build --release --offline
B=/home/claude/scratch-newstrats-target/release/newstrats; W=/mnt/project-files/beefmaster-research/wave2
OUT=$W/out/newstrats/synth $B synth 16
OUT=$W/out/newstrats/real/is3_oos1 IS_Y=3 OOS_Y=1 $B real $W/data/bm-home/cache
OUT=$W/out/newstrats/long IS_Y=3 OOS_Y=1 $B long $W/out/newstrats/ext-iqueipopg $W/data/bm-home/cache spy   # or four
# SLIP_BPS=10 for the cost check; THREADS (default 4)
```
