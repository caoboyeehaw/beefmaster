The round 25 findings below come from SYNTHETIC price paths, not market data; the sections after them are the standing lab summary and name which rows use real prices. Paper trading only; nothing here is a live order path.

## Round 25 findings
- **Fresh walk-forward** (`bm-lab generate --walk-forward --fresh`, seeds 31001 to 31050, 50 paths no earlier run used; three checks written in code before the run). Median held-year Sharpe / at +10 bps / worst drawdown:
  - Shrunk pool (`wf-shrunk-5y-cap-pool-30`, round 24's best): 0.27 / 0.23 / 19%
  - Combo pool (`wf-combo-5y-cap-pool-30`, new: average rank of shrunk and all-history): 0.27 / 0.23 / 20%
  - Shrunk60 (`wf-shrunk60-5y-cap-pool-30`, new: a weaker shrink): 0.26 / 0.20 / 20%
  - Round 23's pool: 0.21 / 0.17 / 26%
  - Growth pool: 0.05 / 0.03 / 52%
  - Static survivor pool (hindsight): 0.38 / 0.31 / 28%; all rules 0.13; SPY 0.07 / 82%
- **(a)** the shrunk pool beats round 23's pool: **holds**, +0.061 Sharpe per path (95% interval +0.037 to +0.085). Round 24's pick was not just the luck of choosing the best of five.
- **(b)** every pool but growth beats all rules and SPY: **holds** (the gross round-23 pool only ties all rules at two decimals).
- **(c)** the hindsight pool still beats the best no-hindsight pool: **holds**, 0.38 against 0.27.
- On the original 50 walk-forward paths, combo and shrunk60 both score 0.23, the same as shrunk. The shrink strength barely matters.
- `handover.md` in the repo now holds a prompt and the state of the research for the next session.
- Chart: `gen_walkforward_fresh.svg` below is new; the report now has 15 charts.

## Summary
Built by fixed rules from 9 of 9 lab files plus the unseen-data file.
The real-data zoo leaderboard holds 1564 strategy x symbol rows (51 strategies); 3 pass the deflated Sharpe test.
49 of the catalog's 100 strategies have no real-data row yet.
In the real-data holdout (chosen on data through 2020, scored from 2021), 4 of 13 published blend methods beat SPY's CAGR and 5 beat its Sharpe.
0 of 8 robustness configs kept SPY's CAGR lead in every leave-out cut.
4 of 30 capped and uncapped configs kept SPY's CAGR lead in every leave-out cut.
In the SYNTHETIC crash scenarios, 70 of 84 strategies never blew up (drawdown of 75% or more in any seed).

## What worked
- **Deflated Sharpe** (real-data walk-forward, `docs/lab/zoo/leaderboard.csv`): 3 of 1564 rows pass (DSR at least 0.95; 1230 rows have the 5 full folds needed to test):
  - `wheel` on XLV (synthetic option prices): Sharpe 3.40, DSR 1.00, CAGR 8.2%; trades puts, so it stays out of the blends
  - `cash_secured_put` on TLT (synthetic option prices): Sharpe 2.66, DSR 0.98, CAGR 8.1%; trades puts, so it stays out of the blends
  - `cash_secured_put` on GLD (synthetic option prices): Sharpe 2.71, DSR 1.00, CAGR 7.0%; trades puts, so it stays out of the blends
- **Top 5 leaderboard rows without puts** (real-data walk-forward, `docs/lab/zoo/leaderboard.csv`, by rank; 0 of them pass the deflated Sharpe test). Strategy vs buy-and-hold of the same symbols:
  - #2 `low_vol_stocks` on AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX: CAGR 25.1% vs 34.1%, Sharpe 2.33 vs 1.62, max drawdown (year-end) 0.0% vs 7.5%, DSR 0.83
  - #8 `tsmom` on AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX: CAGR 26.8% vs 34.1%, Sharpe 1.71 vs 1.62, max drawdown (year-end) 5.3% vs 7.5%, DSR 0.41
  - #11 `equal_weight` on AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX: CAGR 34.1% vs 34.1%, Sharpe 1.62 vs 1.62, max drawdown (year-end) 7.5% vs 7.5%, DSR 0.34
  - #14 `faber_gtaa` on AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX: CAGR 25.4% vs 34.1%, Sharpe 1.58 vs 1.62, max drawdown (year-end) 8.2% vs 7.5%, DSR 0.27
  - #15 `risk_parity` on AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX: CAGR 31.1% vs 34.1%, Sharpe 1.57 vs 1.62, max drawdown (year-end) 5.0% vs 7.5%, DSR 0.29
- **Holdout 2021 on** (real data, `docs/lab/study/holdout_configs.csv`): 4 of 13 published methods beat SPY's CAGR, 5 beat its Sharpe. SPY's total return over 2021-2026 was 112.0% (compounded from `docs/lab/study/holdout_years.csv`, last year possibly partial).
  - `zoo:top_cagr`: CAGR 34.0%, Sharpe 0.84, max drawdown (year-end) 20.2%, total 465.8%; beat SPY on CAGR yes, on Sharpe yes
  - `zoo:concentrated`: CAGR 27.7%, Sharpe 0.57, max drawdown (year-end) 30.9%, total 325.5%; beat SPY on CAGR yes, on Sharpe no
  - `proof:aggressive_stock_only`: CAGR 23.7%, Sharpe 0.59, max drawdown (year-end) 21.2%, total 252.9%; beat SPY on CAGR yes, on Sharpe no
  - `study:family_cagr`: CAGR 18.0%, Sharpe 0.86, max drawdown (year-end) 18.1%, total 167.0%; beat SPY on CAGR yes, on Sharpe yes
- **The pre-declared 2020 choices** (`docs/lab/study/holdout_configs.csv`, column `chosen_by`), scored from 2021:
  - `zoo:top_cagr:top5:lb3`: CAGR 26.5%, Sharpe 0.74, max drawdown (year-end) 26.0%, total 301.9%; beat SPY on CAGR yes, on Sharpe no (chosen by: Best 2008-2020 CAGR / Aggressive: best 2008-2020 CAGR with Sharpe at least SPY's)
  - `proof:balanced:top10:lb3`: CAGR 6.0%, Sharpe 0.63, max drawdown (year-end) 8.5%, total 41.0%; beat SPY on CAGR no, on Sharpe no (chosen by: Best 2008-2020 Sharpe)
- **Leave-out survivors, capped and uncapped** (real-data holdout reruns with names taken out, `docs/lab/study/caps_leaveout.csv`): 4 of 30 configs beat SPY's CAGR in every cut: `cap1:zoo:concentrated` (5 of 5 cuts), `cap2:zoo:concentrated` (5 of 5 cuts), `cap1:proof:aggressive` (5 of 5 cuts), `cap2:proof:aggressive` (5 of 5 cuts).
- **No blow-ups** (SYNTHETIC crash scenarios, not market data; `docs/lab/stress/stress.csv`): 70 of 84 strategies had zero blow-up seeds across all 6 scenarios: `equal_weight`, `sixty_forty`, `permanent_portfolio`, `faber_gtaa`, `dual_momentum`, `risk_parity`, `vol_target`, `golden_cross`, `macd`, `donchian`, `tsmom`, `sector_rotation`, `rsi2`, `bollinger`, `turn_of_month`, `sell_in_may`, `ibs_reversion`, `double_sevens`, `keltner_breakout`, `kama_trend`, `trend_ensemble`, `vix_term_structure`, `vix_spike_reversion`, `vrp_timing`, `xs_momentum`, `high52_momentum`, `low_vol_stocks`, `sector_momentum_crash`, `accel_momentum`, `covered_call`, `momentum_overwrite`, `trend_call_overlay`, `call_debit_spread`, `pmcc`, `calendar_spread`, `leaps_trend_call`, `high52_breakout_atr`, `lev_tsmom_vol`, `drawdown_floor_trend`, `atr_trail_reentry` and 30 more.
- **Blend templates with no blow-ups** (SYNTHETIC, `docs/lab/stress/stress_blends.csv`): 23 of 26 templates: `call-overwriter`, `momentum-basket`, `risk-balanced-momentum`, `three-state-market-regime`, `credit-confirmed-trend`, `family-balanced-aggressive`, `capped-family-balanced`, `core-and-satellite-60-40`, `guarded-aggressive`, `guarded-core-and-satellite-60-40`, `crash-aware-leverage`, `crash-aware-core-and-satellite-60-40`, `crash-aware-capped`, `generated-survivors-core-and-satellite-60-40`, `slow-family-balanced-aggressive`, `slow-generated-survivors-core-and-satellite`, `survivor-pool-top-30-equal-weight`, `survivor-pool-with-spy-core-40-60`, `survivor-pool-idle-cash-in-spy-trend-top-30`, `levered-survivor-pool-braked`, `survivor-pool-with-covered-call-core-40-60`, `survivor-pool-concentrated-top-30-cap-2x`, `survivor-breadth-timed-spy-top-30`. All blends: 35 of 38 with none.
- **Crash guard** (SYNTHETIC, `docs/lab/stress/stress_guard.csv`): blow-up seeds across the 9 guarded strategies: guard 0 222 of 540, guard 1 21 of 540, guard 2 10 of 540, guard 3 38 of 540, guard 4 29 of 540. Fewest at guard 2 (10 against 222 unguarded).
- **Unseen data** (SYNTHETIC, `docs/lab/stress/unseen.csv`): 1908 rows; columns: data, set, scenario, paired_with, row, kind, family, leveraged, seeds, ret_median, ret_worst, max_dd_median, max_dd_worst, time_in_market, crash_ret_median, cut_before_trough, exposed_seeds, blowup_seeds, error.
- **Generated rules** (SYNTHETIC scenarios, `docs/lab/generated/generated.csv`): 7179 of 7228 rules had no blow-up on the screening paths; 50 survivors (no blow-up, out-of-sample Sharpe above SPY's). Best of 12 survivor blends (`docs/lab/generated/blends.csv`): `gen-family` OOS Sharpe 0.80, CAGR 13.2%, worst DD -31.3%, 0 blow-ups; vs `hold-spy` OOS Sharpe 0.41, CAGR 4.6%, worst DD -69.1%, 0 blow-ups; `hold-qqq` OOS Sharpe 0.42, CAGR 5.6%, worst DD -70.6%, 0 blow-ups; `gen_4957` OOS Sharpe 0.75, CAGR 12.2%, worst DD -45.8%, 0 blow-ups; `crash-aware-core-and-satellite-60-40` OOS Sharpe 0.36, CAGR 7.6%, worst DD -33.6%, 0 blow-ups.

## What didn't
- **Deflated Sharpe** (`docs/lab/zoo/leaderboard.csv`): 1561 of 1564 rows do not pass (marked `luck?`: DSR below 0.95 or too few folds).
- **Not yet run on real data**: 49 of 100 catalog strategies (`bm_backtest::catalog()`) have no row in `docs/lab/zoo/leaderboard.csv`: `buy_hold`, `lev_seasonal`, `sector_momentum_crash`, `accel_momentum`, `iv_rank_covered_call`, `momentum_overwrite`, `trend_call_overlay`, `daily_momentum`, `daily_reversal`, `breakout_runner`, `gap_go`, `levered_trend`, `lev_rotation`, `lev_dual_momentum`, `high52_breakout_atr`, `lev_dip_buyer`, `lev_tsmom_vol`, `drawdown_floor_trend`, `atr_trail_reentry`, `multi_tsmom_vol`, `vol_scaled_momentum`, `chandelier_breakout`, `itm_call_replacement`, `adaptive_overwrite`, `call_spread_overlay`, `vol_regime_leverage`, `bond_trend_rotation`, `gold_commodity_trend`, `diversified_dual_momentum`, `defensive_sector_rotation`, `intl_em_momentum`, `managed_futures_trend`, `credit_curve_switch`, `value_dividend_trend`, `nontech_covered_calls`, `vaa_breadth`, `lev_sector_momentum`, `lev_trend_atr`, `lev_dip_contango`, `lev_dual_speed` and 9 more.
- **Holdout** (`docs/lab/study/holdout_configs.csv`): 6 of 13 published methods beat SPY on neither CAGR nor Sharpe after 2020: `zoo:top_sharpe`, `zoo:corr_greedy`, `zoo:inverse_vol`, `zoo:risk_parity`, `zoo:momentum_tilt`, `proof:aggressive`. 8 of 13 lost SPY's Sharpe.
- **Leave-out, robustness** (`docs/lab/study/robust_leaveout.csv`): 8 of 8 configs lost SPY's CAGR lead in at least one cut (fewest cuts beaten first):
  - `zoo:all_eligible`: 0 of 28 cuts (lost the lead: as run / without top 1 (MU) / without top 2 (MU; MSTR) / and 25 more)
  - `proof:aggressive`: 3 of 12 cuts (lost the lead: as run / without top 1 (MSTR) / without top 2 (MSTR; NVDA) / and 6 more)
  - `study:family_cagr:top2:lb3`: 11 of 16 cuts (lost the lead: without top 1 (NVDA) / without top 2 (NVDA; MU) / without top 3 (NVDA; MU; AMD) / and 2 more)
  - `zoo:top_cagr:top5:lb3`: 10 of 13 cuts (lost the lead: without top 2 (MU; NVDA) / without top 3 (MU; NVDA; MSFT) / without NVDA)
  - `proof:aggressive_stock_only`: 8 of 10 cuts (lost the lead: without top 2 (MSTR; MU) / without top 3 (MSTR; MU; NVDA))
  - `zoo:concentrated`: 11 of 13 cuts (lost the lead: without top 2 (MSTR; MU) / without top 3 (MSTR; MU; NVDA))
  - `study:family_cagr`: 14 of 16 cuts (lost the lead: without top 2 (MU; NVDA) / without top 3 (MU; NVDA; AMD))
  - `zoo:top_cagr`: 15 of 16 cuts (lost the lead: without top 3 (VRTX; MSFT; MU))
- **Leave-out, capped and uncapped** (`docs/lab/study/caps_leaveout.csv`): 26 of 30 configs lost SPY's CAGR lead in at least one cut (fewest cuts beaten first):
  - `cap1:study:family_cagr`: 0 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA / and 2 more)
  - `cap1:study:family_cagr:top2:lb3`: 0 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA / and 2 more)
  - `zoo:momentum_tilt:top10:lb3`: 0 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA / and 2 more)
  - `cap1:zoo:momentum_tilt:top10:lb3`: 0 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA / and 2 more)
  - `cap2:zoo:momentum_tilt:top10:lb3`: 0 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA / and 2 more)
  - `cap2:study:family_cagr:top2:lb3`: 1 of 5 cuts (lost the lead: no MU / no MU; NVDA / no top 3 (NVDA; MU; AMD) / and 1 more)
  - `cap1:study:family_cagr:top2:lb8`: 1 of 5 cuts (lost the lead: no MU / no MU; NVDA / no top 3 (NVDA; AMD; MU) / and 1 more)
  - `cap2:study:family_cagr:top2:lb8`: 1 of 5 cuts (lost the lead: no MU / no MU; NVDA / no top 3 (NVDA; AMD; MU) / and 1 more)
  - `proof:aggressive`: 2 of 5 cuts (lost the lead: as run / no MU / no MU; NVDA)
  - `study:family_cagr:top2:lb3`: 2 of 5 cuts (lost the lead: no MU; NVDA / no top 3 (NVDA; MU; AMD) / no semiconductors)
  - and 16 more
