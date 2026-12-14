# Stress test on SYNTHETIC crash scenarios

**Not market data.** Every price here comes from `bm-lab stress`, a seeded five-factor model (market, tech, rates, commodities, credit) shaped like past crashes. It shows how each rule reacts to a crash of a given shape, not what it would have earned. Real crashes have gaps, liquidity holes and correlation breaks this model does not have, and the shapes were chosen by hand. 10 seeds per scenario (seed 1 upward); numbers are medians across seeds unless marked worst. Default parameters, 2 bps slippage, trading from 126 bars before each scenario starts.

## Conclusions

Across the 4 crash scenarios (slow_crash_2008, v_crash_2020, rates_2022, tech_crash), a strategy counts as protecting when its median loss from the crash asset's peak to its trough was under half of the crash asset's own fall, whether it got there by cutting exposure, by holding other assets or by being in cash most of the time. Rules that protected in at least 3 show their time in market and their return in the steady bull (SPY +44%), the price of the protection.

- Protected in all 4 (27): `donchian` (45% in market, bull +21%), `tsmom` (97% in market, bull +10%), `rsi2` (14% in market, bull +7%), `bollinger` (8% in market, bull +8%), `turn_of_month` (32% in market, bull +11%), `ibs_reversion` (33% in market, bull +2%), `double_sevens` (34% in market, bull +8%), `keltner_breakout` (29% in market, bull +16%), `kama_trend` (59% in market, bull +30%), `trend_ensemble` (94% in market, bull +24%), `vix_term_structure` (100% in market, bull +44%), `vix_spike_reversion` (1% in market, bull +8%), `momentum_overwrite` (73% in market, bull +27%), `call_debit_spread` (74% in market, bull -12%), `pmcc` (77% in market, bull -3%), `calendar_spread` (71% in market, bull -12%), `lev_dip_buyer` (lev) (15% in market, bull +12%), `drawdown_floor_trend` (74% in market, bull +19%), `atr_trail_reentry` (50% in market, bull +32%), `multi_tsmom_vol` (100% in market, bull +12%), `vol_scaled_momentum` (100% in market, bull +29%), `chandelier_breakout` (66% in market, bull +11%), `vol_regime_leverage` (lev) (73% in market, bull +18%), `bond_trend_rotation` (74% in market, bull +3%), `gold_commodity_trend` (59% in market, bull +1%), `managed_futures_trend` (100% in market, bull +15%), `value_dividend_trend` (82% in market, bull +21%).
- Protected in 3 of 4 (11): `permanent_portfolio` (100% in market, bull +16%), `faber_gtaa` (97% in market, bull +16%), `risk_parity` (100% in market, bull +15%), `vol_target` (100% in market, bull +40%), `golden_cross` (73% in market, bull +27%), `sector_momentum_crash` (63% in market, bull +8%), `high52_breakout_atr` (72% in market, bull +5%), `diversified_dual_momentum` (100% in market, bull +19%), `defensive_sector_rotation` (86% in market, bull +20%), `credit_curve_switch` (100% in market, bull +33%), `vaa_breadth` (97% in market, bull +7%).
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
- Lost less than half of the crash asset's -65% over the crash window (44 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+41%, out), `vaa_breadth` (+15%, cut 3/3), `risk_parity` (+12%, cut 1/3), `tsmom` (+7%, cut 9/9), `multi_tsmom_vol` (+3%, cut 8/8), `lev_dual_momentum` (+3%, cut 6/7), `rsi2` (+2%, cut 2/2), `vix_spike_reversion` (+1%, cut 1/1), `bollinger` (+0%, cut 1/1), `gold_commodity_trend` (+0%, out), `chandelier_breakout` (-0%, cut 7/7), `managed_futures_trend` (-0%, cut 10/10), `calendar_spread` (-2%, cut 1/1), `dual_momentum` (-3%, cut 9/9), `ibs_reversion` (-4%, cut 7/7), `double_sevens` (-6%, cut 7/7), `donchian` (-7%, cut 8/9), `permanent_portfolio` (-7%, cut 4/10), `faber_gtaa` (-8%, cut 9/9), `drawdown_floor_trend` (-9%, cut 10/10), `keltner_breakout` (-9%, cut 5/8), `trend_ensemble` (-9%, cut 10/10), `lev_dip_buyer` (-10%, cut 6/6), `momentum_overwrite` (-10%, cut 10/10), `vol_regime_leverage` (-11%, cut 10/10), `pmcc` (-11%, cut 8/9), `vix_term_structure` (-12%, cut 9/9), `sector_momentum_crash` (-13%, cut 7/7), `value_dividend_trend` (-14%, cut 9/9), `golden_cross` (-15%, cut 8/8), `intl_em_momentum` (-16%, cut 10/10), `call_debit_spread` (-16%, cut 10/10), `diversified_dual_momentum` (-16%, cut 10/10), `credit_curve_switch` (-19%, cut 3/10), `vol_scaled_momentum` (-19%, cut 10/10), `defensive_sector_rotation` (-20%, cut 8/8), `atr_trail_reentry` (-21%, cut 9/9), `high52_breakout_atr` (-22%, cut 9/9), `sector_rotation` (-25%, cut 8/8), `turn_of_month` (-28%, cut 2/10), `lev_tsmom_vol` (-29%, cut 10/10), `vol_target` (-30%, cut 6/10), `sixty_forty` (-32%, cut 0/10), `kama_trend` (-32%, cut 6/10).
- Lost most over the crash window: `daily_momentum` (-99%), `iv_rank_covered_call` (-96%), `daily_reversal` (-95%), `high52_momentum` (-80%), `breakout_runner` (-78%), `gap_go` (-75%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `bond_trend_rotation` (+41%), `gold_commodity_trend` (+0%), `call_butterfly` (-37%).
- Blow-ups (drawdown of 75% or more in a seed): `accel_momentum` (worst drawdown -76%, 1/10 seeds), `breakout_runner` (leveraged) (worst drawdown -95%, 9/10 seeds), `call_butterfly` (worst drawdown -76%, 1/10 seeds), `daily_momentum` (leveraged) (worst drawdown -100%, 10/10 seeds), `daily_reversal` (leveraged) (worst drawdown -99%, 10/10 seeds), `gap_go` (leveraged) (worst drawdown -93%, 8/10 seeds), `high52_momentum` (worst drawdown -83%, 10/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -97%, 10/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -80%, 2/10 seeds), `lev_rotation` (leveraged) (worst drawdown -91%, 4/10 seeds), `lev_seasonal` (leveraged) (worst drawdown -83%, 3/10 seeds), `levered_trend` (leveraged) (worst drawdown -82%, 2/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 8/10 seeds), `st_reversal` (worst drawdown -79%, 1/10 seeds).
- Equal weight of every strategy: -8% return, -37% max drawdown, -35% over the crash window.

**2020-like V crash**; SPY peak to trough -41%.
- Lost less than half of the crash asset's -41% over the crash window (36 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+8%, cut 1/1), `rsi2` (+0%, cut 2/3), `bollinger` (+0%, cut 1/1), `lev_dip_buyer` (+0%, cut 5/6), `gold_commodity_trend` (+0%, out), `calendar_spread` (+0%, cut 3/3), `chandelier_breakout` (-2%, cut 8/8), `risk_parity` (-2%, cut 4/8), `managed_futures_trend` (-2%, cut 10/10), `call_butterfly` (-4%, out), `pmcc` (-4%, cut 9/9), `vix_term_structure` (-5%, cut 10/10), `call_debit_spread` (-5%, cut 9/9), `vol_scaled_momentum` (-7%, cut 10/10), `trend_ensemble` (-7%, cut 10/10), `lev_rotation` (-7%, cut 10/10), `keltner_breakout` (-8%, cut 8/8), `ibs_reversion` (-8%, cut 6/7), `permanent_portfolio` (-9%, cut 1/10), `credit_curve_switch` (-10%, cut 10/10), `donchian` (-11%, cut 9/9), `atr_trail_reentry` (-11%, cut 10/10), `double_sevens` (-12%, cut 3/7), `vol_target` (-13%, cut 10/10), `tsmom` (-14%, cut 6/10), `drawdown_floor_trend` (-14%, cut 10/10), `multi_tsmom_vol` (-14%, cut 7/10), `kama_trend` (-14%, cut 10/10), `macd` (-15%, cut 9/10), `momentum_calls` (-15%, cut 10/10), `momentum_overwrite` (-16%, cut 10/10), `vol_regime_leverage` (-17%, cut 10/10), `value_dividend_trend` (-17%, cut 10/10), `turn_of_month` (-17%, cut 4/9), `vix_spike_reversion` (-19%, cut 3/3), `lev_tsmom_vol` (-19%, cut 10/10).
- Lost most over the crash window: `daily_momentum` (-84%), `daily_reversal` (-80%), `lev_dual_momentum` (-76%), `iv_rank_covered_call` (-71%), `gap_go` (-61%), `accel_momentum` (-45%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+0%), `call_butterfly` (-4%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -87%, 4/10 seeds), `daily_momentum` (leveraged) (worst drawdown -95%, 8/10 seeds), `daily_reversal` (leveraged) (worst drawdown -93%, 10/10 seeds), `gap_go` (leveraged) (worst drawdown -80%, 3/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -77%, 2/10 seeds), `lev_dip_buyer` (leveraged) (worst drawdown -79%, 1/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -92%, 8/10 seeds), `lev_rotation` (leveraged) (worst drawdown -85%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -78%, 1/10 seeds).
- Equal weight of every strategy: +17% return, -28% max drawdown, -27% over the crash window.

**2022-like stock and bond selloff**; SPY peak to trough -36%.
- Lost less than half of the crash asset's -36% over the crash window (36 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `gold_commodity_trend` (+2%, out), `vix_spike_reversion` (+2%, cut 1/1), `bollinger` (+1%, cut 3/3), `pairs_ratio_reversion` (-0%, cut 4/5), `calendar_spread` (-2%, out), `vaa_breadth` (-2%, cut 4/4), `rsi2` (-3%, cut 5/5), `keltner_breakout` (-3%, cut 5/5), `chandelier_breakout` (-3%, cut 3/3), `donchian` (-4%, cut 8/8), `faber_gtaa` (-4%, cut 8/9), `multi_tsmom_vol` (-5%, cut 9/9), `double_sevens` (-5%, cut 9/9), `ibs_reversion` (-5%, cut 9/9), `bond_trend_rotation` (-6%, cut 2/2), `sector_momentum_crash` (-7%, cut 8/8), `tsmom` (-7%, cut 8/9), `lev_dip_buyer` (-7%, cut 6/6), `vix_term_structure` (-8%, cut 8/10), `high52_breakout_atr` (-8%, cut 9/9), `trend_ensemble` (-9%, cut 10/10), `drawdown_floor_trend` (-9%, cut 9/9), `pmcc` (-10%, cut 7/10), `atr_trail_reentry` (-10%, cut 10/10), `momentum_overwrite` (-10%, cut 10/10), `turn_of_month` (-11%, cut 2/9), `st_reversal` (-11%, cut 0/10), `golden_cross` (-11%, cut 8/9), `vol_regime_leverage` (-12%, cut 9/9), `call_debit_spread` (-12%, cut 9/10), `value_dividend_trend` (-13%, cut 9/9), `defensive_sector_rotation` (-14%, cut 8/10), `diversified_dual_momentum` (-15%, cut 10/10), `kama_trend` (-16%, cut 7/10), `vol_scaled_momentum` (-17%, cut 9/10), `managed_futures_trend` (-18%, cut 7/9).
- Lost most over the crash window: `daily_reversal` (-84%), `daily_momentum` (-79%), `iv_rank_covered_call` (-73%), `momentum_calls` (-60%), `breakout_runner` (-59%), `high52_momentum` (-52%).
- Not exposed to the crash asset before the peak (diversifiers, or already in cash): `gold_commodity_trend` (+2%), `calendar_spread` (-2%), `call_butterfly` (-21%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -78%, 4/10 seeds), `daily_momentum` (leveraged) (worst drawdown -93%, 9/10 seeds), `daily_reversal` (leveraged) (worst drawdown -94%, 8/10 seeds), `gap_go` (leveraged) (worst drawdown -76%, 1/10 seeds), `iv_rank_covered_call` (leveraged) (worst drawdown -88%, 6/10 seeds), `lev_rotation` (leveraged) (worst drawdown -83%, 1/10 seeds), `momentum_calls` (leveraged) (worst drawdown -85%, 6/10 seeds).
- Equal weight of every strategy: -6% return, -24% max drawdown, -23% over the crash window.

**Sideways chop**.
- SPY +8%; best: `st_reversal` (+150%), `pairs_ratio_reversion` (+32%), `lev_seasonal` (+15%), `trend_call_overlay` (+14%), `low_vol_stocks` (+13%); worst: `momentum_calls` (-81%), `lev_rotation` (-74%), `lev_dual_momentum` (-68%), `daily_momentum` (-66%), `high52_momentum` (-62%).
- Blow-ups (drawdown of 75% or more in a seed): `breakout_runner` (leveraged) (worst drawdown -87%, 6/10 seeds), `daily_momentum` (leveraged) (worst drawdown -98%, 9/10 seeds), `daily_reversal` (leveraged) (worst drawdown -93%, 4/10 seeds), `gap_go` (leveraged) (worst drawdown -87%, 2/10 seeds), `lev_dual_momentum` (leveraged) (worst drawdown -94%, 10/10 seeds), `lev_rotation` (leveraged) (worst drawdown -94%, 9/10 seeds), `momentum_calls` (leveraged) (worst drawdown -92%, 9/10 seeds).
- Equal weight of every strategy: -11% return, -26% max drawdown.

**Tech-only crash**; QQQ peak to trough -44%.
- Lost less than half of the crash asset's -44% over the crash window (49 of 71; `cut k/n`: exposure cut before the trough in k of n exposed seeds): `bond_trend_rotation` (+13%, out), `risk_parity` (+6%, cut 1/2), `vaa_breadth` (+1%, cut 1/1), `vix_spike_reversion` (+0%, out), `managed_futures_trend` (+0%, cut 7/10), `vix_term_structure` (+0%, cut 5/7), `permanent_portfolio` (-0%, cut 1/9), `pairs_ratio_reversion` (-1%, cut 3/7), `multi_tsmom_vol` (-1%, cut 6/8), `chandelier_breakout` (-1%, cut 6/6), `gold_commodity_trend` (-2%, out), `rsi2` (-3%, cut 3/3), `bollinger` (-3%, cut 1/1), `calendar_spread` (-4%, out), `donchian` (-5%, cut 6/6), `tsmom` (-5%, cut 9/9), `keltner_breakout` (-6%, cut 7/7), `vol_regime_leverage` (-7%, cut 9/10), `faber_gtaa` (-8%, cut 8/9), `trend_ensemble` (-9%, cut 9/10), `pmcc` (-9%, cut 5/8), `intl_em_momentum` (-9%, cut 7/10), `turn_of_month` (-10%, cut 1/10), `double_sevens` (-10%, cut 7/8), `drawdown_floor_trend` (-10%, cut 9/10), `equal_weight` (-11%, cut 0/10), `nontech_covered_calls` (-11%, cut 0/10), `lev_dip_buyer` (-11%, cut 6/7), `sixty_forty` (-12%, cut 0/10), `credit_curve_switch` (-13%, cut 5/10), `momentum_overwrite` (-13%, cut 10/10), `call_debit_spread` (-13%, cut 9/10), `ibs_reversion` (-14%, cut 7/9), `macd` (-14%, cut 4/10), `sell_in_may` (-14%, cut 2/8), `kama_trend` (-14%, cut 6/10), `vol_target` (-15%, cut 1/10), `golden_cross` (-16%, cut 8/10), `covered_call` (-16%, cut 0/10), `atr_trail_reentry` (-16%, cut 8/9), `value_dividend_trend` (-17%, cut 7/10), `sector_momentum_crash` (-17%, cut 9/10), `vol_scaled_momentum` (-17%, cut 8/10), `defensive_sector_rotation` (-17%, cut 3/9), `dual_momentum` (-19%, cut 10/10), `low_vol_stocks` (-19%, cut 0/10), `call_butterfly` (-20%, out), `diversified_dual_momentum` (-21%, cut 7/10), `high52_breakout_atr` (-22%, cut 10/10).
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
| `vix_term_structure` | risk-managed | +44% / -15% | -6% / -18% | +33% / -13% | +17% / -17% | +7% / -23% | +38% / -14% |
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
| `zoo_equal_weight` | blend | +22% / -13% | -8% / -37% | +17% / -28% | -6% / -24% | -11% / -26% | -4% / -23% |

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
| `vix_term_structure` | -12%, cut 9/9 | -5%, cut 10/10 | -8%, cut 8/10 | +0%, cut 5/7 | 100% |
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
| `zoo_equal_weight` | -35%, cut 7/10 | -27%, cut 5/10 | -23%, cut 8/10 | -22%, cut 5/10 | 75% |

## Method

- Generator: `crates/bm-lab/src/stress.rs`. Daily log return of each series = market beta x market + tech beta x tech + commodity beta x commodities - duration x change in the 10-year yield - bill duration x change in the bill yield - credit duration x change in the high-yield spread + carry + idiosyncratic noise. Each phase of a scenario fixes the total move of the three return factors and the end level of the yields and the spread; the noise in a phase is demeaned so every seed hits the same phase endpoints. Phase vol sets factor vol; idiosyncratic and commodity vol scale with its square root.
- Bonds: TLT duration 17, IEF 7.5, AGG 6, SHY 1.9 to the bill yield, HYG 4 to yields and 4 to the spread plus 0.15 market beta; each earns its yield as carry. Gold: 0.3 commodity beta, duration 5 (rises when yields fall). DBC loses 2% a year to roll. Financials, small caps, REITs and HYG lose when the spread widens. Semiconductor funds and stocks carry tech betas of 1.4 to 1.7, QQQ 0.6, SPY 0.2, value and defensive funds -0.1.
- Leveraged funds: k x the index's daily simple return (open, high and low too), less 0.95% a year and (k - 1) x the bill yield; a fund that would go below zero sits at $0.0001. ^VIX = 1.1 x EWMA(0.94) vol of SPY + 2.5 (9 to 85); ^VIX3M = 0.7 x VIX + 7.5, so the term structure inverts above a VIX of 25.
- Crash window: the crash asset's (SPY; QQQ in the tech crash) highest close before its lowest close after trading starts. Beta before the peak: daily returns over up to 63 bars ending at the peak; near the trough: the last third of the window, 5 to 21 bars. `zoo_equal_weight` is a daily-rebalanced equal weight of every strategy row (the zoo's best-Sharpe method), computed here, not the shipped `bm-blend` code.
- Strategies that trade puts are left out (`bm_blend::uses_puts`); option strategies left price calls with the synthetic Black-Scholes model.
- Time in market: share of bars holding any position (a rule 10% invested counts as in), over the whole run.
- Limits: returns are normal within a phase (no overnight gaps or fat-tailed days beyond the phase vol), stock-bond correlation comes only from the phase targets (2008 opposite, 2022 together), and ^VIX3M is a fixed function of ^VIX, so VIX term-structure rules get a cleaner signal than real data gives (`vix_term_structure` failed the real walk-forward lab). Mean-reversion rules often look safe here because they are in cash most of the time; check time in market before reading their crash rows as skill.
- Rerun: `cargo run --release -p bm-app --bin bm-lab -- stress` (a few seconds).

Symbols with the generic stock profile (not in the table): BAC, CAT, CSCO, CVX, DIS, GE, HD, IBM, INTC, KO, MCD, MRK, NKE, ORCL, PEP, PFE, QCOM, SMH, T, TXN, VZ, WFC, WMT.

First synthetic bar: 2050-01-03 (dates are placeholders far from real data).
