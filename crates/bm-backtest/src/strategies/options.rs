//! Options strategies on SPY (or any single symbol). Legs are priced with
//! `bm-options` from a vol model, so results carry `synthetic_option_prices`.

use super::{options_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, LegSpec, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::{log_returns, stdev_sample};
use crate::types::{ParamSpec, StrategyInfo};
use bm_core::OptionRight::{self, Call, Put};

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
        def!(covered_call_info, CoveredCall),
        def!(cash_secured_put_info, CashSecuredPut),
        def!(bull_put_info, BullPut),
        def!(iron_condor_info, IronCondor),
        def!(collar_info, Collar),
        def!(protective_put_info, ProtectivePut),
        def!(straddle_info, Straddle),
        def!(wheel_info, Wheel),
        def!(vrp_put_info, VrpPut),
    ]
}

fn leg(right: OptionRight, strike: f64, qty: f64) -> LegSpec {
    LegSpec {
        right,
        strike,
        qty,
        extra_days: 0,
    }
}

fn managed_params() -> Vec<ParamSpec> {
    vec![
        p("dte", "Days to expiry", 45.0, 7.0, 120.0),
        p(
            "risk_pct",
            "Max loss per trade (fraction of equity)",
            0.02,
            0.005,
            0.20,
        ),
        p(
            "profit_take",
            "Close at fraction of max credit",
            0.5,
            0.1,
            1.0,
        ),
        p("close_dte", "Close at DTE", 21.0, 0.0, 60.0),
        p(
            "stop_mult",
            "Stop at N x credit loss (0 = off)",
            2.0,
            0.0,
            5.0,
        ),
    ]
}

/// Close tagged combos at the profit target, loss stop or time exit.
/// Returns true while a combo with `tag` is open or being closed.
fn manage(
    ctx: &mut BarContext,
    tag: &str,
    profit_take: f64,
    stop_mult: f64,
    close_dte: f64,
) -> bool {
    let mine: Vec<_> = ctx.combos().into_iter().filter(|c| c.tag == tag).collect();
    for c in &mine {
        let basis = c.entry_cash.abs().max(1e-9);
        let hit_target = c.pnl >= profit_take * basis;
        let hit_stop = stop_mult > 0.0 && c.pnl <= -stop_mult * basis;
        if hit_target || hit_stop || c.days_to_expiry <= close_dte {
            ctx.close_combo(c.id);
        }
    }
    !mine.is_empty()
}

fn has(ctx: &BarContext, tag: &str) -> bool {
    ctx.combos().iter().any(|c| c.tag == tag)
}

fn spot(ctx: &BarContext, sym: &str) -> f64 {
    ctx.bars(sym).last()
}

// ------------------------------------------------------------------ S27

fn covered_call_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "covered_call",
            name: "Covered call (BXM-style buy-write)",
            citation: "Whaley (2002), Return and Risk of CBOE Buy Write Monthly Index, J. Derivatives 10(2); Cboe BXM methodology",
            description: "Hold 100 shares per contract and sell a one-month call at the chosen delta (0.5 = at the money), holding to expiry then re-writing. Caps upside, keeps the downside.",
        },
        vec![p("delta", "Call delta", 0.5, 0.1, 0.9), p("dte", "Days to expiry", 30.0, 7.0, 90.0)],
    )
}

struct CoveredCall(Params);
impl CoveredCall {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for CoveredCall {
    fn info(&self) -> StrategyInfo {
        covered_call_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        if ctx.first {
            ctx.set_weight(sym, 1.0);
        } else if ctx.shares(sym) >= 100.0 && !has(ctx, "cc") {
            let dte = self.0.get("dte") as u32;
            let k = ctx.strike_for_delta(sym, Call, self.0.get("delta"), dte);
            ctx.open_combo(OpenCombo {
                tag: "cc".into(),
                underlying: sym.into(),
                legs: vec![leg(Call, k, -1.0)],
                dte,
                sizing: Sizing::CoveredShares,
            });
        }
    }
}

// ------------------------------------------------------------------ S28

fn cash_secured_put_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "cash_secured_put",
            name: "Cash-secured put (PutWrite)",
            citation: "Cboe S&P 500 PutWrite Index (PUT) methodology",
            description: "Sell a put at the chosen delta each cycle, fully collateralised by cash (strike x 100 per contract). Held to expiry and cash-settled; assignment is modelled as settlement at intrinsic value, never as share ownership.",
        },
        // 15 delta: the strategy lab's most robust out-of-sample choice (docs/STRATEGY-LAB.md).
        vec![p("delta", "Put delta", 0.15, 0.1, 0.6), p("dte", "Days to expiry", 30.0, 7.0, 90.0)],
    )
}

