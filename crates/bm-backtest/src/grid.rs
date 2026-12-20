//! Parameter grids per catalog strategy. Axes list only the parameters worth searching;
//! everything else (position-size knobs such as `risk_pct`) stays at its default so the search
//! cannot "win" by simply taking more risk.

use std::collections::HashMap;

pub type Config = HashMap<String, f64>;
pub type Axes = Vec<(&'static str, Vec<f64>)>;

/// What the grid needs to know about the data.
#[derive(Debug, Clone, Copy)]
pub struct GridCtx {
    /// Median price of the underlying while it is traded; scales option spread widths.
    pub median_price: f64,
    /// Number of symbols in a basket strategy.
    pub n_symbols: usize,
}

fn width_axis(median_price: f64) -> Vec<f64> {
    let mut v: Vec<f64> = [0.025, 0.05]
        .iter()
        .map(|pct| ((median_price * pct * 2.0).round() / 2.0).clamp(1.0, 50.0))
        .collect();
    v.dedup();
    v
}

/// Slot counts that leave at least one symbol out of `n` (the safe asset, or room to choose).
fn slots(vals: &[f64], n: usize) -> Vec<f64> {
    vals.iter()
        .copied()
        .filter(|v| (*v as usize) < n.max(2))
        .collect()
}

pub fn axes(id: &str, ctx: GridCtx) -> Axes {
    let w = width_axis(ctx.median_price);
    match id {
        "golden_cross" => vec![
            ("fast", vec![10.0, 20.0, 50.0, 75.0]),
            ("slow", vec![100.0, 150.0, 200.0, 250.0, 300.0]),
        ],
        "macd" => vec![
            ("fast", vec![8.0, 12.0, 16.0]),
            ("slow", vec![21.0, 26.0, 35.0]),
            ("signal", vec![7.0, 9.0, 12.0]),
            ("trend_filter", vec![0.0, 1.0]),
        ],
        "donchian" => vec![
            ("entry", vec![20.0, 40.0, 55.0, 100.0]),
            ("exit", vec![10.0, 20.0, 30.0]),
            ("stop_atr", vec![2.0, 3.0, 4.0]),
            ("atr_n", vec![10.0, 20.0, 40.0]),
        ],
        "rsi2" => vec![
            ("rsi_entry", vec![5.0, 10.0, 15.0, 20.0]),
            ("trend", vec![100.0, 150.0, 200.0, 300.0]),
            ("exit_sma", vec![3.0, 5.0, 10.0]),
        ],
        "bollinger" => vec![
            ("period", vec![10.0, 20.0, 30.0]),
            ("k", vec![1.5, 2.0, 2.5, 3.0]),
            ("trend", vec![100.0, 200.0]),
            ("max_days", vec![5.0, 10.0, 20.0]),
        ],
        "vol_target" => vec![
            ("target_vol", vec![0.10, 0.15, 0.20, 0.30]),
            ("lambda", vec![0.90, 0.94, 0.97]),
            ("band", vec![0.05, 0.10, 0.25]),
        ],
        "turn_of_month" => vec![
            ("days_before", vec![2.0, 3.0, 4.0, 5.0, 6.0]),
            ("days_after", vec![1.0, 2.0, 3.0, 5.0]),
        ],
        "sell_in_may" => vec![
            ("start_month", vec![9.0, 10.0, 11.0]),
            ("end_month", vec![3.0, 4.0, 5.0]),
        ],
        "faber_gtaa" => vec![("lookback_months", vec![6.0, 8.0, 10.0, 12.0])],
        "dual_momentum" => vec![("lookback_months", vec![6.0, 9.0, 12.0])],
        "risk_parity" => vec![("vol_window", vec![20.0, 60.0, 126.0, 252.0])],
        "tsmom" => vec![("lookback_months", vec![3.0, 6.0, 9.0, 12.0])],
        "sector_rotation" => vec![
            ("lookback_months", vec![3.0, 6.0, 9.0, 12.0]),
            (
                "top_n",
                [1.0, 2.0, 3.0, 5.0]
                    .into_iter()
                    .filter(|n| *n as usize <= ctx.n_symbols)
                    .collect(),
            ),
        ],
        "ibs_reversion" => vec![
            ("ibs_entry", vec![0.1, 0.2, 0.3]),
            ("ibs_exit", vec![0.6, 0.8]),
            ("trend", vec![0.0, 100.0, 200.0]),
            ("max_days", vec![5.0, 10.0]),
        ],
        "double_sevens" => vec![("n", vec![5.0, 7.0, 10.0]), ("trend", vec![100.0, 200.0])],
        "keltner_breakout" => vec![
            ("ema_n", vec![10.0, 20.0, 40.0]),
            ("atr_n", vec![10.0, 20.0]),
            ("mult", vec![1.5, 2.0, 3.0]),
        ],
        "kama_trend" => vec![
            ("er_n", vec![10.0, 20.0]),
            ("fast", vec![2.0, 4.0]),
            ("slow", vec![30.0, 60.0]),
            ("band", vec![0.0, 0.005, 0.01]),
        ],
        "trend_ensemble" => vec![
            ("l1", vec![21.0, 42.0]),
            ("l2", vec![63.0, 126.0]),
            ("l3", vec![126.0, 252.0]),
            ("target_vol", vec![0.0, 0.12, 0.18]),
        ],
        "vix_term_structure" => vec![
            ("exit_above", vec![0.95, 1.0, 1.05]),
            ("enter_below", vec![0.9, 0.97, 1.0]),
            ("smooth", vec![1.0, 3.0, 5.0]),
        ],
        "vix_spike_reversion" => vec![
            ("n", vec![10.0, 20.0]),
            ("spike", vec![0.1, 0.2, 0.3]),
            ("max_days", vec![3.0, 5.0, 10.0]),
            ("trend_gap", vec![0.0, 0.1]),
        ],
        "vrp_timing" => vec![
            ("rv_window", vec![10.0, 21.0, 42.0]),
            ("smooth", vec![1.0, 5.0]),
            ("w_low", vec![0.0, 0.5]),
        ],
        // Round 28 (volcarry): the breaker and the cap stay at their defaults.
        "short_vol_carry" => vec![
            ("enter_below", vec![0.9, 0.95]),
            ("exit_above", vec![1.0, 1.05]),
            ("smooth", vec![1.0, 5.0]),
            ("target_vol", vec![0.0, 0.5]),
        ],
        "vol_curve_switch" => vec![
            ("enter_below", vec![0.9, 0.95]),
            ("long_above", vec![1.05, 1.1]),
            ("max_days", vec![5.0, 10.0]),
        ],
        "vrp_etp_switch" => vec![
            ("hv_window", vec![10.0, 20.0]),
            ("smooth", vec![1.0, 5.0]),
            ("threshold", vec![0.0, 2.0]),
        ],
        "xs_momentum" => vec![
            ("lookback_months", vec![6.0, 9.0, 12.0]),
            ("skip_months", vec![0.0, 1.0]),
            ("top_frac", vec![0.2, 0.3, 0.4]),
        ],
        "high52_momentum" => guarded(vec![
            ("window", vec![126.0, 252.0]),
            ("top_frac", vec![0.2, 0.3, 0.4]),
        ]),
        "low_vol_stocks" => vec![
            ("window", vec![60.0, 126.0, 252.0]),
            ("top_frac", vec![0.1, 0.2, 0.3]),
        ],
        "st_reversal" => vec![
            ("lookback", vec![3.0, 5.0, 10.0, 21.0]),
            ("hold", vec![5.0, 10.0, 21.0]),
            ("top_frac", vec![0.1, 0.2]),
            ("trend_filter", vec![0.0, 1.0]),
        ],
        "pairs_ratio_reversion" => vec![
            ("window", vec![30.0, 60.0, 120.0]),
            ("entry_z", vec![1.5, 2.0, 2.5]),
            ("exit_z", vec![0.0, 0.5]),
            ("stop_z", vec![0.0, 4.0]),
        ],
        "wheel" => vec![
            ("put_delta", vec![0.15, 0.2, 0.3]),
            ("call_delta", vec![0.2, 0.3, 0.4]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("above_basis", vec![0.0, 1.0]),
        ],
        "vrp_put_write" => vec![
            ("delta", vec![0.15, 0.25]),
            ("dte", vec![14.0, 30.0]),
            ("min_vrp", vec![-5.0, 0.0, 2.0, 4.0, 6.0]),
        ],
        "covered_call" => vec![
            ("delta", vec![0.2, 0.3, 0.4, 0.5, 0.7]),
            ("dte", vec![14.0, 30.0, 45.0, 60.0]),
        ],
        "cash_secured_put" => vec![
            ("delta", vec![0.15, 0.25, 0.3, 0.4, 0.5]),
            ("dte", vec![14.0, 30.0, 45.0, 60.0]),
        ],
        // Spreads sized from the worst-case loss; widths are shares of spot so one grid fits
        // a $20 stock and a $500 ETF. `risk_pct` stays at its default.
        "trend_put_spread" => vec![
            ("delta", vec![0.15, 0.25, 0.35]),
            ("width_pct", vec![0.03, 0.06]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("trend", vec![0.0, 100.0, 200.0]),
            ("max_vol_rank", vec![0.7, 1.0]),
            ("profit_take", vec![0.5, 0.75]),
        ],
        "call_debit_spread" => vec![
            ("long_delta", vec![0.5, 0.65]),
            ("short_delta", vec![0.2, 0.3]),
            ("dte", vec![30.0, 45.0, 60.0]),
            ("trend", vec![0.0, 100.0, 200.0]),
            ("max_vol_rank", vec![0.6, 1.0]),
            ("profit_take", vec![0.5, 0.75, 1.0]),
        ],
        "filtered_iron_condor" => vec![
            ("delta", vec![0.07, 0.1, 0.16]),
            ("width_pct", vec![0.03, 0.05, 0.08]),
            ("dte", vec![30.0, 45.0]),
            ("max_vol_rank", vec![0.5, 0.7, 1.0]),
            ("min_vol_rank", vec![0.0, 0.3]),
            ("profit_take", vec![0.5, 0.75]),
        ],
        "iron_fly" => vec![
            ("width_pct", vec![0.03, 0.05, 0.08]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("profit_take", vec![0.25, 0.5]),
            ("max_vol_rank", vec![0.5, 0.7, 1.0]),
            ("trend", vec![0.0, 100.0]),
        ],
        "call_butterfly" => vec![
            ("width_pct", vec![0.02, 0.04, 0.06]),
            ("center_pct", vec![0.0, 0.02]),
            ("dte", vec![21.0, 30.0, 45.0]),
            ("profit_take", vec![0.5, 1.0]),
            ("trend", vec![0.0, 100.0]),
        ],
        "broken_wing_butterfly" => vec![
            ("delta", vec![0.2, 0.3, 0.4]),
            ("width_pct", vec![0.02, 0.04]),
            ("wide_mult", vec![1.5, 2.0, 3.0]),
            ("dte", vec![30.0, 45.0]),
            ("profit_take", vec![0.5, 0.75]),
            ("trend", vec![0.0, 100.0]),
        ],
        "jade_lizard" => vec![
            ("delta", vec![0.15, 0.25, 0.35]),
            ("call_delta", vec![0.15, 0.3]),
            ("width_pct", vec![0.02, 0.04]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("profit_take", vec![0.5, 0.75]),
            ("trend", vec![0.0, 100.0]),
        ],
        "pmcc" => vec![
            ("long_delta", vec![0.7, 0.8, 0.9]),
            ("short_delta", vec![0.2, 0.3]),
            ("long_dte", vec![90.0, 150.0, 240.0]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("trend", vec![0.0, 100.0]),
        ],
        "calendar_spread" => vec![
            ("back_extra", vec![14.0, 30.0, 60.0]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("profit_take", vec![0.25, 0.5]),
            ("max_vol_rank", vec![0.4, 0.7, 1.0]),
            ("trend", vec![0.0, 100.0]),
        ],
        "vol_regime_spreads" => vec![
            ("delta", vec![0.2, 0.3]),
            ("width_pct", vec![0.03, 0.06]),
            ("lo_rank", vec![0.2, 0.35, 0.5]),
            ("hi_rank", vec![0.7, 0.85, 1.0]),
            ("dte", vec![30.0, 45.0]),
            ("trend", vec![0.0, 100.0]),
        ],
        "leaps_trend_call" => vec![
            ("delta", vec![0.7, 0.8, 0.9]),
            ("dte", vec![90.0, 150.0, 240.0]),
            ("trend", vec![100.0, 150.0, 200.0]),
            ("close_dte", vec![30.0, 60.0]),
        ],
        // Aggressive additions (S69-S78): small grids, position size left at the default.
        "lev_rotation" => guarded(vec![
            ("lookback", vec![21.0, 63.0, 126.0]),
            ("sma", vec![0.0, 50.0, 100.0]),
            ("vix_max", vec![0.0, 30.0]),
            ("hold", vec![5.0, 21.0]),
        ]),
        "lev_dual_momentum" => guarded(vec![
            ("lookback", vec![63.0, 126.0, 252.0]),
            ("sma", vec![0.0, 50.0, 200.0]),
        ]),
        "high52_breakout_atr" => vec![
            ("window", vec![126.0, 252.0]),
            ("atr_mult", vec![2.0, 3.0, 4.0]),
            (
                "top_k",
                [2.0, 3.0, 5.0]
                    .into_iter()
                    .filter(|n| *n as usize <= ctx.n_symbols.max(1))
                    .collect(),
            ),
        ],
        "lev_dip_buyer" => vec![
            ("trend", vec![100.0, 200.0]),
            ("entry", vec![10.0, 15.0, 25.0]),
            ("exit_rsi", vec![60.0, 70.0, 80.0]),
            ("days", vec![1.0, 2.0]),
        ],
        "sector_momentum_crash" => vec![
            ("lookback_months", vec![3.0, 6.0, 12.0]),
            (
                "top_n",
                [1.0, 2.0, 3.0]
                    .into_iter()
                    .filter(|n| (*n as usize) < ctx.n_symbols.max(2))
                    .collect(),
            ),
            ("crash_sma", vec![0.0, 100.0, 200.0]),
            ("bear_months", vec![0.0, 24.0]),
        ],
        "accel_momentum" => vec![
            ("lookback_months", vec![6.0, 12.0]),
            ("accel_months", vec![2.0, 3.0]),
            ("accel_w", vec![0.0, 1.0, 2.0]),
            (
                "top_n",
                [2.0, 3.0, 5.0]
                    .into_iter()
                    .filter(|n| *n as usize <= ctx.n_symbols.max(1))
                    .collect(),
            ),
        ],
        "lev_seasonal" => vec![
            ("days_before", vec![1.0, 2.0, 4.0]),
            ("days_after", vec![2.0, 3.0, 5.0]),
            ("pre_holiday", vec![0.0, 1.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        "iv_rank_covered_call" => guarded(vec![
            ("lo_delta", vec![0.1, 0.2]),
            ("hi_delta", vec![0.3, 0.5]),
            ("min_rank", vec![0.0, 0.3, 0.5]),
            ("dte", vec![14.0, 30.0]),
        ]),
        "momentum_overwrite" => vec![
            ("trend", vec![0.0, 100.0, 200.0]),
            ("mom_lookback", vec![10.0, 20.0, 63.0]),
            ("fade", vec![-0.02, 0.0, 0.03]),
            ("delta", vec![0.2, 0.35]),
        ],
        "trend_call_overlay" => vec![
            ("trend_fast", vec![20.0, 50.0]),
            ("trend_slow", vec![100.0, 200.0]),
            ("min_mom", vec![0.0, 0.05]),
            ("delta", vec![0.2, 0.35, 0.5]),
            ("dte", vec![14.0, 30.0, 45.0]),
        ],
        // Round five (S79-S88): risk-managed, trend and call-only overlays. Small grids;
        // risk knobs (`risk_pct`, `exposure`, `stock_w`) stay at their defaults.
        "lev_tsmom_vol" => vec![
            ("l1", vec![21.0, 42.0]),
            ("l3", vec![126.0, 252.0]),
            ("target_vol", vec![0.25, 0.35, 0.5]),
            ("lambda", vec![0.9, 0.97]),
        ],
        "drawdown_floor_trend" => vec![
            ("floor", vec![0.7, 0.8, 0.9]),
            ("mult", vec![2.0, 4.0, 6.0]),
            ("peak_window", vec![126.0, 252.0, 504.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        "atr_trail_reentry" => vec![
            ("trend", vec![50.0, 100.0, 200.0]),
            ("breakout", vec![0.0, 20.0]),
            ("atr_mult", vec![2.0, 3.0, 4.0]),
            ("cooldown", vec![0.0, 5.0, 20.0]),
        ],
        "multi_tsmom_vol" => vec![
            ("target_vol", vec![0.1, 0.15, 0.25]),
            ("vol_window", vec![21.0, 63.0, 126.0]),
        ],
        // Round 28: stock momentum. Concentration (`top_n`) is searched; vol targets only
        // de-risk (the engine never levers), so they are searched too.
        "residual_momentum" => vec![
            ("reg_days", vec![504.0, 756.0]),
            ("lookback_months", vec![6.0, 12.0]),
            ("top_n", vec![3.0, 5.0, 10.0]),
            ("target_vol", vec![0.0, 0.3]),
        ],
        "risk_managed_momentum" => vec![
            ("lookback_months", vec![6.0, 12.0]),
            ("top_n", vec![3.0, 5.0, 10.0]),
            ("target_vol", vec![0.2, 0.3, 0.45]),
        ],
        "dynamic_momentum" => vec![
            ("lookback_months", vec![6.0, 12.0]),
            ("top_n", vec![3.0, 5.0, 10.0]),
            ("target_vol", vec![0.3, 0.45]),
            ("panic", vec![0.0, 0.5, 1.0]),
        ],
        "frog_momentum" => vec![
            ("lookback_months", vec![6.0, 12.0]),
            ("pre_frac", vec![0.3, 0.5]),
            ("top_n", vec![3.0, 5.0, 10.0]),
            ("hold_months", vec![1.0, 3.0]),
        ],
        "vol_scaled_momentum" => vec![
            ("lookback", vec![126.0, 252.0]),
            ("skip", vec![0.0, 21.0]),
            (
                "top_n",
                [1.0, 2.0, 3.0]
                    .into_iter()
                    .filter(|n| (*n as usize) < ctx.n_symbols.max(2))
                    .collect(),
            ),
            ("target_vol", vec![0.12, 0.2]),
            ("crash_vol", vec![0.0, 0.35]),
        ],
        "chandelier_breakout" => vec![
            ("entry", vec![20.0, 55.0, 100.0]),
            ("atr_n", vec![14.0, 22.0]),
            ("atr_mult", vec![2.0, 3.0, 4.0]),
        ],
        "itm_call_replacement" => vec![
            ("delta", vec![0.75, 0.85, 0.9]),
            ("dte", vec![90.0, 180.0, 270.0]),
            ("roll_move", vec![0.1, 0.2]),
            ("trend", vec![0.0, 200.0]),
        ],
        "adaptive_overwrite" => vec![
            ("max_score", vec![0.0, 1.0, 2.0]),
            ("delta", vec![0.2, 0.3, 0.4]),
            ("dte", vec![14.0, 30.0]),
            ("buyback", vec![0.0, 1.0]),
        ],
        "call_spread_overlay" => vec![
            ("trend", vec![50.0, 100.0, 200.0]),
            ("long_delta", vec![0.5, 0.65]),
            ("short_delta", vec![0.2, 0.3]),
            ("dte", vec![30.0, 60.0]),
            ("profit_take", vec![0.5, 1.0]),
        ],
        "vol_regime_leverage" => vec![
            ("lo_vol", vec![0.1, 0.12, 0.15]),
            ("hi_vol", vec![0.2, 0.25, 0.35]),
            ("vol_window", vec![10.0, 21.0, 63.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        // Round six (S89-S98): diversifiers away from tech. Sizing knobs (`max_gross`, `band`)
        // stay at their defaults.
        "bond_trend_rotation" => vec![
            ("l_short", vec![21.0, 42.0, 63.0]),
            ("l_long", vec![126.0, 252.0]),
            ("top_n", slots(&[1.0, 2.0], ctx.n_symbols)),
            ("abs", vec![0.0, 1.0]),
        ],
        "gold_commodity_trend" => vec![
            ("trend", vec![100.0, 150.0, 200.0]),
            ("mom", vec![0.0, 126.0, 252.0]),
            ("target_vol", vec![0.0, 0.15]),
            ("stop_buffer", vec![0.0, 0.03]),
        ],
        "diversified_dual_momentum" => vec![
            ("lookback", vec![126.0, 189.0, 252.0]),
            ("skip", vec![0.0, 21.0]),
            ("top_n", slots(&[1.0, 2.0, 3.0], ctx.n_symbols)),
        ],
        "defensive_sector_rotation" => vec![
            ("lookback", vec![63.0, 126.0, 252.0]),
            ("top_n", slots(&[1.0, 2.0, 3.0], ctx.n_symbols + 1)),
            ("trend", vec![0.0, 100.0, 200.0]),
        ],
        "intl_em_momentum" => vec![
            ("top_n", slots(&[1.0, 2.0], ctx.n_symbols)),
            ("target_vol", vec![0.0, 0.12, 0.18]),
            ("vol_window", vec![63.0, 126.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        "adaptive_asset_allocation" => vec![
            ("lookback", vec![63.0, 126.0, 189.0]),
            ("top_k", slots(&[2.0, 3.0, 5.0], ctx.n_symbols)),
            ("cov_window", vec![60.0, 126.0]),
            ("abs_filter", vec![0.0, 1.0]),
        ],
        "treasury_carry" => vec![
            ("top_n", vec![1.0, 2.0]),
            ("min_carry", vec![0.0, 0.1]),
            ("mom", vec![0.0, 63.0, 126.0]),
        ],
        "lev_century_trend" => vec![
            ("target_vol", vec![0.25, 0.3, 0.4]),
            ("vol_window", vec![42.0, 126.0]),
            ("max_w", vec![0.5, 1.0]),
        ],
        "managed_futures_trend" => vec![
            ("fast", vec![4.0, 8.0, 16.0]),
            ("target_vol", vec![0.08, 0.12, 0.16]),
            ("vol_window", vec![42.0, 126.0]),
        ],
        "credit_curve_switch" => vec![
            ("credit_sma", vec![20.0, 50.0, 100.0]),
            ("trend", vec![100.0, 200.0]),
            ("curve_min", vec![-0.5, 0.0]),
            ("need", vec![2.0, 3.0]),
        ],
        "value_dividend_trend" => vec![
            ("trend", vec![100.0, 150.0, 200.0]),
            ("buffer", vec![0.0, 0.01, 0.03]),
            ("mom", vec![0.0, 126.0, 252.0]),
        ],
        "nontech_covered_calls" => vec![
            ("delta", vec![0.2, 0.3, 0.4]),
            ("dte", vec![14.0, 30.0, 45.0]),
            ("profit_take", vec![0.5, 0.8]),
        ],
        "vaa_breadth" => vec![
            ("top_n", slots(&[1.0, 2.0, 3.0, 5.0], ctx.n_symbols)),
            ("breadth", vec![1.0, 2.0, 3.0, 4.0]),
        ],
        "bull_put_spread" => vec![
            ("delta", vec![0.2, 0.3, 0.4]),
            ("width", w),
            ("dte", vec![30.0, 45.0, 60.0]),
            ("close_dte", vec![7.0, 21.0]),
            ("profit_take", vec![0.5, 0.75]),
            ("stop_mult", vec![0.0, 2.0]),
        ],
        "iron_condor" => vec![
            ("delta", vec![0.10, 0.16, 0.25]),
            ("width", w),
            ("dte", vec![30.0, 45.0, 60.0]),
            ("close_dte", vec![7.0, 21.0]),
            ("profit_take", vec![0.5, 0.75]),
            ("stop_mult", vec![0.0, 2.0]),
        ],
        "long_straddle" => vec![
            ("dte", vec![30.0, 45.0, 60.0]),
            ("profit_take", vec![0.5, 1.0, 2.0]),
            ("close_dte", vec![7.0, 14.0]),
            ("stop_mult", vec![0.3, 0.5, 0.8]),
        ],
        "collar" => vec![
            ("put_pct", vec![0.90, 0.95, 0.97]),
            ("call_pct", vec![1.03, 1.05, 1.10]),
            ("put_dte", vec![60.0, 90.0]),
            ("call_dte", vec![14.0, 30.0, 45.0]),
        ],
        "protective_put" => vec![
            ("put_pct", vec![0.90, 0.95, 0.98]),
            ("dte", vec![30.0, 60.0, 90.0]),
        ],
        // Round 11 (S99-S105): crash control built in; position size left at the default
        // except the vol targets, which are the rules' own risk knob.
        "lev_sector_momentum" => vec![
            ("lookback", vec![63.0, 126.0]),
            (
                "top_k",
                [1.0, 2.0, 3.0]
                    .into_iter()
                    .filter(|n| (*n as usize) < ctx.n_symbols.max(2))
                    .collect(),
            ),
            ("target_vol", vec![0.3, 0.6]),
            ("term", vec![0.0, 1.0]),
            ("dd_budget", vec![0.0, 0.4]),
        ],
        "lev_trend_atr" => vec![
            ("trend", vec![100.0, 200.0]),
            ("atr_mult", vec![2.0, 3.0, 4.0]),
            ("breakout", vec![0.0, 10.0, 20.0]),
            ("max_vol", vec![0.0, 0.35]),
            ("target_vol", vec![0.5, 1.0]),
        ],
        "lev_dip_contango" => vec![
            ("trend", vec![100.0, 200.0]),
            ("entry", vec![5.0, 10.0, 20.0]),
            ("exit_rsi", vec![60.0, 75.0]),
            ("stop", vec![0.0, 0.05, 0.1]),
            ("term", vec![0.0, 0.95]),
        ],
        "lev_dual_speed" => vec![
            ("slow", vec![150.0, 200.0]),
            ("fast", vec![10.0, 20.0, 50.0]),
            ("confirm", vec![1.0, 3.0]),
            ("mom", vec![63.0, 126.0]),
            ("target_vol", vec![0.4, 0.8]),
        ],
        // Round 28 (ensemble).
        "turbo_ensemble" => vec![
            ("target_vol", vec![0.15, 0.25, 0.35]),
            ("max_lev", vec![1.0, 2.0, 3.0]),
            ("dd_max", vec![0.0, 0.25]),
        ],
        "turbo_dip_ensemble" => vec![
            ("target_vol", vec![0.15, 0.25, 0.35]),
            ("max_lev", vec![1.0, 2.0, 3.0]),
            ("dd_max", vec![0.0, 0.25]),
        ],
        "kelly_ensemble" => vec![
            ("target_vol", vec![0.15, 0.25, 0.35]),
            ("kelly", vec![0.25, 0.5, 1.0]),
            ("dd_max", vec![0.0, 0.25]),
        ],
        "lev_risk_parity" => vec![
            ("target_vol", vec![0.15, 0.25, 0.35]),
            ("vol_window", vec![63.0, 126.0]),
            ("trend", vec![0.0, 200.0]),
            ("max_corr", vec![0.0, 0.3, 1.0]),
        ],
        // Round 28 (leverage). The leverage level itself (`lev`, `max_lev`, `target_vol`) is
        // searched only where it is the rule's own question.
        "lrr_sma_leverage" => vec![
            ("sma", vec![100.0, 150.0, 200.0]),
            ("lev", vec![1.5, 2.0, 3.0]),
            ("band", vec![0.0, 0.01]),
        ],
        "kelly_vol_leverage" => vec![
            ("kelly_frac", vec![0.25, 0.5, 0.75]),
            ("short_vol", vec![21.0, 63.0]),
            ("trend", vec![0.0, 200.0]),
            ("dd_brake", vec![0.0, 0.2]),
        ],
        "lev_balanced_vol_target" => vec![
            ("eq_share", vec![0.4, 0.55, 0.7]),
            ("target_vol", vec![0.15, 0.2, 0.3]),
            ("bond_trend", vec![0.0, 200.0]),
            ("eq_trend", vec![0.0, 200.0]),
        ],
        "beta_momentum_brake" => vec![
            ("lookback", vec![63.0, 126.0, 252.0]),
            (
                "top_k",
                [2.0, 3.0, 5.0]
                    .into_iter()
                    .filter(|n| *n as usize <= ctx.n_symbols.max(1))
                    .collect(),
            ),
            ("stop_sma", vec![0.0, 50.0]),
            ("breadth", vec![0.0, 0.5]),
            ("dd_budget", vec![0.0, 0.4]),
        ],
        "itm_leaps_trend" => vec![
            ("delta", vec![0.7, 0.8, 0.9]),
            ("exposure", vec![1.0, 1.5, 2.0]),
            ("slow", vec![150.0, 200.0]),
            ("max_vol", vec![0.0, 0.35]),
        ],
        "consensus_trend" => vec![
            ("panel", vec![0.0, 1.0]),
            ("threshold", vec![0.0, 0.1, 0.2, 0.3, 0.4]),
        ],
        "consensus_lev" => vec![
            ("panel", vec![0.0, 1.0]),
            ("threshold", vec![0.15, 0.25, 0.35]),
            ("vol_cap", vec![0.2, 0.25, 0.35]),
        ],
        "consensus_calls" => vec![
            ("panel", vec![0.0, 1.0]),
            ("threshold", vec![0.15, 0.25, 0.35]),
            ("write_below", vec![0.4, 0.6, 0.8]),
        ],
        "consensus_lev_braked" => vec![
            ("panel", vec![0.0, 1.0]),
            ("threshold", vec![0.15, 0.25, 0.35]),
            ("dd_brake", vec![0.15, 0.2, 0.3]),
        ],
        "consensus_slow" => vec![
            ("panel", vec![0.0, 1.0]),
            ("enter", vec![0.5, 0.6, 0.7]),
            ("exit", vec![0.3, 0.4, 0.5]),
        ],
        "consensus_itm_calls" => vec![
            ("panel", vec![0.0, 1.0]),
            ("delta", vec![0.7, 0.8, 0.9]),
            ("exposure", vec![1.0, 1.5, 2.0]),
            ("dte", vec![60.0, 90.0, 120.0]),
        ],
        // Round 28: short-term reversion.
        "residual_reversal" => vec![
            ("lookback", vec![5.0, 21.0]),
            ("top_frac", vec![0.1, 0.2]),
            ("exit_frac", vec![0.1, 0.3, 0.5]),
            ("rebalance", vec![1.0, 5.0, 21.0]),
        ],
        "lev_ibs_dip" => vec![
            ("down", vec![0.0, 1.0, 2.0]),
            ("ibs_entry", vec![0.15, 0.25, 0.4]),
            ("max_hold", vec![3.0, 5.0, 10.0]),
            ("vix_max", vec![0.0, 30.0]),
        ],
        "three_day_hl" => vec![
            ("trend", vec![100.0, 200.0]),
            ("exit_sma", vec![3.0, 5.0, 10.0]),
            ("days", vec![2.0, 3.0]),
        ],
        "connors_rsi" => vec![
            ("entry", vec![5.0, 10.0, 15.0, 25.0]),
            ("exit", vec![50.0, 70.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        "ibs_rotation" => vec![
            ("ibs_entry", vec![0.1, 0.2, 0.3]),
            ("ibs_exit", vec![0.5, 0.7]),
            ("slots", vec![1.0, 2.0, 4.0]),
            ("trend", vec![0.0, 200.0]),
        ],
        // Round 8: the aggressive rules without a grid of their own search the crash guard
        // only (their position-size and signal knobs stay at the defaults).
        // Round 28 (optaggr). Leverage is searched on purpose: it is the strategy's point,
        // and the walk-forward reports what choosing it in-sample did out of sample.
        "levered_put_write" => vec![
            ("delta", vec![0.15, 0.3, 0.5]),
            ("dte", vec![7.0, 30.0]),
            ("leverage", vec![1.0, 2.0, 3.0]),
            ("bear_lev", vec![0.0, 1.0]),
            ("vix_ref", vec![0.0, 20.0]),
        ],
        "vix_risk_reversal" => vec![
            ("put_delta", vec![0.2, 0.35]),
            ("call_delta", vec![0.3, 0.5]),
            ("leverage", vec![1.0, 2.0]),
            ("trend", vec![0.0, 200.0]),
            ("vix_min", vec![0.0, 18.0]),
        ],
        "vix_collar" => vec![
            ("put_pct", vec![0.9, 0.95]),
            ("call_delta", vec![0.1, 0.25]),
            ("vix_cheap", vec![14.0, 18.0, 22.0]),
            ("vix_rich", vec![25.0, 35.0]),
        ],
        "daily_momentum" | "daily_reversal" | "breakout_runner" | "gap_go" | "momentum_calls" => {
            guarded(Vec::new())
        }
        _ => Vec::new(),
    }
}

/// The crash guard's levels (`strategies/guard.rs`: 0 off, 1 market signals, 2 plus a
/// drawdown stop, 3 scaled, 4 fast re-entry) as the first axis, so the unguarded block comes
/// first in the same order as before the guard existed, and the round-10 modes after the
/// round-8 ones. Thresholds stay at their defaults to keep grids small.
fn guarded(mut ax: Axes) -> Axes {
    ax.insert(0, ("guard", vec![0.0, 1.0, 2.0, 3.0, 4.0]));
    ax
}

/// Orderings the strategies assume but do not validate.
fn valid(id: &str, c: &Config) -> bool {
    let g = |k: &str| c.get(k).copied();
    match id {
        "golden_cross" | "macd" => g("fast") < g("slow"),
        "donchian" => g("exit") < g("entry"),
        "vix_term_structure" => g("enter_below") <= g("exit_above"),
        "short_vol_carry" => g("enter_below") <= g("exit_above"),
        "xs_momentum" => g("skip_months") < g("lookback_months"),
        "trend_ensemble" => g("l1") < g("l2") && g("l2") < g("l3"),
        "vol_regime_spreads" => g("lo_rank") < g("hi_rank"),
        "call_debit_spread" => g("short_delta") < g("long_delta"),
        "pmcc" => g("short_delta") < g("long_delta"),
        "iv_rank_covered_call" => g("lo_delta") <= g("hi_delta"),
        "trend_call_overlay" => g("trend_fast") < g("trend_slow"),
        // `l2` is not searched: compare with its default.
        "lev_tsmom_vol" => g("l1").unwrap_or(21.0) < 63.0 && 63.0 < g("l3").unwrap_or(252.0),
        "call_spread_overlay" => g("short_delta") < g("long_delta"),
        "vol_regime_leverage" => g("lo_vol") < g("hi_vol"),
        _ => true,
    }
}

/// Cartesian product of the axes. The first element is always `{}` (the strategy defaults);
/// grid points that merely repeat the defaults are not added again by the caller.
pub fn configs(id: &str, ax: &[(&str, Vec<f64>)]) -> Vec<Config> {
    let mut out: Vec<Config> = vec![Config::new()];
    let mut grid: Vec<Config> = vec![Config::new()];
    for (k, vals) in ax {
        let mut next = Vec::with_capacity(grid.len() * vals.len());
        for g in &grid {
            for v in vals {
                let mut c = g.clone();
                c.insert((*k).to_string(), *v);
                next.push(c);
            }
        }
        grid = next;
    }
    out.extend(grid.into_iter().filter(|c| !c.is_empty() && valid(id, c)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog;

    #[test]
    fn every_grid_value_is_inside_the_catalog_bounds() {
        let ctx = GridCtx {
            median_price: 400.0,
            n_symbols: 9,
        };
        for info in catalog() {
            for (k, vals) in axes(&info.id, ctx) {
                let spec = info
                    .params
                    .iter()
                    .find(|p| p.key == k)
                    .unwrap_or_else(|| panic!("{}: unknown param {k}", info.id));
                for v in vals {
                    assert!(
                        v >= spec.min && v <= spec.max,
                        "{}.{k}={v} outside [{}, {}]",
                        info.id,
                        spec.min,
                        spec.max
                    );
                }
            }
        }
    }

    #[test]
    fn width_axis_scales_with_price_and_stays_in_bounds() {
        assert_eq!(width_axis(400.0), vec![10.0, 20.0]);
        assert_eq!(width_axis(40.0), vec![1.0, 2.0]);
        assert_eq!(width_axis(5.0), vec![1.0]);
    }

    #[test]
    fn configs_start_with_defaults_and_skip_invalid_orderings() {
        let ax = vec![("fast", vec![50.0, 200.0]), ("slow", vec![100.0, 200.0])];
        let cs = configs("golden_cross", &ax);
        assert!(cs[0].is_empty());
        assert_eq!(
            cs.len(),
            3,
            "defaults plus fast<slow pairs (50,100) and (50,200)"
        );
    }
}
