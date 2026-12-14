//! Defined-risk option spreads on one symbol: credit and debit verticals, condors, flies,
//! broken-wing flies, jade lizards, a diagonal (poor man's covered call), a calendar, a
//! volatility-regime switch and a long-call stock substitute. Every structure is bounded by
//! construction (the engine sizes it from the worst-case loss) and priced from the synthetic
//! vol model, so results carry `synthetic_option_prices`.
//!
//! One engine below runs all of them: manage open combos, apply the entry gates, build the
//! legs, open. The sections only differ in `legs()`, the gate and the parameters.

use super::{options_info, p, Def, Meta};
use crate::engine::{BarContext, LegSpec, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{log_returns, sma, stdev_sample};
use crate::types::{ParamSpec, StrategyInfo};
use bm_core::OptionRight::{self, Call, Put};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    TrendPut,
    CallDebit,
    FilteredCondor,
    IronFly,
    CallFly,
    BrokenWing,
    JadeLizard,
    Pmcc,
    Calendar,
    Regime,
    Leaps,
}

pub(crate) fn defs() -> Vec<Def> {
    macro_rules! d {
        ($info:ident, $kind:expr) => {
            Def {
                info: $info,
                build: |p| Box::new(Spread::new($kind, p)),
            }
        };
    }
    vec![
        d!(trend_put_info, Kind::TrendPut),
        d!(call_debit_info, Kind::CallDebit),
        d!(condor_info, Kind::FilteredCondor),
        d!(fly_info, Kind::IronFly),
        d!(call_fly_info, Kind::CallFly),
        d!(broken_wing_info, Kind::BrokenWing),
        d!(jade_info, Kind::JadeLizard),
        d!(pmcc_info, Kind::Pmcc),
        d!(calendar_info, Kind::Calendar),
        d!(regime_info, Kind::Regime),
        d!(leaps_info, Kind::Leaps),
    ]
}

// ------------------------------------------------------------------ shared pieces

fn leg(right: OptionRight, strike: f64, qty: f64, extra_days: u32) -> LegSpec {
    LegSpec {
        right,
        strike,
        qty,
        extra_days,
    }
}

/// The exit and sizing parameters every managed structure shares.
fn managed(dte: f64, risk: f64, profit_take: f64, close_dte: f64, stop: f64) -> Vec<ParamSpec> {
    vec![
        p("dte", "Days to expiry", dte, 7.0, 90.0),
        p(
            "risk_pct",
            "Max loss per trade (fraction of equity)",
            risk,
            0.005,
            1.0,
        ),
        p(
            "profit_take",
            "Close at this fraction of the entry credit (or debit)",
            profit_take,
            0.1,
            2.0,
        ),
        p(
            "close_dte",
            "Close at DTE (at most half the entry DTE)",
            close_dte,
            0.0,
            45.0,
        ),
        p(
            "stop_mult",
            "Stop at this multiple of the entry credit (0 = off)",
            stop,
            0.0,
            5.0,
        ),
    ]
}

fn trend_param(default: f64) -> ParamSpec {
    p(
        "trend",
        "Trade only above this SMA (days, 0 = off)",
        default,
        0.0,
        250.0,
    )
}

fn rank_param(default: f64) -> ParamSpec {
    p(
        "max_vol_rank",
        "Skip when 20-day vol ranks above this share of the past year",
        default,
        0.1,
        1.0,
    )
}

fn ladder_param() -> ParamSpec {
    p("ladder", "Concurrent staggered positions", 1.0, 1.0, 4.0)
}

/// Where today's 20-day realised vol sits in the previous 252 days (0..1). Neutral 0.5
/// until a year of history exists. The synthetic IV is a multiple of realised vol, so this
/// is the model's own IV rank; for SPY with a VIX series it is a close proxy.
pub(super) fn vol_rank(c: &[f64]) -> f64 {
    const N: usize = 273;
    if c.len() < N {
        return 0.5;
    }
    let r = log_returns(&c[c.len() - N..]);
    let vols: Vec<f64> = (20..=r.len())
        .map(|e| stdev_sample(&r[e - 20..e]))
        .collect();
    let now = vols[vols.len() - 1];
    let below = vols[..vols.len() - 1].iter().filter(|v| **v <= now).count();
    below as f64 / (vols.len() - 1) as f64
}

