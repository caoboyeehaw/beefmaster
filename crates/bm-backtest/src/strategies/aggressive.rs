//! Aggressive short-horizon strategies built for the 5%-a-day search (`bm-lab target`, see
//! docs/lab/target-5pct.md): daily top-mover momentum, short-term reversal, breakouts, gap
//! continuation, volatility-managed leveraged-ETF trend, and long calls/puts on the strongest
//! and weakest names. Long only; options are long single legs (defined risk, sized by the
//! debit) priced by the synthetic vol model. Every signal uses closes up to the current bar
//! and fills at the next open, like the rest of the catalog.

use std::collections::{BTreeMap, HashMap};

use super::equity::rebalance_due;
use super::guard::{guarded, with_guard, IndexSyms};
use super::{equity_info, make_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, LegSpec, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{atr, highest, log_returns, lowest, rsi, sma, stdev_sample};
use crate::types::{StrategyCategory, StrategyInfo};
use bm_core::OptionRight::{self, Call, Put};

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
        Def {
            info: daily_momentum_info,
            build: |p| guarded(DailyMomentum::new(p.clone()), &p, IndexSyms::All),
        },
        Def {
            info: daily_reversal_info,
            build: |p| guarded(DailyReversal::new(p.clone()), &p, IndexSyms::All),
        },
        Def {
            info: breakout_runner_info,
            build: |p| guarded(BreakoutRunner::new(p.clone()), &p, IndexSyms::All),
        },
        Def {
            info: gap_go_info,
            build: |p| guarded(GapGo::new(p.clone()), &p, IndexSyms::All),
        },
        def!(levered_trend_info, LeveredTrend),
        Def {
            info: momentum_calls_info,
            build: |p| guarded(TrendOption::new(Call, p.clone()), &p, IndexSyms::All),
        },
        Def {
            info: breakdown_puts_info,
            build: |p| Box::new(TrendOption::new(Put, p)),
        },
        Def {
            info: lev_rotation_info,
            build: |p| guarded(LevRotation::new(p.clone()), &p, IndexSyms::All),
        },
        Def {
            info: lev_dual_momentum_info,
            build: |p| {
                guarded(
                    LevDualMomentum::new(p.clone()),
                    &p,
                    IndexSyms::FirstN("n_risk"),
                )
            },
        },
        def!(high52_breakout_info, High52Breakout),
        def!(lev_dip_buyer_info, LevDipBuyer),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// Liquid leveraged ETFs: the default basket of the aggressive strategies.
const LEVERED: &[&str] = &["TQQQ", "SOXL", "UPRO", "TNA", "TECL", "LABU"];
/// Options are only bought on underlyings at or above this price (the engine's listed strikes
/// are $0.50/$1 apart, too coarse below it).
const MIN_OPTION_SPOT: f64 = 10.0;

/// Return over the last `n` bars, if there is enough history.
fn ret(c: &[f64], n: usize) -> Option<f64> {
    (n > 0 && c.len() > n).then(|| c[c.len() - 1] / c[c.len() - 1 - n] - 1.0)
}

fn above_sma(c: &[f64], n: usize) -> bool {
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
}

fn below_sma(c: &[f64], n: usize) -> bool {
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] < m)
}

/// Hold exactly `picks`, equal weight; orders go out only when the set changes, so an
/// unchanged holding does not pay to rebalance its drift every day.
fn hold_only(ctx: &mut BarContext, picks: &[String]) {
    let syms = ctx.symbols();
    let held: Vec<&String> = syms.iter().filter(|s| ctx.shares(s) > 0.0).collect();
    if held.len() == picks.len() && picks.iter().all(|p| held.contains(&p)) {
        return;
    }
    let w = 1.0 / picks.len().max(1) as f64;
    for s in syms {
        ctx.set_weight(s, if picks.contains(s) { w } else { 0.0 });
    }
}

/// Up to `k` positions of `1/k` equity each, entered from a ranked candidate list and left
/// when `exit` says so. Remembers the bar each one was ordered on.
#[derive(Default)]
struct Slots {
    entered: BTreeMap<String, usize>,
}