- **Concentration caps** (real-data holdout, `docs/lab/study/caps_configs.csv`): holdout CAGR changed by +0.7 points a year on average against the uncapped twin over all 198 capped configs, and by -0.8 over the 20 capped variants of the leave-out set (`docs/lab/study/caps_leaveout.csv`, cut "as run"); beat SPY's CAGR: 1 row(s) per symbol 39 of 99, 2 row(s) per symbol 43 of 99.
- **Blow-ups** (SYNTHETIC, `docs/lab/stress/stress.csv`; seeds with a drawdown of 75% or more, of all seeds across the scenarios): 14 strategies:
  - `daily_momentum` 44 of 60 (steady_bull 2, slow_crash_2008 10, v_crash_2020 8, rates_2022 7, sideways_chop 7, tech_crash 10)
  - `daily_reversal` 41 of 60 (slow_crash_2008 10, v_crash_2020 9, rates_2022 8, sideways_chop 5, tech_crash 9)
  - `momentum_calls` 34 of 60 (steady_bull 5, slow_crash_2008 7, rates_2022 6, sideways_chop 9, tech_crash 7)
  - `iv_rank_covered_call` 25 of 60 (slow_crash_2008 10, v_crash_2020 2, rates_2022 7, tech_crash 6)
  - `breakout_runner` 25 of 60 (slow_crash_2008 8, v_crash_2020 2, rates_2022 2, sideways_chop 9, tech_crash 4)
  - `lev_dual_momentum` 20 of 60 (slow_crash_2008 2, v_crash_2020 8, sideways_chop 9, tech_crash 1)
  - `lev_rotation` 17 of 60 (steady_bull 1, slow_crash_2008 2, v_crash_2020 1, rates_2022 2, sideways_chop 7, tech_crash 4)
  - `gap_go` 16 of 60 (slow_crash_2008 8, v_crash_2020 3, rates_2022 1, sideways_chop 2, tech_crash 2)
  - `levered_trend` 6 of 60 (slow_crash_2008 3, tech_crash 3)
  - `lev_seasonal` 5 of 60 (slow_crash_2008 3, tech_crash 2)
  - `st_reversal` 3 of 60 (slow_crash_2008 3)
  - `pairs_ratio_reversion` 1 of 60 (slow_crash_2008 1)
  - `call_butterfly` 1 of 60 (slow_crash_2008 1)
  - `lev_dip_buyer` 1 of 60 (v_crash_2020 1)
