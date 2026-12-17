//! Round 28 (allocation): multi-asset allocation and trend at higher risk levels.
//!
//! - `adaptive_asset_allocation`: momentum picks held at long-only minimum-variance weights,
//!   optionally scaled to a portfolio vol target (which needs leveraged funds to go above
//!   about 10% vol).
//! - `treasury_carry`: Treasury funds ranked by yield plus roll-down per unit of duration,
//!   read off the curve that `^IRX`, `^FVX`, `^TNX` and `^TYX` give; T-bills (cash) when the
//!   curve is inverted or no fund has positive carry.
//! - `lev_century_trend`: the Hurst, Ooi and Pedersen 1-, 3- and 12-month trend signal on
//!   unlevered asset classes, traded through leveraged funds at a high portfolio vol target.
//!
//! Long only, no margin (weights add up to at most 1; leverage comes only from leveraged
//! funds). Signals use bars and index prints up to the current close and fill at the next
//! open, like the rest of the catalog.

use super::equity::rebalance_due;
use super::riskmanaged::{ann_vol, ret, SQRT_252};
use super::{equity_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::stdev_sample;
use crate::types::StrategyInfo;

pub(crate) fn defs() -> Vec<Def> {
    vec![
        Def {
            info: aaa_info,
            build: |p| Box::new(AdaptiveAllocation(p)),
        },
        Def {
            info: carry_info,
            build: |p| Box::new(TreasuryCarry(p)),
        },
        Def {
            info: century_info,
            build: |p| Box::new(CenturyTrend(p)),
        },
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Return over the last `n` bars minus the cash yield over the same span.
fn excess(c: &[f64], n: usize, rate: f64) -> Option<f64> {
    Some(ret(c, n)? - rate * n as f64 / 252.0)
}

/// Indexes of the `k` highest scores (ties broken by position, so runs are deterministic).
fn top(mut scored: Vec<(usize, f64)>, k: usize) -> Vec<usize> {
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.into_iter().take(k).map(|x| x.0).collect()
}

/// Queue the target weights when any symbol moves by more than `band`, or to or from zero.
/// A zero is sent only for a symbol that is held.
fn apply(ctx: &mut BarContext, syms: &[String], w: &[f64], band: f64) {
    let moved = syms.iter().zip(w).any(|(s, &x)| {
        let held = ctx.shares(s) > 0.0;
        (x <= 0.0 && held) || (x > 0.0 && (!held || (x - ctx.weight(s)).abs() > band))
    });
    if moved {
        for (s, &x) in syms.iter().zip(w) {
            if x > 0.0 || ctx.shares(s) > 0.0 {
                ctx.set_weight(s, x);
            }
        }
    }
}

/// The last `n` daily simple returns of `c`, or `None` without `n + 1` closes.
fn tail_rets(c: &[f64], n: usize) -> Option<Vec<f64>> {
    (n >= 2 && c.len() > n).then(|| {
        (c.len() - n..c.len())
            .map(|k| c[k] / c[k - 1] - 1.0)
            .collect()
    })
}

/// Sample covariance of equally long series, its off-diagonal shrunk `shrink` of the way to 0.
fn covariance(series: &[Vec<f64>], shrink: f64) -> Vec<Vec<f64>> {
    let k = series.len();
    let n = series.iter().map(Vec::len).min().unwrap_or(0);
    let mean: Vec<f64> = series
        .iter()
        .map(|s| s[..n].iter().sum::<f64>() / n.max(1) as f64)
        .collect();
    let mut c = vec![vec![0.0; k]; k];
    for i in 0..k {
        for j in 0..=i {
            let v = (0..n)
                .map(|t| (series[i][t] - mean[i]) * (series[j][t] - mean[j]))
                .sum::<f64>()
                / (n.max(2) - 1) as f64;
            let v = if i == j { v } else { v * (1.0 - shrink) };
            c[i][j] = v;
            c[j][i] = v;
        }
    }
    c
}

fn quad(c: &[Vec<f64>], w: &[f64]) -> f64 {
    c.iter()
        .zip(w)
        .map(|(row, wi)| wi * row.iter().zip(w).map(|(a, b)| a * b).sum::<f64>())
        .sum()
}

/// Euclidean projection onto the probability simplex (Duchi, Shalev-Shwartz, Singer and
/// Chandra 2008).
fn project_simplex(v: &[f64]) -> Vec<f64> {
    let mut u = v.to_vec();
    u.sort_by(|a, b| b.total_cmp(a));
    let (mut css, mut theta) = (0.0, 0.0);
    for (i, x) in u.iter().enumerate() {
        css += x;
        let t = (css - 1.0) / (i + 1) as f64;
        if x - t > 0.0 {
            theta = t;
        }
    }
    v.iter().map(|x| (x - theta).max(0.0)).collect()
}

/// Long-only minimum-variance weights that add up to 1 (projected gradient descent with a
/// step of 1 / (2 x trace), which is stable because the largest eigenvalue is at most the
/// trace).
pub(crate) fn min_var(c: &[Vec<f64>]) -> Vec<f64> {
    let k = c.len();
    if k == 0 {
        return Vec::new();
    }
    let mut w = vec![1.0 / k as f64; k];
    let tr: f64 = (0..k).map(|i| c[i][i]).sum::<f64>();
    if !(tr.is_finite() && tr > 0.0) {
        return w;
    }
    let step = 0.5 / tr;
    for _ in 0..500 {
        let next: Vec<f64> = (0..k)
            .map(|i| {
                let g: f64 = c[i].iter().zip(&w).map(|(a, b)| a * b).sum();
                w[i] - step * 2.0 * g
            })
            .collect();
        let next = project_simplex(&next);
        let moved: f64 = next.iter().zip(&w).map(|(a, b)| (a - b).abs()).sum();
        w = next;
        if moved < 1e-10 {
            break;
        }
    }
    w
}

/// Annualised vol of a portfolio holding `w[k]` of `syms[k]` over the last `n` bars,
/// correlations included.
fn book_vol(ctx: &BarContext, syms: &[&str], w: &[f64], n: usize) -> Option<f64> {
    let legs: Vec<(&[f64], f64)> = syms
        .iter()
        .zip(w)
        .filter(|(_, x)| **x > 0.0)
        .map(|(s, x)| (ctx.bars(s).close, *x))
        .collect();
    if legs.is_empty() || n < 2 {
        return None;
    }
    let len = legs.iter().map(|(c, _)| c.len()).min()?;
    if len <= n {
        return None;
    }
    let r: Vec<f64> = (len - n..len)
        .map(|k| legs.iter().map(|(c, x)| x * (c[k] / c[k - 1] - 1.0)).sum())
        .collect();
    Some(stdev_sample(&r) * SQRT_252)
}

/// Scale `w` down so it adds up to at most 1 (no margin).
fn cap_total(w: &mut [f64]) {
    let total: f64 = w.iter().sum();
    if total > 1.0 {
        w.iter_mut().for_each(|x| *x /= total);
    }
}

// ------------------------------------------------------------------ adaptive asset allocation

fn aaa_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "adaptive_asset_allocation",
            name: "Adaptive Asset Allocation (momentum picks, minimum-variance weights)",
            citation: "Butler, Philbrick, Gordillo & Varadi (2012), Adaptive Asset Allocation: A Primer, SSRN 2328254; Keller & Butler (2014), A Century of Generalized Momentum, SSRN 2493465; Clarke, de Silva & Thorley (2011), Minimum-Variance Portfolio Composition, JPM 37(2)",
            description: "At each month end rank every symbol by its `lookback`-bar return over cash and keep the `top_k` best (with `abs_filter` = 1 a pick must beat cash; its slot then stays in cash). The picks get long-only minimum-variance weights from their `cov_window`-bar daily covariance, correlations shrunk 10% toward zero, so the basket leans on whatever moved least together lately. With `target_vol` > 0 the basket is scaled to that realised vol (capped at 100% of equity, no margin); on plain ETFs the minimum-variance basket usually runs at 6-10% vol, so a high target needs leveraged funds as symbols, which then carry their daily-reset decay and can gap 3x an index's fall. Trades when some weight moves by more than `band`. Published tests found it beat 1/N on risk-adjusted terms but give up return in long bull markets; momentum picks can all fall together in a crash month before the next rebalance.",
        },
        vec![
            p("lookback", "Momentum lookback (bars)", 126.0, 21.0, 252.0),
            p("top_k", "Assets held", 5.0, 1.0, 10.0),
            p("cov_window", "Covariance window (bars)", 60.0, 20.0, 252.0),
            p("abs_filter", "Picks must beat cash (1 = yes)", 1.0, 0.0, 1.0),
            p("target_vol", "Basket vol target (0 = off)", 0.0, 0.0, 0.6),
            p("band", "Rebalance band", 0.03, 0.0, 0.3),
        ],
        &["SPY", "IWM", "EFA", "EEM", "VNQ", "IEF", "TLT", "GLD", "DBC"],
        (2, 20),
    )
}

