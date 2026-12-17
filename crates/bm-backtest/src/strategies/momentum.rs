//! Round 28: concentrated stock momentum that tries to keep its Sharpe. Residual (beta-neutral)
//! momentum, momentum scaled by its own volatility, dynamic momentum that de-risks in the
//! bear-market rebounds where momentum crashes, and frog-in-the-pan momentum that prefers
//! winners whose gains came in many small steps. Long only and unlevered: the published
//! long-short spreads cannot be traded here, so only the winner leg is held and the rest of the
//! equity sits in cash. Every signal uses closes up to the current bar and fills at the next
//! open. The default baskets are today's large caps, survivors by construction, so any
//! backtest on them is biased upward.

use super::equity::rebalance_due;
use super::{equity_info, p, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{month_key, stdev_sample};
use crate::types::StrategyInfo;

const SQRT_252: f64 = 15.874_507_866_387_544;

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
        def!(residual_info, ResidualMomentum),
        def!(risk_managed_info, RiskManagedMomentum),
        def!(dynamic_info, DynamicMomentum),
        def!(frog_info, FrogMomentum),
    ]
}

/// SPY (the market factor, never bought) and liquid US large caps with history before 2005
/// (bm-lab's `LARGECAP`). Today's survivors.
const SPY_LARGECAP: &[&str] = &[
    "SPY", "AAPL", "MSFT", "AMZN", "INTC", "CSCO", "ORCL", "IBM", "QCOM", "TXN", "ADBE", "NVDA",
    "JPM", "BAC", "WFC", "C", "GS", "AXP", "JNJ", "PFE", "MRK", "ABT", "AMGN", "UNH", "LLY", "XOM",
    "CVX", "COP", "PG", "KO", "PEP", "WMT", "COST", "MCD", "NKE", "HD", "LOW", "CAT", "BA", "GE",
    "HON", "MMM", "UPS", "T", "VZ", "DIS", "CMCSA", "NEE", "DUK", "SO", "TGT",
];

const MARKET: &str = "SPY";

/// Sentence shared by the descriptions: how the market factor is chosen.
macro_rules! market_note {
    () => {
        " SPY, when it is in the basket, is the market factor and is never bought; without SPY the equal-weight average of the basket stands in for the market. "
    };
}

/// Universe positions of the tradable names (every symbol but SPY, unless SPY is alone).
fn names(ctx: &BarContext) -> Vec<usize> {
    let syms = ctx.symbols();
    let has_mkt = syms.len() > 1 && syms.iter().any(|s| s == MARKET);
    (0..syms.len())
        .filter(|&k| !(has_mkt && syms[k] == MARKET))
        .collect()
}

/// Daily market return on bar `j` (close `j-1` to close `j`): SPY if in the basket, else the
/// equal-weight mean of `names`.
fn market_ret(ctx: &BarContext, names: &[usize], j: usize) -> f64 {
    let syms = ctx.symbols();
    let r = |s: &str| {
        let c = ctx.bars(s).close;
        c[j] / c[j - 1] - 1.0
    };
    if syms.len() > 1 && syms.iter().any(|s| s == MARKET) {
        r(MARKET)
    } else {
        names.iter().map(|&k| r(&syms[k])).sum::<f64>() / names.len().max(1) as f64
    }
}

/// Bar indices of the last bar of each calendar month up to now, oldest first; the final entry
/// is the current bar (its month may still be running).
fn month_ends(t: &[i64]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for k in 0..t.len() {
        if k + 1 == t.len() || month_key(t[k + 1]) != month_key(t[k]) {
            out.push(k);
        }
    }
    out
}

/// Formation window `(from, to)` as bar indices: from the month end `lookback` months ago to
/// the one `skip` months ago. Returns over bars `from+1..=to` belong to the window.
fn formation(ctx: &BarContext, lookback: usize, skip: usize) -> Option<(usize, usize)> {
    if skip >= lookback {
        return None;
    }
    let ends = month_ends(ctx.bars(ctx.sym(0)).t);
    let n = ends.len();
    (n > lookback).then(|| (ends[n - 1 - lookback], ends[n - 1 - skip]))
}

