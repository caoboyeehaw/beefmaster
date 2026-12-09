//! Equity and ETF strategies (all backtestable on free daily bars).

use super::{equity_info, p, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{
    atr, ema_series, highest, lowest, month_end_closes, returns, rsi, sma, stdev_pop, stdev_sample,
};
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
        def!(buy_hold_info, BuyHold),
        def!(equal_weight_info, EqualWeight),
        def!(sixty_forty_info, SixtyForty),
        def!(permanent_info, Permanent),
        def!(faber_info, Faber),
        def!(dual_momentum_info, DualMomentum),
        def!(risk_parity_info, RiskParity),
        def!(vol_target_info, VolTarget),
        def!(golden_cross_info, GoldenCross),
        def!(macd_info, Macd),
        def!(donchian_info, Donchian),
        def!(tsmom_info, Tsmom),
        def!(sector_rotation_info, SectorRotation),
        def!(rsi2_info, Rsi2),
        def!(bollinger_info, Bollinger),
        def!(turn_of_month_info, TurnOfMonth),
        def!(sell_in_may_info, SellInMay),
    ]
}

/// First traded bar or last trading day of a month.
pub(super) fn rebalance_due(ctx: &BarContext) -> bool {
    ctx.first || ctx.is_month_end()
}

/// Hold `sym` fully when `want`, otherwise be flat. Only queues an order on a change.
pub(super) fn go(ctx: &mut BarContext, sym: &str, want: bool) {
    if want != (ctx.shares(sym) > 0.0) {
        ctx.set_weight(sym, if want { 1.0 } else { 0.0 });
    }
}

/// Trailing `months` return from month-end closes, or `None` without enough history.
pub(super) fn month_return(ctx: &BarContext, sym: &str, months: usize) -> Option<f64> {
    let b = ctx.bars(sym);
    let mc = month_end_closes(b.t, b.close);
    (mc.len() > months).then(|| mc[mc.len() - 1] / mc[mc.len() - 1 - months] - 1.0)
}

// ------------------------------------------------------------------ S01

fn buy_hold_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "buy_hold",
            name: "Buy and hold",
            citation: "Sharpe (1991), The Arithmetic of Active Management, FAJ 47(1)",
            description: "Buy the first symbol on day one and hold with dividends reinvested (adjusted prices). The yardstick every other strategy must beat.",
        },
        vec![],
        &["SPY"],
        (1, 1),
    )
}

struct BuyHold;
impl BuyHold {
    fn new(_: Params) -> Self {
        Self
    }
}
impl Strategy for BuyHold {
    fn info(&self) -> StrategyInfo {
        buy_hold_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if ctx.first {
            ctx.set_weight(ctx.sym(0), 1.0);
        }
    }
}

// ------------------------------------------------------------------ S02

fn equal_weight_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "equal_weight",
            name: "Equal-weight (1/N) monthly rebalance",
            citation: "DeMiguel, Garlappi & Uppal (2009), Optimal Versus Naive Diversification, RFS 22(5)",
            description: "Hold 1/N of each symbol and rebalance at every month end. A survivorship-prone universe flatters it; the default is ETFs.",
        },
        vec![],
        &["SPY", "EFA", "IEF", "VNQ", "GLD"],
        (1, 20),
    )
}

struct EqualWeight;
impl EqualWeight {
    fn new(_: Params) -> Self {
        Self
    }
}
impl Strategy for EqualWeight {
    fn info(&self) -> StrategyInfo {
        equal_weight_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if rebalance_due(ctx) {
            let w = 1.0 / ctx.symbols().len() as f64;
            for s in ctx.symbols() {
                ctx.set_weight(s, w);
            }
        }
    }
}

// ------------------------------------------------------------------ S03

