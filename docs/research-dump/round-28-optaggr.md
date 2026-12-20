# Round 28: aggressive index option strategies (`optaggr`)

> Filed from the round 28 research workspace on 17 December 2026. Scripts, data caches and local branches it names were in that workspace and are not in the repo; no price data is committed. The strategies it describes are added by the round 28 pull request, and the summary of this round is `round-28`. Paper money only.

Branch `claude/r28-optaggr`, commit `5df1b07`, based on 729abc4. Not pushed.
Every option result here is **MODEL-PRICED**: real underlying prices, model option prices, and `realistic_option_costs = true`. Buy-and-hold rows are REAL. Levered fund rows and levered Cboe PUT rows are REAL-DERIVED.

## TL;DR

- **The model's put-write tracks Cboe PUT but flatters it.** Over 2007-2026 the monthly correlation is 0.90. The model's ATM monthly put-write still beats real PUT by about 1.4 pts a year at 1x and about 4.5 pts a year at 2x. It also loses too little in crashes: 2008 was -16% in the model against -27% for real PUT. Weekly puts are overstated much more: about 5.4 pts a year against WPUT in 2019-2026. Read every put-writing number below as an upper bound.
- **Best Sharpe: `levered_put_write` on SPY.** Walk-forward OOS 2000-2026 (460 trials in the run), MODEL-PRICED:
  - full search: Sharpe **1.11 ± 0.26**, CAGR 10.6%, vol 7.5%, max DD 35.4%, deflated Sharpe 0.98;
  - B&H SPY: 0.40, 8.3%, 55.2%.
  - The folds mostly chose **1x notional with 15-delta puts**. Scaled up to SPY's vol, that pick's CAGR is 23.9% but its max DD is 71%, against SPY's 55%. The low vol hides a fat left tail.
- **Most aggressive that still clears the bar: `levered_put_write` at a fixed 3x on SPY.** OOS 2000-2026: Sharpe **1.02 ± 0.23**, CAGR **16.5%**, vol 14.0%, max DD **35.4%**, deflated Sharpe 0.97.
  - Benchmark: 2x SPY daily reset (REAL-DERIVED) was 0.37, 9.2%, 88.5%.
  - The folds mostly chose the weekly flavour (dte 7, which the Friday snap turns into about 11-12 days) with a 200-day trend filter. That is exactly the flavour the model overstates most.
  - The real comparison is 3x Cboe PUT (REAL-DERIVED), 2007-2026: CAGR 12.3%, max DD **82%**, and **-72% in 2008**.
  - Monthly 3x with no gates swings from -77% to +37% in 2020 depending only on the start date (roll-date luck).
- **`vix_risk_reversal` on QQQ at a fixed 2x** (short put plus long call). OOS 2003-2026, Sharpe vs B&H QQQ:

  | IV for QQQ legs | Sharpe | CAGR | Max DD | Sharpe − B&H QQQ |
  |---|---|---|---|---|
  | 1.1 × realised vol | 0.72 | 15.7% | 34.5% | +0.03 ± 0.16 |
  | 1.0 × realised vol | 0.91 | 20.0% | 35.3% | +0.22 ± 0.16 |
  | B&H QQQ (REAL) | 0.69 | 15.4% | 53.4% | — |

  It matches B&H QQQ's return with about two thirds of the drawdown. The Sharpe gain is not significant at 1.1x IV.
- **Already in the catalog and re-tested under the same bar.** `vrp_put_write` is the steadiest: SPY OOS 2000-2026 Sharpe 0.93, CAGR 7.8%, max DD 21.8%. `momentum_calls`, `itm_call_replacement`, `adaptive_overwrite` and `call_spread_overlay` do not beat buy-and-hold on Sharpe. `momentum_calls` is the "big CAGR" option (29% on SPY+QQQ since 2003) but its max DD is 79%.
- **Single-name short premium is model-dependent.** `levered_put_write` on NVDA has a Sharpe of 1.33 at IV = 1.1 × RV and 0.10 at IV = 1.0 × RV. On MSFT it is 1.07 at 1.1x and 0.35 at 1.0x. Do not trust these.
- **Owner preference.** The `bm-blend` `PUT_STRATEGIES` comment says the owner prefers to avoid put strategies. All three new ids trade puts and are listed there, so blend searches leave them out unless asked.

## Strategy ids added (`crates/bm-backtest/src/strategies/optaggr.rs`)

