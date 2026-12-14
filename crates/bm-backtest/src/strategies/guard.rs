//! Optional crash guard for the strategies that hold leveraged funds or concentrated baskets
//! outright (round 8; `docs/lab/stress/stress.md` found them losing 75% or more in most
//! synthetic crashes).
//!
//! The guard turns signals read at the close of bar `t` (bars `0..=t` only, like every
//! strategy) into an exposure multiplier `m` in [0, 1] that scales the stock weights the inner
//! strategy asks for:
//!
//! * **Trend**: the guard's index (an equal-weight, daily-chained basket of the strategy's own
//!   symbols, or of its first `n` risk symbols) closes below its `guard_sma`-bar SMA: `m = 0`.
//! * **Volatility**: the index's 20-bar realised vol is above the `guard_vol` quantile of its
//!   own readings over the last 252 bars: `m = threshold / vol` (a vol scale, not an exit).
//!   A percentile, not a fixed level, so one setting fits a 3x fund and a stock basket.
//! * **VIX**: `^VIX` closes above `guard_vix`, or above `^VIX3M` (an inverted term structure):
//!   `m = 0`. Each test runs only when the caller supplied that series; the guard does not add
//!   them to a strategy's `optional_symbols`, so a run without them keeps its old data needs.
//! * **Drawdown stop** (`guard` = 2 only): the strategy's equity closes more than `guard_dd`
//!   below its running peak: `m = 0` for `guard_cool` bars, then the peak resets to the equity
//!   of that bar, so the stop cannot lock the account in cash for good.
//!
//! The most cautious signal wins (`m` is the minimum).
//!
//! Two cheaper modes (round 10), for rules that the binary guard kept in cash through too
//! much of a steady rise (`docs/lab/stress/stress.md`):
//!
//! * **`guard` = 3, scaled**: no exit at all, `m` is a product of three factors. Vol:
//!   `guard_tvol` times the median of the index's 20-bar vol readings over the last 252 bars,
//!   divided by the vol now, capped at 1 (so with the default 1.5 it only bites once vol is
//!   half again its usual level). Trend: 1 at or above the `guard_sma` SMA, falling linearly to
//!   `guard_floor` at `guard_band` below it (and staying there). VIX: halved while `^VIX` is
//!   above `guard_vix`, halved again while it is above `^VIX3M`.
//! * **`guard` = 4, fast re-entry**: exits exactly as guard 1 (trend, VIX, the same vol
//!   scale), but once out it also re-enters when the index closes above its `guard_fast`-bar
//!   SMA, the 20-bar vol is below its reading on the exit bar, and neither VIX test fires. Back
//!   in that way and still below the long SMA, it exits again on a close below the short SMA
//!   (or a VIX signal); a close above the long SMA returns it to the guard-1 rules. It also
//!   re-enters whenever guard 1 would, so it is never out longer than guard 1.
//!
//! To avoid trading on every wiggle of
//! the vol scale, `m` is floored to a multiple of 0.1 and only moves by at least 0.2, except
//! that it always moves straight to 0 or back to 1.
//!
//! How `m` is applied ([`Guarded`]): while `m = 1` the inner strategy's orders pass through
//! verbatim. Below 1, each stock weight is multiplied by `m` and a debit-sized option open
//! (`MaxLossPct`) has its budget multiplied by `m` (covered calls are sized off the shares
//! held, which are already scaled). Any fall in `m` closes the strategy's open option
//! positions. At `m = 0` everything is sold and the inner strategy is not called at all; when
//! the guard lifts, the inner strategy sees a flat book and re-enters on its own next signal
//! (a month-end rule waits for the month end). `guard` = 0 (the default) bypasses all of this,
//! so default results are exactly those of the unguarded strategy.
//!
//! Untested on real market data: the thresholds are round numbers, not fitted.

