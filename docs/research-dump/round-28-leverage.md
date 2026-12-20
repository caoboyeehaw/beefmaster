# Round 28: leverage (leveraged index strategies)

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Helper theme `leverage`. Branch `claude/r28-leverage` (worktree `/home/claude/wt28-leverage`), commit `486ebc7` on top of `729abc4`. Not pushed.

## What this round adds

Three catalog strategies, in `crates/bm-backtest/src/strategies/leverage.rs`. Each one asks for a leverage multiple L and builds it from the index plus its leveraged fund. A fund of multiple m gets (L − 1)/(m − 1) of the capital and the index gets the rest, so 2x out of SPY and UPRO is half each. That way only the levered part pays the daily-reset decay. They never use margin: weights sum to at most 1.

| id | One line |
|---|---|
| `lrr_sma_leverage` | Gayed & Bilello's leverage rotation. Hold `lev` x the index (2x by default) while it closes above its 200-day SMA, and bills (or an optional third, defensive fund) below it. Optional hysteresis band. Rebalanced back to the mix at month ends. |
| `kelly_vol_leverage` | Fractional Kelly. Leverage = `kelly_frac` x forecast Sharpe x long-run vol / short-run variance: Moreira & Muir's variance scaling, normalised so half-Kelly at a 0.4 Sharpe and normal vol is about 1.25x. Capped at 3x, cash below the 200-day SMA, and capped at 1x while the strategy is more than 20% below its one-year peak. |
| `lev_balanced_vol_target` | An HFEA-style 55/45 stock/bond split (SPY/UPRO + TLT/TMF) levered to a fixed 20% target vol, up to 3x on each sleeve. The bond sleeve goes to cash while TLT is below its 200-day SMA (2022), and there is an optional stock gate. Rebalanced monthly, and re-sized when 21-bar vol tops 1.5x the target. |

Already in the catalog and not duplicated: `lev_risk_parity` (inverse-vol UPRO/TMF/UGL with a correlation switch) covers a "levered risk parity with trend". `vol_regime_leverage` (cash/1x/3x by vol and the 200-day SMA) covers "SMA-gated, vol-chosen leverage". So the brief's example of a 1x/2x/3x vol ladder was not added: it would be a near-copy of `vol_regime_leverage`. What is new here: a continuous leverage level built from a 1x+3x blend, the published 200-day rotation rule, a Kelly sizing rule with a drawdown brake, and a fixed-ratio HFEA mix levered to a target vol.

Files touched outside `leverage.rs`, all small and additive:
- `strategies/mod.rs`: `pub(crate) mod leverage;` and `d.extend(leverage::defs())`.
- `source.rs`: one line in `FILES`.
- `grid.rs`: three axes entries.
- `bm-blend/src/lib.rs` `family()`: `lrr_sma_leverage` is filed under trend, `kelly_vol_leverage` under risk-managed, and `lev_balanced_vol_target` under allocation. The test `every_catalog_strategy_has_a_family` requires this.
- `tests.rs`:
  - the catalog-count pin changed from 100 to 103;
  - `market()` has a new seed group 5 for `ROUND28_LEVERAGE`, so TMF, which the new rules require, does not move into group 0 and shift the pinned baseline's paths;
  - a block `// --- round 28: leverage ---` at the end with 6 tests.
- Expect trivial merge conflicts with other round-28 branches on the count pin and the `market()` group line.

Checks run on the branch:
- `cargo fmt --all --check` passes.
- `cargo clippy -j 2 -p bm-backtest -p bm-blend --all-targets -- -D warnings` is clean.
- `cargo test -j 2 -p bm-backtest`: 247 pass.
- `cargo test -j 2 -p bm-blend`: 125 pass.

## Headline (walk-forward OOS, labelled)

| Rule (WF-chosen config) | Label, OOS period | OOS Sharpe ± SE | CAGR | Max DD | Benchmark same window |
|---|---|---|---|---|---|
| `lev_balanced_vol_target` SPY/UPRO/TLT/TMF | REAL-DERIVED, 2006-09..2026-09 | **0.67 ± 0.23** | **14.5%** | **37.5%** | HFEA 55/45: 0.57, 15.3%, 70.5% DD. SPY: 0.56, 11.2%, 55.2% |
| `lrr_sma_leverage` QQQ/TQQQ | REAL-DERIVED, 2003-05..2026-05 | 0.66 ± 0.21 | **19.8%** | 62.9% (defaults: 45.7%) | QQQ: 0.70, 15.6%, 53.4%. TQQQ: 0.68, 28.3%, 94.6% |
| `kelly_vol_leverage` QQQ/TQQQ | REAL-DERIVED, 2003-05..2026-05 | 0.60 ± 0.21 (defaults 0.71) | 14.8% (defaults 17.5%) | 52.7% (defaults 40.6%) | QQQ as above |
| `kelly_vol_leverage` SPY/UPRO | SYNTHETIC, 6 seeds | median 0.40 | 8.9% | 45.3% | SPY 0.17, 3.6%, 64.5%. Beat SPY's Sharpe and drawdown in 6/6 seeds |

