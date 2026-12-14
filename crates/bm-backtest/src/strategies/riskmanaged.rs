//! Round five (S79-S88): risk-managed, trend and call-only option rules, the families a
//! holdout study found persisted beyond chance. Volatility targeting and drawdown floors,
//! trend rules with ATR exits, a multi-lookback trend ensemble, volatility-scaled momentum, and
//! call-only overlays (deep in-the-money call replacement, trend-aware covered calls, a bull
//! call spread beside the shares). Long only, no margin, no puts in any form; short calls are
//! written only against shares or inside a call spread whose long leg covers them. Signals use
//! bars up to the current close and fill at the next open, like the rest of the catalog.

use std::collections::BTreeMap;

use super::equity::rebalance_due;
use super::{equity_info, make_info, p, Def, Meta};
use crate::engine::{BarContext, Bars, LegSpec, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{atr, highest, log_returns, sma, stdev_sample};
use crate::types::{StrategyCategory, StrategyInfo};
use bm_core::OptionRight::Call;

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
        def!(lev_tsmom_vol_info, LevTsmomVol),
        def!(drawdown_floor_info, DrawdownFloor),
        def!(atr_trail_info, AtrTrail),
        def!(multi_tsmom_info, MultiTsmom),
        def!(vol_scaled_mom_info, VolScaledMomentum),
        def!(chandelier_info, ChandelierBreakout),
        def!(itm_call_info, ItmCallReplacement),
        def!(adaptive_overwrite_info, AdaptiveOverwrite),
        def!(call_spread_overlay_info, CallSpreadOverlay),
        def!(vol_regime_info, VolRegimeLeverage),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Calls are written or bought only at or above this share price (strikes are $0.50 apart
/// below $25, too coarse for delta selection on a cheap share).
pub(super) const MIN_CALL_SPOT: f64 = 15.0;
pub(super) const SQRT_252: f64 = 15.874_507_866_387_544;

/// Return over the last `n` bars, if there is enough history.
pub(super) fn ret(c: &[f64], n: usize) -> Option<f64> {
    (n > 0 && c.len() > n).then(|| c[c.len() - 1] / c[c.len() - 1 - n] - 1.0)
}

/// Close above the `n`-bar SMA (true when `n` = 0, false without the history).
pub(super) fn above_sma(c: &[f64], n: usize) -> bool {
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
}

/// Annualised sample stdev of the last `n` log returns.
pub(super) fn ann_vol(c: &[f64], n: usize) -> Option<f64> {
    (n >= 2 && c.len() > n).then(|| stdev_sample(&log_returns(&c[c.len() - n - 1..])) * SQRT_252)
}

/// Annualised EWMA vol of the last `window` log returns (seeded with the mean square of the
/// first ten), recomputed from the slice so it depends on nothing but past closes.
fn ewma_vol(c: &[f64], lambda: f64, window: usize) -> Option<f64> {
    if window < 10 || c.len() <= window {
        return None;
    }
    let r = log_returns(&c[c.len() - window - 1..]);
    let mut var = r[..10].iter().map(|x| x * x).sum::<f64>() / 10.0;
    for x in &r[10..] {
        var = lambda * var + (1.0 - lambda) * x * x;
    }
    Some((var * 252.0).sqrt())
}

/// Wilder ATR over the last `4 n` bars (bounded work per bar).
fn recent_atr(b: &Bars, n: usize) -> Option<f64> {
    let from = b.len().saturating_sub(4 * n + 1);
    atr(&b.high[from..], &b.low[from..], &b.close[from..], n)
}

/// Excess return over cash for each lookback; `None` when any lacks history.
fn trend_votes(c: &[f64], lookbacks: &[usize], rate: f64) -> Option<f64> {
    let mut up = 0;
    for &l in lookbacks {
        if ret(c, l)? > rate * l as f64 / 252.0 {
            up += 1;
        }
    }
    Some(f64::from(up) / lookbacks.len().max(1) as f64)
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

pub(super) fn call(strike: f64, qty: f64) -> LegSpec {
    LegSpec {
        right: Call,
        strike,
        qty,
        extra_days: 0,
    }
}

// ------------------------------------------------------------------ S79

fn lev_tsmom_vol_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_tsmom_vol",
            name: "Volatility-targeted trend ensemble on a leveraged ETF",
            citation: "Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols: (signal index, leveraged ETF). Three time-series momentum votes on the index (`l1`, `l2`, `l3` bars, each a return above cash over the same span) give a signal of 0, 1/3, 2/3 or 1. The ETF's weight is signal x min(`max_w`, `target_vol` / its EWMA vol) over the last 126 bars, the rest in cash: exposure falls as the leveraged fund gets more volatile, which is when 3x funds lose most to daily resets. Trades when the weight moves by more than `band`, and always on a move to or from zero.",
        },
        vec![
            p("l1", "Lookback 1 (bars)", 21.0, 5.0, 504.0),
            p("l2", "Lookback 2 (bars)", 63.0, 5.0, 504.0),
            p("l3", "Lookback 3 (bars)", 252.0, 5.0, 504.0),
            p("target_vol", "Target annual vol", 0.35, 0.05, 1.5),
            p("lambda", "EWMA lambda", 0.94, 0.8, 0.99),
            p("max_w", "Max weight in the ETF", 1.0, 0.1, 1.0),
            p("band", "Rebalance band", 0.1, 0.01, 0.5),
        ],
        &["QQQ", "TQQQ"],
        (2, 2),
    )
}