impl Slots {
    fn step(
        &mut self,
        ctx: &mut BarContext,
        k: usize,
        mut exit: impl FnMut(&BarContext, &str, usize) -> bool,
        ranked: Vec<String>,
    ) {
        let i = ctx.i;
        // Forget orders that never filled (no cash).
        self.entered.retain(|s, at| *at >= i || ctx.shares(s) > 0.0);
        let leaving: Vec<String> = self
            .entered
            .iter()
            .filter(|(s, at)| **at < i && exit(ctx, s, i - **at))
            .map(|(s, _)| s.clone())
            .collect();
        for s in &leaving {
            ctx.set_weight(s, 0.0);
            self.entered.remove(s);
        }
        let w = 1.0 / k.max(1) as f64;
        for s in ranked {
            if self.entered.len() >= k {
                break;
            }
            if self.entered.contains_key(&s) || leaving.contains(&s) {
                continue;
            }
            ctx.set_weight(&s, w);
            self.entered.insert(s, i);
        }
    }
}

/// `(symbol, score)` sorted by score, best first.
fn ranked(mut v: Vec<(String, f64)>, descending: bool) -> Vec<String> {
    v.retain(|x| x.1.is_finite());
    v.sort_by(|a, b| {
        let o = a.1.total_cmp(&b.1);
        (if descending { o.reverse() } else { o }).then(a.0.cmp(&b.0))
    });
    v.into_iter().map(|x| x.0).collect()
}

// ------------------------------------------------------------------ S62

fn daily_momentum_info() -> StrategyInfo {
    with_guard(equity_info(
        Meta {
            id: "daily_momentum",
            name: "Daily top-mover momentum",
            citation: "Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Jegadeesh & Titman (1993), JF 48(1)",
            description: "Every `hold` bars, rank the basket by its return over the last `lookback` bars and hold the `top_k` strongest equal-weight, fully invested. A pick must have gained at least `min_ret` and (if `sma` > 0) close above its SMA; otherwise its share stays in cash. Concentrated, high turnover: built for the 5%-a-day search.",
        },
        vec![
            p("lookback", "Lookback (bars)", 1.0, 1.0, 60.0),
            p("top_k", "Names held", 1.0, 1.0, 10.0),
            p("min_ret", "Minimum lookback return", 0.0, 0.0, 0.5),
            p("sma", "Trend filter SMA (0 = off)", 0.0, 0.0, 200.0),
            p("hold", "Re-rank every N bars", 1.0, 1.0, 20.0),
        ],
        LEVERED,
        (1, 100),
    ))
}

struct DailyMomentum {
    p: Params,
    bar: usize,
}
impl DailyMomentum {
    fn new(p: Params) -> Self {
        Self { p, bar: 0 }
    }
}
impl Strategy for DailyMomentum {
    fn info(&self) -> StrategyInfo {
        daily_momentum_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let hold = self.p.get("hold").max(1.0) as usize;
        self.bar += 1;
        if !(self.bar - 1).is_multiple_of(hold) {
            return;
        }
        let (l, sma_n) = (self.p.get("lookback") as usize, self.p.get("sma") as usize);
        let k = self.p.get("top_k").max(1.0) as usize;
        let min_ret = self.p.get("min_ret");
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let r = ret(c, l)?;
                (r > 0.0 && r >= min_ret && above_sma(c, sma_n)).then(|| (s.clone(), r))
            })
            .collect();
        let picks: Vec<String> = ranked(scored, true).into_iter().take(k).collect();
        hold_only(ctx, &picks);
    }
}

// ------------------------------------------------------------------ S63

fn daily_reversal_info() -> StrategyInfo {
    with_guard(equity_info(
        Meta {
            id: "daily_reversal",
            name: "Short-term reversal on the biggest losers",
            citation: "Lehmann (1990), Fads, Martingales, and Market Efficiency, QJE 105(1); Nagel (2012), Evaporating Liquidity, RFS 25(7)",
            description: "Buy the `top_k` names that fell the most over the last `lookback` bars, if the drop is at least `min_drop` and (if `sma` > 0) the name still closes above its long SMA; each takes 1/top_k of equity and is sold after `hold` bars. Liquidity providers earn the bounce after forced selling.",
        },
        vec![
            p("lookback", "Lookback (bars)", 1.0, 1.0, 20.0),
            p("top_k", "Names held", 1.0, 1.0, 10.0),
            p("min_drop", "Minimum drop", 0.05, 0.0, 0.5),
            p("hold", "Hold (bars)", 2.0, 1.0, 20.0),
            p("sma", "Regime SMA (0 = off)", 0.0, 0.0, 200.0),
        ],
        LEVERED,
        (1, 100),
    ))
}