- **Blends that blew up** (SYNTHETIC, `docs/lab/stress/stress_blends.csv`): `levered-trend-rider` (template, blow-up seeds 1), `aggressive-with-diversified-risk-off` (template, blow-up seeds 2), `slow-levered-trend-rider` (template, blow-up seeds 1).
- **Generated rules** (SYNTHETIC scenarios, `docs/lab/generated/generated.csv`): 0 of 7228 pass the deflated Sharpe test (N = 7228); the Spearman rank correlation of in-sample and out-of-sample Sharpe is 0.39, so the in-sample ranking says little. Blends below the best single survivor's OOS Sharpe (0.751): `gen-risk-off` 0.317, `gen-core-satellite` 0.302, `gen-lev2` 0.714, `gen-lev2-brake` 0.695, `gen-vol25-brake` 0.694, `gen-vol20` 0.714. No blend reaches DSR 0.95 (best `gen-top-10` 0.42).

## Charts
Drawn by `bm-lab report` from the files under Evidence (15 of 15 charts; SVG in `docs/lab/report`). Each chart's footer names its source file; synthetic ones say so on the chart.

**Research progress per round: catalog size, strategy rows tested, allocator templates (hand-maintained)**

![Research progress per round: catalog size, strategy rows tested, allocator templates (hand-maintained)](img/eeba82a2b1afe64f.svg)