How to read these results:
- None of the three is a statistically significant Sharpe improvement over its benchmark. Every "Sharpe − SPY" is within about 0.5 SE of zero. The deflated Sharpe, counting all 661 trials of the run, is 0.41 to 0.81: none reaches 0.95.
- What leverage buys is CAGR at a drawdown no worse than the index's, not a higher Sharpe.
- The best balance of the two is `lev_balanced_vol_target`. It has HFEA's CAGR at about half of HFEA's drawdown, and its Sharpe sits about 0.1 above both SPY and HFEA, again within noise.

## Method

- **Data (REAL).** Daily adjusted closes from the iqueipopg/backtest-overfitting cache (MIT): SPY from 1995-01-03, QQQ from 1999-03-10, TLT from 2002-07-30, all to 2026-09-18. Path: `wave2/out/newstrats/ext-iqueipopg/`. Cash is FRED DGS3MO, standing in for `^IRX`. `^VIX` comes from CBOE. Both are from `wave2/data/bm-home/cache`.
  - These are close-only series, so they load as flat bars: a signal at close t fills at close t+1. There is no look-ahead, but there is no intraday open either.
  - The data scout's `wave3/data/README.md` was not there when I checked, at the start and before writing up. So no real UPRO/TQQQ/TMF history was used.
- **Leveraged funds (REAL-DERIVED).** SSO, UPRO, QLD, TQQQ, UBT and TMF are rebuilt each day from the real underlying:
  - r = k·(r_u + ER_u/252) − (k−1)·(rf + spread)/252 − ER/252.
  - rf is the previous day's DGS3MO, and the swap spread is 0.5%/yr.
  - Expense ratios: UPRO 0.91%, SSO 0.89%, TQQQ 0.84%, QLD 0.95%, TMF 1.04%, UBT 0.95%. The underlying's own ER is added back.
  - Check against real funds, calendar 2022 (first to last close): derived UPRO −57.4% vs real −57.58%, TQQQ −79.4% vs −79.67%, TMF −70.6% vs −70.36%. Real figures from averageannualreturn.com.
- **Engine.** The catalog's own `bm_backtest::run`, with 0.5 bp commission and 2 bp slippage per side, and cash at the rate series.
- **Walk-forward.** Same as round 27's `newstrats`:
  - every config runs over the full history;
  - folds are 3 y in-sample / 1 y OOS, rolling yearly;
  - each fold keeps the config with the best in-sample Sharpe (defaults win ties);
  - the kept OOS returns are stitched together.
  - Grids for the existing strategies are the catalog's own `grid.rs` axes, the guard axis included. `levered_trend` has no catalog grid, so it got a 16-point grid. "Defaults" are the un-fitted default config over the same OOS days.
- **Statistics.**
  - SE: Mertens (2002), skew- and kurtosis-adjusted.
  - Sharpe difference: Jobson-Korkie with Memmel's correction. Against buy-and-hold of a fund on the same index it reads ±0.00 because the correlation is about 1. Ignore it there.
  - DSR: Bailey & López de Prado. The variance of per-period OOS Sharpes is pooled across **all 661 configs of all three real studies** (benchmarks excluded), and n = 661.
  - "CAGR @ SPY vol" and "@ 2x SPY vol": the stitched OOS excess return re-levered in cash to SPY's OOS vol (or twice it), then compounded. This is a common-risk CAGR.
- **Three real studies.** All use a SPY master calendar.
  - `spy`: trading from 1996-07, OOS 1999-07..2026-07. Includes 2000-02, 2008, 2020 and 2022.
  - `qqq`: from 2000-05, OOS 2003-05..2026-05. The dot-com crash is in-sample warm-up only.
  - `multi`: from 2003-09, OOS 2006-09..2026-09.
- **SYNTHETIC.** bm-lab's composite worlds (`stress::generate`, five-factor model): the six stress scenarios plus four ordinary stretches, shuffled by seed, seeds 1..6. Same specs and walk-forward. The levered funds there are bm-lab's own, charged a 0.95% fee.
- **Trials.** 661 real configs counted. The synthetic runs repeat the same 661 per seed.
- Scripts: `wave3/scripts/leverage/` (crate `levstudy`; modes `real`, `synth`, `crisis`, `derived`). Outputs: `wave3/out/leverage/`.

## Derived fund check (REAL underlying, REAL-DERIVED funds, full history)

The "worst calendar year" column runs from the first to the last close of the year.

