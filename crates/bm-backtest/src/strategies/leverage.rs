//! Round 28 (leverage): index leverage set by a published rule instead of an all-or-nothing
//! switch into a 3x fund. Each rule asks for a leverage multiple L and builds it from the index
//! itself plus its leveraged fund (a fund of multiple m held at (L - 1) / (m - 1) of the
//! capital, the index at the rest), so a 2x target holds half 1x and half 3x and pays the
//! daily-reset decay only on the leveraged half. Long only, no margin: weights never sum
//! above 1. Signals use closes up to the current bar and fill at the next open, like the rest
//! of the catalog.

use std::collections::VecDeque;

use super::equity::rebalance_due;
use super::riskmanaged::{ann_vol, SQRT_252};
use super::{equity_info, p, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{sma, stdev_sample};
use crate::types::StrategyInfo;

macro_rules! def {
    ($info:ident, $ty:ident) => {
        Def {
            info: $info,
            build: |p| Box::new($ty::new(p)),
        }
    };
}

pub(crate) fn defs() -> Vec<Def> {
    vec![
        def!(lrr_sma_leverage_info, LrrSmaLeverage),
        def!(kelly_vol_leverage_info, KellyVolLeverage),
        def!(lev_balanced_vol_target_info, LevBalancedVolTarget),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Bars behind the drawdown brake's running peak (about a year).
const PEAK_WINDOW: usize = 252;

/// `(index weight, fund weight)` that give `lev` x exposure out of `capital` with a fund of
/// multiple `mult`: the index alone up to 1x, then the fund takes over (L - 1) / (m - 1) of
/// the capital. `lev` is clamped to `[0, mult]`.
pub(crate) fn blend(lev: f64, mult: f64, capital: f64) -> (f64, f64) {
    let mult = mult.max(1.0 + 1e-9);
    let l = if lev.is_finite() {
        lev.clamp(0.0, mult)
    } else {
        0.0
    };
    if l <= 1.0 {
        (capital * l, 0.0)
    } else {
        let f = (l - 1.0) / (mult - 1.0);
        (capital * (1.0 - f), capital * f)
    }
}

/// Move `sym` to `w` when it is far enough from the current weight (always on a move to or
/// from zero).
fn retarget(ctx: &mut BarContext, sym: &str, w: f64, band: f64) {
    let cur = ctx.weight(sym);
    let held = ctx.shares(sym) > 0.0;
    if (w <= 0.0 && held) || (w > 0.0 && (!held || (w - cur).abs() > band)) {
        ctx.set_weight(sym, w);
    }
}

/// Daily simple returns of the last `n` bars of `c` (`None` without the history).
fn tail_returns(c: &[f64], n: usize) -> Option<Vec<f64>> {
    (n >= 2 && c.len() > n).then(|| {
        c[c.len() - n - 1..]
            .windows(2)
            .map(|w| w[1] / w[0] - 1.0)
            .collect()
    })
}

/// Running peak of the strategy's own equity over the last [`PEAK_WINDOW`] bars.
#[derive(Default)]
struct Peak(VecDeque<f64>);

impl Peak {
    /// Drawdown of `equity` below the trailing peak (0 at a new high).
    fn drawdown(&mut self, equity: f64) -> f64 {
        if !(equity.is_finite() && equity > 0.0) {
            return 0.0;
        }
        self.0.push_back(equity);
        if self.0.len() > PEAK_WINDOW {
            self.0.pop_front();
        }
        let peak = self.0.iter().copied().fold(equity, f64::max);
        1.0 - equity / peak
    }
}

// ------------------------------------------------------------------ round 28 leverage: LRR

fn lrr_sma_leverage_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lrr_sma_leverage",
            name: "Leverage rotation: 2x the index above its 200-day SMA, else bills",
            citation: "Gayed & Bilello (2016), Leverage for the Long Run: A Systematic Approach to Managing Risk and Magnifying Returns in Stocks, SSRN 2741701 (2016 Charles H. Dow Award); Cheng & Madhavan (2009), The Dynamics of Leveraged and Inverse ETFs, J. Investment Management 7(4)",
            description: "Symbols: (index, its leveraged fund of multiple `fund_mult`, optional defensive fund). While the index closes above its `sma`-bar SMA, hold `lev` x the index, built from the index plus the fund (2x out of SPY and a 3x fund is half each), rebalanced back to that mix at month ends; once it closes below the SMA by more than `band`, sell both and hold the defensive fund, or cash (bills) without one. It re-enters only on a close above the SMA by more than `band`. The paper found the 200-day rule cut the worst drawdowns of 2x and 3x S&P exposure since 1928, but a fast crash still lands at full leverage before the next close below the average (1987 fell 20% in a day): expect drawdowns well beyond the index's, and many small whipsaw losses in sideways years.",
        },
        vec![
            p("sma", "Index trend SMA (bars)", 200.0, 20.0, 300.0),
            p("lev", "Leverage while above the SMA (x index)", 2.0, 1.0, 5.0),
            p("band", "Hysteresis band around the SMA", 0.0, 0.0, 0.05),
            p("fund_mult", "Multiple of the leveraged fund", 3.0, 1.5, 5.0),
        ],
        &["SPY", "UPRO"],
        (2, 3),
    )
}

