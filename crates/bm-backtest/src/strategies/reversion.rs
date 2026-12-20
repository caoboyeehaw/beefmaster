//! Round 28: aggressive short-term mean reversion. Residual (beta-adjusted) reversal on large
//! caps, a trend-filtered leveraged dip buyer keyed on the index's close location, the Connors
//! 3-day high/low method, ConnorsRSI, and an IBS rotation across index ETFs.
//!
//! Every rule reads only bars up to the current close and fills at the next open, like the
//! rest of the catalog. The published versions of the daily rules buy at the close: much of the
//! next-day bounce of a reversal comes overnight (Lou, Polk & Skouras 2019), so filling at the
//! next open gives some of it up. The research report (round 28, `reversion`) measures how much.

use super::{equity_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{rsi, sma};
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
        def!(residual_reversal_info, ResidualReversal),
        def!(lev_ibs_dip_info, LevIbsDip),
        def!(three_day_hl_info, ThreeDayHl),
        def!(connors_rsi_info, ConnorsRsi),
        def!(ibs_rotation_info, IbsRotation),
    ]
}

/// The market proxy first (beta reference, never held), then the stocks ranked.
const MARKET_AND_LARGE_CAPS: &[&str] = &[
    "SPY", "AAPL", "MSFT", "AMZN", "INTC", "CSCO", "ORCL", "IBM", "QCOM", "TXN", "JPM", "BAC",
    "WFC", "JNJ", "PFE", "MRK", "UNH", "XOM", "CVX", "PG", "KO", "PEP", "WMT", "MCD", "HD", "CAT",
    "GE", "T", "VZ", "DIS", "NKE",
];

/// Internal bar strength: where the close sits in the day's range (0 = low, 1 = high).
pub(crate) fn ibs_of(h: f64, l: f64, c: f64) -> f64 {
    if h > l {
        ((c - l) / (h - l)).clamp(0.0, 1.0)
    } else {
        0.5
    }
}

/// True when the close is above its `n`-bar SMA (always true for `n` = 0).
fn above(c: &[f64], n: usize) -> bool {
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
}

/// Enough bars for an `n`-bar SMA (0 = no filter, so any history is enough).
fn has(c: &[f64], n: usize) -> bool {
    c.len() >= n.max(2)
}

/// Signal symbol and traded symbol: one symbol trades itself; two read the first and trade the
/// second (an index and its leveraged fund).
fn sig_and_trade<'a>(ctx: &BarContext<'a>) -> (&'a str, &'a str) {
    let s = ctx.symbols();
    (
        s[0].as_str(),
        s.get(1).map_or(s[0].as_str(), String::as_str),
    )
}

/// Entry bookkeeping for single-position rules: the bar the buy was ordered on.
#[derive(Default)]
struct Entry(Option<usize>);
impl Entry {
    /// Age in bars of the open position, clearing a buy that never filled or was sold by a
    /// risk control.
    fn age(&mut self, ctx: &BarContext, traded: &str) -> Option<usize> {
        let at = self.0?;
        if at < ctx.i && ctx.shares(traded) <= 0.0 {
            self.0 = None;
            return None;
        }
        Some(ctx.i - at)
    }
    fn buy(&mut self, ctx: &mut BarContext, traded: &str) {
        ctx.set_weight(traded, 1.0);
        self.0 = Some(ctx.i);
    }
    fn sell(&mut self, ctx: &mut BarContext, traded: &str) {
        ctx.set_weight(traded, 0.0);
        self.0 = None;
    }
}

// ------------------------------------------------------------------ residual reversal

fn residual_reversal_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "residual_reversal",
            name: "Residual short-term reversal (beta-adjusted losers)",
            citation: "Blitz, Huij, Lansdorp & Verbeek (2013), Short-term residual reversal, J. Financial Markets 16(3); Da, Liu & Schaumburg (2014), A Closer Look at the Short-Term Return Reversal, Management Science 60(3); Jegadeesh (1990), JF 45(3)",
            description: "Symbols: the market proxy first (default SPY, never held), then the stocks. Each stock's return over the last `lookback` bars, ending `skip` bars ago, is stripped of its market part (beta x market return, beta from the `beta_window` bars before), optionally divided by its residual volatility. Every `rebalance` bars, buy the most negative scores (the bottom `top_frac` of the basket, equal weight); a name already held is kept until its rank leaves the bottom `exit_frac` (rank bands cut turnover). Long only and fully invested in losers: no hedge, so the market's drawdowns come through in full and a loser that keeps falling is held until it leaves the band. The published edge is long-short and about 0.8% a month gross on large caps (1990-2008); turnover is high, so costs decide the result. No industry adjustment (the engine has no industry data).",
        },
        vec![
            p("lookback", "Formation window (bars)", 21.0, 5.0, 63.0),
            p("skip", "Skip most recent (bars)", 1.0, 0.0, 5.0),
            p("beta_window", "Beta window (bars)", 252.0, 63.0, 504.0),
            p("top_frac", "Buy the bottom (share)", 0.1, 0.03, 0.5),
            p("exit_frac", "Keep while in the bottom (share)", 0.3, 0.03, 1.0),
            p("rebalance", "Rebalance every (bars)", 5.0, 1.0, 21.0),
            p("scale", "Divide by residual vol (0/1)", 1.0, 0.0, 1.0),
        ],
        MARKET_AND_LARGE_CAPS,
        (6, 101),
    )
}