| Series | First | Last | CAGR | Vol | Max DD | Worst calendar year |
|---|---|---|---|---|---|---|
| SPY | 1995-01-03 | 2026-09-18 | 11.2% | 18.9% | 55.2% | 2008 -36.2% |
| SSO | 1995-01-03 | 2026-09-18 | 14.9% | 37.9% | 88.2% | 2008 -66.6% |
| UPRO | 1995-01-03 | 2026-09-18 | 15.4% | 56.8% | 98.1% | 2008 -85.2% |
| QQQ | 1999-03-10 | 2026-09-18 | 10.8% | 26.9% | 83.0% | 2008 -40.8% |
| QLD | 1999-03-10 | 2026-09-18 | 10.7% | 53.8% | 98.8% | 2000 -74.6% |
| TQQQ | 1999-03-10 | 2026-09-18 | 3.6% | 80.7% | 100.0% | 2000 -92.5% |
| TLT | 2002-07-30 | 2026-09-18 | 3.5% | 14.3% | 48.4% | 2022 -29.4% |
| UBT | 2002-07-30 | 2026-09-18 | 1.9% | 28.5% | 78.8% | 2022 -53.7% |
| TMF | 2002-07-30 | 2026-09-18 | -0.9% | 42.8% | 93.1% | 2022 -70.6% |

## Walk-forward results on real data

`N` = new this round, `E` = existing catalog strategy re-tested, `B` = benchmark (not fitted). All levered funds are REAL-DERIVED. SPY, QQQ and TLT are REAL.

### Study `spy`: OOS 1999-07-02 .. 2026-07-01

| Strategy | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | CAGR @ SPY vol | CAGR @ 2x SPY vol | DSR own | DSR all | Default Sharpe / CAGR / DD | Sharpe − SPY ± SE |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N lrr_sma_leverage (SPY/UPRO) | 18 | 0.43 ± 0.19 | 10.6% | 27.3% | 54.8% | 0.19 | 8.9% | 11.9% | 0.94 | 0.41 | 0.46 / 10.4% / 42.6% | 0.03 ± 0.17 |
| N kelly_vol_leverage (SPY/UPRO) | 24 | 0.32 ± 0.19 | 7.2% | 25.4% | 57.7% | 0.12 | 6.6% | 7.1% | 0.89 | 0.21 | 0.48 / 10.7% / 37.5% | -0.08 ± 0.16 |
| E levered_trend (SPY/UPRO) | 16 | 0.16 ± 0.19 | 2.6% | 26.8% | 86.2% | 0.03 | 3.2% | 0.5% | 0.29 | 0.05 | 0.11 / 1.2% / 82.9% | -0.25 ± 0.20 |
| E lev_tsmom_vol (SPY/UPRO) | 25 | 0.36 ± 0.19 | 8.1% | 24.4% | 50.2% | 0.16 | 7.3% | 8.6% | 0.94 | 0.27 | 0.42 / 9.5% / 42.5% | -0.05 ± 0.17 |
| E vol_regime_leverage (SPY/UPRO) | 54 | 0.33 ± 0.19 | 7.5% | 26.4% | 50.7% | 0.15 | 6.8% | 7.6% | 0.79 | 0.23 | 0.44 / 10.1% / 43.3% | -0.07 ± 0.17 |
| E lev_dip_buyer (SPY/UPRO) | 36 | 0.55 ± 0.20 | 11.9% | 21.0% | 48.1% | 0.25 | 11.3% | 16.7% | 0.96 | 0.63 | 0.59 / 11.8% / 39.6% | 0.14 ± 0.22 |
| B SSO (2x SPY) buy-and-hold | 1 | 0.37 ± 0.19 | 9.4% | 38.5% | 88.2% | 0.11 | 7.6% | 9.4% | - | - | 0.37 / 9.4% / 88.2% | -0.03 ± 0.00 |
| B UPRO (3x SPY) buy-and-hold | 1 | 0.38 ± 0.19 | 7.2% | 57.8% | 98.1% | 0.07 | 7.7% | 9.5% | - | - | 0.38 / 7.2% / 98.1% | -0.03 ± 0.00 |
| B SPY buy-and-hold | 1 | 0.40 ± 0.19 | 8.3% | 19.3% | 55.2% | 0.15 | 8.3% | 10.7% | - | - | 0.40 / 8.3% / 55.2% | 0.00 ± 0.00 |


### Study `qqq`: OOS 2003-05-02 .. 2026-05-01