/// Equal weight `exposure / slots` in each pick, nothing elsewhere. Sends every symbol so a
/// dropped name is sold.
fn hold(ctx: &mut BarContext, picks: &[usize], slots: usize, exposure: f64) {
    let w = exposure.clamp(0.0, 1.0) / slots.max(1) as f64;
    for k in 0..ctx.symbols().len() {
        let x = if picks.contains(&k) { w } else { 0.0 };
        let s = ctx.sym(k).to_string();
        ctx.set_weight(&s, x);
    }
}

/// The `n` best by score (higher first, ties by universe position).
fn best(mut scored: Vec<(usize, f64)>, n: usize) -> Vec<usize> {
    scored.retain(|x| x.1.is_finite());
    scored.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.into_iter().take(n).map(|x| x.0).collect()
}

/// Total return of each name over the formation window, if it beats cash over the same span.
fn winners(
    ctx: &BarContext,
    names: &[usize],
    from: usize,
    to: usize,
    months: usize,
) -> Vec<(usize, f64)> {
    let cash = ctx.rate() * months as f64 / 12.0;
    names
        .iter()
        .filter_map(|&k| {
            let c = ctx.bars(ctx.sym(k)).close;
            let r = c[to] / c[from] - 1.0;
            (r.is_finite() && r > cash).then_some((k, r))
        })
        .collect()
}

/// Annualised vol of the equal-weight basket of `picks` over the last `n` bars.
fn basket_vol(ctx: &BarContext, picks: &[usize], n: usize) -> Option<f64> {
    let i = ctx.i;
    if picks.is_empty() || n < 2 || i < n {
        return None;
    }
    let closes: Vec<&[f64]> = picks.iter().map(|&k| ctx.bars(ctx.sym(k)).close).collect();
    let r: Vec<f64> = (i + 1 - n..=i)
        .map(|j| closes.iter().map(|c| c[j] / c[j - 1] - 1.0).sum::<f64>() / closes.len() as f64)
        .collect();
    Some(stdev_sample(&r) * SQRT_252)
}

/// Picks of each past rebalance: `(bar index, universe positions)`, oldest first.
#[derive(Default)]
struct History(Vec<(usize, Vec<usize>)>);

impl History {
    /// Annualised vol of the unscaled strategy's own daily returns over the last `n` bars: on
    /// bar `j` it held, at full exposure and equal weight, the picks of the last rebalance
    /// before `j` (none = cash, a zero return). `None` until it has `n / 2` days of its own.
    fn own_vol(&self, ctx: &BarContext, n: usize) -> Option<f64> {
        let first = self.0.first()?.0;
        let i = ctx.i;
        let from = (first + 1).max(i.saturating_sub(n) + 1);
        if i < from || i + 1 - from < (n / 2).max(2) {
            return None;
        }
        let mut f = 0;
        let r: Vec<f64> = (from..=i)
            .map(|j| {
                while f + 1 < self.0.len() && self.0[f + 1].0 < j {
                    f += 1;
                }
                let picks = &self.0[f].1;
                if picks.is_empty() {
                    return 0.0;
                }
                picks
                    .iter()
                    .map(|&k| {
                        let c = ctx.bars(ctx.sym(k)).close;
                        c[j] / c[j - 1] - 1.0
                    })
                    .sum::<f64>()
                    / picks.len() as f64
            })
            .collect();
        Some(stdev_sample(&r) * SQRT_252)
    }

    fn push(&mut self, i: usize, picks: Vec<usize>) {
        self.0.push((i, picks));
        // A year of rebalances is more than any vol window needs.
        if self.0.len() > 40 {
            self.0.remove(0);
        }
    }
}

// ------------------------------------------------------------------ R28-1