| Id | One line | Params (default, range) |
|---|---|---|
| `levered_put_write` | Cboe PUT-style put-write at up to 3x strike notional. Leverage is opened as several cash-backed tranches; the trend, VIX and contango gates can cut it. | delta 0.3 [0.05, 0.6]; dte 30 [3, 60]; leverage 2 [0.25, 3]; trend 200 [0, 300]; bear_lev 1 [0, 3]; vix_ref 20 [0, 60]; contango 0 [0, 1]; stop_mult 0 [0, 10] |
| `vix_risk_reversal` | Short put plus long call on the index (a levered synthetic long). Opened above the trend inside a VIX band; closed on a trend break or a VIX spike. | put_delta 0.3; call_delta 0.3; dte 45 [7, 120]; leverage 1.5 [0.25, 3]; trend 200; vix_min 0; vix_max 35 |
| `vix_collar` | Index shares at 97%, with a put-plus-short-call collar bought only at a low VIX and closed on a VIX spike. | put_pct 0.95; call_delta 0.2; dte 60; close_dte 10; vix_cheap 16; vix_rich 30 |

**How leverage works.** The engine reserves no collateral across combos. `levered_put_write` relies on that, the same way index portfolio margin does: it opens ceil(units/cap) tranches, each fully cash-backed on its own. A unit test pins the result: total strike notional equals leverage × equity, within 8%, at 1x, 2x and 3x. **The engine models no margin call.** Grid sizes are 73, 33 and 25 configs, defaults included. Leverage is searched on purpose.

## Method

- **Engine.** bm-backtest as of this branch.
  - Option legs use the European BSM model with fixed quadratic skew.
  - SPY ATM IV = 0.9 × VIX. With realistic costs on, it follows the term structure using VIX and VIX3M.
  - Every other symbol uses IV = `RV_MULT` × RV20.
  - Costs come from `optcost`: ORATS-style spread fractions, a VIX-scaled spread and $0.65 a contract. Stock costs are 0.5 bp commission and 2 bp slippage.
- **IV sensitivity, without changing the repo model.** For single names and QQQ/IWM I report IV = 1.1 × RV (the repo default) and IV = 1.0 × RV.
  - The scratch evaluator builds a patched copy of the crate in which `RV_MULT` comes from the `BM_RV_MULT` environment variable.
  - The `check` mode confirms the patched copy gives bit-identical equity to the worktree at 1.1.
- **Walk-forward** (`bm_backtest::walkforward`): pick the config with the best in-sample Sharpe, then run it out of sample.

  | Dataset | Prices | Folds | OOS period |
  |---|---|---|---|
  | Long SPY | close-only, dividend-adjusted, 1995-2026 | IS 3y / OOS 1y | 2000-01 to 2026-09 (27 folds) |
  | Long QQQ | close-only, dividend-adjusted, 1999-2026 | IS 3y / OOS 1y | 2003-04 to 2026-04 (23 folds) |
  | Cache | OHLC 2019-2026 | IS 2y / OOS 1y | 2022-01 to 2026-08 (5 folds, SE about 0.45) |

  Close-only bars fill "at the next open" at the next close.
- **Statistics.**
  - Sharpe SE is from Lo (2002).
  - Sharpe − B&H uses Jobson-Korkie/Memmel.
  - The deflated Sharpe (Bailey and López de Prado) counts **all trials in the run**: 460 for long SPY, 485 for long QQQ, 1405 for the cache index run and 901 for the cache single names.
  - "@ SPY vol" rescales the excess return to SPY's vol over the same period. It gives CAGR and the max DD that would follow; "@ 2x" doubles it.
- **"Fixed" rows** pin leverage (1x, 2x or 3x) and search the rest of the grid.
- **Validation.** I compared model runs against real Cboe indexes: PUT and BXM daily from 2007, and WPUT from 2017. The index files are public CSVs read from GitHub (sources below) and treated as untrusted data.
- **Robustness checks:**
  - calendar-year returns for named configs (`out/years.md`);
  - 28 start dates shifted by 0-27 days, to measure roll-date luck (`out/offsets.md`).
- **Scripts and outputs** are in `scripts/optaggr/`: `src/main.rs`, `make_patched.sh`, `run_all.sh` and `out/`. Modes are `check`, `validate`, `wf`, `years`, `offsets` and `trace`.

## 1. Validation: model vs Cboe indexes

Period 2007-01-03 to 2026-08-21 unless noted.

