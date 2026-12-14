//! Round six (S89-S98): diversifiers. Studies of the catalog's best blends found them leaning on
//! tech and semiconductors, so these rules trade the other asset classes: Treasury duration,
//! gold and commodities, international and emerging markets, defensive sectors, value and
//! dividend funds, credit and the yield curve, and covered calls on non-tech ETFs. Long only,
//! no margin, no puts in any form; the one option rule writes calls only against shares it
//! holds. Signals use bars up to the current close and fill at the next open, like the rest of
//! the catalog.

use super::equity::rebalance_due;
use super::riskmanaged::{above_sma, ann_vol, call, ret, MIN_CALL_SPOT, SQRT_252};
use super::{equity_info, make_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{ema_series, sma, stdev_sample};
use crate::types::{StrategyCategory, StrategyInfo};
use bm_core::OptionRight::Call;

macro_rules! def {
    ($info:ident, $ty:ident) => {
        Def {
            info: $info,
            build: |p| Box::new($ty(p)),
        }
    };
}

pub(crate) fn defs() -> Vec<Def> {
    vec![
        def!(bond_trend_info, BondTrend),
        def!(gold_commodity_info, GoldCommodityTrend),
        def!(div_dual_info, DiversifiedDualMomentum),
        def!(defensive_sector_info, DefensiveSectors),
        def!(intl_em_info, IntlEmMomentum),
        def!(managed_futures_info, ManagedFutures),
        def!(credit_curve_info, CreditCurveSwitch),
        def!(value_dividend_info, ValueDividendTrend),
        def!(nontech_cc_info, NontechCoveredCalls),
        def!(vaa_info, VaaBreadth),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Return over the last `n` bars minus the cash yield over the same span.
fn excess(c: &[f64], n: usize, rate: f64) -> Option<f64> {
    Some(ret(c, n)? - rate * n as f64 / 252.0)
}

/// Keller and Keuning's 13612W momentum: 12 x the 1-month return + 4 x 3-month + 2 x 6-month
/// + the 12-month return (21, 63, 126 and 252 bars), weighted toward the recent months.
fn score_13612w(c: &[f64]) -> Option<f64> {
    Some(12.0 * ret(c, 21)? + 4.0 * ret(c, 63)? + 2.0 * ret(c, 126)? + ret(c, 252)?)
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

/// Annualised vol of the daily returns of a portfolio holding `w[k]` of `syms[k]`, over the
/// last `n` bars (correlations included).
fn weighted_vol(ctx: &BarContext, syms: &[String], w: &[f64], n: usize) -> Option<f64> {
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

/// Last value of an `n`-bar EMA run over the last `4 n` closes (bounded work per bar).
fn ema_last(c: &[f64], n: usize) -> Option<f64> {
    (n > 0 && c.len() >= 2 * n)
        .then(|| ema_series(&c[c.len().saturating_sub(4 * n)..], n))
        .and_then(|v| v.last().copied())
}

// ------------------------------------------------------------------ S89

fn bond_trend_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "bond_trend_rotation",
            name: "Treasury duration rotation by momentum",
            citation: "Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, JF 68(3); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Ilmanen (2011), Expected Returns, Wiley",
            description: "Symbols: Treasury funds from long to short duration (TLT, IEF, SHY by default). At each month end score every fund by the average of its `l_short`-bar and `l_long`-bar returns over cash and hold the `top_n` best, 1 / `top_n` each. With `abs` = 1 a fund must beat cash to be held; an empty slot goes to the last (shortest) fund if it beats cash, else stays in cash. Long bonds are held while rates fall and dropped for short ones when they rise, which is when long duration loses most.",
        },
        vec![
            p("l_short", "Short lookback (bars)", 63.0, 5.0, 252.0),
            p("l_long", "Long lookback (bars)", 126.0, 21.0, 504.0),
            p("top_n", "Funds held", 1.0, 1.0, 5.0),
            p("abs", "Must beat cash (1 = yes)", 1.0, 0.0, 1.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["TLT", "IEF", "SHY"],
        (2, 8),
    )
}

struct BondTrend(Params);
impl Strategy for BondTrend {
    fn info(&self) -> StrategyInfo {
        bond_trend_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let rate = ctx.rate();
        let (ls, ll) = (p.get("l_short") as usize, p.get("l_long") as usize);
        let scores: Vec<Option<f64>> = syms
            .iter()
            .map(|s| {
                let c = ctx.bars(s).close;
                Some((excess(c, ls, rate)? + excess(c, ll, rate)?) / 2.0)
            })
            .collect();
        if scores.iter().all(Option::is_none) {
            return;
        }
        let need_cash = p.get("abs") >= 0.5;
        let k = (p.get("top_n") as usize).max(1);
        let picks = top(
            scores
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.filter(|v| !need_cash || *v > 0.0).map(|v| (i, v)))
                .collect(),
            k,
        );
        let mut w = vec![0.0; syms.len()];
        for &i in &picks {
            w[i] += 1.0 / k as f64;
        }
        let last = syms.len() - 1;
        if picks.len() < k && scores[last].is_some_and(|v| v > 0.0) {
            w[last] += (k - picks.len()) as f64 / k as f64;
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S90

fn gold_commodity_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "gold_commodity_trend",
            name: "Gold and commodity trend with vol sizing",
            citation: "Erb & Harvey (2006), The Strategic and Tactical Value of Commodity Futures, FAJ 62(2); Miffre & Rallis (2007), Momentum Strategies in Commodity Futures Markets, JBF 31(6); Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4)",
            description: "For each symbol (GLD and DBC by default): at month end it is held while its close is above the `trend`-bar SMA and, if `mom` > 0, its `mom`-bar return beats cash. Weight = 1 / number of symbols, times min(1, `target_vol` / its 63-bar realised vol) when `target_vol` > 0, the rest in cash. Between month ends a holding is sold as soon as it closes more than `stop_buffer` below its SMA. Real assets tend to trend and to move apart from stocks, but they also fall for years, so the filter matters more than the asset.",
        },
        vec![
            p("trend", "Trend SMA (bars)", 200.0, 20.0, 300.0),
            p("mom", "Momentum lookback (bars, 0 = off)", 126.0, 0.0, 504.0),
            p("target_vol", "Per-asset vol target (0 = equal weight)", 0.15, 0.0, 0.6),
            p("stop_buffer", "Daily exit below SMA by", 0.02, 0.0, 0.2),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["GLD", "DBC"],
        (1, 8),
    )
}

struct GoldCommodityTrend(Params);
impl Strategy for GoldCommodityTrend {
    fn info(&self) -> StrategyInfo {
        gold_commodity_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let syms = ctx.symbols();
        let trend_n = p.get("trend") as usize;
        if !rebalance_due(ctx) {
            let buf = p.get("stop_buffer");
            for s in syms {
                let c = ctx.bars(s).close;
                let broke = sma(c, trend_n).is_some_and(|m| c[c.len() - 1] < m * (1.0 - buf));
                if broke && ctx.shares(s) > 0.0 {
                    ctx.set_weight(s, 0.0);
                }
            }
            return;
        }
        let (mom, tv) = (p.get("mom") as usize, p.get("target_vol"));
        let rate = ctx.rate();
        let slot = 1.0 / syms.len().max(1) as f64;
        let w: Vec<f64> = syms
            .iter()
            .map(|s| {
                let c = ctx.bars(s).close;
                let on = c.len() > trend_n
                    && above_sma(c, trend_n)
                    && (mom == 0 || excess(c, mom, rate).is_some_and(|r| r > 0.0));
                let scale = if tv > 0.0 {
                    ann_vol(c, 63).map_or(0.0, |v| (tv / v.max(1e-9)).min(1.0))
                } else {
                    1.0
                };
                if on {
                    slot * scale
                } else {
                    0.0
                }
            })
            .collect();
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S91

fn div_dual_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "diversified_dual_momentum",
            name: "Multi-asset dual momentum without tech-heavy funds",
            citation: "Antonacci (2014), Dual Momentum Investing, McGraw-Hill; Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, JF 68(3); Faber (2007), J. Wealth Management 9(4)",
            description: "Symbols: risk assets, then one safe asset last. Default: US value (VTV), US small caps (IWM), developed and emerging markets (EFA, EEM), REITs (VNQ), gold (GLD), commodities (DBC), then IEF; no QQQ, XLK or semiconductor fund. At each month end rank the risk assets by the return from `lookback` bars ago to `skip` bars ago (relative momentum) and hold the `top_n` best whose return beats cash over the same span (absolute momentum), 1 / `top_n` each. Each empty slot goes to the safe asset if its `lookback` return beats cash, else stays in cash.",
        },
        vec![
            p("lookback", "Lookback (bars)", 252.0, 21.0, 504.0),
            p("skip", "Skip recent bars", 0.0, 0.0, 63.0),
            p("top_n", "Risk assets held", 2.0, 1.0, 8.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["VTV", "IWM", "EFA", "EEM", "VNQ", "GLD", "DBC", "IEF"],
        (2, 20),
    )
}

struct DiversifiedDualMomentum(Params);
impl Strategy for DiversifiedDualMomentum {
    fn info(&self) -> StrategyInfo {
        div_dual_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let rate = ctx.rate();
        let (l, skip) = (p.get("lookback") as usize, p.get("skip") as usize);
        let k = (p.get("top_n") as usize).max(1);
        let last = syms.len() - 1;
        let scored: Vec<(usize, f64)> = syms[..last]
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let c = ctx.bars(s).close;
                let n = c.len();
                (n > l && l > skip)
                    .then(|| {
                        c[n - 1 - skip] / c[n - 1 - l] - 1.0 - rate * (l - skip) as f64 / 252.0
                    })
                    .map(|r| (i, r))
            })
            .collect();
        if scored.is_empty() {
            return;
        }
        let picks = top(scored.into_iter().filter(|x| x.1 > 0.0).collect(), k);
        let mut w = vec![0.0; syms.len()];
        for &i in &picks {
            w[i] = 1.0 / k as f64;
        }
        let safe_ok = excess(ctx.bars(&syms[last]).close, l, rate).is_some_and(|r| r > 0.0);
        if picks.len() < k && safe_ok {
            w[last] = (k - picks.len()) as f64 / k as f64;
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S92

fn defensive_sector_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "defensive_sector_rotation",
            name: "Defensive sector rotation by risk-adjusted momentum",
            citation: "Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, JF 54(4); Baker, Bradley & Wurgler (2011), Benchmarks as Limits to Arbitrage: Understanding the Low-Volatility Anomaly, FAJ 67(1); Barroso & Santa-Clara (2015), Momentum Has Its Moments, JFE 116(1)",
            description: "Symbols: utilities, staples, health care, energy and financials (XLU, XLP, XLV, XLE, XLF); technology and discretionary are left out. At each month end score each sector by its `lookback`-bar return over cash divided by its realised vol over the same span (a Sharpe-style momentum, which favours steady gainers over volatile ones) and hold the `top_n` best, 1 / `top_n` each, if the excess return is positive and the close is above its `trend`-bar SMA (0 = off). Unfilled slots stay in cash.",
        },
        vec![
            p("lookback", "Lookback (bars)", 126.0, 21.0, 504.0),
            p("top_n", "Sectors held", 2.0, 1.0, 5.0),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["XLU", "XLP", "XLV", "XLE", "XLF"],
        (2, 20),
    )
}

struct DefensiveSectors(Params);
impl Strategy for DefensiveSectors {
    fn info(&self) -> StrategyInfo {
        defensive_sector_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let rate = ctx.rate();
        let (l, trend_n) = (p.get("lookback") as usize, p.get("trend") as usize);
        let k = (p.get("top_n") as usize).max(1);
        let mut ready = false;
        let scored: Vec<(usize, f64)> = syms
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let c = ctx.bars(s).close;
                let (x, v) = (excess(c, l, rate)?, ann_vol(c, l)?);
                ready = true;
                (x > 0.0 && v > 1e-9 && c.len() > trend_n && above_sma(c, trend_n))
                    .then_some((i, x / v))
            })
            .collect();
        if !ready {
            return;
        }
        let mut w = vec![0.0; syms.len()];
        for i in top(scored, k) {
            w[i] = 1.0 / k as f64;
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S93

fn intl_em_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "intl_em_momentum",
            name: "International and emerging-market momentum with a vol target",
            citation: "Rouwenhorst (1998), International Momentum Strategies, JF 53(1); Keller & Keuning (2016), Protective Asset Allocation (PAA), SSRN working paper; Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4)",
            description: "Symbols: non-US equity funds, then a bond fund last (EFA, EEM, VWO, EWA, EWC, then IEF by default). At each month end score each fund by 13612W momentum (12 x 1-month + 4 x 3-month + 2 x 6-month + 12-month return) and hold the `top_n` best with a positive score that close above their `trend`-bar SMA (0 = off). Their equal-weight basket is scaled by min(1, `target_vol` / its realised vol over `vol_window` bars) (`target_vol` 0 = off), split over `top_n` slots; each empty slot goes to the bond fund if its own score is positive.",
        },
        vec![
            p("top_n", "Funds held", 2.0, 1.0, 5.0),
            p("target_vol", "Basket vol target (0 = off)", 0.15, 0.0, 0.5),
            p("vol_window", "Vol window (bars)", 63.0, 21.0, 252.0),
            p("trend", "Trend SMA (0 = off)", 0.0, 0.0, 300.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["EFA", "EEM", "VWO", "EWA", "EWC", "IEF"],
        (2, 20),
    )
}

struct IntlEmMomentum(Params);
impl Strategy for IntlEmMomentum {
    fn info(&self) -> StrategyInfo {
        intl_em_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let last = syms.len() - 1;
        let trend_n = p.get("trend") as usize;
        let k = (p.get("top_n") as usize).max(1);
        let mut ready = false;
        let scored: Vec<(usize, f64)> = syms[..last]
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let c = ctx.bars(s).close;
                let sc = score_13612w(c)?;
                ready = true;
                (sc > 0.0 && c.len() > trend_n && above_sma(c, trend_n)).then_some((i, sc))
            })
            .collect();
        if !ready {
            return;
        }
        let picks = top(scored, k);
        let mut w = vec![0.0; syms.len()];
        for &i in &picks {
            w[i] = 1.0 / picks.len() as f64;
        }
        let tv = p.get("target_vol");
        let scale = if tv > 0.0 && !picks.is_empty() {
            weighted_vol(ctx, syms, &w, p.get("vol_window") as usize)
                .map_or(0.0, |v| (tv / v.max(1e-9)).min(1.0))
        } else {
            1.0
        };
        for &i in &picks {
            w[i] = scale / k as f64;
        }
        if picks.len() < k && score_13612w(ctx.bars(&syms[last]).close).is_some_and(|s| s > 0.0) {
            w[last] = (k - picks.len()) as f64 / k as f64;
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S94

fn managed_futures_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "managed_futures_trend",
            name: "Managed-futures-style trend across asset classes",
            citation: "Hurst, Ooi & Pedersen (2013), Demystifying Managed Futures, J. Investment Management 11(3); Baz, Granger, Harvey, Le Roux & Rattray (2015), Dissecting Investment Strategies in the Cross Section and Time Series, SSRN working paper; Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1)",
            description: "Long-only trend on asset-class ETFs (small caps, developed and emerging markets, long and medium Treasuries, gold, commodities, REITs by default). Every `every` bars each asset's signal is the share of three EMA crossovers that point up (`fast`/3x`fast`, 2x`fast`/6x`fast`, 4x`fast`/12x`fast`), and its raw weight is signal / realised vol over `vol_window` bars. The whole book is then scaled so the portfolio's own realised vol, correlations included, is `target_vol`, and cut back if it would hold more than `max_gross` of equity (no leverage). Trades when some weight moves by more than `band`.",
        },
        vec![
            p("fast", "Fastest EMA (bars)", 8.0, 2.0, 32.0),
            p("target_vol", "Portfolio vol target (annual)", 0.1, 0.03, 0.4),
            p("vol_window", "Vol window (bars)", 63.0, 21.0, 252.0),
            p("max_gross", "Most of equity invested", 1.0, 0.1, 1.0),
            p("every", "Rebalance every (bars)", 5.0, 1.0, 21.0),
            p("band", "Rebalance band", 0.02, 0.0, 0.3),
        ],
        &["IWM", "EFA", "EEM", "TLT", "IEF", "GLD", "DBC", "VNQ"],
        (1, 20),
    )
}

struct ManagedFutures(Params);
impl Strategy for ManagedFutures {
    fn info(&self) -> StrategyInfo {
        managed_futures_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let every = (p.get("every") as usize).max(1);
        if !(ctx.first || ctx.i.is_multiple_of(every)) {
            return;
        }
        let syms = ctx.symbols();
        let f = (p.get("fast") as usize).max(1);
        let vw = p.get("vol_window") as usize;
        let pairs = [(f, 3 * f), (2 * f, 6 * f), (4 * f, 12 * f)];
        let raw: Vec<f64> = syms
            .iter()
            .map(|s| {
                let c = ctx.bars(s).close;
                let mut up = 0;
                for (a, b) in pairs {
                    let (Some(x), Some(y)) = (ema_last(c, a), ema_last(c, b)) else {
                        return 0.0;
                    };
                    up += usize::from(x > y);
                }
                match ann_vol(c, vw) {
                    Some(v) if v > 1e-9 => up as f64 / 3.0 / v,
                    _ => 0.0,
                }
            })
            .collect();
        let w: Vec<f64> = match weighted_vol(ctx, syms, &raw, vw) {
            Some(v) if v > 1e-12 => {
                let mut w: Vec<f64> = raw.iter().map(|x| x * p.get("target_vol") / v).collect();
                let total: f64 = w.iter().sum();
                let cap = p.get("max_gross");
                if total > cap {
                    w.iter_mut().for_each(|x| *x *= cap / total);
                }
                w
            }
            _ => vec![0.0; syms.len()],
        };
        apply(ctx, syms, &w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S95

fn credit_curve_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "credit_curve_switch",
                name: "Credit- and yield-curve-timed equity/bond switch",
                citation: "Gilchrist & Zakrajsek (2012), Credit Spreads and Business Cycle Fluctuations, AER 102(4); Estrella & Mishkin (1998), Predicting U.S. Recessions: Financial Variables as Leading Indicators, REStat 80(1); Faber (2007), J. Wealth Management 9(4)",
                description: "Symbols: (risk asset, safe asset, credit fund), VTV, IEF and HYG by default. Three daily votes: credit (the credit fund over the safe fund, HYG / IEF, above its `credit_sma`-bar average: credit investors taking risk), trend (the risk asset above its `trend`-bar SMA, 0 = always on) and curve (^TNX - ^IRX above `curve_min` percentage points; counted as on when either series is not supplied). With at least `need` votes hold the risk asset, else the safe asset, or cash if `safe_trend` > 0 and the safe asset is below its `safe_trend`-bar SMA. The credit fund is only a signal and is never bought. Trades only when the holding changes.",
            },
            vec![
                p("credit_sma", "Credit average (bars)", 50.0, 5.0, 252.0),
                p("trend", "Risk asset SMA (0 = off)", 200.0, 0.0, 300.0),
                p("curve_min", "Curve floor (10y - 3m, % points)", 0.0, -3.0, 3.0),
                p("need", "Votes needed for risk", 2.0, 1.0, 3.0),
                p("safe_trend", "Safe asset SMA (0 = always hold it)", 0.0, 0.0, 300.0),
            ],
            &["VTV", "IEF", "HYG"],
            (3, 3),
        ),
        &["^TNX"],
    )
}

struct CreditCurveSwitch(Params);
impl Strategy for CreditCurveSwitch {
    fn info(&self) -> StrategyInfo {
        credit_curve_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let syms = ctx.symbols();
        let (risk, safe, credit) = (&syms[0], &syms[1], &syms[2]);
        let (cr, sf, rk) = (
            ctx.bars(credit).close,
            ctx.bars(safe).close,
            ctx.bars(risk).close,
        );
        let n = (p.get("credit_sma") as usize).max(1);
        let trend_n = p.get("trend") as usize;
        if cr.len() < n || rk.len() <= trend_n {
            return;
        }
        let ratio: Vec<f64> = (cr.len() - n..cr.len()).map(|k| cr[k] / sf[k]).collect();
        let credit_on = ratio[n - 1] > ratio.iter().sum::<f64>() / n as f64;
        let trend_on = above_sma(rk, trend_n);
        let curve_on = match (ctx.aux("^TNX"), ctx.aux("^IRX")) {
            (Some(l), Some(s)) => l - s > p.get("curve_min"),
            _ => true,
        };
        let votes = [credit_on, trend_on, curve_on]
            .iter()
            .filter(|v| **v)
            .count();
        let risk_on = votes as f64 >= p.get("need");
        let st = p.get("safe_trend") as usize;
        let safe_on = !risk_on && (st == 0 || (sf.len() > st && above_sma(sf, st)));
        let w = [
            f64::from(u8::from(risk_on)),
            f64::from(u8::from(safe_on)),
            0.0,
        ];
        apply(ctx, syms, &w, 0.25);
    }
}

// ------------------------------------------------------------------ S96

fn value_dividend_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "value_dividend_trend",
            name: "Value and dividend ETF trend with a hysteresis band",
            citation: "Fama & French (1992), The Cross-Section of Expected Stock Returns, JF 47(2); Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, JF 68(3); Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4)",
            description: "Symbols: value and dividend funds (VTV, SCHD, DVY by default), which hold little technology. Each one is checked every bar: bought at 1 / number of symbols (or less if the others have grown past their share) when the close rises more than `buffer` above its `trend`-bar SMA and, if `mom` > 0, its `mom`-bar return beats cash; sold when the close falls more than `buffer` below the SMA. The band around the SMA cuts the whipsaw trades of a plain crossover. Holdings are trimmed back to equal weight at month ends when they drift by more than `band`.",
        },
        vec![
            p("trend", "Trend SMA (bars)", 200.0, 20.0, 300.0),
            p("buffer", "Band around the SMA", 0.01, 0.0, 0.1),
            p("mom", "Momentum lookback (bars, 0 = off)", 0.0, 0.0, 504.0),
            p("band", "Rebalance band", 0.1, 0.01, 0.5),
        ],
        &["VTV", "SCHD", "DVY"],
        (1, 10),
    )
}