fn residual_info() -> StrategyInfo {
    let description = concat!(
        "Monthly. Regress each stock's daily returns on the market's over the last `reg_days` bars (beta and alpha). Its residual momentum is the sum of its daily residuals (return minus alpha minus beta x market) over the formation window, from `lookback_months` to `skip_months` month ends ago, divided by their standard deviation: a t-statistic of stock-specific return, so a high-beta name does not win just because the market rose. Like the paper, alpha is left out: the score is the recent stock-specific return relative to the name's own longer-run alpha, so the regression window must be longer than the formation window. Hold the `top_n` best names with a positive score at 1/top_n each (unfilled slots in cash). With `target_vol` > 0 the whole book is scaled to min(1, target_vol / the picks' 63-bar realised vol).",
        market_note!(),
        "Residual momentum had about half the volatility and twice the Sharpe of plain momentum as a long-short decile spread (Blitz, Huij & Martens, 1930-2009); a long-only top 3 to 10 of large caps keeps most of the market's risk and is concentrated in a handful of names, so expect stock-specific drawdowns of 30-50%."
    );
    equity_info(
        Meta {
            id: "residual_momentum",
            name: "Residual (idiosyncratic) momentum",
            citation: "Blitz, Huij & Martens (2011), Residual Momentum, Journal of Empirical Finance 18(3); Gutierrez & Pirinsky (2007), Momentum, Reversal, and the Trading Behaviors of Institutions, Journal of Financial Markets 10(1)",
            description,
        },
        vec![
            p("reg_days", "Beta regression window (bars)", 504.0, 378.0, 756.0),
            p("lookback_months", "Formation start (months ago)", 12.0, 3.0, 12.0),
            p("skip_months", "Formation end (months ago)", 1.0, 0.0, 3.0),
            p("top_n", "Names held", 5.0, 1.0, 20.0),
            p("target_vol", "Target annual vol (0 = off)", 0.0, 0.0, 0.6),
        ],
        SPY_LARGECAP,
        (3, 100),
    )
}

struct ResidualMomentum(Params);
impl ResidualMomentum {
    fn new(p: Params) -> Self {
        Self(p)
    }
}

/// Residual-momentum score of the name at universe position `k`: residual t-statistic over
/// bars `from+1..=to`, with beta and alpha fitted on the `reg` bars up to now.
fn residual_score(
    ctx: &BarContext,
    mkt: &[f64],
    k: usize,
    from: usize,
    to: usize,
    reg: usize,
) -> Option<f64> {
    let i = ctx.i;
    let c = ctx.bars(ctx.sym(k)).close;
    let r = |j: usize| c[j] / c[j - 1] - 1.0;
    // `mkt[j]` is the market return on bar j (index 0 unused).
    let lo = i + 1 - reg;
    let n = reg as f64;
    let pairs: Vec<(f64, f64)> = (lo..=i).map(|j| (mkt[j], r(j))).collect();
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = pairs.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f64 = pairs.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    if sxx <= 1e-18 {
        return None;
    }
    let beta = sxy / sxx;
    let alpha = my - beta * mx;
    let e: Vec<f64> = (from + 1..=to)
        .map(|j| r(j) - alpha - beta * mkt[j])
        .collect();
    if e.len() < 10 {
        return None;
    }
    let sd = stdev_sample(&e);
    (sd > 1e-12).then(|| e.iter().sum::<f64>() / (sd * (e.len() as f64).sqrt()))
}