use super::p;
use crate::engine::{BarContext, Order, Params, Sizing, Strategy};
use crate::indicators::{sma, stdev_sample};
use crate::types::{ParamSpec, StrategyInfo};
use std::collections::BTreeMap;

/// Bars of index returns behind each realised-vol reading.
const VOL_N: usize = 20;
/// Vol readings the percentile is taken over.
const VOL_HISTORY: usize = 252;
/// Fewer readings than this: no vol signal yet.
const MIN_VOL_HISTORY: usize = 63;
/// Smallest move of the applied multiplier between 0 and 1.
const STEP_BAND: f64 = 0.2;

/// The guard's parameters, appended to each guarded strategy's own.
pub(crate) fn guard_params() -> Vec<ParamSpec> {
    vec![
        p(
            "guard",
            "Crash guard (0 = off, 1 = market signals, 2 = also a drawdown stop, 3 = scaled, 4 = fast re-entry)",
            0.0,
            0.0,
            4.0,
        ),
        p(
            "guard_sma",
            "Guard: index trend SMA (0 = off)",
            200.0,
            0.0,
            300.0,
        ),
        p(
            "guard_vol",
            "Guard: scale down above this vol percentile (0 = off)",
            0.9,
            0.0,
            0.99,
        ),
        p(
            "guard_vix",
            "Guard: exit while VIX above (0 = off)",
            35.0,
            0.0,
            80.0,
        ),
        p(
            "guard_dd",
            "Guard: equity drawdown stop (guard 2)",
            0.25,
            0.05,
            0.9,
        ),
        p(
            "guard_cool",
            "Guard: bars in cash after the stop",
            21.0,
            1.0,
            252.0,
        ),
        p(
            "guard_tvol",
            "Guard 3: target vol, as a multiple of the index's median vol over the past year (0 = off)",
            1.5,
            0.0,
            4.0,
        ),
        p(
            "guard_floor",
            "Guard 3: exposure kept at guard_band or more below the SMA",
            0.25,
            0.0,
            1.0,
        ),
        p(
            "guard_band",
            "Guard 3: depth below the SMA over which exposure ramps down",
            0.1,
            0.0,
            0.5,
        ),
        p(
            "guard_fast",
            "Guard 4: re-enter above this short SMA once vol is below its exit level (0 = off)",
            20.0,
            0.0,
            100.0,
        ),
    ]
}

/// `info` with the guard's parameters and a sentence on them.
pub(crate) fn with_guard(mut info: StrategyInfo) -> StrategyInfo {
    info.params.extend(guard_params());
    info.description.push_str(
        " Optional crash guard (`guard`, off by default): 1 scales the holdings down or to cash when an equal-weight index of the symbols closes below its `guard_sma` SMA, its 20-bar vol tops the `guard_vol` percentile of the past year, or the VIX is above `guard_vix` or above VIX3M (when supplied); 2 adds an equity drawdown stop (`guard_dd`, then `guard_cool` bars in cash); 3 never exits but scales continuously (vol against `guard_tvol` times its past-year median, a trend ramp down to `guard_floor` over `guard_band` below the SMA, VIX signals halve); 4 exits like 1 but re-enters once the index reclaims its `guard_fast` SMA and its vol is below the exit bar's. Untested on real data.",
    );
    info
}

/// Guard settings read from a strategy's parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GuardConfig {
    /// 0 off, 1 market signals, 2 market signals and the drawdown stop, 3 scaled,
    /// 4 market signals with a fast re-entry.
    pub level: u8,
    pub sma: usize,
    pub vol_pct: f64,
    pub vix: f64,
    pub dd: f64,
    pub cool: usize,
    /// Guard 3: target vol as a multiple of the past year's median vol (0 = no vol factor).
    pub tvol: f64,
    /// Guard 3: trend factor at `band` or more below the SMA.
    pub floor: f64,
    /// Guard 3: relative depth below the SMA over which the trend factor ramps to `floor`.
    pub band: f64,
    /// Guard 4: short SMA whose reclaim allows a re-entry (0 = no fast re-entry).
    pub fast: usize,
}