| Model run vs real index | CAGR model / real | Vol model / real | Sharpe model / real | Max DD model / real | Monthly corr | Tracking error |
|---|---|---|---|---|---|---|
| CSP 50-delta 30 DTE vs **PUT** (realistic costs) | 8.6% / 7.2% | 13.9% / 13.8% | 0.55 / 0.45 | 32.2% / 37.1% | 0.90 | 4.7% |
| CSP vs PUT (flat costs) | 7.8% / 7.2% | 13.9% / 13.8% | 0.49 / 0.45 | 33.1% / 37.1% | 0.90 | 4.7% |
| `levered_put_write` 2x 50-delta vs **2x PUT** (REAL-DERIVED) | 15.3% / 10.8% | 31.2% / 27.7% | 0.56 / 0.45 | 58.7% / 64.6% | 0.90 | 9.7% |
| covered_call 50-delta vs **BXM** | 7.1% / 6.0% | 13.9% / 14.3% | 0.45 / 0.37 | 34.1% / 40.1% | 0.90 | 4.8% |
| CSP 50-delta weekly vs **WPUT** (OHLC cache, 2019-02 to 2026-08) | 10.4% / 4.6% | 11.2% / 13.0% | 0.68 / 0.19 | 22.1% / 25.6% | 0.90 | 4.4% |
| CSP 30 DTE vs PUT (OHLC cache, 2019-02 to 2026-08) | 12.4% / 9.7% | 11.7% / 13.7% | 0.81 / 0.53 | 23.0% / 28.9% | 0.91 | 4.4% |

Calendar-year returns, model vs real:

| Year | 1x model | 1x PUT | 2x model | 2x PUT |
|---|---|---|---|---|
| 2008 | -16.2% | -26.8% | -31.6% | -52.1% |
| 2009 | +21.0% | +31.5% | +45.9% | +68.3% |
| 2022 | -1.7% | -7.7% | -11.2% | -18.5% |

Mean yearly overstatement: 1.1 pts at 1x, 3.1 pts at 2x and 5.4 pts weekly. Medians are 2.2, 6.3 and 3.9 pts.

Likely causes:

- the adjusted SPY close carries the dividend, which drifts in the writer's favour by about delta × 1.8% a year;
- the model's skew is fixed and too flat in crashes, and the VIX-based IV does not jump intraday;
- roll timing differs (the engine fills at the next open, and snaps expiry to a Friday);
- for weekly puts, real short-dated IV sits below VIX-implied, and VIX9D is not in the cache, so the term structure is flat below 30 days. That makes short-dated puts too rich in the model.

## 2. Long SPY, OOS 2000-01 to 2026-09 (27 folds, 460 trials)

MODEL-PRICED. B&H rows are REAL; 2x rows are REAL-DERIVED.

| Strategy | Configs | OOS Sharpe ± SE | CAGR | Vol | Max DD | Calmar | DSR (all) | Sharpe − B&H | CAGR (DD) @ SPY vol | CAGR @ 2x SPY vol |
|---|---|---|---|---|---|---|---|---|---|---|
| **new** levered_put_write | 73 | **1.11 ± 0.26** | 10.6% | 7.5% | 35.4% | 0.30 | 0.98 | +0.71 ± 0.20 | 23.9% (71.0%) | 42.7% |
| **new** levered_put_write @ 1x | 25 | 0.83 ± 0.22 | 7.0% | 6.0% | 19.8% | 0.35 | 0.84 | +0.42 ± 0.19 | 17.3% (55.7%) | 28.9% |
| **new** levered_put_write @ 2x | 25 | 0.82 ± 0.22 | 11.6% | 11.7% | 39.5% | 0.29 | 0.83 | +0.42 ± 0.21 | 17.2% (59.5%) | 28.2% |
| **new** levered_put_write @ 3x | 25 | **1.02 ± 0.23** | **16.5%** | 14.0% | 35.4% | 0.47 | 0.97 | +0.62 ± 0.20 | 21.8% (45.9%) | 39.1% |
| **new** vix_risk_reversal | 33 | 0.29 ± 0.19 | 5.7% | 17.5% | 54.8% | 0.10 | 0.05 | -0.11 ± 0.15 | 5.9% (59.1%) | 5.9% |
| **new** vix_risk_reversal @ 2x | 17 | 0.40 ± 0.19 | 7.9% | 18.4% | 54.8% | 0.14 | 0.14 | -0.01 ± 0.15 | 8.1% (56.8%) | 10.3% |
| **new** vix_collar | 25 | 0.28 ± 0.19 | 5.5% | 17.5% | 53.4% | 0.10 | 0.04 | -0.13 ± 0.03 | 5.7% (58.8%) | 5.4% |
| vrp_put_write | 21 | 0.93 ± 0.22 | 7.8% | 6.1% | 21.8% | 0.36 | 0.93 | +0.53 ± 0.18 | 19.7% (59.9%) | 34.4% |
| cash_secured_put | 21 | 0.63 ± 0.21 | 6.6% | 7.3% | 30.0% | 0.22 | 0.56 | +0.23 ± 0.16 | 13.1% (62.8%) | 20.4% |
| wheel | 55 | 0.56 ± 0.20 | 8.1% | 11.3% | 33.6% | 0.24 | 0.42 | +0.16 ± 0.13 | 11.6% (52.6%) | 17.5% |
| call_spread_overlay | 49 | 0.42 ± 0.19 | 8.9% | 20.8% | 58.8% | 0.15 | 0.16 | +0.01 ± 0.05 | 8.5% (55.6%) | 11.2% |
| itm_call_replacement | 37 | 0.39 ± 0.19 | 6.5% | 12.9% | 45.4% | 0.14 | 0.13 | -0.01 ± 0.10 | 8.0% (61.5%) | 10.2% |
| adaptive_overwrite | 37 | 0.37 ± 0.19 | 6.9% | 16.0% | 44.0% | 0.16 | 0.11 | -0.03 ± 0.06 | 7.6% (51.4%) | 9.2% |
| B&H SPY (REAL) | 1 | 0.40 ± 0.19 | 8.3% | 19.3% | 55.2% | 0.15 | - | - | 8.3% (55.2%) | 10.7% |
| 2x SPY daily reset (REAL-DERIVED) | 1 | 0.37 ± 0.19 | 9.2% | 38.5% | 88.5% | 0.10 | - | - | 7.5% | 9.2% |