struct DailyReversal {
    p: Params,
    slots: Slots,
}
impl DailyReversal {
    fn new(p: Params) -> Self {
        Self {
            p,
            slots: Slots::default(),
        }
    }
}
impl Strategy for DailyReversal {
    fn info(&self) -> StrategyInfo {
        daily_reversal_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (l, sma_n) = (self.p.get("lookback") as usize, self.p.get("sma") as usize);
        let (k, hold) = (self.p.get("top_k") as usize, self.p.get("hold") as usize);
        let min_drop = self.p.get("min_drop");
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let r = ret(c, l)?;
                (r <= -min_drop && above_sma(c, sma_n)).then(|| (s.clone(), r))
            })
            .collect();
        self.slots
            .step(ctx, k, |_, _, age| age >= hold, ranked(scored, false));
    }
}

// ------------------------------------------------------------------ S64

fn breakout_runner_info() -> StrategyInfo {
    with_guard(equity_info(
        Meta {
            id: "breakout_runner",
            name: "Short-window breakout runner",
            citation: "Brock, Lakonishok & LeBaron (1992), Simple Technical Trading Rules, JF 47(5); George & Hwang (2004), JF 59(5)",
            description: "Buy a name that closes above its highest close of the previous `window` bars on a day it gained at least `min_ret` (strongest day first, up to `top_k` names at 1/top_k each). Sell when it closes below the lowest close of the previous `exit_window` bars or after `max_hold` bars.",
        },
        vec![
            p("window", "Breakout window (bars)", 20.0, 3.0, 252.0),
            p("min_ret", "Minimum breakout-day gain", 0.0, 0.0, 0.5),
            p("exit_window", "Trailing exit window (bars)", 5.0, 2.0, 60.0),
            p("max_hold", "Max hold (bars)", 20.0, 1.0, 120.0),
            p("top_k", "Names held", 1.0, 1.0, 10.0),
        ],
        LEVERED,
        (1, 100),
    ))
}

struct BreakoutRunner {
    p: Params,
    slots: Slots,
}
impl BreakoutRunner {
    fn new(p: Params) -> Self {
        Self {
            p,
            slots: Slots::default(),
        }
    }
}
impl Strategy for BreakoutRunner {
    fn info(&self) -> StrategyInfo {
        breakout_runner_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (w, ew) = (
            self.p.get("window") as usize,
            self.p.get("exit_window") as usize,
        );
        let (k, max_hold) = (
            self.p.get("top_k") as usize,
            self.p.get("max_hold") as usize,
        );
        let min_ret = self.p.get("min_ret");
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let prev = &c[..c.len().saturating_sub(1)];
                let hi = highest(prev, w)?;
                let r = ret(c, 1)?;
                (c[c.len() - 1] > hi && r >= min_ret).then(|| (s.clone(), r))
            })
            .collect();
        let exit = |ctx: &BarContext, s: &str, age: usize| {
            let c = ctx.bars(s).close;
            let prev = &c[..c.len().saturating_sub(1)];
            age >= max_hold || lowest(prev, ew).is_some_and(|lo| c[c.len() - 1] < lo)
        };
        self.slots.step(ctx, k, exit, ranked(scored, true));
    }
}

// ------------------------------------------------------------------ S65

fn gap_go_info() -> StrategyInfo {
    with_guard(equity_info(
        Meta {
            id: "gap_go",
            name: "Gap and go / gap-down recovery",
            citation: "Lou, Polk & Skouras (2019), A Tug of War: Overnight Versus Intraday Expected Returns, JFE 134(1)",
            description: "Today's gap is open / previous close - 1. With `direction` 1, buy names that gapped up at least `min_gap` and still closed above the open (the gap held); with -1, names that gapped down at least `min_gap` but closed above the open (buyers stepped in). Biggest gap first, up to `top_k` names at 1/top_k each, bought at the next open and sold after `hold` bars.",
        },
        vec![
            p("direction", "1 = gap up held, -1 = gap down recovered", 1.0, -1.0, 1.0),
            p("min_gap", "Minimum gap", 0.03, 0.0, 0.5),
            p("hold", "Hold (bars)", 1.0, 1.0, 20.0),
            p("top_k", "Names held", 1.0, 1.0, 10.0),
        ],
        LEVERED,
        (1, 100),
    ))
}

