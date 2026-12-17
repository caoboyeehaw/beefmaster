# Round 28, momentum: concentrated stock momentum with a high Sharpe

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Helper theme `momentum`. Branch `claude/r28-momentum` (local, not pushed), worktree `/home/claude/wt28-momentum`.
Date 2026-12-17. Every number below is **REAL** (Yahoo adjusted daily bars from the offline bm-data cache)
unless the section says **SYNTHETIC**. Nothing here is REAL-DERIVED or MODEL-PRICED.

## TL;DR

- Added four catalog strategies (long only, unlevered, monthly): `residual_momentum` (the brief's must-have),
  `risk_managed_momentum`, `dynamic_momentum`, `frog_momentum`. All tests, clippy and fmt pass.
- On the brief's universes (bm-lab `LARGECAP`, `TECH`), walk-forward OOS 2022-02-03 .. 2026-08-28 (4.6 years,
  includes the 2022 bear market), the new rules have OOS Sharpe 0.70 to 1.02 with SE about 0.47, CAGR 18 to 33%,
  max drawdown 17 to 38%. SPY buy-and-hold: 0.61 ± 0.47, 14.2%, 22.1%. QQQ: 0.63, 17.4%, 29.6%.
- **None of it is statistically distinguishable from holding the same stocks equally (1/N), and none passes
  deflation.** Sharpe minus the universe's own 1/N is -0.16 to +0.23 with SEs of 0.26 to 0.42. The deflated
  Sharpe counting all 1,556 configs of the real run is 0.14 to 0.34 for the new rules, against a 0.95 pass mark.
- **The universes are today's survivors, and the results are inflated.** Taking the five biggest 2020-2026
  winners (NVDA, LLY, CAT, GE, GS) out of `LARGECAP` cuts the momentum rules' OOS Sharpe by 0.28 to 1.07 and their
  CAGR by 7 to 34 points. The 1/N null loses only 0.20 Sharpe and 3.5 points. So most of the momentum "edge" on
  `LARGECAP` was holding NVDA, a name the universe contains only because we know today it survived and won.
- Best honest results (REAL, OOS, walk-forward):
  1. `residual_momentum` on SPY+TECH: Sharpe 1.02 ± 0.46, CAGR 32.5%, max DD 30.0% (1/N of TECH: 0.90, 31.0%, 39.8%).
     Without NVDA and AVGO: 0.82, 23.2%, 32.8%.
  2. `frog_momentum` on SPY+LARGECAP: Sharpe 0.89 ± 0.47, CAGR 20.7%, max DD 17.9% (1/N: 0.66, 13.7%, 19.3%).
     It held up best without the winners: 0.59, 14.1%, 17.3% (1/N without them: 0.46, 10.2%, 19.1%).
  3. `dynamic_momentum` on SPY+TECH: Sharpe 0.92 ± 0.47, CAGR 28.4%, max DD 21.9%. It had the smallest drawdown of
     the aggressive TECH rules.
- Of the existing rules re-tested, `accel_momentum` on `LARGECAP` looked best (Sharpe 1.05, CAGR 33%) but fell to
  -0.02 Sharpe without the five winners. `xs_momentum` on `TECH` had a 56.5% OOS drawdown: -47.8% in the
  Feb 2022 to Feb 2023 fold.

## Strategy ids added