struct AdaptiveAllocation(Params);
impl Strategy for AdaptiveAllocation {
    fn info(&self) -> StrategyInfo {
        aaa_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let lb = p.get("lookback") as usize;
        let cw = p.get("cov_window") as usize;
        let k = (p.get("top_k") as usize).clamp(1, syms.len());
        let rate = ctx.rate();
        let need = lb.max(cw) + 1;
        let scored: Vec<(usize, f64)> = syms
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let c = ctx.bars(s).close;
                (c.len() > need).then(|| excess(c, lb, rate).map(|x| (i, x)))?
            })
            .collect();
        if scored.len() < k {
            return;
        }
        let mut picks = top(scored.clone(), k);
        if p.get("abs_filter") >= 0.5 {
            picks.retain(|i| scored.iter().any(|x| x.0 == *i && x.1 > 0.0));
        }
        let mut w = vec![0.0; syms.len()];
        if !picks.is_empty() {
            let series: Option<Vec<Vec<f64>>> = picks
                .iter()
                .map(|&i| tail_rets(ctx.bars(&syms[i]).close, cw))
                .collect();
            let Some(series) = series else { return };
            let cov = covariance(&series, 0.1);
            let mv = min_var(&cov);
            let invest = picks.len() as f64 / k as f64;
            let tv = p.get("target_vol");
            let scale = if tv > 0.0 {
                let v = (quad(&cov, &mv).max(0.0)).sqrt() * SQRT_252;
                if v > 1e-9 {
                    tv / v
                } else {
                    1.0
                }
            } else {
                1.0
            };
            for (j, &i) in picks.iter().enumerate() {
                w[i] = mv[j] * invest * scale;
            }
            cap_total(&mut w);
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ Treasury carry

/// Curve points the rule reads: (maturity in years, index), yields in percent.
const CURVE: [(f64, &str); 4] = [
    (0.25, "^IRX"),
    (5.0, "^FVX"),
    (10.0, "^TNX"),
    (30.0, "^TYX"),
];

/// The yield curve from the index prints at this bar (decimal yields), sorted by maturity.
/// A print outside -5%..30% is treated as missing. `None` without both `^IRX` and `^TNX`.
fn curve_now(ctx: &BarContext) -> Option<Vec<(f64, f64)>> {
    let pts: Vec<(f64, f64)> = CURVE
        .iter()
        .filter_map(|(m, s)| {
            ctx.aux(s)
                .filter(|y| (-5.0..30.0).contains(y))
                .map(|y| (*m, y / 100.0))
        })
        .collect();
    let has = |m: f64| pts.iter().any(|x| (x.0 - m).abs() < 1e-9);
    (has(0.25) && has(10.0)).then_some(pts)
}

/// Yield at maturity `m` by linear interpolation between curve points, flat beyond the ends.
pub(crate) fn yield_at(curve: &[(f64, f64)], m: f64) -> f64 {
    let (first, last) = (curve[0], curve[curve.len() - 1]);
    if m <= first.0 {
        return first.1;
    }
    if m >= last.0 {
        return last.1;
    }
    for w in curve.windows(2) {
        let ((m0, y0), (m1, y1)) = (w[0], w[1]);
        if m <= m1 {
            return y0 + (y1 - y0) * (m - m0) / (m1 - m0);
        }
    }
    last.1
}

/// Modified duration (years) of a par bond paying semi-annual coupons at yield `y`.
pub(crate) fn par_duration(m: f64, y: f64) -> f64 {
    if y.abs() < 1e-6 {
        return m;
    }
    ((1.0 - (1.0 + y / 2.0).powf(-2.0 * m)) / y).max(1e-3)
}

/// Expected one-year excess return per unit of duration for a constant-maturity fund at
/// maturity `m`: (yield - bill rate + roll-down) / duration, where the roll-down is the price
/// gain of sliding one year down the curve (duration x yield drop), as in Koijen et al.
pub(crate) fn carry_per_duration(curve: &[(f64, f64)], m: f64) -> f64 {
    let rf = curve[0].1;
    let y = yield_at(curve, m);
    let d = par_duration(m, y);
    let h = (m - curve[0].0).clamp(1e-6, 1.0);
    let roll = d * (y - yield_at(curve, m - h)) / h;
    (y - rf + roll) / d
}

fn carry_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "treasury_carry",
                name: "Treasury carry rotation (yield plus roll-down per unit of duration)",
                citation: "Koijen, Moskowitz, Pedersen & Vrugt (2018), Carry, JFE 127(2); Ilmanen (1995), Time-Varying Expected Returns in International Bond Markets, JF 50(2); Fama & Bliss (1987), The Information in Long-Maturity Forward Rates, AER 77(4); Asness, Moskowitz & Pedersen (2013), JF 68(3)",
                description: "Symbols: up to three Treasury funds from short to long (SHY, IEF, TLT by default), whose average maturities in years are `mat_1`, `mat_2`, `mat_3`. At each month end the yield curve is read from ^IRX (3 months), ^FVX (5 years), ^TNX (10 years) and ^TYX (30 years), linear between the points supplied and flat beyond them. Each fund's carry is its yield minus the bill rate plus the roll-down from sliding one year down the curve, divided by its duration (par-bond modified duration at that yield). Hold the `top_n` funds with the most carry per duration above `min_carry` % points, 1 / `top_n` each; with `mom` > 0 a fund must also beat cash over `mom` bars. Everything goes to cash (T-bill rate) when 10y minus 3m is below `inv_floor` % points (an inverted curve), when no fund qualifies, or when ^IRX or ^TNX is missing. With `target_vol` > 0 each holding is cut to min(1, target / its 63-bar vol). With only ^IRX and ^TNX the curve is a straight line out to 10 years and flat after, so the ranking is crude: supply ^FVX and ^TYX. Carry is a slow, small premium (Treasury carry Sharpe about 0.3-0.5 in published tests, weaker after 2013); a steep curve can still be followed by a rate shock that a month-end rule meets fully invested, and on leveraged bond funds it inherits their 3x drawdowns.",
            },
            vec![
                p("mat_1", "Maturity of fund 1 (years)", 2.0, 0.5, 30.0),
                p("mat_2", "Maturity of fund 2 (years)", 8.0, 0.5, 30.0),
                p("mat_3", "Maturity of fund 3 (years)", 25.0, 0.5, 30.0),
                p("top_n", "Funds held", 1.0, 1.0, 3.0),
                p("min_carry", "Carry per duration floor (% points)", 0.0, -1.0, 2.0),
                p("inv_floor", "Cash when 10y - 3m is below (% points)", 0.0, -2.0, 2.0),
                p("mom", "Momentum gate (bars, 0 = off)", 0.0, 0.0, 252.0),
                p("target_vol", "Per-fund vol target (0 = off)", 0.0, 0.0, 0.6),
                p("band", "Rebalance band", 0.05, 0.0, 0.5),
            ],
            &["SHY", "IEF", "TLT"],
            (1, 3),
        ),
        &["^TNX", "^FVX", "^TYX"],
    )
}

