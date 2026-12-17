//! Event-driven daily engine.
//!
//! Bar `i` sequence: accrue cash interest -> fill orders queued at the close of
//! bar `i-1` at the **open** of bar `i` -> settle expiring options at the close ->
//! mark equity at the close -> let the strategy see bars `0..=i` and queue orders.
//! Strategies only ever receive slices that end at bar `i`, so the future is not
//! reachable from `on_bar`.

use crate::analytics;
use crate::indicators::{civil_from_days, month_key};
use crate::metrics;
use crate::optcost;
use crate::optmodel::{intrinsic, mid_price, round_strike, strike_for_delta};
use crate::risk::Guard;
use crate::types::{
    BacktestError, BacktestRequest, BacktestResult, Rebalance, Result, SizingMode, StrategyInfo,
    TradeRecord,
};
use bm_core::{Bar, OptionRight, OPTION_MULTIPLIER};
use bm_options::{risk_profile, Leg};
use std::collections::{BTreeMap, HashMap, HashSet};

const SECS_PER_YEAR: f64 = 365.0 * 86_400.0;
/// Seconds from a bar's stamp (09:30 ET) to its close (16:00 ET).
const OPEN_TO_CLOSE: i64 = 6 * 3600 + 1800;
/// Seconds from midnight UTC to 16:00 ET (approximate, ignores DST).
const EXPIRY_TIME_OF_DAY: i64 = 21 * 3600;
const EPS: f64 = 1e-9;

pub trait Strategy {
    fn info(&self) -> StrategyInfo;
    /// Called once per bar after the close of bar `ctx.i`; queue orders on `ctx`.
    fn on_bar(&mut self, ctx: &mut BarContext);
}

/// Parameter values: request overrides merged over the strategy defaults.
#[derive(Debug, Clone, Default)]
pub struct Params(pub(crate) HashMap<String, f64>);

impl Params {
    pub fn get(&self, key: &str) -> f64 {
        self.0.get(key).copied().unwrap_or(0.0)
    }
}

/// Adjusted OHLC history aligned to the engine calendar.
pub(crate) struct Series {
    pub t: Vec<i64>,
    pub o: Vec<f64>,
    pub h: Vec<f64>,
    pub l: Vec<f64>,
    pub c: Vec<f64>,
    /// Mean dollar volume of the [`IMPACT_WINDOW`] bars before bar `i` (known at its open);
    /// NaN until there are that many bars with volume.
    pub adv: Vec<f64>,
    /// Daily return stdev over the same bars before bar `i`; NaN until known.
    pub sigma: Vec<f64>,
}

/// Bars of volume and returns behind the market-impact estimate (about one trading month).
pub const IMPACT_WINDOW: usize = 20;
/// Ceiling on the impact cost of one fill, as a fraction of price (an order this large would
/// be worked over days; the cap keeps a thin series from erasing the account in one fill).
pub const IMPACT_CAP: f64 = 0.10;

/// Trailing [`IMPACT_WINDOW`] dollar volume and return stdev per bar, using only bars before
/// it. A bar with no volume (index and rate series, some fallback sources) leaves `adv` NaN
/// for the windows that contain it, so impact is not charged where it can't be estimated.
fn impact_inputs(c: &[f64], dollar_vol: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = c.len();
    let w = IMPACT_WINDOW;
    let (mut adv, mut sigma) = (vec![f64::NAN; n], vec![f64::NAN; n]);
    for i in w + 1..n {
        let dv = &dollar_vol[i - w..i];
        if dv.iter().all(|x| x.is_finite() && *x > 0.0) {
            adv[i] = dv.iter().sum::<f64>() / w as f64;
        }
        let r: Vec<f64> = (i - w..i).map(|k| c[k] / c[k - 1] - 1.0).collect();
        let mean = r.iter().sum::<f64>() / w as f64;
        let var = r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (w - 1) as f64;
        sigma[i] = var.sqrt();
    }
    (adv, sigma)
}

/// Bars up to and including the current one.
#[derive(Clone, Copy)]
pub struct Bars<'a> {
    pub t: &'a [i64],
    pub open: &'a [f64],
    pub high: &'a [f64],
    pub low: &'a [f64],
    pub close: &'a [f64],
}

impl Bars<'_> {
    pub fn len(&self) -> usize {
        self.close.len()
    }
    pub fn is_empty(&self) -> bool {
        self.close.is_empty()
    }
    pub fn last(&self) -> f64 {
        self.close.last().copied().unwrap_or(f64::NAN)
    }
}

/// (t, adjusted open, high, low, close, dollar volume = raw close x shares).
type Row = (i64, f64, f64, f64, f64, f64);

pub struct Market {
    pub(crate) cal: Vec<i64>,
    pub(crate) day: Vec<i64>,
    pub(crate) series: HashMap<String, Series>,
    /// Forward-filled closes of the VIX term structure (`^VIX9D` / `^VIX` / `^VIX3M` /
    /// `^VIX6M`), `^IRX`, `^FVX`, `^TNX` and `^TYX`, NaN before the first print.
    pub(crate) aux: HashMap<String, Vec<f64>>,
    /// Month boundaries per bar (calendar knowledge, not prices).
    last_of_month: Vec<usize>,
    first_of_month: Vec<usize>,
    /// `BacktestRequest::realistic_option_costs`: tenor-aware SPY vol and a BEY cash yield.
    pub(crate) realistic_options: bool,
}

/// Split/dividend-adjusted OHLC rows: O/H/L scaled by `adj_close / close`.
fn adjusted(bars: &[Bar]) -> Vec<Row> {
    let mut v: Vec<Row> = bars
        .iter()
        .filter(|b| {
            [b.open, b.high, b.low, b.close, b.adj_close]
                .iter()
                .all(|x| x.is_finite() && *x > 0.0)
        })
        .map(|b| {
            let f = b.adj_close / b.close;
            let dv = if b.volume.is_finite() && b.volume > 0.0 {
                b.close * b.volume
            } else {
                0.0
            };
            (b.t, b.open * f, b.high * f, b.low * f, b.adj_close, dv)
        })
        .collect();
    v.sort_by_key(|x| x.0);
    v.dedup_by_key(|x| x.0);
    v
}