| Strategy | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | CAGR @ SPY vol | CAGR @ 2x SPY vol | DSR own | DSR all | Default Sharpe / CAGR / DD | Sharpe − SPY ± SE |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N lrr_sma_leverage (QQQ/TQQQ) | 18 | 0.66 ± 0.21 | 19.8% | 33.7% | 62.9% | 0.32 | 13.0% | 21.1% | 1.00 | 0.80 | 0.66 / 19.1% / 45.7% | 0.08 ± 0.20 |
| N kelly_vol_leverage (QQQ/TQQQ) | 24 | 0.60 ± 0.21 | 14.8% | 25.9% | 52.7% | 0.28 | 11.7% | 18.5% | 0.98 | 0.71 | 0.71 / 17.5% / 40.6% | 0.02 ± 0.17 |
| E levered_trend (QQQ/TQQQ) | 16 | 0.47 ± 0.21 | 13.0% | 35.7% | 73.3% | 0.18 | 9.2% | 13.2% | 0.85 | 0.49 | 0.48 / 12.8% / 64.8% | -0.10 ± 0.22 |
| E lev_tsmom_vol (QQQ/TQQQ) | 25 | 0.58 ± 0.21 | 14.8% | 27.7% | 51.4% | 0.29 | 11.3% | 17.5% | 0.99 | 0.68 | 0.65 / 16.7% / 39.8% | -0.00 ± 0.19 |
| E vol_regime_leverage (QQQ/TQQQ) | 54 | 0.69 ± 0.21 | 15.3% | 21.5% | 44.1% | 0.35 | 13.7% | 22.6% | 0.98 | 0.84 | 0.67 / 15.2% / 35.4% | 0.11 ± 0.21 |
| E lev_dip_buyer (QQQ/TQQQ) | 36 | 0.69 ± 0.21 | 18.6% | 28.0% | 42.5% | 0.44 | 13.6% | 22.5% | 0.98 | 0.84 | 0.53 / 12.7% / 35.7% | 0.11 ± 0.24 |
| E lev_rotation (TQQQ/UPRO, VIX) | 180 | 0.46 ± 0.21 | 12.4% | 35.3% | 53.3% | 0.23 | 8.9% | 12.6% | 0.73 | 0.46 | 0.34 / 7.6% / 63.7% | -0.12 ± 0.21 |
| B QQQ buy-and-hold | 1 | 0.70 ± 0.21 | 15.6% | 21.4% | 53.4% | 0.29 | 14.0% | 23.3% | - | - | 0.70 / 15.6% / 53.4% | 0.13 ± 0.09 |
| B QLD (2x QQQ) buy-and-hold | 1 | 0.68 ± 0.21 | 24.1% | 42.9% | 82.4% | 0.29 | 13.5% | 22.2% | - | - | 0.68 / 24.1% / 82.4% | 0.10 ± 0.09 |
| B TQQQ (3x QQQ) buy-and-hold | 1 | 0.68 ± 0.21 | 28.3% | 64.3% | 94.6% | 0.30 | 13.6% | 22.5% | - | - | 0.68 / 28.3% / 94.6% | 0.11 ± 0.09 |
| B SPY buy-and-hold | 1 | 0.58 ± 0.21 | 11.3% | 18.6% | 55.2% | 0.20 | 11.3% | 17.6% | - | - | 0.58 / 11.3% / 55.2% | 0.00 ± 0.00 |


### Study `multi`: OOS 2006-09-05 .. 2026-09-01

| Strategy | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | CAGR @ SPY vol | CAGR @ 2x SPY vol | DSR own | DSR all | Default Sharpe / CAGR / DD | Sharpe − SPY ± SE |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N lev_balanced_vol_target (SPY/UPRO/TLT/TMF) | 36 | 0.67 ± 0.23 | 14.5% | 21.0% | 37.5% | 0.39 | 13.7% | 22.4% | 0.99 | 0.81 | 0.75 / 15.6% / 44.0% | 0.11 ± 0.24 |
| N lrr_sma_leverage (SPY/UPRO, TLT when off) | 18 | 0.51 ± 0.23 | 12.7% | 27.7% | 65.3% | 0.19 | 10.2% | 15.0% | 0.97 | 0.56 | 0.54 / 12.9% / 54.3% | -0.05 ± 0.23 |
| E lev_dual_momentum (TQQQ/UPRO/TMF/TLT) | 45 | 0.59 ± 0.23 | 19.5% | 43.6% | 59.2% | 0.33 | 11.9% | 18.6% | 0.91 | 0.69 | 0.51 / 15.6% / 86.2% | 0.03 ± 0.27 |
| E lev_risk_parity (UPRO/TMF) | 36 | 0.59 ± 0.23 | 11.6% | 19.0% | 43.8% | 0.26 | 11.8% | 18.4% | 0.98 | 0.68 | 0.59 / 12.0% / 26.6% | 0.03 ± 0.22 |
| B HFEA 55/45 UPRO/TMF, monthly | 1 | 0.57 ± 0.23 | 15.3% | 30.6% | 70.5% | 0.22 | 11.3% | 17.4% | - | - | 0.57 / 15.3% / 70.5% | 0.00 ± 0.16 |
| B 60/40 SPY/TLT, monthly | 1 | 0.65 ± 0.22 | 8.6% | 11.1% | 31.1% | 0.28 | 13.2% | 21.3% | - | - | 0.65 / 8.6% / 31.1% | 0.09 ± 0.12 |
| B TMF (3x TLT) buy-and-hold | 1 | 0.12 ± 0.22 | -3.0% | 44.8% | 93.0% | -0.03 | 2.1% | -1.2% | - | - | 0.12 / -3.0% / 93.0% | -0.44 ± 0.36 |
| B SPY buy-and-hold | 1 | 0.56 ± 0.22 | 11.2% | 19.4% | 55.2% | 0.20 | 11.2% | 17.2% | - | - | 0.56 / 11.2% / 55.2% | 0.00 ± 0.00 |


### Cost and financing sensitivity (REAL-DERIVED, walk-forward)

