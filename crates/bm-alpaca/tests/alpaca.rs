use std::sync::Mutex;

use bm_alpaca::alpaca::*;
use bm_alpaca::*;
use bm_core::{Instrument, OptionRight, Order, OrderLeg, OrderRequest, OrderStatus, Side};
use serde_json::json;

fn stock_req(qty: f64) -> OrderRequest {
    OrderRequest {
        account: "agent-1".into(),
        legs: vec![OrderLeg {
            instrument: Instrument::Stock {
                symbol: "SPY".into(),
            },
            side: Side::Buy,
            qty,
        }],
        source: "agent-1".into(),
        rationale: "test".into(),
    }
}

fn opt(symbol: &str, strike: f64) -> Instrument {
    Instrument::Option {
        symbol: symbol.into(),
        underlying: "SPY".into(),
        right: OptionRight::Put,
        strike,
        expiry: 1_797_552_000,
    }
}

fn filled(req: OrderRequest) -> Order {
    Order {
        id: "o1".into(),
        at_ms: 0,
        request: req,
        status: OrderStatus::Filled,
        reject_reasons: vec![],
        fill_prices: vec![600.0],
        net_cash: -600.0,
        commission: 0.0,
    }
}

#[test]
fn stock_order_body() {
    let vo = venue_order_from(&stock_req(3.0), "bm-agent-1-o1").unwrap();
    let b = order_body(&vo);
    assert_eq!(b["symbol"], "SPY");
    assert_eq!(b["side"], "buy");
    assert_eq!(b["qty"], "3");
    assert_eq!(b["type"], "market");
    assert_eq!(b["time_in_force"], "day");
    assert_eq!(b["client_order_id"], "bm-agent-1-o1");
    assert!(b.get("legs").is_none());
}

#[test]
fn mleg_order_body_reduces_ratios() {
    let req = OrderRequest {
        legs: vec![
            OrderLeg {
                instrument: opt("SPY261218P00580000", 580.0),
                side: Side::Sell,
                qty: 2.0,
            },
            OrderLeg {
                instrument: opt("SPY261218P00570000", 570.0),
                side: Side::Buy,
                qty: 2.0,
            },
        ],
        ..stock_req(1.0)
    };
    let b = order_body(&venue_order_from(&req, "c").unwrap());
    assert_eq!(b["order_class"], "mleg");
    assert_eq!(b["qty"], "2");
    assert_eq!(b["legs"][0]["symbol"], "SPY261218P00580000");
    assert_eq!(b["legs"][0]["side"], "sell");
    assert_eq!(b["legs"][1]["ratio_qty"], "1");
}

#[test]
fn rejects_fractional_empty_and_mixed() {
    assert!(venue_order_from(&stock_req(1.5), "c").is_err());
    assert!(venue_order_from(
        &OrderRequest {
            legs: vec![],
            ..stock_req(1.0)
        },
        "c"
    )
    .is_err());
    let mut mixed = stock_req(100.0);
    mixed.legs.push(OrderLeg {
        instrument: opt("SPY261218C00620000", 620.0),
        side: Side::Sell,
        qty: 1.0,
    });
    assert!(venue_order_from(&mixed, "c").is_err());
}

