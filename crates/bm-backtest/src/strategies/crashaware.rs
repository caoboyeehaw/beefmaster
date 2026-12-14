//! Round eleven (S99-S105): aggressive rules with their crash control built in, not bolted on
//! through the optional guard. Each holds leveraged ETFs, high-beta names or deep calls for
//! return, and each carries its own exits for the conditions the synthetic crash study
//! (`docs/lab/stress/stress.md`) found fatal to the round-four rules: a trend gate on the
//! market, sizing by the traded fund's own realised vol, and (where it fits) a VIX
//! term-structure exit, an ATR stop or a drawdown governor (a TIPP floor) on the strategy's own equity. Long
//! only, no margin, no puts in any form; the one option rule only buys calls. Signals use bars
//! up to the current close and fill at the next open, like the rest of the catalog. None has
//! been run on real market data.

use std::collections::BTreeMap;

use super::equity::rebalance_due;
use super::riskmanaged::{above_sma, ann_vol, call, ret, MIN_CALL_SPOT, SQRT_252};
use super::{equity_info, make_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, Bars, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{atr, highest, rsi, sma, stdev_sample};
use crate::types::{ParamSpec, StrategyCategory, StrategyInfo};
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
        def!(lev_sector_momentum_info, LevSectorMomentum),
        def!(lev_trend_atr_info, LevTrendAtr),
        def!(lev_dip_contango_info, LevDipContango),
        def!(lev_dual_speed_info, LevDualSpeed),
        def!(lev_risk_parity_info, LevRiskParity),
        def!(beta_momentum_brake_info, BetaMomentumBrake),
        def!(itm_leaps_trend_info, ItmLeapsTrend),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Bars of realised vol behind the vol sizing of a traded fund.
const SIZE_VOL: usize = 21;

/// `min(cap, target / realised vol)` of the last `n` returns, or `None` without the history.
fn vol_sized(c: &[f64], n: usize, target: f64, cap: f64) -> Option<f64> {
    let v = ann_vol(c, n)?;
    Some(if v > 1e-9 { (target / v).min(cap) } else { cap })
}

/// The VIX term-structure test: true while `^VIX` < `ratio` x `^VIX3M`. Off (always true) when
/// `ratio` is 0; with the test on and either series missing it fails, so the rule stays in
/// cash (what the engine's note on a missing VIX series says).
fn term_ok(ctx: &BarContext, ratio: f64) -> bool {
    if ratio <= 0.0 {
        return true;
    }
    match (ctx.aux("^VIX"), ctx.aux("^VIX3M")) {
        (Some(v), Some(v3)) => v < ratio * v3,
        _ => false,
    }
}

/// Move `sym` to `w` when it is far enough from the current weight (always on a move to or
/// from zero).
fn retarget(ctx: &mut BarContext, sym: &str, w: f64, band: f64) {
    let held = ctx.shares(sym) > 0.0;
    if (w <= 0.0 && held) || (w > 0.0 && (!held || (w - ctx.weight(sym)).abs() > band)) {
        ctx.set_weight(sym, w);
    }
}

/// Sell every symbol held.
fn flatten(ctx: &mut BarContext) {
    for s in ctx.symbols() {
        if ctx.shares(s) > 0.0 {
            ctx.set_weight(s, 0.0);
        }
    }
}

/// Wilder ATR over the last `4 n` bars (bounded work per bar).
fn recent_atr(b: &Bars, n: usize) -> Option<f64> {
    let from = b.len().saturating_sub(4 * n + 1);
    atr(&b.high[from..], &b.low[from..], &b.close[from..], n)
}

/// RSI(2) of the close `back` bars ago, from a 30-bar tail.
fn rsi2_at(c: &[f64], back: usize) -> Option<f64> {
    let end = c.len().checked_sub(back)?;
    rsi(&c[end.saturating_sub(30)..end], 2)
}

/// SMA of `n` closes ending `back` bars ago.
fn sma_back(c: &[f64], n: usize, back: usize) -> Option<f64> {
    let end = c.len().checked_sub(back)?;
    sma(&c[..end], n)
}

/// Close equity readings the governor's peak is taken over (a rolling year, so the floor
/// eases after a long flat spell instead of locking the strategy in cash).
const PEAK_WINDOW: usize = 252;

/// Drawdown governor, a TIPP floor on the strategy's own equity: the floor is
/// (1 - `budget`) x the highest close equity of the last `PEAK_WINDOW` bars, and the exposure
/// multiplier is (1 - floor / equity) / `budget`, clamped to [0, 1] and rounded to a tenth.
/// 1 at the peak, about 2/3 a quarter of the budget down, 0 at the floor, so a losing run (a
/// crash, or the chop that grinds 3x funds down) shrinks the book before the budget is spent
/// instead of after. `budget` = 0 turns it off.
#[derive(Default)]
struct Governor {
    eq: Vec<f64>,
}

impl Governor {
    fn step(&mut self, equity: f64, budget: f64) -> f64 {
        if budget <= 0.0 || !equity.is_finite() || equity <= 0.0 {
            return 1.0;
        }
        self.eq.push(equity);
        if self.eq.len() > 2 * PEAK_WINDOW {
            self.eq.drain(..PEAK_WINDOW);
        }
        let from = self.eq.len().saturating_sub(PEAK_WINDOW);
        let peak = self.eq[from..].iter().copied().fold(equity, f64::max);
        let floor = (1.0 - budget) * peak;
        let m = ((1.0 - floor / equity) / budget).clamp(0.0, 1.0);
        (m * 10.0).round() / 10.0
    }
}

/// `params` followed by the governor's drawdown budget (default `budget`).
fn with_governor(mut params: Vec<ParamSpec>, budget: f64) -> Vec<ParamSpec> {
    params.push(p(
        "dd_budget",
        "Drawdown budget of the exposure governor (0 = off)",
        budget,
        0.0,
        0.9,
    ));
    params
}

// ------------------------------------------------------------------ S99

fn lev_sector_momentum_info() -> StrategyInfo {
    let params = with_governor(
        vec![
            p("lookback", "Ranking lookback (bars)", 63.0, 21.0, 252.0),
            p("top_k", "Funds held", 2.0, 1.0, 5.0),
            p("hold", "Re-rank every N bars", 5.0, 1.0, 63.0),
            p("sma", "Own trend SMA (0 = off)", 50.0, 0.0, 250.0),
            p("trend", "Market trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("target_vol", "Target vol per slot (annual)", 0.5, 0.1, 2.0),
            p(
                "term",
                "Hold only while VIX < term x VIX3M (0 = off)",
                1.0,
                0.0,
                1.2,
            ),
        ],
        0.4,
    );
    with_aux(
        equity_info(
            Meta {
                id: "lev_sector_momentum",
                name: "Leveraged sector momentum with vol targeting and a VIX-term exit",
                citation: "Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, JF 54(4); Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Simon & Campasano (2014), The VIX Futures Basis: Evidence and Trading Strategies, J. Derivatives 21(3); Cheng & Madhavan (2009), J. Investment Management 7(4)",
                description: "Symbols: the first is the market signal (never traded), the rest leveraged sector ETFs (3x tech, semis, financials, health care, real estate, utilities, biotech by default). Every `hold` bars rank the funds by `lookback`-bar return per unit of 63-bar vol and hold the `top_k` best that gained and close above their own `sma`-bar SMA, each at min(1, `target_vol` / its 21-bar vol) / top_k of equity. Checked every bar: a holding below its SMA is sold; everything is sold while the market closes below its `trend`-bar SMA, while the VIX is at or above `term` x VIX3M (an inverted term structure; with `term` > 0 and no VIX series it stays in cash). Every weight is also scaled by a drawdown governor (a TIPP floor at 1 - `dd_budget` of the past year's peak equity; exposure (1 - floor / equity) / `dd_budget`), so a losing streak shrinks the book before the budget is gone. Sizing by each 3x fund's own vol cuts exposure as a crash builds, before the exits fire.",
            },
            params,
            &["SPY", "TECL", "SOXL", "FAS", "CURE", "DRN", "UTSL", "LABU"],
            (2, 100),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct LevSectorMomentum {
    p: Params,
    bar: usize,
    off: bool,
    gov: Governor,
    /// Weight of each pick before the governor, from the last re-rank.
    base: BTreeMap<String, f64>,
}
impl LevSectorMomentum {
    fn new(p: Params) -> Self {
        Self {
            p,
            bar: 0,
            off: true,
            gov: Governor::default(),
            base: BTreeMap::new(),
        }
    }
}
impl Strategy for LevSectorMomentum {
    fn info(&self) -> StrategyInfo {
        lev_sector_momentum_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let m = self.gov.step(ctx.equity(), p.get("dd_budget"));
        let mkt = ctx.bars(ctx.sym(0)).close;
        let trend_n = p.get("trend") as usize;
        let risk_on = m > 0.0
            && mkt.len() > trend_n
            && above_sma(mkt, trend_n)
            && term_ok(ctx, p.get("term"));
        let rerank = self.bar.is_multiple_of(p.get("hold").max(1.0) as usize);
        self.bar += 1;
        if !risk_on {
            flatten(ctx);
            self.off = true;
            return;
        }
        let funds = &ctx.symbols()[1..];
        let sma_n = p.get("sma") as usize;
        if !rerank && !self.off {
            for s in funds {
                if ctx.shares(s) <= 0.0 {
                    continue;
                }
                let w = if above_sma(ctx.bars(s).close, sma_n) {
                    self.base.get(s).copied().unwrap_or(0.0) * m
                } else {
                    0.0
                };
                retarget(ctx, s, w, 0.05);
            }
            return;
        }
        self.off = false;
        let l = p.get("lookback") as usize;
        let k = (p.get("top_k") as usize).max(1);
        let mut scored: Vec<(String, f64)> = funds
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let r = ret(c, l)?;
                let v = ann_vol(c, 63)?;
                (r > 0.0 && v > 1e-9 && above_sma(c, sma_n)).then(|| (s.clone(), r / v))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let tv = p.get("target_vol");
        let picks: BTreeMap<String, f64> = scored
            .into_iter()
            .take(k)
            .filter_map(|(s, _)| {
                let w = vol_sized(ctx.bars(&s).close, SIZE_VOL, tv, 1.0)? / k as f64;
                Some((s, w))
            })
            .collect();
        for s in funds {
            retarget(ctx, s, picks.get(s).copied().unwrap_or(0.0) * m, 0.05);
        }
        self.base = picks;
    }
}

// ------------------------------------------------------------------ S100

fn lev_trend_atr_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_trend_atr",
            name: "Leveraged-ETF trend with an ATR stop and fast re-entry",
            citation: "LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets (chandelier exit); Wilder (1978), New Concepts in Technical Trading Systems; Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols: (signal index, leveraged ETF on it; QQQ and TQQQ by default, SOXX and SOXL also fit). Enter when the index closes above both its `trend`-bar and `fast`-bar SMAs with its 21-bar vol below `max_vol`, at weight min(1, `target_vol` / the ETF's 21-bar vol), resized when that moves by more than 0.15. Exit when the ETF closes more than `atr_mult` x its own ATR(`atr_n`) below its highest close since entry (a chandelier stop on the 3x fund, which falls three times as fast as the index), when the index closes below the `trend` SMA, or when its vol tops `max_vol`. No cooldown: after any exit the same entry fires again as soon as the index also closes above its highest close of the previous `breakout` bars, so a shake-out costs days, not the rest of the trend. Every weight is also scaled by a drawdown governor: a TIPP floor at 1 - `dd_budget` of the past year's peak equity, exposure (1 - floor / equity) / `dd_budget`, so a losing streak shrinks the position before the budget is gone.",
        },
        with_governor(
            vec![
                p("trend", "Index trend SMA (bars)", 150.0, 50.0, 300.0),
                p("fast", "Index fast SMA (bars)", 20.0, 5.0, 100.0),
                p("atr_n", "ATR period (bars)", 14.0, 5.0, 60.0),
                p("atr_mult", "Stop distance (x ATR of the ETF)", 3.0, 1.0, 8.0),
                p("breakout", "Re-entry breakout (bars, 0 = off)", 10.0, 0.0, 60.0),
                p("target_vol", "Target annual vol", 0.6, 0.1, 2.0),
                p("max_vol", "Out above index 21-bar vol (0 = off)", 0.35, 0.0, 1.0),
            ],
            0.4,
        ),
        &["QQQ", "TQQQ"],
        (2, 2),
    )
}

struct LevTrendAtr {
    p: Params,
    /// Bar the current entry was ordered on.
    entry: Option<usize>,
    /// An exit happened: the next entry needs the breakout.
    exited: bool,
    gov: Governor,
}
impl LevTrendAtr {
    fn new(p: Params) -> Self {
        Self {
            p,
            entry: None,
            exited: false,
            gov: Governor::default(),
        }
    }
}
impl Strategy for LevTrendAtr {
    fn info(&self) -> StrategyInfo {
        lev_trend_atr_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (idx, lev) = (ctx.sym(0), ctx.sym(1));
        let c = ctx.bars(idx).close;
        let n = c.len();
        let trend_n = p.get("trend") as usize;
        let max_vol = p.get("max_vol");
        let m = self.gov.step(ctx.equity(), p.get("dd_budget"));
        let calm = max_vol <= 0.0 || ann_vol(c, 21).is_some_and(|v| v < max_vol);
        let up = n > trend_n && above_sma(c, trend_n);
        let size =
            vol_sized(ctx.bars(lev).close, SIZE_VOL, p.get("target_vol"), 1.0).map(|w| w * m);
        if let Some(at) = self.entry {
            if at < ctx.i && ctx.shares(lev) <= 0.0 {
                // Never filled, or sold by a risk control.
                self.entry = None;
                self.exited = true;
            } else {
                let b = ctx.bars(lev);
                let peak = b.close[at..].iter().copied().fold(f64::MIN, f64::max);
                let stopped = recent_atr(&b, p.get("atr_n") as usize)
                    .is_some_and(|a| b.last() < peak - p.get("atr_mult") * a);
                if at < ctx.i && (stopped || !up || !calm || m <= 0.0) {
                    ctx.set_weight(lev, 0.0);
                    self.entry = None;
                    self.exited = true;
                } else if at < ctx.i {
                    if let Some(w) = size {
                        retarget(ctx, lev, w, 0.15);
                    }
                }
                return;
            }
        }
        let brk = p.get("breakout") as usize;
        let breakout =
            !self.exited || brk == 0 || highest(&c[..n - 1], brk).is_some_and(|h| c[n - 1] > h);
        let fast = above_sma(c, p.get("fast") as usize);
        if let Some(w) = size.filter(|w| *w > 0.0) {
            if up && fast && calm && breakout {
                ctx.set_weight(lev, w);
                self.entry = Some(ctx.i);
                self.exited = false;
            }
        }
    }
}

// ------------------------------------------------------------------ S101

fn lev_dip_contango_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "lev_dip_contango",
                name: "Leveraged dip buyer in an uptrend with VIX contango and a stop",
                citation: "Connors & Alvarez (2009), Short Term Trading Strategies That Work, TradingMarkets; Simon & Campasano (2014), The VIX Futures Basis: Evidence and Trading Strategies, J. Derivatives 21(3); Whaley (2000), The Investor Fear Gauge, JPM 26(3); Cheng & Madhavan (2009), J. Investment Management 7(4)",
                description: "Symbols: (signal index, leveraged ETF on it; SPY and UPRO by default). Buy the ETF when the index's RSI(2) closes below `entry` while the index is above its `trend`-bar SMA, that SMA is higher than `slope` bars ago, and the VIX term structure is in contango (VIX below `term` x VIX3M; with `term` > 0 and no VIX series it never buys). Weight min(1, `target_vol` / the ETF's 21-bar vol). Sell at the next open after RSI(2) closes above `exit_rsi`, after `max_hold` bars, when the index closes `stop` below its close on the signal bar, or when the term structure inverts (VIX above VIX3M). The stop and the inversion exit are what `lev_dip_buyer` lacks: a dip that turns into a crash is cut within days instead of held at 3x until the RSI recovers.",
            },
            vec![
                p("trend", "Index trend SMA (bars)", 200.0, 50.0, 300.0),
                p("slope", "SMA rising over (bars, 0 = off)", 21.0, 0.0, 63.0),
                p("entry", "Buy when RSI(2) <", 10.0, 1.0, 50.0),
                p("exit_rsi", "Sell when RSI(2) >", 70.0, 50.0, 95.0),
                p("max_hold", "Max hold (bars)", 10.0, 1.0, 30.0),
                p("stop", "Index stop below the signal close (0 = off)", 0.05, 0.0, 0.3),
                p("term", "Buy only while VIX < term x VIX3M (0 = off)", 0.95, 0.0, 1.2),
                p("target_vol", "Target annual vol", 0.6, 0.1, 2.0),
            ],
            &["SPY", "UPRO"],
            (2, 2),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct LevDipContango {
    p: Params,
    /// Bar the current entry was ordered on and the index close then.
    entered: Option<(usize, f64)>,
}
impl LevDipContango {
    fn new(p: Params) -> Self {
        Self { p, entered: None }
    }
}
impl Strategy for LevDipContango {
    fn info(&self) -> StrategyInfo {
        lev_dip_contango_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (sig, lev) = (ctx.sym(0), ctx.sym(1));
        let c = ctx.bars(sig).close;
        let last = c[c.len() - 1];
        let term = p.get("term");
        if let Some((at, px)) = self.entered {
            if at < ctx.i && ctx.shares(lev) <= 0.0 {
                self.entered = None;
            } else {
                let age = ctx.i - at;
                let strong = rsi2_at(c, 0).is_some_and(|r| r > p.get("exit_rsi"));
                let stop = p.get("stop");
                let stopped = stop > 0.0 && last < px * (1.0 - stop);
                let inverted = term > 0.0 && !term_ok(ctx, 1.0);
                if age > 0 && (strong || stopped || inverted || age >= p.get("max_hold") as usize) {
                    ctx.set_weight(lev, 0.0);
                    self.entered = None;
                }
                return;
            }
        }
        let trend_n = p.get("trend") as usize;
        let slope = p.get("slope") as usize;
        let rising = slope == 0
            || matches!(
                (sma(c, trend_n), sma_back(c, trend_n, slope)),
                (Some(now), Some(then)) if now > then
            );
        let dip = rsi2_at(c, 0).is_some_and(|r| r < p.get("entry"));
        if !(dip && rising && c.len() > trend_n && above_sma(c, trend_n) && term_ok(ctx, term)) {
            return;
        }
        if let Some(w) = vol_sized(ctx.bars(lev).close, SIZE_VOL, p.get("target_vol"), 1.0) {
            ctx.set_weight(lev, w);
            self.entered = Some((ctx.i, last));
        }
    }
}

// ------------------------------------------------------------------ S102

fn lev_dual_speed_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_dual_speed",
            name: "Dual-speed trend on leveraged ETFs (slow entry, fast exit)",
            citation: "Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Avellaneda & Zhang (2010), SIAM J. Financial Mathematics 1(1)",
            description: "Symbols: pairs of (index, leveraged ETF on it); SPY/UPRO and QQQ/TQQQ by default, each pair with an equal share. A pair enters only on the slow signals: the index above its `slow`-bar SMA, that SMA higher than `slope` bars ago, its `mom`-bar return above cash, and `confirm` straight closes above its `fast`-bar SMA. It exits on the fast signal alone: a close more than `band` below the `fast` SMA (or below the slow one). The ETF's weight is min(1, `target_vol` / its 21-bar vol) / pairs, resized when it moves by more than 0.1. Leaving fast and coming back slowly is asymmetric on purpose: in a crash the first leg down costs the 3x fund a few percent, not the slow average's lag. Every weight is also scaled by a drawdown governor: a TIPP floor at 1 - `dd_budget` of the past year's peak equity, exposure (1 - floor / equity) / `dd_budget`, so a losing streak shrinks the position before the budget is gone.",
        },
        with_governor(
            vec![
                p("slow", "Slow SMA (bars)", 200.0, 50.0, 300.0),
                p("slope", "Slow SMA rising over (bars, 0 = off)", 21.0, 0.0, 63.0),
                p("mom", "Momentum lookback (bars)", 126.0, 21.0, 252.0),
                p("fast", "Fast SMA (bars)", 20.0, 5.0, 100.0),
                p("band", "Exit band below the fast SMA", 0.01, 0.0, 0.05),
                p("confirm", "Closes above the fast SMA to enter", 3.0, 1.0, 10.0),
                p("target_vol", "Target annual vol per pair", 0.6, 0.1, 2.0),
            ],
            0.4,
        ),
        &["SPY", "UPRO", "QQQ", "TQQQ"],
        (2, 20),
    )
}