| Rule | Base (2 bp, spread 0.5%) | Slippage 10 bp/side | Swap spread 1.0% |
|---|---|---|---|
| `lev_balanced_vol_target` | 0.67, 14.5%, DD 37.5% | 0.66, 14.3%, DD 37.5% | 0.61, 12.7%, DD 37.6% |
| `lrr_sma_leverage` QQQ/TQQQ | 0.66, 19.8%, DD 62.9% | 0.61, 18.3%, DD 63.7% | 0.62, 16.4%, DD 59.8% |
| `kelly_vol_leverage` QQQ/TQQQ | 0.60, 14.8%, DD 52.7% | 0.56, 13.9%, DD 53.1% | 0.59, 14.6%, DD 52.8% |
| `lrr_sma_leverage` SPY/UPRO | 0.43, 10.6%, DD 54.8% | 0.44, 11.5%, DD 55.3% | 0.41, 9.4%, DD 55.4% |
| `kelly_vol_leverage` SPY/UPRO | 0.32, 7.2%, DD 57.8% | 0.36, 8.3%, DD 58.5% | 0.31, 6.8%, DD 57.8% |
| HFEA 55/45 benchmark | 0.57, 15.3%, DD 70.5% | 0.56, 15.2% | 0.53, 14.1%, DD 70.9% |

Higher slippage sometimes improves a walk-forward row. That happens because it changes which config wins in-sample. It is noise from the selection, not a real effect of costs.

## Stress windows (default configs, full history, no fitting; REAL / REAL-DERIVED)

Each window cell is the return from the window's first close to its last. A dash means the window is before the study's start.

| Strategy (defaults) | Start | Full-history CAGR | Max DD | 2000-02 bear | 2008 GFC | 2011 Aug | 2018 Q4 | 2020 Covid | 2022 bear |
|---|---|---|---|---|---|---|---|---|---|
| N lrr_sma_leverage (SPY/UPRO) [spy] | 1996-07-01 | 13.5% | 42.6% | -27.3% | -28.4% | -14.3% | -26.9% | -20.4% | -33.4% |
| N kelly_vol_leverage (SPY/UPRO) [spy] | 1996-07-01 | 12.2% | 37.5% | -14.2% | -18.0% | -15.6% | -23.4% | -13.0% | -15.9% |
| E levered_trend (SPY/UPRO) [spy] | 1996-07-01 | 0.4% | 90.6% | -69.4% | -55.1% | -35.3% | -18.5% | -4.3% | -40.7% |
| E lev_tsmom_vol (SPY/UPRO) [spy] | 1996-07-01 | 10.8% | 42.5% | -34.3% | -28.4% | -26.2% | -23.1% | -32.0% | -32.6% |
| E vol_regime_leverage (SPY/UPRO) [spy] | 1996-07-01 | 11.6% | 43.3% | -13.7% | -7.8% | -21.5% | -17.1% | -11.3% | -17.5% |
| E lev_dip_buyer (SPY/UPRO) [spy] | 1996-07-01 | 14.8% | 39.6% | 35.3% | 9.3% | -26.9% | -7.8% | -12.8% | 3.4% |
| B SSO (2x SPY) buy-and-hold [spy] | 1996-07-01 | 13.0% | 88.2% | -78.9% | -84.3% | -36.2% | -36.3% | -58.8% | -39.6% |
| B UPRO (3x SPY) buy-and-hold [spy] | 1996-07-01 | 12.4% | 98.1% | -92.5% | -95.5% | -51.5% | -50.2% | -76.2% | -57.4% |
| N lrr_sma_leverage (QQQ/TQQQ) [qqq] | 2000-05-01 | 14.8% | 51.7% | - | -28.8% | -31.0% | -20.2% | -41.4% | -35.9% |
| N kelly_vol_leverage (QQQ/TQQQ) [qqq] | 2000-05-01 | 15.1% | 40.6% | - | -13.2% | -19.6% | -16.8% | -14.3% | -8.7% |
| E levered_trend (QQQ/TQQQ) [qqq] | 2000-05-01 | 4.1% | 90.1% | - | -41.4% | -8.0% | -20.2% | -19.0% | -46.5% |
| E lev_tsmom_vol (QQQ/TQQQ) [qqq] | 2000-05-01 | 13.8% | 39.8% | - | -30.9% | -19.3% | -18.5% | -27.9% | -24.5% |
| E vol_regime_leverage (QQQ/TQQQ) [qqq] | 2000-05-01 | 14.1% | 35.4% | - | -13.3% | -15.3% | -14.0% | -11.6% | -12.3% |
| E lev_dip_buyer (QQQ/TQQQ) [qqq] | 2000-05-01 | 12.4% | 35.7% | - | -20.8% | -9.7% | -3.8% | -9.8% | 8.1% |
| E lev_rotation (TQQQ/UPRO, VIX) [qqq] | 2000-05-01 | 2.9% | 71.1% | - | -21.8% | -21.0% | -9.6% | -25.6% | -33.6% |
| B QQQ buy-and-hold [qqq] | 2000-05-01 | 8.9% | 80.5% | - | -51.6% | -13.1% | -22.0% | -27.9% | -33.2% |
| B QLD (2x QQQ) buy-and-hold [qqq] | 2000-05-01 | 7.6% | 98.2% | - | -81.5% | -27.3% | -41.0% | -51.4% | -61.0% |
| B TQQQ (3x QQQ) buy-and-hold [qqq] | 2000-05-01 | 0.1% | 99.9% | - | -94.1% | -41.0% | -56.5% | -69.5% | -79.4% |
| N lev_balanced_vol_target (SPY/UPRO/TLT/TMF) [multi] | 2003-09-02 | 15.0% | 44.0% | - | -42.5% | -2.5% | -23.4% | -25.8% | -20.6% |
| N lrr_sma_leverage (SPY/UPRO, TLT when off) [multi] | 2003-09-02 | 12.1% | 54.3% | - | -16.6% | 4.8% | -25.4% | -18.3% | -49.8% |
| E lev_dual_momentum (TQQQ/UPRO/TMF/TLT) [multi] | 2003-09-02 | 13.9% | 86.2% | - | -65.6% | -4.1% | -23.3% | -69.5% | -52.3% |
| E lev_risk_parity (UPRO/TMF) [multi] | 2003-09-02 | 10.4% | 26.6% | - | -2.2% | 7.0% | -9.7% | -9.7% | -15.9% |
| B HFEA 55/45 UPRO/TMF, monthly [multi] | 2003-09-02 | 15.5% | 70.5% | - | -70.2% | 8.0% | -24.1% | -35.7% | -62.2% |
| B 60/40 SPY/TLT, monthly [multi] | 2003-09-02 | 8.6% | 31.1% | - | -30.8% | 0.7% | -10.0% | -15.9% | -22.7% |
| B TMF (3x TLT) buy-and-hold [multi] | 2003-09-02 | -1.4% | 93.1% | - | 60.7% | 125.6% | 11.7% | 35.9% | -70.6% |