struct ValueDividendTrend(Params);
impl Strategy for ValueDividendTrend {
    fn info(&self) -> StrategyInfo {
        value_dividend_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let syms = ctx.symbols();
        let slot = 1.0 / syms.len().max(1) as f64;
        let (trend_n, buf, mom) = (
            p.get("trend") as usize,
            p.get("buffer"),
            p.get("mom") as usize,
        );
        let rate = ctx.rate();
        // Per symbol: Some(true) = in, Some(false) = out, None = keep as is.
        let calls: Vec<Option<bool>> = syms
            .iter()
            .map(|s| {
                let c = ctx.bars(s).close;
                let m = sma(c, trend_n)?;
                let last = c[c.len() - 1];
                let held = ctx.shares(s) > 0.0;
                if held && last < m * (1.0 - buf) {
                    Some(false)
                } else if !held
                    && last > m * (1.0 + buf)
                    && (mom == 0 || excess(c, mom, rate).is_some_and(|r| r > 0.0))
                {
                    Some(true)
                } else {
                    None
                }
            })
            .collect();
        let stays: Vec<bool> = syms
            .iter()
            .zip(&calls)
            .map(|(s, a)| a.unwrap_or(ctx.shares(s) > 0.0))
            .collect();
        if rebalance_due(ctx) {
            let w: Vec<f64> = stays
                .iter()
                .map(|on| if *on { slot } else { 0.0 })
                .collect();
            apply(ctx, syms, &w, p.get("band"));
            return;
        }
        // Entries take at most what the holdings that stay leave free.
        let mut used: f64 = syms
            .iter()
            .zip(&calls)
            .filter(|(_, a)| a.is_none())
            .map(|(s, _)| ctx.weight(s))
            .sum();
        for (s, a) in syms.iter().zip(&calls) {
            match a {
                Some(false) => ctx.set_weight(s, 0.0),
                Some(true) => {
                    let w = slot.min(1.0 - used);
                    if w > 0.01 {
                        ctx.set_weight(s, w);
                        used += w;
                    }
                }
                None => {}
            }
        }
    }
}

