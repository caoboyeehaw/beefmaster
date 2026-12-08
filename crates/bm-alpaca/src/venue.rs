//! The broker seam (`docs/BROKERS.md` §5.2): one broker's wire protocol, no policy.
//! Risk, journal and gates live above this trait; a venue only translates.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueLeg {
    /// Ticker or OCC option symbol.
    pub symbol: String,
    /// "buy" | "sell".
    pub side: String,
    pub ratio_qty: u32,
}

/// An order in venue terms. Single-leg when `legs` is empty, else a multi-leg package.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueOrder {
    pub client_order_id: String,
    /// Set for single-leg orders.
    pub symbol: Option<String>,
    /// "buy" | "sell" for single-leg orders.
    pub side: Option<String>,
    pub qty: u32,
    /// "market" | "limit".
    pub order_type: String,
    pub limit_price: Option<f64>,
    pub legs: Vec<VenueLeg>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueAck {
    pub venue_id: String,
    pub client_order_id: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueOrderState {
    pub venue_id: String,
    pub client_order_id: String,
    pub symbol: String,
    /// Venue status, e.g. "new", "partially_filled", "filled", "canceled", "rejected".
    pub status: String,
    pub qty: f64,
    pub filled_qty: f64,
    pub filled_avg_price: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueFill {
    pub fill_id: String,
    pub venue_order_id: String,
    pub symbol: String,
    pub side: String,
    pub qty: f64,
    pub price: f64,
    pub at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenuePosition {
    pub symbol: String,
    /// Signed quantity.
    pub qty: f64,
    pub avg_entry_price: f64,
    pub market_value: f64,
    pub unrealized_pl: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VenueBalances {
    pub cash: f64,
    pub equity: f64,
    pub buying_power: f64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MarketClock {
    pub timestamp: String,
    pub is_open: bool,
    pub next_open: String,
    pub next_close: String,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum VenueError {
    /// The broker said no. Terminal for this order.
    #[error("rejected by broker: {0}")]
    Rejected(String),
    /// Back off; seconds to wait when the venue said so.
    #[error("rate limited (retry after {0:?}s)")]
    RateLimited(Option<u64>),
    /// Network or unknown outcome: on `place`, resolve with `get_by_client_id`.
    #[error("transport error: {0}")]
    Transport(String),
    /// Bad or missing credentials: stop everything and surface in the UI.
    #[error("auth error: {0}")]
    Auth(String),
}

pub trait Venue: Send + Sync {
    fn place(&self, o: &VenueOrder) -> Result<VenueAck, VenueError>;
    fn get_by_client_id(&self, coid: &str) -> Result<Option<VenueOrderState>, VenueError>;
    fn cancel(&self, venue_id: &str) -> Result<(), VenueError>;
    fn cancel_all(&self) -> Result<(), VenueError>;
    fn open_orders(&self) -> Result<Vec<VenueOrderState>, VenueError>;
    /// Fills after `cursor` (an activity id; "" = most recent page) and the new cursor.
    fn fills_since(&self, cursor: &str) -> Result<(Vec<VenueFill>, String), VenueError>;
    fn positions(&self) -> Result<Vec<VenuePosition>, VenueError>;
    fn balances(&self) -> Result<VenueBalances, VenueError>;
    fn clock(&self) -> Result<MarketClock, VenueError>;
}
