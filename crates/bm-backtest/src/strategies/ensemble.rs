//! Round 28 (ensemble): several weakly correlated rules run as sleeves inside one strategy,
//! combined at a fixed risk budget and levered to a portfolio volatility target through
//! leveraged index funds. Every sleeve is computed here from the bars (no strategy calls
//! another through the broker). Long only, no margin: exposure above 1x comes only from the
//! leveraged twins in the universe, and only while the equity index is calm. Signals use bars
//! up to the current close and fill at the next open, like the rest of the catalog.
//!
//! Universe layout: four underlyings, then (optionally) their leveraged twins in the same
//! order. 0 is the equity index of the volatility-target sleeve (SPY), 1 the index of the trend
//! sleeve (QQQ), 2 and 3 the two defensive trend assets (TLT, GLD); 4..8 their k-times funds
//! (UPRO, TQQQ, TMF, UGL). A twin's multiple is read from the data (the slope of its daily
//! returns on its underlying's over the last 63 bars), so any daily-reset fund fits.

use super::equity::rebalance_due;
use super::riskmanaged::{ret, SQRT_252};
use super::{equity_info, p, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{rsi, sma, stdev_sample};
use crate::types::StrategyInfo;

pub(crate) fn defs() -> Vec<Def> {
    vec![
        Def {
            info: turbo_info,
            build: |p| Box::new(Ensemble::new(p, Mode::EqualRisk)),
        },
        Def {
            info: kelly_info,
            build: |p| Box::new(Ensemble::new(p, Mode::Kelly)),
        },
        Def {
            info: dip_info,
            build: |p| Box::new(Ensemble::new(p, Mode::Dip)),
        },
    ]
}

const SYMS: [&str; 8] = ["SPY", "QQQ", "TLT", "GLD", "UPRO", "TQQQ", "TMF", "UGL"];
/// Underlyings: the sleeves trade these (or their twins).
const N_UNDER: usize = 4;
/// Sleeve slots: vol target, QQQ trend, defensive trend, RSI(2) dip (the last only in `Mode::Dip`).
const SLEEVES: usize = 4;
/// Trend votes of the QQQ sleeve (as `trend_ensemble`) and of the defensive sleeve (as
/// `multi_tsmom_vol`).
const TREND_LB: [usize; 3] = [21, 63, 252];
const DEF_LB: [usize; 4] = [21, 63, 126, 252];
/// Share of equity the weights may use (the rest pays costs).
const BUDGET: f64 = 0.99;
/// Bars behind a twin's multiple, and the smallest multiple treated as leveraged.
const BETA_WINDOW: usize = 63;
const MIN_MULTIPLE: f64 = 1.5;
/// Drawdown brake: peak equity over this many bars, and the least exposure it leaves.
const DD_WINDOW: usize = 252;
const BRAKE_FLOOR: f64 = 0.25;
/// Calm test: 21-bar realised vol of the equity index.
const CALM_WINDOW: usize = 21;
/// Dip sleeve (as the catalog's `rsi2`): trend SMA, exit SMA and RSI warm-up bars.
const DIP_TREND: usize = 200;
const DIP_EXIT: usize = 5;
const RSI_TAIL: usize = 100;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// Each sleeve one third of the risk budget.
    EqualRisk,
    /// Each sleeve sized by a fraction of its trailing Kelly volatility.
    Kelly,
    /// Equal risk across four sleeves: the three above plus an RSI(2) dip buy on SPY.
    Dip,
}

impl Mode {
    fn sleeves(self) -> usize {
        if self == Mode::Dip {
            4
        } else {
            3
        }
    }
}

fn common_params() -> Vec<crate::types::ParamSpec> {
    vec![
        p(
            "target_vol",
            "Portfolio target vol (annual)",
            0.25,
            0.05,
            0.6,
        ),
        p("max_lev", "Max gross exposure (x equity)", 2.0, 1.0, 3.0),
        p(
            "calm_vol",
            "Lever only below this index vol",
            0.25,
            0.05,
            2.0,
        ),
        p("dd_max", "Drawdown brake depth (0 = off)", 0.25, 0.0, 0.6),
        p("cov_window", "Covariance window (bars)", 63.0, 21.0, 252.0),
        p("lambda", "EWMA lambda (sleeve vol)", 0.94, 0.8, 0.99),
        p("band", "Rebalance band (weight)", 0.05, 0.01, 0.3),
    ]
}