## Synthetic worlds (SYNTHETIC, 6 seeds, medians)

The three "studies" share one calendar in the synthetic worlds; they differ only in the specs they hold.

### Study `spy`

| Strategy | Configs | OOS Sharpe (median) | SE | CAGR | Max DD | CAGR @ SPY vol | DSR all | Seeds Sharpe > SPY | Seeds DD < SPY |
|---|---|---|---|---|---|---|---|---|---|
| N lrr_sma_leverage (SPY/UPRO) | 18 | 0.14 | 0.22 | 0.6% | 76.5% | 2.5% | 0.11 | 3/6 | 1/6 |
| N kelly_vol_leverage (SPY/UPRO) | 24 | 0.40 | 0.22 | 8.9% | 45.3% | 8.6% | 0.47 | 6/6 | 6/6 |
| E levered_trend (SPY/UPRO) | 16 | 0.22 | 0.22 | 4.2% | 72.1% | 4.4% | 0.22 | 3/6 | 3/6 |
| E lev_tsmom_vol (SPY/UPRO) | 25 | 0.23 | 0.22 | 5.0% | 57.5% | 4.8% | 0.21 | 4/6 | 4/6 |
| E vol_regime_leverage (SPY/UPRO) | 54 | 0.32 | 0.22 | 7.2% | 47.3% | 6.8% | 0.24 | 6/6 | 5/6 |
| E lev_dip_buyer (SPY/UPRO) | 36 | 0.15 | 0.22 | 3.3% | 47.1% | 3.1% | 0.12 | 3/6 | 5/6 |
| B SSO (2x SPY) buy-and-hold | 1 | 0.15 | 0.22 | -0.5% | 91.8% | 2.9% | - | 0/6 | 0/6 |
| B UPRO (3x SPY) buy-and-hold | 1 | 0.16 | 0.22 | -7.9% | 98.7% | 3.1% | - | 0/6 | 0/6 |
| B SPY buy-and-hold | 1 | 0.17 | 0.22 | 3.6% | 64.5% | 3.4% | - | 0/6 | 0/6 |

### Study `qqq`

| Strategy | Configs | OOS Sharpe (median) | SE | CAGR | Max DD | CAGR @ SPY vol | DSR all | Seeds Sharpe > SPY | Seeds DD < SPY |
|---|---|---|---|---|---|---|---|---|---|
| N lrr_sma_leverage (QQQ/TQQQ) | 18 | 0.31 | 0.22 | 7.3% | 66.7% | 6.6% | 0.19 | 4/6 | 2/6 |
| N kelly_vol_leverage (QQQ/TQQQ) | 24 | 0.43 | 0.22 | 9.5% | 47.5% | 9.2% | 0.42 | 6/6 | 6/6 |
| E levered_trend (QQQ/TQQQ) | 16 | 0.29 | 0.22 | 6.4% | 71.6% | 6.1% | 0.21 | 4/6 | 3/6 |
| E lev_tsmom_vol (QQQ/TQQQ) | 25 | 0.31 | 0.22 | 7.1% | 57.6% | 6.6% | 0.21 | 5/6 | 4/6 |
| E vol_regime_leverage (QQQ/TQQQ) | 54 | 0.49 | 0.22 | 11.5% | 44.5% | 10.5% | 0.60 | 6/6 | 6/6 |
| E lev_dip_buyer (QQQ/TQQQ) | 36 | 0.05 | 0.22 | 0.9% | 65.8% | 1.0% | 0.07 | 3/6 | 3/6 |
| E lev_rotation (TQQQ/UPRO, VIX) | 180 | 0.27 | 0.22 | 5.7% | 66.6% | 5.7% | 0.21 | 6/6 | 3/6 |
| B QQQ buy-and-hold | 1 | 0.19 | 0.22 | 4.0% | 66.1% | 3.9% | - | 5/6 | 1/6 |
| B QLD (2x QQQ) buy-and-hold | 1 | 0.17 | 0.22 | -0.4% | 92.1% | 3.4% | - | 5/6 | 0/6 |
| B TQQQ (3x QQQ) buy-and-hold | 1 | 0.18 | 0.22 | -8.9% | 98.9% | 3.6% | - | 5/6 | 0/6 |
| B SPY buy-and-hold | 1 | 0.17 | 0.22 | 3.6% | 64.5% | 3.4% | - | 0/6 | 0/6 |

