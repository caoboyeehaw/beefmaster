# Round 28: allocation (multi-asset allocation and trend at aggressive risk)

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Branch `claude/r28-allocation`, commit `daad55a` (from 729abc4). Local only, not pushed. Paper money only.

## Ids added (crates/bm-backtest/src/strategies/allocation.rs)

| id | what it does |
|---|---|
| `adaptive_asset_allocation` | Butler/Philbrick/Gordillo AAA. At each month end it ranks the universe by excess return over `lookback` (default 126 days) and keeps the `top_k` (5). It then gives those picks long-only minimum-variance weights, using a `cov_window`-day covariance (60) with the off-diagonals shrunk 10%. The weights are solved by projected gradient on the simplex. An optional absolute filter drops picks that do not beat cash, and their share goes to cash. An optional vol target scales the basket, but total exposure is capped at 100%. Default universe: SPY IWM EFA EEM VNQ IEF TLT GLD DBC. |
| `treasury_carry` | Rotates among SHY/IEF/TLT (or the levered TYD/TMF) by carry per unit of duration. Carry is the yield minus the bill rate, plus roll-down (D × the curve slope at that maturity). The curve is read from ^IRX/^FVX/^TNX/^TYX, piecewise linear and flat beyond its ends. The rule holds the `top_n` best (1) with positive carry, or cash at the T-bill rate when the 10y−3m spread is below `inv_floor` (0). It needs ^IRX and ^TNX, and uses ^FVX/^TYX when present. Optional momentum filter and vol cap. |
| `lev_century_trend` | Hurst/Ooi/Pedersen "Century of Trend" signal: the share of the 1-, 3- and 12-month excess returns that are positive. The signal is read on each index fund (SPY EFA TLT GLD) and traded through its paired levered fund (UPRO EFO TMF UGL). Sizing is inverse vol × signal × one book-level leverage factor (`target_vol` / vol of the full risk-weighted book), so a lone surviving trend is not re-levered to the full target. Each fund is capped at `max_w` (0.6), the total at 100%, and it rebalances every 5 days with a 5% band. Default target 30% vol. |

**Files touched outside allocation.rs** (all additive):
- `strategies/mod.rs`: the mod line and `defs()` extend.
- `engine.rs`: the aux whitelist gains `^FVX` and `^TYX`, plus two doc comments.
- `grid.rs`: three sweep entries.
- `source.rs`: FILES gets `strategies/allocation.rs`.
- `bm-blend/src/lib.rs` `family()`: AAA and carry go to "allocation", century to "trend".
- `tests.rs`:
  - the catalog count goes 100 → 103;
  - the `market()` seed group gets a new group 5 for the round-28 ids, so the pinned baselines do not move;
  - the block `// --- round 28: allocation ---` is appended, with 6 tests.

The app's data layer has no FRED curve. ^FVX/^TYX are Yahoo symbols, so a live user gets them only if the data layer fetches them. Without them the rule falls back to ^IRX+^TNX, which is tested here as its own row.

Checks run: `cargo fmt --all` clean, `cargo clippy -j 2 -p bm-backtest --all-targets -D warnings` clean, `cargo test -p bm-backtest` 247/247, `cargo test -p bm-blend` 125/125. The rest of the workspace was not run.

## Method

- **Evaluator.** Lives in wave3/scripts/allocation (crate `alloc28`, outside the repo). Release build, 2 threads. Every config runs once over the full history through `bm_backtest::run`:
  - fills at the next open; the long sets have flat adjusted-close bars, so that means the next close;
  - 0.5 bp commission and 2 bp slippage;
  - cash earns ^IRX.