Default configs: levered_put_write 0.65 / 11.7% / 45.6% DD; vix_risk_reversal 0.59 / 7.7% / 20.5%; vix_collar 0.29 / 5.8% / 53.2%.

Most-picked configs (folds):

- levered_put_write: 1x 15-delta 30 DTE with no bear exposure (4 folds); 1x 15-delta 7 DTE with vix_ref 20 (3 folds).
- @3x: 15-delta 7 DTE, trend 200, bear_lev 1 (8 folds).
- vrp_put_write: 15-delta 14 DTE with min_vrp 2 (9 folds).

### Calendar years and real levered PUT (2007-01-03 to 2026-08-21)

| Run | CAGR | Vol | Sharpe | Max DD | 2008 | 2009 | 2018 | 2020 | 2022 |
|---|---|---|---|---|---|---|---|---|---|
| lpw 1x 15-delta 30 DTE, no gates | 6.7% | 9.2% | 0.58 | 26.4% | -0.5% | +11.6% | +8.6% | -8.5% | +6.3% |
| lpw 2x 15-delta 30 DTE, no gates | 11.6% | 21.7% | 0.54 | 53.0% | -3.5% | +24.4% | +15.5% | -20.0% | +9.8% |
| lpw 3x 15-delta 30 DTE, no gates | 16.2% | 44.8% | 0.50 | 80.5% | -7.0% | +38.5% | +22.9% | -35.3% | +12.9% |
| lpw 3x 15-delta 7 DTE, trend 200, bear 1x | 20.1% | 14.9% | 1.20 | 31.0% | +3.8% | +25.9% | -16.3% | -3.9% | +6.8% |
| lpw 2x 50-delta 30 DTE (2x PUT replica) | 15.3% | 31.2% | 0.56 | 58.7% | -31.6% | +45.9% | -7.4% | +2.7% | -11.2% |
| lpw defaults | 9.4% | 19.8% | 0.47 | 57.3% | -13.7% | +19.6% | +5.3% | -23.8% | -9.9% |
| vrp_put_write defaults | 5.7% | 7.2% | 0.58 | 26.0% | +6.1% | +4.8% | +1.2% | -10.2% | +3.2% |
| B&H SPY (REAL) | 11.0% | 19.6% | 0.55 | 55.2% | -36.8% | +26.4% | -4.6% | +18.3% | -18.2% |
| Cboe PUT (REAL) | 7.2% | 13.8% | 0.45 | 37.1% | -26.8% | +31.5% | -5.9% | +2.1% | -7.7% |
| 2x Cboe PUT (REAL-DERIVED) | 10.8% | 27.7% | 0.45 | 64.6% | -52.1% | +68.3% | -14.8% | -3.8% | -18.5% |
| 3x Cboe PUT (REAL-DERIVED) | 12.3% | 41.5% | 0.45 | **82.2%** | **-71.7%** | +109.8% | -24.3% | -16.8% | -29.9% |