| id | One line | Paper |
|---|---|---|
| `residual_momentum` | Rank on the 12-1 sum of daily residuals (return - alpha - beta x SPY, fitted over `reg_days`=504 bars) divided by their sd; hold the top 5 at 20% each; optional vol target. | Blitz, Huij & Martens (2011); Gutierrez & Pirinsky (2007) |
| `risk_managed_momentum` | 12-1 top 5 that beat cash, exposure = min(1, 25% / the strategy's own realised vol over 126 bars). | Barroso & Santa-Clara (2015) |
| `dynamic_momentum` | The same picks, exposure = min(1, (30% / own vol)^2), cut to max(0, 1 - 0.5 x market var / long-run var) when SPY's 24-month return is negative. | Daniel & Moskowitz (2016) |
| `frog_momentum` | Keep the best 40% by 12-1 return, then hold the 5 with the lowest information discreteness sign(ret) x (%down - %up). | Da, Gurun & Warachka (2014) |

All four use SPY, when it is in the basket, as the market factor and never buy it; without SPY the basket's
equal-weight average stands in. Default symbols are SPY plus bm-lab's 50 `LARGECAP` names. The engine never
levers, so every vol target can only cut exposure. Each description says so and states the drawdown risk.

Files touched outside `crates/bm-backtest/src/strategies/momentum.rs` (all small and additive):
- `strategies/mod.rs`: `mod momentum;` and `d.extend(momentum::defs())`.
- `grid.rs`: four grid entries.
- `source.rs`: `"strategies/momentum.rs"` in `FILES` (a test requires every source file to be listed).
- `tests.rs`:
  - a round-28 block at the end (5 tests);
  - `ROUND28_MOMENTUM` given seed group 5 in `market()`, so the pinned golden baselines keep their exact paths;
  - the catalog count pin raised from 100 to 104.

Other branches that add strategies will touch the same three spots in `tests.rs` (the count, the group closure
and `for g in [1, 2, 3, 4, 5]`). The integrator must add the counts together and give each round its own group.

## Data and labels

- **REAL**: the bm-data cache at `wave2/data/bm-home/cache` holds Yahoo adjusted daily OHLCV from 2019-01-02 to
  2026-08-28, plus ^IRX (the FRED DGS3MO stand-in) for cash. Every bm-lab `LARGECAP` and `TECH` name is present.
- The wave-3 data scout's `wave3/data/README.md` did not exist when this ran, so there is no pre-2019 stock
  history. That is the binding limit of this study.
- **SYNTHETIC**: the bm-lab stress composite (six stress scenarios plus four ordinary stretches, shuffled), with
  seeds 1 to 4, 5,980 bars each. Its stocks are factor exposures plus random idiosyncratic walks. It has no
  persistent stock-level momentum by construction, so it is a null test and not a test of the edge.

## Method

- Evaluator: `wave3/scripts/momentum/` (crate `momeval`, adapted from round 27's `newstrats`). It depends on the
  worktree's `bm-backtest` by path and is built in release with `CARGO_TARGET_DIR=/home/claude/s28-momentum`.
- Each config of the repo grid (`bm_backtest::grid::axes`, the same grid the app sweeps) runs once over
  2020-02-03 .. 2026-08-28 through the engine's `run`. Fills are at the next open, with 0.5 bp commission and
  2 bp slippage, and cash earns ^IRX. The 13 months before the start are visible warm-up history.
- Walk-forward:
  - main run: 2-year in-sample, 1-year OOS, rolling yearly. That gives five OOS folds from 2022-02-03, so the 2022
    bear market is out of sample.
  - check: 3-year in-sample, which leaves OOS 2023-02 .. 2026-08, a bull market only.
  - Each fold keeps the config with the best in-sample Sharpe (config 0 is the defaults and wins ties), and the
    kept OOS returns are stitched together.
- Statistics:
  - SE of Sharpe: Lo/Mertens with skew and kurtosis (`stats::sharpe_se`).
  - Sharpe difference against the universe's own monthly 1/N on the same days: Jobson-Korkie with Memmel's
    correction.
  - Deflated Sharpe (Bailey & Lopez de Prado), computed two ways: over the strategy's own grid, and over **all
    1,556 configs of every strategy x universe in the real run** (benchmarks excluded).
  - The IS-3y and 10 bp reruns repeat the same 1,556 configs as sensitivity checks. Counting them as extra trials
    (4,668 in all) would deflate everything further.
- Common risk level: the stitched OOS returns are rescaled after the fact, rf + k(r - rf), to SPY's OOS vol
  (17.4%) and to twice it. When k > 1 this assumes leverage financed at the bill rate with no extra cost, so it
  is a comparison and not a tradable result.
- Universes (each new rule gets SPY prepended as the market factor):
  - `LARGECAP` (50) and `TECH` (10) from `crates/bm-lab/src/universe.rs`;
  - `SECTORS`: SPY plus nine XL sector ETFs, for `sector_momentum_crash` and `vol_scaled_momentum`. SMH and XBI
    are not in the cache;
  - the survivorship probes `LC19`, `TE19`, `LCX` and `TEX` (below).
- Trials counted: 1,556 configs (real, main run), the same 1,556 again at IS 3y and again at 10 bp slippage, and
  484 x 4 synthetic configs.

## Results (REAL, walk-forward OOS 2022-02-03 .. 2026-08-28, IS 2y / OOS 1y, 1,556 trials)

`N` = new in round 28, `E` = existing catalog rule re-tested, `B` = benchmark. The SE of "Sharpe - 1/N" is 0.26
to 0.54 for every row (full values in `out/momentum/real_summary.md`).

| Strategy | Universe | Configs | OOS Sharpe ± SE | CAGR | Max DD | Calmar | DSR (own grid) | DSR (all trials) | Default-config OOS Sharpe | Sharpe − 1/N ± SE | CAGR @ SPY vol (DD) | CAGR @ 2× SPY vol (DD) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| N residual_momentum | LARGECAP | 25 | 0.70 ± 0.47 | 18.4% | 17.5% | 1.05 | 0.79 | 0.14 | 0.50 | 0.04 | 16.0% (14.3%) | 25.3% (27.5%) |
| N risk_managed_momentum | LARGECAP | 19 | 0.81 ± 0.46 | 20.7% | 16.9% | 1.23 | 0.88 | 0.20 | 0.92 | 0.15 | 18.2% (14.2%) | 30.1% (27.4%) |
| N dynamic_momentum | LARGECAP | 37 | 0.82 ± 0.46 | 23.7% | 21.8% | 1.08 | 0.87 | 0.20 | 0.93 | 0.16 | 18.4% (15.7%) | 30.5% (30.0%) |
| N frog_momentum | LARGECAP | 25 | 0.89 ± 0.47 | 20.7% | 17.9% | 1.15 | 0.86 | 0.25 | 0.72 | 0.23 | 19.9% (17.0%) | 33.8% (32.2%) |
| E xs_momentum | LARGECAP | 19 | 0.62 ± 0.47 | 14.5% | 22.0% | 0.66 | 0.79 | 0.11 | 0.72 | -0.04 | 14.3% (21.5%) | 21.6% (39.7%) |
| E high52_momentum | LARGECAP | 31 | 0.62 ± 0.47 | 11.7% | 14.1% | 0.83 | 0.77 | 0.11 | 0.65 | -0.04 | 14.3% (20.4%) | 21.6% (39.9%) |
| E accel_momentum | LARGECAP | 37 | 1.05 ± 0.46 | 33.3% | 23.6% | 1.41 | 0.94 | 0.37 | 0.54 | 0.38 | 23.1% (15.5%) | 41.0% (29.5%) |
| E vol_scaled_momentum | LARGECAP | 49 | 0.81 ± 0.46 | 18.1% | 13.6% | 1.33 | 0.59 | 0.20 | 0.39 | 0.15 | 18.2% (13.7%) | 30.0% (26.4%) |
| B 1/N monthly | LARGECAP | 1 | 0.66 ± 0.47 | 13.7% | 19.3% | 0.71 | - | - | 0.66 | - | 15.2% (22.6%) | 23.5% (43.1%) |
| N residual_momentum | TECH | 25 | 1.02 ± 0.46 | 32.5% | 30.0% | 1.08 | 0.94 | 0.34 | 0.80 | 0.12 | 22.6% (19.8%) | 39.8% (37.1%) |
| N risk_managed_momentum | TECH | 19 | 0.74 ± 0.47 | 22.0% | 33.9% | 0.65 | 0.85 | 0.16 | 0.98 | -0.16 | 16.7% (23.5%) | 26.7% (43.8%) |
| N dynamic_momentum | TECH | 37 | 0.92 ± 0.47 | 28.4% | 21.9% | 1.30 | 0.92 | 0.27 | 0.97 | 0.02 | 20.5% (14.7%) | 35.0% (28.1%) |
| N frog_momentum | TECH | 25 | 0.89 ± 0.47 | 32.0% | 38.1% | 0.84 | 0.91 | 0.25 | 0.93 | -0.01 | 19.8% (21.8%) | 33.5% (40.1%) |
| E xs_momentum | TECH | 19 | 0.65 ± 0.47 | 23.5% | 56.5% | 0.41 | 0.77 | 0.11 | 1.04 | -0.25 | 14.9% (30.7%) | 22.8% (54.5%) |
| E high52_momentum | TECH | 31 | 0.72 ± 0.47 | 21.8% | 32.8% | 0.66 | 0.84 | 0.15 | 0.73 | -0.18 | 16.4% (21.9%) | 26.0% (41.8%) |
| E accel_momentum | TECH | 37 | 0.54 ± 0.47 | 18.2% | 32.5% | 0.56 | 0.68 | 0.08 | 0.66 | -0.36 | 12.9% (17.5%) | 18.5% (33.5%) |
| E vol_scaled_momentum | TECH | 49 | 0.63 ± 0.47 | 10.7% | 14.1% | 0.76 | 0.34 | 0.11 | 0.79 | -0.27 | 14.5% (22.7%) | 22.1% (42.1%) |
| B 1/N monthly | TECH | 1 | 0.90 ± 0.47 | 31.0% | 39.8% | 0.78 | - | - | 0.90 | - | 20.0% (23.5%) | 34.1% (44.3%) |
| E sector_momentum_crash | SECTORS | 55 | 0.45 ± 0.47 | 12.6% | 26.0% | 0.49 | 0.37 | 0.06 | 0.14 | -0.10 | 11.1% (20.3%) | 14.8% (37.5%) |
| E vol_scaled_momentum | SECTORS | 49 | 0.67 ± 0.47 | 13.9% | 17.3% | 0.80 | 0.68 | 0.13 | 0.26 | 0.12 | 15.4% (20.9%) | 23.8% (43.1%) |
| B 1/N monthly | SECTORS | 1 | 0.56 ± 0.47 | 11.9% | 17.0% | 0.70 | - | - | 0.56 | - | 13.1% (20.1%) | 19.0% (39.0%) |
| B QQQ buy-and-hold | - | 1 | 0.63 ± 0.47 | 17.4% | 29.6% | 0.59 | - | - | 0.63 | 0.00 | 14.6% (22.4%) | 22.2% (43.1%) |
| B SPY buy-and-hold | - | 1 | 0.61 ± 0.47 | 14.2% | 22.1% | 0.64 | - | - | 0.61 | 0.00 | 14.2% (22.1%) | 21.3% (42.0%) |

Per-fold OOS returns (the configs the walk-forward chose):

| Strategy | Universe | Feb22–Feb23 | Feb23–Feb24 | Feb24–Feb25 | Feb25–Feb26 | Feb26–Aug26 |
|---|---|---|---|---|---|---|
| N residual_momentum | LARGECAP | -6.3% | +35.1% | +28.2% | +17.0% | +13.8% |
| N risk_managed_momentum | LARGECAP | -1.4% | +47.0% | +34.8% | +13.1% | +7.0% |
| N dynamic_momentum | LARGECAP | -1.4% | +55.9% | +38.7% | +15.7% | +7.0% |
| N frog_momentum | LARGECAP | +5.9% | +48.2% | +40.9% | +14.5% | -6.8% |
| E xs_momentum | LARGECAP | -4.3% | +21.6% | +25.3% | +19.0% | +7.0% |
| E high52_momentum | LARGECAP | -4.4% | +13.8% | +28.0% | +14.1% | +4.2% |
| E accel_momentum | LARGECAP | +7.5% | +62.8% | +64.6% | +19.3% | +8.1% |
| E vol_scaled_momentum | LARGECAP | +6.9% | +28.2% | +17.6% | +5.7% | +25.4% |
| B 1/N monthly | LARGECAP | -0.4% | +15.1% | +19.4% | +18.3% | +11.1% |
| N residual_momentum | TECH | -11.1% | +63.7% | +28.9% | +43.1% | +34.7% |
| N risk_managed_momentum | TECH | -12.7% | +48.9% | +45.6% | +8.3% | +20.7% |
| N dynamic_momentum | TECH | -9.4% | +64.7% | +64.8% | +5.3% | +20.7% |
| N frog_momentum | TECH | -17.1% | +124.4% | +53.8% | +2.8% | +20.7% |
| E xs_momentum | TECH | -47.8% | +94.5% | +49.1% | +32.4% | +30.6% |
| E high52_momentum | TECH | -8.0% | +58.3% | +36.8% | +4.8% | +17.8% |
| E accel_momentum | TECH | -14.1% | +57.4% | +65.4% | +13.3% | -15.1% |
| E vol_scaled_momentum | TECH | +3.5% | +31.8% | +6.8% | +11.9% | -2.3% |
| B 1/N monthly | TECH | -12.4% | +77.8% | +44.5% | +30.3% | +17.0% |
| E sector_momentum_crash | SECTORS | +32.1% | +12.4% | +1.1% | +9.7% | +4.6% |
| E vol_scaled_momentum | SECTORS | +9.3% | +15.5% | +12.7% | +6.3% | +19.6% |
| B 1/N monthly | SECTORS | +1.2% | +9.3% | +19.1% | +15.3% | +10.0% |
| B QQQ buy-and-hold | - | -12.8% | +40.9% | +21.6% | +19.6% | +16.5% |
| B SPY buy-and-hold | - | -6.2% | +21.3% | +22.9% | +16.7% | +12.2% |

What the folds show:
- In the 2022 bear fold, the vol-managed rules on `LARGECAP` (risk-managed and dynamic, -1.4%) and `frog_momentum`
  (+5.9%) held up better than SPY (-6.2%) but not better than 1/N (-0.4%).
- On `TECH`, plain `xs_momentum` lost 47.8% in that fold. The new rules lost 9 to 17%, and 1/N lost 12.5%.
- That is the momentum-crash pattern in miniature: rank-chasing in a concentrated tech basket into a rate shock.

## Survivorship: the universes are today's survivors, and results are inflated

The stock lists in `universe.rs` were written in 2025-26. Every name is a current large cap with a complete
2019-2026 price history, so any long-only backtest on them is biased upward. I measured the bias three ways.

**1. Point-in-time S&P 500 membership** (`crates/bm-data/src/membership.rs` data: fja05680/sp500, MIT licence,
cached CSV `S&P 500 Historical Components & Changes (Updated).csv`):
- The index had 505 members on 2019-01-02. By 2026-08-18, 138 of them (27%) had left. Some exits are
  renames or mergers (FB became META, ANTM became ELV). Many are deletions after a fall: WBA, M, KSS, GPS, JWN,
  SIVB, FRC, DISH and others.
- All 50 `LARGECAP` names are still members. A random draw of 50 names from the 2019 index would have lost about
  14 by now. This study can price none of those leavers: the cache holds exactly one 2019 member that later left
  (AAL).
- In `TECH`, TSLA joined the index only on 2020-12-21, after its run. META was in the index throughout, listed as
  FB. Late inclusion matters mostly for 2020, which falls in the warm-up and in-sample period here.

**2. A 2019 "point-in-time-ish" universe.**
- `LC19` and `TE19` are the top 50, and the top 10 tech names, by Q1-2019 dollar volume among the cached names
  that were S&P 500 members on 2019-01-02. TSLA is excluded because it was not a member.
- These lists use only data from before trading starts. They are still drawn from today's 115-name cache, so they
  hold no losers that left the index.
- They came out *better* than the 2026 lists, not worse. High 2019 dollar volume picked NVDA, AMD, META and
  NFLX, all of which later won. That makes this check a failed control rather than a correction. It shows that a
  universe built from a survivor cache cannot be de-biased by re-ranking it.

| Strategy | Universe | OOS Sharpe ± SE | CAGR | Max DD | DSR (all) | Sharpe − 1/N |
|---|---|---|---|---|---|---|
| N residual_momentum | LC19 | 0.68 ± 0.47 | 18.9% | 20.0% | 0.13 | -0.14 |
| N risk_managed_momentum | LC19 | 0.81 ± 0.47 | 26.1% | 33.4% | 0.20 | -0.01 |
| N dynamic_momentum | LC19 | 0.88 ± 0.46 | 31.1% | 30.0% | 0.24 | 0.06 |
| N frog_momentum | LC19 | 1.07 ± 0.47 | 27.2% | 20.1% | 0.38 | 0.25 |
| E xs_momentum | LC19 | 0.95 ± 0.47 | 23.9% | 24.1% | 0.29 | 0.12 |
| E high52_momentum | LC19 | 0.99 ± 0.47 | 17.9% | 16.6% | 0.33 | 0.17 |
| E accel_momentum | LC19 | 1.07 ± 0.46 | 46.0% | 40.2% | 0.39 | 0.25 |
| E vol_scaled_momentum | LC19 | 1.02 ± 0.47 | 19.0% | 14.3% | 0.35 | 0.20 |
| B 1/N monthly | LC19 | 0.82 ± 0.47 | 17.7% | 22.3% | - | 0.00 |
| N residual_momentum | TE19 | 0.97 ± 0.47 | 30.1% | 32.9% | 0.31 | -0.03 |
| N risk_managed_momentum | TE19 | 0.92 ± 0.47 | 30.2% | 31.5% | 0.27 | -0.08 |
| N dynamic_momentum | TE19 | 1.00 ± 0.46 | 36.0% | 30.8% | 0.33 | -0.01 |
| N frog_momentum | TE19 | 1.14 ± 0.46 | 41.9% | 33.2% | 0.44 | 0.13 |
| E xs_momentum | TE19 | 1.11 ± 0.46 | 52.8% | 34.6% | 0.42 | 0.11 |
| E high52_momentum | TE19 | 0.46 ± 0.47 | 15.1% | 41.0% | 0.06 | -0.54 |
| E accel_momentum | TE19 | 0.94 ± 0.46 | 34.9% | 33.1% | 0.29 | -0.06 |
| E vol_scaled_momentum | TE19 | 0.73 ± 0.46 | 12.6% | 10.7% | 0.15 | -0.27 |
| B 1/N monthly | TE19 | 1.01 ± 0.47 | 35.4% | 40.7% | - | 0.00 |

**3. Leave the hindsight winners out.** This is the most informative check.
- `LCX` is `LARGECAP` minus its five best 2020-02 .. 2026-08 performers: NVDA +3,540%, LLY +800%, CAT +600%,
  GE +480% and GS +400%.
- `TEX` is `TECH` minus NVDA and AVGO.
- Choosing what to drop uses hindsight on purpose: it measures how much of each result depends on names we know
  today were winners.

| Strategy | Sharpe LARGECAP | Sharpe LCX | Δ Sharpe | CAGR LARGECAP | CAGR LCX | Δ CAGR (pts) |
|---|---|---|---|---|---|---|
| N residual_momentum | 0.70 | 0.43 | -0.28 | 18.4% | 11.5% | -6.9 |
| N risk_managed_momentum | 0.81 | 0.27 | -0.54 | 20.7% | 8.1% | -12.6 |
| N dynamic_momentum | 0.82 | 0.26 | -0.56 | 23.7% | 7.9% | -15.8 |
| N frog_momentum | 0.89 | 0.59 | -0.30 | 20.7% | 14.1% | -6.6 |
| E xs_momentum | 0.62 | 0.52 | -0.10 | 14.5% | 11.7% | -2.8 |
| E high52_momentum | 0.62 | 0.20 | -0.42 | 11.7% | 6.1% | -5.6 |
| E accel_momentum | 1.05 | -0.02 | -1.07 | 33.3% | -0.2% | -33.5 |
| E vol_scaled_momentum | 0.81 | 0.09 | -0.72 | 18.1% | 4.5% | -13.6 |
| B 1/N monthly | 0.66 | 0.46 | -0.20 | 13.7% | 10.2% | -3.5 |

| Strategy | Sharpe TECH | Sharpe TEX | Δ Sharpe | CAGR TECH | CAGR TEX | Δ CAGR (pts) |
|---|---|---|---|---|---|---|
| N residual_momentum | 1.02 | 0.82 | -0.20 | 32.5% | 23.2% | -9.3 |
| N risk_managed_momentum | 0.74 | 0.70 | -0.04 | 22.0% | 20.0% | -2.0 |
| N dynamic_momentum | 0.92 | 0.73 | -0.19 | 28.4% | 22.8% | -5.6 |
| N frog_momentum | 0.89 | 0.67 | -0.22 | 32.0% | 20.7% | -11.3 |
| E xs_momentum | 0.65 | 0.81 | +0.16 | 23.5% | 30.6% | +7.2 |
| E high52_momentum | 0.72 | 0.69 | -0.03 | 21.8% | 21.0% | -0.8 |
| E accel_momentum | 0.54 | 0.21 | -0.33 | 18.2% | 6.3% | -11.9 |
| E vol_scaled_momentum | 0.63 | 0.40 | -0.23 | 10.7% | 8.1% | -2.6 |
| B 1/N monthly | 0.90 | 0.73 | -0.17 | 31.0% | 23.8% | -7.2 |

Reading:
- On `LARGECAP`, the momentum rules lose 2 to 5 times as much as 1/N when the winners go: 1/N drops 0.20 Sharpe
  and 3.5 CAGR points, the rules drop 0.28 to 1.07 Sharpe and 7 to 34 points.
- Momentum concentrates into whatever ran, so it amplifies survivor-selection bias rather than diluting it.
- After the drop, only `frog_momentum` (+0.13) and `xs_momentum` (+0.06) beat 1/N, and neither by a
  significant margin.
- A fair rough figure for the survivor inflation of these concentrated momentum results on the 2026 lists: **about
  7 to 16 CAGR points a year and 0.3 to 0.6 of Sharpe** for the new rules, 34 points for `accel_momentum`. That is
  measured over only 4.6 OOS years, and it is a lower bound, because the dead names (point 1) are missing as well.

## Robustness checks (REAL)

IS 3 years / OOS 1 year. The OOS window is 2023-02-03 .. 2026-08-28, a bull market only.

| Strategy | Universe | OOS Sharpe ± SE | CAGR | Max DD | DSR (all) | Sharpe − 1/N |
|---|---|---|---|---|---|---|
| N residual_momentum | LARGECAP | 0.72 ± 0.52 | 20.1% | 23.8% | 0.07 | -0.30 |
| N risk_managed_momentum | LARGECAP | 0.98 ± 0.54 | 26.4% | 22.9% | 0.17 | -0.04 |
| N dynamic_momentum | LARGECAP | 1.05 ± 0.53 | 30.5% | 23.0% | 0.21 | 0.04 |
| N frog_momentum | LARGECAP | 1.15 ± 0.53 | 27.5% | 17.9% | 0.26 | 0.13 |
| E xs_momentum | LARGECAP | 1.03 ± 0.54 | 24.5% | 22.0% | 0.20 | 0.01 |
| E high52_momentum | LARGECAP | 0.77 ± 0.54 | 14.8% | 15.1% | 0.09 | -0.25 |
| E accel_momentum | LARGECAP | 0.72 ± 0.52 | 24.9% | 28.8% | 0.07 | -0.30 |
| E vol_scaled_momentum | LARGECAP | 1.19 ± 0.52 | 27.2% | 13.6% | 0.29 | 0.17 |
| B 1/N monthly | LARGECAP | 1.02 ± 0.53 | 18.1% | 16.3% | - | 0.00 |
| N residual_momentum | TECH | 1.36 ± 0.52 | 37.2% | 17.3% | 0.41 | -0.05 |
| N risk_managed_momentum | TECH | 1.38 ± 0.52 | 43.5% | 17.2% | 0.42 | -0.03 |
| N dynamic_momentum | TECH | 1.34 ± 0.52 | 43.0% | 21.0% | 0.39 | -0.07 |
| N frog_momentum | TECH | 1.39 ± 0.53 | 59.2% | 33.7% | 0.43 | -0.01 |
| E xs_momentum | TECH | 1.33 ± 0.52 | 58.2% | 36.0% | 0.39 | -0.07 |
| E high52_momentum | TECH | 0.97 ± 0.53 | 27.8% | 22.7% | 0.17 | -0.44 |
| E accel_momentum | TECH | 0.80 ± 0.53 | 29.2% | 39.3% | 0.10 | -0.60 |
| E vol_scaled_momentum | TECH | 0.69 ± 0.54 | 10.5% | 7.2% | 0.07 | -0.72 |
| B 1/N monthly | TECH | 1.41 ± 0.52 | 46.7% | 28.7% | - | 0.00 |
| B QQQ buy-and-hold | - | 1.09 ± 0.53 | 27.7% | 22.8% | - | 0.00 |
| B SPY buy-and-hold | - | 1.02 ± 0.52 | 20.6% | 18.8% | - | 0.00 |

In the bull-only window everything has a Sharpe of 0.7 to 1.4, and nothing beats 1/N of the same names. On
`TECH`, 1/N (1.41, 46.7% CAGR) is the best row.

Slippage of 10 bp per fill instead of 2 bp (IS 2y):

| Strategy | Universe | OOS Sharpe ± SE | CAGR | Max DD | DSR (all) | Sharpe − 1/N |
|---|---|---|---|---|---|---|
| N residual_momentum | LARGECAP | 0.66 ± 0.47 | 17.2% | 17.5% | 0.11 | -0.00 |
| N risk_managed_momentum | LARGECAP | 0.78 ± 0.46 | 20.0% | 17.1% | 0.16 | 0.12 |
| N dynamic_momentum | LARGECAP | 0.79 ± 0.46 | 22.8% | 21.9% | 0.17 | 0.13 |
| N frog_momentum | LARGECAP | 0.85 ± 0.47 | 19.8% | 18.0% | 0.20 | 0.19 |
| E xs_momentum | LARGECAP | 0.59 ± 0.47 | 14.0% | 22.0% | 0.09 | -0.07 |
| E high52_momentum | LARGECAP | 0.59 ± 0.47 | 11.2% | 14.7% | 0.08 | -0.07 |
| E accel_momentum | LARGECAP | 0.73 ± 0.46 | 24.8% | 29.5% | 0.14 | 0.07 |
| E vol_scaled_momentum | LARGECAP | 0.78 ± 0.46 | 17.5% | 13.7% | 0.16 | 0.12 |
| B 1/N monthly | LARGECAP | 0.66 ± 0.47 | 13.7% | 19.3% | - | 0.00 |
| N residual_momentum | TECH | 1.00 ± 0.46 | 31.8% | 30.1% | 0.30 | 0.10 |
| N risk_managed_momentum | TECH | 0.72 ± 0.47 | 21.5% | 34.2% | 0.14 | -0.18 |
| N dynamic_momentum | TECH | 0.88 ± 0.46 | 26.3% | 21.9% | 0.22 | -0.02 |
| N frog_momentum | TECH | 0.88 ± 0.47 | 31.5% | 38.2% | 0.22 | -0.02 |
| E xs_momentum | TECH | 0.63 ± 0.47 | 22.8% | 56.8% | 0.10 | -0.27 |
| E high52_momentum | TECH | 0.69 ± 0.47 | 20.8% | 33.0% | 0.12 | -0.21 |
| E accel_momentum | TECH | 0.52 ± 0.47 | 17.5% | 32.7% | 0.06 | -0.37 |
| E vol_scaled_momentum | TECH | 0.61 ± 0.47 | 10.6% | 14.2% | 0.09 | -0.28 |
| B 1/N monthly | TECH | 0.90 ± 0.47 | 30.9% | 39.9% | - | 0.00 |

The monthly rules lose 0.02 to 0.04 of Sharpe. `accel_momentum` on `LARGECAP` falls from 1.05 to 0.73 because
it trades more.

Concentration: the median stitched-OOS result over each strategy's other grid settings, with no selection, shown
as Sharpe / CAGR / max DD. On `TECH`, `top_n = 10` holds all ten names and is close to 1/N.

| Strategy | Universe | top_n = 3 | top_n = 5 | top_n = 10 |
|---|---|---|---|---|
| N residual_momentum | LARGECAP | 0.67 / 19% / 22% | 0.67 / 18% / 22% | 0.74 / 17% / 19% |
| N residual_momentum | TECH | 0.99 / 33% / 31% | 0.97 / 28% / 29% | 1.02 / 20% / 18% |
| N residual_momentum | LCX | 0.38 / 11% / 22% | 0.40 / 11% / 21% | 0.51 / 12% / 17% |
| N risk_managed_momentum | LARGECAP | 0.88 / 26% / 25% | 0.83 / 23% / 23% | 0.81 / 19% / 22% |
| N risk_managed_momentum | TECH | 1.18 / 40% / 24% | 0.93 / 30% / 29% | 0.84 / 22% / 22% |
| N risk_managed_momentum | LCX | 0.23 / 7% / 26% | 0.45 / 12% / 21% | 0.42 / 10% / 21% |
| N dynamic_momentum | LARGECAP | 0.87 / 29% / 25% | 0.81 / 24% / 23% | 0.80 / 19% / 22% |
| N dynamic_momentum | TECH | 1.14 / 39% / 25% | 0.92 / 31% / 30% | 0.83 / 21% / 23% |
| N dynamic_momentum | LCX | 0.25 / 8% / 28% | 0.44 / 12% / 21% | 0.41 / 10% / 21% |
| N frog_momentum | LARGECAP | 0.52 / 14% / 22% | 0.68 / 17% / 22% | 0.79 / 18% / 21% |
| N frog_momentum | TECH | 0.89 / 32% / 37% | 0.91 / 32% / 34% | 0.78 / 21% / 25% |
| N frog_momentum | LCX | 0.36 / 10% / 23% | 0.42 / 11% / 20% | 0.54 / 12% / 19% |

- Fewer names means more CAGR on the survivor lists: risk-managed and dynamic momentum with top 3 on `TECH` made
  about 40% CAGR with a Sharpe of 1.14 to 1.18.
- On `LCX`, the top-3 versions are the *worst*. The concentration premium is the NVDA effect, not a momentum
  effect.
- `top_n = 5` is kept as the default: it is the middle ground and not the in-sample best.

## SYNTHETIC null (bm-lab stress composite, 4 seeds, IS 3y / OOS 1y, 20 folds, 484 configs per seed)

| Strategy | Universe | Median OOS Sharpe | Median CAGR | Median max DD | Median Sharpe − 1/N | Seeds beating 1/N | Median DSR (all) |
|---|---|---|---|---|---|---|---|
| N residual_momentum | LARGECAP | 0.31 | 6.9% | 58.8% | -0.09 | 0/4 | 0.29 |
| N risk_managed_momentum | LARGECAP | 0.33 | 7.5% | 59.0% | -0.03 | 0/4 | 0.39 |
| N dynamic_momentum | LARGECAP | 0.33 | 7.4% | 48.2% | -0.03 | 0/4 | 0.35 |
| N frog_momentum | LARGECAP | 0.26 | 5.6% | 67.3% | -0.14 | 0/4 | 0.20 |
| E xs_momentum | LARGECAP | 0.30 | 6.5% | 57.6% | -0.07 | 0/4 | 0.35 |
| E high52_momentum | LARGECAP | 0.32 | 6.6% | 48.3% | -0.09 | 2/4 | 0.39 |
| E accel_momentum | LARGECAP | 0.28 | 6.3% | 66.1% | -0.09 | 1/4 | 0.29 |
| E vol_scaled_momentum | LARGECAP | 0.40 | 7.5% | 35.8% | +0.04 | 3/4 | 0.51 |
| B 1/N monthly | LARGECAP | 0.37 | 8.5% | 62.4% | +0.00 | - | - |
| N residual_momentum | TECH | 0.39 | 9.5% | 54.4% | -0.02 | 2/4 | 0.50 |
| N risk_managed_momentum | TECH | 0.32 | 6.9% | 54.8% | -0.10 | 0/4 | 0.38 |
| N dynamic_momentum | TECH | 0.32 | 7.0% | 53.2% | -0.09 | 1/4 | 0.36 |
| N frog_momentum | TECH | 0.48 | 12.7% | 63.4% | +0.00 | 2/4 | 0.57 |
| E xs_momentum | TECH | 0.29 | 6.4% | 68.4% | -0.10 | 0/4 | 0.33 |
| E high52_momentum | TECH | 0.32 | 7.6% | 59.6% | -0.12 | 2/4 | 0.30 |
| E accel_momentum | TECH | 0.25 | 5.1% | 63.5% | -0.16 | 0/4 | 0.27 |
| E vol_scaled_momentum | TECH | 0.44 | 7.2% | 27.3% | +0.04 | 3/4 | 0.54 |
| B 1/N monthly | TECH | 0.41 | 10.5% | 69.7% | +0.00 | - | - |
| B SPY buy-and-hold | - | 0.15 | 2.9% | 62.9% | +0.00 | - | - |

- With no stock-level momentum in the generator, the new rules land at or below 1/N, as they should. The sizing
  rules do not manufacture a Sharpe from nothing.
- The vol-managed rules cut the worst drawdown modestly in the generated crashes: dynamic momentum 48% against
  62% for 1/N on `LARGECAP`, and `vol_scaled_momentum` 27 to 36%.
- That is the one property the papers promise that survives here, and it holds in generated markets only.

## What the literature says, and what carried over

| Paper | Published result (long-short, CRSP, decades) | Here (long-only, about 50 survivors, 4.6 OOS years) |
|---|---|---|
| Blitz, Huij & Martens (2011), residual momentum | FF3 residuals over 36 months, 12-1, scaled by residual sd: 11.2% a year at 12.5% vol, Sharpe 0.90, against 10.3% at 22.7% vol (0.45) for total-return momentum, 1930-2009. Alpha is excluded from the ranking. Crashes are less than half as deep. | Implemented the same way, with beta x SPY over 504 bars and alpha excluded. Best on `TECH` (1.02), but no better than 1/N of the same stocks. |
| Gutierrez & Pirinsky (2007) | Abnormal-return momentum keeps going (+0.20% a month, months 13-60), while relative-return momentum reverses (-0.40%). | It motivates ranking on residuals. Holding periods are not tested here. |
| Barroso & Santa-Clara (2015) | Scaling WML by its own 6-month realised vol raises the Sharpe from 0.53 to 0.97 and cuts excess kurtosis from 18.2 to 2.7. | Long-only it can only de-risk. A smaller 2022 loss on `LARGECAP`, but no Sharpe gain over 1/N. |
| Daniel & Moskowitz (2016) | Crashes come in bear-market rebounds with high market vol (1932, 2009). Dynamic weighting roughly doubles the static Sharpe; US 1972-2013 static 0.28, constant-vol 0.52, dynamic 0.65. | The bear and variance state fired only in 2022 here. The smallest `TECH` drawdown (21.9%) of the aggressive rules, but otherwise the same as risk-managed. |
| Da, Gurun & Warachka (2014) | ID = sgn(PRET) x (%neg - %pos). Continuous-information winners beat discrete ones by 8.0% over six months (t = 8.5). | The most robust of the four on the leave-winners-out test (`LCX` 0.59 against 0.46 for 1/N), but not significant. |
| George & Hwang (2004), 52-week high | Nearness to the 52-week high explains much of momentum, and it does not reverse. | `high52_momentum` was weak: 0.62 on `LARGECAP` and 0.20 on `LCX`. |
| Moskowitz & Grinblatt (1999), industry momentum | Industry momentum accounts for much of individual-stock momentum. | `sector_momentum_crash` on nine sector ETFs: 0.45 ± 0.47 OOS, below 1/N of the sectors (0.56). |
| Concentrated factor portfolios (M. Dickens, blog retraction) | Concentrated long-only momentum alpha comes mostly from small caps. Excluding them it is about 0.3% a year (t = 0.7) and below zero since 2000. | Consistent with this study: concentration raised CAGR only through the hindsight winners. |

## Caveats

- **Survivorship.** See above. Every `LARGECAP` and `TECH` number is inflated, likely by several CAGR points a
  year. Treat the absolute CAGRs as an upper bound and the comparisons with 1/N as the meaningful part.
- **Short history.**
  - The OOS window is 4.6 years in five folds, and a Sharpe SE of about 0.47 dwarfs every difference reported.
  - One bear market (2022) is out of sample. Momentum's historic crashes (1932, 2009) are not in the data.
  - A 3-year residual regression (Blitz) would leave almost no OOS window, so the default is 2 years (504 bars).
- **Long only and unlevered.** The published results are long-short decile spreads. The winner leg of a 50-name
  survivor list carries most of the market's risk, so expect market-sized drawdowns.
- **Post-hoc vol scaling** ("CAGR @ SPY vol") assumes free leverage at the bill rate. It is not a strategy.
- **No pre-2019 stock data, and no prices for delisted names.** Both are needed for a real point-in-time test.
  The repo already has the membership table (`bm-data::membership`). What is missing is prices for the names that
  left.
- **Walk-forward selection helped little and sometimes hurt.** Example: `risk_managed_momentum` on `LARGECAP` had
  a default-config OOS Sharpe of 0.92 against 0.81 for the walk-forward pick.

## Reproduce

```sh
cd /mnt/project-files/beefmaster-research/wave3/scripts/momentum
CARGO_TARGET_DIR=/home/claude/s28-momentum cargo build --release -j 2
B=/home/claude/s28-momentum/release/momeval; D=/mnt/project-files/beefmaster-research/wave2/data/bm-home/cache
O=/mnt/project-files/beefmaster-research/wave3/out/momentum
OUT=$O $B real $D                                  # main run (IS 2y), about 15 s
OUT=$O TAG=real_is3 IS_Y=3 $B real $D
OUT=$O TAG=real_slip10 SLIP_BPS=10 $B real $D
OUT=$O IS_Y=3 $B synth 4                           # about 4.5 min
```

- `pit_universes.txt` holds `LC19` and `TE19`, built from the membership CSV and Q1-2019 dollar volume, and
  `LCX` and `TEX`.
- Outputs in `out/momentum/`:
  - `*_summary.md`: full tables, including SEs of the 1/N difference;
  - `*_rows.csv`;
  - `*_folds.csv`: per-fold OOS returns;
  - `real_configs.csv`: every config's stitched-OOS result.

## Sources

- Blitz, Huij & Martens (2011), Residual Momentum, Journal of Empirical Finance 18(3): https://ideas.repec.org/a/eee/empfin/v18y2011i3p506-521.html and the working paper https://core.ac.uk/download/18511704.pdf
- Gutierrez & Pirinsky (2007), and Blitz, Hanauer & Vidojevic (2017), as summarised by Swedroe: https://alphaarchitect.com/swedroe-spotlight-enhancing-momentum-strategies-via-idiosyncratic-momentum/
- Barroso & Santa-Clara (2015), Momentum Has Its Moments, JFE 116(1): https://econpapers.repec.org/RePEc:eee:jfinec:v:116:y:2015:i:1:p:111-120. The 0.53 to 0.97 Sharpe and kurtosis figures are as cited in https://core.ac.uk/download/70693239.pdf
- Daniel & Moskowitz (2016), Momentum Crashes, JFE 122(2): https://www.nber.org/papers/w20439 and https://business.columbia.edu/sites/default/files-efs/pubfiles/4607/mom11.pdf
- Da, Gurun & Warachka (2014), Frog in the Pan, RFS 27(7): https://academicweb.nd.edu/~zda/Frog.pdf and https://alphaarchitect.com/2015/11/23/frog-in-the-pan-identifying-the-highest-quality-momentum-stocks/
- George & Hwang (2004), The 52-Week High and Momentum Investing, JF 59(5): https://typeset.io/pdf/the-52-week-high-and-momentum-investing-4u9j16d52p.pdf and https://alphaarchitect.com/2014/11/11/the-secret-to-momentum-is-the-52-week-high/
- Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, JF 54(4): https://ideas.repec.org/a/bla/jfinan/v54y1999i4p1249-1290.html
- Concentrated factor portfolios: https://buttondown.com/mdickens/archive/i-was-wrong-concentrated-factor-portfolios-dont-have-alpha/
- S&P 500 membership: https://github.com/fja05680/sp500 (MIT licence), as used by `crates/bm-data/src/membership.rs`