struct GapGo {
    p: Params,
    slots: Slots,
}
impl GapGo {
    fn new(p: Params) -> Self {
        Self {
            p,
            slots: Slots::default(),
        }
    }
}
impl Strategy for GapGo {
    fn info(&self) -> StrategyInfo {
        gap_go_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let up = self.p.get("direction") >= 0.0;
        let min_gap = self.p.get("min_gap");
        let (k, hold) = (self.p.get("top_k") as usize, self.p.get("hold") as usize);
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let b = ctx.bars(s);
                let n = b.len();
                if n < 2 {
                    return None;
                }
                let gap = b.open[n - 1] / b.close[n - 2] - 1.0;
                let held = b.close[n - 1] > b.open[n - 1];
                let hit = if up { gap >= min_gap } else { gap <= -min_gap };
                (hit && held).then(|| (s.clone(), gap.abs()))
            })
            .collect();
        self.slots
            .step(ctx, k, |_, _, age| age >= hold, ranked(scored, true));
    }
}

// ------------------------------------------------------------------ S66

fn levered_trend_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "levered_trend",
            name: "Volatility-managed leveraged-ETF trend",
            citation: "Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Faber (2007), A Quantitative Approach to Tactical Asset Allocation",
            description: "Symbols: (signal index, leveraged ETF). While the index closes above its `sma` and its `lookback`-bar return is positive, hold the leveraged ETF at weight min(1, target_vol / its 20-bar realised vol); otherwise cash. Rebalances only when the weight moves by more than 0.1.",
        },
        vec![
            p("sma", "Trend SMA (bars)", 20.0, 2.0, 200.0),
            p("lookback", "Momentum lookback (bars)", 5.0, 1.0, 120.0),
            p("target_vol", "Target annual vol", 1.0, 0.1, 5.0),
        ],
        &["QQQ", "TQQQ"],
        (2, 2),
    )
}