// ------------------------------------------------------------------ turbo_ensemble

fn turbo_info() -> StrategyInfo {
    equity_info(
        Meta {
            id: "turbo_ensemble",
            name: "Turbo ensemble: three equal-risk sleeves levered to a vol target",
            citation: "Asness, Frazzini & Pedersen (2012), Leverage Aversion and Risk Parity, FAJ 68(1); Moreira & Muir (2017), Volatility-Managed Portfolios, JF 72(4); Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Grossman & Zhou (1993), Optimal Investment Strategies for Controlling Drawdowns, Math. Finance 3(3)",
            description: "Three sleeves computed from the bars, each scaled to one unit of risk by its own EWMA vol: (1) volatility targeting on the first symbol (SPY, always long), (2) a three-lookback trend vote on the second (QQQ: 21, 63, 252 bars, return over cash; 0 to 100% on), (3) a four-lookback trend vote on each of two defensive assets (TLT and GLD, half each). The sleeves get equal shares of the risk budget, and the book is scaled so that, with every sleeve fully on, its forecast vol (sample covariance over `cov_window` bars) equals `target_vol`; a sleeve that is off frees its risk instead of handing it to the others. Gross exposure is capped at `max_lev`. Exposure above 1x is bought through the leveraged twins (symbols 5 to 8: UPRO, TQQQ, TMF, UGL), and only while the first symbol's 21-bar vol is below `calm_vol`; otherwise the book is held at 1x or less in the plain funds. A drawdown brake (Grossman-Zhou style) multiplies every weight by 1 - drawdown / `dd_max` from the strategy's own 252-bar equity peak, never below 0.25. Risk, plainly: at the default 25% target the book runs about 1.5 to 2x the market's volatility, and through 3x funds that reset daily; a gap down before the vol estimate reacts (as in March 2020) can cost 30-45% of equity, and the equity sleeves are highly correlated with each other, so this is mostly one levered equity bet with a trend-following brake and a bond/gold side.",
        },
        common_params(),
        &SYMS,
        (4, 8),
    )
}

// ------------------------------------------------------------------ turbo_dip_ensemble

fn dip_info() -> StrategyInfo {
    let mut params = common_params();
    params.push(p(
        "rsi_entry",
        "Dip sleeve: RSI(2) entry below",
        10.0,
        1.0,
        30.0,
    ));
    equity_info(
        Meta {
            id: "turbo_dip_ensemble",
            name: "Turbo ensemble plus an RSI(2) dip sleeve (four equal-risk sleeves)",
            citation: "Connors & Alvarez (2008), Short Term Trading Strategies That Work; Asness, Frazzini & Pedersen (2012), FAJ 68(1); Moreira & Muir (2017), JF 72(4); Hurst, Ooi & Pedersen (2017), JPM 44(1); Grossman & Zhou (1993), Math. Finance 3(3)",
            description: "`turbo_ensemble` with a fourth sleeve that trades against the other three's timing: a short-term dip buy on the first symbol (SPY) as the catalog's `rsi2` (on when RSI(2) closes below `rsi_entry` while the close is above its 200-bar SMA, off when the close rises above its 5-bar SMA), at one unit of risk while on. The four sleeves (volatility target on SPY, trend vote on QQQ, trend votes on TLT and GLD, the dip) share the risk budget equally, the book is sized so that with every sleeve on its forecast vol equals `target_vol` (a sleeve that is off, as the dip sleeve is most days, leaves its risk unused), gross exposure is capped at `max_lev`, exposure above 1x goes through the leveraged twins (UPRO, TQQQ, TMF, UGL) only while SPY's 21-bar vol is below `calm_vol`, and the drawdown brake of `turbo_ensemble` applies. Risk, plainly: the dip sleeve buys falling markets with no stop, adding SPY exposure in a slide until the 200-bar SMA breaks; through 3x funds a dip that keeps falling costs three times as much. The equity sleeves remain highly correlated, so this is still mostly one levered equity bet.",
        },
        params,
        &SYMS,
        (4, 8),
    )
}

