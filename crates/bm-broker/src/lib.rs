//! Paper broker: accounts, fills, positions, marks and an append-only SQLite journal.
//!
//! Paper only. There is no network code and no real-broker path in this crate.
//! Every order goes through `bm_risk::check` before any fill; all legs fill atomically
//! inside one SQLite transaction.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use bm_core::{
    Account, Instrument, JournalEntry, OptionQuote, Order, OrderRequest, OrderStatus, Position,
    Quote, Side, ACCOUNT_IDS, STARTING_CASH,
};
use bm_risk::{check, RiskContext, RiskLimits, OPTION_COMMISSION, OPTION_EXPIRY_GRACE_SECS};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Latest quotes. Stocks keyed by ticker, options by OCC symbol.
#[derive(Debug, Clone, Default)]
pub struct MarkSource {
    pub stock: HashMap<String, Quote>,
    pub options: HashMap<String, OptionQuote>,
}

impl MarkSource {
    /// Price used to revalue a position (and for risk sizing).
    fn mark_price(&self, inst: &Instrument) -> Option<f64> {
        let p = match inst {
            Instrument::Stock { symbol } => self.stock.get(symbol)?.price,
            Instrument::Option { symbol, .. } => {
                let q = self.options.get(symbol)?;
                if q.bid > 0.0 && q.ask > 0.0 {
                    (q.bid + q.ask) / 2.0
                } else if q.last > 0.0 {
                    q.last
                } else {
                    q.bid.max(q.ask)
                }
            }
        };
        (p.is_finite() && p > 0.0).then_some(p)
    }

    /// Fill price: buy at ask, sell at bid. Stock without a usable side falls back to
    /// price +/- 0.01%; options with a missing side fill at mid, then last.
    fn fill_price(&self, inst: &Instrument, side: Side) -> std::result::Result<f64, String> {
        let sym = inst.symbol();
        let price = match inst {
            Instrument::Stock { symbol } => {
                let q = self.stock.get(symbol).ok_or(format!("{sym}: no quote"))?;
                let side_px = match side {
                    Side::Buy => q.ask,
                    Side::Sell => q.bid,
                }
                .filter(|p| p.is_finite() && *p > 0.0);
                side_px.unwrap_or(match side {
                    Side::Buy => q.price * 1.0001,
                    Side::Sell => q.price * 0.9999,
                })
            }
            Instrument::Option { symbol, .. } => {
                let q = self.options.get(symbol).ok_or(format!("{sym}: no quote"))?;
                if q.bid > 0.0 && q.ask > 0.0 {
                    match side {
                        Side::Buy => q.ask,
                        Side::Sell => q.bid,
                    }
                } else if q.bid > 0.0 || q.ask > 0.0 {
                    (q.bid + q.ask) / 2.0
                } else {
                    q.last
                }
            }
        };
        if price.is_finite() && price > 0.0 {
            Ok(price)
        } else {
            Err(format!("{sym}: no usable price"))
        }
    }
}

pub struct PaperBroker {
    conn: Connection,
    /// Daily-loss threshold used by `mark`; refreshed from the limits on every `submit`.
    daily_loss_pct: f64,
    /// Fixed "now" in Unix seconds (replay, tests). `None` = wall clock.
    clock: Option<i64>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY, label TEXT NOT NULL, cash REAL NOT NULL, starting_cash REAL NOT NULL,
    day_start_equity REAL NOT NULL, realized REAL NOT NULL, equity REAL NOT NULL,
    halted INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS positions (
    account TEXT NOT NULL, symbol TEXT NOT NULL, instrument TEXT NOT NULL,
    qty REAL NOT NULL, avg_price REAL NOT NULL, mark REAL NOT NULL,
    PRIMARY KEY (account, symbol)
);
CREATE TABLE IF NOT EXISTS orders (
    seq INTEGER PRIMARY KEY, id TEXT NOT NULL, at_ms INTEGER NOT NULL,
    account TEXT NOT NULL, status TEXT NOT NULL, json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS journal (
    id INTEGER PRIMARY KEY AUTOINCREMENT, at_ms INTEGER NOT NULL, kind TEXT NOT NULL,
    account TEXT, summary TEXT NOT NULL, data TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

fn warn(what: &str, e: &Error) {
    eprintln!("bm-broker: {what} failed: {e}");
}

/// Label of a default pool (`ACCOUNT_IDS`): "Pool 1".."Pool 5", "Ensemble pool".
fn label(id: &str) -> String {
    match id.strip_prefix("agent-") {
        Some(n) => format!("Pool {n}"),
        None => "Ensemble pool".into(),
    }
}

/// Every pool id, oldest first.
fn account_ids(conn: &Connection) -> Result<Vec<String>> {
    let mut st = conn.prepare("SELECT id FROM accounts ORDER BY rowid")?;
    let ids = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    Ok(ids)
}

/// Starting cash allowed for a new pool.
pub const MIN_POOL_CASH: f64 = 1_000.0;
pub const MAX_POOL_CASH: f64 = 10_000_000.0;

impl PaperBroker {
    /// Open (or create) the database. A new database gets the default pools; older ones
    /// keep theirs, with the old per-agent labels renamed to pool labels.
    pub fn open(db_path: &Path) -> Result<Self> {
        let conn = Connection::open(db_path)?;
        conn.execute_batch(SCHEMA)?;
        seed_accounts(&conn)?;
        conn.execute_batch(
            "UPDATE accounts SET label = 'Pool ' || substr(label, 7) WHERE label GLOB 'Agent [0-9]*';
             UPDATE accounts SET label = 'Ensemble pool' WHERE label = 'Ensemble';",
        )?;
        Ok(Self {
            conn,
            daily_loss_pct: RiskLimits::default().max_daily_loss_pct,
            clock: None,
        })
    }

    /// Fix the broker's notion of "now" (Unix seconds) for replay and tests.
    pub fn set_clock(&mut self, now: Option<i64>) {
        self.clock = now;
    }

    fn now_ms(&self) -> i64 {
        match self.clock {
            Some(s) => s * 1000,
            None => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
        }
    }

    /// Every pool (paper account), oldest first.
    pub fn accounts(&self) -> Vec<Account> {
        match account_ids(&self.conn) {
            Ok(ids) => ids.iter().filter_map(|id| self.account(id)).collect(),
            Err(e) => {
                warn("accounts", &e);
                vec![]
            }
        }
    }

    /// A new pool of paper money: id `pool-N`, the given label and starting cash.
    pub fn create_pool(&mut self, label: &str, cash: f64) -> std::result::Result<Account, String> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 40 {
            return Err("pool name must be 1 to 40 characters".into());
        }
        if !(MIN_POOL_CASH..=MAX_POOL_CASH).contains(&cash) {
            return Err(format!(
                "starting cash must be between {MIN_POOL_CASH} and {MAX_POOL_CASH}"
            ));
        }
        let ids = account_ids(&self.conn).map_err(|e| e.to_string())?;
        let n = (1..)
            .find(|n| !ids.contains(&format!("pool-{n}")))
            .unwrap_or(1);
        let id = format!("pool-{n}");
        self.conn
            .execute(
                "INSERT INTO accounts(id,label,cash,starting_cash,day_start_equity,realized,equity,halted)
                 VALUES(?1,?2,?3,?3,?3,0,?3,0)",
                params![id, label, cash],
            )
            .map_err(|e| e.to_string())?;
        self.log(
            "system",
            Some(&id),
            &format!("pool created: {label} with ${cash:.0}"),
            Value::Null,
        );
        self.account(&id).ok_or_else(|| "pool not saved".into())
    }

    pub fn rename_pool(&mut self, id: &str, label: &str) -> std::result::Result<Account, String> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 40 {
            return Err("pool name must be 1 to 40 characters".into());
        }
        let n = self
            .conn
            .execute(
                "UPDATE accounts SET label=?2 WHERE id=?1",
                params![id, label],
            )
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err(format!("no pool `{id}`"));
        }
        self.account(id).ok_or_else(|| format!("no pool `{id}`"))
    }