/// Close above the n-day SMA (always true when n = 0; false without enough history).
fn above_sma(c: &[f64], n: f64) -> bool {
    let n = n as usize;
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
}

struct Spread {
    kind: Kind,
    p: Params,
    /// Bar index of the last entry, for laddering.
    last_entry: Option<usize>,
}

impl Spread {
    fn new(kind: Kind, p: Params) -> Self {
        Self {
            kind,
            p,
            last_entry: None,
        }
    }

    fn tags(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::TrendPut => &["tps"],
            Kind::CallDebit => &["cds"],
            Kind::FilteredCondor => &["fic"],
            Kind::IronFly => &["ifly"],
            Kind::CallFly => &["cfly"],
            Kind::BrokenWing => &["bwb"],
            Kind::JadeLizard => &["jade"],
            Kind::Pmcc => &["pmcc"],
            Kind::Calendar => &["cal"],
            Kind::Regime => &["reg_bp", "reg_cd"],
            Kind::Leaps => &["leaps"],
        }
    }

    /// Close at the profit target, the loss stop or the time exit; returns how many of this
    /// strategy's combos are still open.
    fn manage(&self, ctx: &mut BarContext, dte: f64) -> usize {
        let tags = self.tags();
        let (pt, stop) = (self.p.get("profit_take"), self.p.get("stop_mult"));
        let close_dte = self.p.get("close_dte").min(0.5 * dte);
        let mut open = 0;
        for c in ctx
            .combos()
            .into_iter()
            .filter(|c| tags.contains(&c.tag.as_str()))
        {
            let basis = c.entry_cash.abs().max(1e-9);
            let done = c.pnl >= pt * basis
                || (stop > 0.0 && c.pnl <= -stop * basis)
                || c.days_to_expiry <= close_dte;
            if done {
                ctx.close_combo(c.id);
            } else {
                open += 1;
            }
        }
        open
    }

    /// Entry gates: trend and volatility-regime filters.
    fn gate(&self, ctx: &BarContext, sym: &str) -> bool {
        let c = ctx.bars(sym).close;
        let rank = vol_rank(c);
        let rank_ok = rank <= self.p.get("max_vol_rank");
        match self.kind {
            Kind::FilteredCondor => {
                let band = self.p.get("trend_band");
                let min_rank = self.p.get("min_vol_rank");
                let flat = band >= 1.0
                    || sma(c, 50).is_some_and(|m| (c[c.len() - 1] / m - 1.0).abs() <= band);
                rank_ok && flat && rank >= min_rank
            }
            Kind::IronFly | Kind::CallFly | Kind::Calendar => {
                rank_ok && above_sma(c, self.p.get("trend"))
            }
            Kind::Regime => rank <= self.p.get("hi_rank") && above_sma(c, self.p.get("trend")),
            _ => rank_ok && above_sma(c, self.p.get("trend")),
        }
    }

    /// Strikes and legs for one unit; `None` if the strikes collapse.
    fn build(&self, ctx: &BarContext, sym: &str, dte: u32) -> Option<(&'static str, Vec<LegSpec>)> {
        let p = &self.p;
        let spot = ctx.bars(sym).last();
        let w = p.get("width_pct") * spot;
        let k = |right, delta| ctx.strike_for_delta(sym, right, delta, dte);
        let atm = ctx.round_strike(spot);
        let call_debit = |long_d: f64, short_d: f64| {
            let (lo, hi) = (k(Call, long_d), k(Call, short_d));
            (lo < hi).then(|| vec![leg(Call, lo, 1.0, 0), leg(Call, hi, -1.0, 0)])
        };
        let put_credit = |short_d: f64| {
            let sp = k(Put, short_d);
            let lp = ctx.round_strike(sp - w);
            (lp < sp).then(|| vec![leg(Put, sp, -1.0, 0), leg(Put, lp, 1.0, 0)])
        };
        match self.kind {
            Kind::TrendPut => Some(("tps", put_credit(p.get("delta"))?)),
            Kind::CallDebit => Some((
                "cds",
                call_debit(p.get("long_delta"), p.get("short_delta"))?,
            )),
            Kind::FilteredCondor => {
                let (sp, sc) = (k(Put, p.get("delta")), k(Call, p.get("delta")));
                let (lp, lc) = (ctx.round_strike(sp - w), ctx.round_strike(sc + w));
                (lp < sp && sp < sc && sc < lc).then(|| {
                    (
                        "fic",
                        vec![
                            leg(Put, sp, -1.0, 0),
                            leg(Put, lp, 1.0, 0),
                            leg(Call, sc, -1.0, 0),
                            leg(Call, lc, 1.0, 0),
                        ],
                    )
                })
            }
            Kind::IronFly => {
                let (lp, lc) = (ctx.round_strike(atm - w), ctx.round_strike(atm + w));
                (lp < atm && atm < lc).then(|| {
                    (
                        "ifly",
                        vec![
                            leg(Put, atm, -1.0, 0),
                            leg(Put, lp, 1.0, 0),
                            leg(Call, atm, -1.0, 0),
                            leg(Call, lc, 1.0, 0),
                        ],
                    )
                })
            }
            Kind::CallFly => {
                let mid = ctx.round_strike(spot * (1.0 + p.get("center_pct")));
                let (lo, hi) = (ctx.round_strike(mid - w), ctx.round_strike(mid + w));
                (lo < mid && mid < hi).then(|| {
                    (
                        "cfly",
                        vec![
                            leg(Call, lo, 1.0, 0),
                            leg(Call, mid, -2.0, 0),
                            leg(Call, hi, 1.0, 0),
                        ],
                    )
                })
            }
            Kind::BrokenWing => {
                // Buy a put w above the body, sell two at the body, buy one 2 x wide_mult x w below.
                let body = k(Put, p.get("delta"));
                let (upper, lower) = (
                    ctx.round_strike(body + w),
                    ctx.round_strike(body - p.get("wide_mult") * w),
                );
                (lower < body && body < upper).then(|| {
                    (
                        "bwb",
                        vec![
                            leg(Put, upper, 1.0, 0),
                            leg(Put, body, -2.0, 0),
                            leg(Put, lower, 1.0, 0),
                        ],
                    )
                })
            }
            Kind::JadeLizard => {
                let sp = k(Put, p.get("delta"));
                let sc = k(Call, p.get("call_delta"));
                let lc = ctx.round_strike(sc + w);
                (sp < sc && sc < lc).then(|| {
                    (
                        "jade",
                        vec![
                            leg(Put, sp, -1.0, 0),
                            leg(Call, sc, -1.0, 0),
                            leg(Call, lc, 1.0, 0),
                        ],
                    )
                })
            }
            Kind::Pmcc => {
                let extra = (p.get("long_dte") as u32).saturating_sub(dte);
                let (lo, hi) = (
                    ctx.strike_for_delta(sym, Call, p.get("long_delta"), dte + extra),
                    k(Call, p.get("short_delta")),
                );
                (lo < hi).then(|| {
                    (
                        "pmcc",
                        vec![leg(Call, lo, 1.0, extra), leg(Call, hi, -1.0, 0)],
                    )
                })
            }
            Kind::Calendar => {
                let extra = p.get("back_extra") as u32;
                Some((
                    "cal",
                    vec![leg(Call, atm, 1.0, extra), leg(Call, atm, -1.0, 0)],
                ))
            }
            Kind::Regime => {
                let rank = vol_rank(ctx.bars(sym).close);
                if rank < p.get("lo_rank") {
                    Some(("reg_cd", call_debit(0.6, 0.3)?))
                } else {
                    Some(("reg_bp", put_credit(p.get("delta"))?))
                }
            }
            Kind::Leaps => {
                let k = ctx.strike_for_delta(sym, Call, p.get("delta"), dte);
                Some(("leaps", vec![leg(Call, k, 1.0, 0)]))
            }
        }
    }
}