impl Market {
    /// Whether bar `i` closes the period (week or month) that stock orders are released at.
    pub(crate) fn rebalance_due(&self, i: usize, every: Rebalance) -> bool {
        let week = |d: i64| (d + 3).div_euclid(7);
        match every {
            Rebalance::Daily => true,
            Rebalance::Weekly => {
                i + 1 >= self.cal.len() || week(self.day[i + 1]) != week(self.day[i])
            }
            Rebalance::Monthly => self.last_of_month[i] == i,
        }
    }

    fn build(
        universe: &[String],
        data: &HashMap<String, Vec<Bar>>,
        end: Option<i64>,
    ) -> Result<Market> {
        let mut raw: Vec<(&String, Vec<Row>)> = Vec::new();
        for s in universe {
            let b = data
                .get(s)
                .ok_or_else(|| BacktestError::MissingData(s.clone()))?;
            let a = adjusted(b);
            if a.is_empty() {
                return Err(BacktestError::MissingData(s.clone()));
            }
            raw.push((s, a));
        }
        // Calendar = timestamps common to every symbol.
        let mut cal: Vec<i64> = raw[0].1.iter().map(|x| x.0).collect();
        for (_, a) in raw.iter().skip(1) {
            let set: HashSet<i64> = a.iter().map(|x| x.0).collect();
            cal.retain(|t| set.contains(t));
        }
        if let Some(e) = end {
            cal.retain(|t| *t <= e);
        }
        let keep: HashSet<i64> = cal.iter().copied().collect();
        let mut series = HashMap::new();
        for (s, a) in raw {
            let rows: Vec<Row> = a.into_iter().filter(|x| keep.contains(&x.0)).collect();
            let c: Vec<f64> = rows.iter().map(|x| x.4).collect();
            let dv: Vec<f64> = rows.iter().map(|x| x.5).collect();
            let (adv, sigma) = impact_inputs(&c, &dv);
            series.insert(
                s.clone(),
                Series {
                    t: rows.iter().map(|x| x.0).collect(),
                    o: rows.iter().map(|x| x.1).collect(),
                    h: rows.iter().map(|x| x.2).collect(),
                    l: rows.iter().map(|x| x.3).collect(),
                    c,
                    adv,
                    sigma,
                },
            );
        }
        let day: Vec<i64> = cal.iter().map(|t| t.div_euclid(86_400)).collect();

        let mut aux = HashMap::new();
        for name in [
            "^VIX", "^VIX9D", "^VIX3M", "^VIX6M", "^IRX", "^TNX", "^FVX", "^TYX",
        ] {
            let Some(bars) = data.get(name) else { continue };
            let mut v: Vec<(i64, f64)> = bars
                .iter()
                .filter(|b| b.close.is_finite() && b.close > 0.0)
                .map(|b| (b.t.div_euclid(86_400), b.close))
                .collect();
            if v.is_empty() {
                continue;
            }
            v.sort_by_key(|x| x.0);
            let (mut p, mut last) = (0, f64::NAN);
            let col: Vec<f64> = day
                .iter()
                .map(|d| {
                    while p < v.len() && v[p].0 <= *d {
                        last = v[p].1;
                        p += 1;
                    }
                    last
                })
                .collect();
            aux.insert(name.to_string(), col);
        }

        let n = cal.len();
        let keys: Vec<i64> = cal.iter().map(|t| month_key(*t)).collect();
        let (mut first_of_month, mut last_of_month) = (vec![0; n], vec![0; n]);
        for i in 0..n {
            first_of_month[i] = if i > 0 && keys[i] == keys[i - 1] {
                first_of_month[i - 1]
            } else {
                i
            };
        }
        for i in (0..n).rev() {
            last_of_month[i] = if i + 1 < n && keys[i] == keys[i + 1] {
                last_of_month[i + 1]
            } else {
                i
            };
        }
        Ok(Market {
            cal,
            day,
            series,
            aux,
            last_of_month,
            first_of_month,
            realistic_options: false,
        })
    }
}