// ------------------------------------------------------------------ S97

fn nontech_cc_info() -> StrategyInfo {
    make_info(
        Meta {
            id: "nontech_covered_calls",
            name: "Covered calls on a non-tech ETF basket",
            citation: "Whaley (2002), Return and Risk of CBOE Buy Write Monthly Index, J. Derivatives 10(2); Kapadia & Szado (2007), The Risk and Return Characteristics of the Buy-Write Strategy on the Russell 2000 Index, J. Alternative Investments 9(4); Israelov & Nielsen (2014), Covered Call Strategies: One Fact and Eight Myths, FAJ 70(6)",
            description: "Hold an equal-weight basket of non-tech ETFs (energy, financials and small caps: XLE, XLF, IWM by default), rebalanced at month ends when a weight drifts by more than `band`. On each fund write one `delta` call per 100 shares, `dte` days out; a call is bought back once it has kept `profit_take` of its credit or, if `close_dte` > 0, at `close_dte` days to expiry, and otherwise held to expiry and cash-settled. Calls on a fund are closed before its shares are trimmed, so every call stays covered. No calls below a $15 share price. Calls only, never puts. Synthetic option prices: a hypothesis.",
        },
        StrategyCategory::Options,
        vec![
            p("delta", "Call delta", 0.3, 0.1, 0.6),
            p("dte", "Days to expiry", 30.0, 7.0, 60.0),
            p("profit_take", "Close at fraction of credit kept", 0.7, 0.3, 1.0),
            p("close_dte", "Close at DTE (0 = hold to expiry)", 0.0, 0.0, 20.0),
            p("band", "Rebalance band", 0.1, 0.02, 0.5),
        ],
        &["XLE", "XLF", "IWM"],
        (1, 6),
    )
}

