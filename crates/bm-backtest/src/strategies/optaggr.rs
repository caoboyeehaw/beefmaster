//! Round 28 (`optaggr`): aggressive index option strategies. A put-write levered past full
//! cash collateral, a VIX-gated risk reversal (short put plus long call: a levered synthetic
//! long), and a collar bought only when the VIX says protection is cheap. Legs are priced with
//! the synthetic vol model, so results carry `synthetic_option_prices`.
//!
//! Leverage on short puts: the engine sizes each credit combo against the cash on hand and
//! reserves no collateral between combos, which is how portfolio or Reg-T index margin works
//! (a broker asks for a fraction of the notional, not all of it). A notional of `leverage` x
//! equity is opened as several tranches, each at most fully cash-backed on its own, so the
//! loss of a crash is `leverage` times the cash-secured put's. Nothing here models a margin
//! call: equity can fall a long way (in theory below zero) before the position is closed.

use super::{make_info, p, with_aux, Def, Meta};
use crate::engine::{BarContext, LegSpec, OpenCombo, Params, Sizing, Strategy};
use crate::indicators::sma;
use crate::types::{StrategyCategory, StrategyInfo};
use bm_core::OptionRight::{self, Call, Put};

pub(crate) fn defs() -> Vec<Def> {
    vec![
        Def {
            info: levered_put_write_info,
            build: |p| Box::new(LeveredPutWrite(p)),
        },
        Def {
            info: vix_risk_reversal_info,
            build: |p| Box::new(VixRiskReversal(p)),
        },
        Def {
            info: vix_collar_info,
            build: |p| Box::new(VixCollar(p)),
        },
    ]
}

/// Options are traded only at or above this share price (strike grid is $0.50 below $25).
const MIN_SPOT: f64 = 15.0;

fn leg(right: OptionRight, strike: f64, qty: f64) -> LegSpec {
    LegSpec {
        right,
        strike,
        qty,
        extra_days: 0,
    }
}

fn mine(ctx: &BarContext, tag: &str) -> Vec<crate::engine::ComboView> {
    ctx.combos().into_iter().filter(|c| c.tag == tag).collect()
}

fn close_all(ctx: &mut BarContext, tag: &str) {
    for c in mine(ctx, tag) {
        ctx.close_combo(c.id);
    }
}

/// Close above the `n`-bar SMA (true when `n` = 0, false without the history).
fn above(c: &[f64], n: usize) -> bool {
    n == 0 || sma(c, n).is_some_and(|m| c[c.len() - 1] > m)
}

/// Split `units` contracts into tranches of at most `cap` each.
pub(crate) fn tranches(units: u64, cap: u64) -> Vec<u64> {
    if units == 0 || cap == 0 {
        return Vec::new();
    }
    let n = units.div_ceil(cap);
    // Even split: the first `units % n` tranches take one more.
    (0..n)
        .map(|j| units / n + u64::from(j < units % n))
        .collect()
}

/// Queue `units` contracts of `legs` as tranches whose estimated worst-case loss per contract
/// is `ml_unit` dollars: each tranche asks for `MaxLossPct` that floors to its share, and holds
/// no more contracts than the equity alone would collateralise.
fn open_tranches(
    ctx: &mut BarContext,
    tag: &str,
    sym: &str,
    legs: &[LegSpec],
    dte: u32,
    units: u64,
    ml_unit: f64,
) {
    let eq = ctx.equity();
    if !(eq > 0.0 && ml_unit > 0.0) {
        return;
    }
    let cap = (0.98 * eq / ml_unit).floor().max(0.0) as u64;
    for u in tranches(units, cap) {
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs: legs.to_vec(),
            dte,
            sizing: Sizing::MaxLossPct((u as f64 + 0.5) * ml_unit / eq),
        });
    }
}

// ------------------------------------------------------------------ R28a levered put-write

