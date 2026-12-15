//! Deterministic risk engine. Pure functions, no I/O. Limits live in code, not prompts.
//!
//! [`check`] returns every reason an order is refused; an empty list means approved.
//! Closing orders (every leg only reduces an existing position) skip the sizing rules
//! (position, notional, count, collateral, daily loss, halt) so a position can always be
//! exited, but still obey the kill switch, the structural rules, the symbol allow-list,
//! no short stock, no naked options and cash >= 0.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bm_core::{Account, Instrument, OptionRight, OrderRequest, Side, OPTION_MULTIPLIER};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Commission per option contract. Stock trades are free.
pub const OPTION_COMMISSION: f64 = 0.65;
/// An option is tradable until this long after its (midnight-UTC) expiry timestamp.
pub const OPTION_EXPIRY_GRACE_SECS: i64 = 86_400;

const EPS: f64 = 1e-9;
const MONEY_EPS: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RiskLimits {
    /// Max |market value| of one position, as a fraction of equity.
    pub max_position_pct: f64,
    pub max_open_positions: u32,
    /// Daily drawdown from `day_start_equity` that halts an account.
    pub max_daily_loss_pct: f64,
    /// Max notional of one order, as a fraction of equity.
    pub max_order_notional_pct: f64,
    /// `None` = any underlying.
    pub allowed_symbols: Option<Vec<String>>,
}

impl Default for RiskLimits {
    fn default() -> Self {
        Self {
            max_position_pct: 0.05,
            max_open_positions: 10,
            max_daily_loss_pct: 0.02,
            max_order_notional_pct: 0.10,
            allowed_symbols: None,
        }
    }
}

/// Loosest limits a user may set (Action limiter). Code-enforced; no prompt can raise them.
pub const CEILING: RiskLimits = RiskLimits {
    max_position_pct: 0.50,
    max_open_positions: 100,
    max_daily_loss_pct: 0.20,
    max_order_notional_pct: 0.50,
    allowed_symbols: None,
};

impl RiskLimits {
    /// Every limit positive and no looser than `CEILING`.
    pub fn validate(&self) -> Result<(), String> {
        let pct = |name: &str, v: f64, max: f64| {
            if v.is_finite() && v > 0.0 && v <= max + EPS {
                Ok(())
            } else {
                Err(format!(
                    "{name} must be above 0% and at most {:.0}%",
                    max * 100.0
                ))
            }
        };
        pct(
            "max position",
            self.max_position_pct,
            CEILING.max_position_pct,
        )?;
        pct(
            "max order size",
            self.max_order_notional_pct,
            CEILING.max_order_notional_pct,
        )?;
        pct(
            "daily loss halt",
            self.max_daily_loss_pct,
            CEILING.max_daily_loss_pct,
        )?;
        if self.max_open_positions == 0 || self.max_open_positions > CEILING.max_open_positions {
            return Err(format!(
                "max open positions must be 1 to {}",
                CEILING.max_open_positions
            ));
        }
        Ok(())
    }
}

pub struct RiskContext<'a> {
    pub account: &'a Account,
    /// symbol -> price per share / per contract. Must hold every symbol the order trades;
    /// other held symbols are not priced here.
    pub marks: &'a HashMap<String, f64>,
    pub kill_switch: bool,
    pub now: i64,
}

/// Position after the order: instrument and signed qty.
type Held = BTreeMap<String, (Instrument, f64)>;