// ------------------------------------------------------------------ kelly_ensemble

fn kelly_info() -> StrategyInfo {
    let mut params = common_params();
    params.push(p("kelly", "Kelly fraction", 0.5, 0.1, 1.0));
    params.push(p(
        "kelly_window",
        "Kelly estimate window (bars)",
        756.0,
        252.0,
        1260.0,
    ));
    equity_info(
        Meta {
            id: "kelly_ensemble",
            name: "Kelly-capped ensemble: sleeves sized by trailing Kelly, vol capped",
            citation: "Kelly (1956), A New Interpretation of Information Rate, Bell Sys. Tech. J. 35(4); MacLean, Thorp & Ziemba (2010), Good and Bad Properties of the Kelly Criterion; Asness, Frazzini & Pedersen (2012), FAJ 68(1); Grossman & Zhou (1993), Math. Finance 3(3)",
            description: "The three sleeves of `turbo_ensemble` (volatility targeting on SPY, a trend vote on QQQ, trend votes on TLT and GLD), each at one unit of risk. Each sleeve's daily excess return over cash is tracked from the bars, and over the last `kelly_window` bars its Sharpe ratio sets its size: a sleeve runs at `kelly` x its Sharpe in annual vol (the Kelly volatility of a sleeve is its Sharpe ratio), and a sleeve with a negative trailing Sharpe is not held. The book's forecast vol (sample covariance over `cov_window` bars) is then capped at `target_vol` (scaled down only, never up), gross exposure at `max_lev`. Exposure above 1x is bought through the leveraged twins (UPRO, TQQQ, TMF, UGL) only while SPY's 21-bar vol is below `calm_vol`, and the drawdown brake of `turbo_ensemble` applies. Risk, plainly: trailing Sharpe ratios over three years carry a standard error near 0.6, so the sizes are noisy and lag regime changes; full Kelly on a wrong estimate overbets, which is why the default is half Kelly with a vol cap. Expect it to run near the cap after long bull markets, when equity sleeves look best, which is also when they are most crowded.",
        },
        params,
        &SYMS,
        (4, 8),
    )
}

// ------------------------------------------------------------------ the shared sleeve engine

struct Ensemble {
    p: Params,
    mode: Mode,
    /// EWMA daily variance of each underlying, as of bar `seen - 1`.
    var: [f64; N_UNDER],
    /// Next bar to fold into the caches.
    seen: usize,
    /// Unit-risk exposures of each sleeve per bar (to the underlyings).
    unit: Vec<[[f64; N_UNDER]; SLEEVES]>,
    /// Daily excess return over cash of each unit sleeve, bar k-1 to k.
    sleeve_ex: Vec<[f64; SLEEVES]>,
    /// Own equity per traded bar, for the drawdown brake.
    eq: Vec<f64>,
    /// Dip sleeve state as of bar `seen - 1`.
    dip_on: bool,
}

impl Ensemble {
    fn new(p: Params, mode: Mode) -> Self {
        Self {
            p,
            mode,
            var: [0.0; N_UNDER],
            seen: 0,
            unit: Vec::new(),
            sleeve_ex: Vec::new(),
            eq: Vec::new(),
            dip_on: false,
        }
    }