impl GuardConfig {
    pub fn from_params(p: &Params) -> Self {
        Self {
            level: p.get("guard").round().clamp(0.0, 4.0) as u8,
            sma: p.get("guard_sma").max(0.0) as usize,
            vol_pct: p.get("guard_vol").clamp(0.0, 1.0),
            vix: p.get("guard_vix").max(0.0),
            dd: p.get("guard_dd").clamp(0.0, 1.0),
            cool: p.get("guard_cool").max(1.0) as usize,
            tvol: p.get("guard_tvol").max(0.0),
            floor: p.get("guard_floor").clamp(0.0, 1.0),
            band: p.get("guard_band").max(0.0),
            fast: p.get("guard_fast").max(0.0) as usize,
        }
    }

    /// The catalog defaults at `level`.
    #[cfg(test)]
    pub fn defaults(level: u8) -> Self {
        let p = Params(
            guard_params()
                .into_iter()
                .map(|s| (s.key, s.default))
                .collect(),
        );
        Self {
            level,
            ..Self::from_params(&p)
        }
    }
    pub fn on(&self) -> bool {
        self.level > 0
    }
}

/// Signal state of the guard. Fed one bar at a time, oldest first; it keeps its own index
/// and vol history, so each bar costs a bounded amount of work.
pub(crate) struct CrashGuard {
    cfg: GuardConfig,
    /// Index level per bar (1.0 at bar 0).
    levels: Vec<f64>,
    /// Annualised 20-bar vol of the index per bar (NaN until there is enough history).
    vols: Vec<f64>,
    peak: f64,
    /// Bars still to spend in cash after a drawdown stop.
    cool_left: usize,
    /// Multiplier in force after smoothing.
    applied: f64,
    /// Guard 4's position in its exit / re-entry cycle.
    phase: Phase,
}

/// Guard 4's state.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Guard-1 rules.
    In,
    /// Out since an exit; the index's 20-bar vol on the exit bar (NaN if none yet).
    Out(f64),
    /// Re-entered on the short SMA while still below the long one.
    Back,
}

/// What the index and the VIX say at one bar, before any mode turns it into a multiplier.
struct Signals {
    /// Index level now.
    level: f64,
    /// Long (`guard_sma`) and short (`guard_fast`) SMAs of the index, if enough history.
    long: Option<f64>,
    fast: Option<f64>,
    /// 20-bar vol now, if there is one.
    vol: Option<f64>,
    /// The `guard_vol` quantile of the past year's vol (guard 1 / 2 / 4's vol scale).
    vol_thr: Option<f64>,
    /// Median of the past year's vol (guard 3's vol target).
    vol_mid: Option<f64>,
    vix_high: bool,
    vix_inverted: bool,
}

impl Signals {
    fn below_long(&self) -> bool {
        self.long.is_some_and(|avg| self.level < avg)
    }
    fn vix_any(&self) -> bool {
        self.vix_high || self.vix_inverted
    }
    /// Guard 1's vol scale (1 when it does not apply).
    fn vol_scale(&self) -> f64 {
        match (self.vol, self.vol_thr) {
            (Some(now), Some(thr)) if now > thr => thr / now,
            _ => 1.0,
        }
    }
    /// Guard 1's multiplier: trend and VIX exits, the vol scale.
    fn market(&self) -> f64 {
        let mut m: f64 = 1.0;
        if self.below_long() {
            m = 0.0;
        }
        m = m.min(self.vol_scale());
        if self.vix_any() {
            m = 0.0;
        }
        m
    }
}

impl CrashGuard {
    pub fn new(cfg: GuardConfig) -> Self {
        Self {
            cfg,
            levels: Vec::new(),
            vols: Vec::new(),
            peak: f64::NAN,
            cool_left: 0,
            applied: 1.0,
            phase: Phase::In,
        }
    }