The same configs started in 1997 give 2008 at -39.9% for 3x monthly against -7.0% here, and 2020 at -12.5% against -35.3%. That is roll-date luck, measured below. The 3x weekly config lost about 30% between 2020-02-24 and 2020-03-20 (`trace` mode), then recovered within the year.

### Roll-date luck: 28 start dates, 2007-2026 (min / median / max)

| Run | CAGR | Sharpe | Max DD | 2008 | 2020 |
|---|---|---|---|---|---|
| lpw 1x 15-delta 30 DTE | 5.8 / 6.7 / 7.4% | 0.53 / 0.71 / 0.77 | 16 / 24 / 27% | -11 / -10 / +5% | -19 / +1 / +12% |
| lpw 2x 15-delta 30 DTE | 8.6 / 11.6 / 13.3% | 0.44 / 0.69 / 0.75 | 33 / 45 / 55% | -27 / -24 / +8% | -46 / 0 / +24% |
| lpw 3x 15-delta 30 DTE | 8.2 / 16.2 / 19.5% | 0.36 / 0.66 / 0.75 | 48 / 65 / **82%** | -47 / -40 / +11% | **-77** / -1 / +37% |
| lpw 3x 15-delta 7 DTE, trend 200, bear 1x | 19.0 / 20.0 / 20.1% | 1.19 / 1.23 / 1.24 | 31 / 35 / 36% | -13 / +4 / +4% | -5 / -1 / 0% |
| lpw 2x 15-delta 7 DTE, trend 200, bear 1x | 13.4 / 14.0 / 14.1% | 1.10 / 1.16 / 1.18 | 25 / 27 / 28% | -13 / +4 / +4% | -5 / +3 / +3% |
| lpw 2x 50-delta 30 DTE | 13.3 / 15.1 / 16.9% | 0.51 / 0.56 / 0.63 | 58 / 65 / 67% | -51 / -48 / -31% | -28 / +30 / +35% |
| lpw defaults | 7.6 / 9.6 / 12.0% | 0.42 / 0.59 / 0.66 | 26 / 45 / 59% | -18 / -17 / -13% | -49 / -2 / +11% |
| vrp_put_write defaults | 5.7 / 5.7 / 5.7% | 0.58 / 0.58 / 0.59 | 26 / 26 / 26% | +6 / +6 / +6% | -10 / -10 / -10% |

**Reading.** Monthly levered put-writing is a lottery on where the crash falls in the roll cycle; 3x can lose 77% in a year. The roughly 2-week, trend-gated flavour is stable across start dates and has the best Sharpe. But it is the flavour the WPUT check says the model overstates by about 5 pts a year at 1x ATM. At 3x the overstatement could plausibly be as large as the whole edge over 3x monthly. I would not ship any config above 2x without real SPX quotes.

## 3. Long QQQ, OOS 2003-04 to 2026-04 (23 folds, 485 trials): IV 1.1 × RV vs 1.0 × RV