struct TreasuryCarry(Params);
impl Strategy for TreasuryCarry {
    fn info(&self) -> StrategyInfo {
        carry_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let n = syms.len().min(3);
        let mut w = vec![0.0; syms.len()];
        if let Some(curve) = curve_now(ctx) {
            let slope = yield_at(&curve, 10.0) - curve[0].1;
            if slope * 100.0 >= p.get("inv_floor") {
                let mats = [p.get("mat_1"), p.get("mat_2"), p.get("mat_3")];
                let mom = p.get("mom") as usize;
                let rate = ctx.rate();
                let floor = p.get("min_carry") / 100.0;
                let scored: Vec<(usize, f64)> = (0..n)
                    .filter_map(|i| {
                        let s = carry_per_duration(&curve, mats[i]);
                        let c = ctx.bars(&syms[i]).close;
                        let trend_ok = mom == 0 || excess(c, mom, rate).is_some_and(|x| x > 0.0);
                        (s > floor && trend_ok).then_some((i, s))
                    })
                    .collect();
                let k = (p.get("top_n") as usize).clamp(1, n.max(1));
                let tv = p.get("target_vol");
                for i in top(scored, k) {
                    let scale = if tv > 0.0 {
                        ann_vol(ctx.bars(&syms[i]).close, 63)
                            .map_or(0.0, |v| (tv / v.max(1e-9)).min(1.0))
                    } else {
                        1.0
                    };
                    w[i] = scale / k as f64;
                }
            }
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ century of trend, levered

/// The Hurst, Ooi and Pedersen trend lookbacks (1, 3 and 12 months).
const HOP_LOOKBACKS: [usize; 3] = [21, 63, 252];

fn century_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_century_trend",
            name: "Century-of-trend multi-asset momentum through leveraged funds (high vol target)",
            citation: "Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Harvey, Hoyle, Korgaonkar, Rattray, Sargaison & Van Hemert (2018), The Impact of Volatility Targeting, JPM 45(1); Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols with `paired` = 1 (an even count): the first half are the unlevered asset classes the signal reads (SPY, EFA, TLT, GLD by default), the second half the leveraged funds traded for them, in the same order (UPRO, EFO, TMF, UGL); with `paired` = 0 every symbol is both. Every `every` bars each asset's signal is the share of its 1-, 3- and 12-month returns (21, 63, 252 bars) that beat cash, as in Hurst, Ooi and Pedersen, long only (a downtrend is cash, not a short). Each traded fund's risk weight is 1 / its `vol_window`-bar realised vol; one leverage factor scales the book with every sleeve on so that its realised vol, correlations included, is `target_vol` (25-40% is the intended range, 2.5-4x a managed-futures fund), and each sleeve then holds its signal's share of that weight, capped at `max_w`, with the total capped at 100% of equity (no margin). When trends fade the book shrinks toward cash rather than being levered back up to the target. Trades when some weight moves by more than `band`. Expect drawdowns of 30-50%: trend reacts after a month or more, a 3x fund can lose 20-30% in a day or two before the next check, and leveraged funds decay in choppy markets.",
        },
        vec![
            p("target_vol", "Portfolio vol target (annual)", 0.3, 0.05, 0.6),
            p("vol_window", "Vol window (bars)", 63.0, 21.0, 252.0),
            p("max_w", "Most in one fund", 0.6, 0.1, 1.0),
            p("paired", "First half signals, second half traded (1 = yes)", 1.0, 0.0, 1.0),
            p("every", "Rebalance every (bars)", 5.0, 1.0, 21.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.3),
        ],
        &["SPY", "EFA", "TLT", "GLD", "UPRO", "EFO", "TMF", "UGL"],
        (1, 20),
    )
}