    /// Delete a pool and its open positions (paper money). Its orders and journal stay as
    /// history. The last pool cannot be deleted.
    pub fn delete_pool(&mut self, id: &str) -> std::result::Result<(), String> {
        let ids = account_ids(&self.conn).map_err(|e| e.to_string())?;
        if !ids.iter().any(|x| x == id) {
            return Err(format!("no pool `{id}`"));
        }
        if ids.len() == 1 {
            return Err("cannot delete the last pool".into());
        }
        let label = self.account(id).map(|a| a.label).unwrap_or_default();
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM positions WHERE account=?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM accounts WHERE id=?1", params![id])
            .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        self.log(
            "system",
            Some(id),
            &format!("pool deleted: {label}"),
            Value::Null,
        );
        Ok(())
    }

    pub fn account(&self, id: &str) -> Option<Account> {
        match self.load_account(id) {
            Ok(a) => a.map(|mut a| {
                a.halted |= self.kill_switch();
                a
            }),
            Err(e) => {
                warn("account", &e);
                None
            }
        }
    }

    pub fn kill_switch(&self) -> bool {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key='kill_switch'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .ok()
            .flatten()
            .is_some_and(|v| v == "1")
    }

    pub fn set_kill_switch(&mut self, on: bool) {
        let at = self.now_ms();
        let res = (|| -> Result<()> {
            let tx = self.conn.transaction()?;
            tx.execute(
                "INSERT INTO settings(key,value) VALUES('kill_switch',?1)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                params![if on { "1" } else { "0" }],
            )?;
            let s = if on {
                "kill switch ON: all orders rejected"
            } else {
                "kill switch OFF"
            };
            insert_journal(&tx, at, "kill_switch", None, s, &json!({ "on": on }))?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = res {
            warn("set_kill_switch", &e);
        }
    }

    /// Risk-check, then fill every leg atomically. Always returns an `Order`
    /// (`Rejected` with reasons on failure); the row and a journal entry are persisted.
    pub fn submit(&mut self, req: OrderRequest, quotes: &MarkSource, limits: &RiskLimits) -> Order {
        self.daily_loss_pct = limits.max_daily_loss_pct;
        match self.try_submit(&req, quotes, limits) {
            Ok(o) => o,
            Err(e) => Order {
                id: String::new(),
                at_ms: self.now_ms(),
                request: req,
                status: OrderStatus::Rejected,
                reject_reasons: vec![format!("broker error: {e}")],
                fill_prices: vec![],
                net_cash: 0.0,
                commission: 0.0,
            },
        }
    }

    /// Dry run: the reasons `submit` would reject this order with (empty = it would fill).
    /// Writes nothing.
    pub fn check(
        &self,
        req: &OrderRequest,
        quotes: &MarkSource,
        limits: &RiskLimits,
    ) -> Vec<String> {
        match self.evaluate(req, quotes, limits, self.now_ms()) {
            Ok((_, _, reasons)) => reasons,
            Err(e) => vec![format!("broker error: {e}")],
        }
    }

    /// Account, per-leg fill prices and risk-engine reasons for an order.
    fn evaluate(
        &self,
        req: &OrderRequest,
        quotes: &MarkSource,
        limits: &RiskLimits,
        at_ms: i64,
    ) -> Result<(Option<Account>, Vec<f64>, Vec<String>)> {
        let kill = self.kill_switch();
        let acct = self.load_account(&req.account)?;

        // Fill prices per leg; quote prices for everything else we may need to size.
        let mut fills = Vec::new();
        let mut fill_errs = Vec::new();
        let mut marks: HashMap<String, f64> = HashMap::new();
        for leg in &req.legs {
            match quotes.fill_price(&leg.instrument, leg.side) {
                Ok(p) => {
                    marks.insert(leg.instrument.symbol().to_string(), p);
                    fills.push(p);
                }
                Err(e) => fill_errs.push(e),
            }
        }

        let reasons = match &acct {
            None => vec![format!("unknown account {}", req.account)],
            Some(a) if kill || fill_errs.is_empty() => {
                let ctx = RiskContext {
                    account: a,
                    marks: &marks,
                    kill_switch: kill,
                    now: at_ms / 1000,
                };
                check(req, &ctx, limits)
            }
            Some(_) => fill_errs,
        };
        Ok((acct, fills, reasons))
    }

    fn try_submit(
        &mut self,
        req: &OrderRequest,
        quotes: &MarkSource,
        limits: &RiskLimits,
    ) -> Result<Order> {
        let at_ms = self.now_ms();
        let (acct, fills, reasons) = self.evaluate(req, quotes, limits, at_ms)?;

        let mut order = Order {
            id: String::new(),
            at_ms,
            request: req.clone(),
            status: OrderStatus::Rejected,
            reject_reasons: reasons,
            fill_prices: vec![],
            net_cash: 0.0,
            commission: 0.0,
        };

        let mut filled_acct = None;
        if order.reject_reasons.is_empty() {
            let mut a = acct.expect("approved implies account exists");
            let mut net = 0.0;
            let mut commission = 0.0;
            for (leg, &px) in req.legs.iter().zip(&fills) {
                let signed = match leg.side {
                    Side::Buy => leg.qty,
                    Side::Sell => -leg.qty,
                };
                let mult = leg.instrument.multiplier();
                let fee = match leg.instrument {
                    Instrument::Option { .. } => OPTION_COMMISSION * leg.qty,
                    Instrument::Stock { .. } => 0.0,
                };
                let mark = quotes.mark_price(&leg.instrument).unwrap_or(px);
                a.realized += apply_fill(&mut a.positions, &leg.instrument, signed, px, mark) - fee;
                net += -signed * px * mult - fee;
                commission += fee;
            }
            a.cash += net;
            revalue(&mut a);
            if a.cash < -1e-6 {
                order
                    .reject_reasons
                    .push("broker: fill would leave negative cash".into());
            } else {
                order.status = OrderStatus::Filled;
                order.fill_prices = fills;
                order.net_cash = net;
                order.commission = commission;
                filled_acct = Some(a);
            }
        }

        let tx = self.conn.transaction()?;
        let seq: i64 = tx.query_row("SELECT COALESCE(MAX(seq),0)+1 FROM orders", [], |r| {
            r.get(0)
        })?;
        order.id = format!("ord-{seq}");
        let (kind, summary) = match (&filled_acct, order.reject_reasons.first()) {
            (Some(_), _) => ("order", format!("{} filled: {}", order.id, describe(req))),
            (None, reason) => (
                "reject",
                format!(
                    "{} rejected: {} ({})",
                    order.id,
                    describe(req),
                    reason.map_or("", String::as_str)
                ),
            ),
        };
        if let Some(a) = &filled_acct {
            save_account(&tx, a)?;
        }
        tx.execute(
            "INSERT INTO orders(seq,id,at_ms,account,status,json) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                seq,
                order.id,
                at_ms,
                req.account,
                if filled_acct.is_some() {
                    "filled"
                } else {
                    "rejected"
                },
                serde_json::to_string(&order)?
            ],
        )?;
        insert_journal(
            &tx,
            at_ms,
            kind,
            Some(&req.account),
            &summary,
            &serde_json::to_value(&order)?,
        )?;
        tx.commit()?;
        Ok(order)
    }

    /// Revalue positions, settle expired options at intrinsic, update equity, and halt any
    /// account whose equity fell below `day_start_equity * (1 - max_daily_loss_pct)`.
    pub fn mark(&mut self, quotes: &MarkSource) {
        if let Err(e) = self.try_mark(quotes) {
            warn("mark", &e);
        }
    }

    fn try_mark(&mut self, quotes: &MarkSource) -> Result<()> {
        let at_ms = self.now_ms();
        let now = at_ms / 1000;
        let pct = self.daily_loss_pct;
        let tx = self.conn.transaction()?;
        for id in account_ids(&tx)? {
            let Some(mut a) = load_account(&tx, &id)? else {
                continue;
            };
            for p in &mut a.positions {
                if let Some(m) = quotes.mark_price(&p.instrument) {
                    p.mark = m;
                }
            }
            let mut settled = Vec::new();
            a.positions.retain(|p| {
                let Instrument::Option {
                    underlying,
                    right,
                    strike,
                    expiry,
                    ..
                } = &p.instrument
                else {
                    return true;
                };
                if now < expiry + OPTION_EXPIRY_GRACE_SECS {
                    return true;
                }
                let Some(spot) = quotes
                    .stock
                    .get(underlying)
                    .map(|q| q.price)
                    .filter(|s| *s > 0.0)
                else {
                    return true; // no underlying price yet: settle on a later mark
                };
                let intrinsic = match right {
                    bm_core::OptionRight::Call => (spot - strike).max(0.0),
                    bm_core::OptionRight::Put => (strike - spot).max(0.0),
                };
                let mult = p.instrument.multiplier();
                a.cash += p.qty * intrinsic * mult;
                a.realized += (intrinsic - p.avg_price) * p.qty * mult;
                settled.push((p.instrument.symbol().to_string(), p.qty, intrinsic));
                false
            });
            for (sym, qty, intrinsic) in settled {
                insert_journal(
                    &tx,
                    at_ms,
                    "system",
                    Some(id.as_str()),
                    &format!("{sym} expired: settled {qty} at intrinsic {intrinsic:.2}"),
                    &json!({ "symbol": sym, "qty": qty, "intrinsic": intrinsic }),
                )?;
            }
            revalue(&mut a);
            if !a.halted && a.equity < a.day_start_equity * (1.0 - pct) {
                a.halted = true;
                insert_journal(
                    &tx,
                    at_ms,
                    "system",
                    Some(id.as_str()),
                    &format!(
                        "daily loss halt: equity {:.2} below {:.2}",
                        a.equity,
                        a.day_start_equity * (1.0 - pct)
                    ),
                    &json!({ "equity": a.equity, "day_start_equity": a.day_start_equity, "max_daily_loss_pct": pct }),
                )?;
            }
            save_account(&tx, &a)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// New trading day: reset `day_start_equity` to current equity and clear daily halts.
    pub fn roll_day(&mut self, now: i64) {
        let at_ms = self.now_ms();
        let res = (|| -> Result<()> {
            let tx = self.conn.transaction()?;
            tx.execute("UPDATE accounts SET day_start_equity=equity, halted=0", [])?;
            insert_journal(
                &tx,
                at_ms,
                "system",
                None,
                "new trading day",
                &json!({ "now": now }),
            )?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = res {
            warn("roll_day", &e);
        }
    }

    /// Newest first.
    pub fn orders(&self, account: Option<&str>, limit: usize) -> Vec<Order> {
        let res = (|| -> Result<Vec<Order>> {
            let mut st = self.conn.prepare(
                "SELECT json FROM orders WHERE (?1 IS NULL OR account=?1) ORDER BY seq DESC LIMIT ?2",
            )?;
            let rows = st.query_map(params![account, limit as i64], |r| r.get::<_, String>(0))?;
            rows.map(|j| Ok(serde_json::from_str(&j?)?)).collect()
        })();
        res.unwrap_or_else(|e| {
            warn("orders", &e);
            vec![]
        })
    }

    /// Newest first.
    pub fn journal(&self, limit: usize) -> Vec<JournalEntry> {
        let res = (|| -> Result<Vec<JournalEntry>> {
            let mut st = self.conn.prepare(
                "SELECT id,at_ms,kind,account,summary,data FROM journal ORDER BY id DESC LIMIT ?1",
            )?;
            let rows = st.query_map(params![limit as i64], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get::<_, String>(5)?,
                ))
            })?;
            rows.map(|row| {
                let (id, at_ms, kind, account, summary, data) = row?;
                Ok(JournalEntry {
                    id,
                    at_ms,
                    kind,
                    account,
                    summary,
                    data: serde_json::from_str(&data)?,
                })
            })
            .collect()
        })();
        res.unwrap_or_else(|e| {
            warn("journal", &e);
            vec![]
        })
    }

    /// Append a journal entry.
    pub fn log(&mut self, kind: &str, account: Option<&str>, summary: &str, data: Value) {
        if let Err(e) = insert_journal(&self.conn, self.now_ms(), kind, account, summary, &data) {
            warn("log", &e.into());
        }
    }

    /// Every pool back to its starting cash, no positions or orders. Pools themselves stay.
    /// The journal is kept; the kill switch is unchanged.
    pub fn reset(&mut self) {
        let at_ms = self.now_ms();
        let res = (|| -> Result<()> {
            let tx = self.conn.transaction()?;
            tx.execute_batch(
                "DELETE FROM positions; DELETE FROM orders;
                 UPDATE accounts SET cash=starting_cash, day_start_equity=starting_cash,
                   realized=0, equity=starting_cash, halted=0;",
            )?;
            seed_accounts(&tx)?;
            insert_journal(&tx, at_ms, "system", None, "accounts reset", &Value::Null)?;
            tx.commit()?;
            Ok(())
        })();
        if let Err(e) = res {
            warn("reset", &e);
        }
    }

    fn load_account(&self, id: &str) -> Result<Option<Account>> {
        load_account(&self.conn, id)
    }
}

/// The default pools, only into an empty database.
fn seed_accounts(conn: &Connection) -> Result<()> {
    if !account_ids(conn)?.is_empty() {
        return Ok(());
    }
    for id in ACCOUNT_IDS {
        conn.execute(
            "INSERT OR IGNORE INTO accounts(id,label,cash,starting_cash,day_start_equity,realized,equity,halted)
             VALUES(?1,?2,?3,?3,?3,0,?3,0)",
            params![id, label(id), STARTING_CASH],
        )?;
    }
    Ok(())
}

fn load_account(conn: &Connection, id: &str) -> Result<Option<Account>> {
    let row = conn
        .query_row(
            "SELECT label,cash,starting_cash,day_start_equity,realized,equity,halted FROM accounts WHERE id=?1",
            params![id],
            |r| {
                Ok(Account {
                    id: id.to_string(),
                    label: r.get(0)?,
                    cash: r.get(1)?,
                    starting_cash: r.get(2)?,
                    day_start_equity: r.get(3)?,
                    realized: r.get(4)?,
                    equity: r.get(5)?,
                    positions: vec![],
                    halted: r.get::<_, i64>(6)? != 0,
                })
            },
        )
        .optional()?;
    let Some(mut a) = row else { return Ok(None) };
    let mut st = conn.prepare(
        "SELECT instrument,qty,avg_price,mark FROM positions WHERE account=?1 ORDER BY symbol",
    )?;
    let rows = st.query_map(params![id], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, f64>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, f64>(3)?,
        ))
    })?;
    for row in rows {
        let (inst, qty, avg_price, mark) = row?;
        a.positions.push(Position {
            instrument: serde_json::from_str(&inst)?,
            qty,
            avg_price,
            mark,
            market_value: 0.0,
            unrealized: 0.0,
        });
    }
    revalue(&mut a);
    Ok(Some(a))
}