pub fn check(req: &OrderRequest, ctx: &RiskContext, limits: &RiskLimits) -> Vec<String> {
    if ctx.kill_switch {
        return vec!["kill switch is on: all orders rejected".into()];
    }
    let acct = ctx.account;
    let mut out = validate(req, ctx);
    if !out.is_empty() {
        return out;
    }

    if let Some(allowed) = &limits.allowed_symbols {
        let mut seen = BTreeSet::new();
        for leg in &req.legs {
            let u = leg.instrument.underlying();
            let ok = allowed.iter().any(|a| a.eq_ignore_ascii_case(u));
            if !ok && seen.insert(u.to_string()) {
                out.push(format!("{u} is not in the allowed symbols"));
            }
        }
    }

    // Apply the order to the existing positions.
    let mut held: Held = acct
        .positions
        .iter()
        .map(|p| {
            (
                p.instrument.symbol().to_string(),
                (p.instrument.clone(), p.qty),
            )
        })
        .collect();
    let existing_count = held.values().filter(|(_, q)| q.abs() > EPS).count();
    let mut cash_after = acct.cash;
    let mut notional = 0.0;
    let mut opening = false;
    let mut opened: BTreeSet<String> = BTreeSet::new();
    for leg in &req.legs {
        let sym = leg.instrument.symbol().to_string();
        let mult = leg.instrument.multiplier();
        let price = ctx.marks[&sym];
        let signed = match leg.side {
            Side::Buy => leg.qty,
            Side::Sell => -leg.qty,
        };
        let entry = held
            .entry(sym.clone())
            .or_insert_with(|| (leg.instrument.clone(), 0.0));
        let closing = if entry.1 * signed < 0.0 {
            leg.qty.min(entry.1.abs())
        } else {
            0.0
        };
        if leg.qty - closing > EPS {
            opening = true;
            opened.insert(sym);
        }
        entry.1 += signed;
        cash_after -= signed * price * mult;
        notional += leg.qty * price * mult;
        if matches!(leg.instrument, Instrument::Option { .. }) {
            cash_after -= OPTION_COMMISSION * leg.qty;
        }
    }
    held.retain(|_, (_, q)| q.abs() > EPS);

    if acct.halted && opening {
        out.push("account is halted: opening orders rejected".into());
    }
    if opening && acct.equity < acct.day_start_equity * (1.0 - limits.max_daily_loss_pct) {
        out.push("daily loss limit reached: opening orders rejected".into());
    }

    for (sym, (inst, qty)) in &held {
        if matches!(inst, Instrument::Stock { .. }) && *qty < 0.0 {
            out.push(format!("short stock not allowed: {sym}"));
        }
    }

    let cover = cover(&held);
    for sym in &cover.naked {
        out.push(format!("naked short option not allowed: {sym}"));
    }

    if cash_after < -MONEY_EPS {
        out.push(format!(
            "insufficient cash (no margin): cash after order would be {cash_after:.2}"
        ));
    }

    if opening {
        match collateral(&cover.payoff) {
            Ok(c) if c > cash_after + MONEY_EPS => out.push(format!(
                "insufficient cash for spread max loss (no margin): need {c:.2}, cash after order {cash_after:.2}"
            )),
            Ok(_) => {}
            Err(u) => out.push(format!("unbounded loss on {u}: not a defined-risk position")),
        }

        let cap = limits.max_position_pct * acct.equity;
        for sym in &opened {
            let (inst, qty) = &held[sym];
            let value = qty.abs() * ctx.marks[sym] * inst.multiplier();
            if value > cap + MONEY_EPS {
                out.push(format!(
                    "position {sym} value {value:.2} exceeds max position {cap:.2}"
                ));
            }
        }
        let cap = limits.max_order_notional_pct * acct.equity;
        if notional > cap + MONEY_EPS {
            out.push(format!("order notional {notional:.2} exceeds max {cap:.2}"));
        }
        if held.len() as u32 > limits.max_open_positions && held.len() > existing_count {
            out.push(format!(
                "would hold {} positions, max is {}",
                held.len(),
                limits.max_open_positions
            ));
        }
    }
    out
}

/// Structural checks: account, legs, quantities, prices, option strike and expiry.
fn validate(req: &OrderRequest, ctx: &RiskContext) -> Vec<String> {
    let mut out = Vec::new();
    if req.account != ctx.account.id {
        out.push(format!(
            "order account {} does not match {}",
            req.account, ctx.account.id
        ));
    }
    if req.legs.is_empty() {
        out.push("order has no legs".into());
    }
    for leg in &req.legs {
        let sym = leg.instrument.symbol();
        if !(leg.qty.is_finite() && leg.qty > 0.0) {
            out.push(format!("{sym}: quantity must be positive"));
        }
        match ctx.marks.get(sym) {
            Some(p) if p.is_finite() && *p > 0.0 => {}
            _ => out.push(format!("{sym}: no valid price")),
        }
        if let Instrument::Option { strike, expiry, .. } = &leg.instrument {
            if !(strike.is_finite() && *strike > 0.0) {
                out.push(format!("{sym}: invalid strike"));
            }
            if ctx.now >= expiry + OPTION_EXPIRY_GRACE_SECS {
                out.push(format!("{sym}: option has expired"));
            }
        }
    }
    out
}

/// One option leg of the payoff: underlying, right, strike, signed contracts.
type PayoffLeg = (String, OptionRight, f64, f64);

struct Cover {
    /// Short options with no cover.
    naked: Vec<String>,
    /// Option legs whose payoff is collateralised by cash. Short calls covered by shares are
    /// left out (the shares are their collateral).
    payoff: Vec<PayoffLeg>,
}