    /// Fold bars `seen..=i` into the vol and sleeve caches (only closes up to each bar).
    fn advance(&mut self, ctx: &BarContext) {
        let syms = ctx.symbols();
        let closes: Vec<&[f64]> = (0..N_UNDER).map(|j| ctx.bars(&syms[j]).close).collect();
        let lam = self.p.get("lambda");
        let rf = ctx.rate() / 252.0;
        while self.seen <= ctx.i {
            let k = self.seen;
            let mut r = [0.0; N_UNDER];
            if k >= 1 {
                for j in 0..N_UNDER {
                    let x = closes[j][k] / closes[j][k - 1] - 1.0;
                    r[j] = if x.is_finite() { x } else { 0.0 };
                    self.var[j] = if self.var[j] == 0.0 {
                        r[j] * r[j]
                    } else {
                        lam * self.var[j] + (1.0 - lam) * r[j] * r[j]
                    };
                }
            }
            let ex = match self.unit.last() {
                Some(prev) if k >= 1 => {
                    let mut e = [0.0; SLEEVES];
                    for (s, ex) in e.iter_mut().enumerate() {
                        *ex = (0..N_UNDER).map(|j| prev[s][j] * (r[j] - rf)).sum();
                    }
                    e
                }
                _ => [0.0; SLEEVES],
            };
            self.sleeve_ex.push(ex);
            if self.mode == Mode::Dip {
                self.dip_on = dip_state(closes[0], k, self.dip_on, self.p.get("rsi_entry"));
            }
            let mut u = self.unit_at(&closes, k, ctx.rate());
            if self.dip_on && self.var[0] > 0.0 && k >= 20 {
                u[3][0] = 1.0 / (self.var[0] * 252.0).sqrt();
            }
            self.unit.push(u);
            self.seen += 1;
        }
    }

    /// Unit-risk sleeve exposures at bar `k` (each sleeve fully on = 1 annual vol per asset).
    fn unit_at(&self, closes: &[&[f64]], k: usize, rate: f64) -> [[f64; N_UNDER]; SLEEVES] {
        let mut u = [[0.0; N_UNDER]; SLEEVES];
        if k < 20 {
            return u;
        }
        let sig: Vec<f64> = self.var.iter().map(|v| (v * 252.0).sqrt()).collect();
        let inv = |j: usize| if sig[j] > 1e-6 { 1.0 / sig[j] } else { 0.0 };
        let votes = |j: usize, lb: &[usize]| -> f64 {
            let c = &closes[j][..=k];
            let mut up = 0usize;
            for &l in lb {
                match ret(c, l) {
                    Some(x) if x > rate * l as f64 / 252.0 => up += 1,
                    Some(_) => {}
                    None => return 0.0,
                }
            }
            up as f64 / lb.len() as f64
        };
        u[0][0] = inv(0);
        u[1][1] = votes(1, &TREND_LB) * inv(1);
        u[2][2] = 0.5 * votes(2, &DEF_LB) * inv(2);
        u[2][3] = 0.5 * votes(3, &DEF_LB) * inv(3);
        u
    }

    /// Annualised trailing Sharpe of each unit sleeve over the Kelly window (`None` until the
    /// window has a year of history).
    fn sleeve_sharpe(&self) -> [Option<f64>; SLEEVES] {
        let w = self.p.get("kelly_window") as usize;
        let n = self.sleeve_ex.len();
        let from = n.saturating_sub(w).max(1);
        let mut out = [None; SLEEVES];
        if n - from < 252 {
            return out;
        }
        for (s, o) in out.iter_mut().enumerate() {
            let x: Vec<f64> = self.sleeve_ex[from..].iter().map(|e| e[s]).collect();
            let sd = stdev_sample(&x);
            if sd > 1e-12 {
                let m = x.iter().sum::<f64>() / x.len() as f64;
                *o = Some(m / sd * SQRT_252);
            }
        }
        out
    }