impl Strategy for ResidualMomentum {
    fn info(&self) -> StrategyInfo {
        residual_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let g = |k: &str| self.0.get(k) as usize;
        let (reg, l, skip) = (
            g("reg_days").max(20),
            g("lookback_months"),
            g("skip_months"),
        );
        let Some((from, to)) = formation(ctx, l, skip) else {
            return;
        };
        let i = ctx.i;
        // Need the regression window and the formation window inside the data.
        if i < reg + 1 || from < 1 {
            return;
        }
        let ns = names(ctx);
        let start = from.min(i + 1 - reg);
        let mut mkt = vec![0.0; i + 1];
        for (j, m) in mkt.iter_mut().enumerate().skip(start.max(1)) {
            *m = market_ret(ctx, &ns, j);
        }
        let scored: Vec<(usize, f64)> = ns
            .iter()
            .filter_map(|&k| residual_score(ctx, &mkt, k, from, to, reg).map(|s| (k, s)))
            .filter(|x| x.1 > 0.0)
            .collect();
        let top = g("top_n").clamp(1, ns.len().max(1));
        let picks = best(scored, top);
        let tv = self.0.get("target_vol");
        let exposure = if tv > 0.0 {
            match basket_vol(ctx, &picks, 63) {
                Some(v) if v > 1e-9 => (tv / v).min(1.0),
                _ => 1.0,
            }
        } else {
            1.0
        };
        hold(ctx, &picks, top, exposure);
    }
}

// ------------------------------------------------------------------ R28-2

fn risk_managed_info() -> StrategyInfo {
    let description = concat!(
        "Monthly. Rank the names by total return from `lookback_months` to `skip_months` month ends ago and pick the `top_n` that beat cash. Exposure = min(1, `target_vol` / the strategy's own realised vol): the vol of the daily returns the unscaled strategy earned over the last `vol_days` bars holding each month's picks (Barroso & Santa-Clara scale by momentum's own past 6-month vol, which forecasts its next-month vol well). Until it has half a window of its own history it uses the current picks' basket vol. The exposure is split evenly over `top_n` slots; the rest is cash.",
        market_note!(),
        "The paper's long-short version nearly doubled momentum's Sharpe (0.53 to 0.97) and removed most of its crashes; long-only and unlevered, this can only cut exposure when vol is high, never add it, so it keeps the market's crashes in a milder form and lags in calm bull markets when `target_vol` is low."
    );
    equity_info(
        Meta {
            id: "risk_managed_momentum",
            name: "Risk-managed momentum (scaled by its own volatility)",
            citation: "Barroso & Santa-Clara (2015), Momentum Has Its Moments, Journal of Financial Economics 116(1); Jegadeesh & Titman (1993), JF 48(1)",
            description,
        },
        vec![
            p("lookback_months", "Lookback (months)", 12.0, 3.0, 12.0),
            p("skip_months", "Skip most recent (months)", 1.0, 0.0, 3.0),
            p("top_n", "Names held", 5.0, 1.0, 20.0),
            p("target_vol", "Target annual vol", 0.25, 0.05, 0.8),
            p("vol_days", "Own-vol window (bars)", 126.0, 21.0, 252.0),
        ],
        SPY_LARGECAP,
        (3, 100),
    )
}

struct RiskManagedMomentum {
    p: Params,
    hist: History,
}
impl RiskManagedMomentum {
    fn new(p: Params) -> Self {
        Self {
            p,
            hist: History::default(),
        }
    }
}

/// The 12-1 winners: the `top` best names by formation return that beat cash.
fn momentum_picks(ctx: &BarContext, p: &Params) -> Option<(Vec<usize>, usize)> {
    let g = |k: &str| p.get(k) as usize;
    let (l, skip) = (g("lookback_months"), g("skip_months"));
    let (from, to) = formation(ctx, l, skip)?;
    let ns = names(ctx);
    let top = g("top_n").clamp(1, ns.len().max(1));
    Some((best(winners(ctx, &ns, from, to, l - skip), top), top))
}

impl Strategy for RiskManagedMomentum {
    fn info(&self) -> StrategyInfo {
        risk_managed_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let Some((picks, top)) = momentum_picks(ctx, &self.p) else {
            return;
        };
        let n = self.p.get("vol_days") as usize;
        let vol = self
            .hist
            .own_vol(ctx, n)
            .or_else(|| basket_vol(ctx, &picks, n));
        let exposure = match vol {
            Some(v) if v > 1e-9 => (self.p.get("target_vol") / v).min(1.0),
            _ => 0.0,
        };
        self.hist.push(ctx.i, picks.clone());
        hold(ctx, &picks, top, exposure);
    }
}