- **Walk-forward.** 2 years in sample / 1 year out of sample, rolling yearly. Each fold keeps the config with the best in-sample Sharpe (defaults win ties), and the kept OOS years are stitched together.
- **Statistics.**
  - Sharpe SE is Lo/Mertens, from skew and kurtosis.
  - Sharpe − benchmark ± SE uses Jobson-Korkie with Memmel's correction.
  - DSR (Bailey/López de Prado) is computed three ways: on the strategy's own grid; on every config in that data set; and on **all 542 configs across the three sets**. The last is the honest one.
  - "CAGR @ bench vol" scales the stitched daily excess returns to the benchmark's vol, borrowing at the bill rate with no spread. It is frictionless, so it flatters every row equally. The 2× column does the same at twice SPY's vol and also gives the drawdown.
- **Sensitivity runs** on the long set: 10 bp slippage, and 3-year in-sample windows.

### Data and labels

| Set | Period (OOS) | Contents | Label |
|---|---|---|---|
| long | 2007-12-24 .. 2026-09-18, 19 folds | SPY EFA TLT GLD QQQ, real adjusted ETF closes from round 27's set (wave2/out/newstrats/ext-iqueipopg), so 2008 is out of sample | REAL |
| long, derived | same | IEF/SHY rebuilt from FRED yields; UPRO/SSO/TQQQ/EFO(2×EFA)/UGL(2×GLD)/TMF(3×TLT)/TYD(3×IEF) rebuilt from the real underlying | REAL-DERIVED |
| bonds | 1980-03 .. 2026-12, 47 folds | SHY (2y), IEF (8.5y), TLT (25y) as constant-maturity par bonds repriced daily from FRED DGS1/2/5/10/20/30, minus a 0.15% fee; 3× versions | REAL-DERIVED |
| cache | 2022-02 .. 2026-08, 5 folds | the app's bm-data cache (wave2/data/bm-home/cache), 115 ETFs from 2019 | REAL (levered rows REAL-DERIVED) |

- **Levered formula:** r_k = k·r − (k−1)(rf + 0.5%)/252 − 0.95%/252. Derived UPRO gives 2008 −85.7%, 2013 +118.5% and 2022 −56.8%, in line with the real fund.
- **FRED inputs.** The raw files are public-domain H.15 series fetched from public GitHub mirrors (jacobazu/market-hub, alm0421/alm0421). They were cross-checked against a third mirror and against the cache's ^TNX, and are stored in out/allocation/fred-raw. Before 1981-09, ^IRX is a stand-in (DGS1 − 0.3); during the 2002–2006 gap in DGS30, ^TYX uses DGS20.
- **Validation of the derived bonds against the real ETFs** (out/allocation/data/validation.md):

| Fund | Daily corr | Mean annual gap | Worst year |
|---|---|---|---|
| SHY | 0.936 | +0.10% | 0.70% |
| IEF | 0.975 | −0.20% | 1.04% |
| TLT (2002–) | 0.959 | −0.15% | 1.79% |

No SYNTHETIC rows this round. The bm-lab stress-world mode exists in the evaluator (`--features synth`) but was not run.

## Results: long set (REAL / REAL-DERIVED, OOS 2007-12 .. 2026-09, benchmark SPY)

N = new, E = existing re-test, B = benchmark. DSR all = deflated over 542 trials.