struct NontechCoveredCalls(Params);
impl Strategy for NontechCoveredCalls {
    fn info(&self) -> StrategyInfo {
        nontech_cc_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let tag = "ncc";
        let syms = ctx.symbols();
        let slot = 1.0 / syms.len().max(1) as f64;
        let combos: Vec<_> = ctx.combos().into_iter().filter(|c| c.tag == tag).collect();
        let band = p.get("band");
        let drift = syms.iter().any(|s| (ctx.weight(s) - slot).abs() > band);
        if ctx.first || (ctx.is_month_end() && drift) {
            for s in syms {
                if ctx.weight(s) > slot {
                    for cb in combos.iter().filter(|c| &c.underlying == s) {
                        ctx.close_combo(cb.id);
                    }
                }
                ctx.set_weight(s, slot);
            }
            return;
        }
        let dte = p.get("dte") as u32;
        for s in syms {
            let held = ctx.shares(s);
            let mut open = false;
            for cb in combos.iter().filter(|c| &c.underlying == s) {
                let kept = cb.pnl >= p.get("profit_take") * cb.entry_cash.max(1e-9);
                let late = p.get("close_dte") > 0.0 && cb.days_to_expiry <= p.get("close_dte");
                if cb.units * 100.0 > held + 1e-6 || kept || late {
                    ctx.close_combo(cb.id);
                } else {
                    open = true;
                }
            }
            if open || held < 100.0 || ctx.bars(s).last() < MIN_CALL_SPOT {
                continue;
            }
            let k = ctx.strike_for_delta(s, Call, p.get("delta"), dte);
            ctx.open_combo(OpenCombo {
                tag: tag.into(),
                underlying: s.clone(),
                legs: vec![call(k, -1.0)],
                dte,
                sizing: Sizing::CoveredShares,
            });
        }
    }
}