struct CashSecuredPut(Params);
impl CashSecuredPut {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for CashSecuredPut {
    fn info(&self) -> StrategyInfo {
        cash_secured_put_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        if !has(ctx, "csp") {
            let dte = self.0.get("dte") as u32;
            let k = ctx.strike_for_delta(sym, Put, self.0.get("delta"), dte);
            ctx.open_combo(OpenCombo {
                tag: "csp".into(),
                underlying: sym.into(),
                legs: vec![leg(Put, k, -1.0)],
                dte,
                sizing: Sizing::MaxLossPct(1.0),
            });
        }
    }
}

// ------------------------------------------------------------------ S30

fn bull_put_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short put delta", 0.3, 0.1, 0.5),
        p("width", "Spread width ($)", 5.0, 1.0, 50.0),
    ];
    params.extend(managed_params());
    options_info(
        Meta {
            id: "bull_put_spread",
            name: "Bull put credit spread",
            citation: "McMillan (2012), Options as a Strategic Investment, 5th ed.",
            description: "Sell a put at the chosen delta and buy one `width` dollars lower for a net credit. Closed at the profit target, the loss stop or 21 DTE. Max loss = width - credit, sized to a fixed share of equity.",
        },
        params,
    )
}

struct BullPut(Params);
impl BullPut {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for BullPut {
    fn info(&self) -> StrategyInfo {
        bull_put_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let p = &self.0;
        if manage(
            ctx,
            "bps",
            p.get("profit_take"),
            p.get("stop_mult"),
            p.get("close_dte"),
        ) {
            return;
        }
        let dte = p.get("dte") as u32;
        let short = ctx.strike_for_delta(sym, Put, p.get("delta"), dte);
        let long = ctx.round_strike(short - p.get("width"));
        if long < short {
            ctx.open_combo(OpenCombo {
                tag: "bps".into(),
                underlying: sym.into(),
                legs: vec![leg(Put, short, -1.0), leg(Put, long, 1.0)],
                dte,
                sizing: Sizing::MaxLossPct(p.get("risk_pct")),
            });
        }
    }
}

// ------------------------------------------------------------------ S31

fn iron_condor_info() -> StrategyInfo {
    let mut params = vec![
        p("delta", "Short strike delta", 0.16, 0.05, 0.4),
        p("width", "Wing width ($)", 5.0, 1.0, 50.0),
    ];
    params.extend(managed_params());
    options_info(
        Meta {
            id: "iron_condor",
            name: "Iron condor",
            citation: "McMillan (2012), Options as a Strategic Investment; Cboe CNDR methodology",
            description: "A short put spread plus a short call spread at the chosen delta, wings `width` dollars out. Managed at the profit target, loss stop or 21 DTE. Short gamma: one large move erases many small wins.",
        },
        params,
    )
}

struct IronCondor(Params);
impl IronCondor {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for IronCondor {
    fn info(&self) -> StrategyInfo {
        iron_condor_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let p = &self.0;
        if manage(
            ctx,
            "ic",
            p.get("profit_take"),
            p.get("stop_mult"),
            p.get("close_dte"),
        ) {
            return;
        }
        let dte = p.get("dte") as u32;
        let sp = ctx.strike_for_delta(sym, Put, p.get("delta"), dte);
        let sc = ctx.strike_for_delta(sym, Call, p.get("delta"), dte);
        let lp = ctx.round_strike(sp - p.get("width"));
        let lc = ctx.round_strike(sc + p.get("width"));
        if lp < sp && sc < lc && sp < sc {
            ctx.open_combo(OpenCombo {
                tag: "ic".into(),
                underlying: sym.into(),
                legs: vec![
                    leg(Put, sp, -1.0),
                    leg(Put, lp, 1.0),
                    leg(Call, sc, -1.0),
                    leg(Call, lc, 1.0),
                ],
                dte,
                sizing: Sizing::MaxLossPct(p.get("risk_pct")),
            });
        }
    }
}

// ------------------------------------------------------------------ S32

fn straddle_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "long_straddle",
            name: "Long straddle",
            citation: "Natenberg (2015), Option Volatility and Pricing, 2nd ed.",
            description: "Buy an at-the-money call and put. Exit at the profit target, the loss stop or the DTE floor. Implied vol usually exceeds realised vol, so long premium loses on average; event IV crush is not modelled.",
        },
        vec![
            p("dte", "Days to expiry", 45.0, 14.0, 120.0),
            p("risk_pct", "Debit per trade (fraction of equity)", 0.02, 0.005, 0.20),
            p("profit_take", "Close at gain (fraction of debit)", 1.0, 0.2, 5.0),
            p("close_dte", "Close at DTE", 7.0, 0.0, 30.0),
            p("stop_mult", "Stop at loss (fraction of debit)", 0.5, 0.1, 1.0),
        ],
    )
}

