# Out-of-sample stress check on SYNTHETIC worlds (`bm-lab stress --unseen`)

**Not market data.** Every price here comes from the same seeded five-factor generator as `stress.md` (`crates/bm-lab/src/stress.rs`). The round-eleven rules S99-S105 had their defaults picked on synthetic seeds 1 to 32, and every rule has been read against the six original shapes on seeds 1 to 10 for several rounds, so `stress.md` flatters them. This report reruns the same rows on worlds nobody has looked at: **fresh seeds** (original shapes, seeds 1001 to 1020) and **unseen shapes** (perturbed shapes, seeds 1001 to 1020), next to the **in-sample** runs (original shapes, seeds 1 to 10). The perturbations below were fixed before the first run and not changed after it. Default parameters, 2 bps slippage, trading from 126 bars before each scenario starts. A **blow-up** is a run with a drawdown of 75% or more; a row **protected** in a crash when its median loss from the crash asset's peak to its trough was under half the crash asset's own. The fresh and unseen sets have 20 seeds per scenario against 10 in-sample, so their worst-of-run numbers get twice the draws: compare blow-up counts as rates and lean on the medians.

## Conclusions

**The unseen shapes are harsher on buy and hold** (median max drawdown, in-sample original then unseen shape, in the order steady_bull / bumpy_bull, slow_crash_2008 / fast_crash_2008, v_crash_2020 / slow_deep_v, rates_2022 / rates_shock_2022, sideways_chop / volatile_chop, tech_crash / tech_contagion; blow-ups in-sample / fresh / unseen): `hold SPY` -15% then -24%, -65% then -63%, -41% then -50%, -36% then -41%, -24% then -30%, -33% then -51% (blow-ups 0 / 0 / 0); `hold QQQ` -15% then -25%, -67% then -65%, -40% then -50%, -41% then -46%, -24% then -32%, -44% then -60% (blow-ups 0 / 0 / 0); `hold UPRO` -41% then -60%, -98% then -97%, -85% then -92%, -80% then -85%, -66% then -82%, -75% then -92% (blow-ups 35 / 64 / 100); `hold TQQQ` -44% then -61%, -98% then -97%, -85% then -91%, -85% then -88%, -68% then -85%, -87% then -96% (blow-ups 41 / 80 / 100); `zoo_equal_weight` -13% then -18%, -35% then -29%, -26% then -28%, -23% then -26%, -28% then -30%, -22% then -30% (blow-ups 0 / 0 / 0).

**S99-S105** (the crash-aware rules tuned on seeds 1 to 32):

- Blow-ups: 0 of 420 runs in-sample, 0 of 840 on fresh seeds, 2 of 840 on the unseen shapes. Deepest drawdown of any run: -64% (`lev_risk_parity`) in-sample, -72% (`itm_leaps_trend`) on fresh seeds, -77% (`itm_leaps_trend`) unseen.
- Median drawdown, unseen shape minus its in-sample original (points, positive = deeper): +0 at the median of the 42 rule x shape pairs, +8 at the largest (`itm_leaps_trend` in volatile_chop); each rule's median across the six shapes moved by a median of +0.

| rule | blow-ups in-sample / fresh / unseen | deepest drawdown in-sample / fresh / unseen | median drawdown in-sample / unseen | crash-window loss in-sample / unseen | protected in-sample / unseen | worst unseen shape (median drawdown) | bull return in-sample / unseen |
|---|---|---|---|---|---|---|---|
| S99 `lev_sector_momentum` (lev) | 0/60 / 0/120 / 0/120 | -56% / -58% / -48% | -29% / -28% | -8% / -9% | 4/4 / 4/4 | bumpy_bull -31% | +19% / +14% |
| S100 `lev_trend_atr` (lev) | 0/60 / 0/120 / 0/120 | -63% / -63% / -58% | -31% / -32% | -18% / -18% | 3/4 / 3/4 | volatile_chop -44% | +27% / +57% |
| S101 `lev_dip_contango` (lev) | 0/60 / 0/120 / 0/120 | -41% / -49% / -50% | -16% / -16% | +1% / +0% | 4/4 / 4/4 | bumpy_bull -22% | -1% / +30% |
| S102 `lev_dual_speed` (lev) | 0/60 / 0/120 / 0/120 | -59% / -48% / -56% | -29% / -29% | -11% / -14% | 4/4 / 4/4 | volatile_chop -49% | +17% / +50% |
| S103 `lev_risk_parity` (lev) | 0/60 / 0/120 / 0/120 | -64% / -65% / -66% | -29% / -28% | -7% / -4% | 3/4 / 4/4 | volatile_chop -57% | +9% / +13% |
| S104 `beta_momentum_brake` | 0/60 / 0/120 / 0/120 | -47% / -51% / -47% | -24% / -24% | -9% / -10% | 4/4 / 4/4 | volatile_chop -39% | +16% / +6% |
| S105 `itm_leaps_trend` | 0/60 / 0/120 / 2/120 | -59% / -72% / -77% | -31% / -26% | -15% / -13% | 4/4 / 4/4 | volatile_chop -61% | +13% / +23% |