fn save_account(conn: &Connection, a: &Account) -> Result<()> {
    conn.execute(
        "UPDATE accounts SET cash=?2,day_start_equity=?3,realized=?4,equity=?5,halted=?6 WHERE id=?1",
        params![a.id, a.cash, a.day_start_equity, a.realized, a.equity, a.halted as i64],
    )?;
    conn.execute("DELETE FROM positions WHERE account=?1", params![a.id])?;
    for p in &a.positions {
        conn.execute(
            "INSERT INTO positions(account,symbol,instrument,qty,avg_price,mark) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                a.id,
                p.instrument.symbol(),
                serde_json::to_string(&p.instrument)?,
                p.qty,
                p.avg_price,
                p.mark
            ],
        )?;
    }
    Ok(())
}

fn insert_journal(
    conn: &Connection,
    at_ms: i64,
    kind: &str,
    account: Option<&str>,
    summary: &str,
    data: &Value,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO journal(at_ms,kind,account,summary,data) VALUES(?1,?2,?3,?4,?5)",
        params![at_ms, kind, account, summary, data.to_string()],
    )?;
    Ok(())
}

/// Recompute market value, unrealized P&L and equity from marks and cash.
fn revalue(a: &mut Account) {
    let mut mv = 0.0;
    for p in &mut a.positions {
        let m = p.instrument.multiplier();
        p.market_value = p.qty * p.mark * m;
        p.unrealized = (p.mark - p.avg_price) * p.qty * m;
        mv += p.market_value;
    }
    a.equity = a.cash + mv;
}

