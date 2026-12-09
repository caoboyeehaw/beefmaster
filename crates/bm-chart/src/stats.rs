//! Statistics panel: symbol-level numbers from daily history (52-week range, volume, ATR,
//! volatility, beta, period returns, support/resistance) and range numbers from the bars
//! currently visible on the chart (range, drawdown, Sharpe, Sortino).
//! Sharpe and Sortino use a zero risk-free rate and are annualized from the bar spacing.

use std::collections::HashMap;

use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::indicators::bars_per_year;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Level {
    pub price: f64,
    /// "support" (below the last price) or "resistance" (above it).
    pub kind: String,
    /// Swing highs/lows that clustered at this level.
    pub touches: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChartStats {
    pub last: Option<f64>,
    pub change: Option<f64>,
    pub change_pct: Option<f64>,
    // Visible range.
    pub range_bars: u32,
    pub range_high: Option<f64>,
    pub range_low: Option<f64>,
    pub range_return_pct: Option<f64>,
    pub dd_from_range_high_pct: Option<f64>,
    pub max_dd_range_pct: Option<f64>,
    pub sharpe_range: Option<f64>,
    pub sortino_range: Option<f64>,
    // 52 weeks.
    pub high_52w: Option<f64>,
    pub low_52w: Option<f64>,
    pub dist_52w_high_pct: Option<f64>,
    pub dist_52w_low_pct: Option<f64>,
    // Volume, volatility.
    pub avg_volume_20: Option<f64>,
    pub rel_volume: Option<f64>,
    pub atr_14: Option<f64>,
    pub atr_pct: Option<f64>,
    pub vol_20: Option<f64>,
    pub vol_60: Option<f64>,
    // Versus the benchmark (SPY), one year of daily returns.
    pub beta: Option<f64>,
    pub correlation: Option<f64>,
    // Period returns, percent.
    pub ret_1w: Option<f64>,
    pub ret_1m: Option<f64>,
    pub ret_3m: Option<f64>,
    pub ret_ytd: Option<f64>,
    pub ret_1y: Option<f64>,
    pub levels: Vec<Level>,
}

fn px(b: &Bar) -> f64 {
    if b.adj_close > 0.0 {
        b.adj_close
    } else {
        b.close
    }
}

fn mean(x: &[f64]) -> Option<f64> {
    (!x.is_empty()).then(|| x.iter().sum::<f64>() / x.len() as f64)
}

fn stdev(x: &[f64]) -> Option<f64> {
    let m = mean(x)?;
    (x.len() > 1)
        .then(|| (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() as f64 - 1.0)).sqrt())
}

fn rets(p: &[f64]) -> Vec<f64> {
    p.windows(2)
        .filter(|w| w[0] > 0.0)
        .map(|w| w[1] / w[0] - 1.0)
        .collect()
}

fn pct_change(a: f64, b: f64) -> Option<f64> {
    (a > 0.0).then(|| (b / a - 1.0) * 100.0)
}

/// Worst peak-to-trough fall of a price path, percent (<= 0).
pub fn max_drawdown_pct(p: &[f64]) -> Option<f64> {
    let mut peak = *p.first()?;
    let mut worst = 0.0f64;
    for &v in p {
        peak = peak.max(v);
        if peak > 0.0 {
            worst = worst.min(v / peak - 1.0);
        }
    }
    Some(worst * 100.0)
}

fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