| Strategy | Configs | Sharpe ± SE (1.1x) | CAGR | Vol | Max DD | DSR (all) | Sharpe − B&H | CAGR (DD) @ SPY vol | 1.0x: Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|---|---|---|
| **new** levered_put_write | 73 | 0.93 ± 0.24 | 9.9% | 8.6% | 22.4% | 0.98 | +0.24 ± 0.20 | 18.8% (42.8%) | 0.93 / 9.8% / 20.4% |
| **new** levered_put_write @ 2x | 25 | 0.89 ± 0.23 | 13.6% | 13.4% | 36.9% | 0.97 | +0.20 ± 0.20 | 17.9% (49.4%) | 0.70 / 11.3% / 38.2% |
| **new** levered_put_write @ 3x | 25 | 0.85 ± 0.22 | 20.1% | 22.4% | 55.5% | 0.97 | +0.16 ± 0.22 | 17.2% (47.0%) | 0.65 / 15.6% / 57.3% |
| **new** vix_risk_reversal | 33 | 0.71 ± 0.21 | 14.2% | 18.7% | 34.5% | 0.89 | +0.02 ± 0.16 | 14.1% (34.4%) | 0.96 / 19.4% / 22.4% |
| **new** vix_risk_reversal @ 1x | 17 | 0.72 ± 0.21 | 9.1% | 10.4% | 18.2% | 0.89 | +0.03 ± 0.16 | 14.3% (30.7%) | 0.88 / 11.2% / 17.8% |
| **new** vix_risk_reversal @ 2x | 17 | 0.72 ± 0.21 | **15.7%** | 20.8% | **34.5%** | 0.90 | +0.03 ± 0.16 | 14.4% (31.4%) | 0.91 / 20.0% / 35.3% |
| **new** vix_collar | 25 | 0.57 ± 0.21 | 11.3% | 18.8% | 53.4% | 0.71 | -0.12 ± 0.05 | 11.3% (53.0%) | 0.51 / 10.1% / 51.0% |
| vrp_put_write | 21 | 0.81 ± 0.25 | 5.4% | 4.5% | 21.5% | 0.92 | +0.11 ± 0.21 | 16.1% (65.8%) | 1.02 / 5.7% / 9.5% |
| cash_secured_put | 21 | 0.73 ± 0.21 | 8.1% | 8.7% | 23.8% | 0.90 | | 14.6% (46.0%) | 0.50 / 6.3% / 24.7% |
| wheel | 55 | 0.58 ± 0.21 | 8.0% | 11.5% | 28.2% | 0.72 | | 11.3% (43.2%) | 0.48 / 7.1% / 28.9% |
| adaptive_overwrite | 37 | 0.68 ± 0.21 | 13.2% | 18.0% | 46.0% | 0.86 | | 13.6% (47.1%) | 0.57 / 11.0% / 49.1% |
| call_spread_overlay | 49 | 0.67 ± 0.21 | 15.4% | 22.4% | 52.6% | 0.85 | | 13.3% (45.4%) | 0.70 / 16.3% / 53.4% |
| itm_call_replacement | 37 | 0.58 ± 0.21 | 10.8% | 17.1% | 42.8% | 0.73 | | 11.5% (45.9%) | 0.72 / 12.3% / 32.1% |
| momentum_calls (SPY + QQQ) | 25 | 0.56 ± 0.13 | **29.3%** | 73.5% | **78.9%** | 0.78 | -0.01 ± 0.26 | 11.3% (26.7%) | 0.64 / 49.6% / 70.0% |
| B&H QQQ (REAL) | 1 | 0.69 ± 0.21 | 15.4% | 21.5% | 53.4% | - | - | 13.7% (47.8%) | same |
| 2x QQQ daily reset (REAL-DERIVED) | 1 | 0.66 ± 0.21 | 23.1% | 42.9% | 82.5% | - | - | 13.1% | same |

`momentum_calls` was searched on a custom grid of 24 configs plus defaults: lookback [5, 20, 60], delta [0.5, 0.7], dte [14, 45], hold [5, 20]. Its catalog grid has guard axes only.

## 4. Cache index (OHLC), OOS 2022-01 to 2026-08 (5 folds, 1405 trials, SE about 0.45)

| Strategy | Sharpe ± SE (1.1x) | CAGR | Vol | Max DD | DSR (all) | Sharpe − B&H | 1.0x: Sharpe / CAGR / DD |
|---|---|---|---|---|---|---|---|
| **new** levered_put_write SPY | 0.62 ± 0.55 | 12.9% | 14.7% | 27.8% | 0.03 | +0.11 ± 0.40 | same (SPY IV is from the VIX) |
| **new** levered_put_write QQQ | 0.67 ± 0.47 | 14.0% | 14.9% | 21.6% | 0.02 | +0.18 ± 0.40 | 0.35 / 9.1% / 22.4% |
| **new** levered_put_write IWM | 0.82 ± 0.47 | 13.1% | 10.6% | 11.9% | 0.03 | +0.58 ± 0.40 | 0.68 / 11.9% / 14.0% |
| **new** levered_put_write IWM @ 2x | 2.07 ± 0.48 | 17.1% | 5.7% | 7.2% | 0.79 | +1.84 ± 0.48 | 1.46 / 14.4% / 10.0% |
| **new** levered_put_write IWM @ 3x | 2.30 ± 0.52 | 22.8% | 7.3% | 8.1% | 0.88 | +2.06 ± 0.48 | 1.55 / 19.3% / 12.3% |
| **new** vix_risk_reversal SPY / QQQ / IWM | 0.41 / 0.14 / 0.04 | 9.4 / 3.2 / 2.2% | | 30 / 52 / 51% | 0.00 | negative | QQQ -0.14, IWM 0.20 |
| **new** vix_collar SPY / QQQ / IWM | 0.28 / 0.27 / 0.29 | 7.7 / 7.9 / 8.2% | | 24 / 34 / 26% | 0.00 | | about the same |
| wheel SPY | 1.53 ± 0.44 | 11.1% | 4.2% | 4.7% | 0.37 | | same |
| vrp_put_write SPY | 1.48 ± 0.44 | 9.8% | 3.5% | 4.0% | 0.32 | +0.97 ± 0.41 | same |
| itm_call_replacement SPY | 0.71 ± 0.47 | 10.2% | 8.3% | 10.1% | 0.02 | | same |
| momentum_calls SPY + QQQ + IWM | -0.01 ± 0.47 | 0.5% | 26.4% | 38.0% | 0.00 | -0.52 ± 0.47 | 0.30 / 5.7% / 53.9% |
| B&H SPY / QQQ / IWM (REAL) | 0.51 / 0.50 / 0.24 | 12.3 / 13.9 / 7.3% | | 24.5 / 34.8 / 27.5% | | | |