struct LrrSmaLeverage {
    p: Params,
    on: bool,
}
impl LrrSmaLeverage {
    fn new(p: Params) -> Self {
        Self { p, on: false }
    }
}
impl Strategy for LrrSmaLeverage {
    fn info(&self) -> StrategyInfo {
        lrr_sma_leverage_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let syms = ctx.symbols();
        let (idx, fund) = (&syms[0], &syms[1]);
        let safe = syms.get(2);
        let c = ctx.bars(idx).close;
        let Some(m) = sma(c, p.get("sma") as usize) else {
            return;
        };
        let (last, band) = (c[c.len() - 1], p.get("band"));
        let was = self.on;
        if !self.on && last > m * (1.0 + band) {
            self.on = true;
        } else if self.on && last < m * (1.0 - band) {
            self.on = false;
        }
        let changed = was != self.on || ctx.first;
        if !(changed || rebalance_due(ctx)) {
            return;
        }
        let (w_idx, w_fund) = if self.on {
            blend(p.get("lev"), p.get("fund_mult"), 1.0)
        } else {
            (0.0, 0.0)
        };
        let tol = if changed { 0.0 } else { 0.03 };
        retarget(ctx, idx, w_idx, tol);
        retarget(ctx, fund, w_fund, tol);
        if let Some(s) = safe {
            retarget(ctx, s, if self.on { 0.0 } else { 1.0 }, tol);
        }
    }
}

// ------------------------------------------------------------------ round 28 leverage: Kelly

fn kelly_vol_leverage_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "kelly_vol_leverage",
            name: "Fractional-Kelly leverage from a forecast Sharpe, variance-scaled, with a drawdown brake",
            citation: "Kelly (1956), A New Interpretation of Information Rate, Bell System Technical Journal 35(4); Thorp (2006), The Kelly Criterion in Blackjack, Sports Betting and the Stock Market, Handbook of Asset and Liability Management; Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1)",
            description: "Symbols: (index, its leveraged fund of multiple `fund_mult`). The growth-optimal (Kelly) leverage is (mu - r) / sigma^2, and a daily-reset fund's growth r + L(mu - r) - L^2 sigma^2 / 2 peaks there. The rule forecasts the excess return as `sharpe` x the index's `long_vol`-bar vol (a fixed Sharpe at normal vol, not a fitted return) and divides by the variance of the last `short_vol` bars, so leverage = `kelly_frac` x sharpe x long vol / short variance: Moreira and Muir's variance scaling, normalised so that half-Kelly at a 0.4 Sharpe and normal vol is about 1.25x. Capped at `max_lev` and built from the index plus the fund. With `trend` > 0 it holds cash while the index closes below that SMA. The brake: while the strategy's own equity is more than `dd_brake` below its one-year peak, leverage is capped at 1x. Trades when the leverage moves by more than `band`. The forecast Sharpe is an assumption, and over-betting it costs growth faster than under-betting it: full Kelly on a wrong forecast can lose most of the capital.",
        },
        vec![
            p("sharpe", "Forecast Sharpe at normal vol", 0.4, 0.05, 1.5),
            p("kelly_frac", "Fraction of Kelly", 0.5, 0.1, 1.0),
            p("short_vol", "Short vol window (bars)", 21.0, 10.0, 126.0),
            p("long_vol", "Long vol window (bars)", 252.0, 63.0, 1260.0),
            p("max_lev", "Leverage cap (x index)", 3.0, 0.5, 5.0),
            p("trend", "Index trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p(
                "dd_brake",
                "Cap at 1x below this drawdown (0 = off)",
                0.2,
                0.0,
                0.6,
            ),
            p("band", "Rebalance band (x index)", 0.25, 0.05, 1.0),
            p("fund_mult", "Multiple of the leveraged fund", 3.0, 1.5, 5.0),
        ],
        &["SPY", "UPRO"],
        (2, 2),
    )
}