#[test]
fn parses_documented_shapes() {
    let order = json!({"id":"61e69015-8549-4bfd-b9c3-01e75843f47d","client_order_id":"bm-agent-1-o1",
        "symbol":"SPY","qty":"3","filled_qty":"3","filled_avg_price":"601.12","status":"filled",
        "side":"buy","type":"market","time_in_force":"day","order_class":""});
    let st = parse_order(&order);
    assert_eq!(st.status, "filled");
    assert_eq!(st.filled_qty, 3.0);
    assert_eq!(st.filled_avg_price, Some(601.12));
    assert_eq!(
        parse_ack(&order).venue_id,
        "61e69015-8549-4bfd-b9c3-01e75843f47d"
    );
    let new = json!({"id":"x","client_order_id":"c","symbol":"SPY","qty":"1","filled_qty":"0","filled_avg_price":null,"status":"new"});
    assert_eq!(parse_order(&new).filled_avg_price, None);

    let pos = parse_position(
        &json!({"symbol":"SPY","qty":"-2","avg_entry_price":"600.5","market_value":"-1203","unrealized_pl":"-2.0","side":"short"}),
    );
    assert_eq!(pos.qty, -2.0);
    assert_eq!(pos.avg_entry_price, 600.5);

    let bal = parse_balances(
        &json!({"cash":"100000","equity":"100000","buying_power":"200000","status":"ACTIVE"}),
    );
    assert_eq!(bal.equity, 100_000.0);
    assert_eq!(bal.status, "ACTIVE");

    let clock = parse_clock(
        &json!({"timestamp":"2026-12-08T15:59:00-05:00","is_open":true,
        "next_open":"2026-12-09T09:30:00-05:00","next_close":"2026-12-08T16:00:00-05:00"}),
    );
    assert!(clock.is_open);

    let fill = parse_fill(
        &json!({"id":"20261208::abc","activity_type":"FILL","transaction_time":"2026-12-08T15:00:00Z",
        "type":"fill","price":"601.12","qty":"3","side":"buy","symbol":"SPY","order_id":"61e6"}),
    );
    assert_eq!(fill.price, 601.12);
    assert_eq!(fill.venue_order_id, "61e6");
}

