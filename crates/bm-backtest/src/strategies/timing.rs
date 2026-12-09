//! Single-symbol timing rules: trend, breakout, short-term reversion and volatility regimes.
//! Every rule reads only bars up to the current close (`ctx.bars`, `ctx.aux`).

use super::equity::go;
use super::{equity_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{atr, ema_series, highest, log_returns, lowest, sma, stdev_sample};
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
        def!(ibs_info, Ibs),
        def!(double_sevens_info, DoubleSevens),
        def!(keltner_info, Keltner),
        def!(kama_info, Kama),
        def!(trend_ensemble_info, TrendEnsemble),
        def!(vix_term_info, VixTerm),
        def!(vix_spike_info, VixSpike),
        def!(vrp_timing_info, VrpTiming),
    ]
}

/// Internal bar strength: where the close sits in the day's range (0 = low, 1 = high).
fn ibs_of(h: f64, l: f64, c: f64) -> f64 {
    if h > l {
        (c - l) / (h - l)
    } else {
        0.5
    }
}

// ------------------------------------------------------------------ S36

fn ibs_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "ibs_reversion",
            name: "IBS mean reversion",
            citation: "Pandey & Joshi (2023), Using Internal Bar Strength as a Key Indicator for Trading Country ETFs, arXiv:2306.12434 (practitioner rule; preprint evidence only)",
            description: "Internal bar strength = (close - low) / (high - low). Buy when the close lands in the bottom of the day's range (IBS below the entry level) while above the trend SMA; sell when IBS recovers above the exit level or after the maximum holding days.",
        },
        vec![
            p("ibs_entry", "Buy when IBS below", 0.2, 0.05, 0.5),
            p("ibs_exit", "Sell when IBS above", 0.8, 0.5, 0.95),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("max_days", "Max holding (days)", 10.0, 2.0, 30.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Ibs {
    p: Params,
    entry_i: usize,
}
impl Ibs {
    fn new(p: Params) -> Self {
        Self { p, entry_i: 0 }
    }
}
impl Strategy for Ibs {
    fn info(&self) -> StrategyInfo {
        ibs_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let b = ctx.bars(sym);
        let k = b.len() - 1;
        let ibs = ibs_of(b.high[k], b.low[k], b.close[k]);
        let n = self.p.get("trend") as usize;
        let trend_ok = n == 0 || sma(b.close, n).is_some_and(|m| b.close[k] > m);
        if n > 0 && b.len() < n {
            return;
        }
        if ctx.shares(sym) <= 0.0 {
            if ibs < self.p.get("ibs_entry") && trend_ok {
                self.entry_i = ctx.i;
                ctx.set_weight(sym, 1.0);
            }
        } else if ibs > self.p.get("ibs_exit")
            || (ctx.i - self.entry_i) as f64 >= self.p.get("max_days")
        {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S37

fn double_sevens_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "double_sevens",
            name: "Connors Double 7s",
            citation: "Connors & Alvarez (2008), Short Term Trading Strategies That Work, TradingMarkets",
            description: "Buy when the close is the lowest close of the last N days (default 7) while above the 200-day SMA; sell when the close is the highest close of the last N days. No stop.",
        },
        vec![
            p("n", "Channel length (days)", 7.0, 3.0, 20.0),
            p("trend", "Trend SMA", 200.0, 50.0, 300.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct DoubleSevens(Params);
impl DoubleSevens {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for DoubleSevens {
    fn info(&self) -> StrategyInfo {
        double_sevens_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let n = self.0.get("n") as usize;
        let (Some(trend), Some(lo), Some(hi)) = (
            sma(c, self.0.get("trend") as usize),
            lowest(c, n),
            highest(c, n),
        ) else {
            return;
        };
        let close = c[c.len() - 1];
        if ctx.shares(sym) <= 0.0 {
            if close <= lo && close > trend {
                ctx.set_weight(sym, 1.0);
            }
        } else if close >= hi {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S38

fn keltner_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "keltner_breakout",
            name: "Keltner channel breakout",
            citation: "Keltner (1960), How to Make Money in Commodities; Raschke's EMA + ATR channel variant",
            description: "Channel = EMA(N) +/- M x ATR. Buy a close above the upper band (volatility-adjusted breakout) and hold until the close falls back below the EMA. Long only, fully invested while in.",
        },
        vec![
            p("ema_n", "EMA length", 20.0, 10.0, 60.0),
            p("atr_n", "ATR length", 10.0, 5.0, 30.0),
            p("mult", "Band width (ATR)", 2.0, 1.0, 4.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Keltner(Params);
impl Keltner {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Keltner {
    fn info(&self) -> StrategyInfo {
        keltner_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let b = ctx.bars(sym);
        let (en, an) = (self.0.get("ema_n") as usize, self.0.get("atr_n") as usize);
        if b.len() <= en.max(an) * 6 {
            return;
        }
        // EMA and Wilder ATR converge well inside 6-8 periods, so a tail is enough.
        let from = b.len().saturating_sub(en.max(an) * 8 + 1);
        let mid = ema_series(&b.close[from..], en);
        let mid = mid[mid.len() - 1];
        let Some(a) = atr(&b.high[from..], &b.low[from..], &b.close[from..], an) else {
            return;
        };
        let close = b.last();
        if ctx.shares(sym) <= 0.0 {
            if close > mid + self.0.get("mult") * a {
                ctx.set_weight(sym, 1.0);
            }
        } else if close < mid {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S39

fn kama_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "kama_trend",
            name: "Kaufman adaptive moving average trend",
            citation: "Kaufman (1995), Smarter Trading, McGraw-Hill; Kaufman (2013), Trading Systems and Methods, 5th ed.",
            description: "KAMA follows price quickly when the efficiency ratio (net move / total path over N days) is high and almost freezes in chop. Long when the close is above KAMA by the band, flat when it is below KAMA by the band.",
        },
        vec![
            p("er_n", "Efficiency ratio window", 10.0, 5.0, 50.0),
            p("fast", "Fast EMA length", 2.0, 2.0, 10.0),
            p("slow", "Slow EMA length", 30.0, 20.0, 100.0),
            p("band", "Hysteresis band (fraction of KAMA)", 0.005, 0.0, 0.03),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct Kama {
    p: Params,
    kama: f64,
    last: Option<usize>,
}
impl Kama {
    fn new(p: Params) -> Self {
        Self {
            p,
            kama: f64::NAN,
            last: None,
        }
    }
}
impl Strategy for Kama {
    fn info(&self) -> StrategyInfo {
        kama_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let n = self.p.get("er_n") as usize;
        if c.len() <= n {
            return;
        }
        let (fast, slow) = (
            2.0 / (self.p.get("fast") + 1.0),
            2.0 / (self.p.get("slow") + 1.0),
        );
        let from = match self.last {
            Some(l) if l + 1 == ctx.i && self.kama.is_finite() => ctx.i,
            _ => {
                self.kama = c[n - 1];
                n
            }
        };
        for k in from..=ctx.i {
            let path: f64 = (k - n + 1..=k).map(|j| (c[j] - c[j - 1]).abs()).sum();
            let er = if path > 0.0 {
                (c[k] - c[k - n]).abs() / path
            } else {
                0.0
            };
            let sc = (er * (fast - slow) + slow).powi(2);
            self.kama += sc * (c[k] - self.kama);
        }
        self.last = Some(ctx.i);
        let (close, band) = (c[ctx.i], self.p.get("band"));
        if ctx.shares(sym) <= 0.0 {
            if close > self.kama * (1.0 + band) {
                ctx.set_weight(sym, 1.0);
            }
        } else if close < self.kama * (1.0 - band) {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S40

fn trend_ensemble_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "trend_ensemble",
            name: "Multi-lookback trend ensemble with a volatility cap",
            citation: "Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Moskowitz, Ooi & Pedersen (2012), JFE 104(2); Harvey et al. (2018), JPM 45(1)",
            description: "Three time-series momentum votes (default 1, 3 and 12 months, return in excess of cash). The position is the share of votes in favour (0, 33, 67 or 100% of equity), scaled down by min(1, target vol / realised vol) so it never levers up; the rest sits in cash. Averaging lookbacks smooths the whipsaw of any single trend rule. Trades only when the target moves by 10 points or more.",
        },
        vec![
            p("l1", "Lookback 1 (days)", 21.0, 5.0, 504.0),
            p("l2", "Lookback 2 (days)", 63.0, 5.0, 504.0),
            p("l3", "Lookback 3 (days)", 252.0, 5.0, 504.0),
            p("target_vol", "Vol cap (annual, 0 = off)", 0.12, 0.0, 0.40),
            p("vol_window", "Vol window (days)", 21.0, 10.0, 63.0),
        ],
        &["SPY"],
        (1, 1),
    )
}

struct TrendEnsemble {
    p: Params,
    target: f64,
}
impl TrendEnsemble {
    fn new(p: Params) -> Self {
        Self { p, target: -1.0 }
    }
}
impl Strategy for TrendEnsemble {
    fn info(&self) -> StrategyInfo {
        trend_ensemble_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let lookbacks = ["l1", "l2", "l3"].map(|k| self.p.get(k) as usize);
        let vw = self.p.get("vol_window") as usize;
        if c.len() <= lookbacks.into_iter().max().unwrap_or(0).max(vw + 1) {
            return;
        }
        let last = c[c.len() - 1];
        let rate = ctx.rate();
        let votes = lookbacks
            .iter()
            .filter(|l| last / c[c.len() - 1 - **l] - 1.0 > rate * **l as f64 / 252.0)
            .count();
        let mut w = votes as f64 / lookbacks.len() as f64;
        let cap = self.p.get("target_vol");
        if cap > 0.0 && w > 0.0 {
            let sigma = stdev_sample(&log_returns(&c[c.len() - vw - 1..])) * 252f64.sqrt();
            if sigma > 1e-9 {
                w *= (cap / sigma).min(1.0);
            }
        }
        let moved = (w - self.target).abs() >= 0.1 - 1e-9;
        let edge = (w == 0.0) != (self.target == 0.0);
        if self.target < 0.0 || moved || edge {
            self.target = w;
            ctx.set_weight(sym, w);
        }
    }
}

// ------------------------------------------------------------------ S41

fn vix_term_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "vix_term_structure",
                name: "VIX term-structure timing",
                citation: "Johnson (2017), Risk Premia and the VIX Term Structure, JFQA 52(6) (the slope prices variance risk; the VIX/VIX3M cash rule itself is a practitioner heuristic)",
                description: "Smoothed ratio of the 30-day VIX to the 3-month VIX3M. Go to cash when the curve inverts (ratio above the exit level: acute stress), buy back when it is back in contango (ratio below the re-entry level; the gap is hysteresis against flip-flopping). Needs ^VIX and ^VIX3M (Yahoo VIX3M starts July 2006, so one full cycle of history); without them it stays in cash.",
            },
            vec![
                p("exit_above", "Sell when ratio above", 1.0, 0.9, 1.2),
                p("enter_below", "Buy when ratio below", 0.97, 0.8, 1.1),
                p("smooth", "Average the ratio over (days)", 3.0, 1.0, 10.0),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct VixTerm {
    p: Params,
    ratios: Vec<f64>,
}
impl VixTerm {
    fn new(p: Params) -> Self {
        Self { p, ratios: vec![] }
    }
}
impl Strategy for VixTerm {
    fn info(&self) -> StrategyInfo {
        vix_term_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let (Some(v), Some(v3)) = (ctx.aux("^VIX"), ctx.aux("^VIX3M")) else {
            self.ratios.clear();
            go(ctx, sym, false);
            return;
        };
        self.ratios.push(v / v3);
        let Some(avg) = sma(&self.ratios, self.p.get("smooth") as usize) else {
            return;
        };
        let held = ctx.shares(sym) > 0.0;
        if held && avg > self.p.get("exit_above") {
            ctx.set_weight(sym, 0.0);
        } else if !held && avg < self.p.get("enter_below") {
            ctx.set_weight(sym, 1.0);
        }
    }
}

// ------------------------------------------------------------------ S42

fn vix_spike_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "vix_spike_reversion",
                name: "VIX spike mean reversion",
                citation: "Giot (2005), Relationships Between Implied Volatility Indexes and Stock Index Returns, JPM 31(3) (thresholds and hold length are practitioner choices)",
                description: "Very high implied vol signals forced selling that tends to revert. Buy when the VIX closes more than the spike fraction above its N-day average and the close is no more than the trend gap below its 200-day SMA (so the 2008-style grinding decline is skipped); sell when the VIX falls back to that average or after the maximum holding days. Needs ^VIX; without it the strategy stays in cash. Few trades: small sample.",
            },
            vec![
                p("n", "VIX average (days)", 10.0, 5.0, 30.0),
                p("spike", "Buy when VIX above average by", 0.2, 0.05, 0.5),
                p("max_days", "Max holding (days)", 5.0, 2.0, 30.0),
                p("trend_gap", "Allow this far below SMA200", 0.1, 0.0, 0.3),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX"],
    )
}

struct VixSpike {
    p: Params,
    vix: Vec<f64>,
    entry_i: usize,
}
impl VixSpike {
    fn new(p: Params) -> Self {
        Self {
            p,
            vix: vec![],
            entry_i: 0,
        }
    }
}
impl Strategy for VixSpike {
    fn info(&self) -> StrategyInfo {
        vix_spike_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let Some(v) = ctx.aux("^VIX") else {
            self.vix.clear();
            go(ctx, sym, false);
            return;
        };
        self.vix.push(v);
        let c = ctx.bars(sym).close;
        let (Some(avg), Some(trend)) = (sma(&self.vix, self.p.get("n") as usize), sma(c, 200))
        else {
            return;
        };
        if ctx.shares(sym) <= 0.0 {
            let close = c[c.len() - 1];
            if v > avg * (1.0 + self.p.get("spike"))
                && close > trend * (1.0 - self.p.get("trend_gap"))
            {
                self.entry_i = ctx.i;
                ctx.set_weight(sym, 1.0);
            }
        } else if v <= avg || (ctx.i - self.entry_i) as f64 >= self.p.get("max_days") {
            ctx.set_weight(sym, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S50

fn vrp_timing_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "vrp_timing",
                name: "Variance-risk-premium timing",
                citation: "Bollerslev, Tauchen & Zhou (2009), Expected Stock Returns and Variance Risk Premia, RFS 22(11); Carr & Wu (2009), Variance Risk Premiums, RFS 22(3)",
                description: "VRP = (VIX/100)^2 minus the realised variance of the last N daily returns, averaged over a few days. Fully invested while the VRP is positive (insurance is dear: investors are paid to hold stocks), reduced to the low weight when realised variance exceeds implied. Daily-bar realised variance is noisier than the paper's high-frequency measure. Needs ^VIX; without it the strategy stays in cash.",
            },
            vec![
                p("rv_window", "Realised variance window (days)", 21.0, 10.0, 63.0),
                p("smooth", "Average the VRP over (days)", 5.0, 1.0, 10.0),
                p("w_low", "Weight when VRP negative", 0.0, 0.0, 0.5),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX"],
    )
}

struct VrpTiming {
    p: Params,
    vrp: Vec<f64>,
    target: f64,
}
impl VrpTiming {
    fn new(p: Params) -> Self {
        Self {
            p,
            vrp: vec![],
            target: -1.0,
        }
    }
}
impl Strategy for VrpTiming {
    fn info(&self) -> StrategyInfo {
        vrp_timing_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let Some(v) = ctx.aux("^VIX") else {
            self.vrp.clear();
            go(ctx, sym, false);
            return;
        };
        let c = ctx.bars(sym).close;
        let n = self.p.get("rv_window") as usize;
        if c.len() <= n {
            return;
        }
        let rv2: f64 = log_returns(&c[c.len() - n - 1..])
            .iter()
            .map(|r| r * r)
            .sum::<f64>()
            * 252.0
            / n as f64;
        self.vrp.push((v / 100.0).powi(2) - rv2);
        let Some(avg) = sma(&self.vrp, self.p.get("smooth") as usize) else {
            return;
        };
        let w = if avg > 0.0 { 1.0 } else { self.p.get("w_low") };
        if (w - self.target).abs() > 1e-9 {
            self.target = w;
            ctx.set_weight(sym, w);
        }
    }
}