/// Apply a signed fill to the position list; returns realized P&L (before commission).
/// Handles adding, reducing, closing and flipping through zero.
fn apply_fill(
    positions: &mut Vec<Position>,
    inst: &Instrument,
    signed: f64,
    px: f64,
    mark: f64,
) -> f64 {
    let mult = inst.multiplier();
    let idx = positions
        .iter()
        .position(|p| p.instrument.symbol() == inst.symbol());
    let idx = idx.unwrap_or_else(|| {
        positions.push(Position {
            instrument: inst.clone(),
            qty: 0.0,
            avg_price: px,
            mark,
            market_value: 0.0,
            unrealized: 0.0,
        });
        positions.len() - 1
    });
    let p = &mut positions[idx];
    let mut realized = 0.0;
    let mut open = signed;
    if p.qty * signed < 0.0 {
        let closing = signed.abs().min(p.qty.abs());
        realized = closing * mult * (px - p.avg_price) * p.qty.signum();
        p.qty += closing * signed.signum();
        open = signed - closing * signed.signum();
    }
    if open.abs() > 1e-12 {
        if p.qty.abs() < 1e-12 {
            p.avg_price = px;
        } else {
            p.avg_price =
                (p.qty.abs() * p.avg_price + open.abs() * px) / (p.qty.abs() + open.abs());
        }
        p.qty += open;
    }
    p.mark = mark;
    if p.qty.abs() < 1e-12 {
        positions.remove(idx);
    }
    realized
}