struct LevTsmomVol(Params);
impl LevTsmomVol {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for LevTsmomVol {
    fn info(&self) -> StrategyInfo {
        lev_tsmom_vol_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let (sig, lev) = (ctx.sym(0), ctx.sym(1));
        let ls = ["l1", "l2", "l3"].map(|k| p.get(k) as usize);
        let Some(signal) = trend_votes(ctx.bars(sig).close, &ls, ctx.rate()) else {
            return;
        };
        let Some(vol) = ewma_vol(ctx.bars(lev).close, p.get("lambda"), 126) else {
            return;
        };
        let w = if signal > 0.0 && vol > 1e-9 {
            signal * (p.get("target_vol") / vol).min(p.get("max_w"))
        } else {
            0.0
        };
        retarget(ctx, lev, w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S80

fn drawdown_floor_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "drawdown_floor_trend",
            name: "Drawdown floor (TIPP) with a trend filter",
            citation: "Grossman & Zhou (1993), Optimal Investment Strategies for Controlling Drawdowns, Mathematical Finance 3(3); Estep & Kritzman (1988), TIPP: Insurance without Complexity, JPM 14(4); Black & Perold (1992), Theory of Constant Proportion Portfolio Insurance, JEDC 16(3)",
            description: "Constant-proportion insurance on the strategy's own equity: the floor is `floor` x the highest equity of the last `peak_window` bars, the cushion is (equity - floor) / equity, and the weight in the symbol is min(1, `mult` x cushion), but zero while the close is below its `trend`-bar SMA. A losing run shrinks the position before the floor is reached, so the drawdown from a recent peak is held near 1 - `floor` unless the market gaps through it. The peak is a rolling window, so the floor eases after a long flat spell instead of locking the strategy in cash. Trades when the weight moves by more than `band`.",
        },
        vec![
            p("floor", "Floor (share of recent peak equity)", 0.8, 0.5, 0.95),
            p("mult", "Cushion multiplier", 4.0, 1.0, 10.0),
            p("peak_window", "Peak window (bars)", 252.0, 21.0, 1260.0),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("band", "Rebalance band", 0.1, 0.01, 0.5),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct DrawdownFloor {
    p: Params,
    /// Close equity of every bar seen so far.
    eq: Vec<f64>,
}
impl DrawdownFloor {
    fn new(p: Params) -> Self {
        Self { p, eq: Vec::new() }
    }
}
impl Strategy for DrawdownFloor {
    fn info(&self) -> StrategyInfo {
        drawdown_floor_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let sym = ctx.sym(0);
        let eq = ctx.equity();
        self.eq.push(eq);
        let win = (p.get("peak_window") as usize).max(1);
        let peak = self.eq[self.eq.len().saturating_sub(win)..]
            .iter()
            .copied()
            .fold(f64::MIN, f64::max);
        let cushion = (eq - p.get("floor") * peak) / eq;
        let trend_n = p.get("trend") as usize;
        let c = ctx.bars(sym).close;
        let w = if above_sma(c, trend_n) && (trend_n == 0 || c.len() > trend_n) {
            (p.get("mult") * cushion).clamp(0.0, 1.0)
        } else {
            0.0
        };
        retarget(ctx, sym, w, p.get("band"));
    }
}

// ------------------------------------------------------------------ S81

fn atr_trail_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "atr_trail_reentry",
            name: "Trend with an ATR trailing stop and re-entry",
            citation: "LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets (chandelier exit); Wilder (1978), New Concepts in Technical Trading Systems; Clenow (2013), Following the Trend, Wiley; Faber (2007), J. Wealth Management 9(4)",
            description: "Buy with all equity when the close is above its `trend`-bar SMA and, if `breakout` > 0, above the highest close of the previous `breakout` bars. Sell when the close falls more than `atr_mult` x ATR(`atr_n`) below the highest close since entry (a trailing stop that tightens as the trend runs) or, with `sma_exit` = 1, closes below the SMA. After an exit, wait `cooldown` bars, then re-enter on the same rule, so a shake-out inside a trend costs a few bars rather than the rest of the move. ATR is Wilder's, seeded on the last 4 x `atr_n` bars.",
        },
        vec![
            p("trend", "Trend SMA (bars)", 100.0, 10.0, 300.0),
            p("breakout", "Re-entry breakout (bars, 0 = off)", 20.0, 0.0, 120.0),
            p("atr_n", "ATR period (bars)", 20.0, 5.0, 60.0),
            p("atr_mult", "Stop distance (x ATR)", 3.0, 1.0, 8.0),
            p("cooldown", "Bars to wait after an exit", 5.0, 0.0, 60.0),
            p("sma_exit", "Also exit below the SMA (1 = yes)", 0.0, 0.0, 1.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct AtrTrail {
    p: Params,
    /// Bar the current entry was ordered on.
    entry: Option<usize>,
    last_exit: Option<usize>,
}
impl AtrTrail {
    fn new(p: Params) -> Self {
        Self {
            p,
            entry: None,
            last_exit: None,
        }
    }
}
impl Strategy for AtrTrail {
    fn info(&self) -> StrategyInfo {
        atr_trail_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let sym = ctx.sym(0);
        let b = ctx.bars(sym);
        let c = b.close;
        let n = c.len();
        let last = c[n - 1];
        let trend_n = p.get("trend") as usize;
        if let Some(at) = self.entry {
            if at < ctx.i && ctx.shares(sym) <= 0.0 {
                // Never filled, or sold by a risk control.
                self.entry = None;
                self.last_exit = Some(ctx.i);
            } else {
                let peak = c[at..].iter().copied().fold(f64::MIN, f64::max);
                let stopped = recent_atr(&b, p.get("atr_n") as usize)
                    .is_some_and(|a| last < peak - p.get("atr_mult") * a);
                let broke = p.get("sma_exit") >= 0.5 && !above_sma(c, trend_n);
                if at < ctx.i && (stopped || broke) {
                    ctx.set_weight(sym, 0.0);
                    self.entry = None;
                    self.last_exit = Some(ctx.i);
                }
                return;
            }
        }
        let cool = p.get("cooldown") as usize;
        if self.last_exit.is_some_and(|e| ctx.i - e < cool) {
            return;
        }
        let brk = p.get("breakout") as usize;
        let breakout = brk == 0 || highest(&c[..n - 1], brk).is_some_and(|h| last > h);
        if n > trend_n && above_sma(c, trend_n) && breakout {
            ctx.set_weight(sym, 1.0);
            self.entry = Some(ctx.i);
        }
    }
}

// ------------------------------------------------------------------ S82

fn multi_tsmom_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "multi_tsmom_vol",
            name: "Multi-asset trend ensemble with inverse-vol sizing",
            citation: "Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Harvey et al. (2018), The Impact of Volatility Targeting, JPM 45(1)",
            description: "At each month end, for every symbol: the trend signal is the share of four lookbacks (21, 63, 126 and 252 bars) whose return beats cash, and the raw weight is signal x (`target_vol` / its `vol_window`-bar realised vol) / number of symbols. If the weights add up to more than 1 they are scaled down together (no leverage); the rest is cash. A long-only version of managed-futures trend: each asset contributes a similar risk, and an asset in a downtrend on every lookback is not held. Orders go out only when some weight moves by more than `band`.",
        },
        vec![
            p("target_vol", "Per-asset vol target (annual)", 0.15, 0.03, 0.6),
            p("vol_window", "Vol window (bars)", 63.0, 20.0, 252.0),
            p("band", "Rebalance band", 0.03, 0.0, 0.3),
        ],
        &["SPY", "EFA", "TLT", "GLD", "DBC"],
        (1, 20),
    )
}

const ENSEMBLE: [usize; 4] = [21, 63, 126, 252];

struct MultiTsmom(Params);
impl MultiTsmom {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for MultiTsmom {
    fn info(&self) -> StrategyInfo {
        multi_tsmom_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let p = &self.0;
        let syms = ctx.symbols();
        let n = syms.len().max(1) as f64;
        let rate = ctx.rate();
        let vw = p.get("vol_window") as usize;
        let mut w: Vec<f64> = syms
            .iter()
            .map(|s| {
                let c = ctx.bars(s).close;
                match (trend_votes(c, &ENSEMBLE, rate), ann_vol(c, vw)) {
                    (Some(sig), Some(v)) if v > 1e-9 => sig * p.get("target_vol") / v / n,
                    _ => 0.0,
                }
            })
            .collect();
        let total: f64 = w.iter().sum();
        if total > 1.0 {
            w.iter_mut().for_each(|x| *x /= total);
        }
        let band = p.get("band");
        let moved = syms.iter().zip(&w).any(|(s, &x)| {
            let held = ctx.shares(s) > 0.0;
            (x <= 0.0 && held) || (x > 0.0 && (!held || (x - ctx.weight(s)).abs() > band))
        });
        if moved {
            for (s, x) in syms.iter().zip(w) {
                ctx.set_weight(s, x);
            }
        }
    }
}

// ------------------------------------------------------------------ S83

fn vol_scaled_mom_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "vol_scaled_momentum",
            name: "Volatility-scaled momentum with a crash brake",
            citation: "Barroso & Santa-Clara (2015), Momentum Has Its Moments, JFE 116(1); Daniel & Moskowitz (2016), Momentum Crashes, JFE 122(2); Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, JF 54(4)",
            description: "At each month end rank the basket (sector ETFs by default) by the return from `lookback` bars ago to `skip` bars ago and pick the `top_n` with a positive return. Their equal-weight basket's realised vol over the last `vol_window` bars sets the exposure: min(1, `target_vol` / vol), split evenly over `top_n` slots (unfilled slots stay in cash). Every bar, if the held basket's 21-bar realised vol rises above `crash_vol` (0 = off), everything is sold until the next month end: momentum crashes come in high-volatility rebounds, and scaling by the strategy's own vol avoids most of them.",
        },
        vec![
            p("lookback", "Ranking lookback (bars)", 252.0, 42.0, 504.0),
            p("skip", "Skip recent bars", 21.0, 0.0, 63.0),
            p("top_n", "Names held", 3.0, 1.0, 10.0),
            p("target_vol", "Target annual vol", 0.15, 0.05, 0.5),
            p("vol_window", "Vol window (bars)", 126.0, 21.0, 252.0),
            p("crash_vol", "Sell all above 21-bar vol (0 = off)", 0.35, 0.0, 1.5),
        ],
        &["XLB", "XLE", "XLF", "XLI", "XLK", "XLP", "XLU", "XLV", "XLY"],
        (2, 100),
    )
}