struct LeveredTrend(Params);
impl LeveredTrend {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for LeveredTrend {
    fn info(&self) -> StrategyInfo {
        levered_trend_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (sig, lev) = (ctx.sym(0), ctx.sym(1));
        let c = ctx.bars(sig).close;
        let on = above_sma(c, self.0.get("sma") as usize)
            && ret(c, self.0.get("lookback") as usize).is_some_and(|r| r > 0.0);
        let lc = ctx.bars(lev).close;
        let rv = if lc.len() > 21 {
            stdev_sample(&log_returns(&lc[lc.len() - 21..])) * 252f64.sqrt()
        } else {
            f64::NAN
        };
        let w = if on && rv.is_finite() && rv > 0.0 {
            (self.0.get("target_vol") / rv).min(1.0)
        } else {
            0.0
        };
        let cur = ctx.weight(lev);
        if (w == 0.0 && cur > 0.0) || (w - cur).abs() > 0.1 {
            ctx.set_weight(lev, w);
        }
    }
}

// ------------------------------------------------------------------ options shared

fn trend_option_params() -> Vec<crate::types::ParamSpec> {
    vec![
        p("lookback", "Ranking lookback (bars)", 5.0, 1.0, 60.0),
        p("sma", "Trend SMA (0 = off)", 20.0, 0.0, 200.0),
        p("min_ret", "Minimum |lookback return|", 0.0, 0.0, 0.5),
        p("delta", "Option delta", 0.5, 0.05, 0.9),
        p("dte", "Days to expiry", 14.0, 1.0, 90.0),
        p(
            "risk_pct",
            "Debit per trade (fraction of equity)",
            0.1,
            0.01,
            1.0,
        ),
        p(
            "profit_take",
            "Close at gain (multiple of debit)",
            1.0,
            0.1,
            10.0,
        ),
        p(
            "stop",
            "Close at loss (fraction of debit, 1 = never)",
            0.5,
            0.1,
            1.0,
        ),
        p("hold", "Max hold (bars)", 5.0, 1.0, 60.0),
    ]
}

fn trend_option_info(m: Meta) -> StrategyInfo {
    make_info(
        m,
        StrategyCategory::Options,
        trend_option_params(),
        LEVERED,
        (1, 100),
    )
}

/// Long one option on the basket's strongest (calls) or weakest (puts) name, one position at
/// a time, sized so the debit is `risk_pct` of equity.
struct TrendOption {
    right: OptionRight,
    p: Params,
    /// Bar each open combo was first seen on.
    seen: HashMap<u64, usize>,
}
impl TrendOption {
    fn new(right: OptionRight, p: Params) -> Self {
        Self {
            right,
            p,
            seen: HashMap::new(),
        }
    }
    fn tag(&self) -> &'static str {
        if self.right == Call {
            "momentum_call"
        } else {
            "breakdown_put"
        }
    }
}
impl Strategy for TrendOption {
    fn info(&self) -> StrategyInfo {
        if self.right == Call {
            momentum_calls_info()
        } else {
            breakdown_puts_info()
        }
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let tag = self.tag();
        let mine: Vec<_> = ctx.combos().into_iter().filter(|c| c.tag == tag).collect();
        self.seen.retain(|id, _| mine.iter().any(|c| c.id == *id));
        let mut open = false;
        for c in &mine {
            let at = *self.seen.entry(c.id).or_insert(ctx.i);
            let debit = (-c.entry_cash).max(1e-9);
            let age = ctx.i - at + 1;
            if c.pnl >= p.get("profit_take") * debit
                || c.pnl <= -p.get("stop") * debit
                || age >= p.get("hold") as usize
                || c.days_to_expiry <= 1.0
            {
                ctx.close_combo(c.id);
            } else {
                open = true;
            }
        }
        if open {
            return;
        }
        let (l, sma_n) = (p.get("lookback") as usize, p.get("sma") as usize);
        let min_ret = p.get("min_ret");
        let call = self.right == Call;
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let r = ret(c, l)?;
                let ok = if call {
                    r > 0.0 && r >= min_ret && above_sma(c, sma_n)
                } else {
                    r < 0.0 && r <= -min_ret && below_sma(c, sma_n)
                };
                (ok && c[c.len() - 1] >= MIN_OPTION_SPOT).then(|| (s.clone(), r))
            })
            .collect();
        let Some(sym) = ranked(scored, call).into_iter().next() else {
            return;
        };
        let dte = p.get("dte") as u32;
        let k = ctx.strike_for_delta(&sym, self.right, p.get("delta"), dte);
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym,
            legs: vec![LegSpec {
                right: self.right,
                strike: k,
                qty: 1.0,
                extra_days: 0,
            }],
            dte,
            sizing: Sizing::MaxLossPct(p.get("risk_pct")),
        });
    }
}

// ------------------------------------------------------------------ S67

fn momentum_calls_info() -> StrategyInfo {
    with_guard(trend_option_info(Meta {
        id: "momentum_calls",
        name: "Long calls on the strongest name",
        citation: "Coval & Shumway (2001), Expected Option Returns, JF 56(3); Jegadeesh & Titman (1993), JF 48(1)",
        description: "Buy one call (chosen delta and expiry) on the basket's best `lookback`-bar performer that is above its SMA, with the debit sized to `risk_pct` of equity. Close at a gain of `profit_take` x debit, a loss of `stop` x debit, after `hold` bars, or a day before expiry. One position at a time. Prices are synthetic (vol model, not quotes): short-dated out-of-the-money results are the most model-sensitive.",
    }))
}

// ------------------------------------------------------------------ S68

fn breakdown_puts_info() -> StrategyInfo {
    trend_option_info(Meta {
        id: "breakdown_puts",
        name: "Long puts on the weakest name",
        citation: "Coval & Shumway (2001), Expected Option Returns, JF 56(3); Moskowitz, Ooi & Pedersen (2012), JFE 104(2)",
        description: "Mirror of momentum_calls: buy one put on the basket's worst `lookback`-bar performer that is below its SMA, debit sized to `risk_pct` of equity, same exits. Defined risk (the debit). Prices are synthetic (vol model, not quotes): short-dated out-of-the-money results are the most model-sensitive.",
    })
}

// ------------------------------------------------------------------ S69