// ------------------------------------------------------------------ R28-3

fn dynamic_info() -> StrategyInfo {
    let description = concat!(
        "Monthly. The same 12-1 winners as risk-managed momentum (`top_n` names that beat cash), sized like Daniel & Moskowitz's dynamic strategy: weight proportional to forecast mean over forecast variance. Variance is the unscaled strategy's own over `vol_days` bars, so exposure = min(1, (`target_vol` / own vol)^2), which cuts harder than a vol target when vol spikes. The mean forecast drops in the state where momentum crashes: when the market's return over the last `bear_months` months is negative, exposure is multiplied by max(0, 1 - `panic` x the market's 126-bar variance / its long-run average variance), so a bear market with high volatility (the rebound that wrecked momentum in 1932 and 2009) puts the book in cash.",
        market_note!(),
        "The paper's long-short version roughly doubled static momentum's Sharpe; long-only it mostly trims exposure in turbulent bear markets and can sit in cash through the first leg of a rebound."
    );
    equity_info(
        Meta {
            id: "dynamic_momentum",
            name: "Dynamic momentum (crash-state de-risking)",
            citation: "Daniel & Moskowitz (2016), Momentum Crashes, Journal of Financial Economics 122(2); Barroso & Santa-Clara (2015), JFE 116(1)",
            description,
        },
        vec![
            p("lookback_months", "Lookback (months)", 12.0, 3.0, 12.0),
            p("skip_months", "Skip most recent (months)", 1.0, 0.0, 3.0),
            p("top_n", "Names held", 5.0, 1.0, 20.0),
            p("target_vol", "Risk level (annual vol)", 0.3, 0.05, 0.8),
            p("vol_days", "Own-vol window (bars)", 126.0, 21.0, 252.0),
            p("bear_months", "Bear-market lookback (months)", 24.0, 6.0, 36.0),
            p("panic", "Bear x variance cut", 0.5, 0.0, 2.0),
        ],
        SPY_LARGECAP,
        (3, 100),
    )
}

struct DynamicMomentum {
    p: Params,
    hist: History,
}
impl DynamicMomentum {
    fn new(p: Params) -> Self {
        Self {
            p,
            hist: History::default(),
        }
    }
}

/// Crash-state multiplier: 1 unless the market's trailing `bear_months` return is negative,
/// then max(0, 1 - panic x recent variance / long-run variance).
fn crash_scale(ctx: &BarContext, bear_months: usize, panic: f64) -> f64 {
    let ns = names(ctx);
    let i = ctx.i;
    let ends = month_ends(ctx.bars(ctx.sym(0)).t);
    let n = ends.len();
    if n <= bear_months || i < 127 {
        return 1.0;
    }
    let from = ends[n - 1 - bear_months];
    let r: Vec<f64> = (1..=i).map(|j| market_ret(ctx, &ns, j)).collect();
    // r[j-1] is the market return on bar j.
    let bear_ret = r[from..i].iter().fold(1.0, |acc, x| acc * (1.0 + x)) - 1.0;
    if bear_ret >= 0.0 {
        return 1.0;
    }
    let recent = r[i - 126..i].iter().map(|x| x * x).sum::<f64>() / 126.0;
    let long = r.iter().map(|x| x * x).sum::<f64>() / r.len() as f64;
    if long <= 1e-18 {
        return 1.0;
    }
    (1.0 - panic * recent / long).max(0.0)
}

impl Strategy for DynamicMomentum {
    fn info(&self) -> StrategyInfo {
        dynamic_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let Some((picks, top)) = momentum_picks(ctx, &self.p) else {
            return;
        };
        let n = self.p.get("vol_days") as usize;
        let vol = self
            .hist
            .own_vol(ctx, n)
            .or_else(|| basket_vol(ctx, &picks, n));
        let base = match vol {
            Some(v) if v > 1e-9 => (self.p.get("target_vol") / v).powi(2).min(1.0),
            _ => 0.0,
        };
        let scale = crash_scale(ctx, self.p.get("bear_months") as usize, self.p.get("panic"));
        self.hist.push(ctx.i, picks.clone());
        hold(ctx, &picks, top, base * scale);
    }
}