// ------------------------------------------------------------------ S98

fn vaa_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "vaa_breadth",
            name: "Breadth-momentum asset allocation (VAA style)",
            citation: "Keller & Keuning (2017), Breadth Momentum and Vigilant Asset Allocation (VAA): Winning More by Losing Less, SSRN working paper; Keller & Keuning (2018), Breadth Momentum and the Canary Universe: Defensive Asset Allocation (DAA), SSRN working paper",
            description: "Symbols: risk assets, then the last `n_cash` defensive funds (default: VTV, IWM, EFA, EEM, VNQ, GLD, DBC, TLT, then SHY and IEF). At each month end score everything by 13612W momentum (12 x 1-month + 4 x 3-month + 2 x 6-month + 12-month return). The share of equity moved to defence is min(1, bad / `breadth`), where bad is the number of risk assets with a score at or below zero: one weak market already cuts risk. The rest is split over the `top_n` best risk assets with a positive score (1 / `top_n` each, empty slots join the defence). The defence goes to the best defensive fund if its score is positive, else to cash.",
        },
        vec![
            p("top_n", "Risk assets held", 3.0, 1.0, 8.0),
            p("breadth", "Breadth parameter B", 2.0, 1.0, 8.0),
            p("n_cash", "Defensive funds at the end", 2.0, 1.0, 4.0),
            p("band", "Rebalance band", 0.05, 0.0, 0.5),
        ],
        &["VTV", "IWM", "EFA", "EEM", "VNQ", "GLD", "DBC", "TLT", "SHY", "IEF"],
        (3, 20),
    )
}