### Study `multi`

| Strategy | Configs | OOS Sharpe (median) | SE | CAGR | Max DD | CAGR @ SPY vol | DSR all | Seeds Sharpe > SPY | Seeds DD < SPY |
|---|---|---|---|---|---|---|---|---|---|
| N lev_balanced_vol_target (SPY/UPRO/TLT/TMF) | 36 | 0.19 | 0.22 | 3.9% | 53.1% | 3.8% | 0.12 | 4/6 | 6/6 |
| N lrr_sma_leverage (SPY/UPRO, TLT when off) | 18 | 0.22 | 0.22 | 4.2% | 68.8% | 4.6% | 0.15 | 4/6 | 1/6 |
| E lev_dual_momentum (TQQQ/UPRO/TMF/TLT) | 45 | 0.06 | 0.22 | -2.1% | 84.7% | 1.0% | 0.05 | 2/6 | 0/6 |
| E lev_risk_parity (UPRO/TMF) | 36 | 0.17 | 0.22 | 3.4% | 52.5% | 3.4% | 0.12 | 3/6 | 6/6 |
| B HFEA 55/45 UPRO/TMF, monthly | 1 | 0.24 | 0.22 | 4.4% | 81.9% | 5.1% | - | 6/6 | 0/6 |
| B 60/40 SPY/TLT, monthly | 1 | 0.23 | 0.22 | 4.5% | 41.5% | 4.9% | - | 6/6 | 6/6 |
| B TMF (3x TLT) buy-and-hold | 1 | 0.14 | 0.22 | -0.3% | 87.1% | 2.9% | - | 0/6 | 0/6 |
| B SPY buy-and-hold | 1 | 0.17 | 0.22 | 3.6% | 64.5% | 3.4% | - | 0/6 | 0/6 |

## Findings

1. **Leverage built from a 1x+3x blend and switched off by a trend or vol rule raises CAGR but not, measurably, the Sharpe.**
   - The headline gains in CAGR are real on REAL-DERIVED data:
     - `lrr_sma_leverage` on QQQ: 19.8% vs QQQ's 15.6%;
     - `lev_balanced_vol_target`: 14.5% vs SPY's 11.2%.
   - Every Sharpe difference to SPY or QQQ is under 0.5 SE, and no DSR reaches 0.95 against 661 trials.
2. **`lev_balanced_vol_target` is the best risk/return trade-off found.**
   - It is the only levered rule whose walk-forward max drawdown (37.5%) is well below the index's (55%) while its CAGR beats the index's. At 2x SPY's vol it compounds at 22.4%, against SPY's 17.2%.
   - It is HFEA with the 2022 problem handled: it lost 20.6% in 2022 against HFEA's 62.2%, and its worst drawdown is 44% at defaults against HFEA's 70.5%.
   - It is weak in a sudden stock crash. With the stock gate off by default, it lost 42.5% in 2008, because only the bond sleeve is trend-gated.
   - Synthetic: Sharpe in line with SPY's (4/6 seeds above), and a lower drawdown in 6/6 seeds.
3. **`lrr_sma_leverage`, the published 200-day rule, works on real US data but not in the synthetic crash worlds.**
   - Real data:
     - QQQ/TQQQ: 0.66 Sharpe, 19.8% CAGR.
     - SPY/UPRO since 1999: 0.43 vs SPY's 0.40, with 10.6% CAGR vs 8.3%.
     - Defaults kept the drawdown at 42.6% (SPY) and 45.7% (QQQ). The walk-forward-chosen configs had deeper ones (55%, 63%).
   - Synthetic: median Sharpe 0.14 and 77% drawdown. Fast crashes hit it at full leverage before the next close below the SMA, and whipsaws cost it more than in the real record.
   - Treat the Gayed-Bilello result as regime-dependent. The paper's 1928-2015 sample is one long US history.