/// Beta and correlation of `a` against `b` over the days both traded (last `max_days`).
fn beta_corr(a: &[Bar], b: &[Bar], max_days: usize) -> (Option<f64>, Option<f64>) {
    let bm: HashMap<i64, f64> = b.iter().map(|x| (day(x.t), px(x))).collect();
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .filter_map(|x| bm.get(&day(x.t)).map(|y| (px(x), *y)))
        .collect();
    let skip = pairs.len().saturating_sub(max_days + 1);
    let pairs = &pairs[skip..];
    let (ra, rb) = (
        rets(&pairs.iter().map(|p| p.0).collect::<Vec<_>>()),
        rets(&pairs.iter().map(|p| p.1).collect::<Vec<_>>()),
    );
    if ra.len() < 20 || ra.len() != rb.len() {
        return (None, None);
    }
    let (ma, mb) = (mean(&ra).unwrap_or(0.0), mean(&rb).unwrap_or(0.0));
    let cov = ra
        .iter()
        .zip(&rb)
        .map(|(x, y)| (x - ma) * (y - mb))
        .sum::<f64>();
    let (va, vb) = (
        ra.iter().map(|x| (x - ma).powi(2)).sum::<f64>(),
        rb.iter().map(|y| (y - mb).powi(2)).sum::<f64>(),
    );
    (
        (vb > 0.0).then(|| cov / vb),
        (va > 0.0 && vb > 0.0).then(|| cov / (va * vb).sqrt()),
    )
}

fn atr14(b: &[Bar]) -> Option<f64> {
    if b.len() < 15 {
        return None;
    }
    let tr = |i: usize| {
        (b[i].high - b[i].low)
            .max((b[i].high - b[i - 1].close).abs())
            .max((b[i].low - b[i - 1].close).abs())
    };
    let mut a = (1..=14).map(tr).sum::<f64>() / 14.0;
    for i in 15..b.len() {
        a = (a * 13.0 + tr(i)) / 14.0;
    }
    Some(a)
}

fn ann_vol(p: &[f64], n: usize) -> Option<f64> {
    let tail = &p[p.len().saturating_sub(n + 1)..];
    let lr: Vec<f64> = tail
        .windows(2)
        .filter(|w| w[0] > 0.0 && w[1] > 0.0)
        .map(|w| (w[1] / w[0]).ln())
        .collect();
    (lr.len() >= n.min(20))
        .then(|| stdev(&lr))
        .flatten()
        .map(|s| s * 252f64.sqrt() * 100.0)
}

/// Swing-high/low clusters from recent daily bars: up to three levels on each side of the
/// last close, nearest first. A swing is a bar whose high (low) is the extreme of the 3 bars
/// on either side; swings within half an ATR of each other form one level.
fn levels(daily: &[Bar], last: f64, atr: f64) -> Vec<Level> {
    let recent = &daily[daily.len().saturating_sub(180)..];
    let mut swings = vec![];
    for i in 3..recent.len().saturating_sub(3) {
        let w = &recent[i - 3..=i + 3];
        if w.iter().all(|b| b.high <= recent[i].high) {
            swings.push(recent[i].high);
        }
        if w.iter().all(|b| b.low >= recent[i].low) {
            swings.push(recent[i].low);
        }
    }
    swings.sort_by(|a, b| a.total_cmp(b));
    let tol = (atr * 0.5).max(last * 0.002);
    let mut clusters: Vec<(f64, u32)> = vec![];
    let mut group: Vec<f64> = vec![];
    for s in swings {
        if group.first().is_some_and(|g| s - g > tol) {
            clusters.push((mean(&group).unwrap_or(s), group.len() as u32));
            group.clear();
        }
        group.push(s);
    }
    if !group.is_empty() {
        clusters.push((mean(&group).unwrap_or(0.0), group.len() as u32));
    }
    let strong: Vec<_> = clusters.iter().filter(|c| c.1 >= 2).cloned().collect();
    let pool = if strong.is_empty() { clusters } else { strong };
    let mut below: Vec<_> = pool.iter().filter(|c| c.0 < last).cloned().collect();
    let mut above: Vec<_> = pool.iter().filter(|c| c.0 >= last).cloned().collect();
    below.sort_by(|a, b| (last - a.0).total_cmp(&(last - b.0)));
    above.sort_by(|a, b| (a.0 - last).total_cmp(&(b.0 - last)));
    let mk = |v: Vec<(f64, u32)>, kind: &str| {
        v.into_iter()
            .take(3)
            .map(|(price, touches)| Level {
                price,
                kind: kind.into(),
                touches,
            })
            .collect::<Vec<_>>()
    };
    let mut out = mk(above, "resistance");
    out.reverse();
    out.extend(mk(below, "support"));
    out
}