    /// Target exposure to each underlying at this close, before the drawdown brake, and
    /// whether the twins may be used (the index is calm and the universe has them).
    fn exposures(&self, ctx: &BarContext) -> ([f64; N_UNDER], bool) {
        let u = self.unit[ctx.i];
        let syms = ctx.symbols();
        let n = self.p.get("cov_window") as usize;
        let rets: Vec<Vec<f64>> = (0..N_UNDER)
            .map(|j| tail_returns(ctx.bars(&syms[j]).close, n))
            .collect();
        if rets.iter().any(Vec::is_empty) {
            return ([0.0; N_UNDER], false);
        }
        let vol = |e: &[f64; N_UNDER]| book_vol(&rets, e);
        let target = self.p.get("target_vol");
        let mut e = [0.0; N_UNDER];
        match self.mode {
            Mode::EqualRisk | Mode::Dip => {
                let ns = self.mode.sleeves();
                let a = 1.0 / ns as f64;
                for us in u.iter().take(ns) {
                    for (x, y) in e.iter_mut().zip(us) {
                        *x += a * y;
                    }
                }
                // Size the book as if every sleeve were fully on, so a sleeve that is off
                // leaves its risk unused.
                let full = full_on(&self.var, ns);
                let v = vol(&full.map(|x| x / ns as f64));
                let scale = if v > 1e-9 { target / v } else { 0.0 };
                e.iter_mut().for_each(|x| *x *= scale);
            }
            Mode::Kelly => {
                let kf = self.p.get("kelly");
                for (s, sr) in self.sleeve_sharpe().iter().enumerate() {
                    let a = sr.map_or(0.0, |x| (kf * x).max(0.0));
                    for j in 0..N_UNDER {
                        e[j] += a * u[s][j];
                    }
                }
                let v = vol(&e);
                if v > target {
                    e.iter_mut().for_each(|x| *x *= target / v);
                }
            }
        }
        let gross: f64 = e.iter().sum();
        let calm = ann_vol_simple(ctx.bars(&syms[0]).close, CALM_WINDOW)
            .is_some_and(|v| v < self.p.get("calm_vol"));
        let lever = calm && syms.len() > N_UNDER;
        let cap = if lever { self.p.get("max_lev") } else { BUDGET };
        if gross > cap {
            e.iter_mut().for_each(|x| *x *= cap / gross);
        }
        (e, lever)
    }

    /// Exposure multiplier from the strategy's own drawdown off its 252-bar peak.
    fn brake(&self) -> f64 {
        let d = self.p.get("dd_max");
        if d <= 0.0 || self.eq.is_empty() {
            return 1.0;
        }
        let from = self.eq.len().saturating_sub(DD_WINDOW);
        let peak = self.eq[from..].iter().copied().fold(f64::MIN, f64::max);
        let dd = 1.0 - self.eq[self.eq.len() - 1] / peak;
        (1.0 - dd / d).clamp(BRAKE_FLOOR, 1.0)
    }
}

/// Dip sleeve state after bar `k`: enter on RSI(2) below `entry` above the 200-bar SMA, leave
/// on a close above the 5-bar SMA (the catalog's `rsi2`).
fn dip_state(c: &[f64], k: usize, on: bool, entry: f64) -> bool {
    let c = &c[..=k];
    let (Some(trend), Some(exit)) = (sma(c, DIP_TREND), sma(c, DIP_EXIT)) else {
        return false;
    };
    let close = c[k];
    if on {
        close <= exit
    } else {
        close > trend && rsi(&c[c.len().saturating_sub(RSI_TAIL)..], 2).is_some_and(|r| r < entry)
    }
}

/// Every sleeve fully on (`ns` sleeves): unit exposures with all votes at 1.
fn full_on(var: &[f64; N_UNDER], ns: usize) -> [f64; N_UNDER] {
    let inv = |j: usize| {
        let s = (var[j] * 252.0).sqrt();
        if s > 1e-6 {
            1.0 / s
        } else {
            0.0
        }
    };
    let dip = if ns > 3 { inv(0) } else { 0.0 };
    [inv(0) + dip, inv(1), 0.5 * inv(2), 0.5 * inv(3)]
}

/// Daily simple returns of the last `n` bars (empty without the history).
fn tail_returns(c: &[f64], n: usize) -> Vec<f64> {
    if n < 2 || c.len() <= n {
        return Vec::new();
    }
    c[c.len() - n - 1..]
        .windows(2)
        .map(|w| w[1] / w[0] - 1.0)
        .collect()
}

fn ann_vol_simple(c: &[f64], n: usize) -> Option<f64> {
    let r = tail_returns(c, n);
    (!r.is_empty()).then(|| stdev_sample(&r) * SQRT_252)
}

/// Annualised vol of exposures `e` to assets with daily returns `rets` (sample covariance).
fn book_vol(rets: &[Vec<f64>], e: &[f64; N_UNDER]) -> f64 {
    let n = rets.iter().map(Vec::len).min().unwrap_or(0);
    if n < 3 {
        return 0.0;
    }
    let port: Vec<f64> = (0..n)
        .map(|t| (0..N_UNDER).map(|j| e[j] * rets[j][t]).sum())
        .collect();
    stdev_sample(&port) * SQRT_252
}