**Blend methods vs SPY, growth of $1, log scale (real data, walk-forward folds)**

![Blend methods vs SPY, growth of $1, log scale (real data, walk-forward folds)](img/08842a6f9b872ee4.svg)

**2021-2026 holdout: CAGR and Sharpe per published method vs SPY (real data, walk-forward folds)**

![2021-2026 holdout: CAGR and Sharpe per published method vs SPY (real data, walk-forward folds)](img/2ee94d3e7c8697c3.svg)

**Leave-out: the 2020 return choice's holdout CAGR without its best names vs SPY (real data, walk-forward folds)**

![Leave-out: the 2020 return choice's holdout CAGR without its best names vs SPY (real data, walk-forward folds)](img/1860ad9e81ed1180.svg)

**Allocator templates: worst-scenario median drawdown and blow-ups (SYNTHETIC scenarios, not market data)**

![Allocator templates: worst-scenario median drawdown and blow-ups (SYNTHETIC scenarios, not market data)](img/d6955f25bb4dda40.svg)

**Crash guard 0-4: blow-ups and steady-bull return cost (SYNTHETIC scenarios, not market data)**

![Crash guard 0-4: blow-ups and steady-bull return cost (SYNTHETIC scenarios, not market data)](img/004f47a12edf4c91.svg)

**S99-S105: worst drawdown in-sample vs fresh seeds vs unseen shapes (SYNTHETIC scenarios, not market data)**

![S99-S105: worst drawdown in-sample vs fresh seeds vs unseen shapes (SYNTHETIC scenarios, not market data)](img/f5667531771d81ce.svg)

**Generated rules: in-sample vs out-of-sample Sharpe, and survivor blends vs SPY/QQQ (SYNTHETIC scenarios, not market data)**

![Generated rules: in-sample vs out-of-sample Sharpe, and survivor blends vs SPY/QQQ (SYNTHETIC scenarios, not market data)](img/ac6404665caccfaa.svg)

**Survivors with nudged settings, and 20-year chained-regime paths vs SPY, QQQ and templates (SYNTHETIC scenarios, not market data)**

![Survivors with nudged settings, and 20-year chained-regime paths vs SPY, QQQ and templates (SYNTHETIC scenarios, not market data)](img/e688d538e7ed8331.svg)

**Walk-forward picking from the past only vs holding every rule, SPY and QQQ (SYNTHETIC scenarios, not market data)**

![Walk-forward picking from the past only vs holding every rule, SPY and QQQ (SYNTHETIC scenarios, not market data)](img/f4337d5dc8a1d55d.svg)

**Trading costs and late execution: Sharpe of survivors, blends and templates vs SPY (SYNTHETIC scenarios, not market data)**

![Trading costs and late execution: Sharpe of survivors, blends and templates vs SPY (SYNTHETIC scenarios, not market data)](img/b7baa5752ec3ac6b.svg)

**Holdout on 12 new shapes: survivors vs 50 random rules, all rules, blends, templates and SPY (SYNTHETIC scenarios, not market data)**

![Holdout on 12 new shapes: survivors vs 50 random rules, all rules, blends, templates and SPY (SYNTHETIC scenarios, not market data)](img/b0f876ededc8b494.svg)

**Holdout pool size: equal-weight pools of the top k survivors vs k rules drawn at random, by shape group (SYNTHETIC scenarios, not market data)**

![Holdout pool size: equal-weight pools of the top k survivors vs k rules drawn at random, by shape group (SYNTHETIC scenarios, not market data)](img/f7f73832386e65fc.svg)

**Fresh sealed holdout (round 23): the three pre-registered comparisons on new seeds (SYNTHETIC scenarios, not market data)**

![Fresh sealed holdout (round 23): the three pre-registered comparisons on new seeds (SYNTHETIC scenarios, not market data)](img/2c2d3f07448ea100.svg)

**Walk-forward pools on fresh paths (round 25): the three pre-registered checks on new seeds (SYNTHETIC scenarios, not market data)**

[Walk-forward pools on fresh paths (round 25): the three pre-registered checks on new seeds (SYNTHETIC scenarios, not market data)](`` https://raw.githubusercontent.com/caoboyeehaw/beefmaster/9599d71a71131185feca52d9d8c1a93e0d38d66c/docs/lab/report/gen_walkforward_fresh.svg?sanitize=true ``)

## Evidence
Every number above comes from these files (rows counted without the header):
- `docs/lab/zoo/leaderboard.csv`: 1564 rows; real-data walk-forward (yearly out-of-sample folds; option rows use synthetic Black-Scholes prices).
- `docs/lab/study/holdout_configs.csv`: 101 rows; real-data holdout.
- `docs/lab/study/holdout_years.csv`: 19 rows; real-data holdout, yearly returns.
- `docs/lab/study/robust_leaveout.csv`: 124 rows; real-data holdout, leave-out reruns.
- `docs/lab/study/caps_leaveout.csv`: 150 rows; real-data holdout, capped leave-out reruns.
- `docs/lab/study/caps_configs.csv`: 198 rows; real-data holdout, concentration caps.
- `docs/lab/stress/stress.csv`: 600 rows; SYNTHETIC crash scenarios, generated prices.
- `docs/lab/stress/stress_blends.csv`: 228 rows; SYNTHETIC crash scenarios, blends.
- `docs/lab/stress/stress_guard.csv`: 270 rows; SYNTHETIC crash scenarios, crash guard.
- `docs/lab/stress/unseen.csv`: 1908 rows; unseen data, SYNTHETIC.
- `docs/lab/generated/generated.csv`: 7228 rows; SYNTHETIC scenarios, generated rules (optional).
- `docs/lab/generated/blends.csv`: 208 rows; SYNTHETIC scenarios, survivor blends (optional).
- `bm_backtest::catalog()` at this commit: 100 strategies.

Rerun (paper only, read-only analysis; `zoo` and `study` read earlier lab runs, `stress` generates its prices):
```bash
cargo run --release -p bm-app --bin bm-lab -- zoo
cargo run --release -p bm-app --bin bm-lab -- study
cargo run --release -p bm-app --bin bm-lab -- stress
cargo run --release -p bm-app --bin bm-lab -- generate
cargo run --release -p bm-app --bin bm-lab -- generate --blend
cargo run --release -p bm-app --bin bm-lab -- report
```

## Code
https://github.com/caoboyeehaw/beefmaster/pull/10

## Next
Drafted by fixed rules from the files (pass `--next` to replace):
- Run the 49 catalog strategies with no real-data row through the walk-forward lab and the zoo.
- Guard, resize or drop the 14 strategies that blew up in the SYNTHETIC scenarios before any of them goes in a blend.

Backtests, synthetic tests and paper results don't guarantee live returns. Paper money only.


---
_Generated by [Claude Code](https://claude.ai/code)_