impl Strategy for Spread {
    fn info(&self) -> StrategyInfo {
        match self.kind {
            Kind::TrendPut => trend_put_info(),
            Kind::CallDebit => call_debit_info(),
            Kind::FilteredCondor => condor_info(),
            Kind::IronFly => fly_info(),
            Kind::CallFly => call_fly_info(),
            Kind::BrokenWing => broken_wing_info(),
            Kind::JadeLizard => jade_info(),
            Kind::Pmcc => pmcc_info(),
            Kind::Calendar => calendar_info(),
            Kind::Regime => regime_info(),
            Kind::Leaps => leaps_info(),
        }
    }

    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let dte = self.p.get("dte");
        let open = if self.kind == Kind::Leaps {
            // Hold while the trend holds; leave early when it breaks or expiry nears.
            let broken = !above_sma(ctx.bars(sym).close, self.p.get("trend"));
            let close_dte = self.p.get("close_dte");
            let mut n = 0;
            for c in ctx.combos().into_iter().filter(|c| c.tag == "leaps") {
                if broken || c.days_to_expiry <= close_dte {
                    ctx.close_combo(c.id);
                } else {
                    n += 1;
                }
            }
            n
        } else {
            self.manage(ctx, dte)
        };
        let ladder = self.p.get("ladder").max(1.0);
        // Stagger ladder rungs evenly across the life of a position; a lone position re-enters at once.
        let spacing = if ladder > 1.0 {
            (0.7 * dte / ladder).round() as usize
        } else {
            0
        };
        let waited = match self.last_entry {
            Some(l) => ctx.i >= l + spacing,
            None => true,
        };
        if (open as f64) >= ladder || !waited || !self.gate(ctx, sym) {
            return;
        }
        let Some((tag, legs)) = self.build(ctx, sym, dte as u32) else {
            return;
        };
        self.last_entry = Some(ctx.i);
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs,
            dte: dte as u32,
            sizing: Sizing::MaxLossPct(self.p.get("risk_pct") / ladder),
        });
    }
}