// ------------------------------------------------------------------ orders

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegSpec {
    pub right: OptionRight,
    pub strike: f64,
    /// Signed contracts per unit of the combo.
    pub qty: f64,
    /// Calendar days added to the combo's `dte` for this leg's expiry. 0 puts every leg on
    /// one expiry; a positive value on the long leg builds a calendar or diagonal. The combo
    /// ends at its earliest expiry, where later legs are sold at the model bid.
    pub extra_days: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sizing {
    /// One unit per 100 shares held of the underlying.
    CoveredShares,
    /// As many units as keep the worst-case loss within this fraction of equity.
    MaxLossPct(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenCombo {
    pub tag: String,
    pub underlying: String,
    pub legs: Vec<LegSpec>,
    /// Calendar days to expiry; the engine snaps to the next Friday.
    pub dte: u32,
    pub sizing: Sizing,
}

#[derive(Debug, Clone)]
pub(crate) enum Order {
    Weight(String, f64),
    /// `true`: a single short leg settles by delivery (see `Combo::physical`).
    Open(OpenCombo, bool),
    Close(u64),
}

#[derive(Debug, Clone)]
pub(crate) struct Combo {
    id: u64,
    tag: String,
    underlying: String,
    /// Earliest leg expiry: the day the combo settles.
    expiry_ts: i64,
    /// Expiry of each leg, parallel to `legs`.
    leg_expiry: Vec<i64>,
    legs: Vec<LegSpec>,
    units: f64,
    /// A lone short put or short call that is settled by delivery at expiry: an in-the-money
    /// put buys 100 shares per unit at the strike, an in-the-money call sells 100 shares per
    /// unit at the strike. Everything else is cash-settled at intrinsic value.
    physical: bool,
    /// Net cash at entry after commissions (positive = credit).
    entry_cash: f64,
    entry_t: i64,
    /// Capital at risk, for the trade return.
    risk: f64,
}

/// Read-only view of an open option combo.
#[derive(Debug, Clone)]
pub struct ComboView {
    pub id: u64,
    pub tag: String,
    pub underlying: String,
    /// Contracts of the combo.
    pub units: f64,
    pub days_to_expiry: f64,
    /// Net cash received (+) or paid (-) at entry.
    pub entry_cash: f64,
    /// Mark-to-model P&L before exit costs.
    pub pnl: f64,
}

#[derive(Default)]
pub(crate) struct Portfolio {
    cash: f64,
    shares: BTreeMap<String, f64>,
    combos: Vec<Combo>,
}

// ------------------------------------------------------------------ context

pub struct BarContext<'a> {
    /// Absolute bar index (history before the first traded bar is visible).
    pub i: usize,
    pub t: i64,
    /// True on the first traded bar.
    pub first: bool,
    m: &'a Market,
    pf: &'a Portfolio,
    params: &'a Params,
    universe: &'a [String],
    equity: f64,
    orders: &'a mut Vec<Order>,
}

impl<'a> BarContext<'a> {
    pub fn param(&self, key: &str) -> f64 {
        self.params.get(key)
    }
    pub fn symbols(&self) -> &'a [String] {
        self.universe
    }
    pub fn sym(&self, k: usize) -> &'a str {
        &self.universe[k]
    }
    /// Adjusted bars of a universe symbol up to the current bar.
    pub fn bars(&self, sym: &str) -> Bars<'a> {
        match self.m.series.get(sym) {
            Some(s) => Bars {
                t: &s.t[..=self.i],
                open: &s.o[..=self.i],
                high: &s.h[..=self.i],
                low: &s.l[..=self.i],
                close: &s.c[..=self.i],
            },
            None => Bars {
                t: &[],
                open: &[],
                high: &[],
                low: &[],
                close: &[],
            },
        }
    }
    /// Latest close of an auxiliary index (`^VIX`, `^VIX3M`, `^IRX`, `^FVX`, `^TNX`, `^TYX`), if
    /// supplied.
    pub fn aux(&self, name: &str) -> Option<f64> {
        self.m
            .aux
            .get(name)
            .map(|v| v[self.i])
            .filter(|v| v.is_finite())
    }
    /// Annual cash yield (decimal).
    pub fn rate(&self) -> f64 {
        self.m.rate(self.i)
    }
    pub fn equity(&self) -> f64 {
        self.equity
    }
    pub fn shares(&self, sym: &str) -> f64 {
        self.pf.shares.get(sym).copied().unwrap_or(0.0)
    }
    /// Current share of equity held in `sym`.
    pub fn weight(&self, sym: &str) -> f64 {
        let px = self.m.series.get(sym).map_or(0.0, |s| s.c[self.i]);
        self.shares(sym) * px / self.equity
    }
    pub fn is_month_end(&self) -> bool {
        self.m.last_of_month[self.i] == self.i && self.i + 1 < self.m.cal.len()
    }
    /// Trading bars left in the current month after this one (calendar knowledge).
    pub fn days_left_in_month(&self) -> usize {
        self.m.last_of_month[self.i] - self.i
    }
    /// 1-based trading-day index within the month.
    pub fn day_of_month(&self) -> usize {
        self.i - self.m.first_of_month[self.i] + 1
    }
    /// Calendar month 1..=12 of this bar.
    pub fn month(&self) -> u32 {
        civil_from_days(self.m.day[self.i]).1
    }

    /// Target a fraction of equity in `sym` (long only), filled at the next open.
    pub fn set_weight(&mut self, sym: &str, w: f64) {
        self.orders
            .push(Order::Weight(sym.to_string(), w.clamp(0.0, 1.0)));
    }
    pub fn open_combo(&mut self, o: OpenCombo) {
        self.orders.push(Order::Open(o, false));
    }
    /// Like `open_combo` for one short put or short call that settles by delivery: assigned
    /// puts add shares (paid at the strike from cash), assigned calls deliver shares (sold at
    /// the strike). Needed for the wheel; other strategies keep cash settlement.
    pub fn open_combo_physical(&mut self, o: OpenCombo) {
        self.orders.push(Order::Open(o, true));
    }
    pub fn close_combo(&mut self, id: u64) {
        self.orders.push(Order::Close(id));
    }
    /// Orders queued so far on this bar (tests check what a strategy asked for).
    #[cfg(test)]
    pub(crate) fn queued(&self) -> &[Order] {
        self.orders.as_slice()
    }
    /// Remove and return the orders queued so far on this bar (wrappers such as the crash
    /// guard rewrite what an inner strategy asked for, then queue the result again).
    pub(crate) fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(self.orders)
    }
    /// Queue an order as is (the other half of `take_orders`).
    pub(crate) fn push_order(&mut self, o: Order) {
        self.orders.push(o);
    }

    /// Listed strike with |delta| nearest `delta` for an option `dte` days out.
    pub fn strike_for_delta(&self, sym: &str, right: OptionRight, delta: f64, dte: u32) -> f64 {
        let spot = self.bars(sym).last();
        round_strike(strike_for_delta(
            right,
            spot,
            f64::from(dte) / 365.0,
            self.m.atm_vol(sym, self.i, f64::from(dte) / 365.0),
            self.m.rate(self.i),
            delta,
        ))
    }
    pub fn round_strike(&self, k: f64) -> f64 {
        round_strike(k)
    }
    /// Model mid price per share of an option `dte` calendar days out at this close (the
    /// fill comes at the next open, so this is an estimate, used for sizing).
    pub fn option_mid(&self, sym: &str, right: OptionRight, strike: f64, dte: u32) -> f64 {
        mid_price(
            right,
            self.bars(sym).last(),
            strike,
            f64::from(dte) / 365.0,
            self.m.atm_vol(sym, self.i, f64::from(dte) / 365.0),
            self.m.rate(self.i),
        )
    }
    /// Model delta of one option `days` calendar days from expiry at this close (calls 0 to
    /// 1): what a strategy reads to roll a position whose delta has drifted.
    pub fn option_delta(&self, sym: &str, right: OptionRight, strike: f64, days: f64) -> f64 {
        crate::optmodel::delta(
            right,
            self.bars(sym).last(),
            strike,
            days.max(0.0) / 365.0,
            self.m.atm_vol(sym, self.i, days.max(0.0) / 365.0),
            self.m.rate(self.i),
        )
    }
    /// Open option combos valued at this close.
    pub fn combos(&self) -> Vec<ComboView> {
        let ts = self.t + OPEN_TO_CLOSE;
        self.pf
            .combos
            .iter()
            .map(|c| {
                let value = combo_value(
                    self.m,
                    c,
                    self.m.series[&c.underlying].c[self.i],
                    ts,
                    self.i,
                );
                ComboView {
                    id: c.id,
                    tag: c.tag.clone(),
                    underlying: c.underlying.clone(),
                    units: c.units,
                    days_to_expiry: (c.expiry_ts - ts) as f64 / 86_400.0,
                    entry_cash: c.entry_cash,
                    pnl: c.entry_cash + value,
                }
            })
            .collect()
    }
}