struct LevDualSpeed(Params, Governor);
impl LevDualSpeed {
    fn new(p: Params) -> Self {
        Self(p, Governor::default())
    }
    /// The slow entry signals on the index closes `c`.
    fn slow_ok(&self, c: &[f64], rate: f64) -> bool {
        let p = &self.0;
        let (slow, slope, mom) = (
            p.get("slow") as usize,
            p.get("slope") as usize,
            p.get("mom") as usize,
        );
        let rising = slope == 0
            || matches!(
                (sma(c, slow), sma_back(c, slow, slope)),
                (Some(now), Some(then)) if now > then
            );
        c.len() > slow
            && above_sma(c, slow)
            && rising
            && ret(c, mom).is_some_and(|r| r > rate * mom as f64 / 252.0)
    }
}
impl Strategy for LevDualSpeed {
    fn info(&self) -> StrategyInfo {
        lev_dual_speed_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let m = self.1.step(ctx.equity(), self.0.get("dd_budget"));
        let p = &self.0;
        let syms = ctx.symbols();
        let pairs = syms.len() / 2;
        let (fast, band) = (p.get("fast") as usize, p.get("band"));
        let confirm = (p.get("confirm") as usize).max(1);
        let slow = p.get("slow") as usize;
        for k in 0..pairs {
            let (idx, lev) = (&syms[2 * k], &syms[2 * k + 1]);
            let c = ctx.bars(idx).close;
            let size = vol_sized(ctx.bars(lev).close, SIZE_VOL, p.get("target_vol"), 1.0)
                .map(|w| w * m / pairs as f64);
            if ctx.shares(lev) > 0.0 {
                let broke = sma(c, fast).is_some_and(|m| c[c.len() - 1] < m * (1.0 - band))
                    || !above_sma(c, slow);
                match size {
                    Some(w) if !broke && w > 0.0 => retarget(ctx, lev, w, 0.1),
                    _ => ctx.set_weight(lev, 0.0),
                }
                continue;
            }
            let confirmed = (0..confirm).all(|b| {
                c.len()
                    .checked_sub(b)
                    .is_some_and(|e| e > 0 && above_sma(&c[..e], fast))
            });
            if let Some(w) = size.filter(|w| *w > 0.0) {
                if confirmed && self.slow_ok(c, ctx.rate()) {
                    ctx.set_weight(lev, w);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ S103

fn lev_risk_parity_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_risk_parity",
            name: "Leveraged risk parity with vol caps and a rates-regime switch",
            citation: "Asness, Frazzini & Pedersen (2012), Leverage Aversion and Risk Parity, FAJ 68(1); Qian (2005), Risk Parity Portfolios, PanAgora; Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Johnson, Pruitt & Stevens (2023), The Stock-Bond Correlation, Annual Review of Financial Economics 15; Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols: the first is the equity sleeve (3x S&P 500 by default), the second the bond sleeve (3x long Treasuries), the rest further diversifiers (2x gold). At each month end every sleeve that closes above its `trend`-bar SMA gets a weight in proportion to 1 / its `vol_window`-bar vol; the bond sleeve also needs its `vol_window`-bar daily-return correlation with the equity sleeve at or below `max_corr` (the rates-regime switch: when stocks and bonds fall together, as in 2022, the bonds are dropped instead of hedging nothing). The book is then scaled to `target_vol` of realised portfolio vol over the same window, each sleeve capped at `max_w` and the total at 100% (no margin; the rest in cash). Between month ends a sleeve that closes below its SMA is sold, and the whole book is resized if its 21-bar vol tops `vol_cap` x `target_vol`.",
        },
        vec![
            p("vol_window", "Vol and correlation window (bars)", 63.0, 21.0, 252.0),
            p("target_vol", "Portfolio target vol (annual)", 0.25, 0.05, 0.6),
            p("max_w", "Max weight per sleeve", 0.6, 0.2, 1.0),
            p("trend", "Per-sleeve trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p(
                "max_corr",
                "Hold bonds only at stock-bond correlation <=",
                0.3,
                -1.0,
                1.0,
            ),
            p("vol_cap", "Resize above vol_cap x target (21-bar vol)", 1.5, 1.0, 4.0),
        ],
        &["UPRO", "TMF", "UGL"],
        (2, 10),
    )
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

fn correlation(a: &[f64], b: &[f64]) -> Option<f64> {
    let n = a.len().min(b.len());
    if n < 3 {
        return None;
    }
    let (a, b) = (&a[a.len() - n..], &b[b.len() - n..]);
    let (ma, mb) = (
        a.iter().sum::<f64>() / n as f64,
        b.iter().sum::<f64>() / n as f64,
    );
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma) * (x - ma);
        sbb += (y - mb) * (y - mb);
    }
    (saa > 0.0 && sbb > 0.0).then(|| sab / (saa * sbb).sqrt())
}

/// Annualised vol of the book `w` (per symbol) over the last `n` bars.
fn book_vol(ctx: &BarContext, w: &BTreeMap<String, f64>, n: usize) -> Option<f64> {
    let mut port: Option<Vec<f64>> = None;
    for (s, x) in w.iter().filter(|(_, x)| **x > 0.0) {
        let r = tail_returns(ctx.bars(s).close, n)?;
        let acc = port.get_or_insert_with(|| vec![0.0; r.len()]);
        for (a, b) in acc.iter_mut().zip(&r) {
            *a += x * b;
        }
    }
    port.map(|r| stdev_sample(&r) * SQRT_252)
}

struct LevRiskParity(Params);
impl LevRiskParity {
    fn new(p: Params) -> Self {
        Self(p)
    }
    fn gated(&self, ctx: &BarContext, s: &str) -> bool {
        let trend_n = self.0.get("trend") as usize;
        let c = ctx.bars(s).close;
        trend_n == 0 || (c.len() > trend_n && above_sma(c, trend_n))
    }
    /// Target weights at this close.
    fn targets(&self, ctx: &BarContext) -> BTreeMap<String, f64> {
        let p = &self.0;
        let syms = ctx.symbols();
        let n = p.get("vol_window") as usize;
        let eq = tail_returns(ctx.bars(&syms[0]).close, n);
        let mut w: BTreeMap<String, f64> = BTreeMap::new();
        for (k, s) in syms.iter().enumerate() {
            let c = ctx.bars(s).close;
            let Some(v) = ann_vol(c, n).filter(|v| *v > 1e-9) else {
                continue;
            };
            if !self.gated(ctx, s) {
                continue;
            }
            if k == 1 {
                let corr = match (&eq, tail_returns(c, n)) {
                    (Some(a), Some(b)) => correlation(a, &b),
                    _ => None,
                };
                if !corr.is_some_and(|x| x <= p.get("max_corr")) {
                    continue;
                }
            }
            w.insert(s.clone(), 1.0 / v);
        }
        let total: f64 = w.values().sum();
        if total <= 0.0 {
            return w;
        }
        w.values_mut().for_each(|x| *x /= total);
        let scale = match book_vol(ctx, &w, n) {
            Some(v) if v > 1e-9 => p.get("target_vol") / v,
            _ => 0.0,
        };
        let max_w = p.get("max_w");
        w.values_mut().for_each(|x| *x = (*x * scale).min(max_w));
        let total: f64 = w.values().sum();
        if total > 1.0 {
            w.values_mut().for_each(|x| *x /= total);
        }
        w
    }
}
impl Strategy for LevRiskParity {
    fn info(&self) -> StrategyInfo {
        lev_risk_parity_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.0;
        let syms = ctx.symbols();
        let held: BTreeMap<String, f64> = syms
            .iter()
            .filter(|s| ctx.shares(s) > 0.0)
            .map(|s| (s.clone(), ctx.weight(s)))
            .collect();
        let hot = !held.is_empty()
            && book_vol(ctx, &held, 21).is_some_and(|v| v > p.get("vol_cap") * p.get("target_vol"));
        if !(rebalance_due(ctx) || hot) {
            for s in held.keys() {
                if !self.gated(ctx, s) {
                    ctx.set_weight(s, 0.0);
                }
            }
            return;
        }
        let w = self.targets(ctx);
        for s in syms {
            retarget(ctx, s, w.get(s).copied().unwrap_or(0.0), 0.03);
        }
    }
}

// ------------------------------------------------------------------ S104

fn beta_momentum_brake_info() -> StrategyInfo {
    let params = with_governor(
        vec![
            p("lookback", "Ranking lookback (bars)", 126.0, 21.0, 252.0),
            p("skip", "Skip recent bars", 5.0, 0.0, 21.0),
            p("top_k", "Names held", 3.0, 1.0, 10.0),
            p("name_vol", "Target vol per name (annual)", 0.4, 0.1, 1.5),
            p(
                "stop_sma",
                "Sell a name below this SMA (0 = off)",
                50.0,
                0.0,
                200.0,
            ),
            p(
                "breadth",
                "Cash while fewer names than this share are above their 200-bar SMA",
                0.5,
                0.0,
                1.0,
            ),
        ],
        0.4,
    );
    equity_info(
        Meta {
            id: "beta_momentum_brake",
            name: "High-beta momentum with per-name vol sizing and a drawdown governor",
            citation: "Jegadeesh & Titman (1993), Returns to Buying Winners and Selling Losers, JF 48(1); Barroso & Santa-Clara (2015), Momentum Has Its Moments, JFE 116(1); Daniel & Moskowitz (2016), Momentum Crashes, JFE 122(2); Grossman & Zhou (1993), Optimal Investment Strategies for Controlling Drawdowns, Mathematical Finance 3(3)",
            description: "At each month end rank the names (large high-beta stocks by default) by the return from `lookback` to `skip` bars ago and hold the `top_k` best that beat cash and close above their `stop_sma` SMA, each at min(1, `name_vol` / its 63-bar vol) / top_k of equity, so a wild name gets less money than a steady one. Checked every bar: a holding that closes below its `stop_sma` SMA is sold; everything is sold while fewer than `breadth` of the names close above their 200-bar SMAs (a market-wide break). A drawdown governor scales every weight: a TIPP floor at 1 - `dd_budget` of the past year's peak equity, exposure (1 - floor / equity) / `dd_budget`, all cash at the floor. The first rebalance after the breadth filter lifts is taken at once, not at the next month end.",
        },
        params,
        &["NVDA", "AMD", "TSLA", "META", "AVGO", "NFLX", "MU", "AMZN"],
        (2, 100),
    )
}

struct BetaMomentumBrake {
    p: Params,
    gov: Governor,
    off: bool,
    /// Weight of each pick before the governor, from the last rebalance.
    base: BTreeMap<String, f64>,
}
impl BetaMomentumBrake {
    fn new(p: Params) -> Self {
        Self {
            p,
            gov: Governor::default(),
            off: true,
            base: BTreeMap::new(),
        }
    }
}
impl Strategy for BetaMomentumBrake {
    fn info(&self) -> StrategyInfo {
        beta_momentum_brake_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let m = self.gov.step(ctx.equity(), p.get("dd_budget"));
        let syms = ctx.symbols();
        let up = syms
            .iter()
            .filter(|s| {
                let c = ctx.bars(s).close;
                c.len() > 200 && above_sma(c, 200)
            })
            .count();
        let breadth_ok = up as f64 >= p.get("breadth") * syms.len() as f64 - 1e-9;
        if m <= 0.0 || !breadth_ok {
            flatten(ctx);
            self.off = true;
            return;
        }
        let stop_n = p.get("stop_sma") as usize;
        if !(rebalance_due(ctx) || self.off) {
            for s in syms {
                if ctx.shares(s) <= 0.0 {
                    continue;
                }
                let w = if above_sma(ctx.bars(s).close, stop_n) {
                    self.base.get(s).copied().unwrap_or(0.0) * m
                } else {
                    0.0
                };
                retarget(ctx, s, w, 0.03);
            }
            return;
        }
        self.off = false;
        let (l, skip) = (p.get("lookback") as usize, p.get("skip") as usize);
        let k = (p.get("top_k") as usize).max(1);
        let cash = ctx.rate() * (l - skip.min(l)) as f64 / 252.0;
        let mut scored: Vec<(String, f64)> = syms
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let n = c.len();
                (n > l && l > skip && above_sma(c, stop_n))
                    .then(|| c[n - 1 - skip] / c[n - 1 - l] - 1.0)
                    .filter(|r| *r > cash)
                    .map(|r| (s.clone(), r))
            })
            .collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let nv = p.get("name_vol");
        let picks: BTreeMap<String, f64> = scored
            .into_iter()
            .take(k)
            .filter_map(|(s, _)| {
                let w = vol_sized(ctx.bars(&s).close, 63, nv, 1.0)? / k as f64;
                Some((s, w))
            })
            .collect();
        for s in syms {
            retarget(ctx, s, picks.get(s).copied().unwrap_or(0.0) * m, 0.03);
        }
        self.base = picks;
    }
}