| Strategy | Label | Cfg | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR all | vs SPY ± SE | CAGR @SPY vol | CAGR / DD @2× SPY vol |
|---|---|---|---|---|---|---|---|---|---|---|---|
| N AAA (SPY EFA TLT GLD) | REAL | 25 | **0.75 ± 0.23** | 9.9% | 11.7% | 20.9% | 0.47 | 0.83 | +0.19 ± 0.25 | 15.2% | 25.9% / 58.4% |
| N AAA (+IEF, 5) | REAL-DERIVED | 25 | 0.59 ± 0.23 | 7.4% | 10.7% | 22.5% | 0.33 | 0.61 | +0.03 ± 0.29 | 11.7% | 18.3% / 66.8% |
| N AAA levered (UPRO EFO TMF UGL TYD), 25% target | REAL-DERIVED | 9 | 0.45 ± 0.23 | 9.2% | 21.1% | 42.7% | 0.22 | 0.38 | −0.11 ± 0.28 | 8.8% | 12.2% / 68.3% |
| N treasury_carry (SHY IEF TLT) | REAL-DERIVED | 12 | 0.29 ± 0.23 | 2.7% | 4.7% | 9.1% | 0.30 | 0.16 | −0.27 ± 0.36 | 5.4% | 5.3% / 63.0% |
| N treasury_carry levered (SHY TYD TMF) | REAL-DERIVED | 12 | 0.29 ± 0.23 | 4.5% | 12.9% | 29.5% | 0.15 | 0.16 | −0.27 ± 0.36 | 5.4% | 5.3% / 70.3% |
| N lev_century_trend (4 → UPRO EFO TMF UGL) | REAL-DERIVED | 13 | **0.61 ± 0.23** | **12.6%** | 20.9% | 36.3% | 0.35 | 0.64 | +0.05 ± 0.28 | 12.1% | 19.1% / 61.5% |
| N lev_century_trend 5 sleeves (+IEF → TYD) | REAL-DERIVED | 13 | 0.49 ± 0.23 | 9.2% | 18.5% | 44.6% | 0.21 | 0.44 | −0.07 ± 0.30 | 9.6% | 13.8% / 75.0% |
| N lev_century_trend, unlevered, 10% target | REAL-DERIVED | 1 | 0.58 ± 0.23 | 5.0% | 6.3% | 11.0% | 0.46 | 0.60 | +0.02 ± 0.30 | 11.6% | 18.0% / 66.0% |
| E managed_futures_trend (5) | REAL-DERIVED | 19 | 0.67 ± 0.23 | 7.0% | 8.6% | 17.3% | 0.41 | 0.73 | +0.11 ± 0.30 | 13.4% | 22.0% / 65.7% |
| E managed_futures_trend levered, 25–40% | REAL-DERIVED | 9 | 0.54 ± 0.23 | 12.0% | 23.2% | 41.4% | 0.29 | 0.53 | −0.02 ± 0.29 | 10.7% | 16.2% / 61.7% |
| E multi_tsmom_vol (5) | REAL-DERIVED | 9 | 0.49 ± 0.23 | 4.4% | 6.2% | 15.3% | 0.29 | 0.45 | −0.07 ± 0.28 | 9.6% | 13.9% / 78.2% |
| E multi_tsmom_vol levered | REAL-DERIVED | 9 | 0.31 ± 0.23 | 4.8% | 13.1% | 30.1% | 0.16 | 0.18 | −0.25 ± 0.29 | 5.8% | 6.1% / 80.9% |
| E diversified_dual_momentum (5) | REAL-DERIVED | 18 | 0.61 ± 0.23 | 9.7% | 14.6% | 26.9% | 0.36 | 0.64 | +0.05 ± 0.29 | 12.2% | 19.3% / 63.6% |
| E diversified_dual_momentum levered | REAL-DERIVED | 18 | 0.55 ± 0.23 | 15.8% | 35.1% | 58.8% | 0.27 | 0.55 | −0.01 ± 0.29 | 11.0% | 16.7% / 63.8% |
| E faber_gtaa (SPY EFA TLT GLD) | REAL | 4 | 0.63 ± 0.23 | 6.2% | 7.6% | 12.2% | 0.51 | 0.68 | +0.08 ± 0.27 | 12.7% | 20.5% / 59.3% |
| E faber_gtaa (5) | REAL-DERIVED | 4 | 0.62 ± 0.23 | 5.4% | 6.5% | 10.6% | 0.51 | 0.67 | +0.06 ± 0.28 | 12.5% | 19.9% / 60.6% |
| E faber_gtaa levered | REAL-DERIVED | 4 | 0.55 ± 0.23 | 9.1% | 15.3% | 21.9% | 0.41 | 0.55 | −0.01 ± 0.29 | 10.9% | 16.5% / 53.2% |
| E risk_parity (SPY EFA TLT GLD) | REAL | 4 | 0.67 ± 0.23 | 8.0% | 10.1% | 23.7% | 0.34 | 0.74 | +0.11 ± 0.18 | 13.6% | 22.3% / 69.1% |
| E risk_parity (5) | REAL-DERIVED | 4 | 0.61 ± 0.23 | 5.7% | 7.3% | 21.3% | 0.27 | 0.64 | +0.05 ± 0.24 | 12.1% | 19.1% / 76.9% |
| E risk_parity levered | REAL-DERIVED | 4 | 0.48 ± 0.23 | 9.0% | 19.0% | 50.0% | 0.18 | 0.42 | −0.08 ± 0.25 | 9.3% | 13.2% / 79.1% |
| E lev_risk_parity (UPRO TMF UGL) | REAL-DERIVED | 36 | 0.49 ± 0.23 | 9.9% | 21.1% | 54.3% | 0.18 | 0.44 | −0.07 ± 0.26 | 9.5% | 13.6% / 80.0% |
| E lev_dual_momentum (TQQQ UPRO / TMF TLT) | REAL-DERIVED | 9 | 0.61 ± 0.23 | 20.6% | 46.4% | 70.5% | 0.29 | 0.64 | +0.05 ± 0.28 | 12.1% | 19.1% / 63.8% |
| B SPY | REAL | 1 | 0.56 ± 0.23 | 11.1% | 19.7% | 53.4% | 0.21 | 0.56 | – | 11.1% | 17.0% / 82.4% |
| B UPRO (3× SPY) | REAL-DERIVED | 1 | 0.53 ± 0.23 | 16.1% | 59.2% | 94.7% | 0.17 | 0.51 | −0.03 | 10.4% | 15.5% / 82.7% |
| B SSO (2× SPY) | REAL-DERIVED | 1 | 0.52 ± 0.23 | 15.3% | 39.5% | 82.7% | 0.19 | 0.50 | −0.04 | 10.3% | 15.3% / 82.7% |
| B 60/40 SPY/TLT | REAL | 1 | 0.64 ± 0.23 | 8.4% | 11.3% | 30.3% | 0.28 | 0.69 | +0.08 ± 0.13 | 12.9% | 20.8% / 78.1% |
| B 1/N SPY EFA TLT GLD | REAL | 1 | 0.59 ± 0.23 | 7.7% | 11.2% | 28.7% | 0.27 | 0.62 | +0.03 ± 0.16 | 11.8% | 18.5% / 75.1% |
| B 1/N levered (UPRO EFO TMF UGL) | REAL-DERIVED | 1 | 0.53 ± 0.23 | 12.6% | 25.9% | 60.8% | 0.21 | 0.51 | −0.03 ± 0.17 | 10.5% | 15.7% / 78.1% |