struct KellyVolLeverage {
    p: Params,
    peak: Peak,
}
impl KellyVolLeverage {
    fn new(p: Params) -> Self {
        Self {
            p,
            peak: Peak::default(),
        }
    }
    /// Target leverage at this close (`None` without the history).
    fn leverage(&self, c: &[f64], dd: f64) -> Option<f64> {
        let p = &self.p;
        let long = ann_vol(c, p.get("long_vol") as usize)?;
        let short = ann_vol(c, p.get("short_vol") as usize)?;
        let trend = p.get("trend") as usize;
        if trend > 0 && !sma(c, trend).is_some_and(|m| c[c.len() - 1] > m) {
            return Some(0.0);
        }
        let mut l = if short > 1e-9 {
            p.get("kelly_frac") * p.get("sharpe") * long / (short * short)
        } else {
            p.get("max_lev")
        };
        l = l.min(p.get("max_lev")).min(p.get("fund_mult"));
        let brake = p.get("dd_brake");
        if brake > 0.0 && dd > brake {
            l = l.min(1.0);
        }
        Some(l.max(0.0))
    }
}
impl Strategy for KellyVolLeverage {
    fn info(&self) -> StrategyInfo {
        kelly_vol_leverage_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let dd = self.peak.drawdown(ctx.equity());
        let (idx, fund) = (ctx.sym(0), ctx.sym(1));
        let Some(l) = self.leverage(ctx.bars(idx).close, dd) else {
            return;
        };
        let mult = self.p.get("fund_mult");
        let now = ctx.weight(idx) + mult * ctx.weight(fund);
        let held = ctx.shares(idx) > 0.0 || ctx.shares(fund) > 0.0;
        let to_zero = l <= 0.0 && held;
        let from_zero = l > 0.0 && !held;
        if !(to_zero || from_zero || (l - now).abs() > self.p.get("band")) {
            return;
        }
        let (w_idx, w_fund) = blend(l, mult, 1.0);
        retarget(ctx, idx, w_idx, 0.0);
        retarget(ctx, fund, w_fund, 0.0);
    }
}

// ------------------------------------------------------------------ round 28 leverage: balanced

fn lev_balanced_vol_target_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_balanced_vol_target",
            name: "Levered stock/bond mix (HFEA-style) at a fixed target vol, bond trend gate",
            citation: "Asness, Frazzini & Pedersen (2012), Leverage Aversion and Risk Parity, FAJ 68(1); Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); 'Hedgefundie's Excellent Adventure' (Bogleheads forum, 2019), 55/45 UPRO/TMF; Johnson, Pruitt & Stevens (2023), The Stock-Bond Correlation, Annual Review of Financial Economics 15",
            description: "Symbols: (stock index, its leveraged fund, bond fund, its leveraged fund), SPY/UPRO/TLT/TMF by default. A fixed capital split, `eq_share` to stocks and the rest to bonds (55/45 like HFEA), is levered to `target_vol`: from the unlevered mix's realised vol over `vol_window` bars, leverage L = min(`max_lev`, target / vol), and each sleeve holds L x its index, built from the index plus its fund. With `bond_trend` > 0 the bond sleeve sits in cash while the bond fund closes below that SMA (the 2022 case, when stocks and bonds fell together and a 3x bond fund lost about three quarters), and with `eq_trend` > 0 the same for stocks; a gated sleeve's capital stays in cash rather than levering the other. Rebalanced at month ends; a sleeve whose gate fails is sold at the next open, and the book is re-sized whenever its 21-bar vol tops `vol_cap` x the target. Stocks and bonds hedge each other only while their correlation is negative; when it turns positive the levered book can fall faster than either sleeve alone.",
        },
        vec![
            p("eq_share", "Capital share in stocks", 0.55, 0.1, 0.9),
            p("target_vol", "Target annual vol of the book", 0.2, 0.05, 0.6),
            p("vol_window", "Vol window (bars)", 63.0, 21.0, 252.0),
            p("max_lev", "Leverage cap (x each index)", 3.0, 1.0, 5.0),
            p("bond_trend", "Bond trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("eq_trend", "Stock trend SMA (0 = off)", 0.0, 0.0, 300.0),
            p("vol_cap", "Re-size above vol_cap x target", 1.5, 1.0, 4.0),
            p("fund_mult", "Multiple of the leveraged funds", 3.0, 1.5, 5.0),
        ],
        &["SPY", "UPRO", "TLT", "TMF"],
        (4, 4),
    )
}

