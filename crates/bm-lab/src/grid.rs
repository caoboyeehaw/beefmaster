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
        "covered_call" => vec![
            ("delta", vec![0.2, 0.3, 0.4, 0.5, 0.7]),
            ("dte", vec![14.0, 30.0, 45.0, 60.0]),
        ],
        "cash_secured_put" => vec![
            ("delta", vec![0.15, 0.25, 0.3, 0.4, 0.5]),
            ("dte", vec![14.0, 30.0, 45.0, 60.0]),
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
        _ => Vec::new(),
    }
}

/// Orderings the strategies assume but do not validate.
fn valid(id: &str, c: &Config) -> bool {
    let g = |k: &str| c.get(k).copied();
    match id {
        "golden_cross" | "macd" => g("fast") < g("slow"),
        "donchian" => g("exit") < g("entry"),
        _ => true,
    }
}

/// Cartesian product of the axes. The first element is always `{}` (the strategy defaults);
/// grid points that merely repeat the defaults are not added again by the caller.
pub fn configs(id: &str, ax: &Axes) -> Vec<Config> {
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
    use bm_backtest::catalog;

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
