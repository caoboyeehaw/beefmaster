//! Extra analytics computed for every run from the equity curve, the benchmark curve and the
//! trade list: monthly returns, rolling Sharpe, drawdown episodes, benchmark regression, trade
//! statistics and return-distribution risk (skew, kurtosis, VaR, CVaR).

use crate::indicators::{civil_from_days, month_key, stdev_sample};
use crate::metrics::drawdown;
use crate::types::TradeRecord;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

const A: f64 = 252.0;
/// Trading days in a 6 and a 12 month rolling window.
const WIN_6M: usize = 126;
const WIN_12M: usize = 252;
const TOP_DRAWDOWNS: usize = 5;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MonthlyReturn {
    pub year: i32,
    /// 1..=12
    pub month: u32,
    pub ret: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct YearlyReturn {
    pub year: i32,
    pub ret: f64,
}

/// One peak-to-recovery episode of the equity curve.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DrawdownPeriod {
    /// Positive fraction at the trough.
    pub depth: f64,
    #[ts(type = "number")]
    pub start_t: i64,
    #[ts(type = "number")]
    pub trough_t: i64,
    /// First close back at the old peak; `None` while still under water at the end.
    #[ts(type = "number | null")]
    pub recovery_t: Option<i64>,
    /// Calendar days from the peak to the trough.
    pub days_to_trough: f64,
    /// Calendar days from the peak to recovery, or to the last bar if not recovered.
    pub length_days: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BenchmarkStats {
    /// Annualised Jensen's alpha: excess return not explained by beta times the benchmark's.
    pub alpha: f64,
    pub beta: f64,
    /// Pearson correlation of daily returns.
    pub correlation: f64,
    /// Annualised stdev of daily return differences.
    pub tracking_error: f64,
    /// Annualised mean active return over the tracking error.
    pub information_ratio: f64,
    /// Strategy return over benchmark return on benchmark-up days (compounded), None if no such day.
    pub up_capture: Option<f64>,
    pub down_capture: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TradeStats {
    pub trades: u32,
    pub avg_trade: f64,
    /// None without winning trades.
    pub avg_win: Option<f64>,
    pub avg_loss: Option<f64>,
    pub best_trade: f64,
    pub worst_trade: f64,
    /// Calendar days from entry to exit.
    pub avg_holding_days: f64,
    pub max_consecutive_losses: u32,
    pub max_consecutive_wins: u32,
    /// Average dollar result per trade: win rate x avg win + loss rate x avg loss.
    pub expectancy: f64,
    /// Expectancy of the per-trade returns.
    pub expectancy_pct: f64,
    /// avg win / |avg loss|.
    pub payoff_ratio: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Distribution {
    pub skew: f64,
    /// Excess kurtosis (normal = 0).
    pub kurtosis: f64,
    /// 95% one-day historical value at risk, as a positive loss fraction.
    pub var95: f64,
    /// Mean loss on the days at or beyond the VaR.
    pub cvar95: f64,
    pub best_day: f64,
    pub worst_day: f64,
    /// Share of calendar months with a positive return.
    pub positive_months: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Analytics {
    pub monthly: Vec<MonthlyReturn>,
    pub yearly: Vec<YearlyReturn>,
    /// Aligned to the equity curve; `None` until the window is full.
    pub rolling_sharpe_6m: Vec<Option<f64>>,
    pub rolling_sharpe_12m: Vec<Option<f64>>,
    /// Deepest episodes first, at most five.
    pub drawdowns: Vec<DrawdownPeriod>,
    pub vs_benchmark: BenchmarkStats,
    pub trade_stats: TradeStats,
    pub distribution: Distribution,
}

fn rets(x: &[f64]) -> Vec<f64> {
    x.windows(2).map(|w| w[1] / w[0] - 1.0).collect()
}

fn mean(x: &[f64]) -> f64 {
    if x.is_empty() {
        0.0
    } else {
        x.iter().sum::<f64>() / x.len() as f64
    }
}

/// Sharpe of daily excess returns, annualised; 0 for a flat window.
fn sharpe_of(ex: &[f64]) -> f64 {
    let sd = stdev_sample(ex);
    if sd > 1e-12 {
        mean(ex) / sd * A.sqrt()
    } else {
        0.0
    }
}

fn rolling_sharpe(ex: &[f64], win: usize) -> Vec<Option<f64>> {
    // Aligned to bars: bar k+1 closes return k; the first `win` bars have no value.
    let mut out = vec![None; ex.len() + 1];
    for end in win..=ex.len() {
        out[end] = Some(sharpe_of(&ex[end - win..end]));
    }
    out
}

pub(crate) fn monthly_returns(
    equity: &[f64],
    t: &[i64],
) -> (Vec<MonthlyReturn>, Vec<YearlyReturn>) {
    let mut monthly = Vec::new();
    let mut prev = equity[0];
    let mut k = 0;
    while k < equity.len() {
        let key = month_key(t[k]);
        let mut j = k;
        while j + 1 < equity.len() && month_key(t[j + 1]) == key {
            j += 1;
        }
        let (year, month, _) = civil_from_days(t[j].div_euclid(86_400));
        monthly.push(MonthlyReturn {
            year: year as i32,
            month,
            ret: equity[j] / prev - 1.0,
        });
        prev = equity[j];
        k = j + 1;
    }
    let mut yearly: Vec<YearlyReturn> = Vec::new();
    for m in &monthly {
        match yearly.last_mut() {
            Some(y) if y.year == m.year => y.ret = (1.0 + y.ret) * (1.0 + m.ret) - 1.0,
            _ => yearly.push(YearlyReturn {
                year: m.year,
                ret: m.ret,
            }),
        }
    }
    (monthly, yearly)
}

/// Peak-to-recovery episodes, deepest first.
pub(crate) fn drawdown_periods(equity: &[f64], t: &[i64], top: usize) -> Vec<DrawdownPeriod> {
    let dd = drawdown(equity);
    let day = |a: usize, b: usize| (t[b] - t[a]) as f64 / 86_400.0;
    let mut out = Vec::new();
    let mut i = 0;
    while i < dd.len() {
        if dd[i] <= 1e-12 {
            i += 1;
            continue;
        }
        // The peak is the bar before the first underwater bar.
        let peak = i - 1;
        let mut trough = i;
        let mut j = i;
        while j < dd.len() && dd[j] > 1e-12 {
            if dd[j] > dd[trough] {
                trough = j;
            }
            j += 1;
        }
        let recovered = j < dd.len();
        let end = if recovered { j } else { dd.len() - 1 };
        out.push(DrawdownPeriod {
            depth: dd[trough],
            start_t: t[peak],
            trough_t: t[trough],
            recovery_t: recovered.then(|| t[j]),
            days_to_trough: day(peak, trough),
            length_days: day(peak, end),
        });
        i = j;
    }
    out.sort_by(|a, b| b.depth.total_cmp(&a.depth));
    out.truncate(top);
    out
}

fn vs_benchmark(r: &[f64], b: &[f64], rf: &[f64]) -> BenchmarkStats {
    let n = r.len().min(b.len());
    if n < 3 {
        return BenchmarkStats::default();
    }
    let (r, b) = (&r[..n], &b[..n]);
    let ex_r: Vec<f64> = r.iter().zip(rf).map(|(x, f)| x - f / A).collect();
    let ex_b: Vec<f64> = b.iter().zip(rf).map(|(x, f)| x - f / A).collect();
    let (mr, mb) = (mean(&ex_r), mean(&ex_b));
    let cov = ex_r
        .iter()
        .zip(&ex_b)
        .map(|(x, y)| (x - mr) * (y - mb))
        .sum::<f64>()
        / (n - 1) as f64;
    let (sr, sb) = (stdev_sample(&ex_r), stdev_sample(&ex_b));
    let var_b = sb * sb;
    let beta = if var_b > 1e-18 { cov / var_b } else { 0.0 };
    let correlation = if sr > 1e-12 && sb > 1e-12 {
        cov / (sr * sb)
    } else {
        0.0
    };
    let active: Vec<f64> = r.iter().zip(b).map(|(x, y)| x - y).collect();
    let te = stdev_sample(&active) * A.sqrt();
    let capture = |up: bool| {
        let (mut s, mut bm, mut any) = (1.0, 1.0, false);
        for (x, y) in r.iter().zip(b) {
            if (up && *y > 0.0) || (!up && *y < 0.0) {
                s *= 1.0 + x;
                bm *= 1.0 + y;
                any = true;
            }
        }
        (any && (bm - 1.0).abs() > 1e-12).then(|| (s - 1.0) / (bm - 1.0))
    };
    BenchmarkStats {
        alpha: (mr - beta * mb) * A,
        beta,
        correlation,
        tracking_error: te,
        information_ratio: if te > 1e-12 {
            mean(&active) * A / te
        } else {
            0.0
        },
        up_capture: capture(true),
        down_capture: capture(false),
    }
}

pub(crate) fn trade_stats(trades: &[TradeRecord]) -> TradeStats {
    if trades.is_empty() {
        return TradeStats::default();
    }
    let n = trades.len() as f64;
    let wins: Vec<f64> = trades
        .iter()
        .filter(|x| x.pnl > 0.0)
        .map(|x| x.pnl)
        .collect();
    let losses: Vec<f64> = trades
        .iter()
        .filter(|x| x.pnl < 0.0)
        .map(|x| x.pnl)
        .collect();
    let avg_win = (!wins.is_empty()).then(|| mean(&wins));
    let avg_loss = (!losses.is_empty()).then(|| mean(&losses));
    let (mut streak_l, mut streak_w, mut max_l, mut max_w) = (0u32, 0u32, 0u32, 0u32);
    // Chronological by exit.
    let mut order: Vec<&TradeRecord> = trades.iter().collect();
    order.sort_by_key(|x| x.exit_t);
    for tr in order {
        if tr.pnl < 0.0 {
            streak_l += 1;
            streak_w = 0;
        } else if tr.pnl > 0.0 {
            streak_w += 1;
            streak_l = 0;
        } else {
            streak_l = 0;
            streak_w = 0;
        }
        max_l = max_l.max(streak_l);
        max_w = max_w.max(streak_w);
    }
    let p_win = wins.len() as f64 / n;
    let p_loss = losses.len() as f64 / n;
    let rets_win: Vec<f64> = trades
        .iter()
        .filter(|x| x.pnl > 0.0)
        .map(|x| x.ret)
        .collect();
    let rets_loss: Vec<f64> = trades
        .iter()
        .filter(|x| x.pnl < 0.0)
        .map(|x| x.ret)
        .collect();
    TradeStats {
        trades: trades.len() as u32,
        avg_trade: trades.iter().map(|x| x.pnl).sum::<f64>() / n,
        avg_win,
        avg_loss,
        best_trade: trades.iter().map(|x| x.pnl).fold(f64::MIN, f64::max),
        worst_trade: trades.iter().map(|x| x.pnl).fold(f64::MAX, f64::min),
        avg_holding_days: trades
            .iter()
            .map(|x| (x.exit_t - x.entry_t) as f64 / 86_400.0)
            .sum::<f64>()
            / n,
        max_consecutive_losses: max_l,
        max_consecutive_wins: max_w,
        expectancy: p_win * avg_win.unwrap_or(0.0) + p_loss * avg_loss.unwrap_or(0.0),
        expectancy_pct: p_win * mean(&rets_win) + p_loss * mean(&rets_loss),
        payoff_ratio: match (avg_win, avg_loss) {
            (Some(w), Some(l)) if l < 0.0 => Some(w / -l),
            _ => None,
        },
    }
}

fn distribution(r: &[f64], monthly: &[MonthlyReturn]) -> Distribution {
    if r.len() < 4 {
        return Distribution::default();
    }
    let n = r.len() as f64;
    let m = mean(r);
    let m2 = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let m3 = r.iter().map(|x| (x - m).powi(3)).sum::<f64>() / n;
    let m4 = r.iter().map(|x| (x - m).powi(4)).sum::<f64>() / n;
    let (skew, kurtosis) = if m2 > 1e-24 {
        (m3 / m2.powf(1.5), m4 / (m2 * m2) - 3.0)
    } else {
        (0.0, 0.0)
    };
    let mut sorted = r.to_vec();
    sorted.sort_by(f64::total_cmp);
    // Historical 5th percentile (lower nearest rank) and the mean of everything at or below it.
    let cut = ((0.05 * n).floor() as usize).min(sorted.len() - 1);
    let var = -sorted[cut];
    let tail = &sorted[..=cut];
    Distribution {
        skew,
        kurtosis,
        var95: var.max(0.0),
        cvar95: (-mean(tail)).max(0.0),
        best_day: sorted[sorted.len() - 1],
        worst_day: sorted[0],
        positive_months: if monthly.is_empty() {
            0.0
        } else {
            monthly.iter().filter(|x| x.ret > 0.0).count() as f64 / monthly.len() as f64
        },
    }
}

/// Everything above in one call. `rf` is the annual cash yield per bar (as in `metrics::compute`).
pub(crate) fn compute(
    equity: &[f64],
    benchmark: &[f64],
    rf: &[f64],
    t: &[i64],
    trades: &[TradeRecord],
) -> Analytics {
    let r = rets(equity);
    let b = rets(benchmark);
    let ex: Vec<f64> = r.iter().enumerate().map(|(k, x)| x - rf[k] / A).collect();
    let (monthly, yearly) = monthly_returns(equity, t);
    let distribution = distribution(&r, &monthly);
    Analytics {
        rolling_sharpe_6m: rolling_sharpe(&ex, WIN_6M),
        rolling_sharpe_12m: rolling_sharpe(&ex, WIN_12M),
        drawdowns: drawdown_periods(equity, t, TOP_DRAWDOWNS),
        vs_benchmark: vs_benchmark(&r, &b, rf),
        trade_stats: trade_stats(trades),
        distribution,
        monthly,
        yearly,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: i64 = 86_400;
    // 2020-01-02 00:00 UTC
    const T0: i64 = 1_577_923_200;

    fn stamps(n: usize) -> Vec<i64> {
        (0..n as i64).map(|k| T0 + k * D).collect()
    }

    #[test]
    fn monthly_returns_chain_to_the_total() {
        let t = stamps(100);
        let eq: Vec<f64> = (0..100).map(|k| 100.0 * 1.003f64.powi(k)).collect();
        let (m, y) = monthly_returns(&eq, &t);
        assert_eq!((m[0].year, m[0].month), (2020, 1));
        assert!(m.iter().all(|x| (1..=12).contains(&x.month)));
        let total: f64 = m.iter().map(|x| 1.0 + x.ret).product::<f64>() - 1.0;
        assert!((total - (eq[99] / eq[0] - 1.0)).abs() < 1e-12);
        let ytotal: f64 = y.iter().map(|x| 1.0 + x.ret).product::<f64>() - 1.0;
        assert!((ytotal - total).abs() < 1e-12);
        // 100 days from 2020-01-02 end 2020-04-10: four calendar months.
        assert_eq!(m.len(), 4);
        assert_eq!(m[3].month, 4);
    }

    #[test]
    fn december_is_month_12_not_month_0() {
        let t: Vec<i64> = (0..3).map(|k| 1_606_780_800 + k * 20 * D).collect(); // 2020-12-01...
        let (m, _) = monthly_returns(&[100.0, 101.0, 102.0], &t);
        assert_eq!((m[0].year, m[0].month), (2020, 12));
        assert_eq!((m[1].year, m[1].month), (2021, 1));
    }

    #[test]
    fn drawdown_table_finds_depth_trough_and_recovery() {
        let t = stamps(9);
        // peak 100 -> trough 80 -> back to 100 (recovered), then 120 -> 90 (open).
        let eq = [100.0, 90.0, 80.0, 90.0, 100.0, 120.0, 100.0, 90.0, 95.0];
        let d = drawdown_periods(&eq, &t, 5);
        assert_eq!(d.len(), 2);
        // Deepest first: the open 120 -> 90 episode, then the recovered 100 -> 80 one.
        assert!((d[0].depth - 0.25).abs() < 1e-12);
        assert_eq!(d[0].start_t, t[5]);
        assert_eq!(d[0].trough_t, t[7]);
        assert_eq!(d[0].recovery_t, None);
        assert!((d[0].length_days - 3.0).abs() < 1e-12);
        assert!((d[1].depth - 0.2).abs() < 1e-12);
        assert_eq!(d[1].start_t, t[0]);
        assert_eq!(d[1].trough_t, t[2]);
        assert_eq!(d[1].recovery_t, Some(t[4]));
        assert!((d[1].days_to_trough - 2.0).abs() < 1e-12);
        assert!((d[1].length_days - 4.0).abs() < 1e-12);
    }

    #[test]
    fn beta_alpha_correlation_against_a_scaled_benchmark() {
        // Strategy = 1.5 x benchmark + a constant 0.0004/day.
        let b: Vec<f64> = (0..500)
            .map(|k| 0.01 * (k as f64 * 0.7).sin() + 0.0003)
            .collect();
        let r: Vec<f64> = b.iter().map(|x| 1.5 * x + 0.0004).collect();
        let s = vs_benchmark(&r, &b, &vec![0.0; 500]);
        assert!((s.beta - 1.5).abs() < 1e-9, "beta {}", s.beta);
        assert!((s.correlation - 1.0).abs() < 1e-9);
        assert!((s.alpha - 0.0004 * 252.0).abs() < 1e-9, "alpha {}", s.alpha);
        assert!(s.up_capture.unwrap() > 1.0);
    }

    #[test]
    fn trade_stats_streaks_expectancy_and_holding() {
        let tr = |pnl: f64, ret: f64, day: i64| TradeRecord {
            symbol: "X".into(),
            label: "long".into(),
            entry_t: day * D,
            exit_t: (day + 2) * D,
            pnl,
            ret,
            open: false,
        };
        let trades = [
            tr(100.0, 0.10, 1),
            tr(-50.0, -0.05, 5),
            tr(-20.0, -0.02, 9),
            tr(-30.0, -0.03, 13),
            tr(60.0, 0.06, 17),
        ];
        let s = trade_stats(&trades);
        assert_eq!(s.trades, 5);
        assert_eq!(s.max_consecutive_losses, 3);
        assert_eq!(s.max_consecutive_wins, 1);
        assert!((s.avg_trade - 12.0).abs() < 1e-12);
        assert!((s.avg_win.unwrap() - 80.0).abs() < 1e-12);
        assert!((s.avg_loss.unwrap() + 100.0 / 3.0).abs() < 1e-9);
        assert_eq!((s.best_trade, s.worst_trade), (100.0, -50.0));
        assert!((s.avg_holding_days - 2.0).abs() < 1e-12);
        // expectancy equals the mean pnl for any win/loss split
        assert!((s.expectancy - s.avg_trade).abs() < 1e-9);
        assert!((s.payoff_ratio.unwrap() - 2.4).abs() < 1e-9);
        assert_eq!(trade_stats(&[]).trades, 0);
    }

    #[test]
    fn distribution_matches_hand_values() {
        // Symmetric two-point returns: skew 0, excess kurtosis -2.
        let r: Vec<f64> = (0..200)
            .map(|k| if k % 2 == 0 { 0.01 } else { -0.01 })
            .collect();
        let d = distribution(&r, &[]);
        assert!(d.skew.abs() < 1e-9);
        assert!((d.kurtosis + 2.0).abs() < 1e-9);
        assert!((d.var95 - 0.01).abs() < 1e-12);
        assert!((d.cvar95 - 0.01).abs() < 1e-12);
        // One crash day makes the left tail heavier: negative skew, CVaR >= VaR.
        let mut r2 = r.clone();
        r2[10] = -0.20;
        let d2 = distribution(&r2, &[]);
        assert!(d2.skew < -3.0 && d2.kurtosis > 10.0);
        assert!(d2.cvar95 >= d2.var95);
        assert_eq!(d2.worst_day, -0.20);
    }

    #[test]
    fn rolling_sharpe_is_aligned_to_bars_and_waits_for_a_full_window() {
        let ex: Vec<f64> = (0..300)
            .map(|k| if k % 2 == 0 { 0.012 } else { -0.008 })
            .collect();
        let r6 = rolling_sharpe(&ex, WIN_6M);
        assert_eq!(r6.len(), 301);
        assert!(r6[..WIN_6M].iter().all(Option::is_none));
        assert!(r6[WIN_6M].unwrap() > 0.0);
        let r12 = rolling_sharpe(&ex, WIN_12M);
        assert!(r12[WIN_12M - 1].is_none() && r12[WIN_12M].is_some());
    }
}