struct OptLeg {
    sym: String,
    strike: f64,
    expiry: i64,
    qty: f64,
}

/// Match every short option to long options (same underlying and right, expiry >= short's,
/// enough qty) and then, for calls, to 100 shares per contract.
fn cover(held: &Held) -> Cover {
    let mut shares: BTreeMap<String, f64> = BTreeMap::new();
    let mut groups: BTreeMap<(String, bool), (Vec<OptLeg>, Vec<OptLeg>)> = BTreeMap::new();
    for (sym, (inst, qty)) in held {
        match inst {
            Instrument::Stock { symbol } => {
                shares.insert(symbol.clone(), qty.max(0.0));
            }
            Instrument::Option {
                underlying,
                right,
                strike,
                expiry,
                ..
            } => {
                let g = groups
                    .entry((underlying.clone(), *right == OptionRight::Call))
                    .or_default();
                let leg = OptLeg {
                    sym: sym.clone(),
                    strike: *strike,
                    expiry: *expiry,
                    qty: qty.abs(),
                };
                if *qty > 0.0 {
                    g.0.push(leg);
                } else {
                    g.1.push(leg);
                }
            }
        }
    }

    let mut naked = Vec::new();
    let mut payoff = Vec::new();
    for ((underlying, is_call), (mut longs, mut shorts)) in groups {
        let right = if is_call {
            OptionRight::Call
        } else {
            OptionRight::Put
        };
        longs.sort_by_key(|l| l.expiry);
        shorts.sort_by_key(|s| std::cmp::Reverse(s.expiry));
        for l in &longs {
            payoff.push((underlying.clone(), right, l.strike, l.qty));
        }
        let mut remaining: Vec<f64> = longs.iter().map(|l| l.qty).collect();
        for s in &shorts {
            let mut need = s.qty;
            for (l, rem) in longs.iter().zip(remaining.iter_mut()) {
                if l.expiry >= s.expiry && *rem > EPS && need > EPS {
                    let take = need.min(*rem);
                    *rem -= take;
                    need -= take;
                }
            }
            let mut by_shares = 0.0;
            if is_call && need > EPS {
                let pool = shares.entry(underlying.clone()).or_insert(0.0);
                by_shares = need.min(*pool / OPTION_MULTIPLIER);
                *pool -= by_shares * OPTION_MULTIPLIER;
                need -= by_shares;
            }
            // Uncovered short puts are cash-secured: `collateral` charges their full
            // assignment loss against cash. Uncovered short calls are naked.
            if is_call && need > EPS {
                naked.push(s.sym.clone());
            }
            payoff.push((underlying.clone(), right, s.strike, -(s.qty - by_shares)));
        }
    }
    Cover { naked, payoff }
}

