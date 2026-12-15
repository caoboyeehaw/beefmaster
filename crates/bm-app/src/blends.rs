//! Blends (`bm-blend` trees, `<home>/blends.json`) and pool mixes (`<home>/pool_mix.json`):
//! the share of a pool that a blend or a catalog strategy owns and trades. The rest of the
//! pool is the agents' share, which `execute` enforces on agent orders.

use crate::{market, now, AppService};
use bm_backtest::{
    BacktestRequest, BacktestResult, BarContext, Strategy, StrategyCategory, StrategyInfo,
};
use bm_blend::search::{SearchResult, SearchSpec};
use bm_blend::{Blend, Inputs, SleeveSpec, Trace};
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
pub(crate) static LOCK: Mutex<()> = Mutex::new(());
/// Daily history for live checks: enough for a 200-day average plus a year.
pub(crate) const LIVE_DAYS: i64 = 600;
/// Warm-up history loaded before a backtest's first day (200-day SMA, 12-month momentum).
pub(crate) const WARMUP_DAYS: i64 = 400;
/// Window a re-weighting or guarded allocating blend is simulated over to find today's split.
pub(crate) const LIVE_SIM_DAYS: i64 = 2 * 365;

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
    /// An allocating blend's option strategies as of its last live check, each weight its
    /// share of the whole pool (0..1). The rebalancer never places them: the pool's agents
    /// place them within that share through the risk engine, so it adds to their share.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub options: Option<Vec<SleeveSpec>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PoolMix {
    pub pool: String,
    pub sleeves: Vec<Sleeve>,
    /// 100 minus the sleeves: what the pool's agents may put at risk.
    pub agents_pct: f64,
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

pub(crate) fn load_blends(home: &Path) -> Vec<Blend> {
    read(&home.join(BLENDS)).unwrap_or_else(bm_blend::templates)
}

/// Save the whole blend list (caller holds [`LOCK`]).
pub(crate) fn write_blends(home: &Path, all: &[Blend]) -> Result<(), String> {
    write(&home.join(BLENDS), &all)
}

fn load_mixes(home: &Path) -> Mixes {
    read(&home.join(MIX)).unwrap_or_default()
}

fn agents_pct(sleeves: &[Sleeve]) -> f64 {
    (100.0 - sleeves.iter().map(|s| s.pct).sum::<f64>()).max(0.0)
}

/// Percent of the pool that allocating blends hand to the agents as option sleeves.
fn options_pct(sleeves: &[Sleeve]) -> f64 {
    sleeves
        .iter()
        .flat_map(|s| s.options.iter().flatten())
        .map(|o| o.weight * 100.0)
        .sum()
}

fn dedup(v: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|s| seen.insert(s.clone()));
}

/// Symbols a blend backtest loads: `(all, required)`. An allocating blend needs its regime
/// symbol, every sleeve's traded symbols and their index series (`^VIX`, `^IRX`, ...). Every
/// blend loads `^IRX` so its cash earns the T-bill yield, as catalog strategies' cash does.
pub(crate) fn backtest_symbols(b: &Blend, bench: &str) -> (Vec<String>, Vec<String>) {
    let (required, mut optional) = b.data_symbols();
    if b.is_allocator() {
        optional.push("^VIX".to_string());
    }
    optional.push("^IRX".to_string());
    let mut all = required.clone();
    all.extend(optional);
    all.push(bench.to_string());
    dedup(&mut all);
    (all, required)
}

/// True when a sleeve's strategy (catalog or generated, the blend engine's lookup) trades
/// options (its sleeve is the agents' to place).
fn is_options(s: &SleeveSpec) -> bool {
    bm_backtest::strategy(&s.strategy, &HashMap::new())
        .is_ok_and(|(c, _)| c.category == StrategyCategory::Options)
}

/// What an allocating blend's live decision asks of its pool sleeve: `None` keeps the current
/// split (HOLD, or no action reached); `Some((stock, options))` is a new split (SELL = all cash).
fn split_plan(t: &Trace) -> Option<(Vec<SleeveSpec>, Vec<SleeveSpec>)> {
    if let Some(a) = &t.alloc {
        return Some(a.iter().cloned().partition(|s| !is_options(s)));
    }
    (t.act == Some(bm_blend::Act::Sell)).then(Default::default)
}

/// Stock targets of an allocating blend's sleeve: each stock strategy's weights times its
/// share, summed per symbol; symbols the sleeve holds that no strategy wants go to zero.
fn alloc_weights(parts: &[(f64, Vec<(String, f64)>)], held: &BTreeMap<String, f64>) -> Targets {
    let mut w: BTreeMap<String, f64> = BTreeMap::new();
    for (share, weights) in parts {
        for (sym, x) in weights {
            *w.entry(sym.clone()).or_insert(0.0) += share * x;
        }
    }
    for sym in held.keys() {
        w.entry(sym.clone()).or_insert(0.0);
    }
    w.into_iter().map(|(s, x)| (s, Some(x.max(0.0)))).collect()
}

/// A catalog strategy's stock weights at the last bar of `data` (run from `start` to `end`).
fn strategy_weights(
    spec: &SleeveSpec,
    data: &HashMap<String, Vec<Bar>>,
    start: i64,
    end: i64,
) -> Result<(String, Vec<(String, f64)>), String> {
    let params: HashMap<String, f64> = spec.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
    let (info, inner) =
        bm_backtest::strategy(&spec.strategy, &params).map_err(|e| e.to_string())?;
    let universe = if spec.symbols.is_empty() {
        info.required_symbols.clone()
    } else {
        spec.symbols.clone()
    };
    let mut rec = Recorder {
        inner,
        weights: HashMap::new(),
    };
    let req = BacktestRequest {
        strategy: spec.strategy.clone(),
        params,
        start: Some(start),
        end: Some(end),
        ..Default::default()
    };
    bm_backtest::run_strategy(&req, &mut rec, &universe, data).map_err(|e| e.to_string())?;
    Ok((
        info.name,
        universe
            .iter()
            .map(|sym| (sym.clone(), rec.weights.get(sym).copied().unwrap_or(0.0)))
            .collect(),
    ))
}

/// What the Blend tab needs to build allocating blends: the starter templates and the catalog
/// strategies that trade puts (tagged in the strategy picker, left out of the search by default).
pub fn blend_kit() -> Value {
    use bm_blend::templates::{POOL_DEFAULT, POOL_MAX, POOL_MIN};
    json!({
        "templates": allocator_templates(),
        "puts": bm_blend::PUT_STRATEGIES,
        "survivor_pool": {"min": POOL_MIN, "max": POOL_MAX, "default": POOL_DEFAULT},
    })
}

/// `blend_survivor_pool {n}`: the survivor pool template with `n` survivors (20 to 50), an
/// unsaved allocating blend (`id` empty) for the editor.
pub fn survivor_pool_blend(n: usize) -> Result<Blend, String> {
    bm_blend::templates::survivor_pool(n)?.blend()
}

/// Aggressive allocating blends to start from (no puts). Each is a regime switch on SPY. The
/// specs live in `bm_blend::templates`, which the lab's crash test runs too.
pub fn allocator_templates() -> Vec<Blend> {
    bm_blend::templates::allocator_templates()
}

