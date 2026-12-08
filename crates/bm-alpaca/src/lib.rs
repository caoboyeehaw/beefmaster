//! Beefmaster broker seam: the `Venue` trait, an Alpaca **paper** adapter, and the parity
//! `Mirror` (`docs/BROKERS.md` §5–§6.4). Paper host only; no real-money path exists.

pub mod alpaca;
pub mod venue;

pub use alpaca::{AlpacaPaper, PAPER_HOST};
pub use venue::*;

use bm_core::{Instrument, Order, OrderRequest, OrderStatus, Side};
use serde::Serialize;

fn side(s: Side) -> String {
    match s {
        Side::Buy => "buy".into(),
        Side::Sell => "sell".into(),
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Map our order to venue terms. Whole quantities only; one leg = simple order;
/// several option legs = one multi-leg package. Mixed stock+option packages are refused.
pub fn venue_order_from(req: &OrderRequest, client_order_id: &str) -> Result<VenueOrder, String> {
    let mut qtys = Vec::with_capacity(req.legs.len());
    for l in &req.legs {
        if !(l.qty.is_finite() && l.qty >= 1.0 && l.qty.fract() == 0.0 && l.qty <= 1e6) {
            return Err(format!(
                "{}: quantity must be a whole number",
                l.instrument.symbol()
            ));
        }
        qtys.push(l.qty as u32);
    }
    match req.legs.as_slice() {
        [] => Err("order has no legs".into()),
        [l] => Ok(VenueOrder {
            client_order_id: client_order_id.into(),
            symbol: Some(l.instrument.symbol().into()),
            side: Some(side(l.side)),
            qty: qtys[0],
            order_type: "market".into(),
            limit_price: None,
            legs: Vec::new(),
        }),
        legs => {
            if legs
                .iter()
                .any(|l| matches!(l.instrument, Instrument::Stock { .. }))
            {
                return Err("multi-leg orders with a stock leg are not supported".into());
            }
            let g = qtys.iter().copied().fold(0, gcd);
            Ok(VenueOrder {
                client_order_id: client_order_id.into(),
                symbol: None,
                side: None,
                qty: g,
                order_type: "market".into(),
                limit_price: None,
                legs: legs
                    .iter()
                    .zip(&qtys)
                    .map(|(l, q)| VenueLeg {
                        symbol: l.instrument.symbol().into(),
                        side: side(l.side),
                        ratio_qty: q / g,
                    })
                    .collect(),
            })
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum MirrorResult {
    /// No venue configured (no paper keys).
    Skipped { reason: String },
    Sent {
        client_order_id: String,
        venue_id: String,
        status: String,
    },
    Failed {
        client_order_id: String,
        error: String,
    },
}

/// Parity path (§6.4): copies filled paper orders to an Alpaca paper account.
pub struct Mirror {
    venue: Option<Box<dyn Venue>>,
}

impl Mirror {
    pub fn new(venue: Option<Box<dyn Venue>>) -> Self {
        Self { venue }
    }

    /// Mirror with Alpaca paper when `APCA_API_KEY_ID` / `APCA_API_SECRET_KEY` are set.
    pub fn from_env() -> Self {
        Self::new(AlpacaPaper::from_env().map(|a| Box::new(a) as Box<dyn Venue>))
    }

    pub fn enabled(&self) -> bool {
        self.venue.is_some()
    }

    pub fn venue(&self) -> Option<&dyn Venue> {
        self.venue.as_deref()
    }

    pub fn mirror(&self, order: &Order) -> MirrorResult {
        let Some(venue) = &self.venue else {
            return MirrorResult::Skipped {
                reason: "no Alpaca paper keys".into(),
            };
        };
        if order.status != OrderStatus::Filled {
            return MirrorResult::Skipped {
                reason: "only filled paper orders are mirrored".into(),
            };
        }
        let coid = format!("bm-{}-{}", order.request.account, order.id);
        let vo = match venue_order_from(&order.request, &coid) {
            Ok(v) => v,
            Err(e) => {
                return MirrorResult::Failed {
                    client_order_id: coid,
                    error: e,
                }
            }
        };
        let fail = |e: VenueError| MirrorResult::Failed {
            client_order_id: coid.clone(),
            error: e.to_string(),
        };
        match venue.place(&vo) {
            Ok(ack) => MirrorResult::Sent {
                client_order_id: coid.clone(),
                venue_id: ack.venue_id,
                status: ack.status,
            },
            // Unknown outcome: never resend blindly. Adopt the order if the venue has it,
            // else resend once with the same id (duplicates are rejected by the venue).
            Err(VenueError::Transport(_)) => match venue.get_by_client_id(&coid) {
                Ok(Some(st)) => MirrorResult::Sent {
                    client_order_id: coid.clone(),
                    venue_id: st.venue_id,
                    status: st.status,
                },
                Ok(None) => match venue.place(&vo) {
                    Ok(ack) => MirrorResult::Sent {
                        client_order_id: coid.clone(),
                        venue_id: ack.venue_id,
                        status: ack.status,
                    },
                    Err(e) => fail(e),
                },
                Err(e) => fail(e),
            },
            Err(e) => fail(e),
        }
    }
}
