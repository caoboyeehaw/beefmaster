//! Round sixteen (S106-S108): consensus of the generated rules, one tradable rule. The
//! walk-forward test of `bm-lab generate --walk-forward` found that picking generated rules by
//! their recent results added nothing over holding all of them equally; these rules turn
//! "hold many rules" into one position. Each day every member of a fixed panel votes long or
//! flat, and the share of long votes sets the exposure.
//!
//! **The panel is chosen by rule, not by results**: every distinct (entry, filter) pair of the
//! generated rules of rounds 12 to 17 (`gen_0001`..`gen_4170`; round 18's entries are not
//! members) traded as QQQ shares (`generated.rs`, vehicle "QQQ shares"), 18 entries x 6
//! filters = 108 pairs (`panel` 0), or only the pairs of the first generator's rules
//! (`gen_0001`..`gen_1064`: 11 entries x 4 filters = 44, `panel` 1). A member is long when its
//! entry signal is on and its filter passes, both read exactly as the generated rule reads them
//! on QQQ (bars up to the close, the entry's own on/off state carried from day to day); sizing,
//! exits and vehicles play no part. Because the panel is the full cross product, the vote is the
//! share of entries on times the share of filters passing. The rules trade the mean of the
//! last five daily votes (today's included), so a member that flips daily does not churn.
//!
//! Variants: `consensus_trend` holds QQQ at the vote share; `consensus_lev` maps the vote to
//! cash, 1x (QQQ), 2x (QLD) or 3x (TQQQ), with leverage only while QQQ's realised vol is under a
//! cap; `consensus_calls` holds QQQ while the vote is long and writes covered calls only when the
//! vote is low but still long. Long only, no margin, no puts; the only short option is a call
//! covered by shares. Signals use bars up to the current close and fill at the next open, like
//! the rest of the catalog. Backtests only.
//!
//! Round seventeen (S109-S110): `consensus_lev` had 5 of 50 chained 20-year paths below a 75%
//! drawdown, and the generated rules' costs come from turnover. `consensus_lev_braked` keeps
//! the leverage tiers but allows 2x or 3x only in a calm market near its high, and drops to at
//! most 1x for a quarter after a 20% drawdown of its own; `consensus_slow` reads the same vote
//! once a week with wide hysteresis bands and holds QQQ all in or all out. Every constant is
//! set from what it is for, not from results (see each rule's notes).
//!
//! Round twenty-one (S111): `consensus_itm_calls` gets the consensus rules' leverage without
//! margin or daily-reset funds. While the same panel vote is long it holds deep in-the-money
//! SPY calls (0.8 delta, about 90 days out) sized for a delta-adjusted notional of 1.5x equity,
//! paid in full from cash: the most it can lose is the premium. Long calls only.

use super::generated::{
    filter_vote, generated_specs, week_of, Entry, EntryVoter, Filter, Vehicle, SECTORS, V1_RULES,
    V3_RULES,
};
use super::riskmanaged::{ann_vol, call, MIN_CALL_SPOT};
use super::{equity_info, make_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::highest;
use crate::types::{StrategyCategory, StrategyInfo};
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
        def!(consensus_trend_info, ConsensusTrend),
        def!(consensus_lev_info, ConsensusLev),
        def!(consensus_calls_info, ConsensusCalls),
        def!(consensus_lev_braked_info, ConsensusLevBraked),
        def!(consensus_slow_info, ConsensusSlow),
        def!(consensus_itm_calls_info, ConsensusItmCalls),
    ]
}

// ------------------------------------------------------------------ shared pieces

/// The index every panel member reads and the shares variants trade.
const BASE: &str = "QQQ";
const LEV2: &str = "QLD";
const LEV3: &str = "TQQQ";
/// Weight changes smaller than this are not traded.
const BAND: f64 = 0.05;
/// A leverage tier steps down only when the vote is this far below the tier's floor, and a
/// written call is bought back only this far above `write_below` (no churn on the boundary).
const HYST: f64 = 0.05;
/// The vote used is the mean of the last this many daily votes (today's included): a member
/// that flips on and off from day to day moves the exposure by a fraction, not back and forth.
const SMOOTH: usize = 5;
/// Bars of QQQ realised vol behind the leverage cap.
const VOL_N: usize = 21;
const CC_DELTA: f64 = 0.30;
const CC_DTE: u32 = 30;
const CC_TAG: &str = "cons_cc";