// ------------------------------------------------------------------ S105

fn itm_leaps_trend_info() -> StrategyInfo {
    make_info(
        Meta {
            id: "itm_leaps_trend",
            name: "Levered deep in-the-money LEAPS calls with a trend filter",
            citation: "McMillan (2002), Options as a Strategic Investment, 4th ed., Prentice Hall; Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4); Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Coval & Shumway (2001), Expected Option Returns, JF 56(3)",
            description: "Hold one deep in-the-money call (`delta`, `dte` days out) on the symbol (QQQ by default) sized for a notional of `exposure` x equity, up to 2x, while the close is above its `slow`-bar SMA, the `fast` SMA is above the slow one and the 21-bar realised vol is below `max_vol`; the rest of the equity earns the cash yield. The premium is capped at `max_premium` of equity, which is the most a crash can take: the calls are closed at the next open when the trend or vol test fails, and their loss can never exceed what was paid. Rolled to a fresh strike and expiry at `roll_dte` days to expiry or after a `roll_move` move in the shares. Long calls only, no puts, no short legs. Synthetic option prices: a hypothesis.",
        },
        StrategyCategory::Options,
        vec![
            p("delta", "Call delta", 0.8, 0.6, 0.95),
            p("dte", "Days to expiry", 300.0, 120.0, 540.0),
            p("roll_dte", "Roll at DTE", 90.0, 20.0, 200.0),
            p("roll_move", "Roll after a price move of", 0.2, 0.05, 0.5),
            p("exposure", "Notional (multiple of equity)", 1.5, 0.5, 2.0),
            p("max_premium", "Premium cap (fraction of equity)", 0.4, 0.05, 0.8),
            p("fast", "Fast SMA (bars)", 50.0, 10.0, 100.0),
            p("slow", "Slow SMA (bars)", 200.0, 100.0, 300.0),
            p("max_vol", "Close above 21-bar vol (0 = off)", 0.35, 0.0, 1.0),
        ],
        &["QQQ"],
        (1, 1),
    )
}