struct LevBalancedVolTarget(Params);
impl LevBalancedVolTarget {
    fn new(p: Params) -> Self {
        Self(p)
    }
    fn gate_ok(c: &[f64], n: usize) -> bool {
        n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
    }
    /// Target weights `[stock index, stock fund, bond index, bond fund]` at this close.
    fn targets(&self, ctx: &BarContext) -> Option<[f64; 4]> {
        let p = &self.0;
        let syms = ctx.symbols();
        let (ce, cb) = (ctx.bars(&syms[0]).close, ctx.bars(&syms[2]).close);
        let n = p.get("vol_window") as usize;
        let s = p.get("eq_share");
        let eq_on = Self::gate_ok(ce, p.get("eq_trend") as usize);
        let bd_on = Self::gate_ok(cb, p.get("bond_trend") as usize);
        let cap = [
            if eq_on { s } else { 0.0 },
            if bd_on { 1.0 - s } else { 0.0 },
        ];
        let (re, rb) = (tail_returns(ce, n)?, tail_returns(cb, n)?);
        let mix: Vec<f64> = re
            .iter()
            .zip(&rb)
            .map(|(a, b)| cap[0] * a + cap[1] * b)
            .collect();
        let vol = stdev_sample(&mix) * SQRT_252;
        let mult = p.get("fund_mult");
        let l = if vol > 1e-9 {
            (p.get("target_vol") / vol).min(p.get("max_lev"))
        } else {
            0.0
        };
        let (e1, e3) = blend(l, mult, cap[0]);
        let (b1, b3) = blend(l, mult, cap[1]);
        Some([e1, e3, b1, b3])
    }
    /// Annualised 21-bar vol of the book as held now.
    fn held_vol(ctx: &BarContext) -> Option<f64> {
        let mut port: Option<Vec<f64>> = None;
        for s in ctx.symbols() {
            let w = ctx.weight(s);
            if w <= 0.0 {
                continue;
            }
            let r = tail_returns(ctx.bars(s).close, 21)?;
            let acc = port.get_or_insert_with(|| vec![0.0; r.len()]);
            for (a, b) in acc.iter_mut().zip(&r) {
                *a += w * b;
            }
        }
        port.map(|r| stdev_sample(&r) * SQRT_252)
    }
}
impl Strategy for LevBalancedVolTarget {
    fn info(&self) -> StrategyInfo {
        lev_balanced_vol_target_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let syms = ctx.symbols();
        let hot = Self::held_vol(ctx).is_some_and(|v| v > p.get("vol_cap") * p.get("target_vol"));
        if !(rebalance_due(ctx) || hot) {
            // Between rebalances only the gates act: a failing sleeve is sold.
            for (k, key) in [(0usize, "eq_trend"), (2, "bond_trend")] {
                let c = ctx.bars(&syms[k]).close;
                if !Self::gate_ok(c, p.get(key) as usize) {
                    retarget(ctx, &syms[k], 0.0, 0.0);
                    retarget(ctx, &syms[k + 1], 0.0, 0.0);
                }
            }
            return;
        }
        let Some(w) = self.targets(ctx) else {
            return;
        };
        for (s, x) in syms.iter().zip(w) {
            retarget(ctx, s, x, 0.02);
        }
    }
}