/// Annualised vol of the equal-weight daily returns of `picks` over the last `n` bars.
fn basket_vol(ctx: &BarContext, picks: &[String], n: usize) -> Option<f64> {
    if picks.is_empty() || n < 2 {
        return None;
    }
    let closes: Vec<&[f64]> = picks.iter().map(|s| ctx.bars(s).close).collect();
    let len = closes.iter().map(|c| c.len()).min()?;
    if len <= n {
        return None;
    }
    let r: Vec<f64> = (len - n..len)
        .map(|k| closes.iter().map(|c| c[k] / c[k - 1] - 1.0).sum::<f64>() / closes.len() as f64)
        .collect();
    Some(stdev_sample(&r) * SQRT_252)
}

struct VolScaledMomentum(Params);
impl VolScaledMomentum {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for VolScaledMomentum {
    fn info(&self) -> StrategyInfo {
        vol_scaled_mom_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let held: Vec<String> = ctx
            .symbols()
            .iter()
            .filter(|s| ctx.shares(s) > 0.0)
            .cloned()
            .collect();
        let crash = p.get("crash_vol");
        let braking = |ctx: &BarContext, set: &[String]| {
            crash > 0.0 && basket_vol(ctx, set, 21).is_some_and(|v| v > crash)
        };
        if !rebalance_due(ctx) {
            if !held.is_empty() && braking(ctx, &held) {
                for s in &held {
                    ctx.set_weight(s, 0.0);
                }
            }
            return;
        }
        let (l, skip) = (p.get("lookback") as usize, p.get("skip") as usize);
        let k = (p.get("top_n") as usize).max(1);
        let mut scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let n = c.len();
                (n > l && l > skip)
                    .then(|| c[n - 1 - skip] / c[n - 1 - l] - 1.0)
                    .filter(|r| *r > 0.0)
                    .map(|r| (s.clone(), r))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let picks: Vec<String> = scored.into_iter().take(k).map(|x| x.0).collect();
        let exposure = match basket_vol(ctx, &picks, p.get("vol_window") as usize) {
            Some(v) if v > 1e-9 && !braking(ctx, &picks) => (p.get("target_vol") / v).min(1.0),
            _ => 0.0,
        };
        let w = exposure / k as f64;
        for s in ctx.symbols() {
            let x = if picks.contains(s) { w } else { 0.0 };
            let has = ctx.shares(s) > 0.0;
            if (x <= 0.0 && has) || (x > 0.0 && (!has || (x - ctx.weight(s)).abs() > 0.02)) {
                ctx.set_weight(s, x);
            }
        }
    }
}

// ------------------------------------------------------------------ S84

fn chandelier_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "chandelier_breakout",
            name: "Donchian breakout with a chandelier exit and ATR sizing",
            citation: "Donchian (1960), High Finance in Copper, FAJ 16(6); LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets; Faith (2007), Way of the Turtle, McGraw-Hill",
            description: "For each symbol on its own: buy when the close is above the highest high of the previous `entry` bars. The position is sized so that a fall to the stop costs about `risk_pct` of equity: weight = min(1 / number of symbols, `risk_pct` x close / (`atr_mult` x ATR(`atr_n`))). Sell when the close drops below the highest high since entry minus `atr_mult` x ATR (the chandelier exit). Quiet markets get larger positions and wild ones smaller, so each trade risks about the same; the per-symbol cap keeps the book unlevered.",
        },
        vec![
            p("entry", "Breakout window (bars)", 55.0, 10.0, 252.0),
            p("atr_n", "ATR period (bars)", 22.0, 5.0, 60.0),
            p("atr_mult", "Chandelier distance (x ATR)", 3.0, 1.0, 8.0),
            p("risk_pct", "Risk per trade (fraction of equity)", 0.01, 0.0025, 0.05),
        ],
        &["SPY", "QQQ", "EFA", "TLT", "GLD"],
        (1, 100),
    )
}