fn sixty_forty_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "sixty_forty",
            name: "60/40 stocks and bonds",
            citation: "Ilmanen (2011), Expected Returns, Wiley",
            description: "Hold the stock symbol and the bond symbol at 60/40 and rebalance monthly. Bond proxy defaults to TLT (from 2002).",
        },
        vec![p("stock_weight", "Stock weight", 0.6, 0.0, 1.0)],
        &["SPY", "TLT"],
        (2, 2),
    )
}

struct SixtyForty(Params);
impl SixtyForty {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for SixtyForty {
    fn info(&self) -> StrategyInfo {
        sixty_forty_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if rebalance_due(ctx) {
            let w = self.0.get("stock_weight");
            ctx.set_weight(ctx.sym(0), w);
            ctx.set_weight(ctx.sym(1), 1.0 - w);
        }
    }
}

// ------------------------------------------------------------------ S04

fn permanent_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "permanent_portfolio",
            name: "Permanent Portfolio",
            citation: "Browne (1987), Why the Best-Laid Investment Plans Usually Go Wrong",
            description: "Hold equal parts stocks, long bonds, gold and short-term Treasuries; rebalance every N months (default annually).",
        },
        vec![p("rebalance_months", "Rebalance every (months)", 12.0, 1.0, 24.0)],
        &["SPY", "TLT", "GLD", "SHY"],
        (1, 20),
    )
}

struct Permanent {
    p: Params,
    months: u32,
}
impl Permanent {
    fn new(p: Params) -> Self {
        Self { p, months: 0 }
    }
}
impl Strategy for Permanent {
    fn info(&self) -> StrategyInfo {
        permanent_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let due = ctx.first
            || (ctx.is_month_end() && {
                self.months += 1;
                self.months as f64 >= self.p.get("rebalance_months")
            });
        if due {
            self.months = 0;
            let w = 1.0 / ctx.symbols().len() as f64;
            for s in ctx.symbols() {
                ctx.set_weight(s, w);
            }
        }
    }
}

// ------------------------------------------------------------------ S05

fn faber_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "faber_gtaa",
            name: "Faber 10-month SMA timing (GTAA)",
            citation: "Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4)",
            description: "Equal sleeves; at each month end a sleeve is held only if its month-end price is above its N-month SMA of month-end prices, otherwise that sleeve sits in cash.",
        },
        vec![p("lookback_months", "SMA lookback (months)", 10.0, 6.0, 12.0)],
        &["VTI", "EFA", "IEF", "VNQ", "DBC"],
        (1, 20),
    )
}

struct Faber(Params);
impl Faber {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Faber {
    fn info(&self) -> StrategyInfo {
        faber_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let l = self.0.get("lookback_months") as usize;
        let n = ctx.symbols().len() as f64;
        let mut want = Vec::new();
        for s in ctx.symbols() {
            let b = ctx.bars(s);
            let mc = month_end_closes(b.t, b.close);
            if mc.len() < l {
                return;
            }
            want.push((s, mc[mc.len() - 1] > sma(&mc, l).unwrap_or(f64::MAX)));
        }
        for (s, on) in want {
            ctx.set_weight(s, if on { 1.0 / n } else { 0.0 });
        }
    }
}

// ------------------------------------------------------------------ S06

fn dual_momentum_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "dual_momentum",
            name: "Dual Momentum (GEM)",
            citation: "Antonacci (2014), Dual Momentum Investing, McGraw-Hill",
            description: "Monthly. If the US stock N-month return does not beat cash, hold bonds; otherwise hold the better of US and international stocks. Cash return is approximated by the ^IRX yield.",
        },
        vec![p("lookback_months", "Lookback (months)", 12.0, 6.0, 12.0)],
        &["SPY", "EFA", "AGG"],
        (3, 3),
    )
}