/// Symbols the panel reads: QQQ, SPY (trend, vol and drawdown filters), IEF (dual momentum and
/// the credit filter), HYG (credit) and the nine sector ETFs (sector breadth).
fn panel_symbols() -> Vec<&'static str> {
    let mut v = vec![BASE, "SPY", "IEF", "HYG"];
    v.extend(SECTORS);
    v
}

/// The (entry, filter) pairs of panel `id`: every distinct pair of the generated rules of
/// rounds 12 to 17 (`gen_0001`..`gen_4170`) traded as QQQ shares, in id order (0), or only
/// those of the first generator's rules (1). Fixed by rule: no result is read. Round 18's
/// entries are left out so the panel, and every consensus rule, stays as it was.
pub(crate) fn panel_pairs(id: usize) -> Vec<(Entry, Filter)> {
    let mut out: Vec<(Entry, Filter)> = Vec::new();
    let last = if id == 1 { V1_RULES } else { V3_RULES };
    for s in generated_specs() {
        if s.vehicle != Vehicle::Qqq || s.index >= last {
            continue;
        }
        if !out.contains(&(s.entry, s.filter)) {
            out.push((s.entry, s.filter));
        }
    }
    out
}

/// A panel of voters: each distinct entry and filter is read once a bar.
pub(crate) struct Panel {
    entries: Vec<(Entry, EntryVoter)>,
    filters: Vec<Filter>,
    /// (entry index, filter index) of every member.
    pairs: Vec<(usize, usize)>,
    /// The last `SMOOTH` daily votes.
    recent: Vec<f64>,
}

impl Panel {
    pub(crate) fn new(id: usize) -> Self {
        let mut entries: Vec<(Entry, EntryVoter)> = Vec::new();
        let mut filters: Vec<Filter> = Vec::new();
        let mut pairs = Vec::new();
        for (e, f) in panel_pairs(id) {
            let ei = match entries.iter().position(|x| x.0 == e) {
                Some(i) => i,
                None => {
                    let Some(v) = EntryVoter::new(e) else {
                        continue;
                    };
                    entries.push((e, v));
                    entries.len() - 1
                }
            };
            let fi = filters.iter().position(|x| *x == f).unwrap_or_else(|| {
                filters.push(f);
                filters.len() - 1
            });
            pairs.push((ei, fi));
        }
        Self {
            entries,
            filters,
            pairs,
            recent: Vec::new(),
        }
    }
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.pairs.len()
    }
    /// Share of members long after this close (0 to 1).
    pub(crate) fn daily(&mut self, ctx: &BarContext) -> f64 {
        let on: Vec<bool> = self
            .entries
            .iter_mut()
            .map(|(_, v)| v.step(ctx, BASE))
            .collect();
        let ok: Vec<bool> = self.filters.iter().map(|f| filter_vote(*f, ctx)).collect();
        let long = self.pairs.iter().filter(|(e, f)| on[*e] && ok[*f]).count();
        long as f64 / self.pairs.len().max(1) as f64
    }
    /// The vote the rules trade on: the mean of the last `SMOOTH` daily votes, today's (after
    /// this close) included. Call once a bar, every bar: the breakout and dip entries carry
    /// their on/off state from the bar before.
    pub(crate) fn vote(&mut self, ctx: &BarContext) -> f64 {
        let v = self.daily(ctx);
        if self.recent.len() == SMOOTH {
            self.recent.remove(0);
        }
        self.recent.push(v);
        self.recent.iter().sum::<f64>() / self.recent.len() as f64
    }
}

fn panel_of(p: &Params) -> Panel {
    Panel::new(p.get("panel").round() as usize)
}

fn panel_param() -> crate::types::ParamSpec {
    p(
        "panel",
        "Panel (0 = all 108 QQQ entry x filter pairs, 1 = the first generator's 44)",
        0.0,
        0.0,
        1.0,
    )
}