pub(crate) fn slug(name: &str, taken: &[Blend]) -> String {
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
                write(&self.home.join(BLENDS), &all)?;
                drop(_g);
                // Runs it had as an unsaved draft or a search candidate follow it.
                crate::blend_history::adopt(&self.home, &b);
                // Its forward paper track starts now (on by default).
                crate::blend_track::on_save(&self.home, &b, now());
                return Ok(b);
            }
        }
        write(&self.home.join(BLENDS), &all)?;
        drop(_g);
        // An edit ends the old forward track and starts one for the blend as it is now.
        crate::blend_track::on_save(&self.home, &b, now());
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
        drop(_g);
        crate::blend_track::on_delete(&self.home, id, now());
        Ok(json!({ "deleted": id }))
    }

    /// Walk the tree on each symbol's latest daily bars (an allocating blend: once, on its
    /// regime symbol). An allocating blend that re-weights or guards its drawdown also runs
    /// over the last two years, as its backtest does, and its trace carries the split that run
    /// ends on.
    pub fn blend_eval(&self, mut b: Blend) -> Result<Vec<Trace>, String> {
        b.validate()?;
        let end = now();
        if b.is_dynamic() {
            let start = end - LIVE_SIM_DAYS * 86_400;
            // Only the regime symbol is required: a strategy without data leaves the fixed
            // shares standing (with a fact saying why) instead of failing the walk.
            let (syms, _) = backtest_symbols(&b, "SPY");
            let data = self.load_history(&syms, &b.symbols, start - WARMUP_DAYS * 86_400, end)?;
            return Ok(dynamic_traces(&b, &data, start, end));
        }
        let mut syms = b.symbols.clone();
        if b.uses_vix() {
            syms.push("^VIX".into());
        }
        // Market-signal series (HYG, ^VIX3M, ...) are optional: a missing one reads as NO.
        syms.extend(b.signal_symbols());
        dedup(&mut syms);
        let data = self.load_history(&syms, &b.symbols, end - LIVE_DAYS * 86_400, end)?;
        Ok(live_traces(&b, &data))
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
        let (syms, required) = backtest_symbols(&b, &bench);
        let data = self.load_history(&syms, &required, start - WARMUP_DAYS * 86_400, end)?;
        let mut req = req;
        req.start = Some(start);
        req.end = Some(end);
        bm_blend::backtest(&b, &req, &data)
    }

    /// Search allocating blends over catalog strategies (see `bm_blend::search`). Only the
    /// regime symbol must have history; strategies whose data is missing are skipped.
    /// With `max_stress_dd`, the top candidates are crash-tested on synthetic scenarios and
    /// those deeper than it dropped (`blend_stress::filter_search`).
    pub fn blend_search(&self, mut spec: SearchSpec) -> Result<SearchResult, String> {
        if let Some(x) = spec.max_stress_dd {
            crate::blend_stress::check_max_dd(x)?;
        }
        let data = self.search_data(&mut spec)?;
        let mut res = bm_blend::search::run(&spec, &data)?;
        if let Some(x) = spec.max_stress_dd {
            crate::blend_stress::filter_search(
                &mut res,
                x,
                crate::blend_stress::FILTER_TOP,
                crate::blend_stress::FILTER_SEEDS,
            );
        }
        self.record_search(&spec.request, &res, data);
        Ok(res)
    }

    /// The live decision of every allocating blend in `pool`'s mix, keyed by blend id.
    fn mix_traces(&self, sleeves: &[Sleeve], blends: &[Blend]) -> HashMap<String, Trace> {
        let mut out = HashMap::new();
        for s in sleeves.iter().filter(|s| s.kind == SleeveKind::Blend) {
            let Some(b) = blends.iter().find(|b| b.id == s.id && b.is_allocator()) else {
                continue;
            };
            if let Some(t) = self
                .blend_eval(b.clone())
                .ok()
                .and_then(|v| v.into_iter().next())
            {
                out.insert(s.id.clone(), t);
            }
        }
        out
    }

    /// Record the option sleeves the allocating blends of `pool` hand to its agents (from
    /// today's walk; HOLD keeps the last split) and return the brief lines for its agents.
    fn pool_option_brief(&self, pool: &str, blends: &[Blend]) -> Vec<String> {
        let sleeves = {
            let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
            load_mixes(&self.home).remove(pool).unwrap_or_default()
        };
        let traces = self.mix_traces(&sleeves, blends);
        let mut fresh: HashMap<String, Vec<SleeveSpec>> = HashMap::new();
        for (id, t) in &traces {
            if let (Some(s), Some((_, opts))) = (
                sleeves
                    .iter()
                    .find(|s| s.kind == SleeveKind::Blend && &s.id == id),
                split_plan(t),
            ) {
                fresh.insert(id.clone(), scale_options(&opts, s.pct));
            }
        }
        if !fresh.is_empty() {
            self.store_options(pool, &fresh);
        }
        let mut lines = Vec::new();
        for s in &sleeves {
            if s.kind != SleeveKind::Blend {
                continue;
            }
            let opts = fresh.get(&s.id).cloned().or_else(|| s.options.clone());
            for o in opts.unwrap_or_default() {
                lines.push(format!(
                    "- option sleeve {} gets {:.1}% of this pool (from blend `{}`); place covered calls / call strategies within that share through the risk engine",
                    o.label(),
                    o.weight * 100.0,
                    s.id
                ));
            }
        }
        lines
    }

    /// Save fresh option sleeves of allocating blends in `pool`'s mix.
    fn store_options(&self, pool: &str, fresh: &HashMap<String, Vec<SleeveSpec>>) {
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut mixes = load_mixes(&self.home);
        let Some(cur) = mixes.get_mut(pool) else {
            return;
        };
        let mut changed = false;
        for c in cur.iter_mut().filter(|c| c.kind == SleeveKind::Blend) {
            if let Some(o) = fresh.get(&c.id) {
                let v = (!o.is_empty()).then(|| o.clone());
                if c.options != v {
                    c.options = v;
                    changed = true;
                }
            }
        }
        if changed {
            let _ = write(&self.home.join(MIX), &mixes);
        }
    }

    /// `{agent id: brief}` for agents that follow a blend (the tree and today's walk) or whose
    /// pool mix hands them option sleeves of an allocating blend.
    pub(crate) fn blend_briefs(&self) -> Value {
        let blends = self.blends();
        let mut out = serde_json::Map::new();
        let mut cache: HashMap<String, String> = HashMap::new();
        let mut pools: HashMap<String, Vec<String>> = HashMap::new();
        for a in self.agents() {
            let lines = pools
                .entry(a.pool.clone())
                .or_insert_with(|| self.pool_option_brief(&a.pool, &blends))
                .clone();
            let pool_text = if lines.is_empty() {
                String::new()
            } else {
                format!(
                    "POOL MIX OPTION SLEEVES (your pool's allocating blends leave these to you, inside your pool's agent share):\n{}\n",
                    lines.join("\n")
                )
            };
            let Some(b) = blends.iter().find(|b| b.id == a.blend) else {
                if !pool_text.is_empty() {
                    out.insert(
                        a.id,
                        Value::String(format!(
                            "You follow no blend; this is your pool's mix.\n{pool_text}"
                        )),
                    );
                }
                continue;
            };
            let brief = cache.entry(b.id.clone()).or_insert_with(|| {
                let mut text = bm_blend::render(b);
                match self.blend_eval(b.clone()) {
                    Ok(traces) => {
                        text.push_str("TODAY (last daily close):\n");
                        for t in traces {
                            text.push_str(&format!(
                                "- {}: {} | {}\n",
                                t.symbol,
                                decision_text(&t),
                                t.facts.join("; ")
                            ));
                        }
                    }
                    Err(e) => text.push_str(&format!("TODAY: could not evaluate ({e})\n")),
                }
                text
            });
            out.insert(a.id, Value::String(format!("{brief}{pool_text}")));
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
                let prev = old.iter().find(|o| o.kind == s.kind && o.id == s.id);
                s.held = prev.map(|o| o.held.clone()).unwrap_or_default();
                // Option sleeves are shares of the pool: rescale to the sleeve's new share.
                s.options = match (prev, s.kind) {
                    (Some(p), SleeveKind::Blend) if p.pct > 0.0 => {
                        p.options.as_ref().map(|o| rescale(o, s.pct / p.pct))
                    }
                    _ => None,
                };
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

    /// A catalog strategy's current stock weights (two years of daily bars, plus warm-up).
    fn strategy_targets(&self, spec: &SleeveSpec) -> Result<(String, Vec<(String, f64)>), String> {
        let params: HashMap<String, f64> =
            spec.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let (info, _) =
            bm_backtest::strategy(&spec.strategy, &params).map_err(|e| e.to_string())?;
        let universe = if spec.symbols.is_empty() {
            info.required_symbols.clone()
        } else {
            spec.symbols.clone()
        };
        let end = now();
        let start = end - 2 * 365 * 86_400;
        let mut syms = universe.clone();
        syms.extend(info.optional_symbols.iter().cloned());
        syms.push("SPY".into());
        let data = self.load_history(&syms, &universe, start - WARMUP_DAYS * 86_400, end)?;
        strategy_weights(spec, &data, start, end)
    }

    /// Target stock weights of one sleeve (`None` per symbol = keep what it holds), and for an
    /// allocating blend its fresh option sleeves (`None` = unchanged).
    #[allow(clippy::type_complexity)]
    fn sleeve_targets(
        &self,
        s: &Sleeve,
    ) -> Result<(String, Targets, Option<Vec<SleeveSpec>>), String> {
        match s.kind {
            SleeveKind::Blend => {
                let b = self.blend(&s.id)?;
                let traces = self.blend_eval(b.clone())?;
                if !b.is_allocator() {
                    return Ok((
                        b.name,
                        traces.into_iter().map(|t| (t.symbol, t.target)).collect(),
                        None,
                    ));
                }
                let t = traces.into_iter().next().ok_or("no live decision")?;
                let Some((stock, options)) = split_plan(&t) else {
                    // HOLD: keep every share the sleeve holds and the last option split.
                    let keep = s.held.keys().map(|k| (k.clone(), None)).collect();
                    return Ok((b.name, keep, None));
                };
                let mut parts = Vec::new();
                for spec in &stock {
                    let (_, w) = self
                        .strategy_targets(spec)
                        .map_err(|e| format!("{}: {e}", spec.label()))?;
                    parts.push((spec.weight, w));
                }
                Ok((
                    b.name,
                    alloc_weights(&parts, &s.held),
                    Some(scale_options(&options, s.pct)),
                ))
            }
            SleeveKind::Strategy => {
                let (name, w) = self.strategy_targets(&SleeveSpec::new(&s.id, &[], &[], 1.0))?;
                Ok((
                    name,
                    w.into_iter().map(|(k, x)| (k, Some(x))).collect(),
                    None,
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
            let (name, targets, options) = match self.sleeve_targets(s) {
                Ok(t) => t,
                Err(e) => {
                    notes.push(format!("{}: {e}", s.id));
                    continue;
                }
            };
            if let Some(opts) = options {
                for o in &opts {
                    notes.push(format!(
                        "{name}: option sleeve {} gets {:.1}% of the pool; the pool's agents place it through the risk engine",
                        o.label(),
                        o.weight * 100.0
                    ));
                }
                updated[k].options = (!opts.is_empty()).then_some(opts);
            }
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
                        c.options = u.options.clone();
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
        // Option sleeves of allocating blends are the agents' to place.
        let share = (agents_pct(&sleeves) + options_pct(&sleeves)).min(100.0);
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

/// Option sleeves of an allocation, each weight turned into a share of the pool (`pct` of it).
fn scale_options(opts: &[SleeveSpec], pct: f64) -> Vec<SleeveSpec> {
    rescale(opts, pct / 100.0)
}

fn rescale(opts: &[SleeveSpec], k: f64) -> Vec<SleeveSpec> {
    opts.iter()
        .map(|o| SleeveSpec {
            weight: o.weight * k,
            ..o.clone()
        })
        .collect()
}

pub(crate) fn decision_text(t: &Trace) -> String {
    if let Some(a) = &t.alloc {
        return bm_blend::alloc_text(a);
    }
    match (t.act, t.target) {
        (Some(bm_blend::Act::Buy), Some(w)) => format!("BUY to {:.1}% weight", w * 100.0),
        (Some(bm_blend::Act::Sell), _) => "SELL to flat".into(),
        (Some(bm_blend::Act::Hold), _) => "HOLD".into(),
        _ => "no action reached (hold)".into(),
    }
}

/// Dividend/split-adjusted (high, low, close) of `bars`, as an allocating blend's backtest
/// reads its regime symbol (`bm_blend::alloc`).
fn adjusted(bars: &[Bar]) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let mut v: Vec<&Bar> = bars
        .iter()
        .filter(|b| {
            [b.high, b.low, b.close, b.adj_close]
                .iter()
                .all(|x| x.is_finite() && *x > 0.0)
        })
        .collect();
    v.sort_by_key(|b| b.t);
    v.dedup_by_key(|b| b.t);
    let f = |b: &Bar| b.adj_close / b.close;
    (
        v.iter().map(|b| b.high * f(b)).collect(),
        v.iter().map(|b| b.low * f(b)).collect(),
        v.iter().map(|b| b.adj_close).collect(),
    )
}

/// The live trace of an allocating blend that re-weights or guards its drawdown: the tree's walk
/// on the last close, with the split (and facts) of the same blend simulated from `start` to
/// `end` as its backtest runs. If the simulation fails, the tree's fixed split stands and a fact
/// says why.
fn dynamic_traces(b: &Blend, data: &HashMap<String, Vec<Bar>>, start: i64, end: i64) -> Vec<Trace> {
    let mut traces = live_traces(b, data);
    let req = BacktestRequest {
        start: Some(start),
        end: Some(end),
        initial_cash: 100_000.0,
        ..Default::default()
    };
    if let Some(t) = traces.first_mut() {
        match bm_blend::alloc::live(b, &req, data) {
            Ok(l) => {
                if let Some(split) = l.sleeves {
                    t.alloc = Some(split);
                }
                t.facts.extend(l.facts);
            }
            Err(e) => t.facts.push(format!(
                "re-weighting and guard could not run ({e}); showing the fixed shares"
            )),
        }
    }
    traces
}

/// Traces of every symbol on the latest adjusted bars in `data` (as the backtest reads them); an
/// allocating blend walks once, on its regime symbol.
pub(crate) fn live_traces(b: &Blend, data: &HashMap<String, Vec<Bar>>) -> Vec<Trace> {
    if b.is_allocator() {
        let Some(regime) = b.symbols.first() else {
            return Vec::new();
        };
        let bars = data.get(regime).map(Vec::as_slice).unwrap_or_default();
        let (h, l, c) = adjusted(bars);
        let (_, _, vix) = adjusted(data.get("^VIX").map(Vec::as_slice).unwrap_or_default());
        let aux = bm_blend::signals::aux_for(bars, &b.signal_symbols(), data);
        let mut t = bm_blend::evaluate(
            &b.nodes,
            &Inputs {
                high: &h,
                low: &l,
                close: &c,
                vix: &vix,
                aux: Some(&aux),
            },
            1,
        );
        t.symbol = regime.clone();
        return vec![t];
    }
    let vix: Vec<f64> = data
        .get("^VIX")
        .map(|v| v.iter().map(|x| x.close).collect())
        .unwrap_or_default();
    b.symbols
        .iter()
        .map(|sym| {
            // Adjusted, as the backtest reads them, so live and backtest decide alike.
            let bars = data.get(sym).map(Vec::as_slice).unwrap_or_default();
            let (h, l, c) = adjusted(bars);
            let aux = bm_blend::signals::aux_for(bars, &b.signal_symbols(), data);
            let mut t = bm_blend::evaluate(
                &b.nodes,
                &Inputs {
                    high: &h,
                    low: &l,
                    close: &c,
                    vix: &vix,
                    aux: Some(&aux),
                },
                b.symbols.len(),
            );
            t.symbol = sym.clone();
            t
        })
        .collect()
}

#[cfg(test)]
#[path = "blends_engine_tests.rs"]
mod engine_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AppService;
    use bm_blend::alloc::RegimeSpec;
    use bm_blend::{Cadence, Caps, WeightMode, Weighting};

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
            options: None,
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
            options: None,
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
            options: None,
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

    fn bars(c: &[f64], adj: &[f64]) -> Vec<Bar> {
        c.iter()
            .zip(adj)
            .enumerate()
            .map(|(k, (&p, &a))| Bar {
                t: 1_600_000_000 + k as i64 * 86_400,
                open: p,
                high: p * 1.005,
                low: p * 0.995,
                close: p,
                adj_close: a,
                volume: 1e6,
            })
            .collect()
    }

    /// Rise, crash, recover, with a wiggle; `phase` shifts the wiggle per symbol.
    fn wave(n: usize, scale: f64, phase: f64) -> Vec<f64> {
        (0..n)
            .map(|k| {
                let x = k as f64 / n as f64;
                let base = if x < 0.5 {
                    100.0 + 240.0 * x
                } else if x < 0.75 {
                    220.0 - 400.0 * (x - 0.5)
                } else {
                    120.0 + 560.0 * (x - 0.75)
                };
                scale * base * (1.0 + 0.015 * (k as f64 * 0.7 + phase).sin())
            })
            .collect()
    }

    /// Synthetic history for every symbol a blend backtest loads (`^IRX` left out).
    fn synthetic(symbols: &[String], n: usize) -> HashMap<String, Vec<Bar>> {
        symbols
            .iter()
            .enumerate()
            .filter(|(_, s)| s.as_str() != "^IRX")
            .map(|(i, s)| {
                let c = if s == "^VIX" {
                    (0..n)
                        .map(|k| 18.0 + 4.0 * (k as f64 * 0.05).sin())
                        .collect()
                } else {
                    wave(n, 1.0 + 0.1 * i as f64, i as f64)
                };
                (s.clone(), bars(&c, &c))
            })
            .collect()
    }

    #[test]
    fn allocator_templates_validate_hold_no_puts_and_backtest_on_every_symbol_they_load() {
        let t = allocator_templates();
        let names: Vec<&str> = t.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Levered trend rider",
                "Call overwriter",
                "Momentum basket",
                "Risk-balanced momentum",
                "Three-state market regime",
                "Credit-confirmed trend",
                "Family-balanced aggressive",
                "Capped family-balanced",
                "Core and satellite (60/40)",
                "Aggressive with diversified risk-off",
                "Guarded aggressive",
                "Guarded core and satellite (60/40)",
                "Crash-aware leverage",
                "Crash-aware core and satellite (60/40)",
                "Crash-aware capped",
                "Generated survivors core and satellite (60/40)",
                "Slow levered trend rider",
                "Slow family-balanced aggressive",
                "Slow generated survivors core and satellite",
                "Survivor pool (top 30, equal weight)",
                "Survivor pool with SPY core (40/60)",
                "Survivor pool, idle cash in SPY trend (top 30)",
                "Levered survivor pool (braked)",
                "Survivor pool with covered-call core (40/60)",
                "Survivor pool, concentrated (top 30, cap 2x)",
                "Survivor breadth-timed SPY (top 30)"
            ]
        );
        // The market-signal templates declare their signal data (optional) and say what it means.
        for b in &t[4..6] {
            let (_, opt) = b.data_symbols();
            for x in ["HYG", "IEF", "^VIX3M"] {
                assert!(opt.iter().any(|s| s == x), "{}: {x} in {opt:?}", b.name);
            }
            assert!(bm_blend::render(b).contains("Market signals in this tree"));
        }
        assert!(bm_blend::render(&t[4]).contains("[neutral] ALLOCATE"));
        // Family-balanced: six families, each a sixth of the risk-on money, family weighting.
        let fam = &t[6];
        fn first_alloc(nodes: &[bm_blend::Node]) -> Option<&bm_blend::Node> {
            nodes.iter().find_map(|n| match n {
                bm_blend::Node::Allocate { .. } => Some(n),
                bm_blend::Node::If {
                    then, otherwise, ..
                } => first_alloc(then).or_else(|| first_alloc(otherwise)),
                bm_blend::Node::Prompt { children, .. } => first_alloc(children),
                bm_blend::Node::Action { .. } => None,
            })
        }
        let on = match first_alloc(&fam.nodes) {
            Some(bm_blend::Node::Allocate {
                sleeves, weighting, ..
            }) => {
                assert_eq!(weighting.as_ref().map(|w| w.mode), Some(WeightMode::Family));
                sleeves.clone()
            }
            _ => panic!("an ALLOCATE"),
        };
        let mut parts: BTreeMap<&str, f64> = BTreeMap::new();
        for x in &on {
            *parts.entry(bm_blend::family(&x.strategy)).or_default() += x.weight;
        }
        assert_eq!(parts.len(), 6, "{parts:?}");
        assert!(
            parts.values().all(|w| (w - 1.0 / 6.0).abs() < 1e-3),
            "{parts:?}"
        );
        assert!(bm_blend::render(fam).contains("equal per strategy family"));
        assert!(fam.sleeves().len() <= bm_blend::MAX_SLEEVES);
        // Capped family-balanced: the same sleeves and weighting, caps on the risk-on ALLOCATE.
        let capped = &t[7];
        assert_eq!(capped.sleeves(), fam.sleeves());
        match first_alloc(&capped.nodes) {
            Some(bm_blend::Node::Allocate {
                weighting, caps, ..
            }) => {
                assert_eq!(weighting.as_ref().map(|w| w.mode), Some(WeightMode::Family));
                assert_eq!(
                    *caps,
                    Some(Caps {
                        max_per_symbol: 0.25,
                        max_per_sector: 0.40
                    })
                );
            }
            _ => panic!("an ALLOCATE"),
        }
        assert!(capped.is_dynamic());
        assert!(bm_blend::render(capped).contains("[caps: 25% per symbol, 40% per sector]"));
        assert!(first_alloc(&fam.nodes)
            .is_some_and(|n| matches!(n, bm_blend::Node::Allocate { caps: None, .. })));
        // Core and satellite: 60% core (four families, 15% each) and 40% satellite while risk is
        // on, the whole blend in the core while it is off, both traded back monthly.
        type Alloc = (String, Vec<SleeveSpec>, Option<Weighting>);
        fn walk(nodes: &[bm_blend::Node], out: &mut Vec<Alloc>) {
            for n in nodes {
                match n {
                    bm_blend::Node::Allocate {
                        id,
                        sleeves,
                        weighting,
                        ..
                    } => out.push((id.clone(), sleeves.clone(), weighting.clone())),
                    bm_blend::Node::If {
                        then, otherwise, ..
                    } => {
                        walk(then, out);
                        walk(otherwise, out);
                    }
                    bm_blend::Node::Prompt { children, .. } => walk(children, out),
                    bm_blend::Node::Action { .. } => {}
                }
            }
        }
        let allocs = |b: &Blend| {
            let mut out = Vec::new();
            walk(&b.nodes, &mut out);
            out
        };
        let core_ids: Vec<String> = bm_blend::search::defensive_pool()
            .into_iter()
            .map(|x| x.strategy)
            .collect();
        let cs = allocs(&t[8]);
        assert_eq!(cs.len(), 2, "{cs:?}");
        for (id, sleeves, w) in &cs {
            assert_eq!(
                w.as_ref().map(|w| (w.mode, w.rebalance)),
                Some((WeightMode::Fixed, Cadence::Monthly))
            );
            let core: Vec<&SleeveSpec> = sleeves
                .iter()
                .filter(|x| core_ids.contains(&x.strategy))
                .collect();
            let core_w: f64 = core.iter().map(|x| x.weight).sum();
            let want = if id == "on" { 0.6 } else { 1.0 };
            assert!((core_w - want).abs() < 1e-9, "{id}: {core_w}");
            let mut parts: BTreeMap<&str, f64> = BTreeMap::new();
            for x in &core {
                *parts.entry(bm_blend::family(&x.strategy)).or_default() += x.weight;
            }
            assert_eq!(parts.len(), 4, "{parts:?}");
            assert!(
                parts.values().all(|w| (w - want / 4.0).abs() < 1e-9),
                "{parts:?}"
            );
            let total: f64 = sleeves.iter().map(|x| x.weight).sum();
            assert!((total - 1.0).abs() < 1e-9, "{id}: {total}");
        }
        assert!(t[8].sleeves().len() <= bm_blend::MAX_SLEEVES);
        // Diversified risk-off: three diversifiers by inverse volatility on every risk-off node.
        let dv = allocs(&t[9]);
        let offs: Vec<_> = dv.iter().filter(|(id, ..)| id.starts_with("off")).collect();
        assert_eq!(offs.len(), 2, "trend and VIX each fall to a risk-off node");
        for (_, sleeves, w) in offs {
            assert_eq!(sleeves.len(), 3);
            let mut fams: Vec<&str> = sleeves
                .iter()
                .map(|x| bm_blend::family(&x.strategy))
                .collect();
            fams.dedup();
            assert!(fams.len() >= 2, "{fams:?}");
            assert_eq!(w.as_ref().map(|w| w.mode), Some(WeightMode::InverseVol));
        }
        // Guarded aggressive: the diversified risk-off side, risk-on sleeves at guard 1, each a
        // strategy whose catalog entry takes the guard. Guarded core and satellite: the same
        // core, its satellite guarded.
        let takes_guard = |id: &str| {
            bm_backtest::catalog()
                .into_iter()
                .find(|c| c.id == id)
                .is_some_and(|c| c.params.iter().any(|p| p.key == "guard"))
        };
        let ga = allocs(&t[10]);
        assert_eq!(ga.len(), dv.len());
        for ((id, sleeves, w), (id2, sleeves2, w2)) in ga.iter().zip(&dv) {
            assert_eq!(id, id2);
            if id.starts_with("off") {
                assert_eq!((sleeves, w), (sleeves2, w2), "the same risk-off side");
            } else {
                assert_eq!(sleeves.len(), 4);
                for x in sleeves {
                    assert!(takes_guard(&x.strategy), "{}", x.strategy);
                    assert_eq!(x.params.get("guard"), Some(&1.0), "{}", x.label());
                }
            }
        }
        let gc = allocs(&t[11]);
        assert_eq!(gc.len(), cs.len());
        for ((id, sleeves, w), (_, sleeves2, w2)) in gc.iter().zip(&cs) {
            assert_eq!(w, w2);
            let core = |v: &[SleeveSpec]| -> Vec<SleeveSpec> {
                v.iter()
                    .filter(|x| core_ids.contains(&x.strategy))
                    .cloned()
                    .collect()
            };
            assert_eq!(core(sleeves), core(sleeves2), "{id}: the same core");
            let sat: Vec<&SleeveSpec> = sleeves
                .iter()
                .filter(|x| !core_ids.contains(&x.strategy))
                .collect();
            if id == "on" {
                assert_eq!(sat.len(), 3);
                assert!((sat.iter().map(|x| x.weight).sum::<f64>() - 0.4).abs() < 1e-9);
            }
            for x in sat {
                assert!(takes_guard(&x.strategy), "{}", x.strategy);
                assert_eq!(x.params.get("guard"), Some(&1.0), "{}", x.label());
            }
        }
        assert!(t[11].sleeves().len() <= bm_blend::MAX_SLEEVES);
        // Crash-aware leverage: the seven crash-aware strategies on their defaults, equal money
        // per family (five), the diversified risk-off side. Capped: the same with caps. Core and
        // satellite: the same core, a 40% crash-aware satellite.
        let crash = bm_blend::search::CRASH_AWARE;
        let ca = allocs(&t[12]);
        assert_eq!(ca.len(), dv.len());
        for ((id, sleeves, w), (id2, sleeves2, w2)) in ca.iter().zip(&dv) {
            assert_eq!(id, id2);
            if id.starts_with("off") {
                assert_eq!((sleeves, w), (sleeves2, w2), "the same risk-off side");
                continue;
            }
            assert_eq!(
                w.as_ref().map(|w| (w.mode, w.rebalance)),
                Some((WeightMode::Family, Cadence::Monthly))
            );
            let ids: Vec<&str> = sleeves.iter().map(|x| x.strategy.as_str()).collect();
            let mut want = crash.to_vec();
            let mut got = ids.clone();
            want.sort_unstable();
            got.sort_unstable();
            assert_eq!(got, want);
            assert!(sleeves.iter().all(|x| x.params.is_empty()));
            let mut parts: BTreeMap<&str, f64> = BTreeMap::new();
            for x in sleeves {
                *parts.entry(bm_blend::family(&x.strategy)).or_default() += x.weight;
            }
            assert_eq!(parts.len(), 5, "{parts:?}");
            assert!(parts.values().all(|w| (w - 0.2).abs() < 1e-3), "{parts:?}");
        }
        let cc = &t[14];
        assert_eq!(cc.sleeves(), t[12].sleeves());
        match first_alloc(&cc.nodes) {
            Some(bm_blend::Node::Allocate { caps, .. }) => assert_eq!(
                *caps,
                Some(Caps {
                    max_per_symbol: 0.25,
                    max_per_sector: 0.40
                })
            ),
            _ => panic!("an ALLOCATE"),
        }
        assert!(first_alloc(&t[12].nodes)
            .is_some_and(|n| matches!(n, bm_blend::Node::Allocate { caps: None, .. })));
        let cac = allocs(&t[13]);
        assert_eq!(cac.len(), cs.len());
        for ((id, sleeves, w), (_, sleeves2, w2)) in cac.iter().zip(&cs) {
            assert_eq!(w, w2);
            let core = |v: &[SleeveSpec]| -> Vec<SleeveSpec> {
                v.iter()
                    .filter(|x| core_ids.contains(&x.strategy))
                    .cloned()
                    .collect()
            };
            assert_eq!(core(sleeves), core(sleeves2), "{id}: the same core");
            let sat: Vec<&SleeveSpec> = sleeves
                .iter()
                .filter(|x| !core_ids.contains(&x.strategy))
                .collect();
            if id == "on" {
                assert_eq!(sat.len(), 4);
                assert!((sat.iter().map(|x| x.weight).sum::<f64>() - 0.4).abs() < 1e-9);
            }
            assert!(sat.iter().all(|x| crash.contains(&x.strategy.as_str())));
        }
        assert!(t[13].sleeves().len() <= bm_blend::MAX_SLEEVES);
        // Generated survivors core and satellite: the same core, a satellite of the four
        // generated rules at 10% each.
        let gen = allocs(&t[15]);
        assert_eq!(gen.len(), cs.len());
        for ((id, sleeves, w), (_, sleeves2, w2)) in gen.iter().zip(&cs) {
            assert_eq!(w, w2);
            let core = |v: &[SleeveSpec]| -> Vec<SleeveSpec> {
                v.iter()
                    .filter(|x| core_ids.contains(&x.strategy))
                    .cloned()
                    .collect()
            };
            assert_eq!(core(sleeves), core(sleeves2), "{id}: the same core");
            let sat: Vec<&str> = sleeves
                .iter()
                .filter(|x| !core_ids.contains(&x.strategy))
                .map(|x| x.strategy.as_str())
                .collect();
            if id == "on" {
                assert_eq!(sat, bm_blend::templates::GENERATED_SATELLITE);
                assert!(sleeves
                    .iter()
                    .filter(|x| x.strategy.starts_with("gen_"))
                    .all(|x| x.weight == 0.1));
            } else {
                assert!(sat.is_empty(), "{id}: {sat:?}");
            }
        }
        assert!(t[15].sleeves().len() <= bm_blend::MAX_SLEEVES);
        assert!(t[15].sleeves().iter().all(|x| !is_options(x)));
        // The ten older templates have no guard param anywhere.
        for b in &t[..10] {
            assert!(
                b.sleeves().iter().all(|x| !x.params.contains_key("guard")),
                "{}",
                b.name
            );
        }
        for b in &t {
            let mut v = b.clone();
            v.validate().unwrap();
            assert!(v.is_allocator() && !v.uses_puts(), "{}", v.name);
            assert_eq!(v.symbols, ["SPY"]);
            let (all, required) = backtest_symbols(&v, "SPY");
            for s in ["SPY", "^VIX", "^IRX"] {
                assert!(all.iter().any(|x| x == s), "{}: {all:?}", v.name);
            }
            assert!(required.iter().all(|s| !s.starts_with('^')), "{required:?}");
            for sl in v.sleeves() {
                let syms = if sl.symbols.is_empty() {
                    bm_backtest::strategy(&sl.strategy, &HashMap::new())
                        .unwrap()
                        .0
                        .required_symbols
                } else {
                    sl.symbols.clone()
                };
                for s in syms {
                    assert!(required.contains(&s), "{}: {s} in {required:?}", v.name);
                }
            }
            v.id = "tpl".into();
            let data = synthetic(&all, 700);
            let req = BacktestRequest {
                initial_cash: 100_000.0,
                ..Default::default()
            };
            let r = bm_blend::backtest(&v, &req, &data).unwrap();
            assert_eq!(r.equity.len(), r.t.len());
            assert!(
                r.equity.iter().all(|e| e.is_finite() && *e > 0.0),
                "{}",
                v.name
            );
        }
        let app_home = std::env::temp_dir().join(format!("bm-tpl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&app_home);
        let app = AppService::open(&app_home).unwrap();
        let v = app.dispatch("blend_templates", json!({})).unwrap();
        assert_eq!(v["templates"].as_array().map(Vec::len), Some(26));
        assert_eq!(v["survivor_pool"]["default"], 30);
        let pool = app
            .dispatch("blend_survivor_pool", json!({"n": 20}))
            .unwrap();
        let pool: Blend = serde_json::from_value(pool).unwrap();
        assert_eq!(pool.sleeves().len(), 20);
        assert!(pool.id.is_empty());
        for bad in [19, 51] {
            assert!(app
                .dispatch("blend_survivor_pool", json!({"n": bad}))
                .is_err());
        }
        assert!(v["puts"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p == "cash_secured_put"));
    }

    /// The templates' JSON (names, order, empty ids, descriptions, trees) pinned by a
    /// fingerprint: moving the specs into `bm_blend::templates` changed none of it. An
    /// intended template change updates the constant.
    ///
    /// Round 12 appended three templates: the first twelve still hash to the round-11
    /// constant (unchanged), and all fifteen have a constant of their own. Round 13 appended
    /// one (generated survivors core and satellite): the first fifteen still hash to the
    /// round-12 constant. Round 17 appended three slow templates and two optional engine fields
    /// that are left out of the JSON when unset: the first sixteen still hash to the round-13
    /// constant.
    #[test]
    fn allocator_templates_json_is_pinned() {
        let t = allocator_templates();
        assert!(t.iter().all(|b| b.id.is_empty()));
        let fnv = |json: &str| {
            json.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            })
        };
        let json = serde_json::to_string(&t[..12]).unwrap();
        assert_eq!(fnv(&json), 0x25d28057600cc9d3, "{} bytes", json.len());
        let json = serde_json::to_string(&t[..15]).unwrap();
        assert_eq!(fnv(&json), 0x7494037d4fdb6d9e, "{} bytes", json.len());
        let json = serde_json::to_string(&t[..16]).unwrap();
        assert_eq!(fnv(&json), 0x8a7ab12afd258859, "{} bytes", json.len());
        let json = serde_json::to_string(&t[..19]).unwrap();
        assert_eq!(fnv(&json), 0xc25d879d001d0aea, "{} bytes", json.len());
        // Round 21 appended the survivor pool. Its members come from the lab's
        // `survivors.csv` at build time, so it is pinned by construction, not by hash.
        let pool = bm_blend::templates::survivor_pool(bm_blend::templates::POOL_DEFAULT)
            .unwrap()
            .blend()
            .unwrap();
        assert_eq!(
            serde_json::to_string(&t[19]).unwrap(),
            serde_json::to_string(&pool).unwrap()
        );
        // Round 22 appended four pool variants (SPY core, idle money in SPY trend, levered
        // funds, covered-call core), built from the same survivors: pinned by name and order.
        // The new optional `idle` field is left out of the JSON when unset, so the hashes above
        // still hold.
        // Round 23 appended two more (the concentrated pool, SPY timed by the survivors'
        // breadth), pinned the same way; the new optional `members` field is left out of the
        // JSON when unset.
        assert_eq!(t.len(), 26);
        let names: Vec<&str> = t[20..].iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Survivor pool with SPY core (40/60)",
                "Survivor pool, idle cash in SPY trend (top 30)",
                "Levered survivor pool (braked)",
                "Survivor pool with covered-call core (40/60)",
                "Survivor pool, concentrated (top 30, cap 2x)",
                "Survivor breadth-timed SPY (top 30)",
            ]
        );
    }

    /// `bm-lab stress` crash-tests exactly the templates the app serves, same order and trees,
    /// each with a shape label.
    #[test]
    fn the_lab_stresses_exactly_the_app_templates() {
        let app = allocator_templates();
        let lab = bm_lab::stress_blends::templates();
        let names = |v: Vec<&str>| v.join(" | ");
        assert_eq!(
            names(lab.iter().map(|d| d.blend.name.as_str()).collect()),
            names(app.iter().map(|b| b.name.as_str()).collect())
        );
        for (a, d) in app.iter().zip(&lab) {
            assert_eq!(d.source, "template");
            assert_ne!(d.shape, bm_lab::stress_blends::UNMAPPED, "{}", a.name);
            assert_eq!(d.blend.symbols, a.symbols, "{}", a.name);
            assert_eq!(
                serde_json::to_value(&d.blend.nodes).unwrap(),
                serde_json::to_value(&a.nodes).unwrap(),
                "{}",
                a.name
            );
        }
    }

    #[test]
    fn allocating_blend_walks_once_on_adjusted_closes_and_says_allocate() {
        let b = RegimeSpec {
            name: "Adj".into(),
            regime: "spy".into(),
            sma: 50,
            vix_max: 0.0,
            risk_on: vec![SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.6)],
            risk_off: vec![],
            ..Default::default()
        }
        .blend()
        .unwrap();
        // Raw closes are flat (price = SMA: no), adjusted closes climb (dividends): yes.
        let flat = vec![100.0; 120];
        let adj: Vec<f64> = (0..120).map(|k| 80.0 + k as f64 * 0.2).collect();
        let mut data = HashMap::from([
            ("SPY".to_string(), bars(&flat, &adj)),
            ("QQQ".to_string(), bars(&flat, &flat)),
        ]);
        let t = live_traces(&b, &data);
        assert_eq!(t.len(), 1, "one walk on the regime symbol");
        assert_eq!(t[0].symbol, "SPY");
        assert_eq!(t[0].action.as_deref(), Some("on"), "{t:?}");
        let text = decision_text(&t[0]);
        assert!(text.starts_with("ALLOCATE 60% buy_hold on QQQ"), "{text}");
        assert!(text.contains("40% cash"), "{text}");
        // Falling adjusted closes: the downtrend branch allocates nothing.
        let down: Vec<f64> = adj.iter().rev().copied().collect();
        data.insert("SPY".into(), bars(&flat, &down));
        let t = live_traces(&b, &data);
        assert_eq!(t[0].action.as_deref(), Some("off"));
        assert_eq!(decision_text(&t[0]), "ALLOCATE 100% cash");
        let (stock, options) = split_plan(&t[0]).unwrap();
        assert!(stock.is_empty() && options.is_empty());
    }

    #[test]
    fn pool_sleeves_split_stock_from_option_strategies_and_sum_weights() {
        let t = Trace {
            alloc: Some(vec![
                SleeveSpec::new("covered_call", &["QQQ"], &[("delta", 0.3)], 0.4),
                SleeveSpec::new("levered_trend", &[], &[], 0.6),
            ]),
            ..Default::default()
        };
        let (stock, options) = split_plan(&t).unwrap();
        assert_eq!(stock.len(), 1);
        assert_eq!(stock[0].strategy, "levered_trend");
        assert_eq!(options[0].strategy, "covered_call");
        let sell = Trace {
            act: Some(bm_blend::Act::Sell),
            ..Default::default()
        };
        assert_eq!(split_plan(&sell), Some((vec![], vec![])));
        let hold = Trace {
            act: Some(bm_blend::Act::Hold),
            ..Default::default()
        };
        assert_eq!(split_plan(&hold), None, "hold keeps the split");

        let parts = vec![
            (
                0.6,
                vec![("QQQ".to_string(), 0.0), ("TQQQ".to_string(), 1.0)],
            ),
            (0.4, vec![("TQQQ".to_string(), 0.5)]),
        ];
        let held = BTreeMap::from([("AAPL".to_string(), 3.0)]);
        let w: HashMap<String, Option<f64>> = alloc_weights(&parts, &held).into_iter().collect();
        assert!((w["TQQQ"].unwrap() - 0.8).abs() < 1e-12, "{w:?}");
        assert_eq!(w["QQQ"], Some(0.0));
        assert_eq!(w["AAPL"], Some(0.0), "a symbol no strategy wants is sold");

        // A sleeve's own symbols and parameters drive the strategy's current weights.
        let up: Vec<f64> = (0..400).map(|k| 100.0 + k as f64 * 0.3).collect();
        let data = HashMap::from([
            ("QQQ".to_string(), bars(&up, &up)),
            ("SPY".to_string(), bars(&up, &up)),
        ]);
        let end = 1_600_000_000 + 399 * 86_400;
        let (_, w) = strategy_weights(
            &SleeveSpec::new("buy_hold", &["QQQ"], &[], 1.0),
            &data,
            1_600_000_000 + 100 * 86_400,
            end,
        )
        .unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].0, "QQQ");
        assert!(w[0].1 > 0.5, "{w:?}");
        let e = strategy_weights(
            &SleeveSpec::new("buy_hold", &["QQQ"], &[("nope", 1.0)], 1.0),
            &data,
            1_600_000_000,
            end,
        )
        .unwrap_err();
        assert!(e.contains("nope"), "{e}");
    }

    #[test]
    fn option_sleeves_add_to_the_agents_share_and_rescale_with_the_mix() {
        let home = std::env::temp_dir().join(format!("bm-mix-opt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let app = AppService::open(&home).unwrap();
        let tpl = allocator_templates()
            .into_iter()
            .find(|b| b.name == "Call overwriter")
            .unwrap();
        let b = app.save_blend(tpl).unwrap();
        let mix = |pct| {
            vec![Sleeve {
                kind: SleeveKind::Blend,
                id: b.id.clone(),
                pct,
                held: BTreeMap::new(),
                options: None,
            }]
        };
        app.set_pool_mix("agent-1", mix(50.0)).unwrap();
        // As a live check would record it: covered calls get 40% of the blend's 50%.
        let opts = scale_options(
            &[SleeveSpec::new(
                "covered_call",
                &["QQQ"],
                &[("delta", 0.3)],
                0.4,
            )],
            50.0,
        );
        app.store_options("agent-1", &HashMap::from([(b.id.clone(), opts)]));
        let m = load_mixes(&home);
        assert!((options_pct(&m["agent-1"]) - 20.0).abs() < 1e-9);
        // Halving the blend's share halves its option sleeve.
        let m = app.set_pool_mix("agent-1", mix(25.0)).unwrap();
        assert!((options_pct(&m.sleeves) - 10.0).abs() < 1e-9);
        assert_eq!(m.agents_pct, 75.0);
        // An options catalog strategy still cannot hold a pool share directly.
        let e = app
            .set_pool_mix(
                "agent-1",
                vec![Sleeve {
                    kind: SleeveKind::Strategy,
                    id: "covered_call".into(),
                    pct: 10.0,
                    held: BTreeMap::new(),
                    options: None,
                }],
            )
            .unwrap_err();
        assert!(e.contains("trades options"), "{e}");
    }

    /// Every sleeve of `nodes` with `f` applied.
    fn each_sleeve(nodes: &mut [bm_blend::Node], f: &impl Fn(&mut SleeveSpec)) {
        for n in nodes {
            match n {
                bm_blend::Node::Allocate { sleeves, .. } => sleeves.iter_mut().for_each(f),
                bm_blend::Node::If {
                    then, otherwise, ..
                } => {
                    each_sleeve(then, f);
                    each_sleeve(otherwise, f);
                }
                bm_blend::Node::Prompt { children, .. } => each_sleeve(children, f),
                bm_blend::Node::Action { .. } => {}
            }
        }
    }

    /// The two guarded templates against themselves with every `guard` param removed, through
    /// the app's `blend_stress` (3 seeds, deterministic): the guards cut blow-ups and the median
    /// drawdown of every scenario but the steady bull. Synthetic scenarios, not market data.
    #[test]
    fn guarded_templates_blow_up_less_in_the_crash_test_than_unguarded() {
        let h = std::env::temp_dir().join(format!("bm-tpl-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        let app = AppService::open(&h).unwrap();
        let t = allocator_templates();
        for name in ["Guarded aggressive", "Guarded core and satellite (60/40)"] {
            let g = t.iter().find(|b| b.name == name).unwrap().clone();
            let guards = g
                .sleeves()
                .iter()
                .filter(|x| x.params.get("guard") == Some(&1.0))
                .count();
            assert!(guards >= 3, "{name}: {guards} guarded sleeves");
            let mut plain = g.clone();
            plain.name = format!("{name} unguarded");
            each_sleeve(&mut plain.nodes, &|x| {
                x.params.remove("guard");
            });
            assert!(plain
                .sleeves()
                .iter()
                .all(|x| !x.params.contains_key("guard")));
            let g = app.save_blend(g).unwrap();
            let plain = app.save_blend(plain).unwrap();
            let rg = app
                .dispatch("blend_stress", json!({"id": g.id, "seeds": 3}))
                .unwrap();
            let rg: crate::blend_stress::BlendStressReport = serde_json::from_value(rg).unwrap();
            let rp = app.blend_stress(&plain.id, Some(3)).unwrap();
            assert_eq!(rg.scenarios.len(), rp.scenarios.len());
            assert!(
                rg.blowups <= rp.blowups && rg.worst_dd < rp.worst_dd,
                "{name}: guarded {} blow-ups / {:.3}, unguarded {} / {:.3}",
                rg.blowups,
                rg.worst_dd,
                rp.blowups,
                rp.worst_dd
            );
            for (a, b) in rg.scenarios.iter().zip(&rp.scenarios) {
                assert_eq!(a.id, b.id);
                assert_eq!((a.seeds, b.seeds), (3, 3), "{name} {}", a.id);
                if a.id != "steady_bull" {
                    assert!(
                        a.median_dd < b.median_dd,
                        "{name} {}: guarded {:.3}, unguarded {:.3}",
                        a.id,
                        a.median_dd,
                        b.median_dd
                    );
                }
            }
            if name == "Guarded aggressive" {
                // Unguarded, the leveraged sleeves blow up in sideways chop; guarded, fewer.
                assert!(rp.blowups > 0, "{rp:?}");
                assert!(rg.blowups < rp.blowups, "{} vs {}", rg.blowups, rp.blowups);
            }
        }
        let _ = std::fs::remove_dir_all(&h);
    }

    /// The three crash-aware templates (round 12) and the two references they compete with,
    /// through the app's `blend_stress` (3 seeds, deterministic). Synthetic scenarios, not market
    /// data.
    #[test]
    fn crash_aware_templates_in_the_crash_test() {
        let h = std::env::temp_dir().join(format!("bm-tpl-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        let app = AppService::open(&h).unwrap();
        let t = allocator_templates();
        let mut out: Vec<crate::blend_stress::BlendStressReport> = Vec::new();
        for name in [
            "Aggressive with diversified risk-off",
            "Guarded aggressive",
            "Crash-aware leverage",
            "Crash-aware core and satellite (60/40)",
            "Crash-aware capped",
        ] {
            let b = t.iter().find(|b| b.name == name).unwrap().clone();
            let b = app.save_blend(b).unwrap();
            let r = app.blend_stress(&b.id, Some(3)).unwrap();
            eprintln!(
                "STRESS {name}: {} blow-ups, worst {} {:.3}; {}",
                r.blowups,
                r.worst_scenario,
                r.worst_dd,
                r.scenarios
                    .iter()
                    .map(|x| format!("{} {:.3}/{}", x.id, x.median_dd, x.blowups))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            out.push(r);
        }
        let worst_ref = out[0].worst_dd.min(out[1].worst_dd);
        for r in &out[2..] {
            assert_eq!(r.seeds, 3);
            assert_eq!(r.blowups, 0, "{}: {r:?}", r.blend_name);
            assert!(
                r.worst_dd < worst_ref,
                "{}: worst median drawdown {:.3}, references {:.3} / {:.3}",
                r.blend_name,
                r.worst_dd,
                out[0].worst_dd,
                out[1].worst_dd
            );
        }
        let _ = std::fs::remove_dir_all(&h);
    }
}