Selected calendar years (OOS):

| Strategy | 2008 | 2011 | 2013 | 2018 | 2020 | 2022 | 2023 | 2025 |
|---|---|---|---|---|---|---|---|---|
| AAA (SPY EFA TLT GLD) | 5.5% | 25.1% | 4.8% | −7.1% | 21.6% | −11.6% | 10.0% | 33.4% |
| lev_century_trend (4) | 9.8% | 30.1% | 27.2% | −13.1% | 16.0% | −30.6% | 16.6% | 44.4% |
| managed_futures_trend (5) | 14.7% | 10.7% | 9.4% | −7.9% | 9.7% | −6.6% | 5.9% | 19.4% |
| treasury_carry | 7.4% | 10.7% | −3.3% | −0.8% | 3.7% | −0.6% | 5.4% | 8.9% |
| SPY | −36.8% | 1.9% | 32.3% | −4.6% | 18.3% | −18.2% | 26.2% | 17.7% |
| UPRO | −85.7% | −11.9% | 118.5% | −24.9% | 13.1% | −56.8% | 68.7% | 32.0% |

### Sensitivity (long set)

| Strategy | Base (2 bp, 2y IS) | 10 bp slippage | 3y IS (OOS from 2008-12, misses 2008) |
|---|---|---|---|
| AAA (SPY EFA TLT GLD) | 0.75 / 9.9% / DD 20.9% | 0.71 / 9.4% / 21.1% | 0.70 / 9.3% / 21.8% |
| lev_century_trend (4) | 0.61 / 12.6% / 36.3% | 0.57 / 11.8% / 37.4% | 0.60 / 12.2% / 37.8% |
| managed_futures_trend (5) | 0.67 / 7.0% / 17.3% | 0.56 / 6.1% / 17.9% | 0.53 / 5.6% / 17.3% |
| treasury_carry | 0.29 / 2.7% / 9.1% | 0.26 / 2.6% / 9.5% | −0.06 / 1.1% / 10.4% |
| risk_parity (4, REAL) | 0.67 / 8.0% / 23.7% | 0.66 / 7.9% / 23.8% | 0.72 / 8.4% / 23.4% |
| SPY | 0.56 / 11.1% / 53.4% | same | 0.80 / 15.1% / 33.7% |