fn lev_rotation_info() -> StrategyInfo {
    with_guard(with_aux(
        equity_info(
            Meta {
                id: "lev_rotation",
                name: "Leveraged-ETF rotation with trend and VIX filters",
                citation: "Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Whaley (2000), The Investor Fear Gauge, JPM 26(3); Cheng & Madhavan (2009), The Dynamics of Leveraged and Inverse ETFs, J. Investment Management 7(4)",
                description: "Every `hold` bars, rank the basket (3x ETFs by default) by `lookback`-bar return and hold the `top_k` strongest at 1/top_k of equity each. A name qualifies only if it gained over the lookback and closes above its own `sma`-bar SMA, and nothing is held while the VIX closes above `vix_max`. Checked every bar: a holding that closes below its SMA, or a VIX close above the cap, is sold at the next open and its slot waits in cash until the next re-rank. With `vix_max` > 0 and no ^VIX series it stays in cash. Leveraged ETFs decay in sideways markets and can gap through any filter in a crash week: the filters are exits, not insurance.",
            },
            vec![
                p("lookback", "Ranking lookback (bars)", 63.0, 5.0, 252.0),
                p("sma", "Own trend SMA (0 = off)", 50.0, 0.0, 250.0),
                p("vix_max", "Hold only while VIX <= (0 = off)", 30.0, 0.0, 80.0),
                p("hold", "Re-rank every N bars", 5.0, 1.0, 63.0),
                p("top_k", "Names held", 1.0, 1.0, 5.0),
            ],
            LEVERED,
            (1, 100),
        ),
        &["^VIX"],
    ))
}

struct LevRotation {
    p: Params,
    bar: usize,
}
impl LevRotation {
    fn new(p: Params) -> Self {
        Self { p, bar: 0 }
    }
}
impl Strategy for LevRotation {
    fn info(&self) -> StrategyInfo {
        lev_rotation_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (l, sma_n) = (p.get("lookback") as usize, p.get("sma") as usize);
        let k = p.get("top_k").max(1.0) as usize;
        let vix_max = p.get("vix_max");
        let vix_ok = vix_max <= 0.0 || ctx.aux("^VIX").is_some_and(|v| v <= vix_max);
        let rerank = self.bar.is_multiple_of(p.get("hold").max(1.0) as usize);
        self.bar += 1;
        let held: Vec<String> = ctx
            .symbols()
            .iter()
            .filter(|s| ctx.shares(s) > 0.0)
            .cloned()
            .collect();
        if !vix_ok {
            for s in &held {
                ctx.set_weight(s, 0.0);
            }
            return;
        }
        if !rerank {
            for s in &held {
                if !above_sma(ctx.bars(s).close, sma_n) {
                    ctx.set_weight(s, 0.0);
                }
            }
            return;
        }
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let r = ret(c, l)?;
                (r > 0.0 && above_sma(c, sma_n)).then(|| (s.clone(), r))
            })
            .collect();
        let picks: Vec<String> = ranked(scored, true).into_iter().take(k).collect();
        if held.len() == picks.len() && picks.iter().all(|x| held.contains(x)) {
            return;
        }
        let w = 1.0 / k as f64;
        for s in ctx.symbols() {
            ctx.set_weight(s, if picks.contains(s) { w } else { 0.0 });
        }
    }
}

// ------------------------------------------------------------------ S70

fn lev_dual_momentum_info() -> StrategyInfo {
    with_guard(equity_info(
        Meta {
            id: "lev_dual_momentum",
            name: "Leveraged dual momentum (3x equity vs Treasuries vs cash)",
            citation: "Antonacci (2014), Dual Momentum Investing, McGraw-Hill; Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Asness, Moskowitz & Pedersen (2013), Value and Momentum Everywhere, JF 68(3)",
            description: "Symbols: the first `n_risk` are risk assets (3x equity ETFs by default), the rest defensive (3x and plain long Treasuries by default). At each month end hold, fully invested, the risk asset with the best `lookback`-bar return if it beats cash over the same span (and, with `sma` > 0, closes above its SMA); otherwise the best defensive asset if it beats cash; otherwise cash. With `sma` > 0 the SMA is also checked every bar and a failing risk asset is swapped at the next open. Absolute momentum on the bonds matters: leveraged Treasuries fell about 90% from 2020 to 2023.",
        },
        vec![
            p("lookback", "Momentum lookback (bars)", 126.0, 21.0, 252.0),
            p("n_risk", "Risk assets (first N symbols)", 2.0, 1.0, 10.0),
            p("sma", "Risk-asset trend SMA (0 = off)", 0.0, 0.0, 250.0),
        ],
        &["TQQQ", "UPRO", "TMF", "TLT"],
        (2, 20),
    ))
}