/// Daily-return slope of `lev` on `under` over the last `n` bars (the fund's multiple).
fn multiple(lev: &[f64], under: &[f64], n: usize) -> Option<f64> {
    let (a, b) = (tail_returns(under, n), tail_returns(lev, n));
    if a.is_empty() || a.len() != b.len() {
        return None;
    }
    let m = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / m, b.iter().sum::<f64>() / m);
    let (mut sab, mut saa) = (0.0, 0.0);
    for (x, y) in a.iter().zip(&b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma) * (x - ma);
    }
    (saa > 0.0).then(|| sab / saa)
}

/// Weights per universe symbol that deliver exposures `e` within the cash budget: the plain
/// funds while the gross fits in equity, otherwise the same share `f` of every exposure moved
/// into the twins (multiple k buys k of exposure per unit of capital), the least `f` that fits.
/// Without `lever` the twins are never used.
fn weights(ctx: &BarContext, e: &[f64; N_UNDER], lever: bool) -> Vec<f64> {
    let syms = ctx.symbols();
    let mut w = vec![0.0; syms.len()];
    let gross: f64 = e.iter().sum();
    if gross <= BUDGET || !lever {
        let s = if gross > BUDGET { BUDGET / gross } else { 1.0 };
        for j in 0..N_UNDER {
            w[j] = e[j] * s;
        }
        return w;
    }
    let k: Vec<Option<f64>> = (0..N_UNDER)
        .map(|j| {
            let t = syms.get(N_UNDER + j)?;
            multiple(ctx.bars(t).close, ctx.bars(&syms[j]).close, BETA_WINDOW)
                .map(|b| (b * 2.0).round() / 2.0)
                .filter(|b| *b >= MIN_MULTIPLE)
                .map(|b| b.min(4.0))
        })
        .collect();
    let saved: f64 = (0..N_UNDER)
        .map(|j| k[j].map_or(0.0, |kk| e[j] * (1.0 - 1.0 / kk)))
        .sum();
    let mut e = *e;
    let mut f = if saved > 1e-12 {
        (gross - BUDGET) / saved
    } else {
        f64::INFINITY
    };
    if f > 1.0 {
        // Not reachable even all in twins: shrink everything to fit.
        let capital: f64 = (0..N_UNDER).map(|j| e[j] / k[j].unwrap_or(1.0)).sum();
        let s = if capital > 0.0 { BUDGET / capital } else { 0.0 };
        e.iter_mut().for_each(|x| *x *= s);
        f = 1.0;
    }
    for j in 0..N_UNDER {
        match k[j] {
            Some(kk) => {
                w[j] = (1.0 - f) * e[j];
                w[N_UNDER + j] = f * e[j] / kk;
            }
            None => w[j] = e[j],
        }
    }
    w
}

impl Strategy for Ensemble {
    fn info(&self) -> StrategyInfo {
        match self.mode {
            Mode::EqualRisk => turbo_info(),
            Mode::Kelly => kelly_info(),
            Mode::Dip => dip_info(),
        }
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if ctx.symbols().len() < N_UNDER {
            return;
        }
        if self.seen > ctx.i + 1 {
            // A rerun from an earlier bar: start the caches over.
            *self = Self::new(self.p.clone(), self.mode);
        }
        self.advance(ctx);
        self.eq.push(ctx.equity());
        let brake = self.brake();
        let (e, lever) = self.exposures(ctx);
        let w = weights(ctx, &e.map(|x| x * brake), lever);
        let syms = ctx.symbols();
        let band = self.p.get("band");
        let moved = syms.iter().zip(&w).any(|(s, &x)| {
            let held = ctx.shares(s) > 0.0;
            (x <= 1e-9 && held) || (x > 1e-9 && (!held || (x - ctx.weight(s)).abs() > band))
        });
        if moved || (rebalance_due(ctx) && w.iter().any(|x| *x > 0.0)) {
            for (s, x) in syms.iter().zip(w) {
                if x > 1e-9 || ctx.shares(s) > 0.0 {
                    ctx.set_weight(s, x.max(0.0));
                }
            }
        }
    }
}