struct DualMomentum(Params);
impl DualMomentum {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for DualMomentum {
    fn info(&self) -> StrategyInfo {
        dual_momentum_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let l = self.0.get("lookback_months") as usize;
        let (us, intl, bond) = (ctx.sym(0), ctx.sym(1), ctx.sym(2));
        let (Some(r_us), Some(r_intl)) = (month_return(ctx, us, l), month_return(ctx, intl, l))
        else {
            return;
        };
        let cash = ctx.rate() * l as f64 / 12.0;
        let pick = if r_us <= cash {
            bond
        } else if r_us >= r_intl {
            us
        } else {
            intl
        };
        for s in ctx.symbols() {
            ctx.set_weight(s, if s == pick { 1.0 } else { 0.0 });
        }
    }
}

// ------------------------------------------------------------------ S07

fn risk_parity_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "risk_parity",
            name: "Inverse-volatility risk parity (unlevered)",
            citation: "Qian (2005), Risk Parity Portfolios, PanAgora; Maillard, Roncalli & Teiletche (2010), JPM 36(4)",
            description: "Monthly weights proportional to 1/volatility of each asset (naive risk parity), fully invested, no leverage.",
        },
        vec![p("vol_window", "Vol window (days)", 60.0, 20.0, 252.0)],
        &["SPY", "TLT", "IEF", "GLD"],
        (2, 20),
    )
}

