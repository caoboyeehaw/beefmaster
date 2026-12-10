//! Blends (`bm-blend` graphs, `<home>/blends.json`; old tree blends load as graphs) and pool mixes (`<home>/pool_mix.json`):
//! the share of a pool that a blend or a catalog strategy owns and trades. The rest of the
//! pool is the agents' share, which `execute` enforces on agent orders.

use crate::{market, now, AppService};
use bm_backtest::{
    BacktestRequest, BacktestResult, BarContext, Strategy, StrategyCategory, StrategyInfo,
};
use bm_blend::{Blend, BlendIssue, Inputs, Prog, Trace};
use bm_core::{Bar, Instrument, OrderLeg, OrderRequest, OrderStatus, Side};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Mutex;
use ts_rs::TS;

const BLENDS: &str = "blends.json";
const MIX: &str = "pool_mix.json";
/// Serializes read-modify-write of both files.
static LOCK: Mutex<()> = Mutex::new(());
/// Daily history for live checks: enough for a 200-day average plus a year.
const LIVE_DAYS: i64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SleeveKind {
    Blend,
    Strategy,
}

/// A share of a pool owned by a blend or a catalog stock strategy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sleeve {
    pub kind: SleeveKind,
    pub id: String,
    /// Percent of the pool's equity, 0..100.
    pub pct: f64,
    /// Shares this sleeve holds in the pool, by symbol (kept by rebalances).
    #[serde(default)]
    #[ts(type = "Record<string, number>")]
    pub held: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PoolMix {
    pub pool: String,
    pub sleeves: Vec<Sleeve>,
    /// 100 minus the sleeves: what the pool's agents may put at risk.
    pub agents_pct: f64,
}

/// A live check of a (possibly unsaved) blend: each symbol's trace on its latest bar, or
/// the graph's problems when it cannot run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct BlendCheck {
    pub traces: Vec<Trace>,
    pub issues: Vec<BlendIssue>,
}

type Mixes = BTreeMap<String, Vec<Sleeve>>;
/// Target weight per symbol; `None` = keep what the sleeve holds.
type Targets = Vec<(String, Option<f64>)>;

fn read<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

fn write<T: Serialize>(path: &Path, v: &T) -> Result<(), String> {
    let s = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, s).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

fn load_blends(home: &Path) -> Vec<Blend> {
    read(&home.join(BLENDS)).unwrap_or_else(bm_blend::templates)
}

fn load_mixes(home: &Path) -> Mixes {
    read(&home.join(MIX)).unwrap_or_default()
}

fn agents_pct(sleeves: &[Sleeve]) -> f64 {
    (100.0 - sleeves.iter().map(|s| s.pct).sum::<f64>()).max(0.0)
}