/// Move `sym` to `w` when it is far enough from the current weight (always on a move to or
/// from zero).
fn retarget(ctx: &mut BarContext, sym: &str, w: f64, band: f64) {
    let held = ctx.shares(sym) > 0.0;
    if (w <= 0.0 && held) || (w > 0.0 && (!held || (w - ctx.weight(sym)).abs() > band)) {
        ctx.set_weight(sym, w);
    }
}

const CITE: &str = "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; DeMiguel, Garlappi & Uppal (2009), Optimal Versus Naive Diversification, RFS 22(5); Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2)";

// ------------------------------------------------------------------ S106

fn consensus_trend_info() -> StrategyInfo {
    let syms = panel_symbols();
    let n = syms.len() as u32;
    with_aux(
        equity_info(
            Meta {
                id: "consensus_trend",
                name: "Consensus of the generated rules on QQQ (vote share)",
                citation: CITE,
                description: "Each day a fixed panel of the generated rules votes: every distinct (entry, filter) pair of the rules traded as QQQ shares (`panel` 0: 18 entries x 6 filters = 108; `panel` 1: the first generator's 11 x 4 = 44), chosen by rule, not by results. A member is long when its entry signal (time-series momentum, moving-average crosses, breakouts, dips in an uptrend, dual momentum against IEF, sector breadth...) is on and its market filter (SPY trend, VIX term structure, credit, vol or drawdown regime) passes, read on QQQ exactly as the generated rule reads it; exits and sizing play no part. The vote traded is the mean of the last 5 daily votes. QQQ is held at that share of long votes, cash for the rest, and in cash while the vote is below `threshold`. Trades when the weight moves by more than 0.05, and always to or from zero. Long only, no margin.",
            },
            vec![
                panel_param(),
                p("threshold", "Cash below this vote share", 0.0, 0.0, 0.9),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct ConsensusTrend {
    p: Params,
    panel: Panel,
}
impl ConsensusTrend {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
        }
    }
}
impl Strategy for ConsensusTrend {
    fn info(&self) -> StrategyInfo {
        consensus_trend_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let v = self.panel.vote(ctx);
        let w = if v >= self.p.get("threshold") && v > 0.0 {
            v
        } else {
            0.0
        };
        retarget(ctx, BASE, w, BAND);
    }
}

// ------------------------------------------------------------------ S107

fn consensus_lev_info() -> StrategyInfo {
    let mut syms = panel_symbols();
    syms.extend([LEV2, LEV3]);
    let n = syms.len() as u32;
    with_aux(
        equity_info(
            Meta {
                id: "consensus_lev",
                name: "Consensus of the generated rules, leverage tiers (cash, 1x, 2x, 3x QQQ)",
                citation: "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; Hurst, Ooi & Pedersen (2017), JPM 44(1); Cheng & Madhavan (2009), The Dynamics of Leveraged and Inverse ETFs, J. Investment Management 7(4); Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1)",
                description: "The panel vote of `consensus_trend` (the share of every distinct QQQ entry x filter pair of the generated rules that is long, `panel` 0 or 1, chosen by rule; mean of the last 5 days) picks one holding at full weight: below `threshold` cash; then three equal bands up to a vote of 1: QQQ (1x), QLD (2x), TQQQ (3x). A tier steps up as soon as the vote enters its band and down only when the vote is 0.05 below the band's floor. Leverage only while QQQ's 21-bar realised vol is under `vol_cap`: at or above it the holding is at most QQQ, where daily-reset decay and gap risk are worst. Long only, no margin.",
            },
            vec![
                panel_param(),
                p("threshold", "Cash below this vote share", 0.25, 0.05, 0.9),
                p("vol_cap", "Leverage only below this QQQ vol (annual)", 0.25, 0.05, 1.0),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX", "^VIX3M"],
    )
}

/// Leverage tier for a vote: 0 cash, 1 QQQ, 2 QLD, 3 TQQQ. Below `threshold` cash, then three
/// equal bands up to 1. From tier `cur` a step up needs the vote in the higher band; a step
/// down needs it `HYST` below the current band's floor. `calm` false (QQQ vol at or above the
/// cap) caps the tier at 1.
pub(crate) fn lev_tier(vote: f64, threshold: f64, calm: bool, cur: u8) -> u8 {
    let raw = |v: f64| -> u8 {
        if v < threshold {
            0
        } else {
            let step = (1.0 - threshold) / 3.0;
            (1 + ((v - threshold) / step).floor().clamp(0.0, 2.0) as u8).min(3)
        }
    };
    let up = raw(vote);
    let t = if up >= cur {
        up
    } else {
        // Hold the current tier until the vote is HYST under its floor.
        raw(vote + HYST).min(cur)
    };
    if calm {
        t
    } else {
        t.min(1)
    }
}

struct ConsensusLev {
    p: Params,
    panel: Panel,
    tier: u8,
}
impl ConsensusLev {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
            tier: 0,
        }
    }
}
impl Strategy for ConsensusLev {
    fn info(&self) -> StrategyInfo {
        consensus_lev_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let v = self.panel.vote(ctx);
        let calm = ann_vol(ctx.bars(BASE).close, VOL_N).is_some_and(|x| x < self.p.get("vol_cap"));
        let want = lev_tier(v, self.p.get("threshold"), calm, self.tier);
        hold_tier(ctx, want, &mut self.tier);
    }
}

/// Hold tier `want` (0 cash, 1 QQQ, 2 QLD, 3 TQQQ) at full weight: trade on a tier change, or
/// when the holding is not the tier's (a first bar).
fn hold_tier(ctx: &mut BarContext, want: u8, tier: &mut u8) {
    let held = |ctx: &BarContext, s: &str| ctx.shares(s) > 0.0;
    let syms = [BASE, LEV2, LEV3];
    let in_place = (1..=3).all(|k| held(ctx, syms[k - 1]) == (want as usize == k));
    if want != *tier || !in_place {
        for (k, s) in syms.iter().enumerate() {
            let w = if want as usize == k + 1 { 1.0 } else { 0.0 };
            if w > 0.0 || held(ctx, s) {
                ctx.set_weight(s, w);
            }
        }
        *tier = want;
    }
}

// ------------------------------------------------------------------ S108

fn consensus_calls_info() -> StrategyInfo {
    let syms = panel_symbols();
    let n = syms.len() as u32;
    with_aux(
        make_info(
            Meta {
                id: "consensus_calls",
                name: "Consensus of the generated rules on QQQ, covered calls on a weak vote",
                citation: "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; Israelov & Nielsen (2015), Covered Calls Uncovered, FAJ 71(6); Hurst, Ooi & Pedersen (2017), JPM 44(1)",
                description: "The panel vote of `consensus_trend` (the share of every distinct QQQ entry x filter pair of the generated rules that is long, `panel` 0 or 1, chosen by rule; mean of the last 5 days) decides: at or above `threshold` hold QQQ at full weight, below it cash. While long and the vote is under `write_below` (long, but few rules agree) sell one 0.30-delta call per 100 shares 30 days out; with a strong vote no call is written, and an open one is bought back once the vote is 0.05 above `write_below`, so a broad uptrend is not capped. Calls are closed when the shares are sold; held to expiry otherwise and cash-settled; none below a $15 share price. Call-only: no puts. Synthetic option prices: a hypothesis.",
            },
            StrategyCategory::Options,
            vec![
                panel_param(),
                p("threshold", "Long at or above this vote share", 0.25, 0.05, 0.9),
                p("write_below", "Write calls below this vote share", 0.6, 0.1, 1.0),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX3M"],
    )
}

struct ConsensusCalls {
    p: Params,
    panel: Panel,
}
impl ConsensusCalls {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
        }
    }
}
impl Strategy for ConsensusCalls {
    fn info(&self) -> StrategyInfo {
        consensus_calls_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let v = self.panel.vote(ctx);
        let long = v >= self.p.get("threshold") && v > 0.0;
        let write_below = self.p.get("write_below");
        let held = ctx.shares(BASE);
        let mut open = false;
        for cb in ctx.combos().into_iter().filter(|c| c.tag == CC_TAG) {
            if !long || cb.units * 100.0 > held + 1e-6 || v >= write_below + HYST {
                ctx.close_combo(cb.id);
            } else {
                open = true;
            }
        }
        if !long {
            if held > 0.0 {
                ctx.set_weight(BASE, 0.0);
            }
            return;
        }
        if held <= 0.0 || ctx.weight(BASE) < 0.95 {
            // Buy in (or top up after a call settled in cash); calls wait for the next bar.
            ctx.set_weight(BASE, 1.0);
            return;
        }
        let spot = ctx.bars(BASE).last();
        if open || v >= write_below || held < 100.0 || spot < MIN_CALL_SPOT {
            return;
        }
        let k = ctx.strike_for_delta(BASE, Call, CC_DELTA, CC_DTE);
        ctx.open_combo(OpenCombo {
            tag: CC_TAG.into(),
            underlying: BASE.into(),
            legs: vec![call(k, -1.0)],
            dte: CC_DTE,
            sizing: Sizing::CoveredShares,
        });
    }
}

// ------------------------------------------------------------------ S109

/// Leverage only while QQQ's 21-bar realised vol is under this. A daily-reset fund of
/// multiple L loses about L(L - 1) / 2 x variance a year to rebalancing: 12% a year for 3x at
/// 20% vol, 19% at 25%. 20% is under QQQ's long-run vol, so leverage waits for a calm market.
const BRAKE_VOL_CAP: f64 = 0.20;
/// Leverage only while QQQ is within this fraction of its 1-year high: a fall of 10% is the
/// usual line of a correction, and the long crashes of the paths all start with one.
const NEAR_HIGH: f64 = 0.10;
const HIGH_N: usize = 252;
/// Bars the brake keeps the holding at 1x or cash: one quarter, long enough for the vote and
/// the vol test to turn on their own.
const BRAKE_COOLDOWN: usize = 63;

fn consensus_lev_braked_info() -> StrategyInfo {
    let mut syms = panel_symbols();
    syms.extend([LEV2, LEV3]);
    let n = syms.len() as u32;
    with_aux(
        equity_info(
            Meta {
                id: "consensus_lev_braked",
                name: "Consensus of the generated rules, braked leverage tiers (cash, 1x, 2x, 3x QQQ)",
                citation: "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; Avellaneda & Zhang (2010), Path-Dependence of Leveraged ETF Returns, SIAM J. Financial Mathematics 1(1); Moreira & Muir (2017), Volatility-Managed Portfolios, J. Finance 72(4); Grossman & Zhou (1993), Optimal Investment Strategies for Controlling Drawdowns, Mathematical Finance 3(3)",
                description: "`consensus_lev` with a hard brake. The panel vote (the share of every distinct QQQ entry x filter pair of the generated rules that is long, `panel` 0 or 1, chosen by rule; mean of the last 5 days) picks one holding at full weight: below `threshold` cash, then three equal bands up to a vote of 1: QQQ, QLD (2x), TQQQ (3x), stepping down only 0.05 under a band's floor. 2x and 3x need all three of: the vote in their band, QQQ's 21-bar realised vol under 20% (rebalancing decay of a 3x fund is about 12% a year there and grows with the square of vol), and QQQ within 10% of its 252-bar high. The brake: when the rule's own equity is `dd_brake` (20%) under its running peak, the holding drops at once to QQQ (or cash on a weak vote) and stays at most 1x for 63 bars; then the peak restarts from that day's equity. Long only, no margin.",
            },
            vec![
                panel_param(),
                p("threshold", "Cash below this vote share", 0.25, 0.05, 0.9),
                p("dd_brake", "Brake at this drawdown of the rule's equity", 0.20, 0.05, 0.5),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX", "^VIX3M"],
    )
}

/// The drawdown brake of `consensus_lev_braked` on the rule's own close equity.
#[derive(Debug, Default)]
pub(crate) struct Brake {
    peak: f64,
    /// Braked until this bar (exclusive).
    until: Option<usize>,
}

impl Brake {
    /// After this close (bar `bar`, equity `eq`): true while leverage is barred. Trips when
    /// `eq` is `dd` or more under the running peak; stays on for `BRAKE_COOLDOWN` bars, then
    /// the peak restarts from the equity of the bar it ends.
    pub(crate) fn step(&mut self, eq: f64, bar: usize, dd: f64) -> bool {
        if !eq.is_finite() || eq <= 0.0 {
            return true;
        }
        if let Some(u) = self.until {
            if bar < u {
                return true;
            }
            self.until = None;
            self.peak = eq;
        }
        self.peak = self.peak.max(eq);
        if eq <= (1.0 - dd) * self.peak {
            self.until = Some(bar + BRAKE_COOLDOWN);
            return true;
        }
        false
    }
}

struct ConsensusLevBraked {
    p: Params,
    panel: Panel,
    tier: u8,
    bar: usize,
    brake: Brake,
}
impl ConsensusLevBraked {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
            tier: 0,
            bar: 0,
            brake: Brake::default(),
        }
    }
}
impl Strategy for ConsensusLevBraked {
    fn info(&self) -> StrategyInfo {
        consensus_lev_braked_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let v = self.panel.vote(ctx);
        let q = ctx.bars(BASE).close;
        let calm = ann_vol(q, VOL_N).is_some_and(|x| x < BRAKE_VOL_CAP);
        let near_high = highest(q, HIGH_N).is_some_and(|h| q[q.len() - 1] >= (1.0 - NEAR_HIGH) * h);
        let braked = self
            .brake
            .step(ctx.equity(), self.bar, self.p.get("dd_brake"));
        self.bar += 1;
        let want = lev_tier(
            v,
            self.p.get("threshold"),
            calm && near_high && !braked,
            self.tier,
        );
        hold_tier(ctx, want, &mut self.tier);
    }
}

// ------------------------------------------------------------------ S110

fn consensus_slow_info() -> StrategyInfo {
    let syms = panel_symbols();
    let n = syms.len() as u32;
    with_aux(
        equity_info(
            Meta {
                id: "consensus_slow",
                name: "Consensus of the generated rules on QQQ, weekly check with hysteresis",
                citation: "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Garleanu & Pedersen (2013), Dynamic Trading with Predictable Returns and Transaction Costs, J. Finance 68(6)",
                description: "A low-turnover reading of the `consensus_trend` vote (the share of every distinct QQQ entry x filter pair of the generated rules that is long, `panel` 0 or 1, chosen by rule; mean of the last 5 days, so about the week's average). The vote is computed every bar but acted on only on the first bar of each calendar week: from cash, QQQ is bought at full weight when the vote is above `enter`; once long it is sold only when the vote is below `exit`. Between the bands nothing trades, and there is no resizing, so a round trip needs the panel to swing from mostly long to mostly flat. Long only, no margin.",
            },
            vec![
                panel_param(),
                p("enter", "Buy QQQ above this vote share (weekly)", 0.6, 0.1, 1.0),
                p("exit", "Sell below this vote share (weekly)", 0.4, 0.0, 0.9),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct ConsensusSlow {
    p: Params,
    panel: Panel,
    long: bool,
    last_week: Option<i64>,
}
impl ConsensusSlow {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
            long: false,
            last_week: None,
        }
    }
}
impl Strategy for ConsensusSlow {
    fn info(&self) -> StrategyInfo {
        consensus_slow_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        // Every bar: the breakout and dip voters carry their state, the vote its 5-day mean.
        let v = self.panel.vote(ctx);
        let week = week_of(ctx.t);
        let due = ctx.first || self.last_week != Some(week);
        self.last_week = Some(week);
        if due {
            if self.long {
                self.long = v >= self.p.get("exit");
            } else {
                self.long = v > self.p.get("enter");
            }
        }
        let held = ctx.shares(BASE) > 0.0;
        if self.long && !held {
            ctx.set_weight(BASE, 1.0);
        } else if !self.long && held {
            ctx.set_weight(BASE, 0.0);
        }
    }
}

// ------------------------------------------------------------------ S111

/// The index the in-the-money calls are written on: SPY, whose option vol the engine models
/// from the VIX.
const CALL_BASE: &str = "SPY";
const ITM_TAG: &str = "cons_itm";
/// Most of equity the premium may take (the engine also never pays more than the cash on
/// hand): half, so a total loss of the calls leaves half the account in cash.
pub(crate) const ITM_MAX_PREMIUM: f64 = 0.5;
/// Room for the half-spread and the overnight move between sizing at the close and the fill.
const ITM_SPREAD_ROOM: f64 = 1.03;

fn consensus_itm_calls_info() -> StrategyInfo {
    let syms = panel_symbols();
    let n = syms.len() as u32;
    with_aux(
        make_info(
            Meta {
                id: "consensus_itm_calls",
                name: "Consensus of the generated rules, deep in-the-money SPY calls (no margin)",
                citation: "Timmermann (2006), Forecast Combinations, Handbook of Economic Forecasting 1; McMillan (2002), Options as a Strategic Investment, 4th ed., Prentice Hall; Hurst, Ooi & Pedersen (2017), A Century of Evidence on Trend-Following Investing, JPM 44(1); Frazzini & Pedersen (2022), Embedded Leverage, Review of Asset Pricing Studies 12(1)",
                description: "Leverage from options instead of margin. The panel vote of `consensus_trend` (the share of every distinct QQQ entry x filter pair of the generated rules that is long, `panel` 0 or 1, chosen by rule; mean of the last 5 days) decides: at or above `threshold`, hold long SPY calls at `delta` (deep in the money) about `dte` days out, sized so their delta-adjusted notional is `exposure` x equity; below it, no calls. The premium is paid in full from cash and capped at half of equity, so the most the calls can lose is what was paid; the rest earns the cash yield. Rolled to a fresh strike and expiry at `roll_dte` days to expiry or when the delta drifts more than `delta_band` from `delta`; closed at the next open when the vote turns off. Long calls only: no puts, no short options, no margin. Synthetic option prices: a hypothesis.",
            },
            StrategyCategory::Options,
            vec![
                panel_param(),
                p("threshold", "Long at or above this vote share", 0.25, 0.05, 0.9),
                p("delta", "Call delta (deep in the money)", 0.8, 0.6, 0.95),
                p("dte", "Days to expiry", 90.0, 60.0, 120.0),
                p("roll_dte", "Roll at days to expiry", 21.0, 7.0, 45.0),
                p("delta_band", "Roll when delta drifts this far", 0.1, 0.05, 0.25),
                p("exposure", "Delta-adjusted notional (multiple of equity)", 1.5, 1.0, 2.0),
            ],
            &syms,
            (n, n),
        ),
        &["^VIX", "^VIX3M"],
    )
}

/// Fraction of equity to spend on calls of model price `mid` and delta `delta` on `spot`
/// for a delta-adjusted notional of `exposure` x equity: contracts x 100 x spot x delta =
/// exposure x equity, so premium / equity = exposure x mid / (spot x delta), with room for the
/// spread, never above [`ITM_MAX_PREMIUM`]. `None` when the inputs cannot size a position.
pub(crate) fn itm_premium_share(exposure: f64, mid: f64, spot: f64, delta: f64) -> Option<f64> {
    if !(mid.is_finite() && mid > 0.0 && spot > 0.0 && delta > 0.05) {
        return None;
    }
    Some((exposure * mid * ITM_SPREAD_ROOM / (spot * delta)).clamp(0.001, ITM_MAX_PREMIUM))
}

struct ConsensusItmCalls {
    p: Params,
    panel: Panel,
    /// Strike of the calls held (0 when none).
    strike: f64,
}
impl ConsensusItmCalls {
    fn new(p: Params) -> Self {
        Self {
            panel: panel_of(&p),
            p,
            strike: 0.0,
        }
    }
}
impl Strategy for ConsensusItmCalls {
    fn info(&self) -> StrategyInfo {
        consensus_itm_calls_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let v = self.panel.vote(ctx);
        let p = &self.p;
        let spot = ctx.bars(CALL_BASE).last();
        let want = v >= p.get("threshold") && v > 0.0 && spot >= MIN_CALL_SPOT;
        let target = p.get("delta");
        let mut open = false;
        for cb in ctx.combos().into_iter().filter(|c| c.tag == ITM_TAG) {
            let d = ctx.option_delta(CALL_BASE, Call, self.strike, cb.days_to_expiry);
            let drift = !d.is_finite() || (d - target).abs() > p.get("delta_band");
            if !want || drift || cb.days_to_expiry <= p.get("roll_dte") {
                ctx.close_combo(cb.id);
            } else {
                open = true;
            }
        }
        if open || !want {
            return;
        }
        let dte = p.get("dte") as u32;
        let k = ctx.strike_for_delta(CALL_BASE, Call, target, dte);
        let mid = ctx.option_mid(CALL_BASE, Call, k, dte);
        let d = ctx.option_delta(CALL_BASE, Call, k, f64::from(dte));
        let Some(frac) = itm_premium_share(p.get("exposure"), mid, spot, d) else {
            return;
        };
        self.strike = k;
        // `MaxLossPct` sizes a long call by its debit and never past the cash on hand: the
        // premium is paid in full, no margin.
        ctx.open_combo(OpenCombo {
            tag: ITM_TAG.into(),
            underlying: CALL_BASE.into(),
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
    fn panels_are_the_full_entry_by_filter_products_on_qqq() {
        let p0 = panel_pairs(0);
        assert_eq!(p0.len(), 108, "18 single-index entries x 6 filters");
        let p1 = panel_pairs(1);
        assert_eq!(p1.len(), 44, "11 first-generator entries x 4 filters");
        assert!(p1.iter().all(|x| p0.contains(x)));
        // No sector basket, every pair distinct, and the panel reads only declared symbols.
        assert!(p0.iter().all(|(e, _)| EntryVoter::new(*e).is_some()));
        let mut d = p0.clone();
        d.sort();
        d.dedup();
        assert_eq!(d.len(), p0.len());
        let syms = panel_symbols();
        for s in generated_specs()
            .into_iter()
            .filter(|s| s.vehicle == Vehicle::Qqq)
        {
            for x in s.symbols() {
                assert!(syms.contains(&x.as_str()), "{x}");
            }
        }
        assert_eq!(Panel::new(0).len(), 108);
        assert_eq!(Panel::new(1).len(), 44);
    }

    #[test]
    fn leverage_tiers_follow_the_vote_the_hysteresis_and_the_vol_cap() {
        let th = 0.25;
        // Bands: [0, .25) cash, [.25, .5) 1x, [.5, .75) 2x, [.75, 1] 3x.
        for (v, want) in [
            (0.0, 0),
            (0.24, 0),
            (0.25, 1),
            (0.49, 1),
            (0.5, 2),
            (0.74, 2),
            (0.75, 3),
            (1.0, 3),
        ] {
            assert_eq!(lev_tier(v, th, true, 0), want, "vote {v}");
            assert_eq!(lev_tier(v, th, true, 3).max(want), lev_tier(v, th, true, 3));
        }
        // Up at once, down only HYST under the floor.
        assert_eq!(lev_tier(0.72, th, true, 3), 3);
        assert_eq!(lev_tier(0.69, th, true, 3), 2);
        assert_eq!(lev_tier(0.47, th, true, 2), 2);
        assert_eq!(lev_tier(0.44, th, true, 2), 1);
        assert_eq!(lev_tier(0.21, th, true, 1), 1);
        assert_eq!(lev_tier(0.19, th, true, 1), 0);
        assert_eq!(lev_tier(0.1, th, true, 3), 0);
        // The vol cap: never above 1x, cash still cash.
        for cur in 0..=3 {
            for v in [0.3, 0.6, 0.9, 1.0] {
                assert!(lev_tier(v, th, false, cur) <= 1);
            }
            assert_eq!(lev_tier(0.1, th, false, cur), 0);
        }
        assert_eq!(lev_tier(0.9, th, false, 0), 1);
    }

    #[test]
    fn the_brake_trips_at_the_drawdown_holds_a_quarter_and_rearms() {
        let mut b = Brake::default();
        assert!(!b.step(100.0, 0, 0.2));
        assert!(!b.step(120.0, 1, 0.2));
        assert!(!b.step(97.0, 2, 0.2), "19% under the peak");
        assert!(b.step(96.0, 3, 0.2), "20% under the peak");
        // On for the cooldown whatever the equity does.
        for k in 4..3 + BRAKE_COOLDOWN {
            assert!(b.step(130.0, k, 0.2), "bar {k}");
        }
        // Then the peak restarts from that bar's equity (80), not the old 120.
        assert!(!b.step(80.0, 3 + BRAKE_COOLDOWN, 0.2));
        assert!(!b.step(70.0, 4 + BRAKE_COOLDOWN, 0.2), "12.5% under 80");
        assert!(b.step(63.0, 5 + BRAKE_COOLDOWN, 0.2));
        assert!(Brake::default().step(f64::NAN, 0, 0.2));
    }
}