struct ResidualReversal {
    p: Params,
    last: Option<usize>,
}
impl ResidualReversal {
    fn new(p: Params) -> Self {
        Self { p, last: None }
    }
}

/// Residual score of stock closes `s` against market closes `m` (same calendar, ending now):
/// the summed residual return over `l` bars ending `skip` bars ago, with beta from the `w`
/// bars before the formation window; divided by residual stdev x sqrt(l) when `scale`.
pub(crate) fn residual_score(
    s: &[f64],
    m: &[f64],
    l: usize,
    skip: usize,
    w: usize,
    scale: bool,
) -> Option<f64> {
    let n = s.len().min(m.len());
    if n < l + skip + w + 2 {
        return None;
    }
    let (s, m) = (&s[s.len() - n..], &m[m.len() - n..]);
    let r = |x: &[f64], k: usize| x[k] / x[k - 1] - 1.0;
    let end = n - 1 - skip; // last bar of the formation window
    let f0 = end + 1 - l; // first bar of the formation window
    let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
    for k in f0 - w..f0 {
        let (x, y) = (r(m, k), r(s, k));
        sx += x;
        sy += y;
        sxx += x * x;
        sxy += x * y;
    }
    let wf = w as f64;
    let var = sxx / wf - (sx / wf).powi(2);
    if !var.is_finite() || var <= 0.0 {
        return None;
    }
    let beta = (sxy / wf - sx * sy / (wf * wf)) / var;
    let alpha = sy / wf - beta * sx / wf;
    let resid: f64 = (f0..=end).map(|k| r(s, k) - beta * r(m, k)).sum();
    if !scale {
        return resid.is_finite().then_some(resid);
    }
    // Residual stdev from the estimation window (no formation-window data).
    let ss: f64 = (f0 - w..f0)
        .map(|k| (r(s, k) - alpha - beta * r(m, k)).powi(2))
        .sum();
    let sd = (ss / (wf - 2.0).max(1.0)).sqrt();
    (sd > 0.0 && resid.is_finite()).then(|| resid / (sd * (l as f64).sqrt()))
}

impl Strategy for ResidualReversal {
    fn info(&self) -> StrategyInfo {
        residual_reversal_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let every = self.p.get("rebalance").max(1.0) as usize;
        if self.last.is_some_and(|l| ctx.i - l < every) {
            return;
        }
        let (l, skip, w) = (
            self.p.get("lookback") as usize,
            self.p.get("skip") as usize,
            self.p.get("beta_window") as usize,
        );
        let scale = self.p.get("scale") > 0.5;
        let syms = ctx.symbols();
        let mkt = ctx.bars(&syms[0]).close;
        let mut scored: Vec<(&String, f64)> = syms[1..]
            .iter()
            .filter_map(|s| {
                residual_score(ctx.bars(s).close, mkt, l, skip, w, scale).map(|x| (s, x))
            })
            .collect();
        if scored.is_empty() {
            return;
        }
        self.last = Some(ctx.i);
        // Most negative residual first; ties by symbol so the order is deterministic.
        scored.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(b.0)));
        let n = scored.len();
        let k = ((self.p.get("top_frac") * n as f64).ceil() as usize).clamp(1, n);
        let band = ((self.p.get("exit_frac") * n as f64).ceil() as usize).clamp(k, n);
        let rank = |s: &String| scored.iter().position(|x| x.0 == s);
        let mut keep: Vec<&String> = syms[1..]
            .iter()
            .filter(|s| ctx.shares(s) > 0.0 && rank(s).is_some_and(|r| r < band))
            .collect();
        // Best-ranked holdings first if the band holds more than k (after a universe change).
        keep.sort_by_key(|s| rank(s));
        keep.truncate(k);
        let mut buys: Vec<&String> = Vec::new();
        for (s, _) in &scored {
            if keep.len() + buys.len() >= k {
                break;
            }
            if !keep.contains(s) {
                buys.push(s);
            }
        }
        for s in syms {
            if ctx.shares(s) > 0.0 && !keep.contains(&s) {
                ctx.set_weight(s, 0.0);
            }
        }
        for s in buys {
            ctx.set_weight(s, 1.0 / k as f64);
        }
    }
}