// ------------------------------------------------------------------ R28-4

fn frog_info() -> StrategyInfo {
    let description = concat!(
        "Every `hold_months` month ends. Rank the names by total return from `lookback_months` to `skip_months` month ends ago; keep the best `pre_frac` of them that beat cash. Among those, hold the `top_n` with the lowest information discreteness ID = sign(return) x (share of down days - share of up days) over the same window: winners that got there in many small up days (continuous information, which investors under-react to, like a frog in slowly heating water) rather than in a few jumps. Equal weight 1/top_n, the rest in cash.",
        market_note!(),
        "Da, Gurun & Warachka found the continuous-information winners earned about 8 percentage points more over six months than the discrete ones, with momentum that lasted longer; long only on a few large caps this is a concentrated bet on smooth trends and falls hard when they reverse."
    );
    equity_info(
        Meta {
            id: "frog_momentum",
            name: "Frog-in-the-pan momentum (continuous information)",
            citation: "Da, Gurun & Warachka (2014), Frog in the Pan: Continuous Information and Momentum, Review of Financial Studies 27(7)",
            description,
        },
        vec![
            p("lookback_months", "Lookback (months)", 12.0, 3.0, 12.0),
            p("skip_months", "Skip most recent (months)", 1.0, 0.0, 3.0),
            p("pre_frac", "Winners kept before the ID sort", 0.4, 0.1, 1.0),
            p("top_n", "Names held", 5.0, 1.0, 20.0),
            p("hold_months", "Rebalance every (months)", 1.0, 1.0, 6.0),
        ],
        SPY_LARGECAP,
        (3, 100),
    )
}

struct FrogMomentum {
    p: Params,
    months: usize,
}
impl FrogMomentum {
    fn new(p: Params) -> Self {
        Self { p, months: 0 }
    }
}

/// Information discreteness over bars `from+1..=to`: sign(total return) x (%down - %up).
fn discreteness(c: &[f64], from: usize, to: usize) -> f64 {
    let n = (to - from) as f64;
    let (mut up, mut down) = (0.0, 0.0);
    for j in from + 1..=to {
        let r = c[j] / c[j - 1] - 1.0;
        if r > 0.0 {
            up += 1.0;
        } else if r < 0.0 {
            down += 1.0;
        }
    }
    let sign = if c[to] >= c[from] { 1.0 } else { -1.0 };
    sign * (down - up) / n.max(1.0)
}

impl Strategy for FrogMomentum {
    fn info(&self) -> StrategyInfo {
        frog_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !rebalance_due(ctx) {
            return;
        }
        let g = |k: &str| self.p.get(k) as usize;
        let every = g("hold_months").max(1);
        let due = ctx.first || self.months.is_multiple_of(every);
        self.months += 1;
        if !due {
            return;
        }
        let (l, skip) = (g("lookback_months"), g("skip_months"));
        let Some((from, to)) = formation(ctx, l, skip) else {
            // Not enough history yet: try again at the next month end.
            self.months = 0;
            return;
        };
        let ns = names(ctx);
        let top = g("top_n").clamp(1, ns.len().max(1));
        let keep = ((self.p.get("pre_frac") * ns.len() as f64).ceil() as usize).max(top);
        let pre = best(winners(ctx, &ns, from, to, l - skip), keep);
        let scored: Vec<(usize, f64)> = pre
            .into_iter()
            .map(|k| (k, -discreteness(ctx.bars(ctx.sym(k)).close, from, to)))
            .collect();
        let picks = best(scored, top);
        hold(ctx, &picks, top, 1.0);
    }
}