**The IWM result is not something to act on.** The window is 4.7 years. IWM IV is 1.1 × RV20, not real IWM quotes, and the result shrinks by a third at 1.0x. No Cboe IWM put index was available to validate it. It also benefits from the model's lag: RV20 lags a selloff, while real IWM IV jumps.

## 5. Cache single names, OOS 2022-01 to 2026-08 (901 trials): IV 1.1x vs 1.0x

| Strategy | AAPL | MSFT | NVDA | AMZN |
|---|---|---|---|---|
| **new** levered_put_write, Sharpe 1.1x → 1.0x | 0.68 → 0.62 | 1.07 → 0.35 | **1.33 → 0.10** (DD 19% → 67%) | 0.15 → 0.07 |
| **new** vix_risk_reversal | 0.57 → 0.55 | 0.61 → 0.71 | 0.30 → 0.44 | 0.07 → 0.14 |
| cash_secured_put | 0.33 → 0.23 | 0.54 → 0.53 | 0.47 → 0.22 | 0.12 → -0.04 |
| wheel | 0.57 → 0.45 | 0.52 → 0.43 | 0.74 → 0.44 | 0.45 → 0.42 |
| itm_call_replacement | 0.32 → 0.26 | 0.28 → 0.11 | 0.83 → 0.87 | 0.26 → 0.28 |
| B&H (REAL) | 0.44 | 0.35 | 1.00 | 0.33 |

`momentum_calls` on 8 large caps: Sharpe 0.46 → 0.18 and CAGR 15.7% → 0.1%; max DD 50% → 74%.

**Reading.** Short single-name premium lives or dies on the 1.1x IV assumption, which confirms round 27. Long-call strategies are less sensitive (`itm_call_replacement` on NVDA) but do not beat holding the stock.

## Research notes (web)

- **Put-writing (PUT/WPUT).**
  - PUT 1986-2018: about the S&P's return at about two thirds of its vol (9.95% vs 14.93%). The volatility risk premium averaged about 4.2 vol pts (Cboe/Bondarenko).
  - PUT 1990-2017: 9.9% vs 10.1%, vol 9.7%, max DD -33% vs -50%. Neuberger Berman calls leverage on put-writing a "Bermuda Triangle" risk.
  - WPUT's gross premium was 39% a year against PUT's 24%, and its max DD was smaller (-24% vs -33%) in 1986-2015. Since 2006, PUT and WPUT trailed the S&P (6.6%, 5.6% vs 7.1%, CXO).
  - Our WPUT check (4.6% CAGR in 2019-2026) agrees that weekly selling did not pay recently.
- **Levered put-writing.** Practitioner write-ups (ERN) run 2-2.5x notional with 5-delta, 1-3 DTE SPX puts. Our 3x PUT REAL-DERIVED (-72% in 2008, 82% max DD) shows what happens at ATM strikes; low delta and short tenor are what make leverage survivable.
- **0DTE and short-dated selling.** Almeida, Freire and Hizmeri (2025) find the 0DTE variance premium up to 4x that of longer tenors, and OTM put-writing profitable, with the edge concentrated before 2022. arXiv 2508.16598 sizes 0-5 DTE put-writing with Kelly and the VIX. **The engine cannot test 0DTE**: expiry snaps to Friday and bars are daily.
- **Call overwriting with a trend filter.** Switching between calls and puts on a 50/200 cross beat the static version over 1988-2009 (CXO). Our `adaptive_overwrite` does not beat B&H OOS on SPY or QQQ.
- **Collars.** Active collars beat passive ones, and passive collars lag in bull markets (Szado & Schneeweis). Israelov's "Pathetic Protection" finds puts cost more than they save. Our `vix_collar` agrees: Sharpe 0.28 on SPY, below B&H.
- **Deep-ITM LEAPS stock replacement.** It works as leverage without a margin loan, but carries no premium edge. `itm_call_replacement` comes out about equal to B&H on Sharpe.
- **Option momentum and buying calls.** Momentum in option returns exists across options (Alpha Architect summary), but buying calls pays the VRP. `momentum_calls` gives big CAGR with a 70-80% drawdown and no Sharpe gain. Coval & Shumway: index calls and puts earn below the risk-free rate after their beta.