/// Worst-case expiry loss of the option legs, summed over underlyings. Long options are
/// valued at intrinsic only, so calendars are priced conservatively. `Err(underlying)` if
/// the loss is unbounded.
fn collateral(payoff: &[PayoffLeg]) -> Result<f64, String> {
    let mut by_under: BTreeMap<&str, Vec<&PayoffLeg>> = BTreeMap::new();
    for leg in payoff {
        by_under.entry(&leg.0).or_default().push(leg);
    }
    let mut total = 0.0;
    for (u, legs) in by_under {
        let call_slope: f64 = legs
            .iter()
            .filter(|l| l.1 == OptionRight::Call)
            .map(|l| l.3)
            .sum();
        if call_slope < -EPS {
            return Err(u.to_string());
        }
        let pl = |s: f64| -> f64 {
            legs.iter()
                .map(|(_, right, k, q)| {
                    let intrinsic = match right {
                        OptionRight::Call => (s - k).max(0.0),
                        OptionRight::Put => (k - s).max(0.0),
                    };
                    q * OPTION_MULTIPLIER * intrinsic
                })
                .sum()
        };
        let worst = legs
            .iter()
            .map(|l| pl(l.2))
            .chain(std::iter::once(pl(0.0)))
            .fold(f64::INFINITY, f64::min);
        total += (-worst).max(0.0);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bm_core::{OrderLeg, Position};

    const NOW: i64 = 1_700_000_000;
    const EXP: i64 = NOW + 30 * 86_400;
    const EXP2: i64 = NOW + 60 * 86_400;

    fn stock(sym: &str) -> Instrument {
        Instrument::Stock { symbol: sym.into() }
    }
    fn opt(right: OptionRight, strike: f64, expiry: i64) -> Instrument {
        let r = if right == OptionRight::Call { 'C' } else { 'P' };
        Instrument::Option {
            symbol: format!("SPY{expiry}{r}{strike}"),
            underlying: "SPY".into(),
            right,
            strike,
            expiry,
        }
    }
    fn leg(i: &Instrument, side: Side, qty: f64) -> OrderLeg {
        OrderLeg {
            instrument: i.clone(),
            side,
            qty,
        }
    }
    fn pos(i: &Instrument, qty: f64) -> Position {
        Position {
            instrument: i.clone(),
            qty,
            avg_price: 1.0,
            mark: 1.0,
            market_value: 0.0,
            unrealized: 0.0,
        }
    }
    fn account(cash: f64, positions: Vec<Position>) -> Account {
        Account {
            id: "agent-1".into(),
            label: "Agent 1".into(),
            cash,
            equity: 100_000.0,
            starting_cash: 100_000.0,
            day_start_equity: 100_000.0,
            realized: 0.0,
            positions,
            halted: false,
        }
    }
    fn order(legs: Vec<OrderLeg>) -> OrderRequest {
        OrderRequest {
            account: "agent-1".into(),
            legs,
            source: "test".into(),
            rationale: "t".into(),
        }
    }
    /// Marks: stock 100, every option 2.00.
    fn marks(req: &OrderRequest) -> HashMap<String, f64> {
        req.legs
            .iter()
            .map(|l| {
                let p = if l.instrument.multiplier() == 1.0 {
                    100.0
                } else {
                    2.0
                };
                (l.instrument.symbol().to_string(), p)
            })
            .collect()
    }
    fn run_with(
        req: &OrderRequest,
        acct: &Account,
        kill: bool,
        limits: &RiskLimits,
        m: Option<HashMap<String, f64>>,
    ) -> Vec<String> {
        let m = m.unwrap_or_else(|| marks(req));
        let ctx = RiskContext {
            account: acct,
            marks: &m,
            kill_switch: kill,
            now: NOW,
        };
        check(req, &ctx, limits)
    }
    fn run(req: &OrderRequest, acct: &Account) -> Vec<String> {
        run_with(req, acct, false, &RiskLimits::default(), None)
    }
    fn loose() -> RiskLimits {
        RiskLimits {
            max_position_pct: 1.0,
            max_order_notional_pct: 1.0,
            ..Default::default()
        }
    }
    fn has(r: &[String], needle: &str) -> bool {
        r.iter().any(|s| s.contains(needle))
    }

    #[test]
    fn buy_stock_approved() {
        let a = account(100_000.0, vec![]);
        let r = run(&order(vec![leg(&stock("SPY"), Side::Buy, 10.0)]), &a);
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn kill_switch_rejects_everything_even_closing() {
        let s = stock("SPY");
        let a = account(100_000.0, vec![pos(&s, 10.0)]);
        let req = order(vec![leg(&s, Side::Sell, 10.0)]);
        assert!(run(&req, &a).is_empty());
        let r = run_with(&req, &a, true, &RiskLimits::default(), None);
        assert_eq!(r.len(), 1);
        assert!(has(&r, "kill switch"));
    }

    #[test]
    fn halted_rejects_open_allows_close() {
        let s = stock("SPY");
        let mut a = account(100_000.0, vec![pos(&s, 10.0)]);
        a.halted = true;
        assert!(has(
            &run(&order(vec![leg(&s, Side::Buy, 1.0)]), &a),
            "halted"
        ));
        assert!(run(&order(vec![leg(&s, Side::Sell, 10.0)]), &a).is_empty());
        // Selling more than held is not a pure close.
        assert!(has(
            &run(&order(vec![leg(&s, Side::Sell, 11.0)]), &a),
            "halted"
        ));
    }

    #[test]
    fn daily_loss_blocks_open_not_close() {
        let s = stock("SPY");
        let mut a = account(100_000.0, vec![pos(&s, 10.0)]);
        a.equity = 97_000.0;
        assert!(has(
            &run(&order(vec![leg(&s, Side::Buy, 1.0)]), &a),
            "daily loss"
        ));
        assert!(run(&order(vec![leg(&s, Side::Sell, 10.0)]), &a).is_empty());
        a.equity = 98_500.0;
        assert!(run(&order(vec![leg(&s, Side::Buy, 1.0)]), &a).is_empty());
    }

    #[test]
    fn short_stock_rejected_sell_up_to_held_ok() {
        let s = stock("SPY");
        let a = account(100_000.0, vec![pos(&s, 10.0)]);
        assert!(run(&order(vec![leg(&s, Side::Sell, 10.0)]), &a).is_empty());
        assert!(has(
            &run(&order(vec![leg(&s, Side::Sell, 11.0)]), &a),
            "short stock"
        ));
        let none = account(100_000.0, vec![]);
        assert!(has(
            &run(&order(vec![leg(&s, Side::Sell, 1.0)]), &none),
            "short stock"
        ));
    }

    #[test]
    fn cash_secured_put_needs_full_collateral() {
        let p = opt(OptionRight::Put, 90.0, EXP);
        let csp = order(vec![leg(&p, Side::Sell, 1.0)]);
        // 90 strike x 100 = 9,000 of cash reserved.
        assert!(run(&csp, &account(100_000.0, vec![])).is_empty());
        let r = run(&csp, &account(5_000.0, vec![]));
        assert!(has(&r, "insufficient cash"), "{r:?}");
        assert!(!has(&r, "naked"));
    }

    #[test]
    fn open_cash_secured_put_keeps_collateral_reserved() {
        let p = opt(OptionRight::Put, 90.0, EXP);
        // Cash covers one put (9,000) but not two (18,000).
        let a = account(12_000.0, vec![pos(&p, -1.0)]);
        let r = run(&order(vec![leg(&p, Side::Sell, 1.0)]), &a);
        assert!(has(&r, "insufficient cash"), "{r:?}");
    }

    #[test]
    fn naked_short_call_rejected() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![leg(
                &opt(OptionRight::Call, 110.0, EXP),
                Side::Sell,
                1.0,
            )]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn bull_put_spread_approved() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Put, 95.0, EXP), Side::Buy, 1.0),
                leg(&opt(OptionRight::Put, 100.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn bear_call_spread_approved() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Call, 110.0, EXP), Side::Buy, 1.0),
                leg(&opt(OptionRight::Call, 105.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn short_leg_needs_enough_long_qty() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Call, 95.0, EXP), Side::Buy, 1.0),
                leg(&opt(OptionRight::Call, 100.0, EXP), Side::Sell, 2.0),
            ]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn long_leg_must_not_expire_before_short() {
        let a = account(100_000.0, vec![]);
        let bad = order(vec![
            leg(&opt(OptionRight::Call, 95.0, EXP), Side::Buy, 1.0),
            leg(&opt(OptionRight::Call, 100.0, EXP2), Side::Sell, 1.0),
        ]);
        assert!(has(&run(&bad, &a), "naked short option"));
        let ok = order(vec![
            leg(&opt(OptionRight::Call, 95.0, EXP2), Side::Buy, 1.0),
            leg(&opt(OptionRight::Call, 100.0, EXP), Side::Sell, 1.0),
        ]);
        assert!(run(&ok, &a).is_empty());
    }

    #[test]
    fn long_of_other_right_does_not_cover() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Put, 95.0, EXP), Side::Buy, 1.0),
                leg(&opt(OptionRight::Call, 100.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn long_of_other_underlying_does_not_cover() {
        let a = account(100_000.0, vec![]);
        let qqq = Instrument::Option {
            symbol: "QQQ1C95".into(),
            underlying: "QQQ".into(),
            right: OptionRight::Call,
            strike: 95.0,
            expiry: EXP,
        };
        let r = run(
            &order(vec![
                leg(&qqq, Side::Buy, 1.0),
                leg(&opt(OptionRight::Call, 100.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn existing_long_covers_new_short() {
        let long = opt(OptionRight::Call, 95.0, EXP);
        let a = account(100_000.0, vec![pos(&long, 1.0)]);
        let r = run(
            &order(vec![leg(
                &opt(OptionRight::Call, 100.0, EXP),
                Side::Sell,
                1.0,
            )]),
            &a,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn selling_the_long_leg_of_open_spread_is_naked() {
        let long = opt(OptionRight::Call, 95.0, EXP);
        let short = opt(OptionRight::Call, 100.0, EXP);
        let a = account(100_000.0, vec![pos(&long, 1.0), pos(&short, -1.0)]);
        let r = run(&order(vec![leg(&long, Side::Sell, 1.0)]), &a);
        assert!(has(&r, "naked short option"));
        let r = run(
            &order(vec![
                leg(&long, Side::Sell, 1.0),
                leg(&short, Side::Buy, 1.0),
            ]),
            &a,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn one_long_cannot_cover_two_shorts() {
        let long = opt(OptionRight::Call, 90.0, EXP);
        let a = account(100_000.0, vec![pos(&long, 1.0)]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Call, 95.0, EXP), Side::Sell, 1.0),
                leg(&opt(OptionRight::Call, 100.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn covered_call_by_shares() {
        let s = stock("SPY");
        let call = opt(OptionRight::Call, 110.0, EXP);
        let a = account(100_000.0, vec![pos(&s, 100.0)]);
        let r = run(&order(vec![leg(&call, Side::Sell, 1.0)]), &a);
        assert!(r.is_empty(), "{r:?}");
        assert!(has(
            &run(&order(vec![leg(&call, Side::Sell, 2.0)]), &a),
            "naked short option"
        ));
        // Shares never cover a put; a short put is cash-secured instead.
        let put = opt(OptionRight::Put, 90.0, EXP);
        assert!(run(&order(vec![leg(&put, Side::Sell, 1.0)]), &a).is_empty());
        let call2 = opt(OptionRight::Call, 115.0, EXP);
        let r = run(
            &order(vec![
                leg(&call, Side::Sell, 1.0),
                leg(&call2, Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(has(&r, "naked short option"));
    }

    #[test]
    fn covered_call_in_same_order_as_shares() {
        let a = account(100_000.0, vec![]);
        let req = order(vec![
            leg(&stock("SPY"), Side::Buy, 100.0),
            leg(&opt(OptionRight::Call, 110.0, EXP), Side::Sell, 1.0),
        ]);
        let r = run_with(&req, &a, false, &loose(), None);
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn bull_call_spread_approved() {
        let a = account(100_000.0, vec![]);
        let r = run(
            &order(vec![
                leg(&opt(OptionRight::Call, 100.0, EXP), Side::Buy, 1.0),
                leg(&opt(OptionRight::Call, 110.0, EXP), Side::Sell, 1.0),
            ]),
            &a,
        );
        assert!(r.is_empty(), "{r:?}");
    }

    #[test]
    fn spread_max_loss_must_fit_in_cash() {
        // Width 5 x 100 = 500 max loss; marks equal so credit ~ 0.
        let req = order(vec![
            leg(&opt(OptionRight::Put, 95.0, EXP), Side::Buy, 1.0),
            leg(&opt(OptionRight::Put, 100.0, EXP), Side::Sell, 1.0),
        ]);
        let r = run_with(&req, &account(400.0, vec![]), false, &loose(), None);
        assert!(has(&r, "spread max loss"), "{r:?}");
        assert!(run_with(&req, &account(600.0, vec![]), false, &loose(), None).is_empty());
    }

    #[test]
    fn collateral_sums_across_existing_spreads() {
        let l1 = opt(OptionRight::Put, 95.0, EXP);
        let s1 = opt(OptionRight::Put, 100.0, EXP);
        let req = order(vec![
            leg(&opt(OptionRight::Put, 85.0, EXP), Side::Buy, 1.0),
            leg(&opt(OptionRight::Put, 90.0, EXP), Side::Sell, 1.0),
        ]);
        let a = account(900.0, vec![pos(&l1, 1.0), pos(&s1, -1.0)]);
        assert!(has(
            &run_with(&req, &a, false, &loose(), None),
            "spread max loss"
        ));
        let a = account(1_100.0, vec![pos(&l1, 1.0), pos(&s1, -1.0)]);
        assert!(run_with(&req, &a, false, &loose(), None).is_empty());
    }

    #[test]
    fn collateral_values() {
        let u = || "SPY".to_string();
        let put_spread = vec![
            (u(), OptionRight::Put, 95.0, 1.0),
            (u(), OptionRight::Put, 100.0, -1.0),
        ];
        assert!((collateral(&put_spread).unwrap() - 500.0).abs() < 1e-9);
        let long_only = vec![(u(), OptionRight::Call, 100.0, 1.0)];
        assert_eq!(collateral(&long_only).unwrap(), 0.0);
        let butterfly = vec![
            (u(), OptionRight::Call, 100.0, 1.0),
            (u(), OptionRight::Call, 105.0, -2.0),
            (u(), OptionRight::Call, 110.0, 1.0),
        ];
        assert!((collateral(&butterfly).unwrap() - 0.0).abs() < 1e-9);
        let bear_call = vec![
            (u(), OptionRight::Call, 105.0, -1.0),
            (u(), OptionRight::Call, 110.0, 1.0),
        ];
        assert!((collateral(&bear_call).unwrap() - 500.0).abs() < 1e-9);
        // Unbounded: more short than long calls.
        let naked = vec![(u(), OptionRight::Call, 100.0, -1.0)];
        assert_eq!(collateral(&naked), Err(u()));
    }

    #[test]
    fn cash_after_order_must_be_nonnegative() {
        let s = stock("SPY");
        let a = account(500.0, vec![]);
        let r = run_with(
            &order(vec![leg(&s, Side::Buy, 6.0)]),
            &a,
            false,
            &loose(),
            None,
        );
        assert!(has(&r, "insufficient cash"));
        assert!(run_with(
            &order(vec![leg(&s, Side::Buy, 5.0)]),
            &a,
            false,
            &loose(),
            None
        )
        .is_empty());
    }

    /// Round 21 (`consensus_itm_calls`): a deep in-the-money call paid in full is a plain
    /// defined-risk debit. Approved within the loosest limits a user may set; refused for
    /// margin when the premium is more than the cash, and by the size limits at the defaults.
    #[test]
    fn deep_itm_long_call_paid_in_full_is_approved_and_never_on_margin() {
        let c = opt(OptionRight::Call, 80.0, EXP2);
        let req = order(vec![leg(&c, Side::Buy, 8.0)]);
        let m = HashMap::from([(c.symbol().to_string(), 22.0)]);
        let ceiling = CEILING;
        // 8 x 100 x 22 = 17,600 of premium (17.6% of equity), all of it from cash.
        let ok = run_with(
            &req,
            &account(100_000.0, vec![]),
            false,
            &ceiling,
            Some(m.clone()),
        );
        assert!(ok.is_empty(), "{ok:?}");
        let short = run_with(
            &req,
            &account(17_000.0, vec![]),
            false,
            &ceiling,
            Some(m.clone()),
        );
        assert!(has(&short, "insufficient cash (no margin)"), "{short:?}");
        let tight = run_with(
            &req,
            &account(100_000.0, vec![]),
            false,
            &RiskLimits::default(),
            Some(m),
        );
        assert!(has(&tight, "exceeds max position"), "{tight:?}");
        assert!(!has(&tight, "insufficient cash"), "{tight:?}");
    }

    #[test]
    fn option_commission_counts_toward_cash() {
        let c = opt(OptionRight::Call, 100.0, EXP);
        let req = order(vec![leg(&c, Side::Buy, 1.0)]);
        let r = run_with(&req, &account(200.5, vec![]), false, &loose(), None);
        assert!(has(&r, "insufficient cash"));
        assert!(run_with(&req, &account(200.65, vec![]), false, &loose(), None).is_empty());
    }

    #[test]
    fn position_value_limit() {
        // Equity 100k, 5% = 5000: 50 shares @100 ok, 51 not.
        let s = stock("SPY");
        let l = RiskLimits {
            max_order_notional_pct: 1.0,
            ..Default::default()
        };
        let a = account(100_000.0, vec![]);
        assert!(run_with(&order(vec![leg(&s, Side::Buy, 50.0)]), &a, false, &l, None).is_empty());
        let r = run_with(&order(vec![leg(&s, Side::Buy, 51.0)]), &a, false, &l, None);
        assert!(has(&r, "max position"));
        // Existing holding counts toward the position.
        let a = account(100_000.0, vec![pos(&s, 40.0)]);
        let r = run_with(&order(vec![leg(&s, Side::Buy, 11.0)]), &a, false, &l, None);
        assert!(has(&r, "max position"));
    }

    #[test]
    fn position_value_limit_applies_to_option_positions() {
        let c = opt(OptionRight::Call, 100.0, EXP);
        let a = account(100_000.0, vec![]);
        let l = RiskLimits {
            max_order_notional_pct: 1.0,
            ..Default::default()
        };
        // 2.00 * 100 = 200 per contract; 25 contracts = 5000 ok, 26 not.
        assert!(run_with(&order(vec![leg(&c, Side::Buy, 25.0)]), &a, false, &l, None).is_empty());
        let r = run_with(&order(vec![leg(&c, Side::Buy, 26.0)]), &a, false, &l, None);
        assert!(has(&r, "max position"));
    }

    #[test]
    fn order_notional_limit() {
        // 10_000 = 10% of equity ok; 11_000 not.
        let a = account(100_000.0, vec![]);
        let l = RiskLimits {
            max_position_pct: 1.0,
            ..Default::default()
        };
        let ok = order(vec![
            leg(&stock("SPY"), Side::Buy, 50.0),
            leg(&stock("QQQ"), Side::Buy, 50.0),
        ]);
        assert!(run_with(&ok, &a, false, &l, None).is_empty());
        let bad = order(vec![
            leg(&stock("SPY"), Side::Buy, 50.0),
            leg(&stock("QQQ"), Side::Buy, 60.0),
        ]);
        assert!(has(&run_with(&bad, &a, false, &l, None), "order notional"));
    }

    #[test]
    fn closing_skips_sizing_limits() {
        let s = stock("SPY");
        let a = account(0.0, vec![pos(&s, 1_000.0)]);
        assert!(run(&order(vec![leg(&s, Side::Sell, 1_000.0)]), &a).is_empty());
    }

    #[test]
    fn open_positions_limit() {
        let mk = |n: usize| -> Account {
            let held = (0..n).map(|i| pos(&stock(&format!("S{i}")), 1.0)).collect();
            account(100_000.0, held)
        };
        let a = mk(10);
        let r = run(&order(vec![leg(&stock("NEW"), Side::Buy, 1.0)]), &a);
        assert!(has(&r, "max is 10"));
        // Adding to an existing position does not add a new one.
        assert!(run(&order(vec![leg(&stock("S0"), Side::Buy, 1.0)]), &a).is_empty());
        assert!(run(&order(vec![leg(&stock("NEW"), Side::Buy, 1.0)]), &mk(9)).is_empty());
    }

    #[test]
    fn allowed_symbols() {
        let a = account(100_000.0, vec![]);
        let l = RiskLimits {
            allowed_symbols: Some(vec!["spy".into()]),
            ..Default::default()
        };
        let ok = order(vec![leg(&stock("SPY"), Side::Buy, 1.0)]);
        assert!(run_with(&ok, &a, false, &l, None).is_empty());
        let bad = order(vec![
            leg(&stock("TSLA"), Side::Buy, 1.0),
            leg(&stock("TSLA"), Side::Buy, 1.0),
        ]);
        let r = run_with(&bad, &a, false, &l, None);
        assert_eq!(r.iter().filter(|s| s.contains("TSLA")).count(), 1);
        // Option underlying is what matters.
        let o = order(vec![leg(
            &opt(OptionRight::Call, 100.0, EXP),
            Side::Buy,
            1.0,
        )]);
        assert!(run_with(&o, &a, false, &l, None).is_empty());
        let l2 = RiskLimits {
            allowed_symbols: Some(vec!["QQQ".into()]),
            ..Default::default()
        };
        assert!(has(&run_with(&o, &a, false, &l2, None), "allowed symbols"));
    }

    #[test]
    fn structural_rejections() {
        let s = stock("SPY");
        let a = account(100_000.0, vec![]);
        assert!(has(&run(&order(vec![]), &a), "no legs"));
        for q in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(
                has(&run(&order(vec![leg(&s, Side::Buy, q)]), &a), "quantity"),
                "qty {q}"
            );
        }
        let req = order(vec![leg(&s, Side::Buy, 1.0)]);
        for p in [f64::NAN, 0.0, -5.0, f64::INFINITY] {
            let m = HashMap::from([("SPY".to_string(), p)]);
            let r = run_with(&req, &a, false, &RiskLimits::default(), Some(m));
            assert!(has(&r, "no valid price"), "price {p}");
        }
        let r = run_with(
            &req,
            &a,
            false,
            &RiskLimits::default(),
            Some(HashMap::new()),
        );
        assert!(has(&r, "no valid price"));
        let mut wrong = req.clone();
        wrong.account = "agent-2".into();
        assert!(has(&run(&wrong, &a), "does not match"));
    }

    #[test]
    fn option_strike_and_expiry_validated() {
        let a = account(100_000.0, vec![]);
        let bad = opt(OptionRight::Call, f64::NAN, EXP);
        assert!(has(
            &run(&order(vec![leg(&bad, Side::Buy, 1.0)]), &a),
            "invalid strike"
        ));
        let neg = opt(OptionRight::Call, -1.0, EXP);
        assert!(has(
            &run(&order(vec![leg(&neg, Side::Buy, 1.0)]), &a),
            "invalid strike"
        ));
        let old = opt(OptionRight::Call, 100.0, NOW - 2 * 86_400);
        assert!(has(
            &run(&order(vec![leg(&old, Side::Buy, 1.0)]), &a),
            "expired"
        ));
        // Expiry day itself is still tradable.
        let today = opt(OptionRight::Call, 100.0, NOW - 3_600);
        assert!(run(&order(vec![leg(&today, Side::Buy, 1.0)]), &a).is_empty());
    }

    #[test]
    fn default_limits_match_readme() {
        let l = RiskLimits::default();
        assert_eq!(l.max_position_pct, 0.05);
        assert_eq!(l.max_open_positions, 10);
        assert_eq!(l.max_daily_loss_pct, 0.02);
        assert_eq!(l.max_order_notional_pct, 0.10);
        assert!(l.allowed_symbols.is_none());
    }
}