    pub fn config(&self) -> GuardConfig {
        self.cfg
    }

    /// Multiplier in force (1 before the first bar).
    pub fn applied(&self) -> f64 {
        self.applied
    }

    /// Bring the index up to the length of `closes` (one slice per index symbol, all of
    /// the same length, ending at the current bar).
    fn extend(&mut self, closes: &[&[f64]]) {
        let Some(n) = closes.first().map(|c| c.len()) else {
            return;
        };
        if self.levels.is_empty() && n > 0 {
            self.levels.push(1.0);
            self.vols.push(f64::NAN);
        }
        while self.levels.len() < n {
            let j = self.levels.len();
            let rets = closes
                .iter()
                .map(|c| c[j] / c[j - 1] - 1.0)
                .filter(|r| r.is_finite());
            let (sum, k) = rets.fold((0.0, 0usize), |(s, k), r| (s + r, k + 1));
            let r = if k > 0 { sum / k as f64 } else { 0.0 };
            let level = self.levels[j - 1] * (1.0 + r).max(1e-9);
            self.levels.push(level);
            let vol = if j >= VOL_N {
                let w = &self.levels[j - VOL_N..=j];
                let lr: Vec<f64> = w.windows(2).map(|x| (x[1] / x[0]).ln()).collect();
                stdev_sample(&lr) * 252f64.sqrt()
            } else {
                f64::NAN
            };
            self.vols.push(vol);
        }
    }