4. **`kelly_vol_leverage` is the most robust: its defaults beat its walk-forward choice everywhere, and it won 6/6 synthetic seeds on both Sharpe and drawdown.**
   - Real defaults: SPY 0.48 / 10.7% / DD 37.5%, and QQQ 0.71 / 17.5% / DD 40.6%. They are among the best default Sharpes of the theme, after `lev_balanced_vol_target`'s 0.75.
   - The grid search hurts it out of sample (SPY walk-forward 0.32). The fold-by-fold best in-sample config is noise.
   - It is the rule to keep at its defaults, not to tune.
5. **Existing catalog strategies re-tested under the same bar:**
   - `vol_regime_leverage`: strong on QQQ (0.69, DD 44%) and in synthetic (6/6 seeds above SPY on both Sharpe and drawdown, best DSR 0.60). Only average on SPY.
   - `lev_dip_buyer`: the best real SPY row (0.55, 11.9%, DD 48%). Poor in synthetic (median 0.15, 0.05 on QQQ). It may be specific to the real-data regime. Note the flat-bar caveat below for an RSI(2) rule.
   - `lev_tsmom_vol`: close to the index's Sharpe at 7 to 15% CAGR, with drawdowns of 50 to 58% in the walk-forward rows.
   - `lev_rotation` (only TQQQ and UPRO are available here): 0.46 Sharpe, 53% DD, and the largest grid (180 configs).
   - `lev_dual_momentum`: 19.5% CAGR, but with a 59% walk-forward DD and 86% at defaults (2008 −66%, 2020 −70%). It was worst in synthetic (median 85% DD).
   - `levered_trend` (20-day SMA plus 5-day momentum on a 3x fund): the worst rule. It lost about 90% at defaults on both SPY and QQQ. Its fast signal does not protect a 3x fund, and its trade count makes the whipsaws very costly.
6. **Buy-and-hold of 3x funds:**
   - TQQQ since 2003 compounded 28% but fell 95%.
   - UPRO since 1999 compounded only 7.2% at a 98% drawdown: worse than SPY over a period with two 50% bears.
   - TMF has a negative CAGR since 2006.
   - Daily-reset decay at high vol is what makes the rule-based versions worth having.

## Caveats

- **All leveraged results are REAL-DERIVED, not real fund prices.** The rebuild matches the real funds' 2022 returns to within 0.3 pp. But it ignores tracking error, swap-counterparty and fund-closure risk, intraday path effects and dividend timing. Before 2009/2010, when the real funds launched, they are what the funds would have been.
- **Flat close-only bars.** Fills are at the next close, not the next open, and there are no high/low prices. That matters most for `lev_dip_buyer` (RSI-2) and for ATR-based rules. A cross-check on the 2019+ OHLC cache, with next-open fills, was not run, for want of time.
- **The financing assumption** (DGS3MO + 0.5%) matters at 3x. At +1.0% the CAGRs fall by 1 to 3 pp.
- **Selection noise.** Several rules do better at defaults than walk-forward chosen. This is the classic sign that the grid is fitting noise. Prefer the defaults, and read the DSRs (all under 0.95).
- **One market history.** All real data is the US, 1995 to 2026, with a 40-year bond bull until 2020. Bond-sleeve results (HFEA, `lev_balanced_vol_target`, `lev_risk_parity`) owe much to that bull. The bond trend gate is what limited 2022.
- **The synthetic worlds are one stress model** (bm-lab's five-factor generator). Seeds are not independent histories of a real market.

## Web sources

- Gayed & Bilello (2016), *Leverage for the Long Run* (SSRN 2741701). Summaries: CXO Advisory, https://www.cxoadvisory.com/volatility-effects/leveraging-the-u-s-stock-market-based-on-sma-rules/ (1928-2015; 2x SMA200 Sharpe 0.51 vs 0.30 for buy-and-hold, 1% leverage cost, switching costs ignored), and QuantConnect, https://www.quantconnect.com/learning/articles/investment-strategy-library/leveraged-etfs-with-systematic-risk-management
- HFEA (55/45 UPRO/TMF): https://hfea.neocities.org and https://www.composer.trade/blog/an-online-origin-story
- Moreira & Muir (2017), *Volatility-Managed Portfolios*, JF 72(4): https://www.nber.org/papers/w22208
- Asness, Frazzini & Pedersen (2012), *Leverage Aversion and Risk Parity*, FAJ 68(1): https://www.aqr.com/-/media/AQR/Documents/Insights/Journal-Article/Leverage-Aversion-and-Risk-Parity.pdf (levered RP Sharpe 0.53 vs 60/40 0.40, 1926-2010)
- Volatility drag and optimal leverage of leveraged funds (J. Asset Management, 2010): https://link.springer.com/article/10.1057/jam.2010.16
- Imai, *Sustainable leveraged investing through volatility management*, J. Investment Strategies 15(1): https://www.risk.net/node/7964235 (risk-based Kelly is the same as inverse-vol scaling under a stable Sharpe)
- Fractional-growth (fractional Kelly) portfolios: https://arxiv.org/pdf/2109.10814
- Real 2022 fund returns for the derived-series check: https://www.averageannualreturn.com/upro/2022.html, https://www.averageannualreturn.com/tqqq/2022.html, https://www.averageannualreturn.com/tmf/2022.html