- Reading: 2 blow-ups in 840 unseen runs (0.2%) and 0 in 840 on fresh seeds, against 0 in 420 in-sample. Out of sample here means new seeds and new shapes from the same generator (normal days, no gaps, a modelled VIX), the assumptions these rules were built against: it rules out tuning to particular paths or shapes, not tuning to the model.
- Blew up out of sample: S105 `itm_leaps_trend` (unseen: volatile_chop 2).
- Did not protect in an unseen crash shape: S100 `lev_trend_atr` (lev) (rates_shock_2022).

**Robust across shapes** (no blow-up in any run of the three sets, protected in all 4 crash shapes in-sample and all 4 unseen, and no unseen shape with a median drawdown more than 10 points deeper than its in-sample original):

- Strategies (26 of 78): `donchian` (deepest unseen drawdown -20%, bumpy bull +28%), `tsmom` (deepest unseen drawdown -30%, bumpy bull +10%), `rsi2` (deepest unseen drawdown -43%, bumpy bull +8%), `bollinger` (deepest unseen drawdown -26%, bumpy bull +5%), `turn_of_month` (deepest unseen drawdown -54%, bumpy bull +23%), `double_sevens` (deepest unseen drawdown -51%, bumpy bull +11%), `keltner_breakout` (deepest unseen drawdown -40%, bumpy bull +20%), `trend_ensemble` (deepest unseen drawdown -21%, bumpy bull +28%), `vix_spike_reversion` (deepest unseen drawdown -27%, bumpy bull +2%), `momentum_overwrite` (deepest unseen drawdown -57%, bumpy bull +30%), `call_debit_spread` (deepest unseen drawdown -41%, bumpy bull -11%), `pmcc` (deepest unseen drawdown -29%, bumpy bull -6%), `calendar_spread` (deepest unseen drawdown -26%, bumpy bull -9%), `drawdown_floor_trend` (deepest unseen drawdown -34%, bumpy bull +24%), `atr_trail_reentry` (deepest unseen drawdown -49%, bumpy bull +28%), `multi_tsmom_vol` (deepest unseen drawdown -21%, bumpy bull +6%), `vol_scaled_momentum` (deepest unseen drawdown -36%, bumpy bull +27%), `chandelier_breakout` (deepest unseen drawdown -21%, bumpy bull +15%), `vol_regime_leverage` (lev) (deepest unseen drawdown -56%, bumpy bull +44%), `bond_trend_rotation` (deepest unseen drawdown -33%, bumpy bull -5%), `gold_commodity_trend` (deepest unseen drawdown -35%, bumpy bull -9%), `managed_futures_trend` (deepest unseen drawdown -35%, bumpy bull +14%), `lev_sector_momentum` (lev) (deepest unseen drawdown -48%, bumpy bull +14%), `lev_dip_contango` (lev) (deepest unseen drawdown -50%, bumpy bull +30%), `lev_dual_speed` (lev) (deepest unseen drawdown -56%, bumpy bull +50%), `beta_momentum_brake` (deepest unseen drawdown -47%, bumpy bull +6%).
- Templates (2 of 12): `call-overwriter` (deepest unseen drawdown -60%, bumpy bull +9%), `guarded-core-and-satellite-60-40` (deepest unseen drawdown -37%, bumpy bull +29%).

**Where it falls apart**