/// Dollar value of the combo's legs (negative for short exposure).
fn combo_value(m: &Market, c: &Combo, spot: f64, ts: i64, vol_i: usize) -> f64 {
    let r = m.rate(vol_i);
    c.units
        * OPTION_MULTIPLIER
        * c.legs
            .iter()
            .zip(&c.leg_expiry)
            .map(|(l, e)| {
                let t = ((e - ts) as f64 / SECS_PER_YEAR).max(0.0);
                let atm = m.atm_vol(&c.underlying, vol_i, t);
                l.qty * mid_price(l.right, spot, l.strike, t, atm, r)
            })
            .sum::<f64>()
}

/// Next Friday on or after `day` (days since epoch; 1970-01-01 was a Thursday).
fn friday_on_or_after(day: i64) -> i64 {
    let wd = (day + 4).rem_euclid(7); // 0 = Sunday
    day + (5 - wd).rem_euclid(7)
}

// ------------------------------------------------------------------ simulation

struct StockTrade {
    entry_t: i64,
    cost: f64,
    proceeds: f64,
}

struct Sim<'a> {
    req: &'a BacktestRequest,
    pf: Portfolio,
    next_id: u64,
    trades: Vec<TradeRecord>,
    stock_trades: BTreeMap<String, StockTrade>,
    guard: Guard,
}

