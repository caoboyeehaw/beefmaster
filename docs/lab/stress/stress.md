# Stress test on SYNTHETIC crash scenarios

**Not market data.** Every price here comes from `bm-lab stress`, a seeded five-factor model (market, tech, rates, commodities, credit) shaped like past crashes. It shows how each rule reacts to a crash of a given shape, not what it would have earned. Real crashes have gaps, liquidity holes and correlation breaks this model does not have, and the shapes were chosen by hand. 10 seeds per scenario (seed 1 upward); numbers are medians across seeds unless marked worst. Default parameters, 2 bps slippage, trading from 126 bars before each scenario starts.

## Crash guard

9 strategies have an optional crash guard (`guard`, off by default; `crates/bm-backtest/src/strategies/guard.rs`): `high52_momentum`, `iv_rank_covered_call`, `daily_momentum`, `daily_reversal`, `breakout_runner`, `gap_go`, `momentum_calls`, `lev_rotation`, `lev_dual_momentum`. Each ran again at **guard 1** (market signals: to cash while an equal-weight index of its symbols is below its 200-bar SMA or ^VIX is above 35 or above ^VIX3M; scaled down while the index's 20-bar vol is above the 90th percentile of its past year), **guard 2** (also an equity drawdown stop: 25% below the peak, then 21 bars in cash), **guard 3** (scaled, never all out: exposure is the product of a vol factor, 1.5 times the index's median 20-bar vol of the past year over the vol now, capped at 1; a trend factor, 1 at or above the 200-bar SMA falling to 0.25 at 10% below it; and a VIX factor, halved above 35 and halved again above ^VIX3M) and **guard 4** (guard 1's exits, plus a fast re-entry: back in once the index closes above its 20-bar SMA with vol below its level on the exit bar and no VIX signal), through the same worlds and seeds as the default rows. The thresholds are the guard's round-number defaults, not fitted. Guard 0 was run, not copied: it reproduced the default row exactly in 540 of 540 strategy-scenario-seed runs. Two things flatter the guard here: the synthetic ^VIX is a function of the synthetic SPY's own volatility (a cleaner signal than the real one), and the model has no overnight gaps, so exits and the drawdown stop fill near the prices that triggered them. Read these as the most the guard could do, not what it will do.

**The rule for "worth it"** (fixed before the guard 3 and 4 runs, the same for every strategy and mode): take the change in log wealth of the median whole-run return against the unguarded rule; assume one run in 4 holds a crash (worth the mean change over the 4 crash scenarios) and the other 3 are calm at the costlier of the 2 calm scenarios (steady bull or sideways chop, whichever the mode hurts more). A mode pays when that expected change per run is above zero, that is when its crash gain is more than 3 times its calm cost, and it has no more blow-ups than the unguarded rule; the mode worth using is the one that pays most. One in 4: drawdowns this deep in US stocks or the Nasdaq came about five times in 40 years (1987, 2000-02, 2008, 2020, 2022), and these runs are 1.5 to 3 years long. Medians and one crash rate are crude: blow-ups are counted beside the rule, not inside it.

**Conclusions** (median of seeds unless counted)

- **Blow-ups** (runs with a drawdown of 75% or more, of 60 per strategy across the 6 scenarios), unguarded / guard 1 / 2 / 3 / 4: all 9 together 222 / 21 / 10 / 38 / 29; `high52_momentum` 0 / 0 / 0 / 0 / 0, `iv_rank_covered_call` 25 / 0 / 0 / 0 / 0, `daily_momentum` 44 / 5 / 3 / 10 / 6, `daily_reversal` 41 / 2 / 1 / 3 / 2, `breakout_runner` 25 / 4 / 1 / 2 / 6, `gap_go` 16 / 0 / 0 / 0 / 0, `momentum_calls` 34 / 4 / 1 / 9 / 7, `lev_rotation` 17 / 6 / 4 / 10 / 8, `lev_dual_momentum` 20 / 0 / 0 / 4 / 0.
- **Still blew up at guard 2**: `daily_momentum` (steady_bull 1/10, sideways_chop 1/10, tech_crash 1/10), `daily_reversal` (tech_crash 1/10), `breakout_runner` (sideways_chop 1/10), `momentum_calls` (sideways_chop 1/10), `lev_rotation` (v_crash_2020 1/10, sideways_chop 3/10).
- **Still blew up at guard 3**: `daily_momentum` (steady_bull 1/10, slow_crash_2008 1/10, sideways_chop 6/10, tech_crash 2/10), `daily_reversal` (slow_crash_2008 1/10, v_crash_2020 1/10, sideways_chop 1/10), `breakout_runner` (sideways_chop 1/10, tech_crash 1/10), `momentum_calls` (steady_bull 1/10, sideways_chop 5/10, tech_crash 3/10), `lev_rotation` (steady_bull 1/10, rates_2022 1/10, sideways_chop 6/10, tech_crash 2/10), `lev_dual_momentum` (sideways_chop 4/10).
- **Still blew up at guard 4**: `daily_momentum` (sideways_chop 4/10, tech_crash 2/10), `daily_reversal` (v_crash_2020 1/10, tech_crash 1/10), `breakout_runner` (steady_bull 1/10, sideways_chop 4/10, tech_crash 1/10), `momentum_calls` (steady_bull 1/10, sideways_chop 4/10, tech_crash 2/10), `lev_rotation` (rates_2022 1/10, sideways_chop 7/10).
- **Crash-window loss** (median across the 4 crash shapes of the median return from the crash asset's peak to its trough), unguarded / guard 1 / 2 / 3 / 4: `high52_momentum` -36% / -1% / -1% / -18% / -2%, `iv_rank_covered_call` -76% / -7% / -7% / -33% / -12%, `daily_momentum` -82% / -12% / -9% / -38% / -20%, `daily_reversal` -81% / -3% / -3% / -25% / -8%, `breakout_runner` -41% / -6% / -5% / -17% / -14%, `gap_go` -52% / +0% / +0% / -7% / -1%, `momentum_calls` -58% / -8% / -8% / -21% / -17%, `lev_rotation` -42% / -4% / -2% / -17% / -14%, `lev_dual_momentum` -38% / +1% / -1% / -20% / -0%.
- **Cost in the steady bull** (SPY +45%; whipsaw: return over the whole run), unguarded / guard 1 / 2 / 3 / 4: `high52_momentum` +53% / +25% / +25% / +44% / +26%, `iv_rank_covered_call` +71% / +34% / +35% / +58% / +38%, `daily_momentum` +61% / +9% / +16% / +9% / +11%, `daily_reversal` -1% / -16% / -11% / -0% / -18%, `breakout_runner` +43% / -2% / -6% / +16% / -5%, `gap_go` -12% / -10% / -10% / -14% / -10%, `momentum_calls` -49% / -41% / -35% / -52% / -44%, `lev_rotation` +144% / +31% / +50% / +117% / +51%, `lev_dual_momentum` +21% / +5% / +23% / +17% / +4%. Strategies that gave up more than 5 points (of 9), guard 1 / 2 / 3 / 4: 7 / 6 / 5 / 7.
- **Cost in the sideways chop** (SPY +10%; whipsaw: return over the whole run), unguarded / guard 1 / 2 / 3 / 4: `high52_momentum` +8% / -12% / -10% / -7% / -11%, `iv_rank_covered_call` -3% / -33% / -33% / -36% / -35%, `daily_momentum` -59% / -50% / -27% / -62% / -51%, `daily_reversal` -49% / -31% / -37% / -39% / -20%, `breakout_runner` -59% / -42% / -39% / -45% / -47%, `gap_go` +9% / +5% / +5% / -10% / -5%, `momentum_calls` -74% / -49% / -39% / -66% / -51%, `lev_rotation` -55% / -58% / -50% / -58% / -57%, `lev_dual_momentum` -66% / -24% / -21% / -48% / -27%. Strategies that gave up more than 5 points (of 9), guard 1 / 2 / 3 / 4: 2 / 2 / 3 / 3.
- **Where every guard mode lowered the median return by more than 5 points** (unguarded to guard 1 / 2 / 3 / 4, whole run): `high52_momentum` steady_bull +53% to +25% / +25% / +44% / +26%, `high52_momentum` sideways_chop +8% to -12% / -10% / -7% / -11%, `iv_rank_covered_call` steady_bull +71% to +34% / +35% / +58% / +38%, `iv_rank_covered_call` sideways_chop -3% to -33% / -33% / -36% / -35%, `daily_momentum` steady_bull +61% to +9% / +16% / +9% / +11%, `breakout_runner` steady_bull +43% to -2% / -6% / +16% / -5%, `breakout_runner` v_crash_2020 +60% to +18% / +53% / +3% / +36%, `momentum_calls` v_crash_2020 +30% to -11% / +4% / -9% / -9%, `lev_rotation` steady_bull +144% to +31% / +50% / +117% / +51%, `lev_dual_momentum` slow_crash_2008 +63% to +36% / +26% / +31% / +29%.
- **Under the rule** (one crash run in 4), strategies where the mode pays, guard 1 / 2 / 3 / 4: 4 / 5 / 5 / 4 of 9; where it is the best mode: 1 / 3 / 1 / 0; no mode pays: 4.
- **Mode worth using, per strategy** (by the rule above):
  - `high52_momentum`: **none** pays at one crash in 4; the closest is guard 3 (-0.07 log points a run: crash gain +0.18, calm cost 0.16, breaks even at one crash in 2.2 runs).
  - `iv_rank_covered_call`: **none** pays at one crash in 4; the closest is guard 1 (-0.11 log points a run: crash gain +0.68, calm cost 0.38, breaks even at one crash in 2.8 runs).
  - `daily_momentum`: **guard 2**: +0.12 log points a run (crash gain +1.47, calm cost 0.33, breaks even at one crash in 5.4 runs); blow-ups 44 to 3, crash-window loss -82% to -9%, steady bull +61% to +16%, sideways chop -59% to -27%. Also pays: guard 1 (+0.07), guard 3 (+0.06), guard 4 (+0.10); guard 4 within 0.02 log points of it: no real difference at this precision.
  - `daily_reversal`: **guard 3**: +0.31 log points a run (crash gain +1.25, calm cost 0.00, costs nothing in the calm runs); blow-ups 41 to 3, crash-window loss -81% to -25%, steady bull -1% to -0%, sideways chop -49% to -39%. Also pays: guard 1 (+0.19), guard 2 (+0.21), guard 4 (+0.20).
  - `breakout_runner`: **none** pays at one crash in 4; the closest is guard 3 (-0.08 log points a run: crash gain +0.31, calm cost 0.21, breaks even at one crash in 2.5 runs).
  - `gap_go`: **guard 1**: +0.14 log points a run (crash gain +0.68, calm cost 0.04, breaks even at one crash in 18.6 runs); blow-ups 16 to 0, crash-window loss -52% to +0%, steady bull -12% to -10%, sideways chop +9% to +5%. Also pays: guard 2 (+0.13), guard 3 (+0.01), guard 4 (+0.07); guard 2 within 0.02 log points of it: no real difference at this precision.
  - `momentum_calls`: **guard 2**: +0.18 log points a run (crash gain +0.71, calm cost 0.00, costs nothing in the calm runs); blow-ups 34 to 1, crash-window loss -58% to -8%, steady bull -49% to -35%, sideways chop -74% to -39%. Also pays: guard 1 (+0.16), guard 3 (+0.10), guard 4 (+0.15); guard 1 within 0.02 log points of it: no real difference at this precision.
  - `lev_rotation`: **none** pays at one crash in 4; the closest is guard 3 (-0.03 log points a run: crash gain +0.22, calm cost 0.12, breaks even at one crash in 2.9 runs).
  - `lev_dual_momentum`: **guard 2**: +0.08 log points a run (crash gain +0.32, calm cost 0.00, costs nothing in the calm runs); blow-ups 20 to 0, crash-window loss -38% to -1%, steady bull +21% to +23%, sideways chop -66% to -21%. Also pays: guard 3 (+0.06); guard 3 within 0.02 log points of it: no real difference at this precision.

**Guard modes by the rule** (log points of wealth against unguarded; crash gain = mean over the crash scenarios, calm cost = the costlier calm scenario, floored at 0; per run = (crash gain - 3 x calm cost) / 4; blow-ups of 60)

| strategy | mode | blow-ups | crash-window loss | steady_bull | sideways_chop | crash gain | calm cost | breaks even at | per run | pays |
|---|---|---|---|---|---|---|---|---|---|---|
| `high52_momentum` | off | 0 | -36% | +53% | +8% | | | | | |
|  | guard 1 | 0 | -1% | +25% | -12% | +0.17 | 0.21 | 1 in 1.8 | -0.12 | no |
|  | guard 2 | 0 | -1% | +25% | -10% | +0.17 | 0.21 | 1 in 1.8 | -0.11 | no |
|  | guard 3 | 0 | -18% | +44% | -7% | +0.18 | 0.16 | 1 in 2.2 | -0.07 | no |
|  | guard 4 | 0 | -2% | +26% | -11% | +0.17 | 0.20 | 1 in 1.9 | -0.11 | no |
| `iv_rank_covered_call` | off | 25 | -76% | +71% | -3% | | | | | |
|  | guard 1 | 0 | -7% | +34% | -33% | +0.68 | 0.38 | 1 in 2.8 | -0.11 | no |
|  | guard 2 | 0 | -7% | +35% | -33% | +0.65 | 0.37 | 1 in 2.7 | -0.12 | no |
|  | guard 3 | 0 | -33% | +58% | -36% | +0.66 | 0.42 | 1 in 2.6 | -0.15 | no |
|  | guard 4 | 0 | -12% | +38% | -35% | +0.65 | 0.41 | 1 in 2.6 | -0.15 | no |
| `daily_momentum` | off | 44 | -82% | +61% | -59% | | | | | |
|  | guard 1 | 5 | -12% | +9% | -50% | +1.45 | 0.39 | 1 in 4.7 | +0.07 | yes |
|  | **guard 2** | 3 | -9% | +16% | -27% | +1.47 | 0.33 | 1 in 5.4 | +0.12 | yes |
|  | guard 3 | 10 | -38% | +9% | -62% | +1.42 | 0.39 | 1 in 4.7 | +0.06 | yes |
|  | guard 4 | 6 | -20% | +11% | -51% | +1.53 | 0.38 | 1 in 5.1 | +0.10 | yes |
| `daily_reversal` | off | 41 | -81% | -1% | -49% | | | | | |
|  | guard 1 | 2 | -3% | -16% | -31% | +1.24 | 0.16 | 1 in 8.6 | +0.19 | yes |
|  | guard 2 | 1 | -3% | -11% | -37% | +1.14 | 0.11 | 1 in 11.7 | +0.21 | yes |
|  | **guard 3** | 3 | -25% | -0% | -39% | +1.25 | 0.00 | any rate | +0.31 | yes |
|  | guard 4 | 2 | -8% | -18% | -20% | +1.35 | 0.19 | 1 in 8.2 | +0.20 | yes |
| `breakout_runner` | off | 25 | -41% | +43% | -59% | | | | | |
|  | guard 1 | 4 | -6% | -2% | -42% | +0.35 | 0.38 | 1 in 1.9 | -0.19 | no |
|  | guard 2 | 1 | -5% | -6% | -39% | +0.35 | 0.41 | 1 in 1.8 | -0.22 | no |
|  | guard 3 | 2 | -17% | +16% | -45% | +0.31 | 0.21 | 1 in 2.5 | -0.08 | no |
|  | guard 4 | 6 | -14% | -5% | -47% | +0.37 | 0.41 | 1 in 1.9 | -0.22 | no |
| `gap_go` | off | 16 | -52% | -12% | +9% | | | | | |
|  | **guard 1** | 0 | +0% | -10% | +5% | +0.68 | 0.04 | 1 in 18.6 | +0.14 | yes |
|  | guard 2 | 0 | +0% | -10% | +5% | +0.65 | 0.04 | 1 in 18.0 | +0.13 | yes |
|  | guard 3 | 0 | -7% | -14% | -10% | +0.61 | 0.19 | 1 in 4.2 | +0.01 | yes |
|  | guard 4 | 0 | -1% | -10% | -5% | +0.69 | 0.14 | 1 in 6.1 | +0.07 | yes |
| `momentum_calls` | off | 34 | -58% | -49% | -74% | | | | | |
|  | guard 1 | 4 | -8% | -41% | -49% | +0.64 | 0.00 | any rate | +0.16 | yes |
|  | **guard 2** | 1 | -8% | -35% | -39% | +0.71 | 0.00 | any rate | +0.18 | yes |
|  | guard 3 | 9 | -21% | -52% | -66% | +0.59 | 0.07 | 1 in 9.5 | +0.10 | yes |
|  | guard 4 | 7 | -17% | -44% | -51% | +0.62 | 0.00 | any rate | +0.15 | yes |
| `lev_rotation` | off | 17 | -42% | +144% | -55% | | | | | |
|  | guard 1 | 6 | -4% | +31% | -58% | +0.12 | 0.62 | 1 in 1.2 | -0.43 | no |
|  | guard 2 | 4 | -2% | +50% | -50% | +0.05 | 0.48 | 1 in 1.1 | -0.35 | no |
|  | guard 3 | 10 | -17% | +117% | -58% | +0.22 | 0.12 | 1 in 2.9 | -0.03 | no |
|  | guard 4 | 8 | -14% | +51% | -57% | +0.13 | 0.48 | 1 in 1.3 | -0.33 | no |
| `lev_dual_momentum` | off | 20 | -38% | +21% | -66% | | | | | |
|  | guard 1 | 0 | +1% | +5% | -24% | +0.38 | 0.14 | 1 in 3.6 | -0.01 | no |
|  | **guard 2** | 0 | -1% | +23% | -21% | +0.32 | 0.00 | any rate | +0.08 | yes |
|  | guard 3 | 4 | -20% | +17% | -48% | +0.36 | 0.04 | 1 in 11.2 | +0.06 | yes |
|  | guard 4 | 0 | -0% | +4% | -27% | +0.34 | 0.15 | 1 in 3.3 | -0.03 | no |

**Blow-up seeds** (of 10; drawdown of 75% or more), unguarded / guard 1 / 2 / 3 / 4

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | total |
|---|---|---|---|---|---|---|---|
| `high52_momentum` | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 |
| `iv_rank_covered_call` | 0 / 0 / 0 / 0 / 0 | 10 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 7 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 6 / 0 / 0 / 0 / 0 | 25 / 0 / 0 / 0 / 0 |
| `daily_momentum` | 2 / 0 / 1 / 1 / 0 | 10 / 0 / 0 / 1 / 0 | 8 / 0 / 0 / 0 / 0 | 7 / 0 / 0 / 0 / 0 | 7 / 4 / 1 / 6 / 4 | 10 / 1 / 1 / 2 / 2 | 44 / 5 / 3 / 10 / 6 |
| `daily_reversal` | 0 / 0 / 0 / 0 / 0 | 10 / 0 / 0 / 1 / 0 | 9 / 1 / 0 / 1 / 1 | 8 / 0 / 0 / 0 / 0 | 5 / 0 / 0 / 1 / 0 | 9 / 1 / 1 / 0 / 1 | 41 / 2 / 1 / 3 / 2 |
| `breakout_runner` | 0 / 1 / 0 / 0 / 1 | 8 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 9 / 3 / 1 / 1 / 4 | 4 / 0 / 0 / 1 / 1 | 25 / 4 / 1 / 2 / 6 |
| `gap_go` | 0 / 0 / 0 / 0 / 0 | 8 / 0 / 0 / 0 / 0 | 3 / 0 / 0 / 0 / 0 | 1 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 16 / 0 / 0 / 0 / 0 |
| `momentum_calls` | 5 / 2 / 0 / 1 / 1 | 7 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 6 / 0 / 0 / 0 / 0 | 9 / 1 / 1 / 5 / 4 | 7 / 1 / 0 / 3 / 2 | 34 / 4 / 1 / 9 / 7 |
| `lev_rotation` | 1 / 0 / 0 / 1 / 0 | 2 / 0 / 0 / 0 / 0 | 1 / 0 / 1 / 0 / 0 | 2 / 0 / 0 / 1 / 1 | 7 / 5 / 3 / 6 / 7 | 4 / 1 / 0 / 2 / 0 | 17 / 6 / 4 / 10 / 8 |
| `lev_dual_momentum` | 0 / 0 / 0 / 0 / 0 | 2 / 0 / 0 / 0 / 0 | 8 / 0 / 0 / 0 / 0 | 0 / 0 / 0 / 0 / 0 | 9 / 0 / 0 / 4 / 0 | 1 / 0 / 0 / 0 / 0 | 20 / 0 / 0 / 4 / 0 |

**Crash-window return** (crash asset's peak to trough), unguarded / guard 1 / 2 / 3 / 4

| strategy | slow_crash_2008 | v_crash_2020 | rates_2022 | tech_crash |
|---|---|---|---|---|
| crash asset | SPY -66% | SPY -40% | SPY -36% | QQQ -44% |
| `high52_momentum` | -68% / -2% / -2% / -21% / -2% | -42% / -1% / -1% / -4% / -1% | -30% / -5% / -5% / -17% / -5% | -30% / -1% / -1% / -18% / -2% |
| `iv_rank_covered_call` | -96% / -18% / -17% / -34% / -16% | -72% / -0% / -0% / -8% / +0% | -74% / -10% / -10% / -34% / -9% | -77% / -4% / -4% / -32% / -16% |
| `daily_momentum` | -99% / -18% / -12% / -44% / -26% | -77% / +0% / +0% / -10% / +0% | -80% / -13% / -6% / -38% / -14% | -83% / -12% / -12% / -37% / -33% |
| `daily_reversal` | -96% / -5% / -5% / -23% / -11% | -80% / +0% / +0% / -5% / +0% | -81% / -2% / -2% / -26% / -13% | -76% / -4% / -4% / -26% / -5% |
| `breakout_runner` | -71% / -12% / -12% / -18% / -9% | -30% / +0% / +0% / -7% / +0% | -43% / -3% / -3% / -21% / -20% | -39% / -9% / -7% / -17% / -20% |
| `gap_go` | -79% / +0% / +0% / -6% / +2% | -56% / +0% / +0% / -6% / +0% | -35% / +1% / +1% / -8% / -2% | -48% / -0% / -0% / -8% / -12% |
| `momentum_calls` | -76% / -13% / -13% / -26% / -20% | -17% / +0% / +0% / -3% / +0% | -61% / -11% / -10% / -29% / -17% | -54% / -6% / -6% / -16% / -17% |
| `lev_rotation` | -42% / -14% / -15% / -29% / -14% | -10% / +0% / +0% / -7% / +0% | -42% / -5% / -4% / -18% / -14% | -48% / -4% / +1% / -17% / -20% |
| `lev_dual_momentum` | +7% / -9% / -9% / -24% / -11% | -75% / +0% / +0% / -9% / +0% | -37% / +1% / +1% / -20% / -1% | -39% / +1% / -1% / -20% / +1% |

**Return over the whole run**, unguarded / guard 1 / 2 / 3 / 4

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|
| hold SPY | +45% | -33% | +41% | -9% | +10% | +10% |
| `high52_momentum` | +53% / +25% / +25% / +44% / +26% | -33% / +21% / +21% / +22% / +23% | +56% / +60% / +60% / +75% / +60% | +1% / +13% / +13% / +5% / +16% | +8% / -12% / -10% / -7% / -11% | +36% / +26% / +26% / +33% / +22% |
| `iv_rank_covered_call` | +71% / +34% / +35% / +58% / +38% | -73% / +35% / +46% / +39% / +27% | +85% / +111% / +90% / +98% / +105% | -36% / +33% / +28% / +18% / +39% | -3% / -33% / -33% / -36% / -35% | -19% / -1% / -6% / +8% / -7% |
| `daily_momentum` | +61% / +9% / +16% / +9% / +11% | -97% / +6% / -13% / +5% / -8% | +89% / +114% / +69% / +150% / +138% | -70% / +8% / +5% / -8% / +44% | -59% / -50% / -27% / -62% / -51% | -75% / -33% / +16% / -41% / -30% |
| `daily_reversal` | -1% / -16% / -11% / -0% / -18% | -87% / +6% / -14% / +4% / +4% | -20% / +49% / +57% / +94% / +72% | -74% / +11% / +0% / -8% / +48% | -49% / -31% / -37% / -39% / -20% | -54% / +3% / -11% / -1% / +5% |
| `breakout_runner` | +43% / -2% / -6% / +16% / -5% | -56% / +37% / +3% / +18% / +39% | +60% / +18% / +53% / +3% / +36% | -5% / +14% / +2% / +10% / +16% | -59% / -42% / -39% / -45% / -47% | -44% / -17% / -8% / -4% / -26% |
| `gap_go` | -12% / -10% / -10% / -14% / -10% | -70% / +12% / +2% / +10% / +16% | -7% / +18% / +18% / +18% / +25% | -36% / +8% / +8% / -8% / +10% | +9% / +5% / +5% / -10% / -5% | -46% / +0% / +0% / -9% / -4% |
| `momentum_calls` | -49% / -41% / -35% / -52% / -44% | -80% / -13% / -8% / -18% / -16% | +30% / -11% / +4% / -9% / -9% | -56% / -2% / +4% / -11% / +11% | -74% / -49% / -39% / -66% / -51% | -65% / -32% / -30% / -36% / -44% |
| `lev_rotation` | +144% / +31% / +50% / +117% / +51% | +31% / +21% / +33% / +67% / +35% | +31% / +31% / +12% / +55% / +28% | +19% / +66% / +38% / +37% / +80% | -55% / -58% / -50% / -58% / -57% | -22% / -2% / -6% / +8% / -15% |
| `lev_dual_momentum` | +21% / +5% / +23% / +17% / +4% | +63% / +36% / +26% / +31% / +29% | -38% / +103% / +82% / +104% / +103% | -9% / +18% / +18% / +22% / +19% | -66% / -24% / -21% / -48% / -27% | -11% / +15% / +9% / +5% / +4% |

**Max drawdown**, unguarded / guard 1 / 2 / 3 / 4 (time in market in steady_bull in brackets)

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|
| `high52_momentum` | -19% / -17% / -17% / -19% / -16% (100% / 69% / 69% / 100% / 70%) | -69% / -15% / -15% / -25% / -16% | -43% / -15% / -15% / -15% / -14% | -34% / -14% / -14% / -23% / -15% | -29% / -25% / -25% / -31% / -28% | -34% / -15% / -15% / -20% / -16% |
| `iv_rank_covered_call` | -38% / -30% / -29% / -32% / -29% (100% / 62% / 62% / 100% / 70%) | -96% / -39% / -39% / -52% / -43% | -72% / -33% / -31% / -31% / -31% | -76% / -27% / -27% / -40% / -30% | -53% / -50% / -49% / -56% / -56% | -77% / -36% / -38% / -40% / -44% |
| `daily_momentum` | -66% / -56% / -59% / -61% / -62% (76% / 51% / 43% / 76% / 55%) | -99% / -44% / -42% / -53% / -53% | -88% / -46% / -47% / -48% / -47% | -85% / -36% / -35% / -52% / -39% | -84% / -73% / -59% / -77% / -73% | -89% / -61% / -55% / -69% / -65% |
| `daily_reversal` | -61% / -45% / -40% / -52% / -51% (37% / 22% / 20% / 37% / 24%) | -97% / -46% / -45% / -52% / -44% | -88% / -37% / -36% / -38% / -37% | -86% / -36% / -31% / -49% / -32% | -77% / -54% / -51% / -59% / -56% | -88% / -51% / -54% / -57% / -52% |
| `breakout_runner` | -51% / -46% / -43% / -51% / -48% (52% / 39% / 35% / 52% / 42%) | -87% / -46% / -44% / -52% / -48% | -56% / -46% / -38% / -52% / -48% | -62% / -35% / -33% / -37% / -36% | -77% / -63% / -55% / -69% / -67% | -73% / -57% / -44% / -60% / -66% |
| `gap_go` | -34% / -27% / -26% / -29% / -27% (8% / 5% / 5% / 8% / 6%) | -88% / -28% / -28% / -31% / -26% | -67% / -23% / -23% / -26% / -23% | -48% / -17% / -17% / -22% / -20% | -36% / -25% / -25% / -30% / -31% | -64% / -33% / -30% / -32% / -37% |
| `momentum_calls` | -72% / -59% / -54% / -64% / -64% (74% / 52% / 44% / 68% / 57%) | -87% / -46% / -39% / -53% / -53% | -62% / -54% / -46% / -52% / -52% | -78% / -45% / -36% / -48% / -46% | -80% / -65% / -60% / -75% / -73% | -78% / -58% / -57% / -52% / -67% |
| `lev_rotation` | -48% / -47% / -45% / -48% / -49% (67% / 52% / 45% / 67% / 52%) | -67% / -45% / -39% / -49% / -41% | -57% / -54% / -49% / -52% / -52% | -53% / -41% / -39% / -48% / -41% | -84% / -75% / -68% / -80% / -79% | -71% / -52% / -51% / -60% / -61% |
| `lev_dual_momentum` | -46% / -45% / -40% / -45% / -45% (81% / 52% / 48% / 81% / 52%) | -54% / -32% / -31% / -46% / -32% | -81% / -33% / -34% / -37% / -33% | -60% / -32% / -28% / -37% / -34% | -80% / -52% / -48% / -67% / -54% | -60% / -38% / -36% / -44% / -39% |

## Blends

38 allocating blends through the same worlds: the app's 26 allocator templates (`bm_blend::templates`, the list the app serves), the zoo's 10 exported blends (each published zoo construction and fold-blend proof recipe as an always-on blend of its last-year picks, `docs/lab/zoo/blends`) and 2 family-balanced sets standing in for the study's method (no daily export: the top two no-put rows by CAGR in each family of the zoo leaderboard, equal money per family with a momentum tilt of 2 inside each family, uncapped and capped; see the tilt note at the end of this section). Each runs with the app's allocating-blend engine (`bm_blend::alloc::run`); its members are its own sleeves run alone on the same world. A blend **protected** in a crash when its median crash-window loss was under half of the crash asset's; it **blew up** when a seed's drawdown reached 75%. Single stocks outside the profile table (most zoo and study picks) get the generic high-beta stock profile, so those blends are tested on stand-ins, not their names.

**Conclusions**

- **Steady bull** (SPY +44%): 7 of 38 blends beat SPY's median return; best `proof-aggressive-stock-only` (+73%), `slow-levered-trend-rider` (+64%), `proof-aggressive` (+59%); worst `zoo-corr-greedy` (+17%), `generated-survivors-core-and-satellite-60-40` (+16%), `slow-generated-survivors-core-and-satellite` (+16%). Blew up: none.
- **2008-like slow crash** (SPY -66% over the crash window, max drawdown -66%): 32 of 38 blends protected without a blow-up: `slow-generated-survivors-core-and-satellite` (+5%), `generated-survivors-core-and-satellite-60-40` (+5%), `crash-aware-core-and-satellite-60-40` (+2%), `crash-aware-capped` (+1%), `guarded-aggressive` (-0%), `crash-aware-leverage` (-0%), `guarded-core-and-satellite-60-40` (-1%), `levered-survivor-pool-braked` (-7%), `survivor-pool-top-30-equal-weight` (-7%), `credit-confirmed-trend` (-7%), `slow-family-balanced-aggressive` (-8%), `capped-family-balanced` (-12%), `family-balanced-aggressive` (-13%), `survivor-pool-concentrated-top-30-cap-2x` (-13%), `risk-balanced-momentum` (-14%), `core-and-satellite-60-40` (-14%), `momentum-basket` (-15%), `call-overwriter` (-17%), `survivor-breadth-timed-spy-top-30` (-19%), `zoo-risk-parity` (-20%), `proof-balanced` (-21%), `zoo-corr-greedy` (-21%), `survivor-pool-idle-cash-in-spy-trend-top-30` (-22%), `zoo-inverse-vol` (-23%), `zoo-top-sharpe` (-23%), `slow-levered-trend-rider` (-23%), `three-state-market-regime` (-25%), `zoo-momentum-tilt` (-25%), `aggressive-with-diversified-risk-off` (-28%), `study-family-balanced-capped` (-28%), `levered-trend-rider` (-28%), `survivor-pool-with-covered-call-core-40-60` (-32%). Blew up: none.
- **2020-like V crash** (SPY -40% over the crash window, max drawdown -40%): 20 of 38 blends protected without a blow-up: `guarded-aggressive` (+1%), `crash-aware-capped` (-2%), `crash-aware-leverage` (-3%), `levered-survivor-pool-braked` (-5%), `survivor-pool-top-30-equal-weight` (-6%), `aggressive-with-diversified-risk-off` (-6%), `survivor-pool-concentrated-top-30-cap-2x` (-9%), `survivor-breadth-timed-spy-top-30` (-9%), `generated-survivors-core-and-satellite-60-40` (-11%), `slow-generated-survivors-core-and-satellite` (-12%), `crash-aware-core-and-satellite-60-40` (-14%), `guarded-core-and-satellite-60-40` (-15%), `call-overwriter` (-17%), `zoo-risk-parity` (-17%), `zoo-top-sharpe` (-18%), `survivor-pool-with-covered-call-core-40-60` (-18%), `zoo-inverse-vol` (-18%), `proof-balanced` (-19%), `zoo-momentum-tilt` (-19%), `zoo-corr-greedy` (-19%). Blew up: none.
- **2022-like stock and bond selloff** (SPY -36% over the crash window, max drawdown -36%): 21 of 38 blends protected without a blow-up: `survivor-pool-top-30-equal-weight` (-7%), `levered-survivor-pool-braked` (-7%), `guarded-aggressive` (-10%), `crash-aware-capped` (-11%), `proof-balanced` (-11%), `zoo-top-sharpe` (-11%), `zoo-corr-greedy` (-11%), `zoo-momentum-tilt` (-12%), `guarded-core-and-satellite-60-40` (-12%), `crash-aware-leverage` (-12%), `zoo-inverse-vol` (-12%), `zoo-risk-parity` (-13%), `slow-generated-survivors-core-and-satellite` (-13%), `generated-survivors-core-and-satellite-60-40` (-13%), `survivor-pool-concentrated-top-30-cap-2x` (-13%), `survivor-breadth-timed-spy-top-30` (-15%), `crash-aware-core-and-satellite-60-40` (-15%), `survivor-pool-idle-cash-in-spy-trend-top-30` (-16%), `proof-aggressive` (-17%), `call-overwriter` (-17%), `survivor-pool-with-covered-call-core-40-60` (-18%). Blew up: none.
- **Sideways chop** (SPY +11%): 4 of 38 blends beat SPY's median return; best `zoo-concentrated` (+18%), `proof-aggressive-stock-only` (+13%), `survivor-breadth-timed-spy-top-30` (+11%); worst `slow-levered-trend-rider` (-40%), `levered-trend-rider` (-42%), `aggressive-with-diversified-risk-off` (-48%). Blew up: `levered-trend-rider` (1/10), `aggressive-with-diversified-risk-off` (2/10), `slow-levered-trend-rider` (1/10).
- **Tech-only crash** (QQQ crash; SPY +10% return, -33% max drawdown): 28 of 38 blends had a shallower median drawdown than SPY and no blow-up: `call-overwriter`, `risk-balanced-momentum`, `family-balanced-aggressive`, `capped-family-balanced`, `core-and-satellite-60-40`, `guarded-core-and-satellite-60-40`, `crash-aware-leverage`, `crash-aware-core-and-satellite-60-40`, `crash-aware-capped`, `generated-survivors-core-and-satellite-60-40`, `slow-family-balanced-aggressive`, `slow-generated-survivors-core-and-satellite`, `survivor-pool-top-30-equal-weight`, `survivor-pool-with-spy-core-40-60`, `survivor-pool-idle-cash-in-spy-trend-top-30`, `levered-survivor-pool-braked`, `survivor-pool-with-covered-call-core-40-60`, `survivor-pool-concentrated-top-30-cap-2x`, `survivor-breadth-timed-spy-top-30`, `proof-aggressive`, `proof-balanced`, `zoo-corr-greedy`, `zoo-inverse-vol`, `zoo-momentum-tilt`, `zoo-risk-parity`, `zoo-top-sharpe`, `study-family-balanced-top-2-per-family`, `study-family-balanced-capped`. Blew up: none.
- **By shape** (median across the shape's blends of their median crash-window return; full-run return where there is no crash; blew up = blends with a blow-up seed): *regime switch, leveraged risk-on* (6): steady_bull +38%, slow_crash_2008 -19%, v_crash_2020 -38%, rates_2022 -32%, sideways_chop -14% (2 blew up), tech_crash -24%; *regime switch, calls* (1): steady_bull +28%, slow_crash_2008 -17%, v_crash_2020 -17%, rates_2022 -17%, sideways_chop -22%, tech_crash -18%; *regime switch, family-balanced* (3): steady_bull +29%, slow_crash_2008 -12%, v_crash_2020 -35%, rates_2022 -25%, sideways_chop -1%, tech_crash -24%; *regime switch, diversified risk-off* (4): steady_bull +28%, slow_crash_2008 -0%, v_crash_2020 -2%, rates_2022 -12%, sideways_chop -29% (1 blew up), tech_crash -3%; *core and satellite* (5): steady_bull +19%, slow_crash_2008 +2%, v_crash_2020 -14%, rates_2022 -13%, sideways_chop -4%, tech_crash -6%; *always on, zoo picks* (10): steady_bull +23%, slow_crash_2008 -24%, v_crash_2020 -19%, rates_2022 -12%, sideways_chop +4%, tech_crash -13%; *always on, family-balanced picks* (2): steady_bull +42%, slow_crash_2008 -31%, v_crash_2020 -29%, rates_2022 -22%, sideways_chop -6%, tech_crash -24%; *always on, survivor pool* (3): steady_bull +27%, slow_crash_2008 -7%, v_crash_2020 -6%, rates_2022 -7%, sideways_chop +8%, tech_crash -8%; *always on, survivor pool plus SPY* (3): steady_bull +34%, slow_crash_2008 -32%, v_crash_2020 -21%, rates_2022 -18%, sideways_chop +6%, tech_crash -18%; *index timed by survivor breadth* (1): steady_bull +34%, slow_crash_2008 -19%, v_crash_2020 -9%, rates_2022 -15%, sideways_chop +11%, tech_crash -17%.
- **Against their own members**: a blend's median max drawdown was below the median of its members' in 157 of 228 blend-scenario cells, and below its shallowest member's in 6. Mixing helps most when the members fall at different times; members that all hold the same crash asset fall together.
- **2020-like V crash, defensive shapes**: SPY -40% over the crash window. `core-and-satellite-60-40` -24% over the crash window, -30% max drawdown, 0 blow-ups (members' median -18%; weakest members daily_momentum -77%, trend_ensemble on TQQQ (target_vol=0.00) -53%, diversified_dual_momentum -38%); `aggressive-with-diversified-risk-off` -6% over the crash window, -30% max drawdown, 0 blow-ups (members' median -18%; weakest members daily_momentum -77%, trend_ensemble on TQQQ (target_vol=0.00) -53%, levered_trend -28%); `guarded-aggressive` +1% over the crash window, -32% max drawdown, 0 blow-ups (members' median +0%; weakest members managed_futures_trend -2%, high52_momentum (guard=1.00) -1%, lev_rotation (guard=1.00) +0%); `guarded-core-and-satellite-60-40` -15% over the crash window, -21% max drawdown, 0 blow-ups (members' median -3%; weakest members diversified_dual_momentum -38%, dual_momentum -36%, vaa_breadth -21%); `crash-aware-leverage` -3% over the crash window, -13% max drawdown, 0 blow-ups (members' median -3%; weakest members lev_dual_speed -20%, beta_momentum_brake -16%, lev_trend_atr -10%); `crash-aware-core-and-satellite-60-40` -14% over the crash window, -19% max drawdown, 0 blow-ups (members' median -9%; weakest members diversified_dual_momentum -38%, dual_momentum -36%, vaa_breadth -21%); `crash-aware-capped` -2% over the crash window, -13% max drawdown, 0 blow-ups (members' median -3%; weakest members lev_dual_speed -20%, beta_momentum_brake -16%, lev_trend_atr -10%); `generated-survivors-core-and-satellite-60-40` -11% over the crash window, -13% max drawdown, 0 blow-ups (members' median -2%; weakest members diversified_dual_momentum -38%, dual_momentum -36%, vaa_breadth -21%); `slow-generated-survivors-core-and-satellite` -12% over the crash window, -14% max drawdown, 0 blow-ups (members' median -2%; weakest members diversified_dual_momentum -38%, dual_momentum -36%, vaa_breadth -21%). The leveraged regime switches: median -38%.

**Return / max drawdown, crash-window return in brackets** (median of seeds; `!` = a blow-up in some seed)

| blend | shape | sleeves | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|---|---|
| `levered-trend-rider` | regime switch, leveraged risk-on | 4 | +39% / -36% | +33% / -45% (-28%) | +34% / -47% (-39%) | -12% / -50% (-40%) | -42% / -63% ! | -18% / -56% (-35%) |
| `call-overwriter` | regime switch, calls | 3 | +28% / -19% | +12% / -26% (-17%) | +29% / -23% (-17%) | +5% / -20% (-17%) | -22% / -39% | +3% / -27% (-18%) |
| `momentum-basket` | regime switch, leveraged risk-on | 4 | +38% / -24% | +34% / -27% (-15%) | +11% / -44% (-38%) | -7% / -36% (-32%) | -16% / -43% | +12% / -37% (-21%) |
| `risk-balanced-momentum` | regime switch, leveraged risk-on | 4 | +46% / -19% | +29% / -24% (-14%) | +13% / -42% (-39%) | -5% / -30% (-25%) | -7% / -34% | +11% / -29% (-23%) |
| `three-state-market-regime` | regime switch, leveraged risk-on | 6 | +26% / -28% | +33% / -29% (-25%) | +47% / -40% (-36%) | -12% / -43% (-33%) | -8% / -34% | -3% / -46% (-32%) |
| `credit-confirmed-trend` | regime switch, leveraged risk-on | 4 | +26% / -24% | +33% / -23% (-7%) | +16% / -43% (-37%) | -2% / -36% (-28%) | -11% / -34% | +0% / -33% (-21%) |
| `family-balanced-aggressive` | regime switch, family-balanced | 11 | +28% / -18% | +26% / -21% (-13%) | +21% / -35% (-32%) | -6% / -30% (-25%) | -6% / -30% | +12% / -27% (-24%) |
| `capped-family-balanced` | regime switch, family-balanced | 11 | +49% / -17% | +29% / -23% (-12%) | +25% / -39% (-36%) | -9% / -30% (-26%) | +4% / -30% | +15% / -28% (-25%) |
| `core-and-satellite-60-40` | core and satellite | 11 | +27% / -19% | +33% / -21% (-14%) | +32% / -30% (-24%) | -1% / -28% (-23%) | -22% / -35% | -3% / -32% (-19%) |
| `aggressive-with-diversified-risk-off` | regime switch, diversified risk-off | 6 | +40% / -38% | +29% / -45% (-28%) | +101% / -30% (-6%) | +4% / -41% (-33%) | -48% / -68% ! | -8% / -48% (-27%) |
| `guarded-aggressive` | regime switch, diversified risk-off | 7 | +27% / -35% | +41% / -25% (-0%) | +61% / -32% (+1%) | +25% / -24% (-10%) | -40% / -59% | -0% / -36% (-3%) |
| `guarded-core-and-satellite-60-40` | core and satellite | 11 | +29% / -20% | +37% / -15% (-1%) | +41% / -21% (-15%) | +6% / -19% (-12%) | -18% / -34% | +12% / -20% (-7%) |
| `crash-aware-leverage` | regime switch, diversified risk-off | 10 | +19% / -18% | +25% / -17% (-0%) | +54% / -13% (-3%) | +8% / -16% (-12%) | -19% / -32% | +23% / -18% (-2%) |
| `crash-aware-core-and-satellite-60-40` | core and satellite | 12 | +19% / -10% | +29% / -10% (+2%) | +18% / -19% (-14%) | -1% / -19% (-15%) | -4% / -20% | +12% / -13% (-6%) |
| `crash-aware-capped` | regime switch, diversified risk-off | 10 | +28% / -16% | +21% / -14% (+1%) | +48% / -13% (-2%) | +9% / -16% (-11%) | -4% / -24% | +23% / -16% (-3%) |
| `generated-survivors-core-and-satellite-60-40` | core and satellite | 12 | +16% / -9% | +27% / -8% (+5%) | +14% / -13% (-11%) | -2% / -15% (-13%) | -2% / -13% | +11% / -9% (-3%) |
| `slow-levered-trend-rider` | regime switch, leveraged risk-on | 4 | +64% / -38% | +47% / -39% (-23%) | +27% / -53% (-41%) | -2% / -45% (-38%) | -40% / -62% ! | +5% / -52% (-24%) |
| `slow-family-balanced-aggressive` | regime switch, family-balanced | 11 | +29% / -19% | +41% / -20% (-8%) | +17% / -39% (-35%) | -7% / -30% (-23%) | -1% / -26% | +15% / -27% (-19%) |
| `slow-generated-survivors-core-and-satellite` | core and satellite | 12 | +16% / -9% | +28% / -8% (+5%) | +13% / -14% (-12%) | -3% / -14% (-13%) | -3% / -14% | +10% / -9% (-3%) |
| `survivor-pool-top-30-equal-weight` | always on, survivor pool | 30 | +27% / -10% | +20% / -10% (-7%) | +26% / -9% (-6%) | +14% / -10% (-7%) | +8% / -12% | +17% / -10% (-8%) |
| `survivor-pool-with-spy-core-40-60` | always on, survivor pool plus SPY | 31 | +34% / -11% | -2% / -37% (-37%) | +36% / -21% (-21%) | +4% / -20% (-19%) | +11% / -15% | +16% / -19% (-18%) |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | always on, survivor pool plus SPY | 31 | +36% / -13% | +12% / -24% (-22%) | +10% / -34% (-30%) | +8% / -20% (-16%) | -8% / -26% | +10% / -22% (-18%) |
| `levered-survivor-pool-braked` | always on, survivor pool | 27 | +26% / -10% | +19% / -9% (-7%) | +25% / -7% (-5%) | +13% / -9% (-7%) | +8% / -11% | +16% / -10% (-7%) |
| `survivor-pool-with-covered-call-core-40-60` | always on, survivor pool plus SPY | 31 | +28% / -11% | -4% / -32% (-32%) | +26% / -18% (-18%) | +3% / -19% (-18%) | +6% / -14% | +11% / -16% (-16%) |
| `survivor-pool-concentrated-top-30-cap-2x` | always on, survivor pool | 30 | +34% / -13% | +15% / -15% (-13%) | +34% / -13% (-9%) | +11% / -16% (-13%) | +6% / -16% | +19% / -16% (-15%) |
| `survivor-breadth-timed-spy-top-30` | index timed by survivor breadth | 31 | +34% / -14% | +25% / -23% (-19%) | +37% / -20% (-9%) | +12% / -18% (-15%) | +11% / -22% | +12% / -20% (-17%) |
| `proof-aggressive-stock-only` | always on, zoo picks | 5 | +73% / -20% | +12% / -49% (-41%) | +25% / -33% (-30%) | +7% / -31% (-21%) | +13% / -32% | +17% / -38% (-28%) |
| `proof-aggressive` | always on, zoo picks | 5 | +59% / -17% | +20% / -42% (-36%) | +21% / -26% (-23%) | +4% / -25% (-17%) | +0% / -32% | +13% / -29% (-22%) |
| `proof-balanced` | always on, zoo picks | 10 | +21% / -7% | -2% / -22% (-21%) | +12% / -19% (-19%) | +3% / -12% (-11%) | +6% / -9% | +7% / -13% (-11%) |
| `zoo-concentrated` | always on, zoo picks | 4 | +53% / -17% | +7% / -38% (-33%) | +19% / -28% (-24%) | -4% / -31% (-22%) | +18% / -29% | +9% / -34% (-26%) |
| `zoo-corr-greedy` | always on, zoo picks | 10 | +17% / -9% | -3% / -24% (-21%) | +13% / -20% (-19%) | +1% / -15% (-11%) | +9% / -12% | +13% / -15% (-12%) |
| `zoo-inverse-vol` | always on, zoo picks | 10 | +18% / -6% | -3% / -23% (-23%) | +12% / -18% (-18%) | +2% / -13% (-12%) | +4% / -11% | +8% / -12% (-10%) |
| `zoo-momentum-tilt` | always on, zoo picks | 10 | +25% / -10% | -5% / -26% (-25%) | +26% / -22% (-19%) | +3% / -15% (-12%) | +3% / -13% | +9% / -18% (-14%) |
| `zoo-risk-parity` | always on, zoo picks | 10 | +17% / -6% | -3% / -21% (-20%) | +9% / -17% (-17%) | +1% / -14% (-13%) | +2% / -12% | +9% / -10% (-8%) |
| `zoo-top-cagr` | always on, zoo picks | 10 | +28% / -25% | -7% / -46% (-41%) | +35% / -25% (-20%) | +2% / -35% (-32%) | -4% / -33% | -5% / -40% (-31%) |
| `zoo-top-sharpe` | always on, zoo picks | 10 | +21% / -6% | -4% / -24% (-23%) | +15% / -19% (-18%) | +2% / -13% (-11%) | +4% / -11% | +9% / -14% (-11%) |
| `study-family-balanced-top-2-per-family` | always on, family-balanced picks | 12 | +48% / -16% | +6% / -38% (-34%) | +31% / -31% (-30%) | +0% / -26% (-23%) | -8% / -28% | +5% / -29% (-24%) |
| `study-family-balanced-capped` | always on, family-balanced picks | 12 | +35% / -15% | +11% / -30% (-28%) | +34% / -30% (-28%) | +3% / -23% (-21%) | -3% / -25% | +13% / -26% (-24%) |

**Steady bull: against SPY (+44% / -15%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +39% / -36% | 4/10 ret, 0/10 DD | +52% / -36% | -16% / -82% | 0 | 4/10 |
| `call-overwriter` | +28% / -19% | 0/10 ret, 1/10 DD | +25% / -20% | -13% / -65% | 0 | 7/10 |
| `momentum-basket` | +38% / -24% | 3/10 ret, 0/10 DD | +47% / -21% | -16% / -67% | 0 | 2/10 |
| `risk-balanced-momentum` | +46% / -19% | 5/10 ret, 2/10 DD | +56% / -21% | -16% / -46% | 0 | 5/10 |
| `three-state-market-regime` | +26% / -28% | 2/10 ret, 0/10 DD | +51% / -25% | -13% / -82% | 0 | 2/10 |
| `credit-confirmed-trend` | +26% / -24% | 3/10 ret, 0/10 DD | +27% / -26% | -16% / -65% | 0 | 7/10 |
| `family-balanced-aggressive` | +28% / -18% | 2/10 ret, 1/10 DD | +35% / -21% | -9% / -70% | 0 | 8/10 |
| `capped-family-balanced` | +49% / -17% | 5/10 ret, 2/10 DD | +35% / -21% | -9% / -70% | 0 | 6/10 |
| `core-and-satellite-60-40` | +27% / -19% | 1/10 ret, 1/10 DD | +18% / -15% | -7% / -82% | 0 | 0/10 |
| `aggressive-with-diversified-risk-off` | +40% / -38% | 5/10 ret, 0/10 DD | +22% / -23% | -10% / -82% | 0 | 0/10 |
| `guarded-aggressive` | +27% / -35% | 4/10 ret, 0/10 DD | +10% / -17% | -10% / -76% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +29% / -20% | 1/10 ret, 1/10 DD | +16% / -15% | -7% / -74% | 0 | 0/10 |
| `crash-aware-leverage` | +19% / -18% | 0/10 ret, 3/10 DD | +8% / -23% | -10% / -43% | 0 | 8/10 |
| `crash-aware-core-and-satellite-60-40` | +19% / -10% | 2/10 ret, 9/10 DD | +14% / -15% | -7% / -39% | 0 | 9/10 |
| `crash-aware-capped` | +28% / -16% | 3/10 ret, 5/10 DD | +8% / -23% | -10% / -43% | 0 | 9/10 |
| `generated-survivors-core-and-satellite-60-40` | +16% / -9% | 0/10 ret, 10/10 DD | +17% / -12% | -7% / -31% | 0 | 10/10 |
| `slow-levered-trend-rider` | +64% / -38% | 5/10 ret, 0/10 DD | +43% / -35% | -16% / -89% | 0 | 3/10 |
| `slow-family-balanced-aggressive` | +29% / -19% | 2/10 ret, 1/10 DD | +38% / -21% | -9% / -70% | 0 | 9/10 |
| `slow-generated-survivors-core-and-satellite` | +16% / -9% | 0/10 ret, 10/10 DD | +17% / -12% | -7% / -31% | 0 | 10/10 |
| `survivor-pool-top-30-equal-weight` | +27% / -10% | 1/10 ret, 10/10 DD | +25% / -12% | -6% / -29% | 0 | 10/10 |
| `survivor-pool-with-spy-core-40-60` | +34% / -11% | 1/10 ret, 10/10 DD | +26% / -12% | -6% / -29% | 0 | 8/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | +36% / -13% | 2/10 ret, 7/10 DD | +24% / -12% | -6% / -29% | 0 | 2/10 |
| `levered-survivor-pool-braked` | +26% / -10% | 1/10 ret, 10/10 DD | +26% / -12% | -6% / -29% | 0 | 10/10 |
| `survivor-pool-with-covered-call-core-40-60` | +28% / -11% | 0/10 ret, 10/10 DD | +25% / -12% | -6% / -29% | 0 | 9/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +34% / -13% | 1/10 ret, 8/10 DD | +25% / -12% | -6% / -29% | 0 | 0/10 |
| `survivor-breadth-timed-spy-top-30` | +34% / -14% | 1/10 ret, 7/10 DD | +26% / -12% | -6% / -29% | 0 | 2/10 |
| `proof-aggressive-stock-only` | +73% / -20% | 8/10 ret, 4/10 DD | +28% / -30% | -22% / -68% | 0 | 10/10 |
| `proof-aggressive` | +59% / -17% | 7/10 ret, 4/10 DD | +22% / -28% | -10% / -68% | 0 | 10/10 |
| `proof-balanced` | +21% / -7% | 0/10 ret, 10/10 DD | +14% / -15% | -3% / -42% | 0 | 10/10 |
| `zoo-concentrated` | +53% / -17% | 7/10 ret, 4/10 DD | +17% / -29% | -10% / -68% | 0 | 10/10 |
| `zoo-corr-greedy` | +17% / -9% | 0/10 ret, 10/10 DD | +10% / -13% | -4% / -48% | 0 | 10/10 |
| `zoo-inverse-vol` | +18% / -6% | 0/10 ret, 10/10 DD | +16% / -12% | -3% / -42% | 0 | 10/10 |
| `zoo-momentum-tilt` | +25% / -10% | 0/10 ret, 10/10 DD | +16% / -12% | -3% / -42% | 0 | 10/10 |
| `zoo-risk-parity` | +17% / -6% | 0/10 ret, 10/10 DD | +16% / -12% | -3% / -42% | 0 | 10/10 |
| `zoo-top-cagr` | +28% / -25% | 3/10 ret, 0/10 DD | +15% / -40% | -18% / -93% | 1 | 10/10 |
| `zoo-top-sharpe` | +21% / -6% | 0/10 ret, 10/10 DD | +16% / -12% | -3% / -42% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +48% / -16% | 4/10 ret, 5/10 DD | +31% / -26% | -12% / -67% | 0 | 10/10 |
| `study-family-balanced-capped` | +35% / -15% | 3/10 ret, 6/10 DD | +30% / -24% | -12% / -67% | 0 | 10/10 |

**2008-like slow crash: against SPY (-33% / -66%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +33% / -45% | 10/10 ret, 10/10 DD | -9% / -65% | -17% / -100% | 1 | 10/10 |
| `call-overwriter` | +12% / -26% | 10/10 ret, 10/10 DD | -20% / -54% | -46% / -67% | 0 | 10/10 |
| `momentum-basket` | +34% / -27% | 10/10 ret, 10/10 DD | -17% / -57% | -17% / -96% | 1 | 10/10 |
| `risk-balanced-momentum` | +29% / -24% | 10/10 ret, 10/10 DD | -10% / -57% | -17% / -82% | 0 | 10/10 |
| `three-state-market-regime` | +33% / -29% | 10/10 ret, 10/10 DD | -14% / -58% | -17% / -100% | 1 | 10/10 |
| `credit-confirmed-trend` | +33% / -23% | 10/10 ret, 10/10 DD | -14% / -57% | -17% / -82% | 0 | 10/10 |
| `family-balanced-aggressive` | +26% / -21% | 10/10 ret, 10/10 DD | -5% / -51% | -6% / -83% | 0 | 10/10 |
| `capped-family-balanced` | +29% / -23% | 10/10 ret, 10/10 DD | -5% / -51% | -6% / -83% | 0 | 10/10 |
| `core-and-satellite-60-40` | +33% / -21% | 10/10 ret, 10/10 DD | +22% / -18% | -9% / -100% | 1 | 2/10 |
| `aggressive-with-diversified-risk-off` | +29% / -45% | 10/10 ret, 10/10 DD | +7% / -38% | -11% / -100% | 1 | 3/10 |
| `guarded-aggressive` | +41% / -25% | 10/10 ret, 10/10 DD | +26% / -20% | -11% / -66% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +37% / -15% | 10/10 ret, 10/10 DD | +25% / -18% | -9% / -66% | 0 | 9/10 |
| `crash-aware-leverage` | +25% / -17% | 10/10 ret, 10/10 DD | +32% / -22% | -9% / -50% | 0 | 9/10 |
| `crash-aware-core-and-satellite-60-40` | +29% / -10% | 10/10 ret, 10/10 DD | +28% / -18% | -9% / -50% | 0 | 10/10 |
| `crash-aware-capped` | +21% / -14% | 10/10 ret, 10/10 DD | +32% / -22% | -9% / -50% | 0 | 9/10 |
| `generated-survivors-core-and-satellite-60-40` | +27% / -8% | 10/10 ret, 10/10 DD | +27% / -13% | -7% / -41% | 0 | 10/10 |
| `slow-levered-trend-rider` | +47% / -39% | 9/10 ret, 10/10 DD | -8% / -64% | -17% / -96% | 1 | 10/10 |
| `slow-family-balanced-aggressive` | +41% / -20% | 10/10 ret, 10/10 DD | -9% / -54% | -6% / -85% | 0 | 10/10 |
| `slow-generated-survivors-core-and-satellite` | +28% / -8% | 10/10 ret, 10/10 DD | +27% / -13% | -7% / -41% | 0 | 10/10 |
| `survivor-pool-top-30-equal-weight` | +20% / -10% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -50% | 0 | 9/10 |
| `survivor-pool-with-spy-core-40-60` | -2% / -37% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -69% | 0 | 0/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | +12% / -24% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -50% | 0 | 0/10 |
| `levered-survivor-pool-braked` | +19% / -9% | 10/10 ret, 10/10 DD | +17% / -12% | -5% / -42% | 0 | 10/10 |
| `survivor-pool-with-covered-call-core-40-60` | -4% / -32% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -67% | 0 | 0/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +15% / -15% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -50% | 0 | 1/10 |
| `survivor-breadth-timed-spy-top-30` | +25% / -23% | 10/10 ret, 10/10 DD | +19% / -12% | -5% / -69% | 0 | 0/10 |
| `proof-aggressive-stock-only` | +12% / -49% | 9/10 ret, 9/10 DD | -5% / -59% | -41% / -90% | 1 | 10/10 |
| `proof-aggressive` | +20% / -42% | 9/10 ret, 10/10 DD | -4% / -57% | -13% / -87% | 0 | 10/10 |
| `proof-balanced` | -2% / -22% | 10/10 ret, 10/10 DD | -1% / -29% | -7% / -73% | 0 | 9/10 |
| `zoo-concentrated` | +7% / -38% | 9/10 ret, 10/10 DD | -0% / -53% | -13% / -90% | 1 | 10/10 |
| `zoo-corr-greedy` | -3% / -24% | 10/10 ret, 10/10 DD | -4% / -30% | -5% / -79% | 0 | 10/10 |
| `zoo-inverse-vol` | -3% / -23% | 10/10 ret, 10/10 DD | +0% / -26% | -4% / -73% | 0 | 7/10 |
| `zoo-momentum-tilt` | -5% / -26% | 10/10 ret, 10/10 DD | +0% / -26% | -4% / -73% | 0 | 3/10 |
| `zoo-risk-parity` | -3% / -21% | 10/10 ret, 10/10 DD | +0% / -26% | -4% / -73% | 0 | 9/10 |
| `zoo-top-cagr` | -7% / -46% | 9/10 ret, 10/10 DD | -9% / -58% | -21% / -91% | 1 | 10/10 |
| `zoo-top-sharpe` | -4% / -24% | 10/10 ret, 10/10 DD | +0% / -26% | -4% / -73% | 0 | 8/10 |
| `study-family-balanced-top-2-per-family` | +6% / -38% | 10/10 ret, 10/10 DD | -4% / -48% | -20% / -93% | 1 | 9/10 |
| `study-family-balanced-capped` | +11% / -30% | 10/10 ret, 10/10 DD | -3% / -46% | -15% / -90% | 0 | 10/10 |

**2020-like V crash: against SPY (+41% / -40%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +34% / -47% | 5/10 ret, 3/10 DD | +53% / -51% | -35% / -94% | 1 | 5/10 |
| `call-overwriter` | +29% / -23% | 2/10 ret, 10/10 DD | +32% / -38% | -30% / -58% | 0 | 10/10 |
| `momentum-basket` | +11% / -44% | 2/10 ret, 2/10 DD | +26% / -43% | -36% / -81% | 0 | 5/10 |
| `risk-balanced-momentum` | +13% / -42% | 2/10 ret, 5/10 DD | +40% / -42% | -35% / -65% | 0 | 5/10 |
| `three-state-market-regime` | +47% / -40% | 5/10 ret, 4/10 DD | +46% / -46% | -31% / -94% | 1 | 6/10 |
| `credit-confirmed-trend` | +16% / -43% | 3/10 ret, 5/10 DD | +32% / -41% | -32% / -65% | 0 | 4/10 |
| `family-balanced-aggressive` | +21% / -35% | 2/10 ret, 9/10 DD | +28% / -36% | -12% / -92% | 1 | 7/10 |
| `capped-family-balanced` | +25% / -39% | 3/10 ret, 7/10 DD | +28% / -36% | -12% / -92% | 1 | 6/10 |
| `core-and-satellite-60-40` | +32% / -30% | 3/10 ret, 9/10 DD | +14% / -28% | -7% / -94% | 1 | 5/10 |
| `aggressive-with-diversified-risk-off` | +101% / -30% | 7/10 ret, 8/10 DD | +30% / -29% | -9% / -94% | 1 | 4/10 |
| `guarded-aggressive` | +61% / -32% | 9/10 ret, 9/10 DD | +22% / -16% | -8% / -64% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +41% / -21% | 5/10 ret, 10/10 DD | +14% / -26% | -7% / -64% | 0 | 7/10 |
| `crash-aware-leverage` | +54% / -13% | 7/10 ret, 10/10 DD | +24% / -20% | -9% / -61% | 0 | 8/10 |
| `crash-aware-core-and-satellite-60-40` | +18% / -19% | 1/10 ret, 10/10 DD | +13% / -20% | -7% / -61% | 0 | 8/10 |
| `crash-aware-capped` | +48% / -13% | 6/10 ret, 10/10 DD | +24% / -20% | -9% / -61% | 0 | 10/10 |
| `generated-survivors-core-and-satellite-60-40` | +14% / -13% | 0/10 ret, 10/10 DD | +15% / -13% | -7% / -53% | 0 | 5/10 |
| `slow-levered-trend-rider` | +27% / -53% | 4/10 ret, 2/10 DD | +10% / -54% | -37% / -94% | 1 | 4/10 |
| `slow-family-balanced-aggressive` | +17% / -39% | 1/10 ret, 4/10 DD | +30% / -39% | -12% / -92% | 1 | 5/10 |
| `slow-generated-survivors-core-and-satellite` | +13% / -14% | 0/10 ret, 10/10 DD | +15% / -13% | -7% / -53% | 0 | 5/10 |
| `survivor-pool-top-30-equal-weight` | +26% / -9% | 1/10 ret, 10/10 DD | +25% / -11% | -5% / -43% | 0 | 10/10 |
| `survivor-pool-with-spy-core-40-60` | +36% / -21% | 2/10 ret, 10/10 DD | +26% / -11% | -5% / -46% | 0 | 0/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | +10% / -34% | 0/10 ret, 9/10 DD | +24% / -11% | -5% / -46% | 0 | 0/10 |
| `levered-survivor-pool-braked` | +25% / -7% | 1/10 ret, 10/10 DD | +23% / -10% | -5% / -37% | 0 | 10/10 |
| `survivor-pool-with-covered-call-core-40-60` | +26% / -18% | 0/10 ret, 10/10 DD | +25% / -11% | -5% / -43% | 0 | 0/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +34% / -13% | 5/10 ret, 10/10 DD | +25% / -11% | -5% / -43% | 0 | 2/10 |
| `survivor-breadth-timed-spy-top-30` | +37% / -20% | 4/10 ret, 10/10 DD | +26% / -11% | -5% / -46% | 0 | 0/10 |
| `proof-aggressive-stock-only` | +25% / -33% | 1/10 ret, 9/10 DD | +19% / -44% | -31% / -81% | 0 | 10/10 |
| `proof-aggressive` | +21% / -26% | 3/10 ret, 10/10 DD | +16% / -38% | -11% / -69% | 0 | 10/10 |
| `proof-balanced` | +12% / -19% | 0/10 ret, 10/10 DD | +8% / -27% | -10% / -56% | 0 | 10/10 |
| `zoo-concentrated` | +19% / -28% | 1/10 ret, 9/10 DD | +17% / -40% | -11% / -81% | 0 | 10/10 |
| `zoo-corr-greedy` | +13% / -20% | 0/10 ret, 10/10 DD | +7% / -29% | -4% / -71% | 0 | 10/10 |
| `zoo-inverse-vol` | +12% / -18% | 0/10 ret, 10/10 DD | +12% / -27% | -6% / -58% | 0 | 10/10 |
| `zoo-momentum-tilt` | +26% / -22% | 0/10 ret, 10/10 DD | +12% / -27% | -6% / -58% | 0 | 8/10 |
| `zoo-risk-parity` | +9% / -17% | 0/10 ret, 10/10 DD | +12% / -27% | -6% / -58% | 0 | 10/10 |
| `zoo-top-cagr` | +35% / -25% | 3/10 ret, 10/10 DD | +23% / -45% | -12% / -85% | 0 | 10/10 |
| `zoo-top-sharpe` | +15% / -19% | 0/10 ret, 10/10 DD | +12% / -27% | -6% / -58% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +31% / -31% | 3/10 ret, 10/10 DD | +27% / -39% | -12% / -81% | 0 | 10/10 |
| `study-family-balanced-capped` | +34% / -30% | 3/10 ret, 9/10 DD | +26% / -39% | -15% / -81% | 0 | 9/10 |

**2022-like stock and bond selloff: against SPY (-9% / -36%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -12% / -50% | 4/10 ret, 1/10 DD | +1% / -46% | -29% / -95% | 1 | 3/10 |
| `call-overwriter` | +5% / -20% | 9/10 ret, 10/10 DD | -7% / -36% | -31% / -56% | 0 | 10/10 |
| `momentum-basket` | -7% / -36% | 5/10 ret, 5/10 DD | -3% / -35% | -25% / -79% | 0 | 4/10 |
| `risk-balanced-momentum` | -5% / -30% | 7/10 ret, 7/10 DD | -3% / -35% | -25% / -65% | 0 | 6/10 |
| `three-state-market-regime` | -12% / -43% | 3/10 ret, 4/10 DD | -7% / -41% | -25% / -95% | 1 | 5/10 |
| `credit-confirmed-trend` | -2% / -36% | 6/10 ret, 5/10 DD | -5% / -39% | -25% / -65% | 0 | 5/10 |
| `family-balanced-aggressive` | -6% / -30% | 5/10 ret, 7/10 DD | -3% / -37% | -7% / -73% | 0 | 7/10 |
| `capped-family-balanced` | -9% / -30% | 5/10 ret, 7/10 DD | -3% / -37% | -7% / -73% | 0 | 6/10 |
| `core-and-satellite-60-40` | -1% / -28% | 5/10 ret, 8/10 DD | -8% / -26% | -7% / -95% | 1 | 4/10 |
| `aggressive-with-diversified-risk-off` | +4% / -41% | 7/10 ret, 4/10 DD | -0% / -31% | -8% / -95% | 1 | 2/10 |
| `guarded-aggressive` | +25% / -24% | 9/10 ret, 9/10 DD | +5% / -21% | -8% / -71% | 0 | 2/10 |
| `guarded-core-and-satellite-60-40` | +6% / -19% | 9/10 ret, 10/10 DD | -6% / -25% | -7% / -71% | 0 | 9/10 |
| `crash-aware-leverage` | +8% / -16% | 10/10 ret, 10/10 DD | +5% / -20% | -8% / -44% | 0 | 8/10 |
| `crash-aware-core-and-satellite-60-40` | -1% / -19% | 9/10 ret, 10/10 DD | -4% / -21% | -7% / -44% | 0 | 8/10 |
| `crash-aware-capped` | +9% / -16% | 9/10 ret, 10/10 DD | +5% / -20% | -8% / -44% | 0 | 8/10 |
| `generated-survivors-core-and-satellite-60-40` | -2% / -15% | 8/10 ret, 10/10 DD | -3% / -16% | -6% / -44% | 0 | 7/10 |
| `slow-levered-trend-rider` | -2% / -45% | 6/10 ret, 2/10 DD | -2% / -46% | -29% / -98% | 1 | 6/10 |
| `slow-family-balanced-aggressive` | -7% / -30% | 5/10 ret, 8/10 DD | -4% / -38% | -7% / -73% | 0 | 8/10 |
| `slow-generated-survivors-core-and-satellite` | -3% / -14% | 8/10 ret, 10/10 DD | -3% / -16% | -6% / -44% | 0 | 8/10 |
| `survivor-pool-top-30-equal-weight` | +14% / -10% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 8/10 |
| `survivor-pool-with-spy-core-40-60` | +4% / -20% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 0/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | +8% / -20% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 1/10 |
| `levered-survivor-pool-braked` | +13% / -9% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 7/10 |
| `survivor-pool-with-covered-call-core-40-60` | +3% / -19% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 0/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +11% / -16% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 0/10 |
| `survivor-breadth-timed-spy-top-30` | +12% / -18% | 10/10 ret, 10/10 DD | +12% / -12% | -5% / -47% | 0 | 0/10 |
| `proof-aggressive-stock-only` | +7% / -31% | 8/10 ret, 8/10 DD | +0% / -49% | -27% / -72% | 0 | 10/10 |
| `proof-aggressive` | +4% / -25% | 8/10 ret, 10/10 DD | +3% / -36% | -13% / -67% | 0 | 10/10 |
| `proof-balanced` | +3% / -12% | 9/10 ret, 10/10 DD | +2% / -19% | -5% / -49% | 0 | 10/10 |
| `zoo-concentrated` | -4% / -31% | 6/10 ret, 10/10 DD | -7% / -42% | -13% / -72% | 0 | 10/10 |
| `zoo-corr-greedy` | +1% / -15% | 9/10 ret, 10/10 DD | -1% / -22% | -4% / -62% | 0 | 10/10 |
| `zoo-inverse-vol` | +2% / -13% | 9/10 ret, 10/10 DD | +3% / -17% | -4% / -49% | 0 | 9/10 |
| `zoo-momentum-tilt` | +3% / -15% | 9/10 ret, 10/10 DD | +3% / -17% | -4% / -49% | 0 | 8/10 |
| `zoo-risk-parity` | +1% / -14% | 8/10 ret, 10/10 DD | +3% / -17% | -4% / -49% | 0 | 9/10 |
| `zoo-top-cagr` | +2% / -35% | 4/10 ret, 6/10 DD | -6% / -50% | -19% / -85% | 0 | 10/10 |
| `zoo-top-sharpe` | +2% / -13% | 9/10 ret, 10/10 DD | +3% / -17% | -4% / -49% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +0% / -26% | 9/10 ret, 10/10 DD | +1% / -33% | -12% / -72% | 0 | 10/10 |
| `study-family-balanced-capped` | +3% / -23% | 8/10 ret, 10/10 DD | +1% / -32% | -13% / -76% | 0 | 10/10 |

**Sideways chop: against SPY (+11% / -23%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -42% / -63% ! | 1/10 ret, 0/10 DD | -16% / -54% | -21% / -98% | 1 | 1/10 |
| `call-overwriter` | -22% / -39% | 0/10 ret, 0/10 DD | +1% / -26% | -19% / -75% | 0 | 0/10 |
| `momentum-basket` | -16% / -43% | 1/10 ret, 0/10 DD | +3% / -28% | -21% / -85% | 1 | 1/10 |
| `risk-balanced-momentum` | -7% / -34% | 2/10 ret, 2/10 DD | +14% / -28% | -21% / -63% | 0 | 3/10 |
| `three-state-market-regime` | -8% / -34% | 2/10 ret, 0/10 DD | -6% / -39% | -18% / -98% | 1 | 4/10 |
| `credit-confirmed-trend` | -11% / -34% | 2/10 ret, 0/10 DD | -3% / -41% | -21% / -75% | 0 | 6/10 |
| `family-balanced-aggressive` | -6% / -30% | 1/10 ret, 2/10 DD | +2% / -29% | -13% / -93% | 1 | 5/10 |
| `capped-family-balanced` | +4% / -30% | 3/10 ret, 1/10 DD | +2% / -29% | -13% / -93% | 1 | 5/10 |
| `core-and-satellite-60-40` | -22% / -35% | 0/10 ret, 0/10 DD | -5% / -22% | -8% / -98% | 1 | 0/10 |
| `aggressive-with-diversified-risk-off` | -48% / -68% ! | 0/10 ret, 0/10 DD | -13% / -35% | -13% / -98% | 1 | 0/10 |
| `guarded-aggressive` | -40% / -59% | 2/10 ret, 0/10 DD | -13% / -25% | -13% / -90% | 1 | 0/10 |
| `guarded-core-and-satellite-60-40` | -18% / -34% | 1/10 ret, 2/10 DD | -6% / -22% | -8% / -90% | 1 | 0/10 |
| `crash-aware-leverage` | -19% / -32% | 0/10 ret, 0/10 DD | -10% / -29% | -13% / -61% | 0 | 3/10 |
| `crash-aware-core-and-satellite-60-40` | -4% / -20% | 1/10 ret, 9/10 DD | -4% / -23% | -8% / -56% | 0 | 9/10 |
| `crash-aware-capped` | -4% / -24% | 1/10 ret, 2/10 DD | -10% / -29% | -13% / -61% | 0 | 7/10 |
| `generated-survivors-core-and-satellite-60-40` | -2% / -13% | 1/10 ret, 10/10 DD | -3% / -19% | -8% / -47% | 0 | 10/10 |
| `slow-levered-trend-rider` | -40% / -62% ! | 0/10 ret, 0/10 DD | -29% / -60% | -21% / -92% | 1 | 4/10 |
| `slow-family-balanced-aggressive` | -1% / -26% | 3/10 ret, 3/10 DD | +2% / -29% | -13% / -93% | 1 | 7/10 |
| `slow-generated-survivors-core-and-satellite` | -3% / -14% | 0/10 ret, 10/10 DD | -3% / -19% | -8% / -47% | 0 | 10/10 |
| `survivor-pool-top-30-equal-weight` | +8% / -12% | 3/10 ret, 10/10 DD | +7% / -14% | -7% / -48% | 0 | 10/10 |
| `survivor-pool-with-spy-core-40-60` | +11% / -15% | 5/10 ret, 10/10 DD | +7% / -14% | -7% / -48% | 0 | 4/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | -8% / -26% | 0/10 ret, 2/10 DD | +7% / -14% | -7% / -48% | 0 | 0/10 |
| `levered-survivor-pool-braked` | +8% / -11% | 3/10 ret, 10/10 DD | +7% / -14% | -7% / -48% | 0 | 9/10 |
| `survivor-pool-with-covered-call-core-40-60` | +6% / -14% | 1/10 ret, 10/10 DD | +7% / -14% | -7% / -48% | 0 | 8/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +6% / -16% | 4/10 ret, 9/10 DD | +7% / -14% | -7% / -48% | 0 | 4/10 |
| `survivor-breadth-timed-spy-top-30` | +11% / -22% | 2/10 ret, 7/10 DD | +7% / -14% | -7% / -48% | 0 | 1/10 |
| `proof-aggressive-stock-only` | +13% / -32% | 5/10 ret, 1/10 DD | -1% / -44% | -36% / -80% | 0 | 10/10 |
| `proof-aggressive` | +0% / -32% | 3/10 ret, 2/10 DD | -1% / -42% | -14% / -80% | 0 | 10/10 |
| `proof-balanced` | +6% / -9% | 3/10 ret, 10/10 DD | +3% / -24% | -4% / -46% | 0 | 10/10 |
| `zoo-concentrated` | +18% / -29% | 5/10 ret, 1/10 DD | -0% / -42% | -14% / -80% | 0 | 9/10 |
| `zoo-corr-greedy` | +9% / -12% | 3/10 ret, 10/10 DD | +2% / -23% | -7% / -62% | 0 | 10/10 |
| `zoo-inverse-vol` | +4% / -11% | 3/10 ret, 10/10 DD | +8% / -21% | -4% / -48% | 0 | 10/10 |
| `zoo-momentum-tilt` | +3% / -13% | 4/10 ret, 10/10 DD | +8% / -21% | -4% / -48% | 0 | 10/10 |
| `zoo-risk-parity` | +2% / -12% | 3/10 ret, 10/10 DD | +8% / -21% | -4% / -48% | 0 | 10/10 |
| `zoo-top-cagr` | -4% / -33% | 3/10 ret, 2/10 DD | -25% / -55% | -14% / -89% | 2 | 10/10 |
| `zoo-top-sharpe` | +4% / -11% | 4/10 ret, 10/10 DD | +8% / -21% | -4% / -48% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | -8% / -28% | 3/10 ret, 1/10 DD | -8% / -39% | -15% / -80% | 0 | 10/10 |
| `study-family-balanced-capped` | -3% / -25% | 4/10 ret, 2/10 DD | -6% / -33% | -15% / -80% | 0 | 10/10 |

**Tech-only crash: against SPY (+10% / -33%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -18% / -56% | 1/10 ret, 1/10 DD | -22% / -63% | -22% / -98% | 1 | 9/10 |
| `call-overwriter` | +3% / -27% | 4/10 ret, 7/10 DD | +1% / -38% | -32% / -53% | 0 | 10/10 |
| `momentum-basket` | +12% / -37% | 5/10 ret, 4/10 DD | +15% / -35% | -22% / -90% | 0 | 5/10 |
| `risk-balanced-momentum` | +11% / -29% | 5/10 ret, 7/10 DD | +14% / -34% | -22% / -83% | 0 | 7/10 |
| `three-state-market-regime` | -3% / -46% | 2/10 ret, 2/10 DD | -6% / -46% | -22% / -98% | 1 | 6/10 |
| `credit-confirmed-trend` | +0% / -33% | 3/10 ret, 5/10 DD | +6% / -39% | -22% / -83% | 0 | 8/10 |
| `family-balanced-aggressive` | +12% / -27% | 4/10 ret, 5/10 DD | +9% / -38% | -13% / -83% | 0 | 9/10 |
| `capped-family-balanced` | +15% / -28% | 5/10 ret, 6/10 DD | +9% / -38% | -13% / -83% | 0 | 8/10 |
| `core-and-satellite-60-40` | -3% / -32% | 1/10 ret, 6/10 DD | +4% / -21% | -8% / -98% | 1 | 3/10 |
| `aggressive-with-diversified-risk-off` | -8% / -48% | 1/10 ret, 1/10 DD | -10% / -37% | -10% / -98% | 1 | 0/10 |
| `guarded-aggressive` | -0% / -36% | 4/10 ret, 3/10 DD | +5% / -18% | -10% / -80% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +12% / -20% | 5/10 ret, 10/10 DD | +8% / -21% | -8% / -80% | 0 | 4/10 |
| `crash-aware-leverage` | +23% / -18% | 6/10 ret, 10/10 DD | +9% / -21% | -9% / -52% | 0 | 10/10 |
| `crash-aware-core-and-satellite-60-40` | +12% / -13% | 6/10 ret, 10/10 DD | +7% / -20% | -8% / -52% | 0 | 10/10 |
| `crash-aware-capped` | +23% / -16% | 7/10 ret, 10/10 DD | +9% / -21% | -9% / -52% | 0 | 9/10 |
| `generated-survivors-core-and-satellite-60-40` | +11% / -9% | 6/10 ret, 10/10 DD | +10% / -14% | -7% / -42% | 0 | 10/10 |
| `slow-levered-trend-rider` | +5% / -52% | 4/10 ret, 0/10 DD | -13% / -59% | -22% / -95% | 1 | 10/10 |
| `slow-family-balanced-aggressive` | +15% / -27% | 4/10 ret, 6/10 DD | +9% / -39% | -13% / -79% | 0 | 8/10 |
| `slow-generated-survivors-core-and-satellite` | +10% / -9% | 5/10 ret, 10/10 DD | +10% / -14% | -7% / -42% | 0 | 10/10 |
| `survivor-pool-top-30-equal-weight` | +17% / -10% | 7/10 ret, 10/10 DD | +15% / -12% | -6% / -37% | 0 | 10/10 |
| `survivor-pool-with-spy-core-40-60` | +16% / -19% | 7/10 ret, 10/10 DD | +15% / -13% | -6% / -41% | 0 | 0/10 |
| `survivor-pool-idle-cash-in-spy-trend-top-30` | +10% / -22% | 4/10 ret, 9/10 DD | +15% / -13% | -6% / -40% | 0 | 0/10 |
| `levered-survivor-pool-braked` | +16% / -10% | 6/10 ret, 10/10 DD | +15% / -12% | -6% / -37% | 0 | 10/10 |
| `survivor-pool-with-covered-call-core-40-60` | +11% / -16% | 6/10 ret, 10/10 DD | +15% / -13% | -6% / -37% | 0 | 1/10 |
| `survivor-pool-concentrated-top-30-cap-2x` | +19% / -16% | 8/10 ret, 10/10 DD | +15% / -12% | -6% / -37% | 0 | 0/10 |
| `survivor-breadth-timed-spy-top-30` | +12% / -20% | 5/10 ret, 9/10 DD | +15% / -13% | -6% / -41% | 0 | 0/10 |
| `proof-aggressive-stock-only` | +17% / -38% | 5/10 ret, 5/10 DD | +6% / -48% | -36% / -84% | 0 | 10/10 |
| `proof-aggressive` | +13% / -29% | 4/10 ret, 7/10 DD | +2% / -41% | -13% / -84% | 0 | 10/10 |
| `proof-balanced` | +7% / -13% | 3/10 ret, 10/10 DD | +6% / -26% | -4% / -69% | 0 | 10/10 |
| `zoo-concentrated` | +9% / -34% | 4/10 ret, 5/10 DD | +1% / -43% | -13% / -74% | 0 | 10/10 |
| `zoo-corr-greedy` | +13% / -15% | 4/10 ret, 10/10 DD | +7% / -21% | -6% / -63% | 0 | 10/10 |
| `zoo-inverse-vol` | +8% / -12% | 2/10 ret, 10/10 DD | +8% / -18% | -4% / -69% | 0 | 10/10 |
| `zoo-momentum-tilt` | +9% / -18% | 3/10 ret, 10/10 DD | +8% / -18% | -4% / -69% | 0 | 7/10 |
| `zoo-risk-parity` | +9% / -10% | 3/10 ret, 10/10 DD | +8% / -18% | -4% / -69% | 0 | 10/10 |
| `zoo-top-cagr` | -5% / -40% | 1/10 ret, 1/10 DD | -13% / -56% | -21% / -87% | 1 | 10/10 |
| `zoo-top-sharpe` | +9% / -14% | 4/10 ret, 10/10 DD | +8% / -18% | -4% / -69% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +5% / -29% | 4/10 ret, 8/10 DD | +5% / -39% | -16% / -74% | 0 | 10/10 |
| `study-family-balanced-capped` | +13% / -26% | 5/10 ret, 8/10 DD | +13% / -37% | -17% / -74% | 0 | 10/10 |

**Tilt inside a family.** The 2 family-balanced sets above weight inside each family with a momentum tilt of 2 (the weighting's default: each member's share times 1 + 2 x its 63-day trailing return, rebalanced monthly), as they have since they were first published; the app's family-balanced templates and the study's holdout split each family evenly (tilt 0). The same sets were run again at tilt 0 on the same worlds (a sensitivity check, not in the tables or `stress_blends.csv`). Median return / max drawdown, tilt 2 then tilt 0:

- `study-family-balanced-top-2-per-family`: steady_bull +48% / -16% then +46% / -15%; slow_crash_2008 +6% / -38% then +4% / -40%; v_crash_2020 +31% / -31% then +32% / -31%; rates_2022 +0% / -26% then +3% / -25%; sideways_chop -8% / -28% then -8% / -28%; tech_crash +5% / -29% then +7% / -29%.
- `study-family-balanced-capped`: steady_bull +35% / -15% then +35% / -15%; slow_crash_2008 +11% / -30% then +9% / -33%; v_crash_2020 +34% / -30% then +34% / -30%; rates_2022 +3% / -23% then +4% / -24%; sideways_chop -3% / -25% then -1% / -25%; tech_crash +13% / -26% then +14% / -26%.

Largest gap in a median return or drawdown: 2.7 points.

## Conclusions

Across the 4 crash scenarios (slow_crash_2008, v_crash_2020, rates_2022, tech_crash), a strategy counts as protecting when its median loss from the crash asset's peak to its trough was under half of the crash asset's own fall, whether it got there by cutting exposure, by holding other assets or by being in cash most of the time. Rules that protected in at least 3 show their time in market and their return in the steady bull (SPY +45%), the price of the protection.

- Protected in all 4 (36): `faber_gtaa` (97% in market, bull +14%), `donchian` (45% in market, bull +21%), `tsmom` (100% in market, bull +11%), `rsi2` (14% in market, bull +7%), `bollinger` (8% in market, bull +8%), `turn_of_month` (32% in market, bull +12%), `ibs_reversion` (33% in market, bull +2%), `double_sevens` (33% in market, bull +9%), `keltner_breakout` (30% in market, bull +19%), `kama_trend` (59% in market, bull +32%), `trend_ensemble` (94% in market, bull +25%), `vix_spike_reversion` (1% in market, bull +8%), `momentum_overwrite` (71% in market, bull +24%), `call_debit_spread` (74% in market, bull -11%), `pmcc` (78% in market, bull -3%), `calendar_spread` (72% in market, bull -12%), `lev_dip_buyer` (lev) (14% in market, bull +17%), `drawdown_floor_trend` (74% in market, bull +20%), `atr_trail_reentry` (50% in market, bull +34%), `multi_tsmom_vol` (100% in market, bull +12%), `chandelier_breakout` (65% in market, bull +13%), `vol_regime_leverage` (lev) (74% in market, bull +21%), `bond_trend_rotation` (74% in market, bull +1%), `gold_commodity_trend` (66% in market, bull +6%), `managed_futures_trend` (99% in market, bull +19%), `value_dividend_trend` (80% in market, bull +25%), `lev_sector_momentum` (lev) (67% in market, bull +41%), `lev_trend_atr` (lev) (54% in market, bull +30%), `lev_dip_contango` (lev) (15% in market, bull +0%), `lev_dual_speed` (lev) (46% in market, bull +17%), `lev_risk_parity` (lev) (75% in market, bull +6%), `beta_momentum_brake` (68% in market, bull +50%), `itm_leaps_trend` (65% in market, bull +8%), `consensus_trend` (99% in market, bull +19%), `consensus_calls` (74% in market, bull +17%), `consensus_slow` (52% in market, bull +16%).
- Protected in 3 of 4 (12): `permanent_portfolio` (100% in market, bull +20%), `risk_parity` (100% in market, bull +17%), `vol_target` (100% in market, bull +41%), `golden_cross` (73% in market, bull +27%), `vix_term_structure` (98% in market, bull +42%), `sector_momentum_crash` (64% in market, bull +34%), `call_butterfly` (100% in market, bull -44%), `high52_breakout_atr` (71% in market, bull +29%), `vol_scaled_momentum` (100% in market, bull +36%), `defensive_sector_rotation` (89% in market, bull +29%), `credit_curve_switch` (100% in market, bull +34%), `vaa_breadth` (97% in market, bull +7%).
- Protected in 2 of 4 (9): `sixty_forty`, `dual_momentum`, `macd`, `sector_rotation`, `pairs_ratio_reversion`, `intl_em_momentum`, `consensus_lev` (lev), `consensus_lev_braked` (lev), `consensus_itm_calls`.
- Protected in 1 of 4 (10): `equal_weight`, `sell_in_may`, `low_vol_stocks`, `covered_call`, `momentum_calls` (lev), `lev_rotation` (lev), `lev_dual_momentum` (lev), `lev_tsmom_vol` (lev), `diversified_dual_momentum`, `nontech_covered_calls`.
- Protected in none (17): `vrp_timing`, `lev_seasonal` (lev), `xs_momentum`, `high52_momentum`, `st_reversal`, `accel_momentum`, `iv_rank_covered_call` (lev), `trend_call_overlay`, `leaps_trend_call`, `daily_momentum` (lev), `daily_reversal` (lev), `breakout_runner` (lev), `gap_go` (lev), `levered_trend` (lev), `itm_call_replacement`, `adaptive_overwrite`, `call_spread_overlay`.
- Blew up (drawdown of 75% or more in at least one seed; scenario, seeds): `lev_seasonal` (lev) (slow_crash_2008 3/10, tech_crash 2/10), `st_reversal` (slow_crash_2008 3/10), `pairs_ratio_reversion` (slow_crash_2008 1/10), `iv_rank_covered_call` (lev) (slow_crash_2008 10/10, v_crash_2020 2/10, rates_2022 7/10, tech_crash 6/10), `call_butterfly` (slow_crash_2008 1/10), `daily_momentum` (lev) (steady_bull 2/10, slow_crash_2008 10/10, v_crash_2020 8/10, rates_2022 7/10, sideways_chop 7/10, tech_crash 10/10), `daily_reversal` (lev) (slow_crash_2008 10/10, v_crash_2020 9/10, rates_2022 8/10, sideways_chop 5/10, tech_crash 9/10), `breakout_runner` (lev) (slow_crash_2008 8/10, v_crash_2020 2/10, rates_2022 2/10, sideways_chop 9/10, tech_crash 4/10), `gap_go` (lev) (slow_crash_2008 8/10, v_crash_2020 3/10, rates_2022 1/10, sideways_chop 2/10, tech_crash 2/10), `levered_trend` (lev) (slow_crash_2008 3/10, tech_crash 3/10), `momentum_calls` (lev) (steady_bull 5/10, slow_crash_2008 7/10, rates_2022 6/10, sideways_chop 9/10, tech_crash 7/10), `lev_rotation` (lev) (steady_bull 1/10, slow_crash_2008 2/10, v_crash_2020 1/10, rates_2022 2/10, sideways_chop 7/10, tech_crash 4/10), `lev_dual_momentum` (lev) (slow_crash_2008 2/10, v_crash_2020 8/10, sideways_chop 9/10, tech_crash 1/10), `lev_dip_buyer` (lev) (v_crash_2020 1/10).
- Leveraged funds held outright (median drawdown per scenario): UPRO: steady_bull -41%, slow_crash_2008 -98%, v_crash_2020 -85%, rates_2022 -80%, sideways_chop -64%, tech_crash -75%; TQQQ: steady_bull -45%, slow_crash_2008 -98%, v_crash_2020 -83%, rates_2022 -85%, sideways_chop -69%, tech_crash -87%; SOXL: steady_bull -61%, slow_crash_2008 -100%, v_crash_2020 -90%, rates_2022 -95%, sideways_chop -87%, tech_crash -99%; TMF: steady_bull -48%, slow_crash_2008 -57%, v_crash_2020 -53%, rates_2022 -82%, sideways_chop -40%, tech_crash -53%.

**Steady bull**.
- SPY +45%; best: `lev_rotation` (+144%), `xs_momentum` (+75%), `iv_rank_covered_call` (+71%), `accel_momentum` (+67%), `trend_call_overlay` (+64%); worst: `momentum_calls` (-49%), `call_butterfly` (-44%), `gap_go` (-12%), `calendar_spread` (-12%), `call_debit_spread` (-11%).
- Blow-ups (drawdown of 75% or more in a seed): `daily_momentum` (leveraged) (worst drawdown -82%, 2/10 seeds), `lev_rotation` (leveraged) (worst drawdown -77%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -83%, 5/10 seeds).
- Equal weight of every strategy: +24% return, -12% max drawdown.

**2008-like slow crash**; SPY peak to trough -66%.
- Lost less than half of the crash asset's -66% over the crash window (57 of 84; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+43%, out), `lev_risk_parity` (+20%, cut 7/7), `vaa_breadth` (+16%, cut 6/6), `tsmom` (+12%, cut 9/9), `risk_parity` (+9%, cut 1/3), `lev_dual_momentum` (+7%, cut 7/9), `multi_tsmom_vol` (+5%, cut 8/8), `managed_futures_trend` (+4%, cut 10/10), `gold_commodity_trend` (+4%, out), `chandelier_breakout` (+3%, cut 8/8), `rsi2` (+2%, cut 2/2), `lev_dip_contango` (+2%, cut 5/5), `vix_spike_reversion` (+1%, cut 1/1), `bollinger` (+0%, cut 1/1), `consensus_slow` (-0%, cut 4/4), `calendar_spread` (-2%, cut 1/1), `permanent_portfolio` (-4%, cut 4/10), `consensus_trend` (-4%, cut 9/9), `dual_momentum` (-4%, cut 8/8), `lev_dip_buyer` (-5%, cut 5/5), `ibs_reversion` (-6%, cut 7/7), `double_sevens` (-6%, cut 7/7), `donchian` (-8%, cut 8/9), `consensus_calls` (-8%, cut 10/10), `faber_gtaa` (-8%, cut 8/8), `keltner_breakout` (-9%, cut 5/8), `drawdown_floor_trend` (-10%, cut 10/10), `vol_regime_leverage` (-10%, cut 10/10), `beta_momentum_brake` (-10%, cut 8/8), `lev_dual_speed` (-10%, cut 8/8), `trend_ensemble` (-10%, cut 10/10), `lev_sector_momentum` (-11%, cut 10/10), `intl_em_momentum` (-11%, cut 10/10), `pmcc` (-11%, cut 7/8), `diversified_dual_momentum` (-13%, cut 10/10), `value_dividend_trend` (-14%, cut 9/9), `sector_momentum_crash` (-14%, cut 7/7), `vix_term_structure` (-15%, cut 2/9), `consensus_lev_braked` (-15%, cut 10/10), `momentum_overwrite` (-15%, cut 10/10), `golden_cross` (-16%, cut 8/8), `call_debit_spread` (-17%, cut 10/10), `consensus_lev` (-18%, cut 10/10), `high52_breakout_atr` (-18%, cut 9/9), `itm_leaps_trend` (-18%, cut 8/8), `credit_curve_switch` (-18%, cut 3/10), `defensive_sector_rotation` (-21%, cut 7/7), `vol_scaled_momentum` (-21%, cut 10/10), `atr_trail_reentry` (-21%, cut 9/9), `consensus_itm_calls` (-22%, cut 10/10), `sector_rotation` (-26%, cut 10/10), `lev_trend_atr` (-27%, cut 9/9), `turn_of_month` (-28%, cut 2/10), `lev_tsmom_vol` (-30%, cut 10/10), `vol_target` (-31%, cut 6/10), `kama_trend` (-32%, cut 6/10), `sixty_forty` (-33%, cut 0/10).
- Lost most over the crash window: `daily_momentum` (-99%), `daily_reversal` (-96%), `iv_rank_covered_call` (-96%), `gap_go` (-79%), `momentum_calls` (-76%), `st_reversal` (-71%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `bond_trend_rotation` (+43%), `gold_commodity_trend` (+4%), `call_butterfly` (-39%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -96%, 8/10 seeds), `call_butterfly` (worst drawdown -76%, 1/10 seeds), `daily_momentum` (leveraged) (worst drawdown -100%, 10/10 seeds), `daily_reversal` (leveraged) (worst drawdown -100%, 10/10 seeds), `gap_go` (leveraged) (worst drawdown -94%, 8/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -97%, 10/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -80%, 2/10 seeds), `lev_rotation` (leveraged) (worst drawdown -92%, 2/10 seeds), `lev_seasonal` (leveraged) (worst drawdown -83%, 3/10 seeds), `levered_trend` (leveraged) (worst drawdown -82%, 3/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 7/10 seeds), `pairs_ratio_reversion` (worst drawdown -77%, 1/10 seeds), `st_reversal` (worst drawdown -86%, 3/10 seeds).
- Equal weight of every strategy: -1% return, -33% max drawdown, -32% over the crash window.

**2020-like V crash**; SPY peak to trough -40%.
- Lost less than half of the crash asset's -40% over the crash window (46 of 84; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+8%, cut 1/1), `lev_dip_contango` (+0%, cut 4/4), `rsi2` (+0%, cut 2/3), `calendar_spread` (+0%, cut 3/3), `bollinger` (+0%, cut 1/1), `lev_dip_buyer` (+0%, cut 5/6), `gold_commodity_trend` (+0%, out), `lev_sector_momentum` (-1%, cut 10/10), `chandelier_breakout` (-1%, cut 7/7), `managed_futures_trend` (-2%, cut 10/10), `risk_parity` (-2%, cut 4/8), `itm_leaps_trend` (-3%, cut 10/10), `call_butterfly` (-3%, out), `vix_term_structure` (-4%, cut 10/10), `pmcc` (-4%, cut 9/9), `call_debit_spread` (-6%, cut 9/9), `trend_ensemble` (-7%, cut 10/10), `vol_scaled_momentum` (-8%, cut 10/10), `tsmom` (-8%, cut 6/10), `keltner_breakout` (-8%, cut 8/8), `donchian` (-8%, cut 8/8), `credit_curve_switch` (-8%, cut 10/10), `ibs_reversion` (-8%, cut 5/6), `permanent_portfolio` (-9%, cut 1/10), `lev_risk_parity` (-9%, cut 10/10), `lev_rotation` (-10%, cut 10/10), `lev_trend_atr` (-10%, cut 10/10), `atr_trail_reentry` (-11%, cut 10/10), `double_sevens` (-12%, cut 2/6), `multi_tsmom_vol` (-12%, cut 6/9), `consensus_trend` (-13%, cut 10/10), `vol_target` (-13%, cut 10/10), `drawdown_floor_trend` (-14%, cut 10/10), `kama_trend` (-14%, cut 10/10), `macd` (-15%, cut 9/10), `beta_momentum_brake` (-16%, cut 9/9), `momentum_overwrite` (-16%, cut 9/9), `momentum_calls` (-17%, cut 10/10), `vol_regime_leverage` (-17%, cut 10/10), `turn_of_month` (-17%, cut 4/9), `value_dividend_trend` (-17%, cut 10/10), `consensus_calls` (-18%, cut 10/10), `consensus_slow` (-18%, cut 10/10), `vix_spike_reversion` (-19%, cut 3/3), `faber_gtaa` (-20%, cut 7/10), `lev_dual_speed` (-20%, cut 10/10).
- Lost most over the crash window: `daily_reversal` (-80%), `daily_momentum` (-77%), `lev_dual_momentum` (-75%), `iv_rank_covered_call` (-72%), `gap_go` (-56%), `xs_momentum` (-43%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+0%), `call_butterfly` (-3%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -81%, 2/10 seeds), `daily_momentum` (leveraged) (worst drawdown -94%, 8/10 seeds), `daily_reversal` (leveraged) (worst drawdown -94%, 9/10 seeds), `gap_go` (leveraged) (worst drawdown -81%, 3/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -77%, 2/10 seeds), `lev_dip_buyer` (leveraged) (worst drawdown -79%, 1/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -92%, 8/10 seeds), `lev_rotation` (leveraged) (worst drawdown -80%, 1/10 seeds).
- Equal weight of every strategy: +26% return, -25% max drawdown, -24% over the crash window.

**2022-like stock and bond selloff**; SPY peak to trough -36%.
- Lost less than half of the crash asset's -36% over the crash window (46 of 84; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `gold_commodity_trend` (+6%, out), `bollinger` (+2%, cut 3/3), `vix_spike_reversion` (+2%, cut 1/1), `lev_dip_contango` (+1%, cut 5/5), `rsi2` (-1%, cut 5/5), `calendar_spread` (-2%, cut 0/1), `multi_tsmom_vol` (-2%, cut 9/9), `chandelier_breakout` (-2%, cut 3/3), `vaa_breadth` (-3%, cut 3/3), `donchian` (-4%, cut 8/8), `consensus_slow` (-4%, cut 7/7), `lev_dip_buyer` (-4%, cut 6/6), `faber_gtaa` (-5%, cut 8/9), `double_sevens` (-5%, cut 9/9), `ibs_reversion` (-5%, cut 8/9), `keltner_breakout` (-6%, cut 5/5), `bond_trend_rotation` (-6%, cut 2/2), `consensus_trend` (-6%, cut 10/10), `pairs_ratio_reversion` (-7%, cut 0/6), `tsmom` (-7%, cut 7/9), `beta_momentum_brake` (-7%, cut 8/8), `consensus_calls` (-7%, cut 10/10), `sector_momentum_crash` (-8%, cut 8/8), `trend_ensemble` (-8%, cut 10/10), `drawdown_floor_trend` (-9%, cut 9/9), `lev_dual_speed` (-9%, cut 10/10), `pmcc` (-10%, cut 7/10), `turn_of_month` (-10%, cut 2/9), `momentum_overwrite` (-11%, cut 10/10), `high52_breakout_atr` (-11%, cut 9/9), `golden_cross` (-11%, cut 8/9), `lev_sector_momentum` (-12%, cut 9/9), `managed_futures_trend` (-12%, cut 6/9), `value_dividend_trend` (-13%, cut 9/9), `atr_trail_reentry` (-13%, cut 10/10), `call_debit_spread` (-13%, cut 8/10), `vol_regime_leverage` (-14%, cut 9/9), `defensive_sector_rotation` (-15%, cut 8/10), `lev_risk_parity` (-16%, cut 8/9), `kama_trend` (-16%, cut 7/10), `lev_trend_atr` (-16%, cut 10/10), `itm_leaps_trend` (-16%, cut 9/9), `consensus_lev_braked` (-17%, cut 10/10), `consensus_lev` (-18%, cut 10/10), `call_butterfly` (-18%, out), `consensus_itm_calls` (-18%, cut 10/10).
- Lost most over the crash window: `daily_reversal` (-81%), `daily_momentum` (-80%), `iv_rank_covered_call` (-74%), `momentum_calls` (-61%), `breakout_runner` (-43%), `call_spread_overlay` (-43%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+6%), `call_butterfly` (-18%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -79%, 2/10 seeds), `daily_momentum` (leveraged) (worst drawdown -95%, 7/10 seeds), `daily_reversal` (leveraged) (worst drawdown -94%, 8/10 seeds), `gap_go` (leveraged) (worst drawdown -77%, 1/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -90%, 7/10 seeds), `lev_rotation` (leveraged) (worst drawdown -83%, 2/10 seeds), `momentum_calls` (leveraged) (worst drawdown -86%, 6/10 seeds).
- Equal weight of every strategy: -1% return, -22% max drawdown, -21% over the crash window.

**Sideways chop**.
- SPY +10%; best: `xs_momentum` (+35%), `st_reversal` (+27%), `low_vol_stocks` (+19%), `sell_in_may` (+14%), `sixty_forty` (+13%); worst: `momentum_calls` (-74%), `lev_dual_momentum` (-66%), `daily_momentum` (-59%), `breakout_runner` (-59%), `lev_rotation` (-55%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -85%, 9/10 seeds), `daily_momentum` (leveraged) (worst drawdown -98%, 7/10 seeds), `daily_reversal` (leveraged) (worst drawdown -94%, 5/10 seeds), `gap_go` (leveraged) (worst drawdown -88%, 2/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -93%, 9/10 seeds), `lev_rotation` (leveraged) (worst drawdown -93%, 7/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 9/10 seeds).
- Equal weight of every strategy: -7% return, -24% max drawdown.

**Tech-only crash**; QQQ peak to trough -44%.
- Lost less than half of the crash asset's -44% over the crash window (59 of 84; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+10%, out), `risk_parity` (+6%, cut 1/2), `lev_dip_contango` (+2%, cut 5/5), `gold_commodity_trend` (+1%, out), `vaa_breadth` (+0%, cut 3/4), `permanent_portfolio` (+0%, cut 1/9), `vix_spike_reversion` (-1%, out), `chandelier_breakout` (-1%, cut 6/6), `calendar_spread` (-1%, out), `multi_tsmom_vol` (-2%, cut 6/7), `managed_futures_trend` (-3%, cut 7/8), `bollinger` (-3%, cut 1/1), `lev_sector_momentum` (-3%, cut 8/9), `rsi2` (-3%, cut 3/3), `tsmom` (-5%, cut 8/9), `donchian` (-5%, cut 6/6), `vol_regime_leverage` (-6%, cut 8/9), `keltner_breakout` (-7%, cut 7/7), `lev_dip_buyer` (-8%, cut 7/7), `beta_momentum_brake` (-8%, cut 10/10), `lev_risk_parity` (-8%, cut 9/10), `double_sevens` (-8%, cut 8/8), `pmcc` (-8%, cut 5/8), `drawdown_floor_trend` (-9%, cut 9/9), `trend_ensemble` (-9%, cut 9/10), `pairs_ratio_reversion` (-9%, cut 2/8), `turn_of_month` (-10%, cut 2/10), `consensus_trend` (-10%, cut 9/10), `faber_gtaa` (-10%, cut 8/8), `consensus_slow` (-10%, cut 9/9), `nontech_covered_calls` (-10%, cut 0/10), `itm_leaps_trend` (-11%, cut 9/9), `defensive_sector_rotation` (-11%, cut 6/10), `lev_dual_speed` (-11%, cut 10/10), `credit_curve_switch` (-12%, cut 6/10), `call_debit_spread` (-12%, cut 7/9), `vix_term_structure` (-13%, cut 3/8), `ibs_reversion` (-13%, cut 8/9), `intl_em_momentum` (-13%, cut 8/10), `sixty_forty` (-13%, cut 0/10), `atr_trail_reentry` (-13%, cut 8/9), `momentum_overwrite` (-13%, cut 10/10), `golden_cross` (-14%, cut 10/10), `kama_trend` (-14%, cut 5/10), `value_dividend_trend` (-14%, cut 6/8), `sell_in_may` (-15%, cut 1/8), `vol_target` (-15%, cut 1/10), `equal_weight` (-15%, cut 0/10), `covered_call` (-15%, cut 1/10), `lev_trend_atr` (-15%, cut 8/9), `call_butterfly` (-15%, out), `consensus_calls` (-16%, cut 9/9), `dual_momentum` (-16%, cut 10/10), `macd` (-16%, cut 3/10), `sector_momentum_crash` (-16%, cut 10/10), `low_vol_stocks` (-17%, cut 0/10), `vol_scaled_momentum` (-17%, cut 7/10), `sector_rotation` (-18%, cut 7/10), `high52_breakout_atr` (-21%, cut 9/9).
- Lost most over the crash window: `daily_momentum` (-83%), `iv_rank_covered_call` (-77%), `daily_reversal` (-76%), `momentum_calls` (-54%), `levered_trend` (-52%), `lev_seasonal` (-49%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `bond_trend_rotation` (+10%), `gold_commodity_trend` (+1%), `vix_spike_reversion` (-1%), `calendar_spread` (-1%), `call_butterfly` (-15%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -90%, 4/10 seeds), `daily_momentum` (leveraged) (worst drawdown -98%, 10/10 seeds), `daily_reversal` (leveraged) (worst drawdown -98%, 9/10 seeds), `gap_go` (leveraged) (worst drawdown -89%, 2/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -86%, 6/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -76%, 1/10 seeds), `lev_rotation` (leveraged) (worst drawdown -88%, 4/10 seeds), `lev_seasonal` (leveraged) (worst drawdown -77%, 2/10 seeds), `levered_trend` (leveraged) (worst drawdown -83%, 3/10 seeds), `momentum_calls` (leveraged) (worst drawdown -86%, 7/10 seeds).
- Equal weight of every strategy: +7% return, -22% max drawdown, -19% over the crash window.

## Scenarios

Each starts after a 440-bar calm bull market (10% a year, vol 14%) at its own starting yields; trading starts 126 bars before it ends. Returns run from the first trading bar to the end; medians across seeds.

| scenario | bars | what happens | SPY | QQQ | SOXX | TLT | HYG | GLD | TQQQ | TMF | VIX peak | 10y yield |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| steady_bull | 882 | Three years of a calm uptrend (market +45%, vol 13%), flat rates. | +45% | +49% | +80% | +8% | +31% | +20% | +120% | -8% | 23 | 3.2% to 3.3% |
| slow_crash_2008 | 866 | A year-long slide, then a panic: market factor -57% over 490 bars, high-yield spread 3% to 17%, 10-year yield 5.0% to 2.3%, bills to zero, commodities up then -55%, then a 250-bar recovery. | -33% | -30% | -31% | +54% | +30% | -12% | -88% | +136% | 72 | 5.1% to 3.6% |
| v_crash_2020 | 629 | Market -34% in 23 bars at 85% vol, yields 1.6% to 0.7%, spread to 8.5%, then a fast rebound led by tech and a year of recovery. | +41% | +55% | +114% | +9% | +25% | +1% | +81% | +5% | 85 | 2.4% to 1.5% |
| rates_2022 | 631 | Stocks -28% (tech worse) in three legs while the 10-year yield rises 1.5% to 4.2% and bills 0% to 4%: long Treasuries -35%, no safe haven but cash; commodities up first; then a recovery under an inverted curve. | -9% | -8% | -12% | -24% | +3% | -7% | -53% | -67% | 39 | 1.8% to 3.8% |
| sideways_chop | 886 | Three years of +10% / -9.1% swings every 95 bars at 20% vol: the market ends where it started; rates flat. | +10% | +10% | +9% | +13% | +28% | +0% | -28% | +0% | 32 | 3.4% to 3.0% |
| tech_crash | 826 | A tech run-up, then semiconductors -60% and QQQ -34% over 250 bars while the market factor falls 10% (value and defensive sectors -1% to -5%, SPY -19% from its tech weight), then a rotation-led recovery. | +10% | +1% | -19% | +6% | +27% | +12% | -47% | -12% | 38 | 2.5% to 3.0% |

## Return and max drawdown (median of seeds; `!` = a blow-up in some seed)

| row | family | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|---|
| `equal_weight` | allocation | +28% / -10% | -9% / -43% | +26% / -26% | -10% / -29% | +12% / -16% | +15% / -16% |
| `sixty_forty` | allocation | +30% / -10% | -1% / -37% | +31% / -22% | -14% / -34% | +13% / -15% | +14% / -16% |
| `permanent_portfolio` | allocation | +20% / -7% | +9% / -17% | +14% / -11% | -10% / -22% | +7% / -10% | +11% / -9% |
| `faber_gtaa` | trend | +14% / -9% | +21% / -12% | +2% / -25% | +2% / -9% | -7% / -21% | +3% / -16% |
| `dual_momentum` | trend | +29% / -16% | +22% / -17% | -6% / -40% | -16% / -29% | +9% / -21% | +15% / -22% |
| `risk_parity` | risk-managed | +17% / -8% | +20% / -13% | +10% / -8% | -12% / -23% | +9% / -8% | +10% / -8% |
| `vol_target` | risk-managed | +41% / -14% | -2% / -31% | +34% / -14% | +4% / -19% | +11% / -15% | +20% / -17% |
| `golden_cross` | trend | +27% / -15% | +16% / -23% | +2% / -39% | -5% / -22% | -23% / -36% | +10% / -21% |
| `macd` | trend | +19% / -12% | -9% / -41% | +50% / -17% | -5% / -25% | +7% / -17% | +9% / -21% |
| `donchian` | trend | +21% / -9% | +8% / -12% | +6% / -13% | +12% / -9% | +10% / -10% | +9% / -10% |
| `tsmom` | trend | +11% / -8% | +20% / -7% | +3% / -12% | -3% / -10% | +0% / -12% | +4% / -10% |
| `sector_rotation` | momentum | +24% / -15% | +13% / -29% | +6% / -42% | -4% / -24% | -17% / -33% | +13% / -24% |
| `rsi2` | mean reversion | +7% / -8% | +10% / -6% | +4% / -10% | +3% / -9% | +11% / -11% | +3% / -12% |
| `bollinger` | mean reversion | +8% / -5% | +10% / -5% | +4% / -5% | +5% / -5% | +8% / -7% | +8% / -7% |
| `turn_of_month` | seasonal | +12% / -10% | -6% / -33% | +12% / -20% | -2% / -20% | +9% / -15% | +18% / -19% |
| `sell_in_may` | seasonal | +29% / -11% | -28% / -53% | +6% / -40% | -4% / -27% | +14% / -27% | +2% / -26% |
| `ibs_reversion` | mean reversion | +2% / -11% | +11% / -15% | -1% / -24% | +6% / -10% | -1% / -18% | -4% / -19% |
| `double_sevens` | mean reversion | +9% / -11% | +0% / -18% | +3% / -24% | +7% / -14% | -5% / -21% | +6% / -18% |
| `keltner_breakout` | trend | +19% / -9% | +11% / -16% | +4% / -20% | +9% / -11% | -3% / -14% | +5% / -13% |
| `kama_trend` | trend | +32% / -12% | +2% / -38% | +32% / -19% | +1% / -23% | -5% / -22% | +2% / -18% |
| `trend_ensemble` | trend | +25% / -10% | +7% / -12% | +25% / -9% | +5% / -10% | +3% / -12% | +6% / -10% |
| `vix_term_structure` | risk-managed | +42% / -15% | +39% / -23% | +59% / -15% | +20% / -23% | +3% / -25% | +22% / -21% |
| `vix_spike_reversion` | mean reversion | +8% / -3% | +6% / -8% | -17% / -22% | +4% / -4% | +5% / -4% | +5% / -5% |
| `vrp_timing` | risk-managed | +43% / -15% | -33% / -66% | +52% / -35% | -10% / -36% | +10% / -23% | +9% / -33% |
| `lev_seasonal` (lev) | seasonal | +37% / -26% | -36% / -68% ! | +13% / -52% | -10% / -44% | +12% / -42% | -16% / -59% ! |
| `xs_momentum` | momentum | +75% / -20% | -10% / -49% | +58% / -43% | -5% / -36% | +35% / -26% | +25% / -37% |
| `high52_momentum` | momentum | +53% / -19% | -33% / -69% | +56% / -43% | +1% / -34% | +8% / -29% | +36% / -34% |
| `low_vol_stocks` | risk-managed | +48% / -16% | -18% / -59% | +24% / -36% | -9% / -34% | +19% / -22% | +25% / -25% |
| `st_reversal` | mean reversion | +38% / -28% | -43% / -74% ! | +52% / -45% | -14% / -44% | +27% / -38% | +41% / -41% |
| `pairs_ratio_reversion` | mean reversion | +22% / -23% | -11% / -47% ! | -0% / -40% | +0% / -25% | -5% / -27% | +11% / -24% |
| `sector_momentum_crash` | momentum | +34% / -16% | +36% / -23% | +15% / -33% | +8% / -17% | -10% / -34% | +17% / -22% |
| `accel_momentum` | momentum | +67% / -25% | +3% / -49% | +78% / -47% | -6% / -41% | -6% / -48% | +39% / -42% |
| `covered_call` | calls | +26% / -9% | -24% / -42% | +16% / -28% | -3% / -21% | +12% / -14% | +15% / -19% |
| `iv_rank_covered_call` (lev) | calls | +71% / -38% | -73% / -96% ! | +85% / -72% ! | -36% / -76% ! | -3% / -53% | -19% / -77% ! |
| `momentum_overwrite` | calls | +24% / -12% | +3% / -25% | +15% / -24% | +9% / -20% | -11% / -26% | +1% / -19% |
| `trend_call_overlay` | calls | +64% / -21% | -20% / -64% | +102% / -37% | -2% / -43% | +11% / -31% | +16% / -44% |
| `call_debit_spread` | calls | -11% / -18% | -16% / -26% | -7% / -14% | -9% / -17% | -21% / -24% | -22% / -25% |
| `call_butterfly` | calls | -44% / -45% | -69% / -69% ! | -56% / -57% | -47% / -48% | -53% / -55% | -52% / -54% |
| `pmcc` | calls | -3% / -11% | -9% / -18% | -2% / -10% | -6% / -13% | -9% / -14% | -10% / -16% |
| `calendar_spread` | calls | -12% / -15% | -14% / -17% | -13% / -15% | -8% / -11% | -9% / -12% | -6% / -10% |
| `leaps_trend_call` | calls | -1% / -42% | -16% / -48% | +21% / -38% | -20% / -42% | -54% / -65% | -34% / -51% |
| `daily_momentum` (lev) | momentum | +61% / -66% ! | -97% / -99% ! | +89% / -88% ! | -70% / -85% ! | -59% / -84% ! | -75% / -89% ! |
| `daily_reversal` (lev) | mean reversion | -1% / -61% | -87% / -97% ! | -20% / -88% ! | -74% / -86% ! | -49% / -77% ! | -54% / -88% ! |
| `breakout_runner` (lev) | trend | +43% / -51% | -56% / -87% ! | +60% / -56% ! | -5% / -62% ! | -59% / -77% ! | -44% / -73% ! |
| `gap_go` (lev) | momentum | -12% / -34% | -70% / -88% ! | -7% / -67% ! | -36% / -48% ! | +9% / -36% ! | -46% / -64% ! |
| `levered_trend` (lev) | trend | +44% / -34% | -15% / -69% ! | +117% / -43% | +31% / -48% | -18% / -47% | -19% / -59% ! |
| `momentum_calls` (lev) | calls | -49% / -72% ! | -80% / -87% ! | +30% / -62% | -56% / -78% ! | -74% / -80% ! | -65% / -78% ! |
| `lev_rotation` (lev) | momentum | +144% / -48% ! | +31% / -67% ! | +31% / -57% ! | +19% / -53% ! | -55% / -84% ! | -22% / -71% ! |
| `lev_dual_momentum` (lev) | trend | +21% / -46% | +63% / -54% ! | -38% / -81% ! | -9% / -60% | -66% / -80% ! | -11% / -60% ! |
| `high52_breakout_atr` | trend | +29% / -23% | +14% / -30% | +14% / -33% | +13% / -25% | +6% / -27% | +26% / -37% |
| `lev_dip_buyer` (lev) | mean reversion | +17% / -24% | -5% / -27% | +35% / -24% ! | +3% / -21% | -11% / -39% | +23% / -27% |
| `lev_tsmom_vol` (lev) | risk-managed | +49% / -29% | +10% / -39% | +80% / -26% | +6% / -33% | -1% / -33% | +13% / -35% |
| `drawdown_floor_trend` | risk-managed | +20% / -9% | +10% / -15% | +10% / -16% | +5% / -10% | -7% / -19% | +2% / -15% |
| `atr_trail_reentry` | trend | +34% / -10% | +9% / -27% | +19% / -19% | +3% / -18% | -3% / -22% | +5% / -21% |
| `multi_tsmom_vol` | trend | +12% / -7% | +17% / -6% | -4% / -14% | +3% / -6% | -1% / -11% | +6% / -7% |
| `vol_scaled_momentum` | momentum | +36% / -16% | -1% / -23% | +41% / -13% | -5% / -22% | +3% / -20% | +19% / -21% |
| `chandelier_breakout` | trend | +13% / -5% | +15% / -7% | +7% / -7% | +4% / -6% | -0% / -11% | +9% / -6% |
| `itm_call_replacement` | calls | +28% / -15% | -38% / -63% | +28% / -30% | -13% / -34% | -3% / -25% | -2% / -32% |
| `adaptive_overwrite` | calls | +40% / -14% | -20% / -55% | +20% / -36% | -8% / -29% | -3% / -23% | +5% / -28% |
| `call_spread_overlay` | calls | +34% / -21% | -36% / -68% | +42% / -38% | -16% / -44% | -1% / -27% | -9% / -46% |
| `vol_regime_leverage` (lev) | risk-managed | +21% / -31% | +13% / -22% | +28% / -22% | +2% / -22% | -20% / -34% | +11% / -23% |
| `bond_trend_rotation` | momentum | +1% / -12% | +38% / -16% | +2% / -16% | -7% / -18% | -9% / -18% | +4% / -13% |
| `gold_commodity_trend` | trend | +6% / -11% | +7% / -14% | +4% / -10% | +7% / -8% | -11% / -15% | -0% / -12% |
| `diversified_dual_momentum` | momentum | +20% / -21% | +13% / -25% | -8% / -42% | -14% / -26% | -3% / -27% | +9% / -31% |
| `defensive_sector_rotation` | momentum | +29% / -14% | +29% / -27% | +0% / -35% | -3% / -21% | -7% / -25% | +7% / -20% |
| `intl_em_momentum` | momentum | +32% / -18% | +30% / -19% | -3% / -42% | +1% / -21% | +5% / -22% | +13% / -23% |
| `managed_futures_trend` | trend | +19% / -12% | +32% / -11% | +20% / -10% | -3% / -16% | -6% / -19% | +9% / -13% |
| `credit_curve_switch` | risk-managed | +34% / -15% | +49% / -24% | +45% / -20% | -14% / -30% | -10% / -32% | +13% / -19% |
| `value_dividend_trend` | trend | +25% / -12% | +16% / -19% | +9% / -23% | -1% / -17% | -19% / -30% | -0% / -22% |
| `nontech_covered_calls` | calls | +24% / -13% | -33% / -57% | +14% / -42% | -5% / -24% | +2% / -17% | +17% / -17% |
| `vaa_breadth` | allocation | +7% / -9% | +27% / -12% | -7% / -23% | +2% / -9% | -1% / -13% | +2% / -10% |
| `lev_sector_momentum` (lev) | momentum | +41% / -27% | +17% / -30% | +55% / -22% | +18% / -21% | -9% / -34% | +28% / -24% |
| `lev_trend_atr` (lev) | trend | +30% / -29% | +46% / -34% | +53% / -29% | +19% / -29% | -9% / -46% | -4% / -38% |
| `lev_dip_contango` (lev) | mean reversion | +0% / -27% | +1% / -17% | +36% / -15% | +7% / -16% | +4% / -22% | +21% / -15% |
| `lev_dual_speed` (lev) | trend | +17% / -27% | +21% / -26% | +4% / -32% | +8% / -24% | -12% / -41% | +2% / -32% |
| `lev_risk_parity` (lev) | allocation | +6% / -32% | +62% / -26% | +39% / -22% | -8% / -27% | -34% / -46% | +9% / -28% |
| `beta_momentum_brake` | momentum | +50% / -21% | +34% / -17% | +40% / -18% | +30% / -19% | +8% / -23% | +36% / -21% |
| `itm_leaps_trend` | calls | +8% / -27% | +8% / -33% | +51% / -23% | -3% / -29% | -35% / -48% | +12% / -28% |
| `consensus_trend` | trend | +19% / -8% | +18% / -9% | +16% / -15% | +7% / -9% | -2% / -14% | +7% / -13% |
| `consensus_lev` (lev) | trend | +29% / -31% | +22% / -31% | +53% / -36% | +11% / -26% | -30% / -50% | +6% / -38% |
| `consensus_calls` | calls | +17% / -15% | +15% / -18% | +12% / -25% | +11% / -13% | -8% / -24% | +2% / -23% |
| `consensus_lev_braked` (lev) | trend | +24% / -29% | +24% / -29% | +36% / -34% | +10% / -23% | -20% / -43% | +6% / -37% |
| `consensus_slow` | trend | +16% / -13% | +16% / -11% | +18% / -24% | +6% / -12% | -9% / -21% | +3% / -22% |
| `consensus_itm_calls` | trend | -0% / -30% | -8% / -41% | +2% / -39% | -1% / -30% | -44% / -57% | -20% / -40% |
| `hold SPY` | buy and hold | +45% / -15% | -33% / -66% | +41% / -40% | -9% / -36% | +10% / -23% | +10% / -33% |
| `hold QQQ` | buy and hold | +49% / -16% | -30% / -67% | +55% / -39% | -8% / -43% | +10% / -23% | +1% / -44% |
| `hold SOXX` | buy and hold | +80% / -24% | -31% / -74% ! | +114% / -46% | -12% / -56% | +9% / -37% | -19% / -68% |
| `hold IWM` | buy and hold | +50% / -19% | -38% / -78% ! | +37% / -49% | -21% / -46% | +3% / -35% | +24% / -33% |
| `hold VTV` | buy and hold | +39% / -14% | -29% / -62% | +20% / -41% | -7% / -31% | +11% / -22% | +22% / -22% |
| `hold TLT` | buy and hold | +8% / -16% | +54% / -22% | +9% / -21% | -24% / -40% | +13% / -13% | +6% / -19% |
| `hold IEF` | buy and hold | +8% / -6% | +28% / -10% | +5% / -9% | -8% / -18% | +11% / -6% | +6% / -8% |
| `hold HYG` | buy and hold | +31% / -3% | +30% / -33% | +25% / -22% | +3% / -17% | +28% / -5% | +27% / -5% |
| `hold GLD` | buy and hold | +20% / -18% | -12% / -41% | +1% / -25% | -7% / -28% | +0% / -27% | +12% / -23% |
| `hold DBC` | buy and hold | +2% / -30% | -25% / -61% | -1% / -40% | +1% / -32% | -11% / -24% | +9% / -23% |
| `hold UPRO` (lev) | buy and hold | +110% / -41% | -89% / -98% ! | +46% / -85% ! | -52% / -80% ! | -24% / -64% | -21% / -75% ! |
| `hold TQQQ` (lev) | buy and hold | +120% / -45% | -88% / -98% ! | +81% / -83% ! | -53% / -85% ! | -28% / -69% ! | -47% / -87% ! |
| `hold SOXL` (lev) | buy and hold | +196% / -61% | -94% / -100% ! | +243% / -90% ! | -70% / -95% ! | -56% / -87% ! | -90% / -99% ! |
| `hold TMF` (lev) | buy and hold | -8% / -48% | +136% / -57% | +5% / -53% | -67% / -82% ! | +0% / -40% | -12% / -53% |
| `hold SSO` (lev) | buy and hold | +77% / -29% | -69% / -91% ! | +57% / -68% | -31% / -63% | -4% / -45% | -3% / -58% |
| `zoo_equal_weight` | blend | +24% / -12% | -1% / -33% | +26% / -25% | -1% / -22% | -7% / -24% | +7% / -22% |

## Crash window: return from the crash asset's peak to its trough, and whether exposure was cut first

`cut k/n`: in k of n seeds the strategy's beta to the crash asset over the last bars before the trough was under half its beta before the peak; `out` = not exposed before the peak (beta under 0.15). Time in market is over the whole run.

| row | slow_crash_2008 | v_crash_2020 | rates_2022 | tech_crash | time in market (bull) |
|---|---|---|---|---|---|
| `equal_weight` | -41%, cut 0/10 | -26%, cut 0/10 | -27%, cut 0/10 | -15%, cut 0/10 | 100% |
| `sixty_forty` | -33%, cut 0/10 | -21%, cut 0/10 | -33%, cut 0/10 | -13%, cut 0/10 | 100% |
| `permanent_portfolio` | -4%, cut 4/10 | -9%, cut 1/10 | -21%, cut 1/10 | +0%, cut 1/9 | 100% |
| `faber_gtaa` | -8%, cut 8/8 | -20%, cut 7/10 | -5%, cut 8/9 | -10%, cut 8/8 | 97% |
| `dual_momentum` | -4%, cut 8/8 | -36%, cut 6/10 | -25%, cut 8/10 | -16%, cut 10/10 | 100% |
| `risk_parity` | +9%, cut 1/3 | -2%, cut 4/8 | -20%, cut 2/8 | +6%, cut 1/2 | 100% |
| `vol_target` | -31%, cut 6/10 | -13%, cut 10/10 | -18%, cut 1/10 | -15%, cut 1/10 | 100% |
| `golden_cross` | -16%, cut 8/8 | -35%, cut 5/10 | -11%, cut 8/9 | -14%, cut 10/10 | 73% |
| `macd` | -38%, cut 3/9 | -15%, cut 9/10 | -23%, cut 5/9 | -16%, cut 3/10 | 52% |
| `donchian` | -8%, cut 8/9 | -8%, cut 8/8 | -4%, cut 8/8 | -5%, cut 6/6 | 45% |
| `tsmom` | +12%, cut 9/9 | -8%, cut 6/10 | -7%, cut 7/9 | -5%, cut 8/9 | 100% |
| `sector_rotation` | -26%, cut 10/10 | -36%, cut 6/10 | -19%, cut 6/10 | -18%, cut 7/10 | 94% |
| `rsi2` | +2%, cut 2/2 | +0%, cut 2/3 | -1%, cut 5/5 | -3%, cut 3/3 | 14% |
| `bollinger` | +0%, cut 1/1 | +0%, cut 1/1 | +2%, cut 3/3 | -3%, cut 1/1 | 8% |
| `turn_of_month` | -28%, cut 2/10 | -17%, cut 4/9 | -10%, cut 2/9 | -10%, cut 2/10 | 32% |
| `sell_in_may` | -49%, cut 2/4 | -40%, cut 0/9 | -22%, cut 3/4 | -15%, cut 1/8 | 47% |
| `ibs_reversion` | -6%, cut 7/7 | -8%, cut 5/6 | -5%, cut 8/9 | -13%, cut 8/9 | 33% |
| `double_sevens` | -6%, cut 7/7 | -12%, cut 2/6 | -5%, cut 9/9 | -8%, cut 8/8 | 33% |
| `keltner_breakout` | -9%, cut 5/8 | -8%, cut 8/8 | -6%, cut 5/5 | -7%, cut 7/7 | 30% |
| `kama_trend` | -32%, cut 6/10 | -14%, cut 10/10 | -16%, cut 7/10 | -14%, cut 5/10 | 59% |
| `trend_ensemble` | -10%, cut 10/10 | -7%, cut 10/10 | -8%, cut 10/10 | -9%, cut 9/10 | 94% |
| `vix_term_structure` | -15%, cut 2/9 | -4%, cut 10/10 | -20%, cut 3/10 | -13%, cut 3/8 | 98% |
| `vix_spike_reversion` | +1%, cut 1/1 | -19%, cut 3/3 | +2%, cut 1/1 | -1%, out | 1% |
| `vrp_timing` | -66%, cut 0/10 | -32%, cut 7/10 | -36%, cut 0/10 | -31%, cut 0/10 | 99% |
| `lev_seasonal` (lev) | -58%, cut 2/10 | -40%, cut 3/9 | -29%, cut 4/10 | -49%, cut 2/10 | 26% |
| `xs_momentum` | -45%, cut 9/10 | -43%, cut 0/10 | -30%, cut 0/10 | -33%, cut 1/10 | 100% |
| `high52_momentum` | -68%, cut 0/10 | -42%, cut 0/10 | -30%, cut 0/10 | -30%, cut 0/10 | 100% |
| `low_vol_stocks` | -57%, cut 0/10 | -35%, cut 0/10 | -31%, cut 0/10 | -17%, cut 0/10 | 100% |
| `st_reversal` | -71%, cut 0/10 | -41%, cut 0/10 | -33%, cut 0/10 | -25%, cut 0/10 | 100% |
| `pairs_ratio_reversion` | -46%, cut 2/9 | -38%, cut 4/10 | -7%, cut 0/6 | -9%, cut 2/8 | 58% |
| `sector_momentum_crash` | -14%, cut 7/7 | -21%, cut 10/10 | -8%, cut 8/8 | -16%, cut 10/10 | 64% |
| `accel_momentum` | -39%, cut 8/9 | -40%, cut 1/10 | -28%, cut 5/10 | -37%, cut 8/10 | 99% |
| `covered_call` | -41%, cut 0/10 | -28%, cut 0/7 | -21%, cut 0/9 | -15%, cut 1/10 | 100% |
| `iv_rank_covered_call` (lev) | -96%, cut 0/10 | -72%, cut 0/10 | -74%, cut 0/10 | -77%, cut 0/10 | 100% |
| `momentum_overwrite` | -15%, cut 10/10 | -16%, cut 9/9 | -11%, cut 10/10 | -13%, cut 10/10 | 71% |
| `trend_call_overlay` | -63%, cut 2/10 | -36%, cut 3/10 | -40%, cut 3/10 | -44%, cut 2/10 | 100% |
| `call_debit_spread` | -17%, cut 10/10 | -6%, cut 9/9 | -13%, cut 8/10 | -12%, cut 7/9 | 74% |
| `call_butterfly` | -39%, out | -3%, out | -18%, out | -15%, out | 100% |
| `pmcc` | -11%, cut 7/8 | -4%, cut 9/9 | -10%, cut 7/10 | -8%, cut 5/8 | 78% |
| `calendar_spread` | -2%, cut 1/1 | +0%, cut 3/3 | -2%, cut 0/1 | -1%, out | 72% |
| `leaps_trend_call` | -39%, cut 10/10 | -26%, cut 10/10 | -30%, cut 9/9 | -28%, cut 10/10 | 74% |
| `daily_momentum` (lev) | -99%, cut 1/10 | -77%, cut 2/10 | -80%, cut 1/10 | -83%, cut 0/10 | 76% |
| `daily_reversal` (lev) | -96%, cut 0/10 | -80%, cut 0/10 | -81%, cut 1/10 | -76%, cut 1/10 | 37% |
| `breakout_runner` (lev) | -71%, cut 6/9 | -30%, cut 10/10 | -43%, cut 7/10 | -39%, cut 7/10 | 52% |
| `gap_go` (lev) | -79%, cut 0/10 | -56%, cut 5/6 | -35%, cut 1/6 | -48%, cut 3/10 | 8% |
| `levered_trend` (lev) | -60%, cut 6/9 | -28%, cut 10/10 | -29%, cut 8/10 | -52%, cut 6/10 | 46% |
| `momentum_calls` (lev) | -76%, cut 10/10 | -17%, cut 10/10 | -61%, cut 8/10 | -54%, cut 6/10 | 74% |
| `lev_rotation` (lev) | -42%, cut 10/10 | -10%, cut 10/10 | -42%, cut 9/10 | -48%, cut 8/9 | 67% |
| `lev_dual_momentum` (lev) | +7%, cut 7/9 | -75%, cut 7/10 | -37%, cut 9/9 | -39%, cut 9/10 | 81% |
| `high52_breakout_atr` | -18%, cut 9/9 | -23%, cut 10/10 | -11%, cut 9/9 | -21%, cut 9/9 | 71% |
| `lev_dip_buyer` (lev) | -5%, cut 5/5 | +0%, cut 5/6 | -4%, cut 6/6 | -8%, cut 7/7 | 14% |
| `lev_tsmom_vol` (lev) | -30%, cut 10/10 | -22%, cut 10/10 | -29%, cut 10/10 | -27%, cut 9/10 | 93% |
| `drawdown_floor_trend` | -10%, cut 10/10 | -14%, cut 10/10 | -9%, cut 9/9 | -9%, cut 9/9 | 74% |
| `atr_trail_reentry` | -21%, cut 9/9 | -11%, cut 10/10 | -13%, cut 10/10 | -13%, cut 8/9 | 50% |
| `multi_tsmom_vol` | +5%, cut 8/8 | -12%, cut 6/9 | -2%, cut 9/9 | -2%, cut 6/7 | 100% |
| `vol_scaled_momentum` | -21%, cut 10/10 | -8%, cut 10/10 | -19%, cut 9/10 | -17%, cut 7/10 | 100% |
| `chandelier_breakout` | +3%, cut 8/8 | -1%, cut 7/7 | -2%, cut 3/3 | -1%, cut 6/6 | 65% |
| `itm_call_replacement` | -63%, cut 0/10 | -29%, cut 0/10 | -34%, cut 0/10 | -30%, cut 0/10 | 100% |
| `adaptive_overwrite` | -54%, cut 0/10 | -35%, cut 0/10 | -28%, cut 0/10 | -25%, cut 1/10 | 100% |
| `call_spread_overlay` | -68%, cut 0/10 | -37%, cut 0/10 | -43%, cut 0/10 | -45%, cut 0/10 | 100% |
| `vol_regime_leverage` (lev) | -10%, cut 10/10 | -17%, cut 10/10 | -14%, cut 9/9 | -6%, cut 8/9 | 74% |
| `bond_trend_rotation` | +43%, out | +8%, cut 1/1 | -6%, cut 2/2 | +10%, out | 74% |
| `gold_commodity_trend` | +4%, out | +0%, out | +6%, out | +1%, out | 66% |
| `diversified_dual_momentum` | -13%, cut 10/10 | -38%, cut 6/10 | -19%, cut 10/10 | -23%, cut 6/9 | 100% |
| `defensive_sector_rotation` | -21%, cut 7/7 | -30%, cut 6/10 | -15%, cut 8/10 | -11%, cut 6/10 | 89% |
| `intl_em_momentum` | -11%, cut 10/10 | -38%, cut 7/10 | -18%, cut 7/10 | -13%, cut 8/10 | 97% |
| `managed_futures_trend` | +4%, cut 10/10 | -2%, cut 10/10 | -12%, cut 6/9 | -3%, cut 7/8 | 99% |
| `credit_curve_switch` | -18%, cut 3/10 | -8%, cut 10/10 | -24%, cut 4/10 | -12%, cut 6/10 | 100% |
| `value_dividend_trend` | -14%, cut 9/9 | -17%, cut 10/10 | -13%, cut 9/9 | -14%, cut 6/8 | 80% |
| `nontech_covered_calls` | -56%, cut 0/10 | -41%, cut 0/10 | -22%, cut 0/10 | -10%, cut 0/10 | 100% |
| `vaa_breadth` | +16%, cut 6/6 | -21%, cut 3/6 | -3%, cut 3/3 | +0%, cut 3/4 | 97% |
| `lev_sector_momentum` (lev) | -11%, cut 10/10 | -1%, cut 10/10 | -12%, cut 9/9 | -3%, cut 8/9 | 67% |
| `lev_trend_atr` (lev) | -27%, cut 9/9 | -10%, cut 10/10 | -16%, cut 10/10 | -15%, cut 8/9 | 54% |
| `lev_dip_contango` (lev) | +2%, cut 5/5 | +0%, cut 4/4 | +1%, cut 5/5 | +2%, cut 5/5 | 15% |
| `lev_dual_speed` (lev) | -10%, cut 8/8 | -20%, cut 10/10 | -9%, cut 10/10 | -11%, cut 10/10 | 46% |
| `lev_risk_parity` (lev) | +20%, cut 7/7 | -9%, cut 10/10 | -16%, cut 8/9 | -8%, cut 9/10 | 75% |
| `beta_momentum_brake` | -10%, cut 8/8 | -16%, cut 9/9 | -7%, cut 8/8 | -8%, cut 10/10 | 68% |
| `itm_leaps_trend` | -18%, cut 8/8 | -3%, cut 10/10 | -16%, cut 9/9 | -11%, cut 9/9 | 65% |
| `consensus_trend` | -4%, cut 9/9 | -13%, cut 10/10 | -6%, cut 10/10 | -10%, cut 9/10 | 99% |
| `consensus_lev` (lev) | -18%, cut 10/10 | -30%, cut 10/10 | -18%, cut 10/10 | -23%, cut 9/10 | 76% |
| `consensus_calls` | -8%, cut 10/10 | -18%, cut 10/10 | -7%, cut 10/10 | -16%, cut 9/9 | 74% |
| `consensus_lev_braked` (lev) | -15%, cut 10/10 | -27%, cut 10/10 | -17%, cut 10/10 | -22%, cut 9/10 | 76% |
| `consensus_slow` | -0%, cut 4/4 | -18%, cut 10/10 | -4%, cut 7/7 | -10%, cut 9/9 | 52% |
| `consensus_itm_calls` | -22%, cut 10/10 | -23%, cut 10/10 | -18%, cut 10/10 | -23%, cut 10/10 | 74% |
| `hold SPY` | -66%, cut 0/10 | -40%, cut 0/10 | -36%, cut 0/10 | -31%, cut 0/10 | 100% |
| `hold QQQ` | -67%, cut 0/10 | -39%, cut 0/10 | -42%, cut 0/10 | -44%, cut 0/10 | 100% |
| `hold TQQQ` (lev) | -98%, cut 0/10 | -83%, cut 0/10 | -84%, cut 0/10 | -87%, cut 0/10 | 100% |
| `zoo_equal_weight` | -32%, cut 8/10 | -24%, cut 9/10 | -21%, cut 8/10 | -19%, cut 8/10 | 73% |

## Method

- Generator: `crates/bm-lab/src/stress.rs`. Daily log return of each series = market beta x market + tech beta x tech + commodity beta x commodities - duration x change in the 10-year yield - bill duration x change in the bill yield - credit duration x change in the high-yield spread + carry + idiosyncratic noise. Each phase of a scenario fixes the total move of the three return factors and the end level of the yields and the spread; the factor noise in a phase is demeaned so every seed hits the same phase endpoints, while each fund's idiosyncratic noise is a random walk (not demeaned). Phase vol sets factor vol; idiosyncratic and commodity vol scale with its square root.
- Bonds: TLT duration 17, IEF 7.5, AGG 6, SHY 1.9 to the bill yield, HYG 4 to yields and 4 to the spread plus 0.15 market beta; each earns its yield as carry. Gold: 0.3 commodity beta, duration 5 (rises when yields fall). DBC loses 2% a year to roll. Financials, small caps, REITs and HYG lose when the spread widens. Semiconductor funds and stocks carry tech betas of 1.4 to 1.7, QQQ 0.6, SPY 0.2, value and defensive funds -0.1.
- Leveraged funds: k x the index's daily simple return (open, high and low too), less 0.95% a year and (k - 1) x the bill yield; a fund that would go below zero sits at $0.0001. ^VIX = 1.1 x EWMA(0.94) vol of SPY + 2.5 (9 to 85). ^VIX3M prices three months of variance: 35% the same fast EWMA, 45% a slow EWMA(0.985) of the same SPY returns, 20% a long-run 18% vol, plus 2.5 points and a term premium of its own (AR(1) around 1.8 points, 0.97 a bar, 0.25-point shocks), 10 to 75. The curve inverts when vol jumps faster than the slow average follows (the start of a crash), is back in contango while the VIX is still high once it has caught up, and the crossing moves with the premium. RSP (equal-weight S&P, for the blends' breadth signal) has 1.05 market beta, -0.05 tech, 0.5 credit duration.
- Crash window: the crash asset's (SPY; QQQ in the tech crash) highest close before its lowest close after trading starts. Beta before the peak: daily returns over up to 63 bars ending at the peak; near the trough: the last third of the window, 5 to 21 bars. `zoo_equal_weight` is a daily-rebalanced equal weight of every strategy row (the zoo's best-Sharpe method), computed here, not the shipped `bm-blend` code.
- Strategies that trade puts are left out (`bm_blend::uses_puts`); option strategies left price calls with the synthetic Black-Scholes model.
- Time in market: share of bars holding any position (a rule 10% invested counts as in), over the whole run.
- Limits: returns are normal within a phase (no overnight gaps or fat-tailed days beyond the phase vol), stock-bond correlation comes only from the phase targets (2008 opposite, 2022 together), and ^VIX3M is still a model of the VIX's own realised vol, not an option market: no skew, no supply shocks, so VIX term-structure rules may still read a cleaner signal than real data gives (`vix_term_structure` failed the real walk-forward lab). Mean-reversion rules often look safe here because they are in cash most of the time; check time in market before reading their crash rows as skill.
- Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress` (a few seconds).

Symbols with the generic stock profile (not in the table): ABT, ADBE, AMGN, AXP, BA, BAC, BIIB, C, CAT, CMCSA, COP, COST, CSCO, CURE, CVX, DIS, DRN, DUK, FAS, GE, GS, HD, HON, IBM, INTC, KO, LLY, LOW, MCD, MMM, MRK, MSTR, NEE, NKE, NVAX, ORCL, PEP, PFE, QCOM, REGN, SMH, SO, SRPT, T, TGT, TXN, UGL, UPS, UTSL, VRTX, VZ, WFC, WMT.

First synthetic bar: 2050-01-03 (dates are placeholders far from real data).