The 3-year window starts after 2008, so SPY looks much better there and every trend or allocation rule falls behind it.

## Results: bonds set (REAL-DERIVED, OOS 1980-03 .. 2026-12, 47 folds, benchmark IEF)

| Strategy | Cfg | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR all | vs IEF ± SE | Default config Sharpe |
|---|---|---|---|---|---|---|---|---|---|
| N treasury_carry (full curve) | 12 | 0.34 ± 0.15 | 5.5% | 3.8% | 12.3% | 0.44 | 0.39 | −0.00 ± 0.12 | 0.13 |
| N treasury_carry, ^IRX + ^TNX only | 12 | 0.33 ± 0.15 | 5.6% | 4.5% | 11.8% | 0.48 | 0.36 | −0.01 ± 0.11 | 0.33 |
| N treasury_carry levered (SHY TYD TMF) | 12 | 0.29 ± 0.15 | 6.8% | 10.7% | 35.6% | 0.19 | 0.26 | −0.06 ± 0.14 | −0.01 |
| N treasury_carry levered, 15% vol cap | 12 | 0.19 ± 0.15 | 5.3% | 6.7% | 22.9% | 0.23 | 0.09 | −0.16 ± 0.13 | 0.04 |
| E bond_trend_rotation | 24 | 0.24 ± 0.15 | 5.8% | 8.2% | 22.0% | 0.26 | 0.16 | −0.11 ± 0.10 | 0.26 |
| B IEF | 1 | 0.35 ± 0.15 | 6.5% | 7.2% | 24.2% | 0.27 | 0.40 | – | – |
| B SHY | 1 | 0.40 ± 0.15 | 5.1% | 2.3% | 6.5% | 0.78 | 0.53 | +0.05 ± 0.09 | – |
| B TLT | 1 | 0.31 ± 0.15 | 7.5% | 12.8% | 49.5% | 0.15 | 0.31 | −0.03 ± 0.06 | – |
| B TYD (3× IEF) | 1 | 0.26 ± 0.15 | 7.5% | 21.6% | 67.5% | 0.11 | 0.19 | −0.09 | – |

- The carry rule did what it is meant to do in 2022: the curve inverted, so it sat in bills (−0.6% for 2022 vs IEF −14.8% and TLT −29.6%), and it earned about 5.4% a year in 2023–24.
- Over 46 years it only matches IEF on Sharpe, with half its drawdown. Plain SHY has the better Sharpe.
- The CAGR @ IEF vol figure is 6.5%, equal to IEF itself.

## Results: cache set (REAL / REAL-DERIVED, OOS 2022-02 .. 2026-08, 5 folds, benchmark SPY 0.61 ± 0.47)

