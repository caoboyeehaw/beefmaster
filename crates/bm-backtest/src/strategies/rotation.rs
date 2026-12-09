//! Cross-sectional stock selection and relative value on baskets of symbols. Long only: the
//! published long-short factor spreads cannot be traded here, so only the long leg is tested.
//! Every ranking uses closes up to the current bar.

use super::equity::rebalance_due;
use super::{equity_info, p, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{highest, month_end_closes, returns, sma, stdev_pop, stdev_sample};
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
        def!(xs_momentum_info, XsMomentum),
        def!(high52_info, High52),
        def!(low_vol_info, LowVol),
        def!(st_reversal_info, StReversal),
        def!(pairs_info, Pairs),
    ]
}

/// Large, liquid US stocks with a long Yahoo history: the default basket of the factor
/// strategies. Survivors by construction (see docs/STRATEGY-LAB.md).
const LARGE_CAPS: &[&str] = &[
    "AAPL", "MSFT", "AMZN", "INTC", "CSCO", "ORCL", "IBM", "QCOM", "TXN", "JPM", "BAC", "WFC",
    "JNJ", "PFE", "MRK", "UNH", "XOM", "CVX", "PG", "KO", "PEP", "WMT", "MCD", "HD", "CAT", "GE",
    "T", "VZ", "DIS", "NKE",
];

fn n_target(frac: f64, n: usize) -> usize {
    ((frac * n as f64).ceil() as usize).clamp(1, n.max(1))
}

/// Equal-weight the `k` best-scored symbols whose score exceeds `floor`; the rest of the
/// equity stays in cash. Does nothing unless every symbol has a score (enough history).
fn hold_best(ctx: &mut BarContext, scored: Vec<(&String, f64)>, k: usize, floor: f64) {
    if scored.len() < ctx.symbols().len() || scored.iter().any(|x| !x.1.is_finite()) {
        return;
    }
    let mut ranked = scored;
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
    let held: Vec<&String> = ranked
        .iter()
        .take(k)
        .filter(|x| x.1 > floor)
        .map(|x| x.0)
        .collect();
    for s in ctx.symbols() {
        let w = if held.contains(&s) {
            1.0 / k as f64
        } else {
            0.0
        };
        ctx.set_weight(s, w);
    }
}

// ------------------------------------------------------------------ S43

fn xs_momentum_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "xs_momentum",
            name: "Cross-sectional momentum (12-1)",
            citation: "Jegadeesh & Titman (1993), Returns to Buying Winners and Selling Losers, JF 48(1)",
            description: "Monthly. Rank the basket by its return over the past 12 months excluding the most recent month (the skip avoids the one-month reversal). Hold the top fraction equal-weight, long only; a pick whose return does not beat cash stays in cash.",
        },
        vec![
            p("lookback_months", "Lookback (months)", 12.0, 3.0, 12.0),
            p("skip_months", "Skip most recent (months)", 1.0, 0.0, 3.0),
            p("top_frac", "Share of the basket held", 0.3, 0.1, 0.5),
        ],
        LARGE_CAPS,
        (5, 100),
    )
}

struct XsMomentum(Params);
impl XsMomentum {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for XsMomentum {
    fn info(&self) -> StrategyInfo {
        xs_momentum_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let (l, skip) = (
            self.0.get("lookback_months") as usize,
            self.0.get("skip_months") as usize,
        );
        if skip >= l {
            return;
        }
        let scored: Vec<(&String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let b = ctx.bars(s);
                let mc = month_end_closes(b.t, b.close);
                (mc.len() > l).then(|| (s, mc[mc.len() - 1 - skip] / mc[mc.len() - 1 - l] - 1.0))
            })
            .collect();
        let cash = ctx.rate() * (l - skip) as f64 / 12.0;
        let k = n_target(self.0.get("top_frac"), ctx.symbols().len());
        hold_best(ctx, scored, k, cash);
    }
}

// ------------------------------------------------------------------ S44

fn high52_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "high52_momentum",
            name: "52-week-high momentum",
            citation: "George & Hwang (2004), The 52-Week High and Momentum Investing, JF 59(5)",
            description: "Monthly. Rank the basket by how close each close is to its trailing 252-day high (current price / high). Stocks near their high keep winning because investors anchor on the high and under-react to good news. Hold the top fraction equal-weight, long only.",
        },
        vec![
            p("window", "High window (days)", 252.0, 126.0, 504.0),
            p("top_frac", "Share of the basket held", 0.3, 0.1, 0.5),
        ],
        LARGE_CAPS,
        (5, 100),
    )
}

struct High52(Params);
impl High52 {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for High52 {
    fn info(&self) -> StrategyInfo {
        high52_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let w = self.0.get("window") as usize;
        let scored: Vec<(&String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                highest(c, w).map(|h| (s, c[c.len() - 1] / h))
            })
            .collect();
        let k = n_target(self.0.get("top_frac"), ctx.symbols().len());
        hold_best(ctx, scored, k, f64::NEG_INFINITY);
    }
}

// ------------------------------------------------------------------ S45

fn low_vol_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "low_vol_stocks",
            name: "Low-volatility stocks",
            citation: "Ang, Hodrick, Xing & Zhang (2006), The Cross-Section of Volatility and Expected Returns, JF 61(1); Baker, Bradley & Wurgler (2011), FAJ 67(1)",
            description: "Monthly. Hold the least volatile fraction of the basket (stdev of daily returns over the window), equal-weight. High-volatility stocks have earned lower, not higher, risk-adjusted returns (leverage constraints and lottery demand), so the quiet names are the better bet.",
        },
        vec![
            p("window", "Volatility window (days)", 252.0, 60.0, 504.0),
            p("top_frac", "Share of the basket held", 0.2, 0.1, 0.5),
        ],
        LARGE_CAPS,
        (5, 100),
    )
}