- No blow-up in-sample, blow-ups out of sample (set: scenario and seeds): `leaps_trend_call` (unseen: volatile_chop 2), `high52_breakout_atr` (unseen: volatile_chop 1), `itm_leaps_trend` (unseen: volatile_chop 2).
- Protected in all 4 in-sample crash shapes, not in an unseen one (unseen shape: median crash-window return vs the crash asset's): none.
- Median drawdown more than 10 points deeper in an unseen shape than in its in-sample original (38 rows; the 15 largest, by points): `gap_go` (lev) (volatile_chop +36), `lev_dual_momentum` (lev) (bumpy_bull +28), `golden_cross` (volatile_chop +24), `iv_rank_covered_call` (lev) (volatile_chop +20), `nontech_covered_calls` (tech_contagion +19), `levered_trend` (lev) (volatile_chop +19), `sell_in_may` (tech_contagion +19), `low_vol_stocks` (tech_contagion +18), `vrp_timing` (tech_contagion +17), `itm_call_replacement` (tech_contagion +17), `diversified_dual_momentum` (volatile_chop +16), `high52_momentum` (tech_contagion +16), `call_butterfly` (volatile_chop +16), `dual_momentum` (volatile_chop +16), `xs_momentum` (bumpy_bull +16).

**Allocator templates** (the app's list, `bm_blend::templates`; median drawdown per unseen shape, `!` = a blow-up in some seed; protected = crash shapes where the median crash-window loss was under half the crash asset's; largest change = the unseen shape whose median drawdown grew most against its original, in points)

| template | shape | blow-ups in-sample / fresh / unseen | deepest drawdown in-sample / unseen | protected in-sample / unseen | largest change | bumpy_bull | fast_crash_2008 | slow_deep_v | rates_shock_2022 | volatile_chop | tech_contagion |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `levered-trend-rider` | regime switch, leveraged risk-on | 2/60 / 3/120 / 0/120 | -77% / -74% | 1/4 / 1/4 | bumpy_bull +7 | -42% | -34% | -47% | -48% | -48% | -49% |
| `call-overwriter` | regime switch, calls | 0/60 / 0/120 / 0/120 | -54% / -60% | 4/4 / 4/4 | bumpy_bull +8 | -28% | -19% | -23% | -23% | -46% | -32% |
| `momentum-basket` | regime switch, leveraged risk-on | 0/60 / 0/120 / 0/120 | -58% / -64% | 1/4 / 2/4 | bumpy_bull +9 | -38% | -27% | -42% | -38% | -43% | -43% |
| `risk-balanced-momentum` | regime switch, leveraged risk-on | 0/60 / 0/120 / 0/120 | -54% / -73% | 1/4 / 2/4 | volatile_chop +16 | -33% | -21% | -39% | -35% | -62% | -39% |
| `three-state-market-regime` | regime switch, leveraged risk-on | 0/60 / 0/120 / 0/120 | -63% / -71% | 1/4 / 2/4 | bumpy_bull +11 | -39% | -28% | -38% | -45% | -51% | -40% |
| `credit-confirmed-trend` | regime switch, leveraged risk-on | 0/60 / 0/120 / 0/120 | -55% / -66% | 1/4 / 2/4 | bumpy_bull +9 | -32% | -24% | -40% | -37% | -48% | -33% |
| `family-balanced-aggressive` | regime switch, family-balanced | 0/60 / 0/120 / 0/120 | -47% / -63% | 1/4 / 2/4 | volatile_chop +12 | -27% | -18% | -33% | -37% | -45% | -31% |
| `capped-family-balanced` | regime switch, family-balanced | 0/60 / 0/120 / 0/120 | -52% / -68% | 1/4 / 1/4 | bumpy_bull +11 | -32% | -21% | -37% | -35% | -50% | -40% |
| `core-and-satellite-60-40` | core and satellite | 0/60 / 0/120 / 0/120 | -51% / -62% | 2/4 / 3/4 | volatile_chop +9 | -26% | -16% | -26% | -30% | -51% | -34% |
| `aggressive-with-diversified-risk-off` | regime switch, diversified risk-off | 2/60 / 4/120 / 0/120 | -82% / -67% | 2/4 / 2/4 | bumpy_bull +5 | -43% | -29% | -31% | -36% | -35% | -44% |
| `guarded-aggressive` | regime switch, diversified risk-off | 1/60 / 2/120 / 0/120 | -75% / -66% | 4/4 / 4/4 | bumpy_bull +7 | -42% | -28% | -35% | -33% | -36% | -36% |
| `guarded-core-and-satellite-60-40` | core and satellite | 0/60 / 0/120 / 0/120 | -49% / -37% | 4/4 / 4/4 | rates_shock_2022 +4 | -23% | -15% | -22% | -26% | -28% | -24% |

## Perturbed shapes (fixed before the first run)

Each varies one original scenario of `stress.md` and keeps its starting yields and the rest of its phases. Medians across seeds; `bars` is the crash asset's peak to trough.

| unseen shape | varies | what changed | crash asset peak to trough (bars), unseen vs in-sample | SPY | QQQ | TLT | TQQQ | VIX peak |
|---|---|---|---|---|---|---|---|---|
| `bumpy_bull` | `steady_bull` | The steady bull's +45% over 756 bars, but at 16% vol (13% in-sample) and with a 30-bar -14% correction at 35% vol after 300 bars (spread to 4.6%). | - vs - | +55% | +61% | +8% | +148% | 41 |
| `fast_crash_2008` | `slow_crash_2008` | The 2008 shape's four falling phases at half their length (rollover 60, decline 100, crash 55, final leg 30 bars; 245 bars to the trough instead of 490), same moves, vols, yields and spread; same 250-bar recovery. | -63% (269) vs -65% (448) | -32% | -31% | +36% | -85% | 72 |
| `slow_deep_v` | `v_crash_2020` | The 2020 shape with a deeper, slower fall: market -45% over 60 bars at 65% vol (in-sample -34% in 23 at 85%), spread to 10%, yields to 0.6%; a 90-bar +35% rebound, then recovery; same total length. | -50% (72) vs -41% (24) | +16% | +27% | +13% | +5% | 82 |
| `rates_shock_2022` | `rates_2022` | The 2022 shape with the rate rise front-loaded and larger: the 10-year yield 1.5% to 3.5% in the first 30 bars while stocks fall 15% at 32% vol, then on to 5.0% (in-sample 4.2%) with bills at 5%; stocks about -35% peak to trough in three legs, same total length. | -41% (301) vs -36% (294) | -7% | -11% | -32% | -62% | 42 |
| `volatile_chop` | `sideways_chop` | Twelve +15% / -13% market swings of 63 bars at 30% vol (in-sample eight +10% / -9.1% swings of 95 bars at 20%); ends where it started; rates flat. | - vs - | +3% | +5% | +13% | -61% | 47 |
| `tech_contagion` | `tech_crash` | The tech run-up, then tech -35% over 150 bars (market -5%), then contagion: market -30% over 120 bars at 45% vol, spread to 9%, bills to 0.3%, commodities -20%; then a 280-bar recovery. QQQ about -50%, SPY about -40%. | -60% (251) vs -44% (238) | +3% | -10% | +11% | -70% | 62 |

## Every row: median max drawdown, in-sample original then unseen shape

`!` = a blow-up in some seed of that unseen shape. Blow-ups are counted over all runs of a set.

| row | family | blow-ups in-sample / fresh / unseen | steady_bull then bumpy_bull | slow_crash_2008 then fast_crash_2008 | v_crash_2020 then slow_deep_v | rates_2022 then rates_shock_2022 | sideways_chop then volatile_chop | tech_crash then tech_contagion |
|---|---|---|---|---|---|---|---|---|
| `equal_weight` | allocation | 0 / 0 / 0 | -11% then -15% | -43% then -42% | -26% then -33% | -28% then -33% | -15% then -18% | -16% then -30% |
| `sixty_forty` | allocation | 0 / 0 / 0 | -11% then -13% | -36% then -34% | -22% then -28% | -34% then -40% | -15% then -19% | -17% then -28% |
| `permanent_portfolio` | allocation | 0 / 0 / 0 | -7% then -9% | -17% then -13% | -10% then -12% | -23% then -28% | -9% then -10% | -8% then -13% |
| `faber_gtaa` | trend | 0 / 0 / 0 | -9% then -14% | -12% then -10% | -26% then -19% | -10% then -12% | -25% then -38% | -15% then -16% |
| `dual_momentum` | trend | 0 / 0 / 0 | -16% then -26% | -18% then -18% | -39% then -32% | -29% then -28% | -25% then -41% | -24% then -28% |
| `risk_parity` | risk-managed | 0 / 0 / 0 | -8% then -9% | -12% then -10% | -8% then -9% | -23% then -29% | -8% then -8% | -8% then -10% |
| `vol_target` | risk-managed | 0 / 0 / 0 | -14% then -14% | -31% then -32% | -13% then -19% | -19% then -22% | -15% then -13% | -17% then -21% |
| `golden_cross` | trend | 0 / 0 / 0 | -15% then -23% | -21% then -17% | -39% then -30% | -23% then -28% | -36% then -59% | -21% then -24% |
| `macd` | trend | 0 / 0 / 0 | -12% then -17% | -41% then -39% | -17% then -28% | -25% then -23% | -18% then -25% | -21% then -34% |
| `donchian` | trend | 0 / 0 / 0 | -9% then -9% | -12% then -8% | -13% then -10% | -9% then -8% | -11% then -10% | -10% then -12% |
| `tsmom` | trend | 0 / 0 / 0 | -8% then -11% | -7% then -9% | -15% then -13% | -9% then -12% | -13% then -20% | -11% then -13% |
| `sector_rotation` | momentum | 0 / 0 / 0 | -17% then -27% | -29% then -21% | -41% then -36% | -23% then -33% | -47% then -50% | -33% then -33% |
| `rsi2` | mean reversion | 0 / 0 / 0 | -8% then -9% | -6% then -6% | -10% then -9% | -9% then -6% | -10% then -16% | -12% then -10% |
| `bollinger` | mean reversion | 0 / 0 / 0 | -5% then -7% | -5% then -5% | -5% then -7% | -6% then -5% | -8% then -11% | -7% then -8% |
| `turn_of_month` | seasonal | 0 / 0 / 0 | -10% then -12% | -33% then -31% | -19% then -21% | -20% then -18% | -16% then -22% | -19% then -24% |
| `sell_in_may` | seasonal | 0 / 0 / 0 | -11% then -25% | -53% then -31% | -41% then -51% | -26% then -25% | -27% then -29% | -25% then -43% |
| `ibs_reversion` | mean reversion | 0 / 0 / 0 | -11% then -17% | -15% then -10% | -24% then -13% | -11% then -14% | -17% then -32% | -21% then -19% |
| `double_sevens` | mean reversion | 0 / 0 / 0 | -11% then -19% | -19% then -12% | -24% then -26% | -14% then -17% | -23% then -28% | -19% then -17% |
| `keltner_breakout` | trend | 0 / 0 / 0 | -10% then -10% | -16% then -12% | -19% then -13% | -11% then -12% | -13% then -17% | -13% then -17% |
| `kama_trend` | trend | 0 / 0 / 0 | -12% then -14% | -38% then -32% | -19% then -21% | -23% then -19% | -22% then -26% | -20% then -31% |
| `trend_ensemble` | trend | 0 / 0 / 0 | -10% then -10% | -12% then -9% | -9% then -10% | -10% then -10% | -12% then -15% | -11% then -12% |
| `vix_term_structure` | risk-managed | 0 / 0 / 0 | -15% then -15% | -23% then -21% | -15% then -15% | -23% then -18% | -24% then -22% | -21% then -16% |
| `vix_spike_reversion` | mean reversion | 0 / 0 / 0 | -3% then -8% | -8% then -3% | -22% then -17% | -4% then -6% | -4% then -8% | -4% then -5% |
| `vrp_timing` | risk-managed | 0 / 0 / 0 | -15% then -24% | -65% then -63% | -34% then -47% | -36% then -41% | -24% then -30% | -33% then -51% |
| `lev_seasonal` (lev) | seasonal | 5 / 10 / 12 | -26% then -33% | -67% then -70% ! | -52% then -56% ! | -45% then -46% ! | -44% then -55% ! | -60% then -63% ! |
| `xs_momentum` | momentum | 0 / 0 / 0 | -24% then -39% | -53% then -47% | -44% then -56% | -41% then -43% | -48% then -49% | -50% then -58% |
| `high52_momentum` | momentum | 10 / 20 / 27 | -24% then -35% | -81% then -75% ! | -45% then -60% | -56% then -58% | -66% then -79% ! | -50% then -66% |
| `low_vol_stocks` | risk-managed | 0 / 0 / 0 | -16% then -21% | -60% then -59% | -38% then -48% | -29% then -34% | -20% then -27% | -25% then -42% |
| `st_reversal` | mean reversion | 1 / 1 / 0 | -26% then -26% | -60% then -61% | -40% then -50% | -34% then -37% | -27% then -33% | -38% then -53% |
| `pairs_ratio_reversion` | mean reversion | 0 / 0 / 0 | -20% then -19% | -44% then -36% | -37% then -38% | -18% then -21% | -16% then -21% | -21% then -31% |
| `sector_momentum_crash` | momentum | 0 / 0 / 0 | -19% then -28% | -25% then -21% | -28% then -26% | -20% then -20% | -45% then -60% | -30% then -28% |
| `accel_momentum` | momentum | 1 / 1 / 6 | -33% then -39% | -56% then -37% | -49% then -54% | -40% then -41% | -60% then -71% ! | -50% then -58% ! |
| `covered_call` | calls | 0 / 0 / 0 | -9% then -18% | -42% then -42% | -28% then -37% | -21% then -28% | -14% then -21% | -20% then -34% |
| `iv_rank_covered_call` (lev) | calls | 24 / 57 / 85 | -36% then -53% | -96% then -94% ! | -71% then -84% ! | -76% then -81% ! | -52% then -72% ! | -77% then -91% ! |
| `momentum_overwrite` | calls | 0 / 0 / 0 | -11% then -20% | -22% then -15% | -23% then -20% | -18% then -16% | -25% then -35% | -19% then -22% |
| `trend_call_overlay` | calls | 0 / 0 / 0 | -20% then -25% | -66% then -61% | -37% then -49% | -43% then -45% | -30% then -36% | -45% then -60% |
| `call_debit_spread` | calls | 0 / 0 / 0 | -19% then -22% | -24% then -14% | -15% then -14% | -17% then -18% | -25% then -31% | -27% then -20% |
| `call_butterfly` | calls | 1 / 0 / 2 | -47% then -58% | -69% then -54% | -58% then -57% | -49% then -49% | -55% then -71% ! | -56% then -67% |
| `pmcc` | calls | 0 / 0 / 0 | -12% then -13% | -17% then -11% | -11% then -8% | -13% then -12% | -15% then -22% | -17% then -15% |
| `calendar_spread` | calls | 0 / 0 / 0 | -15% then -13% | -18% then -12% | -13% then -15% | -11% then -7% | -11% then -14% | -11% then -13% |
| `leaps_trend_call` | calls | 0 / 0 / 2 | -42% then -45% | -49% then -34% | -34% then -38% | -46% then -41% | -67% then -66% ! | -51% then -47% |
| `daily_momentum` (lev) | momentum | 46 / 93 / 106 | -67% then -70% ! | -99% then -96% ! | -86% then -92% ! | -85% then -90% ! | -84% then -94% ! | -90% then -96% ! |
| `daily_reversal` (lev) | mean reversion | 41 / 76 / 100 | -55% then -68% ! | -97% then -96% ! | -85% then -92% ! | -87% then -84% ! | -68% then -84% ! | -91% then -97% ! |
| `breakout_runner` (lev) | trend | 30 / 45 / 50 | -53% then -59% ! | -88% then -75% ! | -75% then -56% | -70% then -64% ! | -76% then -82% ! | -76% then -83% ! |
| `gap_go` (lev) | momentum | 16 / 33 / 55 | -32% then -49% ! | -86% then -82% ! | -72% then -74% ! | -53% then -64% ! | -42% then -78% ! | -64% then -79% ! |
| `levered_trend` (lev) | trend | 5 / 9 / 11 | -33% then -44% | -69% then -60% ! | -42% then -43% | -49% then -49% | -47% then -66% ! | -60% then -69% ! |
| `momentum_calls` (lev) | calls | 37 / 79 / 69 | -72% then -73% ! | -86% then -78% ! | -61% then -64% ! | -77% then -74% ! | -86% then -87% ! | -87% then -83% ! |
| `lev_rotation` (lev) | momentum | 21 / 42 / 13 | -57% then -61% ! | -68% then -56% ! | -51% then -59% ! | -59% then -61% ! | -86% then -44% | -75% then -63% ! |
| `lev_dual_momentum` (lev) | trend | 20 / 44 / 43 | -44% then -72% ! | -57% then -48% | -81% then -73% ! | -59% then -71% ! | -81% then -90% ! | -58% then -63% ! |
| `high52_breakout_atr` | trend | 0 / 0 / 1 | -26% then -41% | -35% then -22% | -44% then -37% | -25% then -20% | -54% then -64% ! | -40% then -33% |
| `lev_dip_buyer` (lev) | mean reversion | 1 / 1 / 3 | -24% then -36% | -37% then -24% | -22% then -29% | -21% then -24% | -36% then -50% ! | -26% then -33% |
| `lev_tsmom_vol` (lev) | risk-managed | 0 / 0 / 0 | -29% then -29% | -38% then -28% | -25% then -28% | -32% then -30% | -33% then -42% | -34% then -34% |
| `drawdown_floor_trend` | risk-managed | 0 / 0 / 0 | -10% then -12% | -14% then -11% | -15% then -14% | -12% then -12% | -19% then -25% | -15% then -15% |
| `atr_trail_reentry` | trend | 0 / 0 / 0 | -10% then -15% | -27% then -16% | -19% then -15% | -18% then -17% | -25% then -26% | -22% then -25% |
| `multi_tsmom_vol` | trend | 0 / 0 / 0 | -8% then -9% | -6% then -5% | -16% then -12% | -7% then -9% | -14% then -14% | -7% then -9% |
| `vol_scaled_momentum` | momentum | 0 / 0 / 0 | -18% then -19% | -22% then -25% | -13% then -17% | -20% then -23% | -23% then -21% | -22% then -25% |
| `chandelier_breakout` | trend | 0 / 0 / 0 | -5% then -7% | -7% then -5% | -8% then -7% | -6% then -6% | -13% then -13% | -6% then -8% |
| `itm_call_replacement` | calls | 0 / 0 / 0 | -15% then -21% | -63% then -59% | -29% then -43% | -34% then -38% | -26% then -32% | -31% then -48% |
| `adaptive_overwrite` | calls | 0 / 0 / 0 | -14% then -22% | -55% then -52% | -36% then -44% | -30% then -34% | -24% then -36% | -28% then -42% |
| `call_spread_overlay` | calls | 0 / 0 / 0 | -21% then -26% | -68% then -65% | -39% then -51% | -44% then -47% | -27% then -36% | -46% then -61% |
| `vol_regime_leverage` (lev) | risk-managed | 0 / 0 / 0 | -31% then -23% | -24% then -19% | -22% then -23% | -22% then -19% | -36% then -17% | -23% then -21% |
| `bond_trend_rotation` | momentum | 0 / 0 / 0 | -11% then -17% | -17% then -16% | -16% then -16% | -17% then -18% | -19% then -24% | -13% then -18% |
| `gold_commodity_trend` | trend | 0 / 0 / 0 | -13% then -15% | -13% then -16% | -11% then -12% | -10% then -8% | -20% then -23% | -13% then -16% |
| `diversified_dual_momentum` | momentum | 0 / 0 / 0 | -19% then -29% | -29% then -37% | -46% then -42% | -29% then -31% | -41% then -57% | -30% then -42% |
| `defensive_sector_rotation` | momentum | 0 / 0 / 0 | -15% then -25% | -26% then -18% | -35% then -29% | -20% then -28% | -42% then -49% | -30% then -28% |
| `intl_em_momentum` | momentum | 0 / 0 / 0 | -20% then -23% | -23% then -19% | -43% then -30% | -27% then -24% | -29% then -30% | -21% then -22% |
| `managed_futures_trend` | trend | 0 / 0 / 0 | -11% then -12% | -13% then -8% | -11% then -10% | -20% then -18% | -24% then -30% | -12% then -14% |
| `credit_curve_switch` | risk-managed | 0 / 0 / 0 | -14% then -16% | -23% then -14% | -21% then -16% | -30% then -35% | -31% then -38% | -20% then -20% |
| `value_dividend_trend` | trend | 0 / 0 / 0 | -12% then -15% | -19% then -14% | -22% then -19% | -18% then -17% | -30% then -41% | -22% then -24% |
| `nontech_covered_calls` | calls | 0 / 0 / 0 | -13% then -19% | -56% then -58% | -42% then -47% | -23% then -28% | -16% then -22% | -19% then -38% |
| `vaa_breadth` | allocation | 0 / 0 / 0 | -10% then -13% | -12% then -8% | -28% then -19% | -10% then -11% | -16% then -23% | -11% then -11% |
| `lev_sector_momentum` (lev) | momentum | 0 / 0 / 0 | -31% then -31% | -31% then -22% | -27% then -30% | -21% then -25% | -45% then -30% | -27% then -27% |
| `lev_trend_atr` (lev) | trend | 0 / 0 / 0 | -31% then -33% | -32% then -28% | -28% then -32% | -30% then -35% | -46% then -44% | -38% then -31% |
| `lev_dip_contango` (lev) | mean reversion | 0 / 0 / 0 | -27% then -22% | -16% then -17% | -15% then -16% | -16% then -15% | -24% then -13% | -16% then -20% |
| `lev_dual_speed` (lev) | trend | 0 / 0 / 0 | -27% then -28% | -27% then -27% | -30% then -29% | -22% then -23% | -43% then -49% | -32% then -33% |
| `lev_risk_parity` (lev) | allocation | 0 / 0 / 0 | -29% then -32% | -26% then -22% | -26% then -24% | -30% then -26% | -54% then -57% | -33% then -30% |
| `beta_momentum_brake` | momentum | 0 / 0 / 0 | -21% then -25% | -23% then -22% | -24% then -24% | -20% then -22% | -36% then -39% | -28% then -26% |
| `itm_leaps_trend` | calls | 0 / 0 / 2 | -24% then -27% | -32% then -25% | -21% then -20% | -33% then -22% | -52% then -61% ! | -31% then -29% |
| `hold SPY` | buy and hold | 0 / 0 / 0 | -15% then -24% | -65% then -63% | -41% then -50% | -36% then -41% | -24% then -30% | -33% then -51% |
| `hold QQQ` | buy and hold | 0 / 0 / 0 | -15% then -25% | -67% then -65% | -40% then -50% | -41% then -46% | -24% then -32% | -44% then -60% |
| `hold SOXX` | buy and hold | 5 / 14 / 25 | -23% then -31% | -75% then -74% ! | -43% then -57% | -57% then -60% | -32% then -40% | -69% then -79% ! |
| `hold IWM` | buy and hold | 4 / 7 / 4 | -18% then -30% | -74% then -73% ! | -49% then -60% | -42% then -47% | -30% then -36% | -33% then -56% |
| `hold VTV` | buy and hold | 0 / 0 / 0 | -14% then -22% | -63% then -61% | -40% then -50% | -30% then -36% | -21% then -28% | -23% then -43% |
| `hold TLT` | buy and hold | 0 / 0 / 0 | -16% then -17% | -22% then -23% | -20% then -19% | -40% then -49% | -14% then -14% | -19% then -20% |
| `hold IEF` | buy and hold | 0 / 0 / 0 | -6% then -7% | -10% then -10% | -9% then -9% | -19% then -23% | -6% then -6% | -8% then -9% |
| `hold HYG` | buy and hold | 0 / 0 / 0 | -3% then -7% | -32% then -38% | -21% then -26% | -16% then -22% | -4% then -5% | -4% then -18% |
| `hold GLD` | buy and hold | 0 / 0 / 0 | -21% then -24% | -33% then -24% | -19% then -22% | -22% then -29% | -18% then -20% | -21% then -25% |
| `hold DBC` | buy and hold | 0 / 0 / 0 | -29% then -27% | -61% then -58% | -40% then -43% | -31% then -31% | -24% then -25% | -23% then -37% |
| `hold UPRO` (lev) | buy and hold | 35 / 64 / 100 | -41% then -60% | -98% then -97% ! | -85% then -92% ! | -80% then -85% ! | -66% then -82% ! | -75% then -92% ! |
| `hold TQQQ` (lev) | buy and hold | 41 / 80 / 100 | -44% then -61% | -98% then -97% ! | -85% then -91% ! | -85% then -88% ! | -68% then -85% ! | -87% then -96% ! |
| `hold SOXL` (lev) | buy and hold | 50 / 102 / 107 | -59% then -73% ! | -100% then -99% ! | -90% then -95% ! | -95% then -96% ! | -82% then -95% ! | -99% then -100% ! |
| `hold TMF` (lev) | buy and hold | 10 / 20 / 20 | -49% then -48% | -57% then -57% | -52% then -52% | -82% then -89% ! | -41% then -43% | -53% then -51% |
| `hold SSO` (lev) | buy and hold | 10 / 20 / 55 | -29% then -44% | -91% then -89% ! | -69% then -78% ! | -63% then -69% | -47% then -60% | -59% then -79% ! |
| `zoo_equal_weight` | blend | 0 / 0 / 0 | -13% then -18% | -35% then -29% | -26% then -28% | -23% then -26% | -28% then -30% | -22% then -30% |
| `levered-trend-rider` | regime switch, leveraged risk-on | 2 / 3 / 0 | -35% then -42% | -44% then -34% | -47% then -47% | -53% then -48% | -65% then -48% | -55% then -49% |
| `call-overwriter` | regime switch, calls | 0 / 0 / 0 | -20% then -28% | -28% then -19% | -21% then -23% | -21% then -23% | -41% then -46% | -34% then -32% |
| `momentum-basket` | regime switch, leveraged risk-on | 0 / 0 / 0 | -29% then -38% | -33% then -27% | -47% then -42% | -41% then -38% | -55% then -43% | -40% then -43% |
| `risk-balanced-momentum` | regime switch, leveraged risk-on | 0 / 0 / 0 | -22% then -33% | -27% then -21% | -43% then -39% | -35% then -35% | -47% then -62% | -38% then -39% |
| `three-state-market-regime` | regime switch, leveraged risk-on | 0 / 0 / 0 | -28% then -39% | -28% then -28% | -42% then -38% | -45% then -45% | -51% then -51% | -49% then -40% |
| `credit-confirmed-trend` | regime switch, leveraged risk-on | 0 / 0 / 0 | -23% then -32% | -23% then -24% | -43% then -40% | -38% then -37% | -44% then -48% | -37% then -33% |
| `family-balanced-aggressive` | regime switch, family-balanced | 0 / 0 / 0 | -18% then -27% | -20% then -18% | -36% then -33% | -32% then -37% | -33% then -45% | -31% then -31% |
| `capped-family-balanced` | regime switch, family-balanced | 0 / 0 / 0 | -21% then -32% | -26% then -21% | -41% then -37% | -35% then -35% | -43% then -50% | -39% then -40% |
| `core-and-satellite-60-40` | core and satellite | 0 / 0 / 0 | -19% then -26% | -23% then -16% | -32% then -26% | -30% then -30% | -42% then -51% | -31% then -34% |
| `aggressive-with-diversified-risk-off` | regime switch, diversified risk-off | 2 / 4 / 0 | -38% then -43% | -46% then -29% | -30% then -31% | -45% then -36% | -71% then -35% | -48% then -44% |
| `guarded-aggressive` | regime switch, diversified risk-off | 1 / 2 / 0 | -34% then -42% | -32% then -28% | -33% then -35% | -29% then -33% | -69% then -36% | -41% then -36% |
| `guarded-core-and-satellite-60-40` | core and satellite | 0 / 0 / 0 | -20% then -23% | -16% then -15% | -22% then -22% | -22% then -26% | -41% then -28% | -22% then -24% |

## Method

- Same generator, rows, engine and scoring as `stress.md`; only the seeds and the phase tables differ (`crates/bm-lab/src/stress_unseen.rs`). The in-sample set regenerates the published worlds, so its numbers match `stress.csv` and `stress_blends.csv`.
- Medians are across seeds; "median drawdown across shapes" is the median of the six per-shape medians; "crash-window loss" is the median over the crash shapes of the median return from the crash asset's peak to its trough.
- Every limit of `stress.md` holds: normal returns inside a phase, no gaps, a VIX modelled from the synthetic SPY's own vol, hand-made shapes. Passing here means a rule is not tuned to ten particular paths or six particular shapes; it says nothing about real markets.
- Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress --unseen` (under a minute).