fn levered_put_write_info() -> StrategyInfo {
    with_aux(
        make_info(
            Meta {
                id: "levered_put_write",
                name: "Levered index put-write (PUT at up to 3x notional)",
                citation: "Bondarenko (2019), Historical Performance of Put-Writing Strategies, Cboe/SSRN 3488052; Neuberger Berman (2017), Uncovering the Equity Index PutWrite Strategy; Cboe PUT and WPUT methodologies; Bollerslev, Tauchen & Zhou (2009), Expected Stock Returns and Variance Risk Premia, RFS 22(11)",
                description: "Sell index puts (SPY by default) at the chosen delta, `dte` days out (snapped to a Friday; 7 or less gives weekly options), with a total strike notional of `leverage` x equity, held to expiry and cash-settled, then re-written. Below the `trend`-bar SMA the notional is `bear_lev` x equity instead (0 = sit in cash); with `vix_ref` > 0 it is scaled by min(1, vix_ref / VIX), so a spike halves it at twice the reference; with `contango` = 1 nothing new is written while the VIX is above the 3-month VIX (a backwardated, panicking curve). With `stop_mult` > 0 all puts are bought back once their loss reaches that multiple of the credit. Leverage above 1 is opened as several tranches backed by the same cash, as index margin allows; no margin call is modelled. RISK: at 2x a 2008- or 2020-style fall costs about twice the cash-secured put-write's loss (Cboe PUT fell 33% in 2008-09, so roughly 60% at 2x), and weekly expiries can gap through any stop. Synthetic option prices: SPY puts are priced off the VIX, other symbols at 1.1 x realised vol, which flatters short premium on QQQ and IWM.",
            },
            StrategyCategory::Options,
            vec![
                p("delta", "Put delta", 0.3, 0.05, 0.6),
                p("dte", "Days to expiry", 30.0, 3.0, 60.0),
                p("leverage", "Strike notional (multiple of equity)", 2.0, 0.25, 3.0),
                p("trend", "Full leverage only above SMA (0 = off)", 200.0, 0.0, 300.0),
                p("bear_lev", "Notional below the SMA (multiple of equity)", 1.0, 0.0, 3.0),
                p("vix_ref", "Scale by vix_ref / VIX above it (0 = off)", 20.0, 0.0, 60.0),
                p("contango", "Write only if VIX <= VIX3M (1 = yes)", 0.0, 0.0, 1.0),
                p("stop_mult", "Buy back at N x credit loss (0 = off)", 0.0, 0.0, 10.0),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX", "^VIX3M"],
    )
}

struct LeveredPutWrite(Params);

impl LeveredPutWrite {
    /// Notional multiple wanted at this close, from the trend and the VIX.
    fn notional(&self, ctx: &BarContext, c: &[f64]) -> f64 {
        let p = &self.0;
        let mut lev = if above(c, p.get("trend") as usize) {
            p.get("leverage")
        } else {
            p.get("bear_lev").min(p.get("leverage"))
        };
        let vix_ref = p.get("vix_ref");
        if vix_ref > 0.0 {
            if let Some(v) = ctx.aux("^VIX").filter(|v| *v > 0.0) {
                lev *= (vix_ref / v).min(1.0);
            }
        }
        lev
    }
}

impl Strategy for LeveredPutWrite {
    fn info(&self) -> StrategyInfo {
        levered_put_write_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let tag = "lpw";
        let p = &self.0;
        let sym = ctx.sym(0);
        let open = mine(ctx, tag);
        if !open.is_empty() {
            let stop = p.get("stop_mult");
            let credit: f64 = open.iter().map(|c| c.entry_cash.max(0.0)).sum();
            let pnl: f64 = open.iter().map(|c| c.pnl).sum();
            if stop > 0.0 && pnl <= -stop * credit.max(1e-9) {
                close_all(ctx, tag);
            }
            return;
        }
        let c = ctx.bars(sym).close;
        let spot = c[c.len() - 1];
        if ctx.first || spot < MIN_SPOT {
            return;
        }
        if p.get("contango") >= 0.5 {
            if let (Some(v), Some(v3)) = (ctx.aux("^VIX"), ctx.aux("^VIX3M")) {
                if v > v3 {
                    return;
                }
            }
        }
        let lev = self.notional(ctx, c);
        let dte = p.get("dte") as u32;
        let k = ctx.strike_for_delta(sym, Put, p.get("delta"), dte);
        let units = (lev * ctx.equity() / (100.0 * k)).round();
        if units < 1.0 {
            return;
        }
        let mid = ctx.option_mid(sym, Put, k, dte).max(0.0);
        let ml = 100.0 * (k - mid).max(0.01 * k) + 0.65;
        open_tranches(ctx, tag, sym, &[leg(Put, k, -1.0)], dte, units as u64, ml);
    }
}

// ------------------------------------------------------------------ R28b VIX risk reversal

fn vix_risk_reversal_info() -> StrategyInfo {
    with_aux(
        make_info(
            Meta {
                id: "vix_risk_reversal",
                name: "VIX-gated index risk reversal (levered synthetic long)",
                citation: "Bakshi, Kapadia & Madan (2003), Stock Return Characteristics, Skew Laws, and the Differential Pricing of Individual Equity Options, RFS 16(1); Bollen & Whaley (2004), Does Net Buying Pressure Affect the Shape of Implied Volatility Functions?, JF 59(2); Moskowitz, Ooi & Pedersen (2012), Time Series Momentum, JFE 104(2); Whaley (2000), The Investor Fear Gauge, JPM 26(3)",
                description: "Sell a `put_delta` put and buy a `call_delta` call on the index (SPY by default), same expiry `dte` days out, for a notional of `leverage` x equity at spot: a synthetic long that sells the rich downside skew to pay for upside calls, with the rest of the equity in cash. Opened only above the `trend`-bar SMA (0 = always) with the VIX between `vix_min` and `vix_max` (0 = no bound); closed at the next open when the close falls below the SMA or the VIX closes above `vix_max`, otherwise held to expiry, cash-settled, and re-opened. RISK: the short put carries the full downside of `leverage` x the index below its strike, so a gap down that the trend exit cannot catch costs about `leverage` times the index's fall; the long call loses its premium in a flat market. Synthetic option prices: the model's fixed index skew sets what the put pays for the call, and QQQ or IWM legs are priced at 1.1 x realised vol.",
            },
            StrategyCategory::Options,
            vec![
                p("put_delta", "Short put delta", 0.3, 0.05, 0.6),
                p("call_delta", "Long call delta", 0.3, 0.05, 0.7),
                p("dte", "Days to expiry", 45.0, 7.0, 120.0),
                p("leverage", "Notional (multiple of equity)", 1.5, 0.25, 3.0),
                p("trend", "Open only above SMA (0 = always)", 200.0, 0.0, 300.0),
                p("vix_min", "Open only at VIX >= (0 = off)", 0.0, 0.0, 40.0),
                p("vix_max", "Close and skip at VIX > (0 = off)", 35.0, 0.0, 80.0),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX"],
    )
}

struct VixRiskReversal(Params);

impl Strategy for VixRiskReversal {
    fn info(&self) -> StrategyInfo {
        vix_risk_reversal_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let tag = "vrr";
        let p = &self.0;
        let sym = ctx.sym(0);
        let c = ctx.bars(sym).close;
        let spot = c[c.len() - 1];
        let vix = ctx.aux("^VIX");
        let (vmin, vmax) = (p.get("vix_min"), p.get("vix_max"));
        let up = above(c, p.get("trend") as usize);
        let calm = vmax <= 0.0 || !vix.is_some_and(|v| v > vmax);
        if !mine(ctx, tag).is_empty() {
            if !up || !calm {
                close_all(ctx, tag);
            }
            return;
        }
        let rich = vmin <= 0.0 || vix.is_some_and(|v| v >= vmin);
        if ctx.first || !up || !calm || !rich || spot < MIN_SPOT {
            return;
        }
        let dte = p.get("dte") as u32;
        let kp = ctx.strike_for_delta(sym, Put, p.get("put_delta"), dte);
        let kc = ctx.strike_for_delta(sym, Call, p.get("call_delta"), dte);
        if kp >= kc {
            return;
        }
        let units = (p.get("leverage") * ctx.equity() / (100.0 * spot)).round();
        if units < 1.0 {
            return;
        }
        let credit = ctx.option_mid(sym, Put, kp, dte) - ctx.option_mid(sym, Call, kc, dte);
        let ml = 100.0 * (kp - credit).max(0.01 * kp) + 1.3;
        let legs = [leg(Put, kp, -1.0), leg(Call, kc, 1.0)];
        open_tranches(ctx, tag, sym, &legs, dte, units as u64, ml);
    }
}

// ------------------------------------------------------------------ R28c VIX-timed collar

fn vix_collar_info() -> StrategyInfo {
    with_aux(
        make_info(
            Meta {
                id: "vix_collar",
                name: "Index collar bought when the VIX is low, sold when it spikes",
                citation: "Szado & Schneeweis (2010), Loosening Your Collar: Alternative Implementations of QQQ Collars, J. Trading 5(2); Israelov (2019), Pathetic Protection: The Elusive Benefits of Protective Puts, J. Alternative Investments 21(3); Whaley (2000), The Investor Fear Gauge, JPM 26(3)",
                description: "Hold the index shares (SPY by default) at 97% of equity (topped up below 90%), the rest in cash for the collar's net debit. While the VIX is at or below `vix_cheap`, buy one `put_pct` x spot put per 100 shares, `dte` days out, and sell one `call_delta` call on the same expiry to pay for it (set `call_delta` to 0.05 for an almost uncapped put). When the VIX closes at or above `vix_rich`, close the collar to bank the put's gain; otherwise it is held to `close_dte` days and rolled while the VIX stays cheap. Protection is bought only when it is cheap, so after a calm spell turns into a crash the put pays, but a crash that starts from a high VIX is unhedged, and the short call caps rallies while the collar is on. No leverage: the drawdown is at most the index's. Synthetic option prices: SPY is priced off the VIX with a fixed skew; real skew is steepest when the VIX is low, which makes real puts dearer than modelled then.",
            },
            StrategyCategory::Options,
            vec![
                p("put_pct", "Put strike (fraction of spot)", 0.95, 0.8, 1.0),
                p("call_delta", "Short call delta", 0.2, 0.05, 0.5),
                p("dte", "Days to expiry", 60.0, 14.0, 180.0),
                p("close_dte", "Roll at DTE", 10.0, 0.0, 60.0),
                p("vix_cheap", "Buy the collar at VIX <=", 16.0, 8.0, 40.0),
                p("vix_rich", "Close the collar at VIX >=", 30.0, 10.0, 80.0),
            ],
            &["SPY"],
            (1, 1),
        ),
        &["^VIX"],
    )
}

struct VixCollar(Params);

impl Strategy for VixCollar {
    fn info(&self) -> StrategyInfo {
        vix_collar_info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let tag = "vcol";
        let p = &self.0;
        let sym = ctx.sym(0);
        let held = ctx.shares(sym);
        let vix = ctx.aux("^VIX");
        let open = mine(ctx, tag);
        if !open.is_empty() {
            let rich = vix.is_some_and(|v| v >= p.get("vix_rich"));
            for c in open {
                // Covered only: the call is closed if the shares behind it were sold.
                if rich || c.days_to_expiry <= p.get("close_dte") || c.units * 100.0 > held + 1e-6 {
                    ctx.close_combo(c.id);
                }
            }
            return;
        }
        // A little cash beside the shares pays the collar's net debit without selling shares.
        if ctx.first || ctx.weight(sym) < 0.9 {
            ctx.set_weight(sym, 0.97);
            return;
        }
        let spot = ctx.bars(sym).last();
        let cheap = vix.is_some_and(|v| v <= p.get("vix_cheap"));
        if !cheap || held < 100.0 || spot < MIN_SPOT {
            return;
        }
        let dte = p.get("dte") as u32;
        let kp = ctx.round_strike(spot * p.get("put_pct"));
        let kc = ctx.strike_for_delta(sym, Call, p.get("call_delta"), dte);
        if kp >= kc {
            return;
        }
        ctx.open_combo(OpenCombo {
            tag: tag.into(),
            underlying: sym.into(),
            legs: vec![leg(Put, kp, 1.0), leg(Call, kc, -1.0)],
            dte,
            sizing: Sizing::CoveredShares,
        });
    }
}