fn slug(name: &str, taken: &[Blend]) -> String {
    let base: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let base = if base.is_empty() {
        "blend".to_string()
    } else {
        base.chars().take(40).collect()
    };
    let mut id = base.clone();
    let mut n = 2;
    while taken.iter().any(|b| b.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Wraps a catalog strategy and records its stock weights at the last bar.
struct Recorder {
    inner: Box<dyn Strategy>,
    weights: HashMap<String, f64>,
}

impl Strategy for Recorder {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        self.inner.on_bar(ctx);
        self.weights = ctx
            .symbols()
            .iter()
            .map(|s| (s.clone(), ctx.weight(s)))
            .collect();
    }
}

impl AppService {
    /// Daily bars for `symbols` from `from` to `end`; a missing `required` symbol is an error.
    pub(crate) fn load_history(
        &self,
        symbols: &[String],
        required: &[String],
        from: i64,
        end: i64,
    ) -> Result<HashMap<String, Vec<Bar>>, String> {
        let mut data = HashMap::new();
        for s in symbols {
            if data.contains_key(s) {
                continue;
            }
            match self.yahoo.history(s, from, end, "1d") {
                Ok(b) if !b.is_empty() => {
                    data.insert(s.clone(), b);
                }
                Ok(_) | Err(_) if !required.contains(s) => {}
                Ok(_) => return Err(format!("no history for {s}")),
                Err(e) => return Err(format!("history for {s}: {e}")),
            }
        }
        Ok(data)
    }

    pub fn blends(&self) -> Vec<Blend> {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        load_blends(&self.home)
    }

    pub(crate) fn blend(&self, id: &str) -> Result<Blend, String> {
        self.blends()
            .into_iter()
            .find(|b| b.id == id)
            .ok_or_else(|| format!("no blend `{id}`"))
    }

    /// Create (empty id) or replace a blend.
    pub fn save_blend(&self, mut b: Blend) -> Result<Blend, String> {
        b.validate()?;
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = load_blends(&self.home);
        b.updated = now();
        match all.iter().position(|x| x.id == b.id && !b.id.is_empty()) {
            Some(i) => all[i] = b.clone(),
            None => {
                b.id = slug(&b.name, &all);
                all.push(b.clone());
            }
        }
        write(&self.home.join(BLENDS), &all)?;
        Ok(b)
    }

    /// Delete a blend nobody follows and no pool mixes.
    pub fn delete_blend(&self, id: &str) -> Result<Value, String> {
        let followers: Vec<String> = self
            .agents()
            .into_iter()
            .filter(|a| a.blend == id)
            .map(|a| a.name)
            .collect();
        if !followers.is_empty() {
            return Err(format!(
                "{} follow{} this blend; give them another first",
                followers.join(", "),
                if followers.len() == 1 { "s" } else { "" }
            ));
        }
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let pools: Vec<String> = load_mixes(&self.home)
            .into_iter()
            .filter(|(_, s)| s.iter().any(|x| x.kind == SleeveKind::Blend && x.id == id))
            .map(|(p, _)| p)
            .collect();
        if !pools.is_empty() {
            return Err(format!(
                "pool mix of {} uses this blend; remove it there first",
                pools.join(", ")
            ));
        }
        let mut all = load_blends(&self.home);
        let n = all.len();
        all.retain(|b| b.id != id);
        if all.len() == n {
            return Err(format!("no blend `{id}`"));
        }
        write(&self.home.join(BLENDS), &all)?;
        Ok(json!({ "deleted": id }))
    }

    /// Run the graph on each symbol's latest daily bars. `focus` (default: the first symbol)
    /// gets every port's value and sparkline; a graph that cannot run returns its issues.
    pub fn blend_eval(&self, mut b: Blend, focus: Option<String>) -> Result<BlendCheck, String> {
        b.validate_head()?;
        let issues = b.graph.issues();
        if !issues.is_empty() {
            return Ok(BlendCheck {
                traces: Vec::new(),
                issues,
            });
        }
        let focus = focus
            .map(|s| s.trim().to_uppercase())
            .filter(|s| b.symbols.contains(s))
            .unwrap_or_else(|| b.symbols[0].clone());
        Ok(BlendCheck {
            traces: self.live_traces(&b, Some(&focus))?,
            issues,
        })
    }

    /// Traces of every symbol of a sound blend on its latest bars.
    fn live_traces(&self, b: &Blend, focus: Option<&str>) -> Result<Vec<Trace>, String> {
        let prog = Prog::compile(&b.graph)?;
        let end = now();
        let mut syms = b.symbols.clone();
        if b.uses_vix() {
            syms.push("^VIX".into());
        }
        let data = self.load_history(&syms, &b.symbols, end - LIVE_DAYS * 86_400, end)?;
        Ok(live_traces(b, &prog, &data, focus))
    }

    /// Backtest a (possibly unsaved) blend with the engine's costs and benchmark.
    pub fn backtest_blend(
        &self,
        mut b: Blend,
        req: BacktestRequest,
    ) -> Result<BacktestResult, String> {
        b.validate()?;
        let end = req.end.unwrap_or_else(now);
        let start = req.start.unwrap_or(end - 10 * 365 * 86_400);
        let bench = req.benchmark.clone().unwrap_or_else(|| "SPY".into());
        let mut syms = b.symbols.clone();
        if b.uses_vix() {
            syms.push("^VIX".into());
        }
        syms.push(bench);
        let data = self.load_history(&syms, &b.symbols, start - 400 * 86_400, end)?;
        let mut req = req;
        req.start = Some(start);
        req.end = Some(end);
        bm_blend::backtest(&b, &req, &data)
    }

    /// `{agent id: brief}` for agents that follow a blend: the tree and today's walk.
    pub(crate) fn blend_briefs(&self) -> Value {
        let blends = self.blends();
        let mut out = serde_json::Map::new();
        let mut cache: HashMap<String, String> = HashMap::new();
        for a in self.agents() {
            let Some(b) = blends.iter().find(|b| b.id == a.blend) else {
                continue;
            };
            let brief = cache.entry(b.id.clone()).or_insert_with(|| {
                let mut text = bm_blend::render(b);
                match self.live_traces(b, None) {
                    Ok(traces) => text.push_str(&bm_blend::today(&traces)),
                    Err(e) => text.push_str(&format!(
                        "TODAY: could not evaluate ({e})
"
                    )),
                }
                text
            });
            out.insert(a.id, Value::String(brief.clone()));
        }
        Value::Object(out)
    }

    pub fn pool_mixes(&self) -> Vec<PoolMix> {
        let mixes = {
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            load_mixes(&self.home)
        };
        self.broker()
            .accounts()
            .into_iter()
            .map(|a| {
                let sleeves = mixes.get(&a.id).cloned().unwrap_or_default();
                PoolMix {
                    agents_pct: agents_pct(&sleeves),
                    pool: a.id,
                    sleeves,
                }
            })
            .collect()
    }

    /// Set a pool's sleeves; holdings of sleeves that stay are kept.
    pub fn set_pool_mix(&self, pool: &str, sleeves: Vec<Sleeve>) -> Result<PoolMix, String> {
        self.pool_exists(pool)?;
        let blends = self.blends();
        let catalog = bm_backtest::catalog();
        let mut seen = Vec::new();
        for s in &sleeves {
            if !s.pct.is_finite() || s.pct <= 0.0 || s.pct > 100.0 {
                return Err("each share is more than 0% and at most 100%".into());
            }
            match s.kind {
                SleeveKind::Blend if !blends.iter().any(|b| b.id == s.id) => {
                    return Err(format!("no blend `{}`", s.id))
                }
                SleeveKind::Strategy => match catalog.iter().find(|c| c.id == s.id) {
                    None => return Err(format!("no strategy `{}`", s.id)),
                    Some(c) if c.category == StrategyCategory::Options => {
                        return Err(format!(
                            "`{}` trades options; pool shares hold stock strategies and blends",
                            c.name
                        ))
                    }
                    _ => {}
                },
                _ => {}
            }
            if seen.contains(&(s.kind, &s.id)) {
                return Err(format!("`{}` is in the mix twice", s.id));
            }
            seen.push((s.kind, &s.id));
        }
        let total: f64 = sleeves.iter().map(|s| s.pct).sum();
        if total > 100.0 + 1e-9 {
            return Err(format!("shares add up to {total:.0}%; at most 100%"));
        }
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut mixes = load_mixes(&self.home);
        let old = mixes.remove(pool).unwrap_or_default();
        let sleeves: Vec<Sleeve> = sleeves
            .into_iter()
            .map(|mut s| {
                s.held = old
                    .iter()
                    .find(|o| o.kind == s.kind && o.id == s.id)
                    .map(|o| o.held.clone())
                    .unwrap_or_default();
                s
            })
            .collect();
        if !sleeves.is_empty() {
            mixes.insert(pool.to_string(), sleeves.clone());
        }
        write(&self.home.join(MIX), &mixes)?;
        Ok(PoolMix {
            pool: pool.into(),
            agents_pct: agents_pct(&sleeves),
            sleeves,
        })
    }

    /// Drop a deleted pool's mix (its holdings left with the pool).
    pub(crate) fn forget_pool_mix(&self, pool: &str) {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut mixes = load_mixes(&self.home);
        if mixes.remove(pool).is_some() {
            let _ = write(&self.home.join(MIX), &mixes);
        }
    }

    /// Target stock weights of one sleeve (`None` per symbol = keep what it holds).
    fn sleeve_targets(&self, s: &Sleeve) -> Result<(String, Targets), String> {
        match s.kind {
            SleeveKind::Blend => {
                let mut b = self.blend(&s.id)?;
                b.validate()?;
                let traces = self.live_traces(&b, None)?;
                Ok((
                    b.name,
                    traces.into_iter().map(|t| (t.symbol, t.target)).collect(),
                ))
            }
            SleeveKind::Strategy => {
                let (info, inner) =
                    bm_backtest::strategy(&s.id, &HashMap::new()).map_err(|e| e.to_string())?;
                let end = now();
                let start = end - 2 * 365 * 86_400;
                let mut syms = info.required_symbols.clone();
                syms.extend(info.optional_symbols.iter().cloned());
                syms.push("SPY".into());
                let data =
                    self.load_history(&syms, &info.required_symbols, start - 400 * 86_400, end)?;
                let mut rec = Recorder {
                    inner,
                    weights: HashMap::new(),
                };
                let req = BacktestRequest {
                    strategy: s.id.clone(),
                    start: Some(start),
                    end: Some(end),
                    ..Default::default()
                };
                bm_backtest::run_strategy(&req, &mut rec, &info.required_symbols, &data)
                    .map_err(|e| e.to_string())?;
                Ok((
                    info.name,
                    info.required_symbols
                        .iter()
                        .map(|sym| {
                            (
                                sym.clone(),
                                Some(rec.weights.get(sym).copied().unwrap_or(0.0)),
                            )
                        })
                        .collect(),
                ))
            }
        }
    }

    /// Trade each sleeve of a pool to its targets, sized on its share of the pool's equity.
    /// Every order goes through the paper broker and its risk checks.
    pub fn rebalance_pool(&self, pool: &str) -> Result<Value, String> {
        self.mark_all();
        let acct = self
            .broker()
            .accounts()
            .into_iter()
            .find(|a| a.id == pool)
            .ok_or_else(|| format!("no pool `{pool}`"))?;
        let sleeves = self
            .pool_mixes()
            .into_iter()
            .find(|m| m.pool == pool)
            .map(|m| m.sleeves)
            .unwrap_or_default();
        if sleeves.is_empty() {
            return Err("this pool has no blends or strategies in its mix".into());
        }
        let risk = self.action_limits().risk;
        // Shares this rebalance already bought or sold, so later sleeves see them.
        let mut traded: HashMap<String, f64> = HashMap::new();
        let mut orders = Vec::new();
        let mut notes = Vec::new();
        let mut updated = sleeves.clone();
        for (k, s) in sleeves.iter().enumerate() {
            let (name, targets) = match self.sleeve_targets(s) {
                Ok(t) => t,
                Err(e) => {
                    notes.push(format!("{}: {e}", s.id));
                    continue;
                }
            };
            let budget = acct.equity * s.pct / 100.0;
            let syms: Vec<Instrument> = targets
                .iter()
                .map(|(sym, _)| Instrument::Stock {
                    symbol: sym.clone(),
                })
                .collect();
            let marks = market::mark_source(&self.yahoo, syms.iter());
            for (sym, w) in targets {
                let Some(w) = w else {
                    notes.push(format!("{name}: {sym} hold"));
                    continue;
                };
                let Some(px) = marks.stock.get(&sym).map(|q| q.price).filter(|p| *p > 0.0) else {
                    notes.push(format!("{name}: no quote for {sym}"));
                    continue;
                };
                let have = updated[k].held.get(&sym).copied().unwrap_or(0.0);
                let in_pool = acct
                    .positions
                    .iter()
                    .find(
                        |p| matches!(&p.instrument, Instrument::Stock { symbol } if *symbol == sym),
                    )
                    .map_or(0.0, |p| p.qty)
                    + traded.get(&sym).copied().unwrap_or(0.0);
                let want = (w * budget / px).floor();
                let delta = want - have;
                let (side, mut qty) = if delta > 0.0 {
                    (Side::Buy, delta)
                } else {
                    (Side::Sell, (-delta).min(have).min(in_pool.max(0.0)))
                };
                if side == Side::Buy {
                    // Stay inside the Action limiter's risk limits (2% margin for the spread),
                    // so the order fills; later rebalances add the rest if the limits allow.
                    let pos_room = risk.max_position_pct * acct.equity - in_pool.max(0.0) * px;
                    let room = pos_room.min(risk.max_order_notional_pct * acct.equity) * 0.98;
                    let fit = (room / px).floor().max(0.0);
                    if fit < qty {
                        notes.push(format!(
                            "{name}: {sym} capped at {fit} of {qty} shares by the Action limiter (max position {:.0}%, max order {:.0}% of the pool)",
                            risk.max_position_pct * 100.0,
                            risk.max_order_notional_pct * 100.0
                        ));
                        qty = fit;
                    }
                }
                if qty < 1.0 {
                    if delta.abs() < 1.0 {
                        notes.push(format!("{name}: {sym} at target ({have} shares)"));
                    }
                    continue;
                }
                let req = OrderRequest {
                    account: pool.into(),
                    legs: vec![OrderLeg {
                        instrument: Instrument::Stock { symbol: sym.clone() },
                        side,
                        qty,
                    }],
                    source: format!(
                        "{}:{}",
                        if s.kind == SleeveKind::Blend { "blend" } else { "strategy" },
                        s.id
                    ),
                    rationale: format!(
                        "Pool mix: {name} owns {:.0}% of {}; target {:.1}% of that share = {want} shares of {sym}",
                        s.pct,
                        acct.label,
                        w * 100.0
                    ),
                };
                let o = self.submit(req);
                if o.status == OrderStatus::Filled {
                    let signed = if side == Side::Buy { qty } else { -qty };
                    *traded.entry(sym.clone()).or_insert(0.0) += signed;
                    let h = updated[k].held.entry(sym.clone()).or_insert(0.0);
                    *h += signed;
                    if *h <= 0.0 {
                        updated[k].held.remove(&sym);
                    }
                }
                orders.push(o);
            }
        }
        {
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut mixes = load_mixes(&self.home);
            if let Some(cur) = mixes.get_mut(pool) {
                for c in cur.iter_mut() {
                    if let Some(u) = updated.iter().find(|u| u.kind == c.kind && u.id == c.id) {
                        c.held = u.held.clone();
                    }
                }
            }
            write(&self.home.join(MIX), &mixes)?;
        }
        let filled = orders
            .iter()
            .filter(|o| o.status == OrderStatus::Filled)
            .count();
        let summary = format!(
            "pool mix rebalance: {} orders, {filled} filled, {} rejected",
            orders.len(),
            orders.len() - filled
        );
        self.broker()
            .log("mix", Some(pool), &summary, json!({ "notes": notes }));
        Ok(json!({ "orders": orders, "notes": notes }))
    }

    /// Why an agent order must be held: it would push the agents past their share of the
    /// pool, or sell shares a blend or strategy owns.
    pub(crate) fn mix_hold(&self, p: &OrderRequest) -> Option<String> {
        let sleeves = {
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            load_mixes(&self.home).remove(&p.account)?
        };
        let share = agents_pct(&sleeves);
        let acct = self
            .broker()
            .accounts()
            .into_iter()
            .find(|a| a.id == p.account)?;
        if share <= 0.0 {
            return Some(format!(
                "{} is fully owned by its mix; agents have 0%",
                acct.label
            ));
        }
        let owned = |sym: &str| -> f64 { sleeves.iter().filter_map(|s| s.held.get(sym)).sum() };
        let mut agent_value = 0.0;
        for pos in &acct.positions {
            let sleeve_qty = match &pos.instrument {
                Instrument::Stock { symbol } => owned(symbol).min(pos.qty.max(0.0)),
                Instrument::Option { .. } => 0.0,
            };
            agent_value +=
                (pos.qty - sleeve_qty).abs() * (pos.market_value / pos.qty.max(1e-9)).abs();
        }
        let marks = market::mark_source(&self.yahoo, p.legs.iter().map(|l| &l.instrument));
        let mut buy = 0.0;
        for l in &p.legs {
            if let Instrument::Stock { symbol } = &l.instrument {
                if l.side == Side::Buy {
                    buy += l.qty * marks.stock.get(symbol).map_or(0.0, |q| q.price);
                } else {
                    let pos = acct
                        .positions
                        .iter()
                        .find(|x| matches!(&x.instrument, Instrument::Stock { symbol: s } if s == symbol))
                        .map_or(0.0, |x| x.qty);
                    let free = pos - owned(symbol);
                    if l.qty > free + 1e-9 {
                        return Some(format!(
                            "sells {} {symbol} but only {free} are the agents'; the rest belong to the pool mix",
                            l.qty
                        ));
                    }
                }
            }
        }
        let cap = acct.equity * share / 100.0;
        (buy > 0.0 && agent_value + buy > cap).then(|| {
            format!(
                "agents own {share:.0}% of {} (${cap:.0}); they hold ${agent_value:.0} and this buys ${buy:.0}",
                acct.label
            )
        })
    }
}

/// Traces of every symbol on the latest bars in `data`; `focus` gets port values.
fn live_traces(
    b: &Blend,
    prog: &Prog,
    data: &HashMap<String, Vec<Bar>>,
    focus: Option<&str>,
) -> Vec<Trace> {
    let vix = data.get("^VIX").map(Vec::as_slice).unwrap_or_default();
    b.symbols
        .iter()
        .map(|sym| {
            let bars = data.get(sym).map(Vec::as_slice).unwrap_or_default();
            bm_blend::evaluate(
                prog,
                sym,
                b.symbols.len(),
                &Inputs { bars, vix },
                focus == Some(sym.as_str()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppService;

    fn order(account: &str, side: Side, qty: f64) -> OrderRequest {
        OrderRequest {
            account: account.into(),
            legs: vec![OrderLeg {
                instrument: Instrument::Stock {
                    symbol: "SPY".into(),
                },
                side,
                qty,
            }],
            source: "agent-1".into(),
            rationale: "test".into(),
        }
    }

    #[test]
    fn agents_cannot_trade_a_pool_their_mix_fully_owns_or_sell_sleeve_shares() {
        let home = std::env::temp_dir().join(format!("bm-mix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let app = AppService::open(&home).unwrap();
        // No mix: nothing held.
        assert_eq!(app.mix_hold(&order("agent-1", Side::Sell, 1.0)), None);
        let full = vec![Sleeve {
            kind: SleeveKind::Strategy,
            id: "buy_hold".into(),
            pct: 100.0,
            held: BTreeMap::new(),
        }];
        app.set_pool_mix("agent-1", full).unwrap();
        let why = app.mix_hold(&order("agent-1", Side::Buy, 1.0)).unwrap();
        assert!(why.contains("agents have 0%"), "{why}");
        // Half owned, with shares on the sleeve's books: an agent may not sell them.
        let half = vec![Sleeve {
            kind: SleeveKind::Strategy,
            id: "buy_hold".into(),
            pct: 50.0,
            held: BTreeMap::new(),
        }];
        app.set_pool_mix("agent-1", half).unwrap();
        {
            let mut m = load_mixes(&home);
            m.get_mut("agent-1").unwrap()[0]
                .held
                .insert("SPY".into(), 3.0);
            write(&home.join(MIX), &m).unwrap();
        }
        let why = app.mix_hold(&order("agent-1", Side::Sell, 2.0)).unwrap();
        assert!(why.contains("belong to the pool mix"), "{why}");
        // Changing the share keeps the sleeve's holdings.
        let again = vec![Sleeve {
            kind: SleeveKind::Strategy,
            id: "buy_hold".into(),
            pct: 40.0,
            held: BTreeMap::new(),
        }];
        let m = app.set_pool_mix("agent-1", again).unwrap();
        assert_eq!(m.sleeves[0].held.get("SPY"), Some(&3.0));
        assert_eq!(m.agents_pct, 60.0);
    }

    #[test]
    fn backtest_routes_blend_ids_to_the_saved_blend() {
        let home = std::env::temp_dir().join(format!("bm-blend-bt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let app = AppService::open(&home).unwrap();
        let req = |s: &str| bm_backtest::BacktestRequest {
            strategy: s.into(),
            ..Default::default()
        };
        // A blend id is looked up among saved blends, not the strategy catalog.
        let e = app.backtest(&req("blend:nope")).unwrap_err();
        assert!(e.contains("no blend `nope`"), "{e}");
        // Sweeps and walk-forward refit parameters; a blend has none.
        let id = app.blends()[0].id.clone();
        let e = app
            .dispatch(
                "sweep",
                serde_json::json!({"spec": {"request": req(&format!("blend:{id}")),
                    "x": {"key": "fast", "values": [1.0]}, "y": null, "metric": "sharpe"}}),
            )
            .unwrap_err();
        assert!(e.contains("no parameters"), "{e}");
    }
}