struct ChandelierBreakout {
    p: Params,
    /// Bar each position was ordered on.
    entries: BTreeMap<String, usize>,
}
impl ChandelierBreakout {
    fn new(p: Params) -> Self {
        Self {
            p,
            entries: BTreeMap::new(),
        }
    }
}
impl Strategy for ChandelierBreakout {
    fn info(&self) -> StrategyInfo {
        chandelier_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (entry, an, mult) = (
            p.get("entry") as usize,
            p.get("atr_n") as usize,
            p.get("atr_mult"),
        );
        let cap = 1.0 / ctx.symbols().len().max(1) as f64;
        let i = ctx.i;
        // Forget orders that never filled, or positions a risk control sold.
        self.entries.retain(|s, at| *at >= i || ctx.shares(s) > 0.0);
        for s in ctx.symbols() {
            let b = ctx.bars(s);
            let n = b.len();
            if n < 2 {
                continue;
            }
            let last = b.close[n - 1];
            let a = recent_atr(&b, an);
            if let Some(&at) = self.entries.get(s) {
                if at == i {
                    continue;
                }
                let peak = b.high[at..].iter().copied().fold(f64::MIN, f64::max);
                if a.is_some_and(|a| last < peak - mult * a) {
                    ctx.set_weight(s, 0.0);
                    self.entries.remove(s);
                }
                continue;
            }
            let Some(a) = a.filter(|a| *a > 0.0) else {
                continue;
            };
            if highest(&b.high[..n - 1], entry).is_some_and(|h| last > h) {
                let w = (p.get("risk_pct") * last / (mult * a)).min(cap);
                ctx.set_weight(s, w);
                self.entries.insert(s.clone(), i);
            }
        }
    }
}