/// One bar per UTC day, the later one winning: Yahoo appends the live quote as a second bar
/// on the current day, which would make "day change" zero.
fn one_per_day(bars: &[Bar]) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::with_capacity(bars.len());
    for b in bars {
        match out.last_mut() {
            Some(l) if day(l.t) == day(b.t) => *l = b.clone(),
            _ => out.push(b.clone()),
        }
    }
    out
}

/// `daily`: daily bars of the symbol (about a year or more, oldest first); `bench`: the
/// benchmark's daily bars; `visible`: the bars on screen at the chart's own interval.
pub fn compute(daily: &[Bar], bench: &[Bar], visible: &[Bar]) -> ChartStats {
    let (daily, bench) = (one_per_day(daily), one_per_day(bench));
    let (daily, bench) = (&daily[..], &bench[..]);
    let mut s = ChartStats {
        range_bars: visible.len() as u32,
        ..Default::default()
    };

    // Visible range.
    if let (Some(first), Some(last)) = (visible.first(), visible.last()) {
        s.range_high = Some(
            visible
                .iter()
                .map(|b| b.high)
                .fold(f64::NEG_INFINITY, f64::max),
        );
        s.range_low = Some(visible.iter().map(|b| b.low).fold(f64::INFINITY, f64::min));
        s.range_return_pct = pct_change(px(first), px(last));
        let p: Vec<f64> = visible.iter().map(px).collect();
        let top = p.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        s.dd_from_range_high_pct = pct_change(top, px(last));
        s.max_dd_range_pct = max_drawdown_pct(&p);
        let r = rets(&p);
        let ppy = bars_per_year(visible);
        if let (Some(m), Some(sd)) = (mean(&r), stdev(&r)) {
            if sd > 0.0 {
                s.sharpe_range = Some(m / sd * ppy.sqrt());
            }
            let dd = (r.iter().map(|x| x.min(0.0).powi(2)).sum::<f64>() / r.len() as f64).sqrt();
            if dd > 0.0 {
                s.sortino_range = Some(m / dd * ppy.sqrt());
            }
        }
    }

    // Symbol level, from daily bars.
    let Some(lastb) = daily.last() else { return s };
    let last = lastb.close;
    s.last = Some(last);
    if daily.len() >= 2 {
        let prev = daily[daily.len() - 2].close;
        s.change = Some(last - prev);
        s.change_pct = pct_change(prev, last);
    }
    let year: Vec<&Bar> = daily
        .iter()
        .filter(|b| b.t > lastb.t - 365 * 86_400)
        .collect();
    let hi = year
        .iter()
        .map(|b| b.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let lo = year.iter().map(|b| b.low).fold(f64::INFINITY, f64::min);
    if hi.is_finite() && lo.is_finite() {
        s.high_52w = Some(hi);
        s.low_52w = Some(lo);
        s.dist_52w_high_pct = pct_change(hi, last);
        s.dist_52w_low_pct = pct_change(lo, last);
    }
    if daily.len() > 20 {
        let prior = &daily[daily.len() - 21..daily.len() - 1];
        let avg = prior.iter().map(|b| b.volume).sum::<f64>() / 20.0;
        s.avg_volume_20 = Some(avg);
        s.rel_volume = (avg > 0.0).then(|| lastb.volume / avg);
    }
    s.atr_14 = atr14(daily);
    s.atr_pct = s.atr_14.map(|a| a / last * 100.0);
    let p: Vec<f64> = daily.iter().map(px).collect();
    s.vol_20 = ann_vol(&p, 20);
    s.vol_60 = ann_vol(&p, 60);
    (s.beta, s.correlation) = beta_corr(daily, bench, 252);

    let back = |n: usize| {
        (p.len() > n)
            .then(|| pct_change(p[p.len() - 1 - n], px(lastb)))
            .flatten()
    };
    s.ret_1w = back(5);
    s.ret_1m = back(21);
    s.ret_3m = back(63);
    s.ret_1y = back(252);
    // Year to date: against the last close of the previous calendar year.
    let year_start = ymd_year_start(lastb.t);
    s.ret_ytd = daily
        .iter()
        .rev()
        .find(|b| b.t < year_start)
        .and_then(|b| pct_change(px(b), px(lastb)));
    s.levels = levels(daily, last, s.atr_14.unwrap_or(last * 0.01));
    s
}

/// Unix seconds at 00:00 UTC on 1 January of the year containing `t` (Hinnant's civil-date
/// algorithms: days to civil year, then 1 January back to days).
fn ymd_year_start(t: i64) -> i64 {
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let year = yoe + era * 400 + i64::from(mp >= 10);
    // 1 January of `year`: January counts as month 13 of the previous March-based year.
    let y = year - 1;
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + 306; // 1 Jan = day 306 of the March-based year
    (era * 146_097 + doe - 719_468) * 86_400
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(t: i64, c: f64) -> Bar {
        Bar {
            t,
            open: c,
            high: c,
            low: c,
            close: c,
            adj_close: c,
            volume: 1000.0,
        }
    }
    fn series(c: &[f64]) -> Vec<Bar> {
        c.iter()
            .enumerate()
            .map(|(i, &c)| bar(1_600_000_000 + i as i64 * 86_400, c))
            .collect()
    }

    #[test]
    fn max_drawdown_known_path() {
        near(
            max_drawdown_pct(&[100.0, 120.0, 90.0, 110.0]).unwrap(),
            -25.0,
        );
        near(max_drawdown_pct(&[1.0, 2.0, 3.0]).unwrap(), 0.0);
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn beta_of_a_leveraged_copy_is_two_and_correlation_one() {
        let n = 120;
        let mut spy = vec![100.0];
        let mut x2 = vec![100.0];
        for i in 1..n {
            let r = ((i as f64) * 0.7).sin() * 0.01 + 0.0005;
            spy.push(spy[i - 1] * (1.0 + r));
            x2.push(x2[i - 1] * (1.0 + 2.0 * r));
        }
        let (b, c) = beta_corr(&series(&x2), &series(&spy), 252);
        near(b.unwrap(), 2.0);
        near(c.unwrap(), 1.0);
        let (b1, _) = beta_corr(&series(&spy), &series(&spy), 252);
        near(b1.unwrap(), 1.0);
    }

    #[test]
    fn sharpe_and_sortino_from_known_returns() {
        // Alternating +2% / -1% returns, daily: mean 0.5%, sample stdev from the formula.
        let mut p = vec![100.0];
        for i in 0..40 {
            let r = if i % 2 == 0 { 0.02 } else { -0.01 };
            p.push(p[i] * (1.0 + r));
        }
        let vis = series(&p);
        let st = compute(&vis, &[], &vis);
        let r = rets(&p);
        let m = mean(&r).unwrap();
        let sd = stdev(&r).unwrap();
        near(st.sharpe_range.unwrap(), m / sd * 252f64.sqrt());
        let dd = (r.iter().map(|x| x.min(0.0).powi(2)).sum::<f64>() / r.len() as f64).sqrt();
        near(st.sortino_range.unwrap(), m / dd * 252f64.sqrt());
        assert!(st.sortino_range.unwrap() > st.sharpe_range.unwrap());
        assert_eq!(st.range_bars, 41);
    }

    #[test]
    fn flat_prices_have_no_sharpe_and_zero_vol() {
        let vis = series(&[10.0; 30]);
        let st = compute(&vis, &[], &vis);
        assert!(st.sharpe_range.is_none() && st.sortino_range.is_none());
        near(st.vol_20.unwrap(), 0.0);
        near(st.max_dd_range_pct.unwrap(), 0.0);
    }

    #[test]
    fn returns_52w_and_volume_from_a_ramp() {
        // 300 daily bars rising 1/day from 100; volume ramp so rel volume is above 1.
        let mut d = series(&(0..300).map(|i| 100.0 + i as f64).collect::<Vec<_>>());
        d.last_mut().unwrap().volume = 3000.0;
        let st = compute(&d, &[], &d[250..]);
        near(st.last.unwrap(), 399.0);
        near(st.change.unwrap(), 1.0);
        near(st.ret_1w.unwrap(), (399.0 / 394.0 - 1.0) * 100.0);
        near(st.ret_1m.unwrap(), (399.0 / 378.0 - 1.0) * 100.0);
        near(st.ret_3m.unwrap(), (399.0 / 336.0 - 1.0) * 100.0);
        near(st.ret_1y.unwrap(), (399.0 / 147.0 - 1.0) * 100.0);
        near(st.high_52w.unwrap(), 399.0);
        near(st.dist_52w_high_pct.unwrap(), 0.0);
        near(st.rel_volume.unwrap(), 3.0);
        near(st.avg_volume_20.unwrap(), 1000.0);
        near(st.atr_14.unwrap(), 1.0); // close-to-close gaps of 1 and no intrabar range
        assert_eq!(st.range_bars, 50);
        near(st.range_return_pct.unwrap(), (399.0 / 350.0 - 1.0) * 100.0);
    }

    #[test]
    fn ytd_uses_last_close_of_previous_year() {
        // 2021-01-04 is 1609718400; bars from 2020-12-28 (1609113600) daily.
        let d = series_from(
            1_609_113_600,
            &[100.0, 101.0, 102.0, 103.0, 104.0, 110.0, 120.0],
        );
        // Bars: Dec 28, 29, 30, 31 | Jan 1, 2, 3 (weekend ignored: spacing is calendar days).
        let st = compute(&d, &[], &d);
        near(st.ret_ytd.unwrap(), (120.0 / 103.0 - 1.0) * 100.0);
    }
    fn series_from(t0: i64, c: &[f64]) -> Vec<Bar> {
        c.iter()
            .enumerate()
            .map(|(i, &c)| bar(t0 + i as i64 * 86_400, c))
            .collect()
    }

    #[test]
    fn year_start_helper() {
        assert_eq!(ymd_year_start(1_609_718_400), 1_609_459_200); // 2021-01-04 -> 2021-01-01
        assert_eq!(ymd_year_start(1_609_459_200), 1_609_459_200);
        assert_eq!(ymd_year_start(1_609_459_199), 1_577_836_800); // 2020-12-31 23:59:59 -> 2020-01-01
        assert_eq!(ymd_year_start(1_700_000_000), 1_672_531_200); // 2023-11-14 -> 2023-01-01
    }

    #[test]
    fn support_and_resistance_cluster_swings() {
        // Zig-zag between 90 and 110 for 100 bars: both levels are touched repeatedly.
        let mut bars = vec![];
        for i in 0..100 {
            let c = match i % 10 {
                0 => 90.0,
                5 => 110.0,
                k if k < 5 => 90.0 + 4.0 * k as f64,
                k => 110.0 - 4.0 * (k - 5) as f64,
            };
            bars.push(Bar {
                t: 1_600_000_000 + i * 86_400,
                open: c,
                high: c,
                low: c,
                close: c,
                adj_close: c,
                volume: 1.0,
            });
        }
        let last = 100.0;
        let lv = levels(&bars, last, 1.0);
        let sup = lv.iter().find(|l| l.kind == "support").expect("support");
        let res = lv
            .iter()
            .find(|l| l.kind == "resistance")
            .expect("resistance");
        assert!(
            (sup.price - 90.0).abs() < 1.0 && sup.touches >= 3,
            "{sup:?}"
        );
        assert!(
            (res.price - 110.0).abs() < 1.0 && res.touches >= 3,
            "{res:?}"
        );
        assert!(lv.iter().take_while(|l| l.kind == "resistance").count() <= 3);
    }

    #[test]
    fn live_quote_duplicate_on_the_last_day_is_ignored() {
        let mut d = series(&[100.0, 101.0, 103.0]);
        let mut live = d[2].clone();
        live.t += 3 * 3600;
        d.push(live);
        let st = compute(&d, &[], &d);
        near(st.change.unwrap(), 2.0);
    }

    #[test]
    fn empty_inputs_do_not_panic() {
        let st = compute(&[], &[], &[]);
        assert!(st.last.is_none() && st.range_bars == 0 && st.levels.is_empty());
    }
}