| Strategy | Label | OOS Sharpe ± SE | CAGR | Max DD | DSR all |
|---|---|---|---|---|---|
| E multi_tsmom_vol (SPY EFA TLT GLD DBC) | REAL | 0.64 ± 0.47 | 9.9% | 11.2% | 0.15 |
| N lev_century_trend (4) | REAL-DERIVED | 0.45 ± 0.47 | 12.0% | 28.2% | 0.08 |
| N AAA levered (8), 25% target | REAL-DERIVED | 0.43 ± 0.47 | 11.8% | 21.2% | 0.07 |
| E diversified_dual_momentum | REAL | 0.42 ± 0.48 | 11.2% | 33.3% | 0.07 |
| E faber_gtaa | REAL | 0.40 ± 0.47 | 6.8% | 6.7% | 0.06 |
| N treasury_carry | REAL | 0.15 ± 0.47 | 4.7% | 4.6% | 0.02 |
| N AAA (9) | REAL | 0.14 ± 0.47 | 5.3% | 28.6% | 0.02 |
| N lev_century_trend (8 sleeves) | REAL-DERIVED | 0.13 ± 0.47 | 5.0% | 29.8% | 0.02 |
| E managed_futures_trend (8) | REAL | 0.10 ± 0.47 | 4.8% | 24.9% | 0.01 |
| E risk_parity | REAL | 0.10 ± 0.47 | 4.8% | 19.7% | 0.01 |
| B UPRO | REAL-DERIVED | 0.57 ± 0.47 | 22.7% | 58.8% | 0.12 |
| B 60/40 | REAL | 0.14 ± 0.47 | 5.3% | 23.6% | 0.02 |

Five folds is too short to tell anything apart (SE 0.47), and no row has DSR above 0.15. The wide 8–9 fund sets (AAA 9, century 8, managed futures 8) all lost about 20% in 2022, when bonds and stocks fell together.

## Findings

1. **AAA on 4 real funds has the best risk-adjusted result: 0.75 ± 0.23, CAGR 9.9%, max DD 20.9% (REAL, 2007–2026), DSR over all 542 trials 0.83.**
   - Scaled to SPY's vol it compounds at 15.2% (frictionless), against SPY's 11.1%.
   - It holds up with 10 bp slippage (0.71) and 3-year IS windows (0.70).
   - The edge over SPY (+0.19 ± 0.25) is **not** statistically significant.
   - It is weaker with IEF added (0.59) and on the 9-fund cache set (0.14, 2022–26), so the result depends on the universe.
2. **lev_century_trend is the aggressive candidate: 0.61 ± 0.23, CAGR 12.6% at 21% vol, max DD 36.3% (REAL-DERIVED, 2007–2026).**
   - That beats SPY's CAGR with two-thirds of its drawdown, and UPRO's 94.7% drawdown by far. It is stable under the sensitivity runs (0.57–0.60).
   - The 2022 year (−30.6%) is the weak point: stocks and long bonds fell together, so the trend signal held levered losers until its 1-3-12 month lookbacks turned.
   - A first version re-levered a lone surviving trend up to the full target and lost 57% in 2022. The fixed book-level leverage repairs that; a unit test pins it.
   - It is not a better Sharpe than its unlevered self (0.58). The levered funds buy CAGR, not Sharpe.
3. **Leverage through 3× funds never raised Sharpe** for any allocation rule (AAA 0.75 → 0.45, risk parity 0.67 → 0.48, managed futures 0.67 → 0.54, GTAA 0.63 → 0.55). Daily-reset fees, financing plus a spread, and the 100% cap all cost Sharpe. Frictionless leverage of the unlevered rule would beat every levered row on paper, but the app cannot use margin.
4. **treasury_carry is sound but not an edge.** It matches IEF over 46 years with half the drawdown, and it stepped aside in 2022. Its default config is weak (0.13 on the full curve) and the 3-year-IS long-set run is −0.06. Use it as a defensive sleeve, not a return source.
5. **Re-tests of the existing rules**, all positive but none distinguishable from SPY or 60/40 on Sharpe:
   - managed_futures_trend 0.67, DD 17%;
   - risk_parity (REAL, 4 funds) 0.67;
   - faber_gtaa (REAL) 0.63, DD 12%, the best Calmar alongside AAA;
   - diversified_dual_momentum 0.61;
   - multi_tsmom_vol 0.49 on the long set, but best on the cache set at 0.64.
   Their published Sharpes (0.8–1.1) are roughly halved out of sample, which is consistent with the published decay.