struct ItmLeapsTrend {
    p: Params,
    /// Spot when the current strike was chosen.
    ref_spot: f64,
}
impl ItmLeapsTrend {
    fn new(p: Params) -> Self {
        Self { p, ref_spot: 0.0 }
    }
}
impl Strategy for ItmLeapsTrend {
    fn info(&self) -> StrategyInfo {
        itm_leaps_trend_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let tag = "leapt";
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let spot = c[c.len() - 1];
        let slow = p.get("slow") as usize;
        let trend = match (sma(c, p.get("fast") as usize), sma(c, slow)) {
            (Some(f), Some(s)) => c.len() > slow && spot > s && f > s,
            _ => false,
        };
        let max_vol = p.get("max_vol");
        let calm = max_vol <= 0.0 || ann_vol(c, 21).is_some_and(|v| v < max_vol);
        let want = trend && calm && spot >= MIN_CALL_SPOT;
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
        // debit those units cost (with room for the spread), never above the premium cap.
        let frac = (p.get("exposure") * mid * 1.03 / spot).clamp(0.001, p.get("max_premium"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn governor_scales_with_the_drawdown_and_eases_after_a_year() {
        let mut g = Governor::default();
        assert_eq!(g.step(100.0, 0.4), 1.0);
        // 10% below the peak: (1 - 60 / 90) / 0.4 = 0.83, rounded to 0.8.
        assert_eq!(g.step(90.0, 0.4), 0.8);
        assert_eq!(g.step(75.0, 0.4), 0.5);
        assert_eq!(g.step(60.0, 0.4), 0.0);
        assert_eq!(g.step(50.0, 0.4), 0.0);
        // The peak rolls out of the window: a year at 60 makes 60 the new peak.
        let mut m = 0.0;
        for _ in 0..PEAK_WINDOW {
            m = g.step(60.0, 0.4);
        }
        assert_eq!(m, 1.0);
        // Off.
        assert_eq!(Governor::default().step(1.0, 0.0), 1.0);
    }

    #[test]
    fn term_and_vol_sizing_helpers() {
        let c: Vec<f64> = (0..40)
            .map(|k| 100.0 * if k % 2 == 0 { 1.0 } else { 1.01 })
            .collect();
        let w = vol_sized(&c, SIZE_VOL, 0.1, 1.0).unwrap();
        let v = ann_vol(&c, SIZE_VOL).unwrap();
        assert!((w - 0.1 / v).abs() < 1e-12 && w < 1.0);
        assert_eq!(vol_sized(&c, SIZE_VOL, 100.0, 0.5), Some(0.5));
        assert_eq!(vol_sized(&c[..10], SIZE_VOL, 0.1, 1.0), None);
        assert_eq!(sma_back(&[1.0, 2.0, 3.0, 4.0], 2, 1), Some(2.5));
    }
}