struct LevDualMomentum(Params);
impl LevDualMomentum {
    fn new(p: Params) -> Self {
        Self(p)
    }
    /// The asset to hold now, or `None` for cash.
    fn choose(&self, ctx: &BarContext) -> Option<String> {
        let l = self.0.get("lookback") as usize;
        let sma_n = self.0.get("sma") as usize;
        let n_risk = (self.0.get("n_risk") as usize).min(ctx.symbols().len());
        let cash = ctx.rate() * l as f64 / 252.0;
        let (risk, safe) = ctx.symbols().split_at(n_risk);
        let best = |set: &[String], trend: bool| {
            let scored: Vec<(String, f64)> = set
                .iter()
                .filter_map(|s| {
                    let c = ctx.bars(s).close;
                    let r = ret(c, l)?;
                    (r > cash && (!trend || above_sma(c, sma_n))).then(|| (s.clone(), r))
                })
                .collect();
            ranked(scored, true).into_iter().next()
        };
        best(risk, true).or_else(|| best(safe, false))
    }
}
impl Strategy for LevDualMomentum {
    fn info(&self) -> StrategyInfo {
        lev_dual_momentum_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let n_risk = (self.0.get("n_risk") as usize).min(ctx.symbols().len());
        let sma_n = self.0.get("sma") as usize;
        let held: Vec<String> = ctx
            .symbols()
            .iter()
            .filter(|s| ctx.shares(s) > 0.0)
            .cloned()
            .collect();
        let broken = sma_n > 0
            && held.iter().any(|s| {
                ctx.symbols()[..n_risk].contains(s) && !above_sma(ctx.bars(s).close, sma_n)
            });
        if !(rebalance_due(ctx) || broken) {
            return;
        }
        let pick = self.choose(ctx);
        if held.len() == usize::from(pick.is_some())
            && pick.as_ref().is_none_or(|x| held.contains(x))
        {
            return;
        }
        for s in ctx.symbols() {
            ctx.set_weight(s, if pick.as_ref() == Some(s) { 1.0 } else { 0.0 });
        }
    }
}

// ------------------------------------------------------------------ S71

fn high52_breakout_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "high52_breakout_atr",
            name: "52-week-high breakout with an ATR trailing stop",
            citation: "George & Hwang (2004), The 52-Week High and Momentum Investing, JF 59(5); Wilder (1978), New Concepts in Technical Trading Systems; LeBeau & Lucas (1992), Technical Traders Guide to Computer Analysis of the Futures Markets (chandelier exit)",
            description: "Buy a name on the close that sets a new `window`-bar closing high, strongest 63-bar return first, up to `top_k` names at 1/top_k of equity each (the rest waits in cash). Each holding is sold when it closes more than `atr_mult` x ATR(`atr_n`) below its highest close since entry (a chandelier stop), or after `max_hold` bars if that is set. Built for high-beta names: expect many small stopped-out losses and a few long runs. ATR is Wilder's, seeded on the last 4 x `atr_n` bars.",
        },
        vec![
            p("window", "New-high window (bars)", 252.0, 20.0, 504.0),
            p("atr_n", "ATR period (bars)", 14.0, 5.0, 60.0),
            p("atr_mult", "Stop distance (x ATR)", 3.0, 1.0, 8.0),
            p("top_k", "Names held", 3.0, 1.0, 10.0),
            p("max_hold", "Max hold (bars, 0 = no limit)", 0.0, 0.0, 504.0),
        ],
        &["NVDA", "AMD", "TSLA", "META", "AVGO", "NFLX", "MU", "AMZN"],
        (1, 100),
    )
}

/// Wilder ATR over the last `4 n` bars (bounded work per bar; the seed is the window's mean).
fn recent_atr(ctx: &BarContext, s: &str, n: usize) -> Option<f64> {
    let b = ctx.bars(s);
    let from = b.len().saturating_sub(4 * n + 1);
    atr(&b.high[from..], &b.low[from..], &b.close[from..], n)
}