// ------------------------------------------------------------------ leveraged IBS dip buyer

fn lev_ibs_dip_info() -> StrategyInfo {
    with_aux(
        equity_info(
            Meta {
                id: "lev_ibs_dip",
                name: "Leveraged dip buyer on a weak close, trend-filtered",
                citation: "Pagonidis (2013), The IBS Effect: Mean Reversion in Equity ETFs, NAAIM Wagner Award paper; Connors & Alvarez (2009), High Probability ETF Trading; Cheng & Madhavan (2009), The Dynamics of Leveraged and Inverse ETFs, J. Investment Management 7(4)",
                description: "Symbols: (signal index, leveraged fund). While the index closes above its `trend`-bar SMA, buy the leveraged fund with all equity after the index falls for `down` closes in a row and closes in the bottom of its day's range (IBS below `ibs_entry`), and, if `vix_max` > 0, only while the VIX is below it. Sell at the next open after the index closes above the prior day's high, after `max_hold` bars, or (if `trend_exit` = 1) when the index closes below its trend SMA. Unlike lev_dip_buyer (RSI-2 entry and exit) this keys on where the close sits in the day's range and exits on strength, not an oscillator. Risk: 3x exposure for days at a time; a dip that turns into a crash is held until the trend exit, which at 3x can cost 20-30% in a few sessions. Volatility decay works against any multi-day hold.",
            },
            vec![
                p("trend", "Index trend SMA (0 = off)", 200.0, 0.0, 300.0),
                p("down", "Down closes in a row", 1.0, 0.0, 5.0),
                p("ibs_entry", "Buy when index IBS <", 0.25, 0.05, 0.6),
                p("max_hold", "Max hold (bars)", 5.0, 1.0, 20.0),
                p("vix_max", "Only buy while VIX < (0 = off)", 0.0, 0.0, 80.0),
                p("trend_exit", "Sell below the trend SMA (0/1)", 1.0, 0.0, 1.0),
            ],
            &["QQQ", "TQQQ"],
            (2, 2),
        ),
        &["^VIX"],
    )
}

struct LevIbsDip {
    p: Params,
    entry: Entry,
}
impl LevIbsDip {
    fn new(p: Params) -> Self {
        Self {
            p,
            entry: Entry::default(),
        }
    }
}

/// Number of consecutive lower closes ending at the last bar.
fn down_streak(c: &[f64]) -> usize {
    c.windows(2).rev().take_while(|w| w[1] < w[0]).count()
}

impl Strategy for LevIbsDip {
    fn info(&self) -> StrategyInfo {
        lev_ibs_dip_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (sig, lev) = sig_and_trade(ctx);
        let b = ctx.bars(sig);
        let k = b.len() - 1;
        let n = self.p.get("trend") as usize;
        if k < 1 || !has(b.close, n) {
            return;
        }
        let up = above(b.close, n);
        if let Some(age) = self.entry.age(ctx, lev) {
            let strong = b.close[k] > b.high[k - 1];
            let broke = self.p.get("trend_exit") > 0.5 && !up;
            if age > 0 && (strong || broke || age >= self.p.get("max_hold") as usize) {
                self.entry.sell(ctx, lev);
            }
            return;
        }
        let vix_max = self.p.get("vix_max");
        let calm = vix_max <= 0.0 || ctx.aux("^VIX").is_some_and(|v| v < vix_max);
        let tail = &b.close[b.len().saturating_sub(12)..];
        if up
            && calm
            && down_streak(tail) >= self.p.get("down") as usize
            && ibs_of(b.high[k], b.low[k], b.close[k]) < self.p.get("ibs_entry")
        {
            self.entry.buy(ctx, lev);
        }
    }
}

// ------------------------------------------------------------------ 3-day high/low