// ------------------------------------------------------------------ S85

fn itm_call_info() -> StrategyInfo {
    make_info(
        Meta {
            id: "itm_call_replacement",
            name: "Deep in-the-money call stock replacement",
            citation: "Black & Scholes (1973), The Pricing of Options and Corporate Liabilities, JPE 81(3); McMillan (2002), Options as a Strategic Investment, 4th ed., Prentice Hall; Coval & Shumway (2001), Expected Option Returns, JF 56(3)",
            description: "Replace the shares with one deep in-the-money call (`delta`, `dte` days out) sized for a notional of about `exposure` x equity; the rest of the equity (most of it) earns the cash yield. The call is rolled to a fresh strike and expiry when `roll_dte` days remain or the share price has moved more than `roll_move` since the strike was set, so delta stays near target. With `trend` > 0 the call is held only above the `trend`-bar SMA. Long calls only, loss capped at the premium paid; a deep call carries little time value, so the cost over the shares is mostly the financing built into the strike. Synthetic option prices: a hypothesis.",
        },
        StrategyCategory::Options,
        vec![
            p("delta", "Call delta", 0.85, 0.6, 0.95),
            p("dte", "Days to expiry", 180.0, 45.0, 365.0),
            p("roll_dte", "Roll at DTE", 45.0, 7.0, 120.0),
            p("roll_move", "Roll after a price move of", 0.15, 0.02, 0.5),
            p("exposure", "Notional (fraction of equity)", 1.0, 0.25, 1.0),
            p("trend", "Hold only above SMA (0 = always)", 0.0, 0.0, 300.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct ItmCallReplacement {
    p: Params,
    /// Spot when the current strike was chosen.
    ref_spot: f64,
}
impl ItmCallReplacement {
    fn new(p: Params) -> Self {
        Self { p, ref_spot: 0.0 }
    }
}
impl Strategy for ItmCallReplacement {
    fn info(&self) -> StrategyInfo {
        itm_call_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let tag = "itmc";
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let spot = c[c.len() - 1];
        let trend_n = p.get("trend") as usize;
        let want = spot >= MIN_CALL_SPOT && above_sma(c, trend_n);
        let mut open = false;
        for cb in ctx.combos().into_iter().filter(|cb| cb.tag == tag) {
            let moved =
                self.ref_spot > 0.0 && (spot / self.ref_spot - 1.0).abs() > p.get("roll_move");
            if !want || moved || cb.days_to_expiry <= p.get("roll_dte") {
                ctx.close_combo(cb.id);
            } else {
                open = true;
            }
        }
        if open || !want {
            return;
        }
        let dte = p.get("dte") as u32;
        let k = ctx.strike_for_delta(sym, Call, p.get("delta"), dte);
        let mid = ctx.option_mid(sym, Call, k, dte);
        if !(mid.is_finite() && mid > 0.0) {
            return;
        }
        // Units ~ exposure x equity / (100 x spot); the engine sizes by debit, so ask for the
        // debit those units cost (with room for the spread).
        let frac = (p.get("exposure") * mid * 1.03 / spot).clamp(0.001, 1.0);
        self.ref_spot = spot;
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs: vec![call(k, 1.0)],
            dte,
            sizing: Sizing::MaxLossPct(frac),
        });
    }
}

// ------------------------------------------------------------------ S86

fn adaptive_overwrite_info() -> StrategyInfo {
    make_info(
        Meta {
            id: "adaptive_overwrite",
            name: "Covered call written only when the trend is weak",
            citation: "Israelov & Nielsen (2015), Covered Calls Uncovered, FAJ 71(6); Israelov & Nielsen (2014), Covered Call Strategies: One Fact and Eight Myths, FAJ 70(6); Moskowitz, Ooi & Pedersen (2012), JFE 104(2)",
            description: "Always hold the shares. Trend strength scores 0-3: close above the `fast` SMA, `fast` SMA above the `slow` SMA, positive 63-bar return. Sell one `delta` call per 100 shares, `dte` days out, only when the score is at most `max_score`; in a strong trend no call is written. With `buyback` = 1 an open call is bought back as soon as the score reaches 3, so a breakout is not capped for the rest of the month. A call is also closed once it has kept `profit_take` of its credit. Covered only (closed if the shares behind it are sold); held to expiry otherwise and cash-settled; none below a $15 share price. Synthetic option prices: a hypothesis.",
        },
        StrategyCategory::Options,
        vec![
            p("fast", "Fast SMA (bars)", 20.0, 5.0, 100.0),
            p("slow", "Slow SMA (bars)", 100.0, 20.0, 300.0),
            p("max_score", "Write at trend score <=", 1.0, 0.0, 2.0),
            p("delta", "Call delta", 0.3, 0.1, 0.6),
            p("dte", "Days to expiry", 30.0, 7.0, 60.0),
            p("buyback", "Buy back when the trend turns strong (1 = yes)", 1.0, 0.0, 1.0),
            p("profit_take", "Close at fraction of credit kept", 0.8, 0.3, 1.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

/// 0-3: close above the fast SMA, fast SMA above the slow SMA, positive 63-bar return.
fn trend_score(c: &[f64], fast: usize, slow: usize) -> Option<usize> {
    let (f, s) = (sma(c, fast)?, sma(c, slow)?);
    let r = ret(c, 63)?;
    Some(usize::from(c[c.len() - 1] > f) + usize::from(f > s) + usize::from(r > 0.0))
}

struct AdaptiveOverwrite(Params);
impl AdaptiveOverwrite {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for AdaptiveOverwrite {
    fn info(&self) -> StrategyInfo {
        adaptive_overwrite_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let tag = "aow";
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let score = trend_score(c, p.get("fast") as usize, p.get("slow") as usize);
        let strong = score == Some(3) && p.get("buyback") >= 0.5;
        let held = ctx.shares(sym);
        let (mut open, mut closed) = (false, false);
        for cb in ctx.combos().into_iter().filter(|cb| cb.tag == tag) {
            let kept = cb.pnl >= p.get("profit_take") * cb.entry_cash.max(1e-9);
            if cb.units * 100.0 > held + 1e-6 || strong || kept {
                ctx.close_combo(cb.id);
                closed = true;
            } else {
                open = true;
            }
        }
        if open {
            return;
        }
        if ctx.first || ctx.weight(sym) < 0.95 {
            ctx.set_weight(sym, 1.0);
            return;
        }
        let weak = score.is_some_and(|s| s <= p.get("max_score") as usize);
        if closed || !weak || held < 100.0 || c[c.len() - 1] < MIN_CALL_SPOT {
            return;
        }
        let dte = p.get("dte") as u32;
        let k = ctx.strike_for_delta(sym, Call, p.get("delta"), dte);
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs: vec![call(k, -1.0)],
            dte,
            sizing: Sizing::CoveredShares,
        });
    }
}

// ------------------------------------------------------------------ S87

fn call_spread_overlay_info() -> StrategyInfo {
    make_info(
        Meta {
            id: "call_spread_overlay",
            name: "Stock plus a bull call spread in uptrends",
            citation: "Coval & Shumway (2001), Expected Option Returns, JF 56(3); Brock, Lakonishok & LeBaron (1992), Simple Technical Trading Rules, JF 47(5); Faber (2007), J. Wealth Management 9(4)",
            description: "Hold `stock_w` of equity in the shares at all times (rebalanced when it drifts by more than 0.1). While the close is above its `trend`-bar SMA and the 20-bar return is positive, also buy a call debit spread `dte` days out: long a `long_delta` call, short a `short_delta` call at a higher strike, one each per unit, with the debit capped at `risk_pct` of equity. Selling the upper call cuts the premium paid, so the overlay spends less on implied vol than a lone call; the short call is always covered by the long one. Closed at a gain of `profit_take` x the debit, at `close_dte` days to expiry, or when the close drops below the SMA. One spread at a time; none below a $15 share price. Synthetic option prices: a hypothesis.",
        },
        StrategyCategory::Options,
        vec![
            p("stock_w", "Share of equity in the shares", 0.9, 0.0, 1.0),
            p("trend", "Trend SMA (bars)", 100.0, 10.0, 300.0),
            p("long_delta", "Long call delta", 0.5, 0.3, 0.8),
            p("short_delta", "Short call delta", 0.25, 0.05, 0.5),
            p("dte", "Days to expiry", 45.0, 14.0, 120.0),
            p("risk_pct", "Debit per trade (fraction of equity)", 0.03, 0.005, 0.1),
            p("profit_take", "Close at gain (x debit)", 1.0, 0.2, 5.0),
            p("close_dte", "Close at DTE", 10.0, 0.0, 30.0),
        ],
        &["QQQ"],
        (1, 1),
    )
}

struct CallSpreadOverlay(Params);
impl CallSpreadOverlay {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for CallSpreadOverlay {
    fn info(&self) -> StrategyInfo {
        call_spread_overlay_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let tag = "csov";
        let sym = ctx.sym(0);
        let w = p.get("stock_w");
        if ctx.first || (ctx.weight(sym) - w).abs() > 0.1 {
            ctx.set_weight(sym, w);
        }
        let c = ctx.bars(sym).close;
        let trend_n = p.get("trend") as usize;
        let up = c.len() > trend_n && above_sma(c, trend_n);
        let mut open = false;
        for cb in ctx.combos().into_iter().filter(|cb| cb.tag == tag) {
            let debit = (-cb.entry_cash).max(1e-9);
            if cb.pnl >= p.get("profit_take") * debit
                || cb.days_to_expiry <= p.get("close_dte")
                || !up
            {
                ctx.close_combo(cb.id);
            } else {
                open = true;
            }
        }
        let spot = c[c.len() - 1];
        let rising = ret(c, 20).is_some_and(|r| r > 0.0);
        if open || !up || !rising || ctx.first || spot < MIN_CALL_SPOT {
            return;
        }
        let dte = p.get("dte") as u32;
        let k1 = ctx.strike_for_delta(sym, Call, p.get("long_delta"), dte);
        let mut k2 = ctx.strike_for_delta(sym, Call, p.get("short_delta"), dte);
        if k2 <= k1 {
            k2 = ctx.round_strike(k1 + (spot * 0.02).max(1.0));
        }
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs: vec![call(k1, 1.0), call(k2, -1.0)],
            dte,
            sizing: Sizing::MaxLossPct(p.get("risk_pct")),
        });
    }
}

// ------------------------------------------------------------------ S88

fn vol_regime_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "vol_regime_leverage",
            name: "Volatility-regime leverage ladder (3x, 1x or cash)",
            citation: "Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1); Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols: (index, leveraged ETF on it). From the index's `vol_window`-bar realised vol and its `trend`-bar SMA: below the SMA, or vol at or above `hi_vol`, hold cash; vol below `lo_vol` in an uptrend, hold the leveraged ETF; in between, hold the index itself. The regime must read the same on `confirm` consecutive closes before the holding changes. Leverage is taken only when realised vol is low, where daily-reset decay is small and trends tend to persist; a volatility spike steps down to 1x or cash before the leverage compounds the loss.",
        },
        vec![
            p("lo_vol", "Lever below vol (annual)", 0.12, 0.05, 0.4),
            p("hi_vol", "Cash at or above vol (annual)", 0.25, 0.1, 0.8),
            p("vol_window", "Vol window (bars)", 21.0, 10.0, 126.0),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("confirm", "Closes to confirm a regime", 3.0, 1.0, 10.0),
        ],
        &["SPY", "UPRO"],
        (2, 2),
    )
}

struct VolRegimeLeverage(Params);
impl VolRegimeLeverage {
    fn new(p: Params) -> Self {
        Self(p)
    }
    /// 0 = cash, 1 = index, 2 = leveraged ETF, read on closes up to `c`'s last.
    fn regime(&self, c: &[f64]) -> Option<u8> {
        let p = &self.0;
        let trend_n = p.get("trend") as usize;
        if c.len() <= trend_n {
            return None;
        }
        let v = ann_vol(c, p.get("vol_window") as usize)?;
        Some(if !above_sma(c, trend_n) || v >= p.get("hi_vol") {
            0
        } else if v < p.get("lo_vol") {
            2
        } else {
            1
        })
    }
}
impl Strategy for VolRegimeLeverage {
    fn info(&self) -> StrategyInfo {
        vol_regime_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (idx, lev) = (ctx.sym(0), ctx.sym(1));
        let c = ctx.bars(idx).close;
        let confirm = (self.0.get("confirm") as usize).max(1);
        let reads: Vec<Option<u8>> = (0..confirm)
            .map(|b| c.len().checked_sub(b).and_then(|e| self.regime(&c[..e])))
            .collect();
        let Some(Some(want)) = reads.first().copied() else {
            return;
        };
        if reads.iter().any(|r| *r != Some(want)) {
            return;
        }
        let now = if ctx.shares(lev) > 0.0 {
            2
        } else if ctx.shares(idx) > 0.0 {
            1
        } else {
            0
        };
        if now != want {
            ctx.set_weight(idx, if want == 1 { 1.0 } else { 0.0 });
            ctx.set_weight(lev, if want == 2 { 1.0 } else { 0.0 });
        }
    }
}