## Caveats

- **Short history.** Only 19 years of OOS on the long set, one big equity crash (2008) and one stock-bond crash (2022). The SE of 0.23 is wide.
- **Small universes.** The four-fund universe (SPY EFA TLT GLD) was picked by data availability, not data-mined, but small universes are fragile, and the 9-fund version did much worse in 2022–26.
- **Derived funds, not real fund history.**
  - The levered funds are formula-built. The real funds also have tracking error, and swap spreads that rose in 2022–23.
  - UGL and EFO are thinly traded; their real spreads are wider than 2 bp.
  - The derived SHY/IEF/TLT are constant-maturity par bonds. They track the real ETFs at 0.94–0.98 daily correlation, and their annual gaps run up to 1.8%.
  - The pre-1981 ^IRX is a stand-in.
- **Flat bars.** The long sets have close-only data, so "next open" means the next close and there is no intraday gap modelling.
- **Scaled-CAGR columns** assume borrowing at the bill rate with no spread. They are only for comparison.
- **No SYNTHETIC stress run** this round.
- **^FVX/^TYX.** The app does not fetch them today. Without them `treasury_carry` uses ^IRX/^TNX only, which tested about the same (0.33 vs 0.34).

## Web sources

- Hurst, Ooi, Pedersen, "A Century of Evidence on Trend-Following Investing" (AQR):
  - 1880–2013: 11.2% net, 9.7% vol, Sharpe 0.77;
  - 2000–2013: Sharpe 0.62;
  - positive in 8 of the 10 worst 60/40 drawdowns.
  - https://www.aqr.com/insights/research/journal-article/a-century-of-evidence-on-trend-following-investing ; https://www.TrendFollowing.com/whitepaper/Century_Evidence_Trend_Following.pdf
- Butler, Philbrick, Gordillo, Adaptive Asset Allocation: 16.9% vs 8.4% for 1995–2012, gross with no costs. https://www.cxoadvisory.com/?p=23930 ; out-of-sample extension: https://www.r-bloggers.com/2024/01/adaptive-asset-allocation-extended
- Koijen, Moskowitz, Pedersen, Vrugt, "Carry": carry works across asset classes, including bond-curve carry, but does poorly in global recessions. https://www.nber.org/papers/w19325
- Faber GTAA (Quantpedia summary): 11.27%, 6.87% vol, DD −29.4%, Sharpe 1.06 for 1973–2008, excluding costs. Zakamulin finds it only marginally better after costs. https://quantpedia.com/strategies/asset-class-trend-following
- Antonacci, dual momentum / GEM: 17.4% vs 9.6% for 1974–2013. A later CXO test finds a dual momentum variant lagging 60/40. https://www.cxoadvisory.com/?p=26042
- Risk parity live record: All Weather −22% in 2022, and it has lagged 60/40 since 2019. https://fortune.com/2024/04/23/lackluster-returns-ray-dalio-investing-strategy-investors-pull-billions/
- Managed futures live record:
  - SG Trend Index +27% in 2022: https://hedgeweek.com/news/trend-followers-turn-leaders-ctas-deliver-record-returns-2022
  - SG CTA down more than 8% YTD in 2025: https://www.alternativeswatch.com/2025/06/02/trend-following-hedge-funds-endure-more-pain-societe-generale-indices/
- Round 27 summaries: wave2/published-evidence.md, wave2/new-strategies.md §6.

## Outputs

- `out/allocation/main/` (summary.md, rows.csv): all three sets, one deflation over 542 trials.
- `out/allocation/long-slip10/` and `out/allocation/long-is3/`: the sensitivity runs.
- `out/allocation/try-bonds/`: an early bonds-only shakedown run. It is superseded, and its configs repeat the bonds set's grid, so they are not counted again in the 542.
- `out/allocation/data/` and `validation.md`: the derived data and its validation.
- `out/allocation/fred-raw/`: the FRED inputs.
- `scripts/allocation/`: the evaluator and build_data.py (run with `python3 -I`).