impl Sim<'_> {
    fn equity_open(&self, m: &Market, i: usize) -> f64 {
        let stocks: f64 = self
            .pf
            .shares
            .iter()
            .map(|(s, q)| q * m.series[s].o[i])
            .sum();
        let ts = m.cal[i];
        let opts: f64 = self
            .pf
            .combos
            .iter()
            .map(|c| combo_value(m, c, m.series[&c.underlying].o[i], ts, i - 1))
            .sum();
        self.pf.cash + stocks + opts
    }

    fn equity_close(&self, m: &Market, i: usize) -> f64 {
        let stocks: f64 = self
            .pf
            .shares
            .iter()
            .map(|(s, q)| q * m.series[s].c[i])
            .sum();
        let ts = m.cal[i] + OPEN_TO_CLOSE;
        let opts: f64 = self
            .pf
            .combos
            .iter()
            .map(|c| combo_value(m, c, m.series[&c.underlying].c[i], ts, i))
            .sum();
        self.pf.cash + stocks + opts
    }

    /// Cost of one stock fill of `notional` dollars in `sym` at bar `i`, as a fraction of
    /// price: the flat slippage plus, when `impact` is on, the square-root market impact
    /// `impact x daily sigma x sqrt(notional / ADV)` from the bars before `i`, capped at
    /// [`IMPACT_CAP`]. With no volume history the flat slippage alone applies.
    pub(crate) fn slip(&self, m: &Market, sym: &str, i: usize, notional: f64) -> f64 {
        let flat = self.req.slippage_bps / 1e4;
        if self.req.impact <= 0.0 {
            return flat;
        }
        let Some(s) = m.series.get(sym) else {
            return flat;
        };
        let (adv, sigma) = (s.adv[i], s.sigma[i]);
        if !(adv.is_finite() && adv > 0.0 && sigma.is_finite()) {
            return flat;
        }
        flat + (self.req.impact * sigma * (notional.abs() / adv).sqrt()).min(IMPACT_CAP)
    }

    fn half_spread(&self, mid: f64) -> f64 {
        (self.req.option_half_spread_pct * mid).max(0.025)
    }

    /// Fill queued orders at the open of bar `i`: closes, stock sells, stock buys, opens.
    fn fill(&mut self, m: &Market, i: usize, orders: Vec<Order>) {
        let mut weights: BTreeMap<String, f64> = BTreeMap::new();
        let mut opens = Vec::new();
        let mut closes = Vec::new();
        for o in orders {
            match o {
                Order::Weight(s, w) => {
                    weights.insert(s, w);
                }
                Order::Open(c, physical) => opens.push((c, physical)),
                Order::Close(id) => closes.push(id),
            }
        }
        for id in closes {
            self.close_combo(m, i, id);
        }
        if !weights.is_empty() {
            self.rebalance(m, i, &weights);
        }
        for (o, physical) in opens {
            let equity = self.equity_open(m, i);
            self.open_combo(m, i, o, physical, equity);
        }
        self.cover_cash(m, i, false);
    }

    fn rebalance(&mut self, m: &Market, i: usize, weights: &BTreeMap<String, f64>) {
        let t = m.cal[i];
        let eq = self.equity_open(m, i);
        let comm = self.req.commission_bps / 1e4;
        let targets: Vec<(&String, f64, f64)> = weights
            .iter()
            .filter_map(|(sym, w)| m.series.get(sym).map(|s| (sym, w * eq / s.o[i], s.o[i])))
            .collect();

        for &(sym, target, open) in &targets {
            let cur = self.pf.shares.get(sym).copied().unwrap_or(0.0);
            if cur - target <= EPS {
                continue;
            }
            let qty = cur - target;
            let slip = self.slip(m, sym, i, qty * open);
            let gross = qty * open * (1.0 - slip);
            let net = gross * (1.0 - comm);
            self.pf.cash += net;
            if let Some(tr) = self.stock_trades.get_mut(sym) {
                tr.proceeds += net;
            }
            let left = cur - qty;
            if left.abs() < EPS || target <= EPS {
                self.pf.shares.remove(sym);
                self.finish_stock_trade(sym, t);
            } else {
                self.pf.shares.insert(sym.clone(), left);
            }
        }

        // Buys, scaled down if cash is short (no margin).
        let buys: Vec<(&String, f64, f64)> = targets
            .iter()
            .filter_map(|&(sym, target, open)| {
                let cur = self.pf.shares.get(sym).copied().unwrap_or(0.0);
                let q = target - cur;
                (q > EPS).then(|| (sym, q, open * (1.0 + self.slip(m, sym, i, q * open))))
            })
            .collect();
        let need: f64 = buys.iter().map(|(_, q, p)| q * p * (1.0 + comm)).sum();
        let scale = if need > self.pf.cash.max(0.0) {
            self.pf.cash.max(0.0) / need
        } else {
            1.0
        };
        for (sym, q, p) in buys {
            let qty = q * scale;
            if qty * p < 1e-6 {
                continue;
            }
            let cost = qty * p * (1.0 + comm);
            self.pf.cash -= cost;
            let held = self.pf.shares.get(sym).copied().unwrap_or(0.0);
            self.guard.on_buy(sym, held, qty, p);
            *self.pf.shares.entry(sym.clone()).or_insert(0.0) += qty;
            let tr = self.stock_trades.entry(sym.clone()).or_insert(StockTrade {
                entry_t: t,
                cost: 0.0,
                proceeds: 0.0,
            });
            tr.cost += cost;
        }
    }

    fn finish_stock_trade(&mut self, sym: &str, t: i64) {
        if let Some(tr) = self.stock_trades.remove(sym) {
            self.trades.push(TradeRecord {
                symbol: sym.to_string(),
                label: "long".into(),
                entry_t: tr.entry_t,
                exit_t: t,
                pnl: tr.proceeds - tr.cost,
                ret: (tr.proceeds - tr.cost) / tr.cost.max(EPS),
                open: false,
            });
        }
    }

    /// No margin: option debits, closing costs and cash settlement of short options can leave
    /// cash negative while shares are held (a cash-settled short call keeps the shares that a
    /// real assignment would deliver). Sell shares at the open or close of bar `i` to bring
    /// cash back to zero, which is what assignment followed by re-buying would leave.
    fn cover_cash(&mut self, m: &Market, i: usize, at_close: bool) {
        if self.pf.cash >= -EPS {
            return;
        }
        let t = m.cal[i];
        let comm = self.req.commission_bps / 1e4;
        let held: Vec<String> = self.pf.shares.keys().cloned().collect();
        for sym in held {
            if self.pf.cash >= -EPS {
                break;
            }
            let s = &m.series[&sym];
            let px = if at_close { s.c[i] } else { s.o[i] };
            let have = self.pf.shares[&sym];
            let keep = (1.0 - self.slip(m, &sym, i, -self.pf.cash)) * (1.0 - comm);
            let qty = (-self.pf.cash / (px * keep)).min(have);
            let net = qty * px * keep;
            self.pf.cash += net;
            if let Some(tr) = self.stock_trades.get_mut(&sym) {
                tr.proceeds += net;
            }
            if have - qty <= EPS {
                self.pf.shares.remove(&sym);
                self.finish_stock_trade(&sym, t);
            } else {
                self.pf.shares.insert(sym, have - qty);
            }
        }
    }

    /// Model mid of one option leg and the dollars past mid its fill pays, priced at
    /// `(vol bar, spot)`: the flat half-spread, or with realistic option costs a share of the
    /// modelled full spread (`optcost`) for a combo of `legs` legs.
    fn leg_quote(
        &self,
        m: &Market,
        sym: &str,
        (vol_i, spot): (usize, f64),
        l: &LegSpec,
        t_years: f64,
        legs: usize,
    ) -> (f64, f64) {
        let (atm, r) = (m.atm_vol(sym, vol_i, t_years), m.rate(vol_i));
        let mid = mid_price(l.right, spot, l.strike, t_years, atm, r);
        if !self.req.realistic_option_costs {
            return (mid, self.half_spread(mid));
        }
        let abs_delta = crate::optmodel::delta(l.right, spot, l.strike, t_years, atm, r).abs();
        let vix = m.aux.get("^VIX").map(|v| v[vol_i]);
        let full = optcost::full_spread(sym, mid, abs_delta, t_years * 365.0, vix);
        let k = self
            .req
            .option_fill_fraction
            .unwrap_or_else(|| optcost::orats_fraction(legs));
        (mid, optcost::leg_cost(full, k))
    }

    fn open_combo(&mut self, m: &Market, i: usize, o: OpenCombo, physical: bool, equity: f64) {
        let Some(s) = m.series.get(&o.underlying) else {
            return;
        };
        if o.legs.is_empty() || o.dte == 0 {
            return;
        }
        let physical = physical && o.legs.len() == 1 && o.legs[0].qty < 0.0;
        let (t, spot) = (m.cal[i], s.o[i]);
        let leg_expiry: Vec<i64> = o
            .legs
            .iter()
            .map(|l| {
                friday_on_or_after(m.day[i] + i64::from(o.dte + l.extra_days)) * 86_400
                    + EXPIRY_TIME_OF_DAY
            })
            .collect();
        let expiry_ts = leg_expiry.iter().copied().min().unwrap_or_default();
        let t_legs: Vec<f64> = leg_expiry
            .iter()
            .map(|e| (e - t) as f64 / SECS_PER_YEAR)
            .collect();
        let r = m.rate(i - 1);
        let n_legs = o.legs.len();

        // Per-unit fill prices: buy at mid + half-spread, sell at mid - half-spread.
        let fills: Vec<f64> = o
            .legs
            .iter()
            .zip(&t_legs)
            .map(|(l, &t_years)| {
                let (mid, h) = self.leg_quote(m, &o.underlying, (i - 1, spot), l, t_years, n_legs);
                if l.qty > 0.0 {
                    mid + h
                } else {
                    (mid - h).max(0.01)
                }
            })
            .collect();
        let unit_cash: f64 = o
            .legs
            .iter()
            .zip(&fills)
            .map(|(l, p)| -l.qty * p * OPTION_MULTIPLIER)
            .sum();
        let unit_commission: f64 = o
            .legs
            .iter()
            .map(|l| l.qty.abs() * self.req.option_commission)
            .sum();

        let profile_legs: Vec<Leg> = o
            .legs
            .iter()
            .zip(&fills)
            .zip(&t_legs)
            .map(|((l, p), t_years)| Leg {
                right: Some(l.right),
                strike: l.strike,
                expiry_days: t_years * 365.0,
                qty: l.qty,
                premium: *p,
                vol: m.atm_vol(&o.underlying, i - 1, *t_years),
            })
            .collect();
        let max_loss_unit = risk_profile(&profile_legs, spot, r, 0.0, 0.0)
            .max_loss
            .map(f64::abs);

        let units = match o.sizing {
            Sizing::CoveredShares => {
                (self.pf.shares.get(&o.underlying).copied().unwrap_or(0.0) / 100.0).floor()
            }
            Sizing::MaxLossPct(p) => match max_loss_unit {
                Some(ml) if ml > 0.0 => {
                    let by_risk = (p * equity / (ml + unit_commission)).floor();
                    // Cash needed: the debit, or the collateral for a credit position.
                    let need = if unit_cash < 0.0 {
                        -unit_cash + unit_commission
                    } else {
                        ml
                    };
                    by_risk.min((self.pf.cash.max(0.0) / need).floor())
                }
                _ => 0.0,
            },
        };
        if units < 1.0 {
            return;
        }
        let entry_cash = units * (unit_cash - unit_commission);
        self.pf.cash += entry_cash;
        let risk = match o.sizing {
            Sizing::CoveredShares => {
                (-entry_cash).max(units * max_loss_unit.unwrap_or(OPTION_MULTIPLIER * spot))
            }
            Sizing::MaxLossPct(_) => units * max_loss_unit.unwrap_or(0.0),
        };
        self.next_id += 1;
        self.pf.combos.push(Combo {
            id: self.next_id,
            tag: o.tag,
            underlying: o.underlying,
            expiry_ts,
            leg_expiry,
            legs: o.legs,
            units,
            physical,
            entry_cash,
            entry_t: t,
            risk: risk.max(EPS),
        });
    }

    fn close_combo(&mut self, m: &Market, i: usize, id: u64) {
        let Some(pos) = self.pf.combos.iter().position(|c| c.id == id) else {
            return;
        };
        let c = self.pf.combos.remove(pos);
        let t = m.cal[i];
        let spot = m.series[&c.underlying].o[i];
        let mut cash = 0.0;
        for (l, e) in c.legs.iter().zip(&c.leg_expiry) {
            let t_years = ((e - t) as f64 / SECS_PER_YEAR).max(0.0);
            let (mid, h) =
                self.leg_quote(m, &c.underlying, (i - 1, spot), l, t_years, c.legs.len());
            // Closing a long sells at the bid; closing a short buys at the ask.
            cash += if l.qty > 0.0 {
                let px = (mid - h).max(0.0);
                // A long leg whose bid is below the commission is left to lapse, not sold
                // for less than nothing (that drove equity negative on cheap far-OTM options).
                l.qty * c.units * (px * OPTION_MULTIPLIER - self.req.option_commission).max(0.0)
            } else {
                let px = mid + h;
                l.qty * px * OPTION_MULTIPLIER * c.units
                    - l.qty.abs() * self.req.option_commission * c.units
            };
        }
        self.pf.cash += cash;
        self.record_combo(&c, t, c.entry_cash + cash, false);
    }

    fn record_combo(&mut self, c: &Combo, exit_t: i64, pnl: f64, open: bool) {
        self.trades.push(TradeRecord {
            symbol: c.underlying.clone(),
            label: c.tag.clone(),
            entry_t: c.entry_t,
            exit_t,
            pnl,
            ret: pnl / c.risk,
            open,
        });
    }

    /// Settle combos whose expiry day has been reached, at this bar's close: by delivery for
    /// `physical` combos that finish in the money, otherwise in cash at intrinsic value.
    fn settle(&mut self, m: &Market, i: usize) {
        let (day, t) = (m.day[i], m.cal[i]);
        let (done, keep): (Vec<Combo>, Vec<Combo>) = std::mem::take(&mut self.pf.combos)
            .into_iter()
            .partition(|c| c.expiry_ts.div_euclid(86_400) <= day);
        self.pf.combos = keep;
        for c in done {
            let spot = m.series[&c.underlying].c[i];
            if c.physical && self.deliver(&c, spot, t) {
                self.record_combo(&c, t, c.entry_cash, false);
                continue;
            }
            let ts = t + OPEN_TO_CLOSE;
            let mut cash = 0.0;
            for (l, e) in c.legs.iter().zip(&c.leg_expiry) {
                if *e <= c.expiry_ts {
                    cash +=
                        c.units * OPTION_MULTIPLIER * l.qty * intrinsic(l.right, spot, l.strike);
                } else {
                    // A later leg outlives the combo: sell it at the model bid.
                    let t_years = (e - ts) as f64 / SECS_PER_YEAR;
                    let (mid, h) =
                        self.leg_quote(m, &c.underlying, (i, spot), l, t_years, c.legs.len());
                    let px = if l.qty > 0.0 {
                        (mid - h).max(0.0)
                    } else {
                        mid + h
                    };
                    cash += c.units
                        * (l.qty * px * OPTION_MULTIPLIER
                            - l.qty.abs() * self.req.option_commission);
                }
            }
            self.pf.cash += cash;
            self.record_combo(&c, t, c.entry_cash + cash, false);
        }
    }

    /// Physical settlement of a lone short option. Returns false when it expires worthless
    /// or cannot be delivered (a call without the shares, a put without the cash), in which
    /// case the caller cash-settles it.
    fn deliver(&mut self, c: &Combo, spot: f64, t: i64) -> bool {
        let l = c.legs[0];
        if intrinsic(l.right, spot, l.strike) <= 0.0 {
            return false;
        }
        let shares_per_unit = OPTION_MULTIPLIER;
        let have = self.pf.shares.get(&c.underlying).copied().unwrap_or(0.0);
        match l.right {
            OptionRight::Put => {
                let units = c
                    .units
                    .min((self.pf.cash.max(0.0) / (l.strike * shares_per_unit)).floor());
                if units < c.units {
                    return false;
                }
                let cost = units * shares_per_unit * l.strike;
                self.pf.cash -= cost;
                *self.pf.shares.entry(c.underlying.clone()).or_insert(0.0) +=
                    units * shares_per_unit;
                let tr = self
                    .stock_trades
                    .entry(c.underlying.clone())
                    .or_insert(StockTrade {
                        entry_t: t,
                        cost: 0.0,
                        proceeds: 0.0,
                    });
                tr.cost += cost;
            }
            OptionRight::Call => {
                let qty = c.units * shares_per_unit;
                if have + EPS < qty {
                    return false;
                }
                let proceeds = qty * l.strike;
                self.pf.cash += proceeds;
                if let Some(tr) = self.stock_trades.get_mut(&c.underlying) {
                    tr.proceeds += proceeds;
                }
                if have - qty <= EPS {
                    self.pf.shares.remove(&c.underlying);
                    self.finish_stock_trade(&c.underlying, t);
                } else {
                    self.pf.shares.insert(c.underlying.clone(), have - qty);
                }
            }
        }
        true
    }
}