    /// Read the signals at the current (last extended) bar.
    fn signals(&self, vix: Option<f64>, vix3m: Option<f64>) -> Signals {
        let lv = &self.levels;
        let avg = |n: usize| {
            if n > 0 && !lv.is_empty() {
                sma(lv, n)
            } else {
                None
            }
        };
        let vol = self
            .vols
            .last()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0);
        let want_thr = self.cfg.vol_pct > 0.0 && self.cfg.level != 3;
        let want_mid = self.cfg.tvol > 0.0 && self.cfg.level == 3;
        let (mut vol_thr, mut vol_mid) = (None, None);
        if vol.is_some() && (want_thr || want_mid) {
            let from = self.vols.len().saturating_sub(VOL_HISTORY);
            let mut hist: Vec<f64> = self.vols[from..]
                .iter()
                .copied()
                .filter(|v| v.is_finite())
                .collect();
            if hist.len() >= MIN_VOL_HISTORY {
                hist.sort_by(f64::total_cmp);
                let q = |x: f64| {
                    let k = ((hist.len() - 1) as f64 * x).round() as usize;
                    hist[k.min(hist.len() - 1)]
                };
                vol_thr = want_thr.then(|| q(self.cfg.vol_pct));
                vol_mid = want_mid.then(|| q(0.5));
            }
        }
        Signals {
            level: lv.last().copied().unwrap_or(f64::NAN),
            long: avg(self.cfg.sma),
            fast: avg(self.cfg.fast),
            vol,
            vol_thr,
            vol_mid,
            vix_high: vix.is_some_and(|v| self.cfg.vix > 0.0 && v > self.cfg.vix),
            vix_inverted: vix.is_some_and(|v| vix3m.is_some_and(|v3| v > v3)),
        }
    }

    /// Guard 3: vol factor times trend factor times the VIX halvings.
    fn scaled(&self, s: &Signals) -> f64 {
        let fv = match (s.vol, s.vol_mid) {
            (Some(now), Some(mid)) => (self.cfg.tvol * mid / now).min(1.0),
            _ => 1.0,
        };
        let ft = match s.long {
            Some(avg) if s.level < avg => {
                let gap = s.level / avg - 1.0;
                if self.cfg.band > 0.0 {
                    let t = (1.0 + gap / self.cfg.band).clamp(0.0, 1.0);
                    self.cfg.floor + (1.0 - self.cfg.floor) * t
                } else {
                    self.cfg.floor
                }
            }
            _ => 1.0,
        };
        let mut fx = 1.0;
        if s.vix_high {
            fx *= 0.5;
        }
        if s.vix_inverted {
            fx *= 0.5;
        }
        fv * ft * fx
    }

    /// Guard 4: guard 1's exits, plus a re-entry on the short SMA (see the module docs).
    fn fast_reentry(&mut self, s: &Signals) -> f64 {
        let base = s.market();
        if self.phase == Phase::Back && !s.below_long() {
            self.phase = Phase::In;
        }
        match self.phase {
            Phase::In => {
                if base <= 0.0 {
                    self.phase = Phase::Out(s.vol.unwrap_or(f64::NAN));
                }
                base
            }
            Phase::Back => {
                if s.vix_any() || s.fast.is_some_and(|f| s.level < f) {
                    self.phase = Phase::Out(s.vol.unwrap_or(f64::NAN));
                    0.0
                } else {
                    s.vol_scale()
                }
            }
            Phase::Out(exit_vol) => {
                let calmer = match s.vol {
                    Some(now) if exit_vol.is_finite() => now < exit_vol,
                    _ => true,
                };
                if base > 0.0 {
                    self.phase = Phase::In;
                    base
                } else if !s.vix_any() && calmer && s.fast.is_some_and(|f| s.level > f) {
                    self.phase = Phase::Back;
                    s.vol_scale()
                } else {
                    0.0
                }
            }
        }
    }

    /// Unsmoothed multiplier at this bar. `closes`: the index symbols' closes up to now;
    /// `vix` / `vix3m`: their closes if supplied; `equity`: the strategy's equity at this close.
    pub fn raw(
        &mut self,
        closes: &[&[f64]],
        vix: Option<f64>,
        vix3m: Option<f64>,
        equity: f64,
    ) -> f64 {
        self.extend(closes);
        let s = self.signals(vix, vix3m);
        let mut m = match self.cfg.level {
            3 => self.scaled(&s),
            4 => self.fast_reentry(&s),
            _ => s.market(),
        };
        if self.cfg.level == 2 && equity.is_finite() && equity > 0.0 {
            if self.cool_left > 0 {
                self.cool_left -= 1;
                m = 0.0;
                if self.cool_left == 0 {
                    self.peak = equity;
                }
            } else {
                self.peak = if self.peak.is_finite() {
                    self.peak.max(equity)
                } else {
                    equity
                };
                if equity < self.peak * (1.0 - self.cfg.dd) {
                    self.cool_left = self.cfg.cool;
                    m = 0.0;
                }
            }
        }
        m.clamp(0.0, 1.0)
    }

    /// Smoothed multiplier at this bar (see the module docs), now in force.
    pub fn step(
        &mut self,
        closes: &[&[f64]],
        vix: Option<f64>,
        vix3m: Option<f64>,
        equity: f64,
    ) -> f64 {
        let raw = self.raw(closes, vix, vix3m, equity);
        let q = if raw >= 1.0 {
            1.0
        } else {
            (raw * 10.0).floor() / 10.0
        };
        if q <= 0.0 || q >= 1.0 || (q - self.applied).abs() >= STEP_BAND - 1e-12 {
            self.applied = q;
        }
        self.applied
    }
}

/// Which universe symbols make up the guard's index.
#[derive(Debug, Clone, Copy)]
pub(crate) enum IndexSyms {
    /// Every symbol the strategy trades.
    All,
    /// The first `n` symbols, `n` read from this parameter (the risk assets).
    FirstN(&'static str),
}

/// A strategy run under the crash guard (see the module docs for what it does).
pub(crate) struct Guarded<S> {
    inner: S,
    guard: CrashGuard,
    index: IndexSyms,
    n_param: f64,
    /// Last weight the inner strategy asked for, per symbol (before scaling).
    targets: BTreeMap<String, f64>,
}

impl<S: Strategy> Guarded<S> {
    pub fn new(inner: S, p: &Params, index: IndexSyms) -> Self {
        let n_param = match index {
            IndexSyms::All => 0.0,
            IndexSyms::FirstN(k) => p.get(k),
        };
        Self {
            inner,
            guard: CrashGuard::new(GuardConfig::from_params(p)),
            index,
            n_param,
            targets: BTreeMap::new(),
        }
    }