struct LowVol(Params);
impl LowVol {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for LowVol {
    fn info(&self) -> StrategyInfo {
        low_vol_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let w = self.0.get("window") as usize;
        let scored: Vec<(&String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                (c.len() > w).then(|| (s, -stdev_sample(&returns(&c[c.len() - w - 1..]))))
            })
            .collect();
        let k = n_target(self.0.get("top_frac"), ctx.symbols().len());
        hold_best(ctx, scored, k, f64::NEG_INFINITY);
    }
}

// ------------------------------------------------------------------ S46

fn st_reversal_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "st_reversal",
            name: "Short-term reversal (weekly losers)",
            citation: "Jegadeesh (1990), Evidence of Predictable Behavior of Security Returns, JF 45(3); Lehmann (1990), QJE 105(1)",
            description: "Every N days buy the basket's biggest losers over the last N days (default a week), equal-weight, long only. Liquidity providers earn the reversal; turnover is high, so costs decide the result. Optional filter: only stocks above their 200-day SMA.",
        },
        vec![
            p("lookback", "Loser window (days)", 5.0, 2.0, 21.0),
            p("hold", "Rebalance every (days)", 5.0, 1.0, 21.0),
            p("top_frac", "Share of the basket held", 0.1, 0.05, 0.5),
            p("trend_filter", "Require close > SMA200 (0/1)", 0.0, 0.0, 1.0),
        ],
        LARGE_CAPS,
        (5, 100),
    )
}

struct StReversal {
    p: Params,
    last: Option<usize>,
}
impl StReversal {
    fn new(p: Params) -> Self {
        Self { p, last: None }
    }
}
impl Strategy for StReversal {
    fn info(&self) -> StrategyInfo {
        st_reversal_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if self
            .last
            .is_some_and(|l| ((ctx.i - l) as f64) < self.p.get("hold"))
        {
            return;
        }
        let l = self.p.get("lookback") as usize;
        let trend = self.p.get("trend_filter") > 0.5;
        let scored: Vec<(&String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                if c.len() <= l.max(200) {
                    return None;
                }
                let last = c[c.len() - 1];
                let ok = !trend || sma(c, 200).is_some_and(|m| last > m);
                // A stock failing the filter gets the worst possible score (never held).
                let r = if ok {
                    -(last / c[c.len() - 1 - l] - 1.0)
                } else {
                    -1e9
                };
                Some((s, r))
            })
            .collect();
        self.last = Some(ctx.i);
        let k = n_target(self.p.get("top_frac"), ctx.symbols().len());
        hold_best(ctx, scored, k, -1e8);
    }
}

// ------------------------------------------------------------------ S47

fn pairs_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "pairs_ratio_reversion",
            name: "Pairs ratio reversion (long-only leg)",
            citation: "Gatev, Goetzmann & Rouwenhorst (2006), Pairs Trading: Performance of a Relative-Value Arbitrage Rule, RFS 19(3); Chan (2013), Algorithmic Trading, Wiley, ch. 7 (long-only leg: weak evidence)",
            description: "Two related ETFs. When the log price ratio is more than the entry z-score below its N-day mean, buy the cheap leg; when above, buy the other. Exit when the ratio returns to the mean (or hits the stop z). The published strategy shorts the dear leg; long-only keeps the market exposure the short would have hedged, so this is a rotation, not an arbitrage.",
        },
        vec![
            p("window", "Ratio window (days)", 60.0, 20.0, 250.0),
            p("entry_z", "Enter at |z| above", 2.0, 1.0, 3.5),
            p("exit_z", "Exit when z back inside", 0.0, -0.5, 1.0),
            p("stop_z", "Stop at |z| above (0 = off)", 4.0, 0.0, 6.0),
        ],
        &["EWA", "EWC"],
        (2, 2),
    )
}

struct Pairs(Params);
impl Pairs {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Pairs {
    fn info(&self) -> StrategyInfo {
        pairs_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (a, b) = (ctx.sym(0), ctx.sym(1));
        let (ca, cb) = (ctx.bars(a).close, ctx.bars(b).close);
        let w = self.0.get("window") as usize;
        if ca.len() < w {
            return;
        }
        let n = ca.len();
        let spread: Vec<f64> = (n - w..n).map(|k| (ca[k] / cb[k]).ln()).collect();
        let (Some(m), Some(sd)) = (sma(&spread, w), stdev_pop(&spread, w)) else {
            return;
        };
        if sd < 1e-9 {
            return;
        }
        let z = (spread[w - 1] - m) / sd;
        let (entry, exit, stop) = (
            self.0.get("entry_z"),
            self.0.get("exit_z"),
            self.0.get("stop_z"),
        );
        let (in_a, in_b) = (ctx.shares(a) > 0.0, ctx.shares(b) > 0.0);
        let stopped = stop > 0.0 && z.abs() > stop;
        if in_a {
            // Bought A because it was cheap (z < 0): leave once z has recovered.
            if z >= -exit || stopped {
                ctx.set_weight(a, 0.0);
            }
        } else if in_b {
            if z <= exit || stopped {
                ctx.set_weight(b, 0.0);
            }
        } else if !stopped {
            if z < -entry {
                ctx.set_weight(a, 1.0);
            } else if z > entry {
                ctx.set_weight(b, 1.0);
            }
        }
    }
}