// ------------------------------------------------------------------ entry point

pub(crate) fn execute(
    req: &BacktestRequest,
    info: &StrategyInfo,
    strat: &mut dyn Strategy,
    params: &Params,
    universe: &[String],
    data: &HashMap<String, Vec<Bar>>,
) -> Result<BacktestResult> {
    let mut m = Market::build(universe, data, req.end)?;
    m.realistic_options = req.realistic_option_costs;
    let n = m.cal.len();
    let start = req.start.map_or(0, |s| m.cal.partition_point(|t| *t < s));
    if n.saturating_sub(start) < 2 {
        return Err(BacktestError::Invalid(
            "need at least 2 bars in the requested range".into(),
        ));
    }
    req.risk.validate()?;
    optcost::validate(req)?;
    if !(req.initial_cash.is_finite() && req.initial_cash > 0.0) {
        return Err(BacktestError::Invalid(
            "initial_cash must be positive".into(),
        ));
    }

    let mut sim = Sim {
        req,
        pf: Portfolio {
            cash: req.initial_cash,
            ..Portfolio::default()
        },
        next_id: 0,
        trades: Vec::new(),
        stock_trades: BTreeMap::new(),
        guard: Guard::new(&req.risk),
    };
    let (mut ts, mut equity, mut rf, mut invested) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut pending: Vec<Order> = Vec::new();

    for i in start..n {
        if i > start {
            if sim.pf.cash > 0.0 {
                sim.pf.cash *= 1.0 + m.rate(i - 1) / 252.0;
            }
            let orders = std::mem::take(&mut pending);
            sim.fill(&m, i, orders);
        }
        sim.settle(&m, i);
        sim.cover_cash(&m, i, true);
        let eq = sim.equity_close(&m, i);
        ts.push(m.cal[i]);
        equity.push(eq);
        rf.push(m.rate(i));
        invested.push(!sim.pf.shares.is_empty() || !sim.pf.combos.is_empty());

        let exits = sim.guard.check_stops(&m, i, &sim.pf.shares);
        let mut raw = Vec::new();
        let mut ctx = BarContext {
            i,
            t: m.cal[i],
            first: i == start,
            m: &m,
            pf: &sim.pf,
            params,
            universe,
            equity: eq,
            orders: &mut raw,
        };
        strat.on_bar(&mut ctx);
        let due = i == start || m.rebalance_due(i, req.risk.rebalance);
        pending = sim.guard.route(&m, i, &sim.pf.shares, eq, raw, exits, due);
    }

    // Report positions still open at the last close.
    let last = n - 1;
    let last_t = m.cal[last];
    for (sym, tr) in std::mem::take(&mut sim.stock_trades) {
        let value = sim.pf.shares.get(&sym).copied().unwrap_or(0.0) * m.series[&sym].c[last];
        let pnl = tr.proceeds + value - tr.cost;
        sim.trades.push(TradeRecord {
            symbol: sym,
            label: "long".into(),
            entry_t: tr.entry_t,
            exit_t: last_t,
            pnl,
            ret: pnl / tr.cost.max(EPS),
            open: true,
        });
    }
    for c in std::mem::take(&mut sim.pf.combos) {
        let v = combo_value(
            &m,
            &c,
            m.series[&c.underlying].c[last],
            last_t + OPEN_TO_CLOSE,
            last,
        );
        sim.record_combo(&c, last_t, c.entry_cash + v, true);
    }

    let (bench_sym, benchmark) = benchmark_curve(req, universe, &m, data, start)?;
    let hold = holdings_curve(req, universe, &bench_sym, &m, data, start);
    let exposure = invested.iter().filter(|x| **x).count() as f64 / invested.len() as f64;
    let metrics = metrics::compute(&equity, &rf, &ts, &sim.trades, exposure);
    let bench_trade = TradeRecord {
        symbol: bench_sym.clone(),
        label: "long".into(),
        entry_t: ts[0],
        exit_t: ts[ts.len() - 1],
        pnl: benchmark[benchmark.len() - 1] - benchmark[0],
        ret: benchmark[benchmark.len() - 1] / benchmark[0] - 1.0,
        open: true,
    };
    let benchmark_metrics = metrics::compute(&benchmark, &rf, &ts, &[bench_trade], 1.0);

    let mut notes = risk_notes(req, sim.guard.exits);
    if info.synthetic_options {
        notes.push(
            "Option prices are synthetic: European Black-Scholes with model vol (0.9 x VIX for SPY when ^VIX is supplied, \
             else 1.1 x 20-day realised vol) and a fixed skew. Early exercise, real bid/ask, skew dynamics and event IV \
             are not modelled; treat results as hypothesis-generating."
                .to_string(),
        );
    }
    for name in ["^VIX", "^VIX3M"] {
        if !info.synthetic_options
            && info.optional_symbols.iter().any(|s| s == name)
            && !m.aux.contains_key(name)
        {
            notes.push(format!(
                "{name} not supplied: this strategy's signal is undefined, so it stays in cash."
            ));
        }
    }
    notes.extend(optcost::notes(
        req,
        &m,
        info.synthetic_options,
        universe,
        start,
    ));

    Ok(BacktestResult {
        strategy: info.id.clone(),
        name: info.name.clone(),
        symbols: universe.to_vec(),
        benchmark_symbol: bench_sym,
        synthetic_option_prices: info.synthetic_options,
        drawdown: metrics::drawdown(&equity),
        analytics: analytics::compute(&equity, &benchmark, &rf, &ts, &sim.trades),
        t: ts,
        equity,
        benchmark,
        hold,
        metrics,
        benchmark_metrics,
        trades: sim.trades,
        notes,
        effective_bets: None,
    })
}