    fn index_symbols<'a>(&self, ctx: &BarContext<'a>) -> &'a [String] {
        let all = ctx.symbols();
        match self.index {
            IndexSyms::All => all,
            IndexSyms::FirstN(_) => &all[..(self.n_param.max(1.0) as usize).min(all.len())],
        }
    }

    fn close_all_combos(ctx: &mut BarContext) {
        for c in ctx.combos() {
            ctx.close_combo(c.id);
        }
    }
}

/// Box a strategy under the guard; `guard` = 0 makes the wrapper a pass-through.
pub(crate) fn guarded<S: Strategy + 'static>(
    inner: S,
    p: &Params,
    index: IndexSyms,
) -> Box<dyn Strategy> {
    Box::new(Guarded::new(inner, p, index))
}

impl<S: Strategy> Strategy for Guarded<S> {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        if !self.guard.config().on() {
            self.inner.on_bar(ctx);
            return;
        }
        let syms = self.index_symbols(ctx);
        let closes: Vec<&[f64]> = syms.iter().map(|s| ctx.bars(s).close).collect();
        let prev = self.guard.applied();
        let m = self
            .guard
            .step(&closes, ctx.aux("^VIX"), ctx.aux("^VIX3M"), ctx.equity());

        if m <= 0.0 {
            // Flat: sell everything, close every option position, skip the inner strategy.
            Self::close_all_combos(ctx);
            for s in ctx.symbols() {
                if ctx.shares(s) > 0.0 {
                    ctx.set_weight(s, 0.0);
                }
            }
            self.targets.clear();
            return;
        }

        let earlier = ctx.take_orders();
        self.inner.on_bar(ctx);
        let inner = ctx.take_orders();
        for o in earlier {
            ctx.push_order(o);
        }
        if m >= 1.0 && prev >= 1.0 {
            // Not engaged: the inner orders go out verbatim.
            for o in inner {
                if let Order::Weight(s, w) = &o {
                    self.targets.insert(s.clone(), *w);
                }
                ctx.push_order(o);
            }
            return;
        }
        if m < prev {
            Self::close_all_combos(ctx);
        }
        let mut wanted: BTreeMap<String, f64> = BTreeMap::new();
        for o in inner {
            match o {
                Order::Weight(s, w) => {
                    wanted.insert(s, w);
                }
                Order::Open(mut c, physical) => {
                    if let Sizing::MaxLossPct(x) = c.sizing {
                        c.sizing = Sizing::MaxLossPct(x * m);
                    }
                    ctx.push_order(Order::Open(c, physical));
                }
                Order::Close(id) => ctx.push_order(Order::Close(id)),
            }
        }
        if m != prev {
            // The multiplier moved: resize every position the inner strategy wants.
            self.targets.extend(wanted);
            for (s, t) in &self.targets {
                if *t > 0.0 || ctx.shares(s) > 0.0 {
                    ctx.set_weight(s, t * m);
                }
            }
            return;
        }
        for (s, w) in wanted {
            // An inner rule that re-asks for the same full weight every bar (it sees a
            // scaled-down position) would otherwise rebalance the drift daily.
            let repeat = self.targets.get(&s) == Some(&w) && (ctx.weight(&s) - w * m).abs() < 0.05;
            if !repeat {
                ctx.set_weight(&s, w * m);
            }
            self.targets.insert(s, w);
        }
    }
}
