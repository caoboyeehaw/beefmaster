use crate::indicators::stdev_sample;
use crate::stats::moments;
use crate::types::{Metrics, TradeRecord};

const A: f64 = 252.0;

/// Positive drawdown fractions from the running peak.
pub fn drawdown(equity: &[f64]) -> Vec<f64> {
    let mut peak = f64::MIN;
    equity
        .iter()
        .map(|e| {
            peak = peak.max(*e);
            if peak > 0.0 {
                (1.0 - e / peak).max(0.0)
            } else {
                0.0
            }
        })
        .collect()
}

/// `rf` is the annual cash yield at each bar; daily excess return uses the prior bar's yield.
pub fn compute(
    equity: &[f64],
    rf: &[f64],
    t: &[i64],
    trades: &[TradeRecord],
    exposure: f64,
) -> Metrics {
    let n = equity.len();
    let (first, last) = (equity[0], equity[n - 1]);
    let total_return = last / first - 1.0;
    let days = (t[n - 1] - t[0]) as f64 / 86_400.0;
    let cagr = if days >= 1.0 && last > 0.0 {
        (last / first).powf(365.25 / days) - 1.0
    } else {
        total_return
    };

    let r: Vec<f64> = equity.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let ex: Vec<f64> = r.iter().enumerate().map(|(k, x)| x - rf[k] / A).collect();
    let vol = stdev_sample(&r) * A.sqrt();
    let mean_ex = if ex.is_empty() {
        0.0
    } else {
        ex.iter().sum::<f64>() / ex.len() as f64
    };
    let sd_ex = stdev_sample(&ex);
    let sharpe = if sd_ex > 1e-12 {
        mean_ex / sd_ex * A.sqrt()
    } else {
        0.0
    };
    let sharpe_se = if sd_ex > 1e-12 && ex.len() >= 2 {
        let (m, sd, skew, kurt) = moments(&ex);
        (sd > 0.0).then(|| crate::stats::sharpe_se(m / sd, skew, kurt, ex.len()) * A.sqrt())
    } else {
        None
    };
    let dd = (ex.iter().map(|x| x.min(0.0).powi(2)).sum::<f64>() / ex.len().max(1) as f64).sqrt();
    let sortino = if dd > 1e-12 {
        mean_ex / dd * A.sqrt()
    } else {
        0.0
    };
    let max_drawdown = drawdown(equity).into_iter().fold(0.0, f64::max);
    let calmar = if max_drawdown > 1e-12 {
        cagr / max_drawdown
    } else {
        0.0
    };

    let wins: f64 = trades.iter().filter(|x| x.pnl > 0.0).map(|x| x.pnl).sum();
    let losses: f64 = trades.iter().filter(|x| x.pnl < 0.0).map(|x| -x.pnl).sum();
    Metrics {
        total_return,
        cagr,
        vol,
        sharpe,
        sharpe_se,
        sortino,
        max_drawdown,
        calmar,
        win_rate: (!trades.is_empty())
            .then(|| trades.iter().filter(|x| x.pnl > 0.0).count() as f64 / trades.len() as f64),
        profit_factor: (losses > 0.0).then(|| wins / losses),
        exposure,
        trades: trades.len() as u32,
    }
}
