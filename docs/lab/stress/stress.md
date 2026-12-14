# Stress test on SYNTHETIC crash scenarios

**Not market data.** Every price here comes from `bm-lab stress`, a seeded five-factor model (market, tech, rates, commodities, credit) shaped like past crashes. It shows how each rule reacts to a crash of a given shape, not what it would have earned. Real crashes have gaps, liquidity holes and correlation breaks this model does not have, and the shapes were chosen by hand. 10 seeds per scenario (seed 1 upward); numbers are medians across seeds unless marked worst. Default parameters, 2 bps slippage, trading from 126 bars before each scenario starts.

## Crash guard

9 strategies have an optional crash guard (`guard`, off by default; `crates/bm-backtest/src/strategies/guard.rs`): `high52_momentum`, `iv_rank_covered_call`, `daily_momentum`, `daily_reversal`, `breakout_runner`, `gap_go`, `momentum_calls`, `lev_rotation`, `lev_dual_momentum`. Each ran again at **guard 1** (market signals: to cash while an equal-weight index of its symbols is below its 200-bar SMA or ^VIX is above 35 or above ^VIX3M; scaled down while the index's 20-bar vol is above the 90th percentile of its past year) and **guard 2** (also an equity drawdown stop: 25% below the peak, then 21 bars in cash), through the same worlds and seeds as the default rows. The thresholds are the guard's round-number defaults, not fitted. Guard 0 was run, not copied: it reproduced the default row exactly in 540 of 540 strategy-scenario-seed runs. Two things flatter the guard here: the synthetic ^VIX is a function of the synthetic SPY's own volatility (a cleaner signal than the real one), and the model has no overnight gaps, so exits and the drawdown stop fill near the prices that triggered them. Read these as the most the guard could do, not what it will do.

**Conclusions** (median of seeds unless counted)

- **Blow-ups** (runs with a drawdown of 75% or more, of 60 per strategy across the 6 scenarios), unguarded / guard 1 / guard 2: all 9 together 245 / 27 / 18; `high52_momentum` 10 / 0 / 0, `iv_rank_covered_call` 24 / 0 / 0, `daily_momentum` 46 / 8 / 4, `daily_reversal` 41 / 1 / 2, `breakout_runner` 30 / 3 / 1, `gap_go` 16 / 0 / 0, `momentum_calls` 37 / 7 / 3, `lev_rotation` 21 / 8 / 8, `lev_dual_momentum` 20 / 0 / 0.
- **Still blew up at guard 2**: `daily_momentum` (steady_bull 1/10, sideways_chop 3/10), `daily_reversal` (v_crash_2020 1/10, tech_crash 1/10), `breakout_runner` (sideways_chop 1/10), `momentum_calls` (steady_bull 1/10, sideways_chop 2/10), `lev_rotation` (v_crash_2020 1/10, sideways_chop 7/10).
- **Crash-window loss** (median across the 4 crash shapes of the median return from the crash asset's peak to its trough), unguarded / guard 1 / guard 2: `high52_momentum` -48% / -6% / -6%, `iv_rank_covered_call` -75% / -9% / -8%, `daily_momentum` -85% / -13% / -10%, `daily_reversal` -82% / -3% / -3%, `breakout_runner` -49% / -9% / -5%, `gap_go` -56% / +1% / +1%, `momentum_calls` -61% / -8% / -10%, `lev_rotation` -40% / -9% / -4%, `lev_dual_momentum` -39% / -3% / -2%.
- **Cost in the steady bull** (SPY +44%; whipsaw: return over the whole run), unguarded / guard 1 / guard 2: `high52_momentum` +18% / +11% / +11%, `iv_rank_covered_call` +80% / +42% / +43%, `daily_momentum` +69% / +1% / +6%, `daily_reversal` +10% / -11% / -3%, `breakout_runner` +34% / +15% / +18%, `gap_go` -6% / -2% / -2%, `momentum_calls` -59% / -45% / -44%, `lev_rotation` +21% / +35% / +51%, `lev_dual_momentum` +36% / +10% / +22%. Guard 1 gave up more than 5 points in 6 of 9.
- **Cost in the sideways chop** (SPY +8%; whipsaw: return over the whole run), unguarded / guard 1 / guard 2: `high52_momentum` -62% / -36% / -32%, `iv_rank_covered_call` -9% / -47% / -41%, `daily_momentum` -66% / -59% / -45%, `daily_reversal` -39% / -35% / -39%, `breakout_runner` -53% / -55% / -57%, `gap_go` +7% / -8% / -6%, `momentum_calls` -81% / -66% / -60%, `lev_rotation` -74% / -69% / -72%, `lev_dual_momentum` -68% / -34% / -35%. Guard 1 gave up more than 5 points in 2 of 9.
- **Where both guard levels lowered the median return by more than 5 points** (unguarded to guard 1 / guard 2, whole run): `high52_momentum` steady_bull +18% to +11% / +11%, `iv_rank_covered_call` steady_bull +80% to +42% / +43%, `iv_rank_covered_call` sideways_chop -9% to -47% / -41%, `daily_momentum` steady_bull +69% to +1% / +6%, `daily_reversal` steady_bull +10% to -11% / -3%, `breakout_runner` steady_bull +34% to +15% / +18%, `gap_go` sideways_chop +7% to -8% / -6%, `momentum_calls` v_crash_2020 +3% to -16% / -24%, `lev_rotation` v_crash_2020 +15% to +1% / -11%, `lev_dual_momentum` steady_bull +36% to +10% / +22%, `lev_dual_momentum` slow_crash_2008 +104% to +33% / +31%.
- **Verdict per strategy**, from the log-wealth change of the median whole-run return: the mean over the crash scenarios against the costlier of the calm ones (the runs are 1.5 to 3 years long, so a break-even counts runs, not years; under 2 runs per crash is marked marginal, since crashes this deep are rarer than that):
  - `high52_momentum`: guard 1 helps (crash run +0.59 log points, steady bull run -0.07: pays at one crash per 9.0 such runs); guard 2 helps (crash run +0.59 log points, steady bull run -0.07: pays at one crash per 9.0 such runs); but at guard 2 it still lost 32% in the sideways chop.
  - `iv_rank_covered_call`: guard 1 marginal (crash run +0.71 log points, sideways chop run -0.54: pays only if a crash comes at least once per 1.3 such runs); guard 2 marginal (crash run +0.70 log points, sideways chop run -0.44: pays only if a crash comes at least once per 1.6 such runs); but at guard 2 it still lost 41% in the sideways chop.
  - `daily_momentum`: guard 1 helps (crash run +1.34 log points, steady bull run -0.51: pays at one crash per 2.6 such runs); guard 2 helps (crash run +1.43 log points, steady bull run -0.46: pays at one crash per 3.1 such runs); but at guard 2 it still blew up in 4 of 60 runs and lost 45% in the sideways chop.
  - `daily_reversal`: guard 1 helps (crash run +1.37 log points, steady bull run -0.22: pays at one crash per 6.2 such runs); guard 2 helps (crash run +1.29 log points, steady bull run -0.12: pays at one crash per 10.5 such runs); but at guard 2 it still blew up in 2 of 60 runs, lost 3% in the steady bull and lost 39% in the sideways chop.
  - `breakout_runner`: guard 1 helps (crash run +0.59 log points, steady bull run -0.15: pays at one crash per 3.9 such runs); guard 2 helps (crash run +0.59 log points, steady bull run -0.12: pays at one crash per 4.8 such runs); but at guard 2 it still blew up in 1 of 60 runs and lost 57% in the sideways chop.
  - `gap_go`: guard 1 helps (crash run +0.68 log points, sideways chop run -0.15: pays at one crash per 4.6 such runs); guard 2 helps (crash run +0.67 log points, sideways chop run -0.13: pays at one crash per 5.2 such runs); but at guard 2 it still lost 2% in the steady bull and lost 6% in the sideways chop.
  - `momentum_calls`: guard 1 helps at no cost in the calm runs (crash run +0.59 log points); guard 2 helps at no cost in the calm runs (crash run +0.54 log points); but at guard 2 it still blew up in 3 of 60 runs, lost 44% in the steady bull and lost 60% in the sideways chop.
  - `lev_rotation`: guard 1 helps at no cost in the calm runs (crash run +0.16 log points); guard 2 helps at no cost in the calm runs (crash run +0.13 log points); but at guard 2 it still blew up in 8 of 60 runs and lost 72% in the sideways chop.
  - `lev_dual_momentum`: guard 1 marginal (crash run +0.26 log points, steady bull run -0.21: pays only if a crash comes at least once per 1.3 such runs); guard 2 marginal (crash run +0.20 log points, steady bull run -0.11: pays only if a crash comes at least once per 1.8 such runs); but at guard 2 it still lost 35% in the sideways chop.

**Blow-up seeds** (of 10; drawdown of 75% or more), unguarded / guard 1 / guard 2

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash | total |
|---|---|---|---|---|---|---|---|
| `high52_momentum` | 0 / 0 / 0 | 10 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 10 / 0 / 0 |
| `iv_rank_covered_call` | 0 / 0 / 0 | 10 / 0 / 0 | 2 / 0 / 0 | 6 / 0 / 0 | 0 / 0 / 0 | 6 / 0 / 0 | 24 / 0 / 0 |
| `daily_momentum` | 0 / 1 / 1 | 10 / 0 / 0 | 8 / 0 / 0 | 9 / 0 / 0 | 9 / 5 / 3 | 10 / 2 / 0 | 46 / 8 / 4 |
| `daily_reversal` | 0 / 0 / 0 | 10 / 0 / 0 | 10 / 1 / 1 | 8 / 0 / 0 | 4 / 0 / 0 | 9 / 0 / 1 | 41 / 1 / 2 |
| `breakout_runner` | 1 / 0 / 0 | 9 / 0 / 0 | 4 / 0 / 0 | 4 / 0 / 0 | 6 / 3 / 1 | 6 / 0 / 0 | 30 / 3 / 1 |
| `gap_go` | 0 / 0 / 0 | 8 / 0 / 0 | 3 / 0 / 0 | 1 / 0 / 0 | 2 / 0 / 0 | 2 / 0 / 0 | 16 / 0 / 0 |
| `momentum_calls` | 4 / 0 / 1 | 8 / 0 / 0 | 1 / 0 / 0 | 6 / 0 / 0 | 9 / 4 / 2 | 9 / 3 / 0 | 37 / 7 / 3 |
| `lev_rotation` | 1 / 0 / 0 | 4 / 0 / 0 | 1 / 0 / 1 | 1 / 0 / 0 | 9 / 7 / 7 | 5 / 1 / 0 | 21 / 8 / 8 |
| `lev_dual_momentum` | 0 / 0 / 0 | 2 / 0 / 0 | 8 / 0 / 0 | 0 / 0 / 0 | 10 / 0 / 0 | 0 / 0 / 0 | 20 / 0 / 0 |

**Crash-window return** (crash asset's peak to trough), unguarded / guard 1 / guard 2

| strategy | slow_crash_2008 | v_crash_2020 | rates_2022 | tech_crash |
|---|---|---|---|---|
| crash asset | SPY -65% | SPY -41% | SPY -36% | QQQ -44% |
| `high52_momentum` | -80% / -6% / -6% | -43% / -1% / -1% | -52% / -7% / -7% | -44% / -5% / -5% |
| `iv_rank_covered_call` | -96% / -14% / -14% | -71% / -0% / -0% | -73% / -10% / -10% | -76% / -9% / -7% |
| `daily_momentum` | -99% / -26% / -19% | -84% / +0% / +0% | -79% / -12% / -7% | -85% / -15% / -14% |
| `daily_reversal` | -95% / -3% / -3% | -80% / +0% / +0% | -84% / -3% / -3% | -75% / -6% / -12% |
| `breakout_runner` | -78% / -10% / -10% | -39% / +0% / +0% | -59% / -8% / -8% | -33% / -14% / -3% |
| `gap_go` | -75% / -0% / -0% | -61% / +0% / +0% | -37% / +2% / +2% | -51% / +1% / +1% |
| `momentum_calls` | -73% / -15% / -13% | -15% / +0% / +0% | -60% / -11% / -11% | -62% / -6% / -9% |
| `lev_rotation` | -40% / -22% / -21% | -7% / -2% / +0% | -40% / -11% / -4% | -43% / -7% / -3% |
| `lev_dual_momentum` | +3% / -9% / -9% | -76% / +0% / +0% | -34% / -3% / -3% | -44% / -4% / -1% |

**Return over the whole run**, unguarded / guard 1 / guard 2

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|
| hold SPY | +44% | -32% | +39% | -9% | +8% | +13% |
| `high52_momentum` | +18% / +11% / +11% | -69% / +1% / +1% | -19% / +7% / +7% | -48% / -10% / -10% | -62% / -36% / -32% | -35% / -4% / -4% |
| `iv_rank_covered_call` | +80% / +42% / +43% | -75% / +40% / +40% | +75% / +134% / +98% | -39% / +27% / +29% | -9% / -47% / -41% | -17% / -7% / +1% |
| `daily_momentum` | +69% / +1% / +6% | -95% / -1% / +3% | +95% / +134% / +109% | -69% / +2% / +6% | -66% / -59% / -45% | -79% / -46% / -18% |
| `daily_reversal` | +10% / -11% / -3% | -89% / -1% / -5% | -24% / +77% / +83% | -70% / +23% / +4% | -39% / -35% / -39% | -64% / -2% / -14% |
| `breakout_runner` | +34% / +15% / +18% | -66% / +21% / +8% | -2% / +20% / +3% | -35% / +7% / +3% | -53% / -55% / -57% | -54% / -31% / -6% |
| `gap_go` | -6% / -2% / -2% | -72% / +13% / -3% | -7% / +18% / +18% | -46% / -0% / -0% | +7% / -8% / -6% | -47% / -16% / -7% |
| `momentum_calls` | -59% / -45% / -44% | -75% / -28% / -24% | +3% / -16% / -24% | -54% / -15% / -14% | -81% / -66% / -60% | -76% / -43% / -52% |
| `lev_rotation` | +21% / +35% / +51% | -4% / -10% / +15% | +15% / +1% / -11% | +1% / +40% / +17% | -74% / -69% / -72% | -56% / -26% / -31% |
| `lev_dual_momentum` | +36% / +10% / +22% | +104% / +33% / +31% | -28% / +92% / +53% | -21% / +13% / +17% | -68% / -34% / -35% | -1% / +12% / +8% |

**Max drawdown**, unguarded / guard 1 / guard 2 (time in market in steady_bull in brackets)

| strategy | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|
| `high52_momentum` | -24% / -20% / -20% (100% / 68% / 67%) | -81% / -20% / -20% | -45% / -19% / -19% | -56% / -19% / -19% | -66% / -44% / -44% | -50% / -22% / -22% |
| `iv_rank_covered_call` | -36% / -31% / -33% (100% / 64% / 62%) | -96% / -40% / -39% | -71% / -29% / -32% | -76% / -29% / -27% | -52% / -61% / -56% | -77% / -39% / -35% |
| `daily_momentum` | -67% / -60% / -57% (77% / 50% / 42%) | -99% / -46% / -43% | -86% / -45% / -46% | -85% / -40% / -36% | -84% / -75% / -68% | -90% / -66% / -53% |
| `daily_reversal` | -55% / -47% / -41% (36% / 22% / 21%) | -97% / -43% / -46% | -85% / -36% / -32% | -87% / -33% / -29% | -68% / -53% / -50% | -91% / -50% / -49% |
| `breakout_runner` | -53% / -47% / -44% (50% / 37% / 35%) | -88% / -46% / -42% | -75% / -51% / -51% | -70% / -33% / -33% | -76% / -69% / -65% | -76% / -59% / -47% |
| `gap_go` | -32% / -26% / -26% (8% / 6% / 5%) | -86% / -26% / -26% | -72% / -23% / -23% | -53% / -15% / -15% | -42% / -31% / -30% | -64% / -31% / -30% |
| `momentum_calls` | -72% / -64% / -61% (75% / 52% / 44%) | -86% / -50% / -46% | -61% / -53% / -49% | -77% / -46% / -43% | -86% / -73% / -69% | -87% / -60% / -65% |
| `lev_rotation` | -57% / -54% / -51% (66% / 51% / 45%) | -68% / -50% / -45% | -51% / -50% / -56% | -59% / -38% / -38% | -86% / -79% / -77% | -75% / -60% / -55% |
| `lev_dual_momentum` | -44% / -42% / -40% (81% / 53% / 49%) | -57% / -32% / -29% | -81% / -33% / -32% | -59% / -31% / -29% | -81% / -52% / -47% | -58% / -38% / -36% |

## Blends

24 allocating blends through the same worlds: the app's 12 allocator templates (`bm_blend::templates`, the list the app serves), the zoo's 10 exported blends (each published zoo construction and fold-blend proof recipe as an always-on blend of its last-year picks, `docs/lab/zoo/blends`) and 2 family-balanced sets standing in for the study's method (no daily export: the top two no-put rows by CAGR in each family of the zoo leaderboard, equal money per family, uncapped and capped). Each runs with the app's allocating-blend engine (`bm_blend::alloc::run`); its members are its own sleeves run alone on the same world. A blend **protected** in a crash when its median crash-window loss was under half of the crash asset's; it **blew up** when a seed's drawdown reached 75%. Single stocks outside the profile table (most zoo and study picks) get the generic high-beta stock profile, so those blends are tested on stand-ins, not their names.

**Conclusions**

- **Steady bull** (SPY +44%): 0 of 24 blends beat SPY's median return; best `levered-trend-rider` (+41%), `proof-aggressive-stock-only` (+34%), `guarded-aggressive` (+30%); worst `zoo-top-cagr` (+15%), `momentum-basket` (+15%), `call-overwriter` (+11%). Blew up: none.
- **2008-like slow crash** (SPY -65% over the crash window, max drawdown -65%): 18 of 24 blends protected without a blow-up: `guarded-core-and-satellite-60-40` (-4%), `guarded-aggressive` (-8%), `credit-confirmed-trend` (-9%), `family-balanced-aggressive` (-9%), `risk-balanced-momentum` (-13%), `core-and-satellite-60-40` (-13%), `capped-family-balanced` (-14%), `momentum-basket` (-17%), `call-overwriter` (-18%), `zoo-corr-greedy` (-19%), `zoo-risk-parity` (-19%), `aggressive-with-diversified-risk-off` (-21%), `proof-balanced` (-22%), `zoo-inverse-vol` (-22%), `three-state-market-regime` (-23%), `zoo-top-sharpe` (-24%), `levered-trend-rider` (-24%), `zoo-momentum-tilt` (-26%). Blew up: none.
- **2020-like V crash** (SPY -41% over the crash window, max drawdown -41%): 9 of 24 blends protected without a blow-up: `guarded-aggressive` (-1%), `aggressive-with-diversified-risk-off` (-8%), `guarded-core-and-satellite-60-40` (-15%), `call-overwriter` (-17%), `zoo-risk-parity` (-18%), `zoo-corr-greedy` (-18%), `zoo-inverse-vol` (-19%), `zoo-top-sharpe` (-19%), `proof-balanced` (-20%). Blew up: none.
- **2022-like stock and bond selloff** (SPY -36% over the crash window, max drawdown -36%): 9 of 24 blends protected without a blow-up: `zoo-risk-parity` (-11%), `zoo-corr-greedy` (-12%), `guarded-core-and-satellite-60-40` (-12%), `proof-balanced` (-12%), `zoo-inverse-vol` (-13%), `zoo-top-sharpe` (-13%), `guarded-aggressive` (-15%), `zoo-momentum-tilt` (-16%), `call-overwriter` (-16%). Blew up: none.
- **Sideways chop** (SPY +9%): 0 of 24 blends beat SPY's median return; best `zoo-corr-greedy` (+3%), `zoo-risk-parity` (+0%), `zoo-inverse-vol` (-3%); worst `levered-trend-rider` (-48%), `guarded-aggressive` (-53%), `aggressive-with-diversified-risk-off` (-55%). Blew up: `levered-trend-rider` (2/10), `aggressive-with-diversified-risk-off` (2/10), `guarded-aggressive` (1/10).
- **Tech-only crash** (QQQ crash; SPY +13% return, -33% max drawdown): 11 of 24 blends had a shallower median drawdown than SPY and no blow-up: `family-balanced-aggressive`, `core-and-satellite-60-40`, `guarded-core-and-satellite-60-40`, `proof-aggressive`, `proof-balanced`, `zoo-corr-greedy`, `zoo-inverse-vol`, `zoo-momentum-tilt`, `zoo-risk-parity`, `zoo-top-sharpe`, `study-family-balanced-capped`. Blew up: none.
- **By shape** (median across the shape's blends of their median crash-window return; full-run return where there is no crash; blew up = blends with a blow-up seed): *regime switch, leveraged risk-on* (5): steady_bull +17%, slow_crash_2008 -17%, v_crash_2020 -37%, rates_2022 -32%, sideways_chop -37% (1 blew up), tech_crash -28%; *regime switch, calls* (1): steady_bull +11%, slow_crash_2008 -18%, v_crash_2020 -17%, rates_2022 -16%, sideways_chop -27%, tech_crash -22%; *regime switch, family-balanced* (2): steady_bull +25%, slow_crash_2008 -12%, v_crash_2020 -35%, rates_2022 -24%, sideways_chop -20%, tech_crash -27%; *regime switch, diversified risk-off* (2): steady_bull +30%, slow_crash_2008 -14%, v_crash_2020 -4%, rates_2022 -25%, sideways_chop -54% (2 blew up), tech_crash -18%; *core and satellite* (2): steady_bull +26%, slow_crash_2008 -8%, v_crash_2020 -21%, rates_2022 -18%, sideways_chop -27%, tech_crash -14%; *always on, zoo picks* (10): steady_bull +18%, slow_crash_2008 -25%, v_crash_2020 -20%, rates_2022 -14%, sideways_chop -5%, tech_crash -15%; *always on, family-balanced picks* (2): steady_bull +25%, slow_crash_2008 -37%, v_crash_2020 -28%, rates_2022 -26%, sideways_chop -25%, tech_crash -28%.
- **Against their own members**: a blend's median max drawdown was below the median of its members' in 107 of 144 blend-scenario cells, and below its shallowest member's in 5. Mixing helps most when the members fall at different times; members that all hold the same crash asset fall together.
- **2020-like V crash, defensive shapes**: SPY -41% over the crash window. `core-and-satellite-60-40` -27% over the crash window, -32% max drawdown, 0 blow-ups (members' median -19%; weakest members daily_momentum -84%, trend_ensemble on TQQQ (target_vol=0.00) -52%, diversified_dual_momentum -37%); `aggressive-with-diversified-risk-off` -8% over the crash window, -30% max drawdown, 0 blow-ups (members' median -18%; weakest members daily_momentum -84%, trend_ensemble on TQQQ (target_vol=0.00) -52%, levered_trend -27%); `guarded-aggressive` -1% over the crash window, -33% max drawdown, 0 blow-ups (members' median -1%; weakest members managed_futures_trend -2%, lev_rotation (guard=1.00) -2%, high52_momentum (guard=1.00) -1%); `guarded-core-and-satellite-60-40` -15% over the crash window, -22% max drawdown, 0 blow-ups (members' median -3%; weakest members diversified_dual_momentum -37%, dual_momentum -36%, vaa_breadth -22%). The leveraged regime switches: median -37%.

**Return / max drawdown, crash-window return in brackets** (median of seeds; `!` = a blow-up in some seed)

| blend | shape | sleeves | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|---|---|
| `levered-trend-rider` | regime switch, leveraged risk-on | 4 | +41% / -35% | +32% / -44% (-24%) | +49% / -47% (-39%) | -11% / -53% (-44%) | -48% / -65% ! | -23% / -55% (-39%) |
| `call-overwriter` | regime switch, calls | 3 | +11% / -20% | +2% / -28% (-18%) | +23% / -21% (-17%) | -1% / -21% (-16%) | -27% / -41% | -14% / -34% (-22%) |
| `momentum-basket` | regime switch, leveraged risk-on | 4 | +15% / -29% | +7% / -33% (-17%) | -10% / -47% (-37%) | -19% / -41% (-32%) | -45% / -55% | -21% / -40% (-24%) |
| `risk-balanced-momentum` | regime switch, leveraged risk-on | 4 | +16% / -22% | +4% / -27% (-13%) | -15% / -43% (-36%) | -25% / -35% (-28%) | -37% / -47% | -22% / -38% (-28%) |
| `three-state-market-regime` | regime switch, leveraged risk-on | 6 | +19% / -28% | +56% / -28% (-23%) | +44% / -42% (-37%) | -24% / -45% (-33%) | -35% / -51% | -26% / -49% (-36%) |
| `credit-confirmed-trend` | regime switch, leveraged risk-on | 4 | +17% / -23% | +35% / -23% (-9%) | +17% / -43% (-37%) | -12% / -38% (-29%) | -24% / -44% | -6% / -37% (-25%) |
| `family-balanced-aggressive` | regime switch, family-balanced | 11 | +27% / -18% | +29% / -20% (-9%) | +15% / -36% (-33%) | -7% / -32% (-25%) | -13% / -33% | +7% / -31% (-26%) |
| `capped-family-balanced` | regime switch, family-balanced | 11 | +24% / -21% | +1% / -26% (-14%) | -4% / -41% (-37%) | -24% / -35% (-23%) | -27% / -43% | -11% / -39% (-28%) |
| `core-and-satellite-60-40` | core and satellite | 11 | +27% / -19% | +35% / -23% (-13%) | +25% / -32% (-27%) | -5% / -30% (-23%) | -25% / -42% | -8% / -31% (-20%) |
| `aggressive-with-diversified-risk-off` | regime switch, diversified risk-off | 6 | +30% / -38% | +35% / -46% (-21%) | +108% / -30% (-8%) | -0% / -45% (-35%) | -55% / -71% ! | -9% / -48% (-30%) |
| `guarded-aggressive` | regime switch, diversified risk-off | 7 | +30% / -34% | +25% / -32% (-8%) | +51% / -33% (-1%) | +12% / -29% (-15%) | -53% / -69% ! | -26% / -41% (-6%) |
| `guarded-core-and-satellite-60-40` | core and satellite | 11 | +24% / -20% | +29% / -16% (-4%) | +33% / -22% (-15%) | +0% / -22% (-12%) | -29% / -41% | -5% / -22% (-7%) |
| `proof-aggressive-stock-only` | always on, zoo picks | 5 | +34% / -20% | -11% / -51% (-47%) | +22% / -34% (-32%) | -11% / -34% (-29%) | -5% / -35% | +9% / -39% (-31%) |
| `proof-aggressive` | always on, zoo picks | 5 | +29% / -18% | -6% / -42% (-37%) | +13% / -24% (-22%) | -10% / -30% (-24%) | -17% / -29% | +3% / -32% (-22%) |
| `proof-balanced` | always on, zoo picks | 10 | +17% / -7% | -7% / -24% (-22%) | +2% / -21% (-20%) | -2% / -14% (-12%) | -8% / -16% | +2% / -16% (-13%) |
| `zoo-concentrated` | always on, zoo picks | 4 | +26% / -20% | -12% / -44% (-39%) | +21% / -27% (-22%) | -12% / -33% (-27%) | -4% / -31% | +10% / -35% (-27%) |
| `zoo-corr-greedy` | always on, zoo picks | 10 | +21% / -9% | -4% / -20% (-19%) | +12% / -19% (-18%) | +0% / -16% (-12%) | +3% / -11% | +8% / -15% (-13%) |
| `zoo-inverse-vol` | always on, zoo picks | 10 | +17% / -6% | -9% / -23% (-22%) | +3% / -19% (-19%) | -3% / -14% (-13%) | -3% / -13% | +5% / -13% (-11%) |
| `zoo-momentum-tilt` | always on, zoo picks | 10 | +17% / -10% | -14% / -31% (-26%) | +3% / -23% (-21%) | -5% / -17% (-16%) | -15% / -23% | -1% / -20% (-16%) |
| `zoo-risk-parity` | always on, zoo picks | 10 | +17% / -7% | -6% / -22% (-19%) | +3% / -18% (-18%) | -1% / -12% (-11%) | +0% / -11% | +5% / -11% (-9%) |
| `zoo-top-cagr` | always on, zoo picks | 10 | +15% / -25% | -17% / -45% (-42%) | +13% / -26% (-21%) | -13% / -40% (-33%) | -32% / -42% | -10% / -42% (-30%) |
| `zoo-top-sharpe` | always on, zoo picks | 10 | +18% / -7% | -10% / -24% (-24%) | +3% / -20% (-19%) | -3% / -14% (-13%) | -5% / -16% | +4% / -14% (-12%) |
| `study-family-balanced-top-2-per-family` | always on, family-balanced picks | 12 | +26% / -18% | -14% / -43% (-40%) | +21% / -31% (-29%) | -12% / -31% (-27%) | -26% / -39% | -4% / -34% (-30%) |
| `study-family-balanced-capped` | always on, family-balanced picks | 12 | +23% / -18% | -6% / -37% (-34%) | +16% / -30% (-27%) | -11% / -30% (-25%) | -24% / -38% | -5% / -30% (-27%) |

**Steady bull: against SPY (+44% / -15%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +41% / -35% | 4/10 ret, 0/10 DD | +56% / -35% | -16% / -74% | 0 | 4/10 |
| `call-overwriter` | +11% / -20% | 0/10 ret, 0/10 DD | +23% / -24% | -13% / -66% | 0 | 7/10 |
| `momentum-basket` | +15% / -29% | 2/10 ret, 0/10 DD | +21% / -24% | -16% / -76% | 0 | 1/10 |
| `risk-balanced-momentum` | +16% / -22% | 0/10 ret, 1/10 DD | +20% / -23% | -16% / -46% | 0 | 6/10 |
| `three-state-market-regime` | +19% / -28% | 2/10 ret, 0/10 DD | +32% / -26% | -13% / -74% | 0 | 3/10 |
| `credit-confirmed-trend` | +17% / -23% | 2/10 ret, 0/10 DD | +21% / -28% | -16% / -66% | 0 | 6/10 |
| `family-balanced-aggressive` | +27% / -18% | 1/10 ret, 1/10 DD | +26% / -21% | -9% / -71% | 0 | 7/10 |
| `capped-family-balanced` | +24% / -21% | 1/10 ret, 0/10 DD | +26% / -21% | -9% / -71% | 0 | 4/10 |
| `core-and-satellite-60-40` | +27% / -19% | 2/10 ret, 3/10 DD | +18% / -15% | -7% / -74% | 0 | 2/10 |
| `aggressive-with-diversified-risk-off` | +30% / -38% | 4/10 ret, 0/10 DD | +21% / -22% | -10% / -74% | 0 | 0/10 |
| `guarded-aggressive` | +30% / -34% | 3/10 ret, 0/10 DD | +7% / -20% | -10% / -77% | 0 | 1/10 |
| `guarded-core-and-satellite-60-40` | +24% / -20% | 1/10 ret, 1/10 DD | +14% / -15% | -7% / -77% | 0 | 0/10 |
| `proof-aggressive-stock-only` | +34% / -20% | 4/10 ret, 2/10 DD | +40% / -33% | -25% / -58% | 0 | 10/10 |
| `proof-aggressive` | +29% / -18% | 2/10 ret, 4/10 DD | +25% / -29% | -14% / -58% | 0 | 10/10 |
| `proof-balanced` | +17% / -7% | 0/10 ret, 10/10 DD | +10% / -15% | -3% / -46% | 0 | 10/10 |
| `zoo-concentrated` | +26% / -20% | 2/10 ret, 3/10 DD | +17% / -31% | -14% / -58% | 0 | 10/10 |
| `zoo-corr-greedy` | +21% / -9% | 0/10 ret, 10/10 DD | +16% / -13% | -5% / -54% | 0 | 9/10 |
| `zoo-inverse-vol` | +17% / -6% | 0/10 ret, 10/10 DD | +14% / -13% | -3% / -46% | 0 | 10/10 |
| `zoo-momentum-tilt` | +17% / -10% | 0/10 ret, 10/10 DD | +14% / -13% | -3% / -46% | 0 | 10/10 |
| `zoo-risk-parity` | +17% / -7% | 0/10 ret, 10/10 DD | +14% / -13% | -3% / -46% | 0 | 10/10 |
| `zoo-top-cagr` | +15% / -25% | 0/10 ret, 0/10 DD | +21% / -42% | -17% / -91% | 1 | 10/10 |
| `zoo-top-sharpe` | +18% / -7% | 0/10 ret, 10/10 DD | +14% / -13% | -3% / -46% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +26% / -18% | 2/10 ret, 3/10 DD | +22% / -26% | -13% / -66% | 0 | 10/10 |
| `study-family-balanced-capped` | +23% / -18% | 1/10 ret, 4/10 DD | +20% / -26% | -13% / -66% | 0 | 10/10 |

**2008-like slow crash: against SPY (-32% / -65%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +32% / -44% | 10/10 ret, 10/10 DD | -7% / -65% | -18% / -100% | 1 | 10/10 |
| `call-overwriter` | +2% / -28% | 10/10 ret, 10/10 DD | -33% / -50% | -47% / -66% | 0 | 10/10 |
| `momentum-basket` | +7% / -33% | 10/10 ret, 10/10 DD | -50% / -67% | -18% / -95% | 2 | 10/10 |
| `risk-balanced-momentum` | +4% / -27% | 10/10 ret, 10/10 DD | -31% / -62% | -18% / -83% | 1 | 10/10 |
| `three-state-market-regime` | +56% / -28% | 10/10 ret, 10/10 DD | -28% / -57% | -18% / -100% | 1 | 10/10 |
| `credit-confirmed-trend` | +35% / -23% | 10/10 ret, 10/10 DD | -9% / -59% | -18% / -83% | 1 | 10/10 |
| `family-balanced-aggressive` | +29% / -20% | 10/10 ret, 10/10 DD | -14% / -54% | -8% / -83% | 0 | 10/10 |
| `capped-family-balanced` | +1% / -26% | 10/10 ret, 10/10 DD | -14% / -54% | -8% / -83% | 0 | 10/10 |
| `core-and-satellite-60-40` | +35% / -23% | 10/10 ret, 10/10 DD | +18% / -19% | -10% / -100% | 1 | 2/10 |
| `aggressive-with-diversified-risk-off` | +35% / -46% | 10/10 ret, 10/10 DD | +10% / -37% | -10% / -100% | 1 | 3/10 |
| `guarded-aggressive` | +25% / -32% | 10/10 ret, 10/10 DD | +15% / -21% | -10% / -73% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +29% / -16% | 10/10 ret, 10/10 DD | +20% / -19% | -10% / -67% | 0 | 9/10 |
| `proof-aggressive-stock-only` | -11% / -51% | 10/10 ret, 10/10 DD | -10% / -62% | -48% / -80% | 0 | 10/10 |
| `proof-aggressive` | -6% / -42% | 10/10 ret, 10/10 DD | -11% / -58% | -16% / -76% | 0 | 10/10 |
| `proof-balanced` | -7% / -24% | 10/10 ret, 10/10 DD | -3% / -26% | -6% / -86% | 1 | 9/10 |
| `zoo-concentrated` | -12% / -44% | 10/10 ret, 10/10 DD | -13% / -54% | -16% / -80% | 0 | 10/10 |
| `zoo-corr-greedy` | -4% / -20% | 10/10 ret, 10/10 DD | -3% / -28% | -5% / -82% | 0 | 9/10 |
| `zoo-inverse-vol` | -9% / -23% | 10/10 ret, 10/10 DD | -1% / -24% | -4% / -86% | 1 | 5/10 |
| `zoo-momentum-tilt` | -14% / -31% | 9/10 ret, 10/10 DD | -1% / -24% | -4% / -86% | 1 | 1/10 |
| `zoo-risk-parity` | -6% / -22% | 10/10 ret, 10/10 DD | -1% / -24% | -4% / -86% | 1 | 8/10 |
| `zoo-top-cagr` | -17% / -45% | 9/10 ret, 10/10 DD | -20% / -60% | -18% / -92% | 2 | 10/10 |
| `zoo-top-sharpe` | -10% / -24% | 10/10 ret, 10/10 DD | -1% / -24% | -4% / -86% | 1 | 4/10 |
| `study-family-balanced-top-2-per-family` | -14% / -43% | 10/10 ret, 10/10 DD | -13% / -50% | -20% / -86% | 2 | 9/10 |
| `study-family-balanced-capped` | -6% / -37% | 10/10 ret, 10/10 DD | -10% / -46% | -17% / -86% | 2 | 10/10 |

**2020-like V crash: against SPY (+39% / -41%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | +49% / -47% | 7/10 ret, 1/10 DD | +33% / -48% | -35% / -95% | 1 | 5/10 |
| `call-overwriter` | +23% / -21% | 0/10 ret, 10/10 DD | +21% / -37% | -30% / -48% | 0 | 10/10 |
| `momentum-basket` | -10% / -47% | 0/10 ret, 2/10 DD | -12% / -44% | -39% / -87% | 0 | 1/10 |
| `risk-balanced-momentum` | -15% / -43% | 0/10 ret, 3/10 DD | -10% / -43% | -35% / -67% | 0 | 6/10 |
| `three-state-market-regime` | +44% / -42% | 5/10 ret, 3/10 DD | +23% / -43% | -32% / -95% | 1 | 6/10 |
| `credit-confirmed-trend` | +17% / -43% | 3/10 ret, 4/10 DD | +5% / -41% | -32% / -67% | 0 | 3/10 |
| `family-balanced-aggressive` | +15% / -36% | 0/10 ret, 9/10 DD | +15% / -38% | -10% / -92% | 1 | 8/10 |
| `capped-family-balanced` | -4% / -41% | 0/10 ret, 6/10 DD | +15% / -38% | -10% / -92% | 1 | 6/10 |
| `core-and-satellite-60-40` | +25% / -32% | 2/10 ret, 10/10 DD | +11% / -28% | -7% / -95% | 1 | 3/10 |
| `aggressive-with-diversified-risk-off` | +108% / -30% | 9/10 ret, 8/10 DD | +19% / -29% | -9% / -95% | 1 | 2/10 |
| `guarded-aggressive` | +51% / -33% | 7/10 ret, 8/10 DD | +7% / -21% | -9% / -72% | 0 | 0/10 |
| `guarded-core-and-satellite-60-40` | +33% / -22% | 5/10 ret, 10/10 DD | +8% / -24% | -7% / -72% | 0 | 6/10 |
| `proof-aggressive-stock-only` | +22% / -34% | 1/10 ret, 9/10 DD | +16% / -47% | -33% / -63% | 0 | 10/10 |
| `proof-aggressive` | +13% / -24% | 0/10 ret, 10/10 DD | +5% / -37% | -10% / -63% | 0 | 9/10 |
| `proof-balanced` | +2% / -21% | 0/10 ret, 10/10 DD | +1% / -28% | -12% / -51% | 0 | 10/10 |
| `zoo-concentrated` | +21% / -27% | 2/10 ret, 10/10 DD | +13% / -41% | -10% / -63% | 0 | 10/10 |
| `zoo-corr-greedy` | +12% / -19% | 0/10 ret, 10/10 DD | +10% / -26% | -5% / -59% | 0 | 10/10 |
| `zoo-inverse-vol` | +3% / -19% | 0/10 ret, 10/10 DD | +0% / -27% | -8% / -51% | 0 | 10/10 |
| `zoo-momentum-tilt` | +3% / -23% | 0/10 ret, 10/10 DD | +0% / -27% | -8% / -51% | 0 | 8/10 |
| `zoo-risk-parity` | +3% / -18% | 0/10 ret, 10/10 DD | +0% / -27% | -8% / -51% | 0 | 10/10 |
| `zoo-top-cagr` | +13% / -26% | 3/10 ret, 10/10 DD | +16% / -47% | -12% / -85% | 0 | 10/10 |
| `zoo-top-sharpe` | +3% / -20% | 0/10 ret, 10/10 DD | +0% / -27% | -8% / -51% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | +21% / -31% | 0/10 ret, 10/10 DD | +17% / -43% | -11% / -63% | 0 | 10/10 |
| `study-family-balanced-capped` | +16% / -30% | 0/10 ret, 10/10 DD | +17% / -41% | -11% / -63% | 0 | 10/10 |

**2022-like stock and bond selloff: against SPY (-8% / -36%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -11% / -53% | 5/10 ret, 1/10 DD | -6% / -49% | -29% / -93% | 1 | 4/10 |
| `call-overwriter` | -1% / -21% | 7/10 ret, 10/10 DD | -20% / -42% | -36% / -52% | 0 | 10/10 |
| `momentum-basket` | -19% / -41% | 1/10 ret, 2/10 DD | -35% / -48% | -29% / -78% | 0 | 9/10 |
| `risk-balanced-momentum` | -25% / -35% | 1/10 ret, 4/10 DD | -27% / -45% | -29% / -67% | 0 | 10/10 |
| `three-state-market-regime` | -24% / -45% | 2/10 ret, 2/10 DD | -17% / -43% | -29% / -93% | 1 | 5/10 |
| `credit-confirmed-trend` | -12% / -38% | 4/10 ret, 4/10 DD | -13% / -46% | -27% / -67% | 0 | 9/10 |
| `family-balanced-aggressive` | -7% / -32% | 4/10 ret, 6/10 DD | -8% / -39% | -7% / -73% | 0 | 8/10 |
| `capped-family-balanced` | -24% / -35% | 3/10 ret, 5/10 DD | -8% / -39% | -7% / -73% | 0 | 7/10 |
| `core-and-satellite-60-40` | -5% / -30% | 4/10 ret, 9/10 DD | -8% / -25% | -8% / -93% | 1 | 1/10 |
| `aggressive-with-diversified-risk-off` | -0% / -45% | 5/10 ret, 2/10 DD | +2% / -32% | -9% / -93% | 1 | 3/10 |
| `guarded-aggressive` | +12% / -29% | 7/10 ret, 6/10 DD | +0% / -24% | -9% / -73% | 0 | 3/10 |
| `guarded-core-and-satellite-60-40` | +0% / -22% | 8/10 ret, 10/10 DD | -5% / -24% | -8% / -73% | 0 | 9/10 |
| `proof-aggressive-stock-only` | -11% / -34% | 5/10 ret, 7/10 DD | -10% / -46% | -32% / -66% | 0 | 10/10 |
| `proof-aggressive` | -10% / -30% | 5/10 ret, 8/10 DD | -10% / -40% | -15% / -62% | 0 | 10/10 |
| `proof-balanced` | -2% / -14% | 8/10 ret, 10/10 DD | +1% / -17% | -4% / -64% | 0 | 10/10 |
| `zoo-concentrated` | -12% / -33% | 2/10 ret, 7/10 DD | -12% / -45% | -15% / -66% | 0 | 10/10 |
| `zoo-corr-greedy` | +0% / -16% | 8/10 ret, 10/10 DD | -2% / -21% | -4% / -66% | 0 | 10/10 |
| `zoo-inverse-vol` | -3% / -14% | 8/10 ret, 10/10 DD | +1% / -16% | -4% / -64% | 0 | 10/10 |
| `zoo-momentum-tilt` | -5% / -17% | 8/10 ret, 10/10 DD | +1% / -16% | -4% / -64% | 0 | 2/10 |
| `zoo-risk-parity` | -1% / -12% | 8/10 ret, 10/10 DD | +1% / -16% | -4% / -64% | 0 | 10/10 |
| `zoo-top-cagr` | -13% / -40% | 2/10 ret, 2/10 DD | -13% / -51% | -18% / -86% | 0 | 10/10 |
| `zoo-top-sharpe` | -3% / -14% | 8/10 ret, 10/10 DD | +1% / -16% | -4% / -64% | 0 | 9/10 |
| `study-family-balanced-top-2-per-family` | -12% / -31% | 3/10 ret, 8/10 DD | -13% / -42% | -16% / -66% | 0 | 9/10 |
| `study-family-balanced-capped` | -11% / -30% | 4/10 ret, 9/10 DD | -9% / -41% | -15% / -72% | 0 | 9/10 |

**Sideways chop: against SPY (+9% / -24%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -48% / -65% ! | 0/10 ret, 0/10 DD | -24% / -51% | -25% / -98% | 1 | 0/10 |
| `call-overwriter` | -27% / -41% | 0/10 ret, 0/10 DD | -31% / -48% | -20% / -72% | 0 | 8/10 |
| `momentum-basket` | -45% / -55% | 0/10 ret, 0/10 DD | -42% / -56% | -25% / -87% | 1 | 7/10 |
| `risk-balanced-momentum` | -37% / -47% | 0/10 ret, 0/10 DD | -29% / -47% | -25% / -71% | 0 | 5/10 |
| `three-state-market-regime` | -35% / -51% | 1/10 ret, 0/10 DD | -24% / -46% | -19% / -98% | 1 | 4/10 |
| `credit-confirmed-trend` | -24% / -44% | 0/10 ret, 0/10 DD | -34% / -54% | -25% / -72% | 0 | 9/10 |
| `family-balanced-aggressive` | -13% / -33% | 0/10 ret, 1/10 DD | -8% / -33% | -12% / -94% | 1 | 5/10 |
| `capped-family-balanced` | -27% / -43% | 0/10 ret, 0/10 DD | -8% / -33% | -12% / -94% | 1 | 3/10 |
| `core-and-satellite-60-40` | -25% / -42% | 0/10 ret, 0/10 DD | -13% / -26% | -8% / -98% | 1 | 0/10 |
| `aggressive-with-diversified-risk-off` | -55% / -71% ! | 0/10 ret, 0/10 DD | -17% / -35% | -17% / -98% | 1 | 0/10 |
| `guarded-aggressive` | -53% / -69% ! | 0/10 ret, 0/10 DD | -29% / -44% | -17% / -90% | 1 | 0/10 |
| `guarded-core-and-satellite-60-40` | -29% / -41% | 0/10 ret, 0/10 DD | -15% / -26% | -8% / -90% | 1 | 0/10 |
| `proof-aggressive-stock-only` | -5% / -35% | 3/10 ret, 1/10 DD | -8% / -49% | -31% / -81% | 0 | 10/10 |
| `proof-aggressive` | -17% / -29% | 3/10 ret, 2/10 DD | -18% / -47% | -15% / -81% | 0 | 10/10 |
| `proof-balanced` | -8% / -16% | 0/10 ret, 10/10 DD | -5% / -24% | -4% / -71% | 0 | 10/10 |
| `zoo-concentrated` | -4% / -31% | 3/10 ret, 0/10 DD | -15% / -48% | -15% / -81% | 0 | 10/10 |
| `zoo-corr-greedy` | +3% / -11% | 2/10 ret, 10/10 DD | +5% / -20% | -8% / -71% | 0 | 10/10 |
| `zoo-inverse-vol` | -3% / -13% | 0/10 ret, 10/10 DD | +0% / -22% | -4% / -71% | 0 | 10/10 |
| `zoo-momentum-tilt` | -15% / -23% | 0/10 ret, 7/10 DD | +0% / -22% | -4% / -71% | 0 | 4/10 |
| `zoo-risk-parity` | +0% / -11% | 3/10 ret, 10/10 DD | +0% / -22% | -4% / -71% | 0 | 10/10 |
| `zoo-top-cagr` | -32% / -42% | 0/10 ret, 0/10 DD | -48% / -62% | -12% / -91% | 3 | 10/10 |
| `zoo-top-sharpe` | -5% / -16% | 0/10 ret, 10/10 DD | +0% / -22% | -4% / -71% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | -26% / -39% | 0/10 ret, 0/10 DD | -31% / -48% | -12% / -81% | 0 | 10/10 |
| `study-family-balanced-capped` | -24% / -38% | 0/10 ret, 0/10 DD | -29% / -49% | -12% / -81% | 0 | 10/10 |

**Tech-only crash: against SPY (+13% / -33%) and own members** (`beat SPY`: seeds with a higher return / a shallower drawdown; members: median of the members' medians, the shallowest and the deepest member drawdown, members blown up; `below members`: seeds with a drawdown under the members' median)

| blend | return / max DD | beat SPY | members return / max DD | shallowest / deepest member DD | members blown up | below members |
|---|---|---|---|---|---|---|
| `levered-trend-rider` | -23% / -55% | 1/10 ret, 1/10 DD | -23% / -62% | -24% / -97% | 1 | 8/10 |
| `call-overwriter` | -14% / -34% | 0/10 ret, 6/10 DD | -8% / -46% | -34% / -65% | 0 | 9/10 |
| `momentum-basket` | -21% / -40% | 0/10 ret, 3/10 DD | -34% / -49% | -24% / -90% | 1 | 7/10 |
| `risk-balanced-momentum` | -22% / -38% | 0/10 ret, 2/10 DD | -30% / -45% | -24% / -79% | 0 | 10/10 |
| `three-state-market-regime` | -26% / -49% | 0/10 ret, 1/10 DD | -19% / -53% | -24% / -97% | 1 | 6/10 |
| `credit-confirmed-trend` | -6% / -37% | 0/10 ret, 3/10 DD | -18% / -45% | -24% / -79% | 0 | 10/10 |
| `family-balanced-aggressive` | +7% / -31% | 3/10 ret, 5/10 DD | -1% / -41% | -11% / -79% | 0 | 8/10 |
| `capped-family-balanced` | -11% / -39% | 0/10 ret, 4/10 DD | -1% / -41% | -11% / -79% | 0 | 7/10 |
| `core-and-satellite-60-40` | -8% / -31% | 2/10 ret, 6/10 DD | -1% / -22% | -8% / -97% | 1 | 2/10 |
| `aggressive-with-diversified-risk-off` | -9% / -48% | 1/10 ret, 1/10 DD | -8% / -37% | -11% / -97% | 1 | 0/10 |
| `guarded-aggressive` | -26% / -41% | 1/10 ret, 1/10 DD | -6% / -22% | -11% / -81% | 0 | 1/10 |
| `guarded-core-and-satellite-60-40` | -5% / -22% | 1/10 ret, 10/10 DD | +2% / -22% | -8% / -81% | 0 | 5/10 |
| `proof-aggressive-stock-only` | +9% / -39% | 4/10 ret, 4/10 DD | +6% / -52% | -30% / -85% | 0 | 10/10 |
| `proof-aggressive` | +3% / -32% | 3/10 ret, 6/10 DD | -2% / -43% | -13% / -85% | 0 | 10/10 |
| `proof-balanced` | +2% / -16% | 1/10 ret, 10/10 DD | +2% / -26% | -4% / -56% | 0 | 10/10 |
| `zoo-concentrated` | +10% / -35% | 4/10 ret, 4/10 DD | -1% / -47% | -13% / -72% | 0 | 10/10 |
| `zoo-corr-greedy` | +8% / -15% | 3/10 ret, 10/10 DD | +9% / -18% | -7% / -74% | 0 | 10/10 |
| `zoo-inverse-vol` | +5% / -13% | 1/10 ret, 10/10 DD | +6% / -19% | -4% / -56% | 0 | 10/10 |
| `zoo-momentum-tilt` | -1% / -20% | 0/10 ret, 10/10 DD | +6% / -19% | -4% / -56% | 0 | 5/10 |
| `zoo-risk-parity` | +5% / -11% | 2/10 ret, 10/10 DD | +6% / -19% | -4% / -56% | 0 | 10/10 |
| `zoo-top-cagr` | -10% / -42% | 1/10 ret, 1/10 DD | -16% / -57% | -18% / -92% | 1 | 10/10 |
| `zoo-top-sharpe` | +4% / -14% | 1/10 ret, 10/10 DD | +6% / -19% | -4% / -56% | 0 | 10/10 |
| `study-family-balanced-top-2-per-family` | -4% / -34% | 1/10 ret, 4/10 DD | -7% / -47% | -17% / -74% | 0 | 10/10 |
| `study-family-balanced-capped` | -5% / -30% | 1/10 ret, 5/10 DD | -10% / -44% | -17% / -72% | 0 | 10/10 |

## Conclusions

Across the 4 crash scenarios (slow_crash_2008, v_crash_2020, rates_2022, tech_crash), a strategy counts as protecting when its median loss from the crash asset's peak to its trough was under half of the crash asset's own fall, whether it got there by cutting exposure, by holding other assets or by being in cash most of the time. Rules that protected in at least 3 show their time in market and their return in the steady bull (SPY +44%), the price of the protection.

- Protected in all 4 (26): `donchian` (45% in market, bull +21%), `tsmom` (97% in market, bull +10%), `rsi2` (14% in market, bull +7%), `bollinger` (8% in market, bull +8%), `turn_of_month` (32% in market, bull +11%), `ibs_reversion` (33% in market, bull +2%), `double_sevens` (34% in market, bull +8%), `keltner_breakout` (29% in market, bull +16%), `kama_trend` (59% in market, bull +30%), `trend_ensemble` (94% in market, bull +24%), `vix_spike_reversion` (1% in market, bull +8%), `momentum_overwrite` (73% in market, bull +27%), `call_debit_spread` (74% in market, bull -12%), `pmcc` (77% in market, bull -3%), `calendar_spread` (71% in market, bull -12%), `lev_dip_buyer` (lev) (15% in market, bull +12%), `drawdown_floor_trend` (74% in market, bull +19%), `atr_trail_reentry` (50% in market, bull +32%), `multi_tsmom_vol` (100% in market, bull +12%), `vol_scaled_momentum` (100% in market, bull +29%), `chandelier_breakout` (66% in market, bull +11%), `vol_regime_leverage` (lev) (73% in market, bull +18%), `bond_trend_rotation` (74% in market, bull +3%), `gold_commodity_trend` (59% in market, bull +1%), `managed_futures_trend` (100% in market, bull +15%), `value_dividend_trend` (82% in market, bull +21%).
- Protected in 3 of 4 (12): `permanent_portfolio` (100% in market, bull +16%), `faber_gtaa` (97% in market, bull +16%), `risk_parity` (100% in market, bull +15%), `vol_target` (100% in market, bull +40%), `golden_cross` (73% in market, bull +27%), `vix_term_structure` (98% in market, bull +40%), `sector_momentum_crash` (63% in market, bull +8%), `high52_breakout_atr` (72% in market, bull +5%), `diversified_dual_momentum` (100% in market, bull +19%), `defensive_sector_rotation` (86% in market, bull +20%), `credit_curve_switch` (100% in market, bull +33%), `vaa_breadth` (97% in market, bull +7%).
- Protected in 2 of 4 (7): `sixty_forty`, `dual_momentum`, `macd`, `pairs_ratio_reversion`, `call_butterfly`, `lev_tsmom_vol` (lev), `intl_em_momentum`.
- Protected in 1 of 4 (10): `equal_weight`, `sector_rotation`, `sell_in_may`, `low_vol_stocks`, `st_reversal`, `covered_call`, `momentum_calls` (lev), `lev_rotation` (lev), `lev_dual_momentum` (lev), `nontech_covered_calls`.
- Protected in none (16): `vrp_timing`, `lev_seasonal` (lev), `xs_momentum`, `high52_momentum`, `accel_momentum`, `iv_rank_covered_call` (lev), `trend_call_overlay`, `leaps_trend_call`, `daily_momentum` (lev), `daily_reversal` (lev), `breakout_runner` (lev), `gap_go` (lev), `levered_trend` (lev), `itm_call_replacement`, `adaptive_overwrite`, `call_spread_overlay`.
- Blew up (drawdown of 75% or more in at least one seed; scenario, seeds): `lev_seasonal` (lev) (slow_crash_2008 3/10, tech_crash 2/10), `high52_momentum` (slow_crash_2008 10/10), `st_reversal` (slow_crash_2008 1/10), `accel_momentum` (slow_crash_2008 1/10), `iv_rank_covered_call` (lev) (slow_crash_2008 10/10, v_crash_2020 2/10, rates_2022 6/10, tech_crash 6/10), `call_butterfly` (slow_crash_2008 1/10), `daily_momentum` (lev) (slow_crash_2008 10/10, v_crash_2020 8/10, rates_2022 9/10, sideways_chop 9/10, tech_crash 10/10), `daily_reversal` (lev) (slow_crash_2008 10/10, v_crash_2020 10/10, rates_2022 8/10, sideways_chop 4/10, tech_crash 9/10), `breakout_runner` (lev) (steady_bull 1/10, slow_crash_2008 9/10, v_crash_2020 4/10, rates_2022 4/10, sideways_chop 6/10, tech_crash 6/10), `gap_go` (lev) (slow_crash_2008 8/10, v_crash_2020 3/10, rates_2022 1/10, sideways_chop 2/10, tech_crash 2/10), `levered_trend` (lev) (slow_crash_2008 2/10, tech_crash 3/10), `momentum_calls` (lev) (steady_bull 4/10, slow_crash_2008 8/10, v_crash_2020 1/10, rates_2022 6/10, sideways_chop 9/10, tech_crash 9/10), `lev_rotation` (lev) (steady_bull 1/10, slow_crash_2008 4/10, v_crash_2020 1/10, rates_2022 1/10, sideways_chop 9/10, tech_crash 5/10), `lev_dual_momentum` (lev) (slow_crash_2008 2/10, v_crash_2020 8/10, sideways_chop 10/10), `lev_dip_buyer` (lev) (v_crash_2020 1/10).
- Leveraged funds held outright (median drawdown per scenario): UPRO: steady_bull -41%, slow_crash_2008 -98%, v_crash_2020 -85%, rates_2022 -80%, sideways_chop -66%, tech_crash -75%; TQQQ: steady_bull -44%, slow_crash_2008 -98%, v_crash_2020 -85%, rates_2022 -85%, sideways_chop -68%, tech_crash -87%; SOXL: steady_bull -59%, slow_crash_2008 -100%, v_crash_2020 -90%, rates_2022 -95%, sideways_chop -82%, tech_crash -99%; TMF: steady_bull -49%, slow_crash_2008 -57%, v_crash_2020 -52%, rates_2022 -82%, sideways_chop -41%, tech_crash -53%.

**Steady bull**.
- SPY +44%; best: `iv_rank_covered_call` (+80%), `trend_call_overlay` (+74%), `daily_momentum` (+69%), `st_reversal` (+56%), `lev_tsmom_vol` (+55%); worst: `momentum_calls` (-59%), `call_butterfly` (-46%), `calendar_spread` (-12%), `call_debit_spread` (-12%), `gap_go` (-6%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -76%, 1/10 seeds), `lev_rotation` (leveraged) (worst drawdown -82%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -87%, 4/10 seeds).
- Equal weight of every strategy: +22% return, -13% max drawdown.

**2008-like slow crash**; SPY peak to trough -65%.
- Lost less than half of the crash asset's -65% over the crash window (44 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+41%, out), `vaa_breadth` (+15%, cut 3/3), `risk_parity` (+12%, cut 1/3), `tsmom` (+7%, cut 9/9), `multi_tsmom_vol` (+3%, cut 8/8), `lev_dual_momentum` (+3%, cut 6/7), `rsi2` (+2%, cut 2/2), `vix_spike_reversion` (+1%, cut 1/1), `bollinger` (+0%, cut 1/1), `gold_commodity_trend` (+0%, out), `chandelier_breakout` (-0%, cut 7/7), `managed_futures_trend` (-0%, cut 10/10), `calendar_spread` (-2%, cut 1/1), `dual_momentum` (-3%, cut 9/9), `ibs_reversion` (-4%, cut 7/7), `double_sevens` (-6%, cut 7/7), `donchian` (-7%, cut 8/9), `permanent_portfolio` (-7%, cut 4/10), `faber_gtaa` (-8%, cut 9/9), `drawdown_floor_trend` (-9%, cut 10/10), `keltner_breakout` (-9%, cut 5/8), `trend_ensemble` (-9%, cut 10/10), `lev_dip_buyer` (-10%, cut 6/6), `momentum_overwrite` (-10%, cut 10/10), `vol_regime_leverage` (-11%, cut 10/10), `pmcc` (-11%, cut 8/9), `sector_momentum_crash` (-13%, cut 7/7), `value_dividend_trend` (-14%, cut 9/9), `vix_term_structure` (-15%, cut 2/9), `golden_cross` (-15%, cut 8/8), `intl_em_momentum` (-16%, cut 10/10), `call_debit_spread` (-16%, cut 10/10), `diversified_dual_momentum` (-16%, cut 10/10), `credit_curve_switch` (-19%, cut 3/10), `vol_scaled_momentum` (-19%, cut 10/10), `defensive_sector_rotation` (-20%, cut 8/8), `atr_trail_reentry` (-21%, cut 9/9), `high52_breakout_atr` (-22%, cut 9/9), `sector_rotation` (-25%, cut 8/8), `turn_of_month` (-28%, cut 2/10), `lev_tsmom_vol` (-29%, cut 10/10), `vol_target` (-30%, cut 6/10), `sixty_forty` (-32%, cut 0/10), `kama_trend` (-32%, cut 6/10).
- Lost most over the crash window: `daily_momentum` (-99%), `iv_rank_covered_call` (-96%), `daily_reversal` (-95%), `high52_momentum` (-80%), `breakout_runner` (-78%), `gap_go` (-75%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `bond_trend_rotation` (+41%), `gold_commodity_trend` (+0%), `call_butterfly` (-37%).
- Blow-ups (drawdown of 75% or more in a seed): `accel_momentum` (worst drawdown -76%, 1/10 seeds), `breakout_runner` (leveraged) (worst drawdown -95%, 9/10 seeds), `call_butterfly` (worst drawdown -76%, 1/10 seeds), `daily_momentum` (leveraged) (worst drawdown -100%, 10/10 seeds), `daily_reversal` (leveraged) (worst drawdown -99%, 10/10 seeds), `gap_go` (leveraged) (worst drawdown -93%, 8/10 seeds), `high52_momentum` (worst drawdown -83%, 10/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -97%, 10/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -80%, 2/10 seeds), `lev_rotation` (leveraged) (worst drawdown -91%, 4/10 seeds), `lev_seasonal` (leveraged) (worst drawdown -83%, 3/10 seeds), `levered_trend` (leveraged) (worst drawdown -82%, 2/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 8/10 seeds), `st_reversal` (worst drawdown -79%, 1/10 seeds).
- Equal weight of every strategy: -7% return, -37% max drawdown, -35% over the crash window.

**2020-like V crash**; SPY peak to trough -41%.
- Lost less than half of the crash asset's -41% over the crash window (36 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+8%, cut 1/1), `rsi2` (+0%, cut 2/3), `bollinger` (+0%, cut 1/1), `lev_dip_buyer` (+0%, cut 5/6), `gold_commodity_trend` (+0%, out), `calendar_spread` (+0%, cut 3/3), `chandelier_breakout` (-2%, cut 8/8), `risk_parity` (-2%, cut 4/8), `managed_futures_trend` (-2%, cut 10/10), `call_butterfly` (-4%, out), `vix_term_structure` (-4%, cut 10/10), `pmcc` (-4%, cut 9/9), `call_debit_spread` (-5%, cut 9/9), `vol_scaled_momentum` (-7%, cut 10/10), `trend_ensemble` (-7%, cut 10/10), `lev_rotation` (-7%, cut 10/10), `keltner_breakout` (-8%, cut 8/8), `ibs_reversion` (-8%, cut 6/7), `permanent_portfolio` (-9%, cut 1/10), `credit_curve_switch` (-10%, cut 10/10), `donchian` (-11%, cut 9/9), `atr_trail_reentry` (-11%, cut 10/10), `double_sevens` (-12%, cut 3/7), `vol_target` (-13%, cut 10/10), `tsmom` (-14%, cut 6/10), `drawdown_floor_trend` (-14%, cut 10/10), `multi_tsmom_vol` (-14%, cut 7/10), `kama_trend` (-14%, cut 10/10), `macd` (-15%, cut 9/10), `momentum_calls` (-15%, cut 10/10), `momentum_overwrite` (-16%, cut 10/10), `vol_regime_leverage` (-17%, cut 10/10), `value_dividend_trend` (-17%, cut 10/10), `turn_of_month` (-17%, cut 4/9), `vix_spike_reversion` (-19%, cut 3/3), `lev_tsmom_vol` (-19%, cut 10/10).
- Lost most over the crash window: `daily_momentum` (-84%), `daily_reversal` (-80%), `lev_dual_momentum` (-76%), `iv_rank_covered_call` (-71%), `gap_go` (-61%), `accel_momentum` (-45%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+0%), `call_butterfly` (-4%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -87%, 4/10 seeds), `daily_momentum` (leveraged) (worst drawdown -95%, 8/10 seeds), `daily_reversal` (leveraged) (worst drawdown -93%, 10/10 seeds), `gap_go` (leveraged) (worst drawdown -80%, 3/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -77%, 2/10 seeds), `lev_dip_buyer` (leveraged) (worst drawdown -79%, 1/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -92%, 8/10 seeds), `lev_rotation` (leveraged) (worst drawdown -85%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -78%, 1/10 seeds).
- Equal weight of every strategy: +17% return, -28% max drawdown, -27% over the crash window.

**2022-like stock and bond selloff**; SPY peak to trough -36%.
- Lost less than half of the crash asset's -36% over the crash window (35 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `gold_commodity_trend` (+2%, out), `vix_spike_reversion` (+2%, cut 1/1), `bollinger` (+1%, cut 3/3), `pairs_ratio_reversion` (-0%, cut 4/5), `calendar_spread` (-2%, out), `vaa_breadth` (-2%, cut 4/4), `rsi2` (-3%, cut 5/5), `keltner_breakout` (-3%, cut 5/5), `chandelier_breakout` (-3%, cut 3/3), `donchian` (-4%, cut 8/8), `faber_gtaa` (-4%, cut 8/9), `multi_tsmom_vol` (-5%, cut 9/9), `double_sevens` (-5%, cut 9/9), `ibs_reversion` (-5%, cut 9/9), `bond_trend_rotation` (-6%, cut 2/2), `sector_momentum_crash` (-7%, cut 8/8), `tsmom` (-7%, cut 8/9), `lev_dip_buyer` (-7%, cut 6/6), `high52_breakout_atr` (-8%, cut 9/9), `trend_ensemble` (-9%, cut 10/10), `drawdown_floor_trend` (-9%, cut 9/9), `pmcc` (-10%, cut 7/10), `atr_trail_reentry` (-10%, cut 10/10), `momentum_overwrite` (-10%, cut 10/10), `turn_of_month` (-11%, cut 2/9), `st_reversal` (-11%, cut 0/10), `golden_cross` (-11%, cut 8/9), `vol_regime_leverage` (-12%, cut 9/9), `call_debit_spread` (-12%, cut 9/10), `value_dividend_trend` (-13%, cut 9/9), `defensive_sector_rotation` (-14%, cut 8/10), `diversified_dual_momentum` (-15%, cut 10/10), `kama_trend` (-16%, cut 7/10), `vol_scaled_momentum` (-17%, cut 9/10), `managed_futures_trend` (-18%, cut 7/9).
- Lost most over the crash window: `daily_reversal` (-84%), `daily_momentum` (-79%), `iv_rank_covered_call` (-73%), `momentum_calls` (-60%), `breakout_runner` (-59%), `high52_momentum` (-52%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+2%), `calendar_spread` (-2%), `call_butterfly` (-21%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -78%, 4/10 seeds), `daily_momentum` (leveraged) (worst drawdown -93%, 9/10 seeds), `daily_reversal` (leveraged) (worst drawdown -94%, 8/10 seeds), `gap_go` (leveraged) (worst drawdown -76%, 1/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -88%, 6/10 seeds), `lev_rotation` (leveraged) (worst drawdown -83%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -85%, 6/10 seeds).
- Equal weight of every strategy: -6% return, -24% max drawdown, -23% over the crash window.

**Sideways chop**.
- SPY +8%; best: `st_reversal` (+150%), `pairs_ratio_reversion` (+32%), `lev_seasonal` (+15%), `trend_call_overlay` (+14%), `low_vol_stocks` (+13%); worst: `momentum_calls` (-81%), `lev_rotation` (-74%), `lev_dual_momentum` (-68%), `daily_momentum` (-66%), `high52_momentum` (-62%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -87%, 6/10 seeds), `daily_momentum` (leveraged) (worst drawdown -98%, 9/10 seeds), `daily_reversal` (leveraged) (worst drawdown -93%, 4/10 seeds), `gap_go` (leveraged) (worst drawdown -87%, 2/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -94%, 10/10 seeds), `lev_rotation` (leveraged) (worst drawdown -94%, 9/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 9/10 seeds).
- Equal weight of every strategy: -11% return, -26% max drawdown.

**Tech-only crash**; QQQ peak to trough -44%.
- Lost less than half of the crash asset's -44% over the crash window (49 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+13%, out), `risk_parity` (+6%, cut 1/2), `vaa_breadth` (+1%, cut 1/1), `vix_spike_reversion` (+0%, out), `managed_futures_trend` (+0%, cut 7/10), `permanent_portfolio` (-0%, cut 1/9), `pairs_ratio_reversion` (-1%, cut 3/7), `multi_tsmom_vol` (-1%, cut 6/8), `chandelier_breakout` (-1%, cut 6/6), `gold_commodity_trend` (-2%, out), `rsi2` (-3%, cut 3/3), `bollinger` (-3%, cut 1/1), `calendar_spread` (-4%, out), `donchian` (-5%, cut 6/6), `tsmom` (-5%, cut 9/9), `keltner_breakout` (-6%, cut 7/7), `vol_regime_leverage` (-7%, cut 9/10), `faber_gtaa` (-8%, cut 8/9), `trend_ensemble` (-9%, cut 9/10), `pmcc` (-9%, cut 5/8), `intl_em_momentum` (-9%, cut 7/10), `turn_of_month` (-10%, cut 1/10), `double_sevens` (-10%, cut 7/8), `drawdown_floor_trend` (-10%, cut 9/10), `equal_weight` (-11%, cut 0/10), `nontech_covered_calls` (-11%, cut 0/10), `lev_dip_buyer` (-11%, cut 6/7), `sixty_forty` (-12%, cut 0/10), `vix_term_structure` (-12%, cut 2/8), `credit_curve_switch` (-13%, cut 5/10), `momentum_overwrite` (-13%, cut 10/10), `call_debit_spread` (-13%, cut 9/10), `ibs_reversion` (-14%, cut 7/9), `macd` (-14%, cut 4/10), `sell_in_may` (-14%, cut 2/8), `kama_trend` (-14%, cut 6/10), `vol_target` (-15%, cut 1/10), `golden_cross` (-16%, cut 8/10), `covered_call` (-16%, cut 0/10), `atr_trail_reentry` (-16%, cut 8/9), `value_dividend_trend` (-17%, cut 7/10), `sector_momentum_crash` (-17%, cut 9/10), `vol_scaled_momentum` (-17%, cut 8/10), `defensive_sector_rotation` (-17%, cut 3/9), `dual_momentum` (-19%, cut 10/10), `low_vol_stocks` (-19%, cut 0/10), `call_butterfly` (-20%, out), `diversified_dual_momentum` (-21%, cut 7/10), `high52_breakout_atr` (-22%, cut 10/10).
- Lost most over the crash window: `daily_momentum` (-85%), `iv_rank_covered_call` (-76%), `daily_reversal` (-75%), `momentum_calls` (-62%), `gap_go` (-51%), `lev_seasonal` (-49%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `bond_trend_rotation` (+13%), `vix_spike_reversion` (+0%), `gold_commodity_trend` (-2%), `calendar_spread` (-4%), `call_butterfly` (-20%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -90%, 6/10 seeds), `daily_momentum` (leveraged) (worst drawdown -97%, 10/10 seeds), `daily_reversal` (leveraged) (worst drawdown -97%, 9/10 seeds), `gap_go` (leveraged) (worst drawdown -91%, 2/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -86%, 6/10 seeds), `lev_rotation` (leveraged) (worst drawdown -89%, 5/10 seeds), `lev_seasonal` (leveraged) (worst drawdown -77%, 2/10 seeds), `levered_trend` (leveraged) (worst drawdown -79%, 3/10 seeds), `momentum_calls` (leveraged) (worst drawdown -91%, 9/10 seeds).
- Equal weight of every strategy: -4% return, -23% max drawdown, -22% over the crash window.

## Scenarios

Each starts after a 440-bar calm bull market (10% a year, vol 14%) at its own starting yields; trading starts 126 bars before it ends. Returns run from the first trading bar to the end; medians across seeds.

| scenario | bars | what happens | SPY | QQQ | SOXX | TLT | HYG | GLD | TQQQ | TMF | VIX peak | 10y yield |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| steady_bull | 882 | Three years of a calm uptrend (market +45%, vol 13%), flat rates. | +44% | +53% | +84% | +7% | +33% | +8% | +138% | -9% | 23 | 3.2% to 3.3% |
| slow_crash_2008 | 866 | A year-long slide, then a panic: market factor -57% over 490 bars, high-yield spread 3% to 17%, 10-year yield 5.0% to 2.3%, bills to zero, commodities up then -55%, then a 250-bar recovery. | -32% | -30% | -36% | +53% | +31% | -4% | -88% | +131% | 72 | 5.1% to 3.6% |
| v_crash_2020 | 629 | Market -34% in 23 bars at 85% vol, yields 1.6% to 0.7%, spread to 8.5%, then a fast rebound led by tech and a year of recovery. | +39% | +54% | +111% | +9% | +23% | +2% | +79% | +6% | 85 | 2.4% to 1.5% |
| rates_2022 | 631 | Stocks -28% (tech worse) in three legs while the 10-year yield rises 1.5% to 4.2% and bills 0% to 4%: long Treasuries -35%, no safe haven but cash; commodities up first; then a recovery under an inverted curve. | -9% | -9% | -14% | -24% | +3% | -7% | -54% | -67% | 39 | 1.8% to 3.8% |
| sideways_chop | 886 | Three years of +10% / -9.1% swings every 95 bars at 20% vol: the market ends where it started; rates flat. | +8% | +9% | +12% | +12% | +27% | +1% | -30% | -2% | 32 | 3.4% to 3.0% |
| tech_crash | 826 | A tech run-up, then semiconductors -60% and QQQ -34% over 250 bars while the market factor falls 10% (value and defensive sectors -1% to -5%, SPY -19% from its tech weight), then a rotation-led recovery. | +13% | +0% | -16% | +7% | +26% | +6% | -48% | -11% | 38 | 2.5% to 3.0% |

## Return and max drawdown (median of seeds; `!` = a blow-up in some seed)

| row | family | steady_bull | slow_crash_2008 | v_crash_2020 | rates_2022 | sideways_chop | tech_crash |
|---|---|---|---|---|---|---|---|
| `equal_weight` | allocation | +26% / -11% | -11% / -43% | +23% / -26% | -10% / -28% | +10% / -15% | +18% / -16% |
| `sixty_forty` | allocation | +29% / -11% | +0% / -36% | +30% / -22% | -14% / -34% | +12% / -15% | +14% / -17% |
| `permanent_portfolio` | allocation | +16% / -7% | +9% / -17% | +14% / -10% | -10% / -23% | +8% / -9% | +9% / -8% |
| `faber_gtaa` | trend | +16% / -9% | +18% / -12% | +1% / -26% | +2% / -10% | -14% / -25% | -1% / -15% |
| `dual_momentum` | trend | +27% / -16% | +19% / -18% | -9% / -39% | -16% / -29% | -4% / -25% | -3% / -24% |
| `risk_parity` | risk-managed | +15% / -8% | +20% / -12% | +9% / -8% | -11% / -23% | +9% / -8% | +11% / -8% |
| `vol_target` | risk-managed | +40% / -14% | -2% / -31% | +34% / -13% | +5% / -19% | +11% / -15% | +20% / -17% |
| `golden_cross` | trend | +27% / -15% | +16% / -21% | +1% / -39% | -6% / -23% | -21% / -36% | +10% / -21% |
| `macd` | trend | +19% / -12% | -8% / -41% | +53% / -17% | -5% / -25% | +4% / -18% | +10% / -21% |
| `donchian` | trend | +21% / -9% | +8% / -12% | +6% / -13% | +12% / -9% | +8% / -11% | +8% / -10% |
| `tsmom` | trend | +10% / -8% | +14% / -7% | -3% / -15% | -3% / -9% | -3% / -13% | +2% / -11% |
| `sector_rotation` | momentum | +20% / -17% | +10% / -29% | -2% / -41% | -9% / -23% | -39% / -47% | -7% / -33% |
| `rsi2` | mean reversion | +7% / -8% | +10% / -6% | +4% / -10% | +3% / -9% | +7% / -10% | +3% / -12% |
| `bollinger` | mean reversion | +8% / -5% | +10% / -5% | +5% / -5% | +5% / -6% | +6% / -8% | +5% / -7% |
| `turn_of_month` | seasonal | +11% / -10% | -6% / -33% | +12% / -19% | -1% / -20% | +9% / -16% | +18% / -19% |
| `sell_in_may` | seasonal | +28% / -11% | -28% / -53% | +4% / -41% | -3% / -26% | +12% / -27% | +3% / -25% |
| `ibs_reversion` | mean reversion | +2% / -11% | +11% / -15% | -1% / -24% | +3% / -11% | -1% / -17% | -6% / -21% |
| `double_sevens` | mean reversion | +8% / -11% | -1% / -19% | +3% / -24% | +7% / -14% | -5% / -23% | +6% / -19% |
| `keltner_breakout` | trend | +16% / -10% | +11% / -16% | +7% / -19% | +10% / -11% | -4% / -13% | +6% / -13% |
| `kama_trend` | trend | +30% / -12% | +3% / -38% | +32% / -19% | +0% / -23% | -5% / -22% | +1% / -20% |
| `trend_ensemble` | trend | +24% / -10% | +8% / -12% | +26% / -9% | +4% / -10% | +5% / -12% | +5% / -11% |
| `vix_term_structure` | risk-managed | +40% / -15% | +38% / -23% | +59% / -15% | +18% / -23% | +3% / -24% | +23% / -21% |
| `vix_spike_reversion` | mean reversion | +8% / -3% | +6% / -8% | -17% / -22% | +4% / -4% | +5% / -4% | +5% / -4% |
| `vrp_timing` | risk-managed | +42% / -15% | -30% / -65% | +54% / -34% | -9% / -36% | +8% / -24% | +12% / -33% |
| `lev_seasonal` (lev) | seasonal | +42% / -26% | -34% / -67% ! | +15% / -52% | -9% / -45% | +15% / -44% | -17% / -60% ! |
| `xs_momentum` | momentum | +15% / -24% | -40% / -53% | -14% / -44% | -35% / -41% | -35% / -48% | -41% / -50% |
| `high52_momentum` | momentum | +18% / -24% | -69% / -81% ! | -19% / -45% | -48% / -56% | -62% / -66% | -35% / -50% |
| `low_vol_stocks` | risk-managed | +41% / -16% | -22% / -60% | +37% / -38% | -2% / -29% | +13% / -20% | +18% / -25% |
| `st_reversal` | mean reversion | +56% / -26% | +14% / -60% ! | +111% / -40% | +47% / -34% | +150% / -27% | +60% / -38% |
| `pairs_ratio_reversion` | mean reversion | +28% / -20% | +10% / -44% | +14% / -37% | +18% / -18% | +32% / -16% | +27% / -21% |
| `sector_momentum_crash` | momentum | +8% / -19% | +22% / -25% | -0% / -28% | -1% / -20% | -35% / -45% | -7% / -30% |
| `accel_momentum` | momentum | +42% / -33% | -41% / -56% ! | -12% / -49% | -27% / -40% | -49% / -60% | -28% / -50% |
| `covered_call` | calls | +26% / -9% | -24% / -42% | +16% / -28% | -3% / -21% | +12% / -14% | +16% / -20% |
| `iv_rank_covered_call` (lev) | calls | +80% / -36% | -75% / -96% ! | +75% / -71% ! | -39% / -76% ! | -9% / -52% | -17% / -77% ! |
| `momentum_overwrite` | calls | +27% / -11% | +13% / -22% | +16% / -23% | +7% / -18% | -13% / -25% | +5% / -19% |
| `trend_call_overlay` | calls | +74% / -20% | -20% / -66% | +121% / -37% | -8% / -43% | +14% / -30% | +9% / -45% |
| `call_debit_spread` | calls | -12% / -19% | -16% / -24% | -7% / -15% | -9% / -17% | -21% / -25% | -25% / -27% |
| `call_butterfly` | calls | -46% / -47% | -68% / -69% ! | -57% / -58% | -48% / -49% | -53% / -55% | -54% / -56% |
| `pmcc` | calls | -3% / -12% | -7% / -17% | -4% / -11% | -5% / -13% | -12% / -15% | -13% / -17% |
| `calendar_spread` | calls | -12% / -15% | -15% / -18% | -11% / -13% | -8% / -11% | -6% / -11% | -5% / -11% |
| `leaps_trend_call` | calls | +1% / -42% | -15% / -49% | +26% / -34% | -19% / -46% | -55% / -67% | -30% / -51% |
| `daily_momentum` (lev) | momentum | +69% / -67% | -95% / -99% ! | +95% / -86% ! | -69% / -85% ! | -66% / -84% ! | -79% / -90% ! |
| `daily_reversal` (lev) | mean reversion | +10% / -55% | -89% / -97% ! | -24% / -85% ! | -70% / -87% ! | -39% / -68% ! | -64% / -91% ! |
| `breakout_runner` (lev) | trend | +34% / -53% ! | -66% / -88% ! | -2% / -75% ! | -35% / -70% ! | -53% / -76% ! | -54% / -76% ! |
| `gap_go` (lev) | momentum | -6% / -32% | -72% / -86% ! | -7% / -72% ! | -46% / -53% ! | +7% / -42% ! | -47% / -64% ! |
| `levered_trend` (lev) | trend | +44% / -33% | -19% / -69% ! | +135% / -42% | +27% / -49% | -19% / -47% | -28% / -60% ! |
| `momentum_calls` (lev) | calls | -59% / -72% ! | -75% / -86% ! | +3% / -61% ! | -54% / -77% ! | -81% / -86% ! | -76% / -87% ! |
| `lev_rotation` (lev) | momentum | +21% / -57% ! | -4% / -68% ! | +15% / -51% ! | +1% / -59% ! | -74% / -86% ! | -56% / -75% ! |
| `lev_dual_momentum` (lev) | trend | +36% / -44% | +104% / -57% ! | -28% / -81% ! | -21% / -59% | -68% / -81% ! | -1% / -58% |
| `high52_breakout_atr` | trend | +5% / -26% | -20% / -35% | -32% / -44% | -10% / -25% | -45% / -54% | -25% / -40% |
| `lev_dip_buyer` (lev) | mean reversion | +12% / -24% | -16% / -37% | +31% / -22% ! | +6% / -21% | -8% / -36% | +28% / -26% |
| `lev_tsmom_vol` (lev) | risk-managed | +55% / -29% | +9% / -38% | +90% / -25% | +2% / -32% | -4% / -33% | +19% / -34% |
| `drawdown_floor_trend` | risk-managed | +19% / -10% | +13% / -14% | +9% / -15% | +5% / -12% | -5% / -19% | +3% / -15% |
| `atr_trail_reentry` | trend | +32% / -10% | +7% / -27% | +11% / -19% | +3% / -18% | -4% / -25% | +3% / -22% |
| `multi_tsmom_vol` | trend | +12% / -8% | +13% / -6% | -3% / -16% | +3% / -7% | -8% / -14% | +2% / -7% |
| `vol_scaled_momentum` | momentum | +29% / -18% | -0% / -22% | +25% / -13% | -9% / -20% | -4% / -23% | +3% / -22% |
| `chandelier_breakout` | trend | +11% / -5% | +13% / -7% | +6% / -8% | +4% / -6% | -4% / -13% | +7% / -6% |
| `itm_call_replacement` | calls | +27% / -15% | -38% / -63% | +27% / -29% | -13% / -34% | -4% / -26% | +1% / -31% |
| `adaptive_overwrite` | calls | +38% / -14% | -22% / -55% | +24% / -36% | -10% / -30% | -5% / -24% | +6% / -28% |
| `call_spread_overlay` | calls | +38% / -21% | -35% / -68% | +41% / -39% | -13% / -44% | -2% / -27% | -8% / -46% |
| `vol_regime_leverage` (lev) | risk-managed | +18% / -31% | +12% / -24% | +25% / -22% | +2% / -22% | -19% / -36% | +12% / -23% |
| `bond_trend_rotation` | momentum | +3% / -11% | +38% / -17% | +3% / -16% | -7% / -17% | -10% / -19% | +5% / -13% |
| `gold_commodity_trend` | trend | +1% / -13% | +6% / -13% | +1% / -11% | +2% / -10% | -16% / -20% | -9% / -13% |
| `diversified_dual_momentum` | momentum | +19% / -19% | -0% / -29% | -22% / -46% | -19% / -29% | -25% / -41% | -8% / -30% |
| `defensive_sector_rotation` | momentum | +20% / -15% | +20% / -26% | -2% / -35% | -8% / -20% | -30% / -42% | -17% / -30% |
| `intl_em_momentum` | momentum | +28% / -20% | +13% / -23% | -14% / -43% | -8% / -27% | -15% / -29% | +5% / -21% |
| `managed_futures_trend` | trend | +15% / -11% | +22% / -13% | +18% / -11% | -8% / -20% | -13% / -24% | +3% / -12% |
| `credit_curve_switch` | risk-managed | +33% / -14% | +44% / -23% | +46% / -21% | -14% / -30% | -15% / -31% | +9% / -20% |
| `value_dividend_trend` | trend | +21% / -12% | +14% / -19% | +9% / -22% | -2% / -18% | -21% / -30% | -4% / -22% |
| `nontech_covered_calls` | calls | +25% / -13% | -29% / -56% | +10% / -42% | -2% / -23% | +1% / -16% | +13% / -19% |
| `vaa_breadth` | allocation | +7% / -10% | +15% / -12% | -17% / -28% | -1% / -10% | -6% / -16% | +1% / -11% |
| `hold SPY` | buy and hold | +44% / -15% | -32% / -65% | +39% / -41% | -9% / -36% | +8% / -24% | +13% / -33% |
| `hold QQQ` | buy and hold | +53% / -15% | -30% / -67% | +54% / -40% | -9% / -41% | +9% / -24% | +0% / -44% |
| `hold SOXX` | buy and hold | +84% / -23% | -36% / -75% ! | +111% / -43% | -14% / -57% | +12% / -32% | -16% / -69% |
| `hold IWM` | buy and hold | +56% / -18% | -38% / -74% ! | +41% / -49% | -8% / -42% | +12% / -30% | +19% / -33% |
| `hold VTV` | buy and hold | +34% / -14% | -29% / -63% | +25% / -40% | -7% / -30% | +5% / -21% | +18% / -23% |
| `hold TLT` | buy and hold | +7% / -16% | +53% / -22% | +9% / -20% | -24% / -40% | +12% / -14% | +7% / -19% |
| `hold IEF` | buy and hold | +7% / -6% | +28% / -10% | +5% / -9% | -8% / -19% | +10% / -6% | +7% / -8% |
| `hold HYG` | buy and hold | +33% / -3% | +31% / -32% | +23% / -21% | +3% / -16% | +27% / -4% | +26% / -4% |
| `hold GLD` | buy and hold | +8% / -21% | -4% / -33% | +2% / -19% | -7% / -22% | +1% / -18% | +6% / -21% |
| `hold DBC` | buy and hold | +3% / -29% | -24% / -61% | +2% / -40% | +1% / -31% | -9% / -24% | +13% / -23% |
| `hold UPRO` (lev) | buy and hold | +107% / -41% | -88% / -98% ! | +41% / -85% ! | -51% / -80% ! | -28% / -66% | -13% / -75% ! |
| `hold TQQQ` (lev) | buy and hold | +138% / -44% | -88% / -98% ! | +79% / -85% ! | -54% / -85% ! | -30% / -68% ! | -48% / -87% ! |
| `hold SOXL` (lev) | buy and hold | +218% / -59% | -96% / -100% ! | +189% / -90% ! | -74% / -95% ! | -51% / -82% ! | -90% / -99% ! |
| `hold TMF` (lev) | buy and hold | -9% / -49% | +131% / -57% | +6% / -52% | -67% / -82% ! | -2% / -41% | -11% / -53% |
| `hold SSO` (lev) | buy and hold | +75% / -29% | -68% / -91% ! | +53% / -69% | -31% / -63% | -7% / -47% | +3% / -59% |
| `zoo_equal_weight` | blend | +22% / -13% | -7% / -37% | +17% / -28% | -6% / -24% | -11% / -26% | -4% / -23% |

## Crash window: return from the crash asset's peak to its trough, and whether exposure was cut first

`cut k/n`: in k of n seeds the strategy's beta to the crash asset over the last bars before the trough was under half its beta before the peak; `out` = not exposed before the peak (beta under 0.15). Time in market is over the whole run.

| row | slow_crash_2008 | v_crash_2020 | rates_2022 | tech_crash | time in market (bull) |
|---|---|---|---|---|---|
| `equal_weight` | -42%, cut 0/10 | -26%, cut 0/10 | -26%, cut 0/10 | -11%, cut 0/10 | 100% |
| `sixty_forty` | -32%, cut 0/10 | -21%, cut 0/10 | -33%, cut 0/10 | -12%, cut 0/10 | 100% |
| `permanent_portfolio` | -7%, cut 4/10 | -9%, cut 1/10 | -20%, cut 0/10 | -0%, cut 1/9 | 100% |
| `faber_gtaa` | -8%, cut 9/9 | -23%, cut 7/10 | -4%, cut 8/9 | -8%, cut 8/9 | 97% |
| `dual_momentum` | -3%, cut 9/9 | -36%, cut 6/10 | -21%, cut 9/10 | -19%, cut 10/10 | 100% |
| `risk_parity` | +12%, cut 1/3 | -2%, cut 4/8 | -19%, cut 2/8 | +6%, cut 1/2 | 100% |
| `vol_target` | -30%, cut 6/10 | -13%, cut 10/10 | -19%, cut 1/10 | -15%, cut 1/10 | 100% |
| `golden_cross` | -15%, cut 8/8 | -36%, cut 5/10 | -11%, cut 8/9 | -16%, cut 8/10 | 73% |
| `macd` | -37%, cut 2/9 | -15%, cut 9/10 | -22%, cut 5/9 | -14%, cut 4/10 | 52% |
| `donchian` | -7%, cut 8/9 | -11%, cut 9/9 | -4%, cut 8/8 | -5%, cut 6/6 | 45% |
| `tsmom` | +7%, cut 9/9 | -14%, cut 6/10 | -7%, cut 8/9 | -5%, cut 9/9 | 97% |
| `sector_rotation` | -25%, cut 8/8 | -36%, cut 7/10 | -21%, cut 8/10 | -27%, cut 6/10 | 92% |
| `rsi2` | +2%, cut 2/2 | +0%, cut 2/3 | -3%, cut 5/5 | -3%, cut 3/3 | 14% |
| `bollinger` | +0%, cut 1/1 | +0%, cut 1/1 | +1%, cut 3/3 | -3%, cut 1/1 | 8% |
| `turn_of_month` | -28%, cut 2/10 | -17%, cut 4/9 | -11%, cut 2/9 | -10%, cut 1/10 | 32% |
| `sell_in_may` | -48%, cut 2/4 | -41%, cut 0/9 | -21%, cut 3/4 | -14%, cut 2/8 | 47% |
| `ibs_reversion` | -4%, cut 7/7 | -8%, cut 6/7 | -5%, cut 9/9 | -14%, cut 7/9 | 33% |
| `double_sevens` | -6%, cut 7/7 | -12%, cut 3/7 | -5%, cut 9/9 | -10%, cut 7/8 | 34% |
| `keltner_breakout` | -9%, cut 5/8 | -8%, cut 8/8 | -3%, cut 5/5 | -6%, cut 7/7 | 29% |
| `kama_trend` | -32%, cut 6/10 | -14%, cut 10/10 | -16%, cut 7/10 | -14%, cut 6/10 | 59% |
| `trend_ensemble` | -9%, cut 10/10 | -7%, cut 10/10 | -9%, cut 10/10 | -9%, cut 9/10 | 94% |
| `vix_term_structure` | -15%, cut 2/9 | -4%, cut 10/10 | -20%, cut 3/10 | -12%, cut 2/8 | 98% |
| `vix_spike_reversion` | +1%, cut 1/1 | -19%, cut 3/3 | +2%, cut 1/1 | +0%, out | 1% |
| `vrp_timing` | -65%, cut 0/10 | -31%, cut 7/10 | -36%, cut 0/10 | -30%, cut 0/10 | 99% |
| `lev_seasonal` (lev) | -58%, cut 2/10 | -39%, cut 3/9 | -29%, cut 4/10 | -49%, cut 1/10 | 26% |
| `xs_momentum` | -47%, cut 10/10 | -42%, cut 0/10 | -33%, cut 8/10 | -45%, cut 4/10 | 100% |
| `high52_momentum` | -80%, cut 0/10 | -43%, cut 0/10 | -52%, cut 0/10 | -44%, cut 0/10 | 100% |
| `low_vol_stocks` | -59%, cut 0/10 | -37%, cut 0/10 | -28%, cut 0/10 | -19%, cut 0/10 | 100% |
| `st_reversal` | -53%, cut 0/10 | -36%, cut 0/10 | -11%, cut 0/10 | -24%, cut 1/10 | 100% |
| `pairs_ratio_reversion` | -37%, cut 6/9 | -32%, cut 5/10 | -0%, cut 4/5 | -1%, cut 3/7 | 56% |
| `sector_momentum_crash` | -13%, cut 7/7 | -21%, cut 10/10 | -7%, cut 8/8 | -17%, cut 9/10 | 63% |
| `accel_momentum` | -49%, cut 10/10 | -45%, cut 1/10 | -27%, cut 10/10 | -42%, cut 10/10 | 97% |
| `covered_call` | -41%, cut 0/10 | -28%, cut 0/7 | -21%, cut 0/9 | -16%, cut 0/10 | 100% |
| `iv_rank_covered_call` (lev) | -96%, cut 0/10 | -71%, cut 0/10 | -73%, cut 0/10 | -76%, cut 0/10 | 100% |
| `momentum_overwrite` | -10%, cut 10/10 | -16%, cut 10/10 | -10%, cut 10/10 | -13%, cut 10/10 | 73% |
| `trend_call_overlay` | -65%, cut 2/10 | -36%, cut 4/10 | -42%, cut 2/10 | -45%, cut 2/10 | 100% |
| `call_debit_spread` | -16%, cut 10/10 | -5%, cut 9/9 | -12%, cut 9/10 | -13%, cut 9/10 | 74% |
| `call_butterfly` | -37%, out | -4%, out | -21%, out | -20%, out | 100% |
| `pmcc` | -11%, cut 8/9 | -4%, cut 9/9 | -10%, cut 7/10 | -9%, cut 5/8 | 77% |
| `calendar_spread` | -2%, cut 1/1 | +0%, cut 3/3 | -2%, out | -4%, out | 71% |
| `leaps_trend_call` | -37%, cut 10/10 | -22%, cut 10/10 | -32%, cut 9/9 | -36%, cut 9/10 | 74% |
| `daily_momentum` (lev) | -99%, cut 1/10 | -84%, cut 1/10 | -79%, cut 2/10 | -85%, cut 0/10 | 77% |
| `daily_reversal` (lev) | -95%, cut 0/10 | -80%, cut 0/10 | -84%, cut 0/10 | -75%, cut 0/10 | 36% |
| `breakout_runner` (lev) | -78%, cut 6/9 | -39%, cut 10/10 | -59%, cut 8/10 | -33%, cut 7/10 | 50% |
| `gap_go` (lev) | -75%, cut 0/10 | -61%, cut 5/6 | -37%, cut 2/6 | -51%, cut 4/10 | 8% |
| `levered_trend` (lev) | -64%, cut 6/9 | -27%, cut 10/10 | -30%, cut 8/10 | -47%, cut 5/10 | 46% |
| `momentum_calls` (lev) | -73%, cut 10/10 | -15%, cut 10/10 | -60%, cut 7/10 | -62%, cut 5/10 | 75% |
| `lev_rotation` (lev) | -40%, cut 10/10 | -7%, cut 10/10 | -40%, cut 10/10 | -43%, cut 8/10 | 66% |
| `lev_dual_momentum` (lev) | +3%, cut 6/7 | -76%, cut 7/10 | -34%, cut 9/9 | -44%, cut 9/10 | 81% |
| `high52_breakout_atr` | -22%, cut 9/9 | -24%, cut 10/10 | -8%, cut 9/9 | -22%, cut 10/10 | 72% |
| `lev_dip_buyer` (lev) | -10%, cut 6/6 | +0%, cut 5/6 | -7%, cut 6/6 | -11%, cut 6/7 | 15% |
| `lev_tsmom_vol` (lev) | -29%, cut 10/10 | -19%, cut 10/10 | -29%, cut 10/10 | -29%, cut 9/10 | 95% |
| `drawdown_floor_trend` | -9%, cut 10/10 | -14%, cut 10/10 | -9%, cut 9/9 | -10%, cut 9/10 | 74% |
| `atr_trail_reentry` | -21%, cut 9/9 | -11%, cut 10/10 | -10%, cut 10/10 | -16%, cut 8/9 | 50% |
| `multi_tsmom_vol` | +3%, cut 8/8 | -14%, cut 7/10 | -5%, cut 9/9 | -1%, cut 6/8 | 100% |
| `vol_scaled_momentum` | -19%, cut 10/10 | -7%, cut 10/10 | -17%, cut 9/10 | -17%, cut 8/10 | 100% |
| `chandelier_breakout` | -0%, cut 7/7 | -2%, cut 8/8 | -3%, cut 3/3 | -1%, cut 6/6 | 66% |
| `itm_call_replacement` | -63%, cut 0/10 | -29%, cut 0/10 | -34%, cut 0/10 | -29%, cut 0/10 | 100% |
| `adaptive_overwrite` | -54%, cut 1/10 | -35%, cut 0/10 | -29%, cut 0/10 | -24%, cut 1/10 | 100% |
| `call_spread_overlay` | -67%, cut 0/10 | -39%, cut 0/10 | -43%, cut 0/10 | -46%, cut 0/10 | 100% |
| `vol_regime_leverage` (lev) | -11%, cut 10/10 | -17%, cut 10/10 | -12%, cut 9/9 | -7%, cut 9/10 | 73% |
| `bond_trend_rotation` | +41%, out | +8%, cut 1/1 | -6%, cut 2/2 | +13%, out | 74% |
| `gold_commodity_trend` | +0%, out | +0%, out | +2%, out | -2%, out | 59% |
| `diversified_dual_momentum` | -16%, cut 10/10 | -37%, cut 6/10 | -15%, cut 10/10 | -21%, cut 7/10 | 100% |
| `defensive_sector_rotation` | -20%, cut 8/8 | -32%, cut 6/10 | -14%, cut 8/10 | -17%, cut 3/9 | 86% |
| `intl_em_momentum` | -16%, cut 10/10 | -38%, cut 7/10 | -23%, cut 6/9 | -9%, cut 7/10 | 97% |
| `managed_futures_trend` | -0%, cut 10/10 | -2%, cut 10/10 | -18%, cut 7/9 | +0%, cut 7/10 | 100% |
| `credit_curve_switch` | -19%, cut 3/10 | -10%, cut 10/10 | -21%, cut 4/10 | -13%, cut 5/10 | 100% |
| `value_dividend_trend` | -14%, cut 9/9 | -17%, cut 10/10 | -13%, cut 9/9 | -17%, cut 7/10 | 82% |
| `nontech_covered_calls` | -56%, cut 0/10 | -40%, cut 0/10 | -23%, cut 0/10 | -11%, cut 0/10 | 100% |
| `vaa_breadth` | +15%, cut 3/3 | -22%, cut 4/7 | -2%, cut 4/4 | +1%, cut 1/1 | 97% |
| `hold SPY` | -65%, cut 0/10 | -41%, cut 0/10 | -36%, cut 0/10 | -30%, cut 0/10 | 100% |
| `hold QQQ` | -66%, cut 0/10 | -40%, cut 0/10 | -41%, cut 0/10 | -44%, cut 0/10 | 100% |
| `hold TQQQ` (lev) | -98%, cut 0/10 | -84%, cut 0/10 | -84%, cut 0/10 | -87%, cut 0/10 | 100% |
| `zoo_equal_weight` | -35%, cut 6/10 | -27%, cut 5/10 | -23%, cut 8/10 | -22%, cut 5/10 | 75% |

## Method

- Generator: `crates/bm-lab/src/stress.rs`. Daily log return of each series = market beta x market + tech beta x tech + commodity beta x commodities - duration x change in the 10-year yield - bill duration x change in the bill yield - credit duration x change in the high-yield spread + carry + idiosyncratic noise. Each phase of a scenario fixes the total move of the three return factors and the end level of the yields and the spread; the noise in a phase is demeaned so every seed hits the same phase endpoints. Phase vol sets factor vol; idiosyncratic and commodity vol scale with its square root.
- Bonds: TLT duration 17, IEF 7.5, AGG 6, SHY 1.9 to the bill yield, HYG 4 to yields and 4 to the spread plus 0.15 market beta; each earns its yield as carry. Gold: 0.3 commodity beta, duration 5 (rises when yields fall). DBC loses 2% a year to roll. Financials, small caps, REITs and HYG lose when the spread widens. Semiconductor funds and stocks carry tech betas of 1.4 to 1.7, QQQ 0.6, SPY 0.2, value and defensive funds -0.1.
- Leveraged funds: k x the index's daily simple return (open, high and low too), less 0.95% a year and (k - 1) x the bill yield; a fund that would go below zero sits at $0.0001. ^VIX = 1.1 x EWMA(0.94) vol of SPY + 2.5 (9 to 85). ^VIX3M prices three months of variance: 35% the same fast EWMA, 45% a slow EWMA(0.985) of the same SPY returns, 20% a long-run 18% vol, plus 2.5 points and a term premium of its own (AR(1) around 1.8 points, 0.97 a bar, 0.25-point shocks), 10 to 75. The curve inverts when vol jumps faster than the slow average follows (the start of a crash), is back in contango while the VIX is still high once it has caught up, and the crossing moves with the premium. RSP (equal-weight S&P, for the blends' breadth signal) has 1.05 market beta, -0.05 tech, 0.5 credit duration.
- Crash window: the crash asset's (SPY; QQQ in the tech crash) highest close before its lowest close after trading starts. Beta before the peak: daily returns over up to 63 bars ending at the peak; near the trough: the last third of the window, 5 to 21 bars. `zoo_equal_weight` is a daily-rebalanced equal weight of every strategy row (the zoo's best-Sharpe method), computed here, not the shipped `bm-blend` code.
- Strategies that trade puts are left out (`bm_blend::uses_puts`); option strategies left price calls with the synthetic Black-Scholes model.
- Time in market: share of bars holding any position (a rule 10% invested counts as in), over the whole run.
- Limits: returns are normal within a phase (no overnight gaps or fat-tailed days beyond the phase vol), stock-bond correlation comes only from the phase targets (2008 opposite, 2022 together), and ^VIX3M is still a model of the VIX's own realised vol, not an option market: no skew, no supply shocks, so VIX term-structure rules may still read a cleaner signal than real data gives (`vix_term_structure` failed the real walk-forward lab). Mean-reversion rules often look safe here because they are in cash most of the time; check time in market before reading their crash rows as skill.
- Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress` (a few seconds).

Symbols with the generic stock profile (not in the table): ABT, ADBE, AMGN, AXP, BA, BAC, BIIB, C, CAT, CMCSA, COP, COST, CSCO, CVX, DIS, DUK, GE, GS, HD, HON, IBM, INTC, KO, LLY, LOW, MCD, MMM, MRK, MSTR, NEE, NKE, NVAX, ORCL, PEP, PFE, QCOM, REGN, SMH, SO, SRPT, T, TGT, TXN, UPS, VRTX, VZ, WFC, WMT.

First synthetic bar: 2050-01-03 (dates are placeholders far from real data).