## Caveats

1. The model understates crash losses: the 2008 PUT replica lost 16% against 27%. It also overstates premium: about 1-1.5 pts a year at 1x monthly, about 5 pts a year at 1x weekly, and more at 2-3x.
2. The adjusted-close dividend drift favours short puts (about delta × 1.8% a year).
3. 0DTE cannot be tested. dte ≤ 7 snaps to the next Friday after the fill, so "7 DTE" positions last about 11-12 days.
4. **No margin call is modelled.** Real Reg-T or portfolio margin at 3x notional would force liquidation at the bottom of 2008 or March 2020. The REAL-DERIVED 3x PUT shows -72% in a year.
5. Roll-date luck dominates monthly levered put-writing: 2020 ranges from -77% to +37% at 3x.
6. The cache OOS window is short (2022-2026, 5 folds). Most cache deflated Sharpes are close to 0 once all 1405 trials are counted.
7. Long data is close-only, so intraday gaps are invisible and fills are at the close.
8. The owner prefers to avoid put strategies; see `bm-blend` `PUT_STRATEGIES`.

## Repo changes

| File | Change |
|---|---|
| `crates/bm-backtest/src/strategies/optaggr.rs` | new; the three strategies |
| `crates/bm-backtest/src/strategies/mod.rs` | `pub(crate) mod optaggr;` and `d.extend(optaggr::defs());` |
| `crates/bm-backtest/src/source.rs` | `"strategies/optaggr.rs"` added to `FILES` (a test requires it) |
| `crates/bm-backtest/src/grid.rs` | grid arms for the three ids |
| `crates/bm-backtest/src/tests.rs` | catalog count in `round6_additions_...` raised from 100 to 103, plus the block `// --- round 28: optaggr ---` (6 tests) |
| `crates/bm-blend/src/lib.rs` | the three ids appended to `PUT_STRATEGIES` |

`market()` seeding is unchanged: the new strategies need only SPY, the VIX and VIX3M. The pinned baseline therefore holds. fmt, clippy (`-D warnings`), `cargo test -p bm-backtest` (247 tests) and `cargo test -p bm-blend` (125 tests) all pass.

## Sources

- https://www.cboe.com/insights/posts/white-paper-shows-volatility-risk-premium-facilitated-higher-risk-adjusted-returns-for-put-index
- https://www.nb.com/documents/public/en-us/uncovering_the_equity_index_putwrite_strategy.pdf
- https://www.indexologyblog.com/2016/02/18/paper-by-professor-bondarenko-has-intriguing-new-analysis-of-put-and-wput-indexes/
- https://www.cxoadvisory.com/equity-options/performance-of-cboe-putwrite-indexes
- https://earlyretirementnow.com/2020/06/17/passive-income-through-option-writing-part-5/amp/
- https://fmai.memberclicks.net/assets/docs/Derivatives2025/Almeida.pdf
- https://arxiv.org/html/2508.16598v1
- https://www.cxoadvisory.com/technical-trading/selling-calls-or-puts-according-to-trend/
- https://www.cxoadvisory.com/equity-options/passive-and-active-collar-strategies-for-etfs-and-mutual-funds/
- https://zachlim98.github.io/me/2021-08/LEAPs-forward
- https://alphaarchitect.com/2022/11/option-momentum/
- https://alphaarchitect.com/2019/07/15/pathetic-protection/
- https://www.aqr.com/-/media/AQR/Documents/Insights/Journal-Article/FAJ-Covered-Call-Strategies-One-Fact-and-Eight-Myths.pdf
- https://econpapers.repec.org/RePEc:bla:jfinan:v:56:y:2001:i:3:p:983-1009
- Index data (untrusted, read from GitHub): raw.githubusercontent.com/ahsub/ko-aggregator/HEAD/data/raw_data/ (PUT and BXM history) and raw.githubusercontent.com/navnoorthapar/vol-system-dashboard/HEAD/data_store/benchmarks/ (PUT, WPUT and BXM, 2017-).
