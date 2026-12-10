//! Engine-level risk controls layered over any strategy: volatility-target sizing, a position
//! cap, stop-loss / take-profit / trailing-stop exits and a rebalance frequency.
//!
//! Everything here sees only data up to the current close and queues orders for the next open,
//! like a strategy does. Stops are tested on closes, so a stop fills at the next open (gaps
//! included). With default `RiskControls` every strategy order passes through untouched.

use crate::engine::{Market, Order};
use crate::indicators::stdev_sample;
use crate::types::{RiskControls, SizingMode};
use std::collections::BTreeMap;

const A: f64 = 252.0;
/// Vol-target sizing ignores target changes smaller than this share of equity (no churn).
const SIZING_BAND: f64 = 0.05;
const MIN_VOL: f64 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitKind {
    Stop,
    Target,
    Trailing,
}

struct Pos {
    /// Average fill price of the shares held.
    entry: f64,
    /// Highest close since entry.
    peak: f64,
}

pub(crate) struct Guard {
    ctl: RiskControls,
    pos: BTreeMap<String, Pos>,
    /// Symbols stopped out at bar `i`: strategy buys are ignored until the strategy stops asking
    /// for them (it wants to be flat again), so a stop is not undone the very next bar.
    locked: BTreeMap<String, usize>,
    /// Weights waiting for the next rebalance bar.
    desired: BTreeMap<String, f64>,
    /// Counts of exits by kind: stop, target, trailing.
    pub exits: [u32; 3],
}

impl Guard {
    pub fn new(ctl: &RiskControls) -> Self {
        Self {
            ctl: ctl.clone(),
            pos: BTreeMap::new(),
            locked: BTreeMap::new(),
            desired: BTreeMap::new(),
            exits: [0; 3],
        }
    }

    /// A buy of `qty` shares at `px` on top of `held` shares.
    pub fn on_buy(&mut self, sym: &str, held: f64, qty: f64, px: f64) {
        let p = self.pos.entry(sym.to_string()).or_insert(Pos {
            entry: px,
            peak: px,
        });
        if held > 0.0 {
            p.entry = (p.entry * held + px * qty) / (held + qty);
        } else {
            p.entry = px;
            p.peak = px;
        }
    }

    /// Update peaks and return the symbols whose close breaches a stop or target.
    pub fn check_stops(
        &mut self,
        m: &Market,
        i: usize,
        shares: &BTreeMap<String, f64>,
    ) -> Vec<(String, ExitKind)> {
        self.pos.retain(|s, _| shares.contains_key(s));
        let c = &self.ctl;
        let mut out = Vec::new();
        for (sym, p) in &mut self.pos {
            let close = m.series[sym].c[i];
            p.peak = p.peak.max(close);
            let kind = if c
                .stop_loss_pct
                .is_some_and(|x| close <= p.entry * (1.0 - x / 100.0))
            {
                Some(ExitKind::Stop)
            } else if c
                .trailing_stop_pct
                .is_some_and(|x| close <= p.peak * (1.0 - x / 100.0))
            {
                Some(ExitKind::Trailing)
            } else if c
                .take_profit_pct
                .is_some_and(|x| close >= p.entry * (1.0 + x / 100.0))
            {
                Some(ExitKind::Target)
            } else {
                None
            };
            if let Some(k) = kind {
                out.push((sym.clone(), k));
            }
        }
        out
    }

    /// Trailing realised vol of `sym`, annualised, from the closes up to bar `i`.
    fn realised_vol(&self, m: &Market, sym: &str, i: usize) -> Option<f64> {
        let w = self.ctl.vol_window as usize;
        let c = &m.series.get(sym)?.c;
        if i < w {
            return None;
        }
        let r: Vec<f64> = c[i - w..=i]
            .windows(2)
            .map(|x| (x[1] / x[0]).ln())
            .collect();
        Some((stdev_sample(&r) * A.sqrt()).max(MIN_VOL))
    }

    /// Turn what the strategy queued at the close of bar `i` into the orders that reach the
    /// market: sized and capped weights (released only on rebalance bars), pass-through option
    /// orders, and immediate exits for breached stops.
    #[allow(clippy::too_many_arguments)]
    pub fn route(
        &mut self,
        m: &Market,
        i: usize,
        shares: &BTreeMap<String, f64>,
        equity: f64,
        raw: Vec<Order>,
        exits: Vec<(String, ExitKind)>,
        due: bool,
    ) -> Vec<Order> {
        for (sym, _) in &exits {
            self.locked.insert(sym.clone(), i);
        }
        // A lock lasts while the strategy still asks to buy the symbol.
        let bought: Vec<&String> = raw
            .iter()
            .filter_map(|o| match o {
                Order::Weight(s, w) if *w > 0.0 => Some(s),
                _ => None,
            })
            .collect();
        self.locked.retain(|s, at| *at >= i || bought.contains(&s));

        let cap = self.ctl.max_position_pct / 100.0;
        let mut out = Vec::new();
        for o in raw {
            let Order::Weight(sym, w) = o else {
                out.push(o);
                continue;
            };
            if w > 0.0 && self.locked.contains_key(&sym) {
                continue;
            }
            let mut w = w;
            if w > 0.0 && self.ctl.sizing == SizingMode::VolTarget {
                if let Some(v) = self.realised_vol(m, &sym, i) {
                    w *= (self.ctl.target_vol_pct / 100.0 / v).min(1.0);
                }
            }
            w = w.min(cap);
            if self.ctl.sizing == SizingMode::VolTarget && w > 0.0 {
                let px = m.series.get(&sym).map_or(0.0, |s| s.c[i]);
                let cur = shares.get(&sym).copied().unwrap_or(0.0) * px / equity;
                if cur > 0.0 && (w - cur).abs() < SIZING_BAND {
                    continue;
                }
            }
            self.desired.insert(sym, w);
        }
        if due {
            out.extend(
                std::mem::take(&mut self.desired)
                    .into_iter()
                    .map(|(s, w)| Order::Weight(s, w)),
            );
        }
        for (sym, kind) in exits {
            self.desired.remove(&sym);
            out.retain(|o| !matches!(o, Order::Weight(s, _) if *s == sym));
            out.push(Order::Weight(sym, 0.0));
            self.exits[kind as usize] += 1;
        }
        out
    }
}