struct VaaBreadth(Params);
impl Strategy for VaaBreadth {
    fn info(&self) -> StrategyInfo {
        vaa_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let n_cash = (p.get("n_cash") as usize).clamp(1, syms.len() - 1);
        let split = syms.len() - n_cash;
        let scores: Vec<Option<f64>> = syms
            .iter()
            .map(|s| score_13612w(ctx.bars(s).close))
            .collect();
        let risk: Vec<(usize, f64)> = (0..split)
            .filter_map(|i| scores[i].map(|v| (i, v)))
            .collect();
        if risk.is_empty() {
            return;
        }
        let bad = risk.iter().filter(|x| x.1 <= 0.0).count();
        let k = (p.get("top_n") as usize).max(1);
        let mut defence = (bad as f64 / p.get("breadth").max(1.0)).min(1.0);
        let picks = top(risk.into_iter().filter(|x| x.1 > 0.0).collect(), k);
        let slot = (1.0 - defence) / k as f64;
        let mut w = vec![0.0; syms.len()];
        for &i in &picks {
            w[i] = slot;
        }
        defence += slot * (k - picks.len()) as f64;
        let best = top(
            (split..syms.len())
                .filter_map(|i| scores[i].filter(|v| *v > 0.0).map(|v| (i, v)))
                .collect(),
            1,
        );
        if let Some(&i) = best.first() {
            w[i] = defence;
        }
        apply(ctx, syms, &w, p.get("band"));
    }
}
