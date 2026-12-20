//! Round 28 (volcarry): volatility-risk-premium rules that trade the VIX futures funds
//! themselves (SVXY / SVIX short, VIXY / VXX / UVXY long) instead of timing the S&P 500 with
//! the VIX like `vix_term_structure`, `vix_spike_reversion` and `vrp_timing` do.
//!
//! Every rule here shares one hard risk rule, because a short-VIX-futures fund can lose
//! 80-100% of its value in one session and no close-to-close signal can step aside in time:
//! on 5 Feb 2018 the S&P 500 VIX Short-Term Futures Index rose 96.1% between two closes, XIV
//! (-1x) was terminated and SVXY (then -1x) fell from $103.73 to $3.96 NAV. So:
//!
//! - the short-vol fund never holds more than `cap` of equity, and `cap` itself can never exceed
//!   `SHORT_VOL_HARD_CAP` (half of equity): a 100% loss of the fund costs at most about that
//!   share of the account. The weight is trimmed back at every close where it has drifted above
//!   10% over its target (or above the hard cap);
//! - after the fund drops `crash_stop` in a day, or the VIX jumps `vix_jump` in a day, the
//!   short side is closed and stays closed for `cool_off` bars (the circuit breaker).
//!
//! Signals use bars up to the current close and fill at the next open, like the rest of the
//! catalog. Long only (the short exposure comes from holding an inverse fund), no margin.

use super::{equity_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, Params, Strategy};
use crate::indicators::{log_returns, sma, stdev_sample};
use crate::types::{ParamSpec, StrategyInfo};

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
        def!(short_vol_carry_info, ShortVolCarry),
        def!(vol_curve_switch_info, VolCurveSwitch),
        def!(vrp_etp_switch_info, VrpEtpSwitch),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// No parameter value can put more than this share of equity into a short-vol fund.
pub(crate) const SHORT_VOL_HARD_CAP: f64 = 0.5;
/// Ceiling on the long-vol fund's share (it bleeds 50-80% a year in calm markets).
const LONG_VOL_HARD_CAP: f64 = 0.5;
/// Bars of realised vol behind the optional vol targeting of the short-vol fund.
const VOL_WINDOW: usize = 21;

fn guard_params() -> Vec<ParamSpec> {
    vec![
        p("cap", "Max equity in the short-vol fund", 0.4, 0.05, 0.5),
        p(
            "crash_stop",
            "Breaker: fund down this in a day",
            0.2,
            0.05,
            0.9,
        ),
        p(
            "vix_jump",
            "Breaker: VIX up this in a day (0 = off)",
            0.3,
            0.0,
            1.0,
        ),
        p(
            "cool_off",
            "Stay out after a breaker (bars)",
            10.0,
            0.0,
            60.0,
        ),
    ]
}

/// The shared hard rule: the circuit breaker's state and the capped, trimmed sizing.
#[derive(Default)]
struct Breaker {
    prev_vix: Option<f64>,
    /// Bar index before which the short side stays shut.
    shut_until: usize,
}

impl Breaker {
    /// Update on this bar; true while the short side must stay out.
    fn tripped(&mut self, ctx: &BarContext, p: &Params, short_sym: &str) -> bool {
        let c = ctx.bars(short_sym).close;
        let k = c.len();
        let fund_crash = k >= 2 && c[k - 1] / c[k - 2] - 1.0 <= -p.get("crash_stop");
        let vix = ctx.aux("^VIX");
        let jump = p.get("vix_jump");
        let vix_spike = jump > 0.0
            && matches!((vix, self.prev_vix), (Some(v), Some(pv)) if pv > 0.0 && v / pv - 1.0 >= jump);
        if vix.is_some() {
            self.prev_vix = vix;
        }
        if fund_crash || vix_spike {
            self.shut_until = ctx.i + 1 + p.get("cool_off") as usize;
        }
        ctx.i < self.shut_until
    }
}

/// The short-vol fund's capped target: `min(cap, hard cap)`, optionally scaled down by
/// `target_vol` / realised vol of the fund itself.
fn short_target(ctx: &BarContext, p: &Params, sym: &str, target_vol: f64) -> f64 {
    let cap = p.get("cap").clamp(0.0, SHORT_VOL_HARD_CAP);
    if target_vol <= 0.0 {
        return cap;
    }
    let c = ctx.bars(sym).close;
    if c.len() <= VOL_WINDOW {
        return 0.0;
    }
    let v = stdev_sample(&log_returns(&c[c.len() - VOL_WINDOW - 1..])) * 252f64.sqrt();
    if v > 1e-9 {
        (target_vol / v).min(cap)
    } else {
        cap
    }
}