fn three_day_hl_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "three_day_hl",
            name: "Connors 3-day high/low pullback",
            citation: "Connors & Alvarez (2009), High Probability ETF Trading, TradingMarkets, ch. 3-Day High/Low Method",
            description: "One symbol trades itself; two read the first (an index) and trade the second (its leveraged fund). Buy when the signal closes above its `trend`-bar SMA and below its `exit_sma`-bar SMA after `days` sessions in a row each with a lower high and a lower low than the session before. Sell at the next open after the close rises above the `exit_sma`-bar SMA, or after `max_hold` bars. The book adds to the position on a further lower close; this version buys once. No stop: a pullback that becomes a decline is held until the time exit.",
        },
        vec![
            p("trend", "Trend SMA", 200.0, 50.0, 300.0),
            p("exit_sma", "Exit SMA", 5.0, 3.0, 20.0),
            p("days", "Lower highs and lows in a row", 3.0, 1.0, 5.0),
            p("max_hold", "Max hold (bars)", 10.0, 1.0, 30.0),
        ],
        &["SPY"],
        (1, 2),
    )
}

struct ThreeDayHl {
    p: Params,
    entry: Entry,
}
impl ThreeDayHl {
    fn new(p: Params) -> Self {
        Self {
            p,
            entry: Entry::default(),
        }
    }
}
impl Strategy for ThreeDayHl {
    fn info(&self) -> StrategyInfo {
        three_day_hl_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (sig, traded) = sig_and_trade(ctx);
        let b = ctx.bars(sig);
        let (n, e) = (
            self.p.get("trend") as usize,
            self.p.get("exit_sma") as usize,
        );
        let (Some(trend), Some(exit)) = (sma(b.close, n), sma(b.close, e)) else {
            return;
        };
        let k = b.len() - 1;
        let close = b.close[k];
        if let Some(age) = self.entry.age(ctx, traded) {
            if age > 0 && (close > exit || age >= self.p.get("max_hold") as usize) {
                self.entry.sell(ctx, traded);
            }
            return;
        }
        let d = self.p.get("days") as usize;
        if k < d {
            return;
        }
        let lower =
            (0..d).all(|j| b.high[k - j] < b.high[k - j - 1] && b.low[k - j] < b.low[k - j - 1]);
        if close > trend && close < exit && lower {
            self.entry.buy(ctx, traded);
        }
    }
}

// ------------------------------------------------------------------ ConnorsRSI

fn connors_rsi_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "connors_rsi",
            name: "ConnorsRSI pullback",
            citation: "Connors Research (2012), An Introduction to ConnorsRSI, TradingMarkets; Connors & Alvarez (2008), Short Term Trading Strategies That Work",
            description: "ConnorsRSI = (RSI(3) of the close + RSI(2) of the up/down streak + percent rank of today's 1-day return among the last 100) / 3. One symbol trades itself; two read the first (an index) and trade the second (its leveraged fund). Buy when the signal closes above its `trend`-bar SMA with ConnorsRSI below `entry`; sell at the next open after ConnorsRSI closes above `exit` or after `max_hold` bars. The published rules buy on a limit order below the close; this version buys at the next open. No stop.",
        },
        vec![
            p("entry", "Buy when ConnorsRSI <", 10.0, 2.0, 40.0),
            p("exit", "Sell when ConnorsRSI >", 70.0, 40.0, 95.0),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("max_hold", "Max hold (bars)", 10.0, 1.0, 30.0),
        ],
        &["SPY"],
        (1, 2),
    )
}

/// ConnorsRSI(3, 2, 100) of the last close, from a tail of `c`.
pub(crate) fn connors_rsi(c: &[f64]) -> Option<f64> {
    const RANK: usize = 100;
    if c.len() < RANK + 2 {
        return None;
    }
    let tail = &c[c.len() - (RANK + 2)..];
    let r3 = rsi(tail, 3)?;
    // Up/down streak: +k after k higher closes, -k after k lower closes, 0 on an unchanged close.
    let mut streak = Vec::with_capacity(tail.len());
    let mut s = 0.0f64;
    for (k, &x) in tail.iter().enumerate() {
        if k > 0 {
            let prev = tail[k - 1];
            s = if x > prev {
                s.max(0.0) + 1.0
            } else if x < prev {
                s.min(0.0) - 1.0
            } else {
                0.0
            };
        }
        streak.push(s);
    }
    let rs = rsi(&streak, 2)?;
    let rets: Vec<f64> = tail.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let (today, past) = rets.split_last()?;
    let below = past.iter().filter(|x| *x < today).count();
    let pr = 100.0 * below as f64 / past.len() as f64;
    Some((r3 + rs + pr) / 3.0)
}