struct RiskParity(Params);
impl RiskParity {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for RiskParity {
    fn info(&self) -> StrategyInfo {
        risk_parity_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let w = self.0.get("vol_window") as usize;
        let mut inv = Vec::new();
        for s in ctx.symbols() {
            let c = ctx.bars(s).close;
            if c.len() <= w {
                return;
            }
            let sd = stdev_sample(&returns(&c[c.len() - w - 1..]));
            inv.push((s, if sd > 1e-9 { 1.0 / sd } else { 0.0 }));
        }
        let total: f64 = inv.iter().map(|x| x.1).sum();
        if total <= 0.0 {
            return;
        }
        for (s, v) in inv {
            ctx.set_weight(s, v / total);
        }
    }
}

// ------------------------------------------------------------------ S08

fn vol_target_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "vol_target",
            name: "Volatility targeting (no leverage)",
            citation: "Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Harvey et al. (2018), JPM 45(1)",
            description: "Exposure = min(1, target vol / EWMA vol), remainder in cash. Rebalances only when the target moves by more than the band.",
        },
        vec![
            p("target_vol", "Target vol (annual)", 0.12, 0.05, 0.30),
            p("lambda", "EWMA lambda", 0.94, 0.80, 0.99),
            p("band", "Rebalance band", 0.10, 0.01, 0.50),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct VolTarget {
    p: Params,
    var: f64,
    last: Option<usize>,
}
impl VolTarget {
    fn new(p: Params) -> Self {
        Self {
            p,
            var: 0.0,
            last: None,
        }
    }
}
impl Strategy for VolTarget {
    fn info(&self) -> StrategyInfo {
        vol_target_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let lam = self.p.get("lambda");
        let from = match self.last {
            Some(l) if l + 1 == ctx.i => ctx.i,
            _ => {
                self.var = 0.0;
                1
            }
        };
        for k in from..=ctx.i {
            let r = c[k] / c[k - 1] - 1.0;
            self.var = if self.var == 0.0 {
                r * r
            } else {
                lam * self.var + (1.0 - lam) * r * r
            };
        }
        self.last = Some(ctx.i);
        if ctx.i < 20 {
            return;
        }
        let sigma = (self.var * 252.0).sqrt();
        let w = if sigma > 1e-9 {
            (self.p.get("target_vol") / sigma).min(1.0)
        } else {
            1.0
        };
        if ctx.first || (w - ctx.weight(sym)).abs() > self.p.get("band") {
            ctx.set_weight(sym, w);
        }
    }
}

// ------------------------------------------------------------------ S09

fn golden_cross_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "golden_cross",
            name: "SMA crossover (golden cross 50/200)",
            citation:
                "Brock, Lakonishok & LeBaron (1992), Simple Technical Trading Rules, JF 47(5)",
            description: "Long when the fast SMA is above the slow SMA, flat (cash) otherwise.",
        },
        vec![
            p("fast", "Fast SMA", 50.0, 5.0, 100.0),
            p("slow", "Slow SMA", 200.0, 50.0, 400.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct GoldenCross(Params);
impl GoldenCross {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for GoldenCross {
    fn info(&self) -> StrategyInfo {
        golden_cross_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        if let (Some(f), Some(s)) = (
            sma(c, self.0.get("fast") as usize),
            sma(c, self.0.get("slow") as usize),
        ) {
            go(ctx, sym, f > s);
        }
    }
}

// ------------------------------------------------------------------ S10

fn macd_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "macd",
            name: "MACD signal-line cross",
            citation: "Appel (2005), Technical Analysis: Power Tools for Active Investors",
            description: "Long while MACD (EMA12 - EMA26) is above its 9-day signal line, flat otherwise. Optional filter: only long above the 200-day SMA.",
        },
        vec![
            p("fast", "Fast EMA", 12.0, 3.0, 50.0),
            p("slow", "Slow EMA", 26.0, 10.0, 100.0),
            p("signal", "Signal EMA", 9.0, 3.0, 30.0),
            p("trend_filter", "Require close > SMA200 (0/1)", 0.0, 0.0, 1.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Macd(Params);
impl Macd {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Macd {
    fn info(&self) -> StrategyInfo {
        macd_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let (f, s, g) = (
            self.0.get("fast") as usize,
            self.0.get("slow") as usize,
            self.0.get("signal") as usize,
        );
        if c.len() < s + g + 20 {
            return;
        }
        // EMAs converge well inside 6 slow periods, so a tail is enough.
        let tail = &c[c.len().saturating_sub(s * 6)..];
        let (ef, es) = (ema_series(tail, f), ema_series(tail, s));
        let macd: Vec<f64> = ef.iter().zip(&es).map(|(a, b)| a - b).collect();
        let sig = ema_series(&macd, g);
        let mut want = macd[macd.len() - 1] > sig[sig.len() - 1];
        if self.0.get("trend_filter") > 0.5 {
            want &= sma(c, 200).is_some_and(|m| c[c.len() - 1] > m);
        }
        go(ctx, sym, want);
    }
}

// ------------------------------------------------------------------ S11

fn donchian_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "donchian",
            name: "Donchian / Turtle breakout (long only)",
            citation: "Faith (2003), The Original Turtle Trading Rules; Donchian channel rule",
            description: "System 1: buy a close above the N-day high, exit below the M-day low or a 2xATR stop. Position sized to risk 1% of equity per ATR (capped at 100%). Single unit, no pyramiding.",
        },
        vec![
            p("entry", "Entry breakout (days)", 20.0, 10.0, 100.0),
            p("exit", "Exit breakout (days)", 10.0, 5.0, 50.0),
            p("atr_n", "ATR period", 20.0, 5.0, 50.0),
            p("risk_pct", "Risk per ATR (fraction of equity)", 0.01, 0.002, 0.05),
            p("stop_atr", "Stop distance (ATR)", 2.0, 1.0, 5.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Donchian {
    p: Params,
    stop: f64,
}
impl Donchian {
    fn new(p: Params) -> Self {
        Self { p, stop: 0.0 }
    }
}
impl Strategy for Donchian {
    fn info(&self) -> StrategyInfo {
        donchian_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let b = ctx.bars(sym);
        let (entry, exit, an) = (
            self.p.get("entry") as usize,
            self.p.get("exit") as usize,
            self.p.get("atr_n") as usize,
        );
        if b.len() <= entry.max(exit).max(an) + 1 {
            return;
        }
        let close = b.last();
        let prev = b.len() - 1;
        let Some(a) = atr(b.high, b.low, b.close, an) else {
            return;
        };
        if ctx.shares(sym) <= 0.0 {
            if highest(&b.high[..prev], entry).is_some_and(|h| close > h) {
                self.stop = close - self.p.get("stop_atr") * a;
                ctx.set_weight(sym, (self.p.get("risk_pct") * close / a).min(1.0));
            }
        } else if lowest(&b.low[..prev], exit).is_some_and(|l| close < l) || close < self.stop {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S12

fn tsmom_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "tsmom",
            name: "Time-series momentum (long/flat)",
            citation: "Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2)",
            description: "Monthly. Each asset gets 1/N when its trailing N-month return beats cash, otherwise that slice stays in cash. No shorting, no leverage.",
        },
        vec![p("lookback_months", "Lookback (months)", 12.0, 3.0, 12.0)],
        &["SPY", "EFA", "IEF", "TLT", "GLD"],
        (1, 20),
    )
}

struct Tsmom(Params);
impl Tsmom {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Tsmom {
    fn info(&self) -> StrategyInfo {
        tsmom_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let l = self.0.get("lookback_months") as usize;
        let cash = ctx.rate() * l as f64 / 12.0;
        let n = ctx.symbols().len() as f64;
        for s in ctx.symbols() {
            let on = month_return(ctx, s, l).is_some_and(|r| r > cash);
            ctx.set_weight(s, if on { 1.0 / n } else { 0.0 });
        }
    }
}

// ------------------------------------------------------------------ S15

fn sector_rotation_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "sector_rotation",
            name: "Sector momentum rotation",
            citation: "Moskowitz & Grinblatt (1999), Do Industries Explain Momentum?, JF 54(4)",
            description: "Monthly. Rank the sector ETFs by trailing return and hold the top N equal-weight; a slot whose return does not beat cash stays in cash.",
        },
        vec![p("lookback_months", "Lookback (months)", 6.0, 3.0, 12.0), p("top_n", "Sectors held", 3.0, 1.0, 10.0)],
        &["XLB", "XLE", "XLF", "XLI", "XLK", "XLP", "XLU", "XLV", "XLY"],
        (2, 20),
    )
}

struct SectorRotation(Params);
impl SectorRotation {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for SectorRotation {
    fn info(&self) -> StrategyInfo {
        sector_rotation_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let l = self.0.get("lookback_months") as usize;
        let top = self.0.get("top_n") as usize;
        let cash = ctx.rate() * l as f64 / 12.0;
        let mut ranked: Vec<(&String, f64)> = ctx
            .symbols()
            .iter()
            .filter_map(|s| month_return(ctx, s, l).map(|r| (s, r)))
            .collect();
        if ranked.is_empty() {
            return;
        }
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(b.0)));
        let held: Vec<&String> = ranked
            .iter()
            .take(top)
            .filter(|x| x.1 > cash)
            .map(|x| x.0)
            .collect();
        for s in ctx.symbols() {
            ctx.set_weight(
                s,
                if held.contains(&s) {
                    1.0 / top as f64
                } else {
                    0.0
                },
            );
        }
    }
}

// ------------------------------------------------------------------ S16

fn rsi2_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "rsi2",
            name: "Connors RSI(2) dip buy",
            citation: "Connors & Alvarez (2008), Short Term Trading Strategies That Work",
            description: "Buy when RSI(2) is below the threshold while the close is above the 200-day SMA; sell when the close rises above the 5-day SMA. Signals at the close fill at the next open. No stop.",
        },
        vec![
            p("rsi_entry", "RSI(2) entry below", 10.0, 1.0, 30.0),
            p("trend", "Trend SMA", 200.0, 50.0, 300.0),
            p("exit_sma", "Exit SMA", 5.0, 2.0, 20.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Rsi2(Params);
impl Rsi2 {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Rsi2 {
    fn info(&self) -> StrategyInfo {
        rsi2_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let (Some(trend), Some(exit)) = (
            sma(c, self.0.get("trend") as usize),
            sma(c, self.0.get("exit_sma") as usize),
        ) else {
            return;
        };
        let close = c[c.len() - 1];
        if ctx.shares(sym) <= 0.0 {
            let tail = &c[c.len().saturating_sub(100)..];
            if close > trend && rsi(tail, 2).is_some_and(|r| r < self.0.get("rsi_entry")) {
                ctx.set_weight(sym, 1.0);
            }
        } else if close > exit {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S17

fn bollinger_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "bollinger",
            name: "Bollinger Band reversion",
            citation: "Bollinger (2001), Bollinger on Bollinger Bands, McGraw-Hill",
            description: "Buy a close below the lower band (SMA20 - 2 sigma) while above the 200-day SMA; exit at the middle band or after a maximum holding period.",
        },
        vec![
            p("period", "Band period", 20.0, 10.0, 50.0),
            p("k", "Band width (sigma)", 2.0, 1.0, 3.0),
            p("trend", "Trend SMA", 200.0, 50.0, 300.0),
            p("max_days", "Max holding (days)", 10.0, 3.0, 40.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Bollinger {
    p: Params,
    entry_i: usize,
}
impl Bollinger {
    fn new(p: Params) -> Self {
        Self { p, entry_i: 0 }
    }
}
impl Strategy for Bollinger {
    fn info(&self) -> StrategyInfo {
        bollinger_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let n = self.p.get("period") as usize;
        let (Some(mid), Some(sd), Some(trend)) = (
            sma(c, n),
            stdev_pop(c, n),
            sma(c, self.p.get("trend") as usize),
        ) else {
            return;
        };
        let close = c[c.len() - 1];
        if ctx.shares(sym) <= 0.0 {
            if close < mid - self.p.get("k") * sd && close > trend {
                self.entry_i = ctx.i;
                ctx.set_weight(sym, 1.0);
            }
        } else if close >= mid || (ctx.i - self.entry_i) as f64 >= self.p.get("max_days") {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S20

fn turn_of_month_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "turn_of_month",
            name: "Turn-of-the-month",
            citation: "Ariel (1987), A Monthly Effect in Stock Returns, JFE 18(1); Lakonishok & Smidt (1988)",
            description: "Hold from the Nth-to-last trading day of a month through the Mth trading day of the next; cash otherwise. Fills at the next open, so each end is one session later than a close fill.",
        },
        vec![p("days_before", "Enter N-th last day", 4.0, 1.0, 10.0), p("days_after", "Exit after M-th day", 3.0, 1.0, 10.0)],
        &["SPY"],
        (1, 1),
    )
}

struct TurnOfMonth(Params);
impl TurnOfMonth {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for TurnOfMonth {
    fn info(&self) -> StrategyInfo {
        turn_of_month_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let want = (ctx.days_left_in_month() + 1) as f64 <= self.0.get("days_before")
            || ctx.day_of_month() as f64 <= self.0.get("days_after");
        go(ctx, ctx.sym(0), want);
    }
}

// ------------------------------------------------------------------ S21

fn sell_in_may_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "sell_in_may",
            name: "Sell in May (Halloween indicator)",
            citation: "Bouman & Jacobsen (2002), The Halloween Indicator, AER 92(5)",
            description: "Hold stocks from the start month through the end month (default November to April) and sit in cash otherwise.",
        },
        vec![p("start_month", "First month held", 11.0, 1.0, 12.0), p("end_month", "Last month held", 4.0, 1.0, 12.0)],
        &["SPY"],
        (1, 1),
    )
}

struct SellInMay(Params);
impl SellInMay {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for SellInMay {
    fn info(&self) -> StrategyInfo {
        sell_in_may_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        // At a month end the position held through the coming month matters.
        let m = if ctx.is_month_end() {
            ctx.month() % 12 + 1
        } else {
            ctx.month()
        } as f64;
        let (a, b) = (self.0.get("start_month"), self.0.get("end_month"));
        let want = if a <= b {
            m >= a && m <= b
        } else {
            m >= a || m <= b
        };
        go(ctx, ctx.sym(0), want);
    }
}