fn risk_notes(req: &BacktestRequest, exits: [u32; 3]) -> Vec<String> {
    let c = &req.risk;
    if c.is_default() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    if c.sizing == SizingMode::VolTarget {
        parts.push(format!(
            "vol-target sizing {}% over {} bars",
            c.target_vol_pct, c.vol_window
        ));
    }
    if c.max_position_pct < 100.0 {
        parts.push(format!("max position {}%", c.max_position_pct));
    }
    for (label, v, n) in [
        ("stop-loss", c.stop_loss_pct, exits[0]),
        ("take-profit", c.take_profit_pct, exits[1]),
        ("trailing stop", c.trailing_stop_pct, exits[2]),
    ] {
        if let Some(x) = v {
            parts.push(format!("{label} {x}% ({n} exits)"));
        }
    }
    if c.rebalance != Rebalance::Daily {
        parts.push(format!("rebalance {:?}", c.rebalance).to_lowercase());
    }
    vec![format!(
        "Risk controls: {}. Stock positions only; stops test closes and fill at the next open.",
        parts.join(", ")
    )]
}

/// Buy-and-hold of the benchmark, bought at the open of the first fill bar.
fn benchmark_curve(
    req: &BacktestRequest,
    universe: &[String],
    m: &Market,
    data: &HashMap<String, Vec<Bar>>,
    start: usize,
) -> Result<(String, Vec<f64>)> {
    let usable = |s: &str| data.get(s).is_some_and(|b| !adjusted(b).is_empty());
    let sym = req
        .benchmark
        .clone()
        .filter(|s| usable(s))
        .or_else(|| usable("SPY").then(|| "SPY".to_string()))
        .unwrap_or_else(|| universe[0].clone());
    let curve = hold_curve(&sym, req.initial_cash, m, data, start)?;
    Ok((sym, curve))
}