struct High52Breakout {
    p: Params,
    slots: Slots,
}
impl High52Breakout {
    fn new(p: Params) -> Self {
        Self {
            p,
            slots: Slots::default(),
        }
    }
}
impl Strategy for High52Breakout {
    fn info(&self) -> StrategyInfo {
        high52_breakout_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (w, an) = (p.get("window") as usize, p.get("atr_n") as usize);
        let (k, max_hold) = (p.get("top_k") as usize, p.get("max_hold") as usize);
        let mult = p.get("atr_mult");
        let scored: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                let hi = highest(&c[..c.len().saturating_sub(1)], w)?;
                (c[c.len() - 1] > hi).then(|| (s.clone(), ret(c, 63).unwrap_or(0.0)))
            })
            .collect();
        let exit = |ctx: &BarContext, s: &str, age: usize| {
            let c = ctx.bars(s).close;
            let n = c.len();
            let peak = c[n - 1 - age.min(n - 1)..]
                .iter()
                .copied()
                .fold(f64::MIN, f64::max);
            (max_hold > 0 && age >= max_hold)
                || recent_atr(ctx, s, an).is_some_and(|a| c[n - 1] < peak - mult * a)
        };
        self.slots.step(ctx, k, exit, ranked(scored, true));
    }
}

// ------------------------------------------------------------------ S72

fn lev_dip_buyer_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "lev_dip_buyer",
            name: "Leveraged-ETF dip buyer in an uptrend (RSI-2)",
            citation: "Connors & Alvarez (2009), Short Term Trading Strategies That Work, TradingMarkets; Lehmann (1990), Fads, Martingales, and Market Efficiency, QJE 105(1); Cheng & Madhavan (2009), J. Investment Management 7(4)",
            description: "Symbols: (signal index, leveraged ETF). While the index closes above its `trend`-bar SMA, buy the leveraged ETF with all equity when the index's 2-day RSI, averaged over the last `days` closes, falls below `entry`. Sell at the next open after the index's RSI(2) closes above `exit_rsi` or after `max_hold` bars. No stop: a dip that keeps falling is held until the RSI recovers or time runs out, at 3x. RSI is Wilder's, seeded on the last 30 bars.",
        },
        vec![
            p("trend", "Index trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("days", "RSI(2) averaged over (bars)", 2.0, 1.0, 5.0),
            p("entry", "Buy when average RSI(2) <", 15.0, 1.0, 50.0),
            p("exit_rsi", "Sell when RSI(2) >", 70.0, 50.0, 95.0),
            p("max_hold", "Max hold (bars)", 10.0, 1.0, 30.0),
        ],
        &["QQQ", "TQQQ"],
        (2, 2),
    )
}

/// RSI(2) of the close `back` bars ago, from a 30-bar tail.
fn rsi2_at(c: &[f64], back: usize) -> Option<f64> {
    let end = c.len().checked_sub(back)?;
    rsi(&c[end.saturating_sub(30)..end], 2)
}

struct LevDipBuyer {
    p: Params,
    /// Bar the current entry was ordered on.
    entered: Option<usize>,
}
impl LevDipBuyer {
    fn new(p: Params) -> Self {
        Self { p, entered: None }
    }
}
impl Strategy for LevDipBuyer {
    fn info(&self) -> StrategyInfo {
        lev_dip_buyer_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let p = &self.p;
        let (sig, lev) = (ctx.sym(0), ctx.sym(1));
        let c = ctx.bars(sig).close;
        if let Some(at) = self.entered {
            if at < ctx.i && ctx.shares(lev) <= 0.0 {
                // Never filled, or sold by a risk control.
                self.entered = None;
            } else {
                let age = ctx.i - at;
                let strong = rsi2_at(c, 0).is_some_and(|r| r > p.get("exit_rsi"));
                if age > 0 && (strong || age >= p.get("max_hold") as usize) {
                    ctx.set_weight(lev, 0.0);
                    self.entered = None;
                }
                return;
            }
        }
        let days = p.get("days").max(1.0) as usize;
        let rs: Vec<f64> = (0..days).filter_map(|b| rsi2_at(c, b)).collect();
        if rs.len() < days || !above_sma(c, p.get("trend") as usize) {
            return;
        }
        if rs.iter().sum::<f64>() / (days as f64) < p.get("entry") {
            ctx.set_weight(lev, 1.0);
            self.entered = Some(ctx.i);
        }
    }
}