/// The trend signal (0, 1/3, 2/3 or 1), or `None` without 12 months of history.
fn hop_signal(c: &[f64], rate: f64) -> Option<f64> {
    let mut up = 0;
    for l in HOP_LOOKBACKS {
        up += usize::from(excess(c, l, rate)? > 0.0);
    }
    Some(up as f64 / HOP_LOOKBACKS.len() as f64)
}

struct CenturyTrend(Params);
impl Strategy for CenturyTrend {
    fn info(&self) -> StrategyInfo {
        century_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let every = (p.get("every") as usize).max(1);
        if !(ctx.first || ctx.i.is_multiple_of(every)) {
            return;
        }
        let syms = ctx.symbols();
        let paired = p.get("paired") >= 0.5 && syms.len() >= 2 && syms.len().is_multiple_of(2);
        let n = if paired { syms.len() / 2 } else { syms.len() };
        let off = if paired { n } else { 0 };
        let vw = p.get("vol_window") as usize;
        let rate = ctx.rate();
        let traded: Vec<&str> = (0..n).map(|j| syms[j + off].as_str()).collect();
        // Risk weights (1 / vol) of every sleeve, and the trend signal of each.
        let inv: Vec<f64> = traded
            .iter()
            .map(|t| match ann_vol(ctx.bars(t).close, vw) {
                Some(v) if v > 1e-9 => 1.0 / v,
                _ => 0.0,
            })
            .collect();
        let sig: Vec<f64> = (0..n)
            .map(|j| hop_signal(ctx.bars(&syms[j]).close, rate).unwrap_or(0.0))
            .collect();
        // The leverage that puts the fully invested risk-weighted book at the target; each
        // sleeve then gets its signal's share, so weak or absent trends leave the rest in cash
        // instead of being levered up to the target on their own.
        let mut tw: Vec<f64> = match book_vol(ctx, &traded, &inv, vw) {
            Some(v) if v > 1e-12 => {
                let (cap, lev) = (p.get("max_w"), p.get("target_vol") / v);
                inv.iter()
                    .zip(&sig)
                    .map(|(x, s)| (x * s * lev).min(cap))
                    .collect()
            }
            _ => vec![0.0; n],
        };
        cap_total(&mut tw);
        let mut w = vec![0.0; syms.len()];
        w[off..off + n].copy_from_slice(&tw);
        apply(ctx, syms, &w, p.get("band"));
    }
}