struct Straddle(Params);
impl Straddle {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Straddle {
    fn info(&self) -> StrategyInfo {
        straddle_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let p = &self.0;
        if manage(
            ctx,
            "straddle",
            p.get("profit_take"),
            p.get("stop_mult"),
            p.get("close_dte"),
        ) {
            return;
        }
        let k = ctx.round_strike(spot(ctx, sym));
        ctx.open_combo(OpenCombo {
            tag: "straddle".into(),
            underlying: sym.into(),
            legs: vec![leg(Call, k, 1.0), leg(Put, k, 1.0)],
            dte: p.get("dte") as u32,
            sizing: Sizing::MaxLossPct(p.get("risk_pct")),
        });
    }
}

// ------------------------------------------------------------------ S34

fn collar_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "collar",
            name: "Protective collar",
            citation: "Cboe CLL (95-110 Collar) methodology; Szado & Schneeweis (2010), Loosening Your Collar, J. Trading 5(2)",
            description: "Hold shares, buy a longer-dated put below the market and sell a one-month call above it, rolling each leg at expiry.",
        },
        vec![
            p("put_pct", "Put strike (fraction of spot)", 0.95, 0.80, 0.99),
            p("call_pct", "Call strike (fraction of spot)", 1.10, 1.01, 1.30),
            p("put_dte", "Put days to expiry", 90.0, 14.0, 180.0),
            p("call_dte", "Call days to expiry", 30.0, 7.0, 90.0),
        ],
    )
}

struct Collar(Params);
impl Collar {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for Collar {
    fn info(&self) -> StrategyInfo {
        collar_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let p = &self.0;
        if ctx.first {
            ctx.set_weight(sym, 1.0);
            return;
        }
        if ctx.shares(sym) < 100.0 {
            return;
        }
        let s = spot(ctx, sym);
        if !has(ctx, "collar_put") {
            ctx.open_combo(OpenCombo {
                tag: "collar_put".into(),
                underlying: sym.into(),
                legs: vec![leg(Put, ctx.round_strike(s * p.get("put_pct")), 1.0)],
                dte: p.get("put_dte") as u32,
                sizing: Sizing::CoveredShares,
            });
        }
        if !has(ctx, "collar_call") {
            ctx.open_combo(OpenCombo {
                tag: "collar_call".into(),
                underlying: sym.into(),
                legs: vec![leg(Call, ctx.round_strike(s * p.get("call_pct")), -1.0)],
                dte: p.get("call_dte") as u32,
                sizing: Sizing::CoveredShares,
            });
        }
    }
}

// ------------------------------------------------------------------ S35

fn protective_put_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "protective_put",
            name: "Protective put (PPUT-style)",
            citation: "Cboe S&P 500 Protective Put Index (PPUT) methodology",
            description: "Hold shares and buy a one-month out-of-the-money put each cycle. Insurance with a steady cost drag.",
        },
        vec![p("put_pct", "Put strike (fraction of spot)", 0.95, 0.80, 0.99), p("dte", "Days to expiry", 30.0, 7.0, 90.0)],
    )
}