/// Move `sym` toward `w`: always to 0 when the target is 0, otherwise only when the holding is
/// below 80% of target, above 110% of it, or above `hard` (the trim that enforces the cap).
fn steer(ctx: &mut BarContext, sym: &str, w: f64, hard: f64) {
    let held = ctx.shares(sym) > 0.0;
    let cur = ctx.weight(sym);
    if w <= 0.0 {
        if held {
            ctx.set_weight(sym, 0.0);
        }
        return;
    }
    if !held || cur < 0.8 * w || cur > (1.1 * w).min(hard) {
        ctx.set_weight(sym, w.min(hard));
    }
}

fn flat(ctx: &mut BarContext, syms: &[&str]) {
    for s in syms {
        if ctx.shares(s) > 0.0 {
            ctx.set_weight(s, 0.0);
        }
    }
}

/// Hysteresis on the smoothed VIX / VIX3M ratio: on below `enter`, off above `exit`.
#[derive(Default)]
struct Curve {
    ratios: Vec<f64>,
    on: bool,
}

impl Curve {
    /// Smoothed ratio, or `None` without the term structure (the history restarts).
    fn ratio(&mut self, ctx: &BarContext, smooth: f64) -> Option<f64> {
        let (Some(v), Some(v3)) = (ctx.aux("^VIX"), ctx.aux("^VIX3M")) else {
            self.ratios.clear();
            self.on = false;
            return None;
        };
        self.ratios.push(v / v3);
        sma(&self.ratios, (smooth as usize).max(1))
    }
    fn update(&mut self, avg: f64, enter: f64, exit: f64) -> bool {
        if self.on && avg > exit {
            self.on = false;
        } else if !self.on && avg < enter {
            self.on = true;
        }
        self.on
    }
}

macro_rules! blowup {
    () => {
        "Risk, plainly: a short-VIX fund can lose 80-100% in one session (5 Feb 2018: the -1x index lost 96%, SVXY's NAV went $103.73 to $3.96 and XIV was shut down; SVXY has been -0.5x only since 28 Feb 2018). No end-of-day signal avoids that, so the fund is capped at `cap` of equity (never more than half, trimmed back at each close) and a day's loss of the fund costs up to about `cap` of the account; the breaker (fund down `crash_stop`, or VIX up `vix_jump`, in a day) then keeps the short side out for `cool_off` bars. March 2020 was a slower blow-up (the index more than tripled in four weeks) that the curve and breaker exits are meant to catch."
    };
}

// ------------------------------------------------------------------ S106