// ------------------------------------------------------------------ S51

fn trend_put_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short put delta", 0.25, 0.1, 0.5),
        p(
            "width_pct",
            "Spread width (fraction of spot)",
            0.03,
            0.01,
            0.15,
        ),
    ];
    params.extend(managed(30.0, 0.05, 0.5, 14.0, 2.0));
    params.extend([trend_param(100.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "trend_put_spread",
            name: "Trend-filtered put credit spread",
            citation: "McMillan (2012), Options as a Strategic Investment; Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN; Faber (2007), A Quantitative Approach to Tactical Asset Allocation, J. Wealth Management 9(4)",
            description: "Sell a put at the chosen delta and buy one a fixed share of spot lower, only while the close is above its SMA and the 20-day vol rank is below the cap. Optional staggered ladder, profit target, loss stop and time exit. Max loss = width - credit, sized from equity. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S52

fn call_debit_info() -> StrategyInfo {
    let mut params = vec![
        p("long_delta", "Long call delta", 0.6, 0.4, 0.9),
        p("short_delta", "Short call delta", 0.3, 0.1, 0.5),
    ];
    params.extend(managed(45.0, 0.05, 0.75, 14.0, 0.6));
    params.extend([trend_param(100.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "call_debit_spread",
            name: "Trend-filtered call debit spread",
            citation: "McMillan (2012), Options as a Strategic Investment; Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2)",
            description: "Buy a call near the money and sell a further out-of-the-money call, only while the close is above its SMA and vol is not at an extreme. Max loss = the debit; the sold call pays for part of the long. Managed at the profit target, the stop or a time exit. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S53

fn condor_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short strike delta", 0.1, 0.05, 0.3),
        p(
            "width_pct",
            "Wing width (fraction of spot)",
            0.05,
            0.01,
            0.15,
        ),
    ];
    params.extend(managed(45.0, 0.05, 0.5, 21.0, 2.0));
    params.extend([
        rank_param(0.7),
        p(
            "min_vol_rank",
            "Skip when vol ranks below this",
            0.0,
            0.0,
            0.8,
        ),
        p(
            "trend_band",
            "Only when within this fraction of the 50-day SMA (1 = off)",
            1.0,
            0.01,
            1.0,
        ),
        ladder_param(),
    ]);
    options_info(
        Meta {
            id: "filtered_iron_condor",
            name: "Filtered iron condor (wide wings, vol-rank gate)",
            citation: "Cboe CNDR methodology; McMillan (2012), Options as a Strategic Investment; Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN",
            description: "A short put spread plus a short call spread at a low delta with wings a share of spot wide, entered only inside a vol-rank window and, optionally, near the 50-day SMA. Managed at 50% of credit, a 2x stop and 21 DTE. The plain `iron_condor` loses after costs; this tests whether wide wings and regime gates fix it. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S54

fn fly_info() -> StrategyInfo {
    let mut params = vec![p(
        "width_pct",
        "Wing width (fraction of spot)",
        0.05,
        0.01,
        0.15,
    )];
    params.extend(managed(30.0, 0.05, 0.25, 14.0, 1.0));
    params.extend([trend_param(0.0), rank_param(0.7), ladder_param()]);
    options_info(
        Meta {
            id: "iron_fly",
            name: "Iron butterfly",
            citation: "McMillan (2012), Options as a Strategic Investment; Cboe BFLY (iron butterfly) index methodology and Cboe (2016) study of its options-selling benchmark indexes",
            description: "Sell the at-the-money straddle and buy a put and a call a fixed share of spot away as wings, collecting the largest credit of any short-premium spread with a hard loss cap. Managed at 25% of credit or 14 DTE. Short gamma, so entry is gated by the vol rank. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S55

fn call_fly_info() -> StrategyInfo {
    let mut params = vec![
        p(
            "width_pct",
            "Wing width (fraction of spot)",
            0.03,
            0.01,
            0.15,
        ),
        p("center_pct", "Body strike vs spot", 0.0, -0.05, 0.1),
    ];
    params.extend(managed(30.0, 0.03, 0.5, 7.0, 1.0));
    params.extend([trend_param(0.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "call_butterfly",
            name: "Long call butterfly",
            citation: "McMillan (2012), Options as a Strategic Investment; Coval & Shumway (2001), Expected Option Returns, J. Finance 56(3); Broadie, Chernov & Johannes (2009), Understanding Index Option Returns, RFS 22(11)",
            description: "Buy one call below the body, sell two at the body and buy one above it. A small debit for a pinned-price payoff; max loss is the debit. The body can sit off the money. Closed at the profit target, the stop or a time exit. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S56

fn broken_wing_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Body put delta", 0.25, 0.1, 0.5),
        p(
            "width_pct",
            "Near wing width (fraction of spot)",
            0.03,
            0.01,
            0.1,
        ),
        p(
            "wide_mult",
            "Far wing is this many near widths",
            2.0,
            1.0,
            4.0,
        ),
    ];
    params.extend(managed(45.0, 0.05, 0.5, 21.0, 2.0));
    params.extend([trend_param(100.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "broken_wing_butterfly",
            name: "Put broken-wing butterfly",
            citation: "McMillan (2012), Options as a Strategic Investment; Coval & Shumway (2001), Expected Option Returns, J. Finance 56(3)",
            description: "Buy a put above the body, sell two at the body and buy one further below than the upper wing is above. Often entered for a net credit, which leaves no loss above the strikes; the risk sits in the gap between the body and the far wing. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S57

fn jade_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short put delta", 0.2, 0.1, 0.5),
        p("call_delta", "Short call delta", 0.2, 0.1, 0.5),
        p(
            "width_pct",
            "Call spread width (fraction of spot)",
            0.03,
            0.01,
            0.1,
        ),
    ];
    params.extend(managed(30.0, 1.0, 0.5, 10.0, 0.0));
    params.extend([trend_param(0.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "jade_lizard",
            name: "Jade lizard (cash-secured put + call credit spread)",
            citation: "Practitioner structure (tastytrade / Options Industry Council); legs after Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN",
            description: "A cash-secured short put plus a short call spread above it. When the total credit exceeds the call spread's width there is no loss on a rally; the downside is the put's, cash-secured. Max loss is sized from the put's strike so the position stays fully collateralised. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S58

fn pmcc_info() -> StrategyInfo {
    let mut params = vec![
        p("long_delta", "Long (back) call delta", 0.8, 0.6, 0.95),
        p("short_delta", "Short (front) call delta", 0.3, 0.1, 0.5),
        p("long_dte", "Back-leg days to expiry", 150.0, 60.0, 365.0),
    ];
    params.extend(managed(30.0, 0.1, 0.5, 7.0, 0.5));
    params.extend([trend_param(100.0), rank_param(1.0), ladder_param()]);
    options_info(
        Meta {
            id: "pmcc",
            name: "Poor man's covered call (diagonal)",
            citation: "Practitioner structure (Options Industry Council, Covered Calls and Diagonals); the covered-call premium is documented in Whaley (2002), J. Derivatives 10(2) and Israelov & Nielsen (2015), FAJ 71(6)",
            description: "Buy a deep in-the-money call months out as a stock substitute and sell a near-dated out-of-the-money call against it, only above the SMA. The diagonal is closed at its front expiry (the back call sold at the model bid), so each cycle pays the back leg's spread again. Max loss = the debit. Prices are synthetic, with one flat vol per date, so the back leg carries no term structure.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S59

fn calendar_info() -> StrategyInfo {
    let mut params = vec![p(
        "back_extra",
        "Back call expires this many days later",
        30.0,
        7.0,
        90.0,
    )];
    params.extend(managed(30.0, 0.03, 0.25, 3.0, 0.5));
    params.extend([trend_param(0.0), rank_param(0.5), ladder_param()]);
    options_info(
        Meta {
            id: "calendar_spread",
            name: "At-the-money call calendar",
            citation: "McMillan (2012), Options as a Strategic Investment; Goyal & Saretto (2009), Cross-Section of Option Returns and Volatility, J. Financial Economics 94(2)",
            description: "Sell the near at-the-money call and buy the same strike one cycle later. Pays when the stock stays put and the front decays faster than the back. The synthetic model uses a single vol per date, so it has no term structure and no vol-of-vol: the real edge (and risk) of calendars is missing, and results are theta and gamma only. Max loss = the debit.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S60

fn regime_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short put delta (credit regime)", 0.25, 0.1, 0.5),
        p(
            "width_pct",
            "Credit spread width (fraction of spot)",
            0.03,
            0.01,
            0.15,
        ),
        p(
            "lo_rank",
            "Below this vol rank buy the call debit spread",
            0.35,
            0.05,
            0.6,
        ),
        p(
            "hi_rank",
            "Above this vol rank stay in cash",
            0.85,
            0.5,
            1.0,
        ),
    ];
    params.extend(managed(30.0, 0.05, 0.5, 14.0, 2.0));
    params.extend([trend_param(100.0), ladder_param()]);
    options_info(
        Meta {
            id: "vol_regime_spreads",
            name: "Volatility-regime switch: debit, credit or cash",
            citation: "Moreira & Muir (2017), Volatility-Managed Portfolios, J. Finance 72(4); Bollerslev, Tauchen & Zhou (2009), RFS 22(11); structures after McMillan (2012)",
            description: "In an uptrend, buy a call debit spread when vol is cheap (low rank), sell a put credit spread when it is middling, and hold cash when it is extreme. The rank is the share of the past year's 20-day vols below today's. Prices are synthetic.",
        },
        params,
    )
}

// ------------------------------------------------------------------ S61

fn leaps_info() -> StrategyInfo {
    let mut params = vec![p("delta", "Call delta", 0.8, 0.6, 0.95)];
    params.extend([
        p("dte", "Days to expiry", 150.0, 60.0, 365.0),
        p(
            "risk_pct",
            "Premium at risk (fraction of equity)",
            0.3,
            0.05,
            1.0,
        ),
        p("close_dte", "Close at DTE", 30.0, 0.0, 90.0),
        trend_param(200.0),
        p(
            "max_vol_rank",
            "Skip when vol ranks above this",
            1.0,
            0.1,
            1.0,
        ),
        ladder_param(),
    ]);
    options_info(
        Meta {
            id: "leaps_trend_call",
            name: "Trend-gated long call (stock substitute)",
            citation: "Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, J. Financial Economics 104(2); Faber (2007), J. Wealth Management 9(4); stock-substitute structure after Options Industry Council",
            description: "Hold a deep in-the-money call months out while the close is above its SMA, sell it when the trend breaks or 30 DTE nears. A leveraged trend position whose loss is capped at the premium. Prices are synthetic.",
        },
        params,
    )
}