/// Buy-and-hold of the traded symbols, equal weight, bought at the same moment as the
/// benchmark. Empty when it would just repeat the benchmark (the universe is the benchmark).
fn holdings_curve(
    req: &BacktestRequest,
    universe: &[String],
    bench: &str,
    m: &Market,
    data: &HashMap<String, Vec<Bar>>,
    start: usize,
) -> Vec<f64> {
    let syms: Vec<&String> = universe
        .iter()
        .filter(|s| data.get(*s).is_some_and(|b| !adjusted(b).is_empty()))
        .collect();
    if syms.is_empty() || (syms.len() == 1 && syms[0] == bench) {
        return Vec::new();
    }
    let each = req.initial_cash / syms.len() as f64;
    let curves: Vec<Vec<f64>> = syms
        .iter()
        .filter_map(|s| hold_curve(s, each, m, data, start).ok())
        .collect();
    if curves.len() != syms.len() {
        return Vec::new();
    }
    (0..curves[0].len())
        .map(|k| curves.iter().map(|c| c[k]).sum())
        .collect()
}

/// `cash` put into `sym` at the first open of the test, marked at each close.
fn hold_curve(
    sym: &str,
    cash: f64,
    m: &Market,
    data: &HashMap<String, Vec<Bar>>,
    start: usize,
) -> Result<Vec<f64>> {
    let rows = adjusted(
        data.get(sym)
            .ok_or_else(|| BacktestError::MissingData(sym.to_string()))?,
    );
    // Forward-filled (open, close) on each traded calendar day.
    let mut p = 0;
    let mut last = (f64::NAN, f64::NAN);
    let mut px: Vec<(f64, f64)> = Vec::new();
    for &day in &m.day[start..m.cal.len()] {
        while p < rows.len() && rows[p].0.div_euclid(86_400) <= day {
            last = (rows[p].1, rows[p].4);
            p += 1;
        }
        px.push(last);
    }
    let entry = if px[1].0.is_finite() {
        px[1].0
    } else {
        px[0].1
    };
    if !entry.is_finite() {
        return Err(BacktestError::MissingData(sym.to_string()));
    }
    let shares = cash / entry;
    let curve = px
        .iter()
        .enumerate()
        .map(|(k, (_, c))| {
            if k == 0 {
                cash
            } else {
                shares * if c.is_finite() { *c } else { entry }
            }
        })
        .collect();
    Ok(curve)
}