fn short_vol_carry_info() -> StrategyInfo {
    let mut params = vec![
        p(
            "enter_below",
            "Short vol when VIX/VIX3M below",
            0.95,
            0.8,
            1.1,
        ),
        p("exit_above", "Exit when VIX/VIX3M above", 1.0, 0.9, 1.2),
        p("smooth", "Average the ratio over (days)", 3.0, 1.0, 10.0),
        p(
            "target_vol",
            "Vol target of the fund (0 = off)",
            0.0,
            0.0,
            1.0,
        ),
    ];
    params.extend(guard_params());
    with_aux(
        equity_info(
            Meta {
                id: "short_vol_carry",
                name: "Short-VIX carry with a term-structure gate",
                citation: "Simon & Campasano (2014), The VIX Futures Basis: Evidence and Trading Strategies, Journal of Derivatives 21(3) (short VIX futures in contango); Johnson (2017), Risk Premia and the VIX Term Structure, JFQA 52(6); Cboe VIX Premium Strategy Index (VPD) methodology",
                description: concat!("Holds an inverse VIX-futures fund (SVXY by default; SVIX is -1x) to collect the roll yield of VIX futures in contango, the volatility risk premium. On while the smoothed VIX / VIX3M ratio is below the entry level (curve in contango), off above the exit level (the gap is hysteresis). Optional vol targeting scales the fund down when its own 21-day realised vol is high. Cash at the bill rate otherwise. Needs ^VIX and ^VIX3M; without them it stays in cash.", " ", blowup!()),
            },
            params,
            &["SVXY"],
            (1, 1),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct ShortVolCarry {
    p: Params,
    curve: Curve,
    brk: Breaker,
}
impl ShortVolCarry {
    fn new(p: Params) -> Self {
        Self {
            p,
            curve: Curve::default(),
            brk: Breaker::default(),
        }
    }
}
impl Strategy for ShortVolCarry {
    fn info(&self) -> StrategyInfo {
        short_vol_carry_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let shut = self.brk.tripped(ctx, &self.p, sym);
        let Some(avg) = self.curve.ratio(ctx, self.p.get("smooth")) else {
            flat(ctx, &[sym]);
            return;
        };
        let on = self
            .curve
            .update(avg, self.p.get("enter_below"), self.p.get("exit_above"));
        let w = if on && !shut {
            short_target(ctx, &self.p, sym, self.p.get("target_vol"))
        } else {
            0.0
        };
        steer(ctx, sym, w, SHORT_VOL_HARD_CAP);
    }
}

// ------------------------------------------------------------------ S107

fn vol_curve_switch_info() -> StrategyInfo {
    let mut params = vec![
        p(
            "enter_below",
            "Short vol when VIX/VIX3M below",
            0.95,
            0.8,
            1.1,
        ),
        p(
            "exit_above",
            "Exit short when VIX/VIX3M above",
            1.0,
            0.9,
            1.2,
        ),
        p(
            "long_above",
            "Long vol when VIX/VIX3M above",
            1.05,
            1.0,
            1.3,
        ),
        p("long_cap", "Equity in the long-vol fund", 0.3, 0.0, 0.5),
        p("max_days", "Max long-vol holding (days)", 10.0, 2.0, 30.0),
        p("smooth", "Average the ratio over (days)", 3.0, 1.0, 10.0),
    ];
    params.extend(guard_params());
    with_aux(
        equity_info(
            Meta {
                id: "vol_curve_switch",
                name: "VIX curve long/short switch",
                citation: "Simon & Campasano (2014), The VIX Futures Basis: Evidence and Trading Strategies, Journal of Derivatives 21(3) (short in contango, long in backwardation); Cooper (2013), Easy Volatility Investing, Double-Digit Numerics",
                description: concat!("Two funds: an inverse VIX-futures fund (SVXY) and a long one (VIXY; VXX or UVXY also work). Short vol (SVXY at `cap`) while the smoothed VIX / VIX3M ratio is in contango below the entry level. Long vol (VIXY at `long_cap`) only while the curve is inverted above `long_above` and, when ^VIX9D is supplied, the 9-day VIX is still at or above the VIX (the front is still rising); the long side exits when the ratio falls back under 1 or after `max_days`, because long VIX futures lose most of their value in calm years. Cash otherwise. Needs ^VIX and ^VIX3M; without them it stays in cash. The long leg has a weak published record: backwardation is short-lived and VIXY often drops 10-20% a day as a spike reverts.", " ", blowup!()),
            },
            params,
            &["SVXY", "VIXY"],
            (2, 2),
        ),
        &["^VIX", "^VIX3M", "^VIX9D"],
    )
}

struct VolCurveSwitch {
    p: Params,
    curve: Curve,
    brk: Breaker,
    long_since: Option<usize>,
    /// False after a long trade until the curve is back under `long_above`.
    rearm: bool,
}
impl VolCurveSwitch {
    fn new(p: Params) -> Self {
        Self {
            p,
            curve: Curve::default(),
            brk: Breaker::default(),
            long_since: None,
            rearm: true,
        }
    }
}
impl Strategy for VolCurveSwitch {
    fn info(&self) -> StrategyInfo {
        vol_curve_switch_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (short, long) = (ctx.sym(0), ctx.sym(1));
        let shut = self.brk.tripped(ctx, &self.p, short);
        let Some(avg) = self.curve.ratio(ctx, self.p.get("smooth")) else {
            self.long_since = None;
            flat(ctx, &[short, long]);
            return;
        };
        let on = self
            .curve
            .update(avg, self.p.get("enter_below"), self.p.get("exit_above"));
        // Long vol: inverted curve with the front still rising; exit under 1 or on time, then
        // wait for the curve to fall back under `long_above` before another long trade.
        let front_rising = match (ctx.aux("^VIX9D"), ctx.aux("^VIX")) {
            (Some(v9), Some(v)) => v9 >= v,
            _ => true,
        };
        if let Some(s) = self.long_since {
            if avg < 1.0 || (ctx.i - s) as f64 >= self.p.get("max_days") {
                self.long_since = None;
                self.rearm = false;
            }
        } else {
            if !self.rearm && avg <= self.p.get("long_above") {
                self.rearm = true;
            }
            if self.rearm && avg > self.p.get("long_above") && front_rising {
                self.long_since = Some(ctx.i);
            }
        }
        let long_w = if self.long_since.is_some() {
            self.p.get("long_cap").clamp(0.0, LONG_VOL_HARD_CAP)
        } else {
            0.0
        };
        let short_w = if on && !shut && long_w == 0.0 {
            short_target(ctx, &self.p, short, 0.0)
        } else {
            0.0
        };
        steer(ctx, short, short_w, SHORT_VOL_HARD_CAP);
        steer(ctx, long, long_w, LONG_VOL_HARD_CAP);
    }
}

// ------------------------------------------------------------------ S108

fn vrp_etp_switch_info() -> StrategyInfo {
    let mut params = vec![
        p(
            "hv_window",
            "S&P realised vol window (days)",
            10.0,
            2.0,
            30.0,
        ),
        p("smooth", "Average the VRP over (days)", 5.0, 1.0, 10.0),
        p(
            "threshold",
            "Short vol when VRP above (VIX pts)",
            0.0,
            -2.0,
            5.0,
        ),
        p(
            "long_w",
            "Long-vol weight when VRP below (0 = cash)",
            0.0,
            0.0,
            0.5,
        ),
    ];
    params.extend(guard_params());
    with_aux(
        equity_info(
            Meta {
                id: "vrp_etp_switch",
                name: "VRP switch on VIX funds (Volatility Made Simple rule)",
                citation: "Volatility Made Simple (2014), Chasing the Volatility Risk Premium (practitioner backtest, VIX minus SPY 10-day historical vol, 5-day average); Bollerslev, Tauchen & Zhou (2009), Expected Stock Returns and Variance Risk Premia, RFS 22(11)",
                description: concat!("Volatility risk premium in VIX points: VIX minus the annualised realised vol of the S&P fund (third symbol, SPY) over `hv_window` days x 100, averaged over `smooth` days. Above `threshold` (implied vol rich) it holds the inverse VIX-futures fund (first symbol, SVXY) at `cap`; otherwise cash, or the long fund (second symbol, VIXY) at `long_w`. The published rule held XIV or VXX with all of the account and was always invested; here both legs are capped, and Alvarez Quant Trading's 2023 retest found the rule had decayed badly after its 2014 publication. Needs ^VIX; without it the strategy stays in cash.", " ", blowup!()),
            },
            params,
            &["SVXY", "VIXY", "SPY"],
            (3, 3),
        ),
        &["^VIX"],
    )
}

struct VrpEtpSwitch {
    p: Params,
    vrp: Vec<f64>,
    brk: Breaker,
}
impl VrpEtpSwitch {
    fn new(p: Params) -> Self {
        Self {
            p,
            vrp: vec![],
            brk: Breaker::default(),
        }
    }
}
impl Strategy for VrpEtpSwitch {
    fn info(&self) -> StrategyInfo {
        vrp_etp_switch_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let (short, long, spx) = (ctx.sym(0), ctx.sym(1), ctx.sym(2));
        let shut = self.brk.tripped(ctx, &self.p, short);
        let Some(v) = ctx.aux("^VIX") else {
            self.vrp.clear();
            flat(ctx, &[short, long]);
            return;
        };
        let c = ctx.bars(spx).close;
        let n = (self.p.get("hv_window") as usize).max(2);
        if c.len() <= n {
            return;
        }
        let hv = stdev_sample(&log_returns(&c[c.len() - n - 1..])) * 252f64.sqrt() * 100.0;
        self.vrp.push(v - hv);
        let Some(avg) = sma(&self.vrp, (self.p.get("smooth") as usize).max(1)) else {
            return;
        };
        let rich = avg > self.p.get("threshold");
        let short_w = if rich && !shut {
            short_target(ctx, &self.p, short, 0.0)
        } else {
            0.0
        };
        let long_w = if rich {
            0.0
        } else {
            self.p.get("long_w").clamp(0.0, LONG_VOL_HARD_CAP)
        };
        steer(ctx, short, short_w, SHORT_VOL_HARD_CAP);
        steer(ctx, long, long_w, LONG_VOL_HARD_CAP);
    }
}