#[test]
fn error_status_mapping() {
    assert!(
        matches!(status_error(403, r#"{"code":40310000,"message":"forbidden"}"#, None), VenueError::Auth(m) if m == "forbidden")
    );
    assert!(matches!(status_error(401, "", None), VenueError::Auth(_)));
    assert!(
        matches!(status_error(422, r#"{"message":"qty must be > 0"}"#, None), VenueError::Rejected(m) if m.contains("qty"))
    );
    assert_eq!(
        status_error(429, "", Some(3)),
        VenueError::RateLimited(Some(3))
    );
    assert!(matches!(
        status_error(503, "down", None),
        VenueError::Transport(_)
    ));
}

#[test]
fn debug_redacts_secrets() {
    let a = AlpacaPaper::new("PKSECRETID".into(), "supersecret".into());
    let d = format!("{a:?}");
    assert!(!d.contains("PKSECRETID") && !d.contains("supersecret"));
    assert!(d.contains("paper-api.alpaca.markets"));
}

#[test]
fn source_has_no_live_host() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    for f in std::fs::read_dir(dir).unwrap() {
        let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
        for (i, _) in text.match_indices("api.alpaca.markets") {
            assert!(
                text[..i].ends_with("paper-"),
                "non-paper Alpaca host in source"
            );
        }
    }
}

/// Scripted fake venue for Mirror tests.
struct Fake {
    place: Mutex<Vec<Result<VenueAck, VenueError>>>,
    lookup: Option<VenueOrderState>,
    placed: Mutex<Vec<VenueOrder>>,
}

impl Fake {
    fn new(place: Vec<Result<VenueAck, VenueError>>, lookup: Option<VenueOrderState>) -> Self {
        Self {
            place: Mutex::new(place),
            lookup,
            placed: Mutex::new(vec![]),
        }
    }
}

fn ack(id: &str) -> VenueAck {
    VenueAck {
        venue_id: id.into(),
        client_order_id: "bm-agent-1-o1".into(),
        status: "accepted".into(),
    }
}

impl Venue for Fake {
    fn place(&self, o: &VenueOrder) -> Result<VenueAck, VenueError> {
        self.placed.lock().unwrap().push(o.clone());
        self.place.lock().unwrap().remove(0)
    }
    fn get_by_client_id(&self, _: &str) -> Result<Option<VenueOrderState>, VenueError> {
        Ok(self.lookup.clone())
    }
    fn cancel(&self, _: &str) -> Result<(), VenueError> {
        Ok(())
    }
    fn cancel_all(&self) -> Result<(), VenueError> {
        Ok(())
    }
    fn open_orders(&self) -> Result<Vec<VenueOrderState>, VenueError> {
        Ok(vec![])
    }
    fn fills_since(&self, c: &str) -> Result<(Vec<VenueFill>, String), VenueError> {
        Ok((vec![], c.into()))
    }
    fn positions(&self) -> Result<Vec<VenuePosition>, VenueError> {
        Ok(vec![])
    }
    fn balances(&self) -> Result<VenueBalances, VenueError> {
        Err(VenueError::Auth("fake".into()))
    }
    fn clock(&self) -> Result<MarketClock, VenueError> {
        Err(VenueError::Auth("fake".into()))
    }
}

#[test]
fn mirror_skips_without_keys_or_when_rejected() {
    let m = Mirror::new(None);
    assert!(!m.enabled());
    assert!(matches!(
        m.mirror(&filled(stock_req(1.0))),
        MirrorResult::Skipped { .. }
    ));
    let m = Mirror::new(Some(Box::new(Fake::new(vec![], None))));
    let mut o = filled(stock_req(1.0));
    o.status = OrderStatus::Rejected;
    assert!(matches!(m.mirror(&o), MirrorResult::Skipped { .. }));
}

#[test]
fn mirror_sends_with_client_order_id() {
    let m = Mirror::new(Some(Box::new(Fake::new(vec![Ok(ack("v1"))], None))));
    match m.mirror(&filled(stock_req(2.0))) {
        MirrorResult::Sent {
            client_order_id,
            venue_id,
            ..
        } => {
            assert_eq!(client_order_id, "bm-agent-1-o1");
            assert_eq!(venue_id, "v1");
        }
        r => panic!("{r:?}"),
    }
}

#[test]
fn mirror_transport_error_adopts_existing_order() {
    let existing = VenueOrderState {
        venue_id: "v9".into(),
        client_order_id: "bm-agent-1-o1".into(),
        symbol: "SPY".into(),
        status: "filled".into(),
        qty: 1.0,
        filled_qty: 1.0,
        filled_avg_price: Some(600.0),
    };
    let fake = Fake::new(
        vec![Err(VenueError::Transport("timeout".into()))],
        Some(existing),
    );
    let m = Mirror::new(Some(Box::new(fake)));
    assert!(
        matches!(m.mirror(&filled(stock_req(1.0))), MirrorResult::Sent { venue_id, .. } if venue_id == "v9")
    );
}

#[test]
fn mirror_transport_error_resends_same_id_once_when_not_found() {
    let fake = Fake::new(
        vec![Err(VenueError::Transport("reset".into())), Ok(ack("v2"))],
        None,
    );
    let m = Mirror::new(Some(Box::new(fake)));
    assert!(
        matches!(m.mirror(&filled(stock_req(1.0))), MirrorResult::Sent { venue_id, .. } if venue_id == "v2")
    );
}

#[test]
fn mirror_reports_broker_rejection() {
    let fake = Fake::new(
        vec![Err(VenueError::Rejected(
            "insufficient buying power".into(),
        ))],
        None,
    );
    let m = Mirror::new(Some(Box::new(fake)));
    assert!(
        matches!(m.mirror(&filled(stock_req(1.0))), MirrorResult::Failed { error, .. } if error.contains("buying power"))
    );
}

/// Reads account and clock from the paper host. Never places orders.
#[test]
#[ignore]
fn live_paper_account_and_clock() {
    let Some(a) = AlpacaPaper::from_env() else {
        eprintln!("APCA_API_KEY_ID / APCA_API_SECRET_KEY not set: skipping");
        return;
    };
    let bal = a.balances().expect("account");
    assert!(bal.equity > 0.0);
    a.clock().expect("clock");
}