struct ConnorsRsi {
    p: Params,
    entry: Entry,
}
impl ConnorsRsi {
    fn new(p: Params) -> Self {
        Self {
            p,
            entry: Entry::default(),
        }
    }
}
impl Strategy for ConnorsRsi {
    fn info(&self) -> StrategyInfo {
        connors_rsi_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (sig, traded) = sig_and_trade(ctx);
        let c = ctx.bars(sig).close;
        let n = self.p.get("trend") as usize;
        let Some(x) = connors_rsi(c) else { return };
        if !has(c, n) {
            return;
        }
        if let Some(age) = self.entry.age(ctx, traded) {
            if age > 0 && (x > self.p.get("exit") || age >= self.p.get("max_hold") as usize) {
                self.entry.sell(ctx, traded);
            }
            return;
        }
        if above(c, n) && x < self.p.get("entry") {
            self.entry.buy(ctx, traded);
        }
    }
}

// ------------------------------------------------------------------ IBS rotation

fn ibs_rotation_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "ibs_rotation",
            name: "IBS rotation across index ETFs",
            citation: "Pagonidis (2013), The IBS Effect: Mean Reversion in Equity ETFs, NAAIM Wagner Award paper; Pandey & Joshi (2023), arXiv:2306.12434",
            description: "A basket of index ETFs (default SPY, QQQ, EFA; IWM, DIA and country ETFs fit too). Each name that closes in the bottom of its day's range (IBS below `ibs_entry`) while above its `trend`-bar SMA is a candidate; the weakest closes fill up to `slots` positions at 1/slots of equity each. A position is sold at the next open after its IBS closes above `ibs_exit` or after `max_hold` bars. More signals than single-ETF IBS, so more trades and more cost. The IBS effect is a next-day effect earned mostly from close to close; filling at the next open gives up the overnight part, and practitioner tests report it weakened after about 2013. No stop.",
        },
        vec![
            p("ibs_entry", "Buy when IBS <", 0.2, 0.05, 0.5),
            p("ibs_exit", "Sell when IBS >", 0.7, 0.3, 0.95),
            p("trend", "Trend SMA (0 = off)", 200.0, 0.0, 300.0),
            p("max_hold", "Max hold (bars)", 5.0, 1.0, 20.0),
            p("slots", "Positions", 2.0, 1.0, 10.0),
        ],
        &["SPY", "QQQ", "EFA"],
        (1, 20),
    )
}

struct IbsRotation {
    p: Params,
    /// Symbol and the bar its buy was ordered on.
    held: Vec<(String, usize)>,
}
impl IbsRotation {
    fn new(p: Params) -> Self {
        Self {
            p,
            held: Vec::new(),
        }
    }
}
impl Strategy for IbsRotation {
    fn info(&self) -> StrategyInfo {
        ibs_rotation_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (entry, exit) = (self.p.get("ibs_entry"), self.p.get("ibs_exit"));
        let (n, max_hold) = (
            self.p.get("trend") as usize,
            self.p.get("max_hold") as usize,
        );
        let slots = self.p.get("slots").max(1.0) as usize;
        let ibs = |ctx: &BarContext, s: &str| {
            let b = ctx.bars(s);
            let k = b.len() - 1;
            ibs_of(b.high[k], b.low[k], b.close[k])
        };
        // Drop buys that never filled or were sold by a risk control.
        let i = ctx.i;
        self.held.retain(|(s, _)| ctx.shares(s) > 0.0);
        let mut sold = Vec::new();
        for (s, at) in &self.held {
            let age = i - at;
            if age > 0 && (ibs(ctx, s) > exit || age >= max_hold) {
                sold.push(s.clone());
            }
        }
        for s in &sold {
            ctx.set_weight(s, 0.0);
        }
        self.held.retain(|(s, _)| !sold.contains(s));
        let free = slots.saturating_sub(self.held.len());
        if free == 0 {
            return;
        }
        let mut cands: Vec<(String, f64)> = ctx
            .symbols()
            .iter()
            .filter(|s| !self.held.iter().any(|h| &h.0 == *s) && !sold.contains(s))
            .filter_map(|s| {
                let c = ctx.bars(s).close;
                if !has(c, n) || !above(c, n) {
                    return None;
                }
                let x = ibs(ctx, s);
                (x < entry).then(|| (s.clone(), x))
            })
            .collect();
        cands.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        for (s, _) in cands.into_iter().take(free) {
            ctx.set_weight(&s, 1.0 / slots as f64);
            self.held.push((s, i));
        }
    }
}