fn describe(req: &OrderRequest) -> String {
    let legs: Vec<String> = req
        .legs
        .iter()
        .map(|l| {
            let side = if l.side == Side::Buy { "BUY" } else { "SELL" };
            format!("{side} {} {}", l.qty, l.instrument.symbol())
        })
        .collect();
    format!("{} [{}] {}", req.account, req.source, legs.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bm_core::{OptionRight, OrderLeg};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    const T0: i64 = 1_700_000_000;
    const EXP: i64 = T0 + 30 * 86_400;

    static N: AtomicU32 = AtomicU32::new(0);

    /// Temp db file removed on drop.
    struct TmpDb(PathBuf);
    impl TmpDb {
        fn new() -> Self {
            let n = N.fetch_add(1, Ordering::SeqCst);
            Self(std::env::temp_dir().join(format!("bm-broker-test-{}-{n}.db", std::process::id())))
        }
        fn open(&self) -> PaperBroker {
            let mut b = PaperBroker::open(&self.0).unwrap();
            b.set_clock(Some(T0));
            b
        }
    }
    impl Drop for TmpDb {
        fn drop(&mut self) {
            for ext in ["", "-wal", "-shm", "-journal"] {
                let _ = std::fs::remove_file(format!("{}{ext}", self.0.display()));
            }
        }
    }

    fn stock_inst(s: &str) -> Instrument {
        Instrument::Stock { symbol: s.into() }
    }
    fn put(strike: f64) -> Instrument {
        Instrument::Option {
            symbol: format!("SPY-P{strike}"),
            underlying: "SPY".into(),
            right: OptionRight::Put,
            strike,
            expiry: EXP,
        }
    }
    fn call(strike: f64) -> Instrument {
        Instrument::Option {
            symbol: format!("SPY-C{strike}"),
            underlying: "SPY".into(),
            right: OptionRight::Call,
            strike,
            expiry: EXP,
        }
    }
    fn quote(sym: &str, price: f64, bid: Option<f64>, ask: Option<f64>) -> Quote {
        Quote {
            symbol: sym.into(),
            name: sym.into(),
            price,
            bid,
            ask,
            prev_close: price,
            change_pct: 0.0,
            volume: 0.0,
            t: T0,
            market_state: "REGULAR".into(),
            market_cap: None,
        }
    }
    fn oq(strike: f64, bid: f64, ask: f64) -> OptionQuote {
        OptionQuote {
            symbol: format!("SPY-P{strike}"),
            underlying: "SPY".into(),
            right: OptionRight::Put,
            strike,
            expiry: EXP,
            bid,
            ask,
            last: (bid + ask) / 2.0,
            iv: 0.2,
            open_interest: 0.0,
            volume: 0.0,
        }
    }
    fn quotes(spy: f64) -> MarkSource {
        let mut m = MarkSource::default();
        m.stock.insert(
            "SPY".into(),
            quote("SPY", spy, Some(spy - 0.05), Some(spy + 0.05)),
        );
        for (k, b, a) in [(95.0, 0.9, 1.0), (100.0, 2.0, 2.1)] {
            m.options.insert(format!("SPY-P{k}"), oq(k, b, a));
        }
        // Marks are keyed by symbol; only bid/ask matter for the call.
        m.options.insert("SPY-C110".into(), oq(110.0, 0.5, 0.6));
        m
    }
    fn order(account: &str, legs: Vec<(Instrument, Side, f64)>) -> OrderRequest {
        OrderRequest {
            account: account.into(),
            legs: legs
                .into_iter()
                .map(|(instrument, side, qty)| OrderLeg {
                    instrument,
                    side,
                    qty,
                })
                .collect(),
            source: "test".into(),
            rationale: "t".into(),
        }
    }
    fn spread() -> OrderRequest {
        order(
            "agent-1",
            vec![(put(95.0), Side::Buy, 1.0), (put(100.0), Side::Sell, 1.0)],
        )
    }
    fn limits() -> RiskLimits {
        RiskLimits::default()
    }

    #[test]
    fn creates_six_accounts() {
        let db = TmpDb::new();
        let b = db.open();
        let accts = b.accounts();
        assert_eq!(accts.len(), 6);
        assert!(accts
            .iter()
            .all(|a| a.cash == STARTING_CASH && a.equity == STARTING_CASH));
        assert_eq!(b.account("ensemble").unwrap().label, "Ensemble pool");
        assert_eq!(b.account("agent-3").unwrap().label, "Pool 3");
        assert!(b.account("nope").is_none());
    }

    #[test]
    fn pools_can_be_created_renamed_and_deleted_and_survive_reopen_and_reset() {
        let db = TmpDb::new();
        let mut b = db.open();
        let p = b.create_pool("Growth pot", 25_000.0).unwrap();
        assert_eq!(
            (p.id.as_str(), p.label.as_str(), p.cash),
            ("pool-1", "Growth pot", 25_000.0)
        );
        assert!(b.create_pool("  ", 25_000.0).is_err());
        assert!(b.create_pool("Tiny", 10.0).is_err());
        assert_eq!(b.rename_pool("pool-1", "Growth").unwrap().label, "Growth");
        assert!(b.rename_pool("nope", "x").is_err());
        let ok = b.submit(
            order("pool-1", vec![(stock_inst("SPY"), Side::Buy, 2.0)]),
            &quotes(500.0),
            &limits(),
        );
        assert_eq!(ok.status, OrderStatus::Filled, "{:?}", ok.reject_reasons);
        assert_eq!(b.accounts().len(), 7);
        drop(b);
        let mut b = db.open();
        assert_eq!(b.accounts().last().unwrap().id, "pool-1");
        b.reset();
        let p = b.account("pool-1").unwrap();
        assert_eq!((p.cash, p.positions.len()), (25_000.0, 0));
        b.delete_pool("pool-1").unwrap();
        assert!(b.account("pool-1").is_none());
        assert_eq!(b.accounts().len(), 6);
        assert!(b.delete_pool("pool-1").is_err());
        for id in ["agent-1", "agent-2", "agent-3", "agent-4", "agent-5"] {
            b.delete_pool(id).unwrap();
        }
        assert_eq!(
            b.delete_pool("ensemble").unwrap_err(),
            "cannot delete the last pool"
        );
    }

    #[test]
    fn old_agent_labels_become_pool_labels() {
        let db = TmpDb::new();
        let b = db.open();
        b.conn
            .execute("UPDATE accounts SET label='Agent 2' WHERE id='agent-2'", [])
            .unwrap();
        b.conn
            .execute(
                "UPDATE accounts SET label='Ensemble' WHERE id='ensemble'",
                [],
            )
            .unwrap();
        drop(b);
        let b = db.open();
        assert_eq!(b.account("agent-2").unwrap().label, "Pool 2");
        assert_eq!(b.account("ensemble").unwrap().label, "Ensemble pool");
    }

    #[test]
    fn buy_then_sell_stock_round_trip() {
        let db = TmpDb::new();
        let mut b = db.open();
        let q = quotes(100.0);
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 10.0)]),
            &q,
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Filled, "{:?}", o.reject_reasons);
        assert_eq!(o.fill_prices, vec![100.05]);
        assert_eq!(o.commission, 0.0);
        let a = b.account("agent-1").unwrap();
        assert!((a.cash - (STARTING_CASH - 1000.5)).abs() < 1e-9);
        assert_eq!(a.positions.len(), 1);
        assert_eq!(a.positions[0].qty, 10.0);
        assert!((a.positions[0].avg_price - 100.05).abs() < 1e-9);

        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Sell, 10.0)]),
            &q,
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Filled);
        assert_eq!(o.fill_prices, vec![99.95]);
        let a = b.account("agent-1").unwrap();
        assert!(a.positions.is_empty());
        // Paid the spread: 10 * (99.95 - 100.05) = -1.00.
        assert!((a.realized + 1.0).abs() < 1e-9, "{}", a.realized);
        assert!((a.cash - (STARTING_CASH - 1.0)).abs() < 1e-9);
        assert!((a.equity - a.cash).abs() < 1e-9);
        assert_eq!(b.orders(Some("agent-1"), 10).len(), 2);
        assert_eq!(b.orders(Some("agent-2"), 10).len(), 0);
        assert_eq!(b.orders(None, 1)[0].id, "ord-2");
    }

    #[test]
    fn partial_sell_and_averaging() {
        let db = TmpDb::new();
        let mut b = db.open();
        let q = quotes(100.0);
        b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 10.0)]),
            &q,
            &limits(),
        );
        let q2 = quotes(110.0);
        b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 10.0)]),
            &q2,
            &limits(),
        );
        let p = &b.account("agent-1").unwrap().positions[0];
        assert_eq!(p.qty, 20.0);
        assert!((p.avg_price - (100.05 + 110.05) / 2.0).abs() < 1e-9);
        b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Sell, 5.0)]),
            &q2,
            &limits(),
        );
        let a = b.account("agent-1").unwrap();
        assert_eq!(a.positions[0].qty, 15.0);
        assert!((a.realized - 5.0 * (109.95 - 105.05)).abs() < 1e-9);
    }

    #[test]
    fn bull_put_spread_accepted() {
        let db = TmpDb::new();
        let mut b = db.open();
        let o = b.submit(spread(), &quotes(105.0), &limits());
        assert_eq!(o.status, OrderStatus::Filled, "{:?}", o.reject_reasons);
        assert_eq!(o.fill_prices, vec![1.0, 2.0]);
        assert!((o.commission - 1.3).abs() < 1e-9);
        // +200 - 100 - 1.30
        assert!((o.net_cash - 98.7).abs() < 1e-9);
        let a = b.account("agent-1").unwrap();
        assert!((a.cash - (STARTING_CASH + 98.7)).abs() < 1e-9);
        let qty: HashMap<_, _> = a
            .positions
            .iter()
            .map(|p| (p.instrument.symbol().to_string(), p.qty))
            .collect();
        assert_eq!(qty["SPY-P95"], 1.0);
        assert_eq!(qty["SPY-P100"], -1.0);
        assert!((a.realized + 1.3).abs() < 1e-9);
        let j = b.journal(10);
        assert_eq!(j[0].kind, "order");
        assert_eq!(j[0].account.as_deref(), Some("agent-1"));
    }

    #[test]
    fn naked_call_rejected() {
        let db = TmpDb::new();
        let mut b = db.open();
        let req = order("agent-1", vec![(call(110.0), Side::Sell, 1.0)]);
        let o = b.submit(req, &quotes(105.0), &limits());
        assert_eq!(o.status, OrderStatus::Rejected);
        assert!(o.reject_reasons.iter().any(|r| r.contains("naked")));
        assert!(o.fill_prices.is_empty());
        let a = b.account("agent-1").unwrap();
        assert_eq!(a.cash, STARTING_CASH);
        assert!(a.positions.is_empty());
        assert_eq!(b.journal(1)[0].kind, "reject");
        assert_eq!(b.orders(None, 1)[0].status, OrderStatus::Rejected);
    }

    #[test]
    fn check_is_a_dry_run() {
        let db = TmpDb::new();
        let b = db.open();
        let naked = order("agent-1", vec![(call(110.0), Side::Sell, 1.0)]);
        assert!(b
            .check(&naked, &quotes(105.0), &limits())
            .iter()
            .any(|r| r.contains("naked")));
        let ok = order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 1.0)]);
        assert!(b.check(&ok, &quotes(105.0), &limits()).is_empty());
        assert!(b.orders(None, 10).is_empty());
        assert_eq!(b.account("agent-1").unwrap().cash, STARTING_CASH);
    }

    #[test]
    fn short_stock_rejected() {
        let db = TmpDb::new();
        let mut b = db.open();
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Sell, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Rejected);
        assert!(o.reject_reasons.iter().any(|r| r.contains("short stock")));
    }

    #[test]
    fn oversize_rejected() {
        let db = TmpDb::new();
        let mut b = db.open();
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 1000.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Rejected);
        assert!(o.reject_reasons.iter().any(|r| r.contains("max position")));
        assert!(o
            .reject_reasons
            .iter()
            .any(|r| r.contains("order notional")));
        assert_eq!(b.account("agent-1").unwrap().cash, STARTING_CASH);
    }

    #[test]
    fn missing_quote_and_unknown_account_rejected() {
        let db = TmpDb::new();
        let mut b = db.open();
        let o = b.submit(
            order("agent-1", vec![(stock_inst("ZZZ"), Side::Buy, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert!(o.reject_reasons[0].contains("no quote"));
        let o = b.submit(
            order("ghost", vec![(stock_inst("SPY"), Side::Buy, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert!(o.reject_reasons[0].contains("unknown account"));
        assert_eq!(b.orders(None, 10).len(), 2);
    }

    #[test]
    fn fill_fallbacks() {
        let mut m = MarkSource::default();
        m.stock.insert("X".into(), quote("X", 100.0, None, None));
        let x = stock_inst("X");
        assert!((m.fill_price(&x, Side::Buy).unwrap() - 100.01).abs() < 1e-9);
        assert!((m.fill_price(&x, Side::Sell).unwrap() - 99.99).abs() < 1e-9);
        m.options.insert("SPY-P95".into(), oq(95.0, 0.0, 1.0));
        assert_eq!(m.fill_price(&put(95.0), Side::Buy).unwrap(), 0.5);
        assert_eq!(m.fill_price(&put(95.0), Side::Sell).unwrap(), 0.5);
        let mut dead = oq(95.0, 0.0, 0.0);
        dead.last = 0.0;
        m.options.insert("SPY-P95".into(), dead);
        assert!(m.fill_price(&put(95.0), Side::Buy).is_err());
    }

    #[test]
    fn mark_updates_equity_and_halts_on_daily_loss() {
        let db = TmpDb::new();
        let mut b = db.open();
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 40.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Filled, "{:?}", o.reject_reasons);
        // Small dip: equity updates, no halt.
        b.mark(&quotes(99.0));
        let a = b.account("agent-1").unwrap();
        assert!(!a.halted);
        assert!((a.equity - (a.cash + 40.0 * 99.0)).abs() < 1e-9);
        assert!((a.positions[0].unrealized - 40.0 * (99.0 - 100.05)).abs() < 1e-9);
        // Crash: -2.4% of 100k > 2%.
        b.mark(&quotes(40.0));
        let a = b.account("agent-1").unwrap();
        assert!(a.halted);
        assert!(!b.account("agent-2").unwrap().halted);
        assert!(b
            .journal(5)
            .iter()
            .any(|j| j.kind == "system" && j.summary.contains("daily loss halt")));
        // Halted: opens rejected, closes allowed.
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 1.0)]),
            &quotes(40.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Rejected);
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Sell, 40.0)]),
            &quotes(40.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Filled, "{:?}", o.reject_reasons);
        // New day clears the halt and resets the baseline.
        b.roll_day(T0 + 86_400);
        let a = b.account("agent-1").unwrap();
        assert!(!a.halted);
        assert_eq!(a.day_start_equity, a.equity);
    }

    #[test]
    fn halt_is_journaled_once() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 40.0)]),
            &quotes(100.0),
            &limits(),
        );
        b.mark(&quotes(40.0));
        b.mark(&quotes(40.0));
        let n = b
            .journal(50)
            .iter()
            .filter(|j| j.summary.contains("daily loss halt"))
            .count();
        assert_eq!(n, 1);
    }

    #[test]
    fn kill_switch_blocks_orders_and_persists() {
        let db = TmpDb::new();
        let mut b = db.open();
        assert!(!b.kill_switch());
        b.set_kill_switch(true);
        assert!(b.kill_switch());
        assert!(b.accounts().iter().all(|a| a.halted));
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Rejected);
        assert!(o.reject_reasons[0].contains("kill switch"));
        assert!(b.journal(10).iter().any(|j| j.kind == "kill_switch"));
        drop(b);
        let mut b = db.open();
        assert!(b.kill_switch());
        b.set_kill_switch(false);
        assert!(!b.kill_switch());
        let o = b.submit(
            order("agent-1", vec![(stock_inst("SPY"), Side::Buy, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert_eq!(o.status, OrderStatus::Filled);
    }

    #[test]
    fn kill_switch_wins_over_missing_quote() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.set_kill_switch(true);
        let o = b.submit(
            order("agent-1", vec![(stock_inst("ZZZ"), Side::Buy, 1.0)]),
            &quotes(100.0),
            &limits(),
        );
        assert!(o.reject_reasons[0].contains("kill switch"));
    }

    #[test]
    fn expired_spread_settles_at_intrinsic() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.submit(spread(), &quotes(105.0), &limits());
        let cash0 = b.account("agent-1").unwrap().cash;
        // Not yet expired: nothing happens.
        b.set_clock(Some(EXP));
        b.mark(&quotes(97.0));
        assert_eq!(b.account("agent-1").unwrap().positions.len(), 2);
        // Past expiry with SPY at 97: short 100 put worth 3 -> pay 300; long 95 put worthless.
        b.set_clock(Some(EXP + OPTION_EXPIRY_GRACE_SECS));
        b.mark(&quotes(97.0));
        let a = b.account("agent-1").unwrap();
        assert!(a.positions.is_empty());
        assert!((a.cash - (cash0 - 300.0)).abs() < 1e-9);
        // Realized: entry credit 98.7 (net of fees) less 300 settlement, plus long leg's -100.
        // short: (3 - 2) * -1 * 100 = -100; long: (0 - 1) * 1 * 100 = -100; fees -1.3.
        assert!((a.realized - (-201.3)).abs() < 1e-9, "{}", a.realized);
        assert!((a.equity - a.cash).abs() < 1e-9);
        assert!(b.journal(10).iter().any(|j| j.summary.contains("expired")));
        // Expired contracts can no longer be traded.
        let o = b.submit(spread(), &quotes(97.0), &limits());
        assert!(o.reject_reasons.iter().any(|r| r.contains("expired")));
    }

    #[test]
    fn settlement_waits_for_underlying_quote() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.submit(spread(), &quotes(105.0), &limits());
        b.set_clock(Some(EXP + OPTION_EXPIRY_GRACE_SECS));
        b.mark(&MarkSource::default());
        assert_eq!(b.account("agent-1").unwrap().positions.len(), 2);
    }

    #[test]
    fn closing_spread_realizes_pnl() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.submit(spread(), &quotes(105.0), &limits());
        let close = order(
            "agent-1",
            vec![(put(95.0), Side::Sell, 1.0), (put(100.0), Side::Buy, 1.0)],
        );
        let o = b.submit(close, &quotes(105.0), &limits());
        assert_eq!(o.status, OrderStatus::Filled, "{:?}", o.reject_reasons);
        let a = b.account("agent-1").unwrap();
        assert!(a.positions.is_empty());
        // long: (0.9-1.0)*100 = -10; short: (2.0-2.1)*-1*... entry 2.0 exit 2.1 => -10; fees 2.6.
        assert!((a.realized - (-22.6)).abs() < 1e-9, "{}", a.realized);
    }

    #[test]
    fn reopen_keeps_state() {
        let db = TmpDb::new();
        {
            let mut b = db.open();
            b.submit(spread(), &quotes(105.0), &limits());
            b.submit(
                order("agent-2", vec![(stock_inst("SPY"), Side::Buy, 5.0)]),
                &quotes(105.0),
                &limits(),
            );
            b.log("agent", Some("agent-2"), "hello", json!({"x": 1}));
        }
        let b = db.open();
        let a1 = b.account("agent-1").unwrap();
        assert_eq!(a1.positions.len(), 2);
        assert!((a1.cash - (STARTING_CASH + 98.7)).abs() < 1e-9);
        assert_eq!(b.account("agent-2").unwrap().positions[0].qty, 5.0);
        assert_eq!(b.accounts().len(), 6);
        assert_eq!(b.orders(None, 10).len(), 2);
        let j = b.journal(10);
        assert_eq!(j[0].kind, "agent");
        assert_eq!(j[0].data["x"], 1);
    }

    #[test]
    fn reset_restores_accounts_and_keeps_journal() {
        let db = TmpDb::new();
        let mut b = db.open();
        b.submit(spread(), &quotes(105.0), &limits());
        let before = b.journal(100).len();
        b.reset();
        assert!(b
            .accounts()
            .iter()
            .all(|a| a.cash == STARTING_CASH && a.positions.is_empty() && a.realized == 0.0));
        assert!(b.orders(None, 10).is_empty());
        assert!(b.journal(100).len() > before);
    }

    #[test]
    fn flip_through_zero_for_options_realizes_and_reopens() {
        // Buy 1 put then sell 2 with a cover: exercised via apply_fill directly.
        let mut ps = vec![];
        let i = put(95.0);
        assert_eq!(apply_fill(&mut ps, &i, 1.0, 1.0, 1.0), 0.0);
        let r = apply_fill(&mut ps, &i, -3.0, 2.0, 2.0);
        assert!((r - 100.0).abs() < 1e-9);
        assert_eq!(ps[0].qty, -2.0);
        assert_eq!(ps[0].avg_price, 2.0);
        let r = apply_fill(&mut ps, &i, 2.0, 1.5, 1.5);
        assert!((r - 100.0).abs() < 1e-9);
        assert!(ps.is_empty());
    }
}