struct ProtectivePut(Params);
impl ProtectivePut {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for ProtectivePut {
    fn info(&self) -> StrategyInfo {
        protective_put_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        if ctx.first {
            ctx.set_weight(sym, 1.0);
        } else if ctx.shares(sym) >= 100.0 && !has(ctx, "pput") {
            let k = ctx.round_strike(spot(ctx, sym) * self.0.get("put_pct"));
            ctx.open_combo(OpenCombo {
                tag: "pput".into(),
                underlying: sym.into(),
                legs: vec![leg(Put, k, 1.0)],
                dte: self.0.get("dte") as u32,
                sizing: Sizing::CoveredShares,
            });
        }
    }
}

// ------------------------------------------------------------------ S48

fn wheel_info() -> StrategyInfo {
    options_info(
        Meta {
            id: "wheel",
            name: "The wheel (cash-secured put, then covered call)",
            citation: "Practitioner strategy (no peer-reviewed test); built from Cboe PUT and BXM: Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN; Whaley (2002), J. Derivatives 10(2); Israelov & Nielsen (2015), Covered Calls Uncovered, FAJ 71(6)",
            description: "Sell a cash-secured put. If it expires in the money you buy 100 shares at the strike (real delivery, not cash settlement); then sell covered calls on them (optionally never below the assigned strike) until they are called away at the strike and the cycle restarts. Collects premium all the way round and owns the stock only after a drop. Prices are synthetic.",
        },
        vec![
            // Lab (docs/STRATEGY-LAB.md): 15-delta puts won 44 of 48 walk-forward picks, and the
            // "never below basis" rule lost in-sample on 35 of 48, so both are the defaults.
            p("put_delta", "Put delta", 0.15, 0.1, 0.5),
            p("call_delta", "Call delta", 0.3, 0.1, 0.6),
            p("dte", "Days to expiry", 30.0, 7.0, 60.0),
            p("above_basis", "Calls never below the assigned strike (0/1)", 0.0, 0.0, 1.0),
        ],
    )
}

struct Wheel {
    p: Params,
    /// Strike at which the current shares were put to us.
    basis: f64,
    put_k: f64,
}
impl Wheel {
    fn new(p: Params) -> Self {
        Self {
            p,
            basis: 0.0,
            put_k: 0.0,
        }
    }
}
impl Strategy for Wheel {
    fn info(&self) -> StrategyInfo {
        wheel_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        let dte = self.p.get("dte") as u32;
        if ctx.shares(sym) >= 100.0 {
            // A put that just settled in the money delivered the shares: its strike is the basis.
            if self.put_k > 0.0 {
                self.basis = self.put_k;
                self.put_k = 0.0;
            }
            if !has(ctx, "wheel_call") {
                let mut k = ctx.strike_for_delta(sym, Call, self.p.get("call_delta"), dte);
                if self.p.get("above_basis") > 0.5 {
                    k = k.max(ctx.round_strike(self.basis));
                }
                ctx.open_combo_physical(OpenCombo {
                    tag: "wheel_call".into(),
                    underlying: sym.into(),
                    legs: vec![leg(Call, k, -1.0)],
                    dte,
                    sizing: Sizing::CoveredShares,
                });
            }
        } else if !has(ctx, "wheel_put") {
            self.basis = 0.0;
            self.put_k = ctx.strike_for_delta(sym, Put, self.p.get("put_delta"), dte);
            ctx.open_combo_physical(OpenCombo {
                tag: "wheel_put".into(),
                underlying: sym.into(),
                legs: vec![leg(Put, self.put_k, -1.0)],
                dte,
                sizing: Sizing::MaxLossPct(1.0),
            });
        }
    }
}

// ------------------------------------------------------------------ S49

fn vrp_put_info() -> StrategyInfo {
    with_aux(
        options_info(
            Meta {
                id: "vrp_put_write",
                name: "Put-write gated by the volatility risk premium",
                citation: "Bollerslev, Tauchen & Zhou (2009), Expected Stock Returns and Variance Risk Premia, RFS 22(11); Bondarenko (2014), Why Are Put Options So Expensive?, QJF 4(3); Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN",
                description: "A cash-secured put (as in the PutWrite index) written only when the VIX exceeds the underlying's 20-day realised volatility by at least the gate (vol points), i.e. when option sellers are paid more than the recent movement of the stock. Otherwise the cash waits. Needs ^VIX; without it the gate is off. Prices are synthetic.",
            },
            vec![
                p("delta", "Put delta", 0.15, 0.1, 0.5),
                p("dte", "Days to expiry", 30.0, 7.0, 60.0),
                p("min_vrp", "Write only if VIX - realised vol > (pts)", 2.0, -5.0, 15.0),
            ],
        ),
        &["^VIX"],
    )
}

struct VrpPut(Params);
impl VrpPut {
    fn new(p: Params) -> Self {
        Self(p)
    }
}
impl Strategy for VrpPut {
    fn info(&self) -> StrategyInfo {
        vrp_put_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let sym = ctx.sym(0);
        if has(ctx, "vrp_put") {
            return;
        }
        if let Some(vix) = ctx.aux("^VIX") {
            let c = ctx.bars(sym).close;
            if c.len() < 21 {
                return;
            }
            let rv = 100.0 * stdev_sample(&log_returns(&c[c.len() - 21..])) * 252f64.sqrt();
            if vix - rv < self.0.get("min_vrp") {
                return;
            }
        }
        let dte = self.0.get("dte") as u32;
        let k = ctx.strike_for_delta(sym, Put, self.0.get("delta"), dte);
        ctx.open_combo(OpenCombo {
            tag: "vrp_put".into(),
            underlying: sym.into(),
            legs: vec![leg(Put, k, -1.0)],
            dte,
            sizing: Sizing::MaxLossPct(1.0),
        });
    }
}
