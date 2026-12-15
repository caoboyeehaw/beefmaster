//! `bm-lab generate --costs`: how much do trading costs and execution delay hurt the
//! generator's survivors, their blends and the allocator templates? **SYNTHETIC** prices only
//! (generated, not market data).
//!
//! * Rows: buy-and-hold SPY and QQQ, the survivors of `survivors.csv`, the seven survivor
//!   blends (`generated_blends::blend_rows`, decorrelated pick read from `blends.csv`) and the
//!   19 allocator templates: the rows of `generate --robust`'s chained test.
//! * Paths: the 120 screening paths the survivors were chosen on (12 scenarios x 10 seeds,
//!   scored on each path's out-of-sample second half, as `generate` does) and 20 fresh 20-year
//!   chained-regime paths (seeds from [`COST_SEED`], a range no earlier run used), scored over
//!   the whole 20 years.
//! * Costs: [`ADDED_BPS`] per side, added to every stock trade as `commission_bps` on top of
//!   the engine's default 2 bps slippage (so 0 added = the numbers every earlier run reported;
//!   totals 2 to 52 bps per side). Blends pay slippage plus commission on every dollar the
//!   allocator moves between strategies, as `bm_blend::alloc::run` does. Option premiums keep
//!   their per-contract commission and half-spread: the added cost reaches stock legs only.
//! * Delay: [`DELAYS`] days. The engine has no delay knob, so it is a wrapper here, not a
//!   change of engine semantics: the strategy runs once on time ([`Recorder`] keeps what it
//!   held each bar), then a [`Replay`] strategy sets, at the close of bar `i`, the target
//!   weights the on-time run traded to at the open of bar `i + 1 - d`. Each order is the
//!   strategy's own, filled `d` bars later at that later open. The replay reads only bars up to
//!   `i`, so it cannot look ahead (tested). A blend's allocator moves (every split it set) are
//!   applied `d` closes late too, over its strategies' delayed runs (`bm_blend::alloc::replay`).
//!   Option combos cannot be replayed as weights: a rule that trades options has no delayed
//!   number, and a blend keeps such a strategy on time (counted in the `note` column).
//! * Turnover: shares traded (buys plus sells) as a share of equity at that open, summed over
//!   a path's trading window and divided by its years; for a blend, each strategy's turnover
//!   weighted by the capital it held plus the allocator's moves.
//! * Break-even: the added cost at which a row's Sharpe falls to buy-and-hold SPY's at the same
//!   cost and delay (linear between grid points, extrapolated past 50 bps from the last
//!   segment and marked so).
//!
//! Writes `costs.csv` and `costs.md` next to `survivors.csv`, and `costs.svg` (drawn by
//! `cost_charts`). Every setting below was fixed before the first run.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::rf_series;
use bm_backtest::{
    BacktestRequest, BacktestResult, BarContext, Strategy, StrategyCategory, StrategyInfo,
};
use bm_blend::alloc::{Frame, Plan};
use bm_blend::{Blend, SleeveSpec};
use bm_core::Bar;

use crate::cli::write;
use crate::generated::{cut, f4, md_label, scenario_sets, score, synthetic_path, Agg, SYN};
use crate::generated_blends::{read_survivors, Item, RowDef, Survivor};
use crate::generated_robust::{chain, chain_rows, chain_stats, decor_from_blends, ChainAgg};
use crate::research_report::Table;
use crate::stress::{generate, World};

// ------------------------------------------------------------------ settings (fixed first)

/// Cost added per side, basis points of notional (on top of the engine's 2 bps slippage).
pub const ADDED_BPS: [f64; 5] = [0.0, 5.0, 10.0, 25.0, 50.0];
/// Days late a signal is executed.
pub const DELAYS: [usize; 3] = [0, 1, 2];
/// First seed of the chained paths (no earlier run used 9001 and up).
pub const COST_SEED: u64 = 9001;
pub const COST_SEEDS: u64 = 20;
/// Screening seeds per scenario (the 120 paths of `generate`'s full seeds).
pub const SCREEN_SEEDS: u64 = 10;
/// The two path sets.
pub const SETS: [&str; 2] = ["screen", "chained"];

/// The engine's default per-side slippage, which every earlier run paid.
pub fn base_slippage() -> f64 {
    BacktestRequest::default().slippage_bps
}

// ------------------------------------------------------------------ delay wrapper

/// What a strategy held at each close it saw: shares per universe symbol (after that bar's
/// open fills), the bar's open and close, the equity at the close and the cash yield.
#[derive(Debug, Clone, Default)]
pub struct Tape {
    pub symbols: Vec<String>,
    /// Absolute bar index of the first record.
    pub first: usize,
    pub shares: Vec<Vec<f64>>,
    pub open: Vec<Vec<f64>>,
    pub close: Vec<Vec<f64>>,
    pub equity: Vec<f64>,
    pub rate: Vec<f64>,
    /// Some bar held an option combo.
    pub options: bool,
}

impl Tape {
    fn record(&mut self, ctx: &BarContext) {
        if self.equity.is_empty() {
            self.first = ctx.i;
        }
        debug_assert_eq!(ctx.i, self.first + self.equity.len());
        let (mut sh, mut op, mut cl) = (Vec::new(), Vec::new(), Vec::new());
        for s in &self.symbols {
            let b = ctx.bars(s);
            sh.push(ctx.shares(s));
            op.push(b.open.last().copied().unwrap_or(f64::NAN));
            cl.push(b.close.last().copied().unwrap_or(f64::NAN));
        }
        self.shares.push(sh);
        self.open.push(op);
        self.close.push(cl);
        self.equity.push(ctx.equity());
        self.rate.push(ctx.rate());
        if !self.options && !ctx.combos().is_empty() {
            self.options = true;
        }
    }

    pub fn len(&self) -> usize {
        self.equity.len()
    }

    pub fn is_empty(&self) -> bool {
        self.equity.is_empty()
    }

    /// Equity at the open of record `k` (k >= 1) before its fills, as the engine sizes them:
    /// cash after a night's yield plus the shares held at the previous close, at this open.
    fn open_equity(&self, k: usize) -> f64 {
        let held = &self.shares[k - 1];
        let mut cash = self.equity[k - 1];
        let mut stock = 0.0;
        for (s, q) in held.iter().enumerate() {
            if *q != 0.0 {
                cash -= q * self.close[k - 1][s];
                stock += q * self.open[k][s];
            }
        }
        if cash > 0.0 {
            cash *= 1.0 + self.rate[k - 1] / 252.0;
        }
        cash + stock
    }

    /// The weights the run traded to at the open of absolute bar `j`: (symbol index, share of
    /// that open's equity) for every symbol whose holding changed there. Empty when it traded
    /// nothing or `j` is outside the tape.
    pub fn targets(&self, j: usize) -> Vec<(usize, f64)> {
        let Some(k) = j
            .checked_sub(self.first)
            .filter(|k| *k >= 1 && *k < self.len())
        else {
            return Vec::new();
        };
        let eq = self.open_equity(k);
        if !(eq.is_finite() && eq > 0.0) {
            return Vec::new();
        }
        let mut out = Vec::new();
        for s in 0..self.symbols.len() {
            let (a, b, o) = (self.shares[k - 1][s], self.shares[k][s], self.open[k][s]);
            if a != b && o.is_finite() && o > 0.0 {
                out.push((s, (b * o / eq).max(0.0)));
            }
        }
        out
    }

    /// Shares traded at the open of record `k` (buys plus sells) over the equity there; 0 for
    /// the first record.
    pub fn turnover(&self, k: usize) -> f64 {
        if k == 0 || k >= self.len() {
            return 0.0;
        }
        let eq = self.open_equity(k);
        if !(eq.is_finite() && eq > 0.0) {
            return 0.0;
        }
        let mut traded = 0.0;
        for s in 0..self.symbols.len() {
            let d = (self.shares[k][s] - self.shares[k - 1][s]).abs();
            if d > 0.0 && self.open[k][s].is_finite() {
                traded += d * self.open[k][s];
            }
        }
        traded / eq
    }
}

/// Runs a strategy unchanged and records its holdings on a [`Tape`].
pub struct Recorder<'a> {
    inner: Box<dyn Strategy + 'a>,
    pub tape: Tape,
}

impl<'a> Recorder<'a> {
    pub fn new(inner: Box<dyn Strategy + 'a>, universe: &[String]) -> Self {
        Self {
            inner,
            tape: Tape {
                symbols: universe.to_vec(),
                ..Tape::default()
            },
        }
    }
}

impl Strategy for Recorder<'_> {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        self.tape.record(ctx);
        self.inner.on_bar(ctx);
    }
}

/// The on-time run's trades, each placed `lag` closes late: at the close of bar `i` it sets
/// the weights the on-time run traded to at the open of bar `i + 1 - lag`, so they fill at
/// the open of bar `i + 1`. It reads the tape only at bars up to `i`.
pub struct Replay<'a> {
    tape: &'a Tape,
    lag: usize,
    info: StrategyInfo,
}

impl<'a> Replay<'a> {
    /// `lag` days late (at least 1: a lag of 0 would read the next open).
    pub fn delayed(tape: &'a Tape, info: StrategyInfo, lag: usize) -> Self {
        Self {
            tape,
            lag: lag.max(1),
            info,
        }
    }
    /// Lag 0: reads the next bar's trades (look-ahead). Only to check the replay reproduces
    /// the on-time run.
    #[cfg(test)]
    pub(crate) fn peek(tape: &'a Tape, info: StrategyInfo) -> Self {
        Self { tape, lag: 0, info }
    }
}

impl Strategy for Replay<'_> {
    fn info(&self) -> StrategyInfo {
        self.info.clone()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let Some(j) = (ctx.i + 1).checked_sub(self.lag) else {
            return;
        };
        for (s, w) in self.tape.targets(j) {
            ctx.set_weight(&self.tape.symbols[s], w);
        }
    }
}

// ------------------------------------------------------------------ units

/// One engine run: a catalog strategy with its symbols and parameters.
#[derive(Debug, Clone)]
pub struct Unit {
    pub strategy: String,
    pub symbols: Vec<String>,
    pub params: HashMap<String, f64>,
}

impl Unit {
    fn hold(sym: &str) -> Self {
        Unit {
            strategy: "buy_hold".into(),
            symbols: vec![sym.to_string()],
            params: HashMap::new(),
        }
    }
    fn rule(id: &str) -> Self {
        Unit {
            strategy: id.into(),
            symbols: Vec::new(),
            params: HashMap::new(),
        }
    }
    fn sleeve(s: &SleeveSpec) -> Self {
        Unit {
            strategy: s.strategy.clone(),
            symbols: s.symbols.clone(),
            params: s.params.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        }
    }
    /// The sleeve key format (`strategy|symbols|params`), so a rule and a blend's sleeve of
    /// the same rule share one run.
    pub fn key(&self) -> String {
        let mut p: Vec<(&String, &f64)> = self.params.iter().collect();
        p.sort_by(|a, b| a.0.cmp(b.0));
        let p: Vec<String> = p.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!(
            "{}|{}|{}",
            self.strategy,
            self.symbols.join(","),
            p.join(";")
        )
    }
    fn request(&self, base: &BacktestRequest) -> BacktestRequest {
        BacktestRequest {
            strategy: self.strategy.clone(),
            symbols: self.symbols.clone(),
            params: self.params.clone(),
            ..base.clone()
        }
    }
}

/// The units a row needs.
fn row_units(d: &RowDef) -> Vec<Unit> {
    match &d.item {
        Item::Hold(s) => vec![Unit::hold(s)],
        Item::Rule(id) => vec![Unit::rule(id)],
        Item::Blend(b) => b.sleeves().iter().map(Unit::sleeve).collect(),
    }
}

/// The symbols `bm_backtest::run` would trade for `req` (its `universe_for`).
pub(crate) fn universe(req: &BacktestRequest, info: &StrategyInfo) -> Result<Vec<String>, String> {
    if req.symbols.is_empty() {
        return Ok(info.required_symbols.clone());
    }
    if req.symbols.len() < info.min_symbols as usize {
        return Err(format!(
            "'{}' needs at least {} symbols",
            info.id, info.min_symbols
        ));
    }
    let mut seen: Vec<String> = Vec::new();
    for s in req.symbols.iter().take(info.max_symbols as usize) {
        if !seen.contains(s) {
            seen.push(s.clone());
        }
    }
    Ok(seen)
}

/// One run of a unit at one delay: the engine's result and the turnover of each of its bars.
#[derive(Debug, Clone)]
pub struct UnitRun {
    pub res: BacktestResult,
    pub turnover: Vec<f64>,
}

/// A unit at every delay of `delays` (on time first; `None` for a delay that cannot be
/// replayed because the unit trades options), and whether it trades options.
pub type UnitOut = (Vec<Option<UnitRun>>, bool);

/// Run `u` on `bars` with `base`'s dates and costs, on time and `delays` days late. The on-time
/// run is `bm_backtest::run` exactly (the same strategy object, universe and parameters).
pub fn run_unit(
    u: &Unit,
    base: &BacktestRequest,
    bars: &HashMap<String, Vec<Bar>>,
    delays: &[usize],
) -> Result<UnitOut, String> {
    let req = u.request(base);
    let (info, strat) =
        bm_backtest::strategy(&req.strategy, &req.params).map_err(|e| e.to_string())?;
    let uni = universe(&req, &info)?;
    let mut rec = Recorder::new(strat, &uni);
    let res = bm_backtest::run_strategy(&req, &mut rec, &uni, bars).map_err(|e| e.to_string())?;
    let tape = rec.tape;
    let options = tape.options || info.category == StrategyCategory::Options;
    let turns = |t: &Tape| (0..t.len()).map(|k| t.turnover(k)).collect::<Vec<f64>>();
    let mut out = Vec::with_capacity(delays.len());
    for &d in delays {
        if d == 0 {
            out.push(Some(UnitRun {
                res: res.clone(),
                turnover: turns(&tape),
            }));
        } else if options {
            out.push(None);
        } else {
            let replay = Replay::delayed(&tape, info.clone(), d);
            let mut rec2 = Recorder::new(Box::new(replay), &uni);
            let r = bm_backtest::run_strategy(&req, &mut rec2, &uni, bars)
                .map_err(|e| e.to_string())?;
            out.push(Some(UnitRun {
                res: r,
                turnover: turns(&rec2.tape),
            }));
        }
    }
    Ok((out, options))
}

// ------------------------------------------------------------------ rows on one world

/// One row at one cost and delay on one world: equity and turnover on the world calendar
/// (NaN / 0 where it has no bar), time in market, and strategies kept on time (options).
#[derive(Debug, Clone)]
pub struct RowRun {
    pub eq: Vec<f64>,
    pub turnover: Vec<f64>,
    pub exposure: f64,
    pub on_time: usize,
    /// A blend on time only: its turnover of each bar split by source ([`PARTS`]), on the
    /// world calendar (empty otherwise).
    pub parts: Vec<[f64; NPARTS]>,
}

/// Where a blend's turnover comes from: its strategies' own trading (weighted by the capital
/// each holds) and the allocator's moves, by why the split was set: a regime switch on the
/// SPY trend (price vs its SMA), on the VIX level, on the other signals (the credit, VIX term
/// structure or breadth filters, or the three-state risk score), a scheduled rebalance back to
/// target, or the drawdown guard tripping or releasing.
pub const PARTS: [&str; 6] = ["own", "trend", "vix", "signals", "rebalance", "guard"];
pub const NPARTS: usize = PARTS.len();

/// The [`PARTS`] index of one allocator move.
fn part_of(plan: &Plan, c: &bm_blend::alloc::SetCause) -> usize {
    use bm_blend::alloc::SetKind;
    match c.kind {
        SetKind::Rebalance | SetKind::Members => 4,
        SetKind::Guard => 5,
        SetKind::Switch => {
            let id = |i: Option<usize>| i.map_or("", |i| plan.nodes[i].id.as_str());
            if plan.nodes.iter().any(|n| n.id == "neutral") {
                return 3;
            }
            let side = if id(c.to) != "on" {
                id(c.to)
            } else {
                id(c.from)
            };
            match side {
                "off-vix" => 2,
                s if s.starts_with("off-") => 3,
                _ => 1,
            }
        }
    }
}

/// A blend's timeline and plan (they depend on the world, not on the cost).
pub struct BlendPrep {
    frame: Frame,
    plan: Plan,
    keys: Vec<String>,
    labels: Vec<String>,
}

pub fn prep_blend(b: &Blend, base: &BacktestRequest, w: &World) -> Result<BlendPrep, String> {
    if bm_blend::alloc::idle_plan(b, &b.sleeves()).is_some() {
        // Its replays would rebuild the strategies' growth without the idle-money rule.
        return Err("--costs does not model a strategy for idle money (round 22)".into());
    }
    if b.members_rule().is_some() {
        // Its replays would move the splits without the strategies' positions.
        return Err(
            "--costs does not model a split set by the strategies' positions (round 23)".into(),
        );
    }
    let frame = Frame::new(b, base, &w.bars)?;
    if frame.is_empty() {
        return Err("no bars in the requested window".into());
    }
    let sleeves = b.sleeves();
    let plan = Plan::of(b, &sleeves, &frame);
    Ok(BlendPrep {
        keys: sleeves.iter().map(|s| Unit::sleeve(s).key()).collect(),
        labels: sleeves.iter().map(SleeveSpec::label).collect(),
        frame,
        plan,
    })
}

fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

fn on_calendar(t: &[i64], v: &[f64], index: &HashMap<i64, usize>, n: usize, fill: f64) -> Vec<f64> {
    let mut out = vec![fill; n];
    for (t, x) in t.iter().zip(v) {
        if let Some(&i) = index.get(t) {
            out[i] = *x;
        }
    }
    out
}

/// A blend at every delay: the allocator's simulation on the strategies' on-time runs (what
/// `bm_blend::alloc::run` does), then each delay replays the same splits `d` closes late over
/// the strategies' delayed runs.
fn blend_runs(
    p: &BlendPrep,
    units: &HashMap<String, UnitOut>,
    delays: &[usize],
    initial: f64,
    cost: f64,
    index: &HashMap<i64, usize>,
    n_world: usize,
) -> Vec<Result<RowRun, String>> {
    let f = &p.frame;
    let n = f.len();
    let m = p.keys.len();
    let mut runs: Vec<&UnitOut> = Vec::with_capacity(m);
    for k in &p.keys {
        match units.get(k) {
            Some(u) => runs.push(u),
            None => return delays.iter().map(|_| Err(format!("{k}: no run"))).collect(),
        }
    }
    let on_time: Vec<&UnitRun> = match runs
        .iter()
        .map(|u| u.0.first().and_then(Option::as_ref))
        .collect::<Option<Vec<_>>>()
    {
        Some(v) => v,
        None => {
            return delays
                .iter()
                .map(|_| Err("no on-time run".into()))
                .collect()
        }
    };
    let r0: Vec<Vec<f64>> = on_time.iter().map(|u| f.ratios(&u.res)).collect();
    let sim = bm_blend::alloc::simulate(f, &r0, &p.plan, &p.labels, initial, cost);
    let cash: Vec<f64> = (0..n)
        .map(|k| {
            if k == 0 {
                1.0
            } else {
                f.base.equity[k] / f.base.equity[k - 1]
            }
        })
        .collect();
    let t: Vec<i64> = (0..n).map(|k| f.t(k)).collect();
    let mut out = Vec::new();
    for (di, &d) in delays.iter().enumerate() {
        // Each strategy's run at this delay (on time where options cannot be replayed).
        let mut kept = 0;
        let chosen: Vec<&UnitRun> = runs
            .iter()
            .zip(&on_time)
            .map(|(u, ot)| match u.0.get(di).and_then(Option::as_ref) {
                Some(r) => r,
                None => {
                    kept += 1;
                    *ot
                }
            })
            .collect();
        let mut moves: Vec<Option<Vec<f64>>> = vec![None; n];
        for (k, w) in &sim.sets {
            if k + d < n {
                moves[k + d] = Some(w.clone());
            }
        }
        let (equity, exposure, ratios) = if d == 0 {
            (
                sim.combined.equity.clone(),
                sim.combined.exposure,
                r0.clone(),
            )
        } else {
            let ratios: Vec<Vec<f64>> = chosen.iter().map(|u| f.ratios(&u.res)).collect();
            let (c, _) =
                bm_blend::alloc::replay(f, &ratios, &moves, &p.labels, initial, cost, 0, n);
            (c.equity, c.exposure, ratios)
        };
        // Turnover: each strategy's own, weighted by the capital it holds, plus the moves.
        let turn: Vec<HashMap<i64, f64>> = chosen
            .iter()
            .map(|u| {
                u.res
                    .t
                    .iter()
                    .zip(&u.turnover)
                    .map(|(t, x)| (day(*t), *x))
                    .collect()
            })
            .collect();
        // On time only: the move at each close and its source.
        let mut why: Vec<Option<usize>> = vec![None; if d == 0 { n } else { 0 }];
        if d == 0 {
            for ((k, _), c) in sim.sets.iter().zip(&sim.causes) {
                why[*k] = Some(part_of(&p.plan, c));
            }
        }
        let mut parts: Vec<[f64; NPARTS]> = vec![[0.0; NPARTS]; why.len()];
        let mut v = vec![0.0; m];
        let mut c = 1.0;
        let mut tv = vec![0.0; n];
        for k in 0..n {
            if k > 0 {
                c *= cash[k];
                for s in 0..m {
                    v[s] *= ratios[s][k];
                }
            }
            let total = c + v.iter().sum::<f64>();
            if total.is_nan() || total <= 0.0 {
                continue;
            }
            let dk = day(t[k]);
            let mut x = 0.0;
            for s in 0..m {
                if v[s] > 0.0 {
                    x += v[s] / total * turn[s].get(&dk).copied().unwrap_or(0.0);
                }
            }
            if let Some(pt) = parts.get_mut(k) {
                pt[0] = x;
            }
            if let Some(w) = &moves[k] {
                let moved: f64 = v.iter().zip(w).map(|(a, b)| (b * total - a).abs()).sum();
                x += moved / total;
                if let (Some(pt), Some(Some(j))) = (parts.get_mut(k), why.get(k)) {
                    pt[*j] += moved / total;
                }
                for s in 0..m {
                    v[s] = w[s] * total;
                }
                c = total - v.iter().sum::<f64>();
            }
            tv[k] = x;
        }
        let mut parts_cal: Vec<[f64; NPARTS]> = Vec::new();
        if !parts.is_empty() {
            parts_cal = vec![[0.0; NPARTS]; n_world];
            for (tk, pt) in t.iter().zip(&parts) {
                if let Some(&i) = index.get(tk) {
                    parts_cal[i] = *pt;
                }
            }
        }
        out.push(Ok(RowRun {
            eq: on_calendar(&t, &equity, index, n_world, f64::NAN),
            turnover: on_calendar(&t, &tv, index, n_world, 0.0),
            exposure,
            on_time: kept,
            parts: parts_cal,
        }));
    }
    out
}

/// `f(0..n)` on `threads` threads, results in index order.
fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let r = f(k);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((k, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Every row on one world at every cost of `added` and delay of `delays`:
/// `[row][cost][delay]`.
pub fn world_rows(
    rows: &[RowDef],
    w: &World,
    added: &[f64],
    delays: &[usize],
    threads: usize,
) -> Vec<Vec<Vec<Result<RowRun, String>>>> {
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let n_world = w.t.len();
    let base0 = BacktestRequest {
        start: Some(w.t[w.start]),
        ..BacktestRequest::default()
    };
    // Unique units, in first-seen order.
    let mut units: Vec<Unit> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for r in rows {
        for u in row_units(r) {
            if seen.insert(u.key()) {
                units.push(u);
            }
        }
    }
    let preps: Vec<Option<Result<BlendPrep, String>>> =
        parallel(rows.len(), threads, |k| match &rows[k].item {
            Item::Blend(b) => Some(prep_blend(b, &base0, w)),
            _ => None,
        });
    let mut out: Vec<Vec<Vec<Result<RowRun, String>>>> =
        (0..rows.len()).map(|_| Vec::new()).collect();
    for &a in added {
        let base = BacktestRequest {
            commission_bps: a,
            ..base0.clone()
        };
        let cost = base.slippage_bps + base.commission_bps;
        let res = parallel(units.len(), threads, |k| {
            run_unit(&units[k], &base, &w.bars, delays)
        });
        let mut ok: HashMap<String, UnitOut> = HashMap::new();
        let mut bad: HashMap<String, String> = HashMap::new();
        for (u, r) in units.iter().zip(res) {
            match r {
                Ok(x) => {
                    ok.insert(u.key(), x);
                }
                Err(e) => {
                    bad.insert(u.key(), e);
                }
            }
        }
        let per_row = parallel(rows.len(), threads, |k| -> Vec<Result<RowRun, String>> {
            let d = &rows[k];
            if let Some(e) = row_units(d).iter().find_map(|u| bad.get(&u.key())) {
                return delays.iter().map(|_| Err(e.clone())).collect();
            }
            match (&d.item, &preps[k]) {
                (Item::Blend(_), Some(Ok(p))) => {
                    blend_runs(p, &ok, delays, base.initial_cash, cost, &index, n_world)
                }
                (Item::Blend(_), Some(Err(e))) => delays.iter().map(|_| Err(e.clone())).collect(),
                _ => {
                    let u = &ok[&row_units(d)[0].key()];
                    u.0.iter()
                        .map(|r| match r {
                            Some(r) => Ok(RowRun {
                                eq: on_calendar(&r.res.t, &r.res.equity, &index, n_world, f64::NAN),
                                turnover: on_calendar(&r.res.t, &r.turnover, &index, n_world, 0.0),
                                exposure: r.res.metrics.exposure,
                                on_time: 0,
                                parts: Vec::new(),
                            }),
                            None => Err("trades options: delay not modelled".into()),
                        })
                        .collect()
                }
            }
        });
        for (o, r) in out.iter_mut().zip(per_row) {
            o.push(r);
        }
    }
    out
}

/// Turnover per year of one run over bars `start..` of a world.
fn turnover_per_year(r: &RowRun, t: &[i64], start: usize) -> f64 {
    let last = t.len() - 1;
    let years = (t[last] - t[start]) as f64 / 86_400.0 / 365.25;
    if years <= 0.0 {
        return f64::NAN;
    }
    r.turnover[start + 1..].iter().sum::<f64>() / years
}

/// Turnover per year of each source ([`PARTS`]) over bars `start..` of a world (`None` when
/// the run has no split).
fn parts_per_year(r: &RowRun, t: &[i64], start: usize) -> Option<[f64; NPARTS]> {
    if r.parts.is_empty() {
        return None;
    }
    let last = t.len() - 1;
    let years = (t[last] - t[start]) as f64 / 86_400.0 / 365.25;
    if years <= 0.0 {
        return None;
    }
    let mut out = [0.0; NPARTS];
    for pt in &r.parts[start + 1..] {
        for (o, x) in out.iter_mut().zip(pt) {
            *o += x;
        }
    }
    Some(out.map(|x| x / years))
}

// ------------------------------------------------------------------ the study

/// One row at one cost and delay over every path of one set.
#[derive(Debug, Clone, Default)]
pub struct Cell {
    /// Screening paths (out-of-sample halves).
    pub screen: Agg,
    /// Chained paths (whole 20 years).
    pub chain: ChainAgg,
    pub turn_screen: Vec<f64>,
    pub turn_chain: Vec<f64>,
    /// A blend's turnover per year by source ([`PARTS`]), one entry per path (on time only).
    pub parts_screen: Vec<[f64; NPARTS]>,
    pub parts_chain: Vec<[f64; NPARTS]>,
    /// Largest count of strategies kept on time (options) on any path.
    pub on_time: usize,
}

pub struct CostStudy {
    pub rows: Vec<RowDef>,
    /// `[row][cost][delay]`.
    pub cells: Vec<Vec<Vec<Cell>>>,
    pub added: Vec<f64>,
    pub delays: Vec<usize>,
    pub scenarios: Vec<String>,
    pub screen_seeds: u64,
    pub chain_first: u64,
    pub chain_seeds: u64,
    pub secs: f64,
}

fn need(rows: &[RowDef]) -> Vec<String> {
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for d in rows {
        for s in d.symbols() {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    need
}

fn empty_cells(rows: usize, added: &[f64], delays: &[usize]) -> Vec<Vec<Vec<Cell>>> {
    (0..rows)
        .map(|_| {
            added
                .iter()
                .map(|_| delays.iter().map(|_| Cell::default()).collect())
                .collect()
        })
        .collect()
}

/// Run every row on the screening paths (`screen_seeds` of each scenario of `sets`) and on
/// `chain_seeds` chained paths from `chain_first`.
#[allow(clippy::too_many_arguments)]
pub fn study(
    rows: Vec<RowDef>,
    sets: &[(crate::stress::Scenario, u64)],
    screen_seeds: u64,
    chain_first: u64,
    chain_seeds: u64,
    added: &[f64],
    delays: &[usize],
    threads: usize,
) -> CostStudy {
    let clock = Instant::now();
    let need = need(&rows);
    let mut cells = empty_cells(rows.len(), added, delays);
    // Screening paths.
    for (sc, first) in sets {
        for k in 0..screen_seeds {
            let seed = first + k;
            let w = generate(sc, seed, &need);
            let p = synthetic_path(sc, &w, seed);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let res = world_rows(&rows, &w, added, delays, threads);
            for (rc, rr) in cells.iter_mut().zip(res) {
                for (cc, cr) in rc.iter_mut().zip(rr) {
                    for (cell, r) in cc.iter_mut().zip(cr) {
                        match r {
                            Ok(r) => {
                                cell.screen
                                    .push(&p.scenario, Ok(score(&p, &r.eq, &rf, r.exposure)));
                                cell.turn_screen.push(turnover_per_year(&r, &w.t, w.start));
                                cell.parts_screen.extend(parts_per_year(&r, &w.t, w.start));
                                cell.on_time = cell.on_time.max(r.on_time);
                            }
                            Err(e) => cell.screen.push(&p.scenario, Err(e)),
                        }
                    }
                }
            }
            eprintln!(
                "generate --costs screen: {} seed {seed} done ({:.0} s)",
                sc.id,
                clock.elapsed().as_secs_f64()
            );
        }
    }
    // Chained paths.
    for seed in chain_first..chain_first + chain_seeds {
        let c = chain(seed);
        let w = generate(&c.scenario, seed, &need);
        let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
        let res = world_rows(&rows, &w, added, delays, threads);
        for (rc, rr) in cells.iter_mut().zip(res) {
            for (cc, cr) in rc.iter_mut().zip(rr) {
                for (cell, r) in cc.iter_mut().zip(cr) {
                    match r {
                        Ok(r) => {
                            cell.chain.runs.push(chain_stats(&r.eq, &rf, &w.t, w.start));
                            cell.turn_chain.push(turnover_per_year(&r, &w.t, w.start));
                            cell.parts_chain.extend(parts_per_year(&r, &w.t, w.start));
                            cell.on_time = cell.on_time.max(r.on_time);
                        }
                        Err(e) => {
                            cell.chain.errors += 1;
                            cell.chain.first_error.get_or_insert(e);
                        }
                    }
                }
            }
        }
        eprintln!(
            "generate --costs chained: seed {seed} done ({:.0} s)",
            clock.elapsed().as_secs_f64()
        );
    }
    CostStudy {
        rows,
        cells,
        added: added.to_vec(),
        delays: delays.to_vec(),
        scenarios: sets.iter().map(|(s, _)| s.id.to_string()).collect(),
        screen_seeds,
        chain_first,
        chain_seeds,
        secs: clock.elapsed().as_secs_f64(),
    }
}

// ------------------------------------------------------------------ numbers

fn mean(v: &[f64]) -> f64 {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

impl Cell {
    /// Sharpe of a set: mean out-of-sample Sharpe (screen) or median 20-year Sharpe (chained).
    pub fn sharpe(&self, set: &str) -> f64 {
        if set == "screen" {
            if self.screen.ran() {
                self.screen.oos_sharpe()
            } else {
                f64::NAN
            }
        } else if self.chain.runs.is_empty() {
            f64::NAN
        } else {
            self.chain.sharpe_median()
        }
    }
    pub fn cagr(&self, set: &str) -> f64 {
        if set == "screen" {
            if self.screen.ran() {
                self.screen.oos_cagr()
            } else {
                f64::NAN
            }
        } else if self.chain.runs.is_empty() {
            f64::NAN
        } else {
            self.chain.cagr_median()
        }
    }
    pub fn worst_dd(&self, set: &str) -> f64 {
        if set == "screen" {
            if self.screen.ran() {
                self.screen.oos_worst_dd()
            } else {
                f64::NAN
            }
        } else {
            self.chain.worst_dd()
        }
    }
    pub fn turnover(&self, set: &str) -> f64 {
        mean(if set == "screen" {
            &self.turn_screen
        } else {
            &self.turn_chain
        })
    }
    /// Mean turnover per year of each source ([`PARTS`]) over the paths of `set` (`None` for a
    /// row without an allocator).
    pub fn parts(&self, set: &str) -> Option<[f64; NPARTS]> {
        let v = if set == "screen" {
            &self.parts_screen
        } else {
            &self.parts_chain
        };
        if v.is_empty() {
            return None;
        }
        let mut out = [0.0; NPARTS];
        for (j, o) in out.iter_mut().enumerate() {
            *o = mean(&v.iter().map(|p| p[j]).collect::<Vec<_>>());
        }
        Some(out)
    }
    pub fn paths(&self, set: &str) -> (usize, usize) {
        if set == "screen" {
            (self.screen.paths.len(), self.screen.errors)
        } else {
            (self.chain.runs.len(), self.chain.errors)
        }
    }
}

/// Where a row's Sharpe falls to the reference's: the added cost (bps) and how it was found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BreakEven {
    /// Between two grid points.
    Within(f64),
    /// Past the last grid point, from the last segment's slope.
    Extrapolated(f64),
    /// Still above the reference at the last point, and not falling fast enough to meet it
    /// within [`EXTRAPOLATE_MAX`] times the last grid point.
    Never,
    /// At or below the reference already at the first point.
    Below,
    /// No numbers.
    Unknown,
}

impl BreakEven {
    pub fn bps(self) -> f64 {
        match self {
            BreakEven::Within(x) | BreakEven::Extrapolated(x) => x,
            _ => f64::NAN,
        }
    }
    pub fn note(self) -> &'static str {
        match self {
            BreakEven::Within(_) => "interpolated",
            BreakEven::Extrapolated(_) => "extrapolated",
            BreakEven::Never => "beyond range",
            BreakEven::Below => "below at 0",
            BreakEven::Unknown => "n/a",
        }
    }
    pub fn text(self) -> String {
        match self {
            BreakEven::Within(x) => format!("{x:.0}"),
            BreakEven::Extrapolated(x) => format!("~{x:.0}"),
            BreakEven::Never => format!(">{:.0}", EXTRAPOLATE_MAX * ADDED_BPS[ADDED_BPS.len() - 1]),
            BreakEven::Below => "below".into(),
            BreakEven::Unknown => "n/a".into(),
        }
    }
}

/// Extrapolate a break-even at most this many times the last grid point (past it: never).
pub const EXTRAPOLATE_MAX: f64 = 4.0;

/// The cost at which `row` (Sharpe per cost of `costs`) falls to `refs`'s.
pub fn break_even(costs: &[f64], row: &[f64], refs: &[f64]) -> BreakEven {
    let gap: Vec<f64> = row.iter().zip(refs).map(|(a, b)| a - b).collect();
    if gap.is_empty() || gap.iter().any(|g| !g.is_finite()) {
        return BreakEven::Unknown;
    }
    if gap[0] <= 0.0 {
        return BreakEven::Below;
    }
    for k in 1..gap.len() {
        if gap[k] <= 0.0 {
            let f = gap[k - 1] / (gap[k - 1] - gap[k]);
            return BreakEven::Within(costs[k - 1] + f * (costs[k] - costs[k - 1]));
        }
    }
    let n = gap.len();
    if n < 2 {
        return BreakEven::Never;
    }
    let slope = (gap[n - 1] - gap[n - 2]) / (costs[n - 1] - costs[n - 2]);
    let at = costs[n - 1] - gap[n - 1] / slope;
    if slope < 0.0 && at <= EXTRAPOLATE_MAX * costs[n - 1] {
        BreakEven::Extrapolated(at)
    } else {
        BreakEven::Never
    }
}

impl CostStudy {
    fn row(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }
    /// Sharpe of row `r` at every cost, at delay index `di`.
    pub fn curve(&self, r: usize, set: &str, di: usize) -> Vec<f64> {
        self.cells[r].iter().map(|c| c[di].sharpe(set)).collect()
    }
    pub fn break_even(&self, r: usize, set: &str, di: usize) -> BreakEven {
        let Some(spy) = self.row("hold-spy") else {
            return BreakEven::Unknown;
        };
        break_even(
            &self.added,
            &self.curve(r, set, di),
            &self.curve(spy, set, di),
        )
    }
    /// Rows of `kind`, best on-time zero-added-cost Sharpe of `set` first.
    pub fn ranked(&self, kind: &str, set: &str) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.rows.len())
            .filter(|r| self.rows[*r].kind == kind)
            .collect();
        v.sort_by(|a, b| {
            let (x, y) = (
                self.cells[*a][0][0].sharpe(set),
                self.cells[*b][0][0].sharpe(set),
            );
            // Rows the cost study can't score (NaN) go last, so "best" names a scored row.
            let key = |s: f64| if s.is_finite() { s } else { f64::NEG_INFINITY };
            key(y).total_cmp(&key(x)).then(a.cmp(b))
        });
        v
    }
}

// ------------------------------------------------------------------ outputs

pub const CSV_COLUMNS: [&str; 20] = [
    "data",
    "set",
    "row",
    "kind",
    "label",
    "added_bps",
    "total_bps",
    "delay_days",
    "paths",
    "errors",
    "sharpe",
    "cagr",
    "worst_dd",
    "turnover_per_year",
    "spy_sharpe",
    "sharpe_vs_on_time",
    "break_even_added_bps",
    "break_even_note",
    "kept_on_time",
    "note",
];

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn num(x: f64) -> String {
    if x.is_finite() {
        f4(x)
    } else {
        String::new()
    }
}

fn bps(x: f64) -> String {
    let s = format!("{x:.1}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

pub fn csv(st: &CostStudy) -> String {
    let mut s = format!(
        "# {SYN}, not market data: trading costs and execution delay (bm-lab generate --costs). \
set=screen: the {} screening paths ({} scenarios x {} seeds), out-of-sample second halves, mean \
Sharpe; set=chained: {} 20-year chained-regime paths from seed {}, median Sharpe over the whole \
window. added_bps: cost per side added as commission on top of the engine's {} bps slippage \
(total_bps = both). delay_days: every trade the strategy (and a blend's allocator) placed, \
filled that many days late. turnover_per_year: buys plus sells over equity, per year, mean of \
paths. break_even_added_bps: added cost at which sharpe falls to hold SPY's at the same cost and \
delay (on every row of the row's delay). kept_on_time: strategies that trade options and stayed \
on time.\n",
        st.scenarios.len() as u64 * st.screen_seeds,
        st.scenarios.len(),
        st.screen_seeds,
        st.chain_seeds,
        st.chain_first,
        bps(base_slippage()),
    );
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let spy = st.row("hold-spy");
    for set in SETS {
        for (r, d) in st.rows.iter().enumerate() {
            for (di, &delay) in st.delays.iter().enumerate() {
                let be = st.break_even(r, set, di);
                for (ci, &a) in st.added.iter().enumerate() {
                    let c = &st.cells[r][ci][di];
                    let (paths, errors) = c.paths(set);
                    let sh = c.sharpe(set);
                    let spy_sh = spy.map_or(f64::NAN, |k| st.cells[k][ci][di].sharpe(set));
                    let on_time = st.cells[r][ci][0].sharpe(set);
                    let note = if errors > 0 {
                        let e = if set == "screen" {
                            c.screen.first_error.clone()
                        } else {
                            c.chain.first_error.clone()
                        };
                        e.unwrap_or_default()
                    } else {
                        String::new()
                    };
                    let cells = [
                        "SYNTHETIC".to_string(),
                        set.to_string(),
                        d.id.clone(),
                        d.kind.to_string(),
                        csv_field(&d.name),
                        bps(a),
                        bps(a + base_slippage()),
                        delay.to_string(),
                        paths.to_string(),
                        errors.to_string(),
                        num(sh),
                        num(c.cagr(set)),
                        num(c.worst_dd(set)),
                        num(c.turnover(set)),
                        num(spy_sh),
                        num(sh - on_time),
                        num(be.bps()),
                        be.note().to_string(),
                        c.on_time.to_string(),
                        csv_field(&note),
                    ];
                    s.push_str(&cells.join(","));
                    s.push('\n');
                }
            }
        }
    }
    s
}

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "-".into()
    }
}

fn pc(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "-".into()
    }
}

fn median(v: &[f64]) -> f64 {
    let mut v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    crate::stress::median(&mut v)
}

/// How each existing number was reproduced at zero added cost and no delay: (file, rows
/// compared, largest absolute Sharpe difference).
pub fn reproduction(st: &CostStudy, survivors: &str, blends: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let t = Table::parse(survivors);
    let mut worst: f64 = 0.0;
    let mut n = 0;
    for r in &t.rows {
        let (Some(k), Some(x)) = (st.row(t.get(r, "id")), t.num(r, "full_oos_sharpe")) else {
            continue;
        };
        worst = worst.max((st.cells[k][0][0].sharpe("screen") - x).abs());
        n += 1;
    }
    out.push(format!(
        "`survivors.csv` `full_oos_sharpe`: {n} survivors compared, largest difference {worst:.4}"
    ));
    if let Some(b) = blends {
        let t = Table::parse(b);
        let mut worst: f64 = 0.0;
        let mut n = 0;
        for r in t.rows.iter().filter(|r| t.get(r, "scenario") == "all") {
            let (Some(k), Some(x)) = (st.row(t.get(r, "row")), t.num(r, "oos_sharpe")) else {
                continue;
            };
            worst = worst.max((st.cells[k][0][0].sharpe("screen") - x).abs());
            n += 1;
        }
        out.push(format!(
            "`blends.csv` `oos_sharpe` (SPY, QQQ, the best survivor, the crash-aware template, the blends): {n} rows compared, largest difference {worst:.4}"
        ));
    }
    out
}

/// One table: Sharpe at every added cost (on time), with 1- and 2-day delays at zero added
/// cost, turnover and break-even.
fn table(st: &CostStudy, set: &str, rows: &[usize]) -> String {
    let mut s = String::from("| row | kind |");
    for a in &st.added {
        let _ = write!(s, " +{} bps |", bps(*a));
    }
    for d in st.delays.iter().skip(1) {
        let _ = write!(s, " {d}d late |");
    }
    s.push_str(" turnover / yr | break-even (added bps) | label |\n|---|---|");
    for _ in 0..st.added.len() + st.delays.len() - 1 {
        s.push_str("---:|");
    }
    s.push_str("---:|---:|---|\n");
    for &r in rows {
        let d = &st.rows[r];
        let _ = write!(s, "| {} | {} |", d.id, d.kind);
        for c in &st.cells[r] {
            let _ = write!(s, " {} |", sh(c[0].sharpe(set)));
        }
        for c in st.cells[r][0].iter().skip(1) {
            let _ = write!(s, " {} |", sh(c.sharpe(set)));
        }
        let _ = writeln!(
            s,
            " {} | {} | {} |",
            pc(st.cells[r][0][0].turnover(set)),
            if d.id == "hold-spy" {
                "ref".to_string()
            } else {
                st.break_even(r, set, 0).text()
            },
            md_label(&cut(&d.name, 70))
        );
    }
    s
}

/// Medians of a group of rows: Sharpe at every cost (on time) and at each delay (zero added).
fn group_line(st: &CostStudy, set: &str, name: &str, rows: &[usize]) -> String {
    let mut s = format!("| {name} | {} |", rows.len());
    for (ci, _) in st.added.iter().enumerate() {
        let v: Vec<f64> = rows
            .iter()
            .map(|r| st.cells[*r][ci][0].sharpe(set))
            .collect();
        let _ = write!(s, " {} |", sh(median(&v)));
    }
    for di in 1..st.delays.len() {
        let v: Vec<f64> = rows
            .iter()
            .map(|r| st.cells[*r][0][0].sharpe(set) - st.cells[*r][0][di].sharpe(set))
            .collect();
        let _ = write!(s, " {} |", sh(median(&v)));
    }
    let tv: Vec<f64> = rows
        .iter()
        .map(|r| st.cells[*r][0][0].turnover(set))
        .collect();
    let be: Vec<f64> = rows
        .iter()
        .map(|r| match st.break_even(*r, set, 0) {
            BreakEven::Never => f64::INFINITY,
            BreakEven::Below => 0.0,
            b => b.bps(),
        })
        .collect();
    let mut be2: Vec<f64> = be.iter().copied().filter(|x| !x.is_nan()).collect();
    be2.sort_by(f64::total_cmp);
    let mid = if be2.is_empty() || rows.iter().all(|r| st.rows[*r].kind == "reference") {
        "-".to_string()
    } else {
        let m = be2[be2.len() / 2];
        if m.is_infinite() {
            BreakEven::Never.text()
        } else {
            format!("{m:.0}")
        }
    };
    let _ = writeln!(s, " {} | {mid} |", pc(median(&tv)));
    s
}

/// The groups of the summary tables. The top five survivors are always the five best on the
/// screening paths (the ones a user would have picked), whichever set is shown.
pub fn groups(st: &CostStudy, set: &str) -> Vec<(String, Vec<usize>)> {
    let top: Vec<usize> = st
        .ranked("survivor", "screen")
        .into_iter()
        .take(5)
        .collect();
    vec![
        ("SPY, QQQ".into(), st.ranked("reference", set)),
        ("top 5 survivors (screen)".into(), top),
        ("all survivors".into(), st.ranked("survivor", set)),
        ("survivor blends".into(), st.ranked("blend", set)),
        ("allocator templates".into(), st.ranked("template", set)),
    ]
}

pub fn markdown(st: &CostStudy, command: &str, repro: &[String]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Trading costs and execution delay (SYNTHETIC)\n");
    let _ = writeln!(
        s,
        "**SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (the `bm-lab stress` scenarios, the `unseen` shapes and chained regimes); none has been checked on real bars. Paper backtests only.\n"
    );
    let _ = writeln!(
        s,
        "Command: `{command}` ({:.0} s). Rows: buy-and-hold SPY and QQQ, {} survivors, {} survivor blends, {} allocator templates.\n",
        st.secs,
        st.rows.iter().filter(|r| r.kind == "survivor").count(),
        st.rows.iter().filter(|r| r.kind == "blend").count(),
        st.rows.iter().filter(|r| r.kind == "template").count(),
    );
    let _ = writeln!(s, "## How\n");
    let _ = writeln!(
        s,
        "- **Paths.** `screen`: the {} paths the survivors were chosen on ({} scenarios x {} seeds), each scored on its out-of-sample second half, mean Sharpe over paths (the number `survivors.csv` reports). `chained`: {} fresh 20-year chained-regime paths (seeds {}-{}), median Sharpe over the whole window.",
        st.scenarios.len() as u64 * st.screen_seeds,
        st.scenarios.len(),
        st.screen_seeds,
        st.chain_seeds,
        st.chain_first,
        st.chain_first + st.chain_seeds - 1
    );
    let _ = writeln!(
        s,
        "- **Costs.** +0, +5, +10, +25 and +50 bps per side are added to every stock trade as commission, on top of the engine's {} bps slippage that every earlier run already paid (totals {} bps). So +0 is exactly the earlier numbers. Blends pay slippage plus commission on every dollar the allocator moves between strategies, as the app's blend engine does. Option premiums keep their per-contract commission and half-spread (the added cost reaches stock legs only).",
        bps(base_slippage()),
        st.added
            .iter()
            .map(|a| bps(a + base_slippage()))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        s,
        "- **Delay.** The engine has no delay setting, so a wrapper in `bm-lab` does it without changing engine semantics: each strategy runs once on time while its holdings are recorded, then a replay strategy places, at each close, the target weights the on-time run traded to `d` days earlier; they fill at the next open, `d` days late. It reads nothing after the bar it is on (a test changes every price after a bar and checks the delayed equity up to it is unchanged; another checks a zero-day replay reproduces the on-time run). A blend's allocator moves are applied `d` closes late over its strategies' delayed runs. Option combos cannot be replayed as weights: a rule that trades options gets no delayed number, and a blend keeps such a strategy on time (`kept_on_time` in the CSV)."
    );
    let _ = writeln!(
        s,
        "- **Turnover** is buys plus sells over equity, per year (100% = the whole account traded once a year), at +0 bps and on time. Cost drag is roughly turnover x total bps per side. **Break-even** is the added cost at which a row's Sharpe falls to buy-and-hold SPY's at the same cost (linear between grid points; `~` = extrapolated past +50 from the last segment; `below` = under SPY already at +0; `never` = not falling).\n"
    );
    let _ = writeln!(s, "## Reproduction check (+0 bps, on time)\n");
    for l in repro {
        let _ = writeln!(s, "- {l}");
    }
    s.push('\n');
    for set in SETS {
        let title = if set == "screen" {
            "Screening paths (out-of-sample halves, mean Sharpe)"
        } else {
            "Chained 20-year paths (median Sharpe)"
        };
        let _ = writeln!(s, "## {title}\n");
        let _ = writeln!(s, "Group medians: Sharpe at each added cost (on time), Sharpe lost to a 1- and 2-day delay (+0 bps), turnover and break-even.\n");
        let mut h = String::from("| group | rows |");
        for a in &st.added {
            let _ = write!(h, " +{} bps |", bps(*a));
        }
        for d in st.delays.iter().skip(1) {
            let _ = write!(h, " loss {d}d |");
        }
        h.push_str(" turnover / yr | break-even |\n|---|---:|");
        for _ in 0..st.added.len() + st.delays.len() + 1 {
            h.push_str("---:|");
        }
        s.push_str(&h);
        s.push('\n');
        for (name, rows) in groups(st, set) {
            s.push_str(&group_line(st, set, &name, &rows));
        }
        s.push('\n');
        let mut order = st.ranked("reference", set);
        order.extend(st.ranked("survivor", set));
        order.extend(st.ranked("blend", set));
        order.extend(st.ranked("template", set));
        let _ = writeln!(s, "Every row (Sharpe; `Nd late` at +0 bps):\n");
        s.push_str(&table(st, set, &order));
        s.push('\n');
    }
    s.push_str(&parts_section(st));
    let _ = writeln!(s, "## Findings (SYNTHETIC)\n");
    for l in findings(st) {
        let _ = writeln!(s, "- {l}");
    }
    s
}

/// Where the allocator rows' turnover comes from, on the screening paths (+0 bps, on time).
pub fn parts_section(st: &CostStudy) -> String {
    let mut rows: Vec<usize> = st.ranked("blend", "screen");
    rows.extend(st.ranked("template", "screen"));
    rows.retain(|r| st.cells[*r][0][0].parts("screen").is_some());
    if rows.is_empty() {
        return String::new();
    }
    let mut s = String::from("## Turnover by source (screening paths, +0 bps, on time)\n\n");
    s.push_str("Turnover per year of each row with an allocator, split by where it comes from: `own` = its strategies' own trading, weighted by the capital each holds; the allocator's moves between strategies when the split is set: `trend` = a regime switch on SPY crossing its SMA, `vix` = on the VIX level, `signals` = on the credit, VIX term-structure or breadth filters or the three-state risk score, `rebalance` = a scheduled trade back to target, `guard` = the drawdown guard tripping or releasing. Parts add up to the total. Mean over paths.\n\n");
    s.push_str("| row | total |");
    for p in PARTS {
        let _ = write!(s, " {p} |");
    }
    s.push_str(" own share |\n|---|---:|");
    for _ in 0..=NPARTS {
        s.push_str("---:|");
    }
    s.push('\n');
    for r in rows {
        let Some(p) = st.cells[r][0][0].parts("screen") else {
            continue;
        };
        let total: f64 = p.iter().sum();
        let _ = write!(s, "| {} | {} |", st.rows[r].id, pc(total));
        for x in p {
            let _ = write!(s, " {} |", pc(x));
        }
        let share = if total > 0.0 { p[0] / total } else { f64::NAN };
        let _ = writeln!(s, " {} |", pc(share));
    }
    s.push('\n');
    s
}

/// Plain sentences from the numbers.
pub fn findings(st: &CostStudy) -> Vec<String> {
    let mut v = Vec::new();
    let Some(spy) = st.row("hold-spy") else {
        return v;
    };
    let at = |a: f64| st.added.iter().position(|x| (*x - a).abs() < 1e-9);
    let (Some(c10), Some(c25)) = (at(10.0), at(25.0)) else {
        return v;
    };
    let d1 = 1.min(st.delays.len() - 1);
    let top: Vec<usize> = st
        .ranked("survivor", "screen")
        .into_iter()
        .take(5)
        .collect();
    let blend = st.ranked("blend", "screen").first().copied();
    let tmpl = st.ranked("template", "screen").first().copied();
    for set in SETS {
        let s = |r: usize, ci: usize, di: usize| st.cells[r][ci][di].sharpe(set);
        let med = |rows: &[usize], ci: usize, di: usize| {
            median(&rows.iter().map(|r| s(*r, ci, di)).collect::<Vec<_>>())
        };
        let surv = st.ranked("survivor", set);
        let tmpls = st.ranked("template", set);
        let above = |rows: &[usize], ci: usize| {
            rows.iter()
                .filter(|r| s(**r, ci, 0) > s(spy, ci, 0))
                .count()
        };
        let mut line = format!(
            "**{set}** (hold SPY {}): top-5 survivors (picked on the screen) median Sharpe {} at +0, {} at +10, {} at +25 bps, {} one day late",
            sh(s(spy, 0, 0)),
            sh(med(&top, 0, 0)),
            sh(med(&top, c10, 0)),
            sh(med(&top, c25, 0)),
            sh(med(&top, 0, d1)),
        );
        if let Some(b) = blend {
            let _ = write!(
                line,
                "; best blend {} {} / {} / {} / {}",
                st.rows[b].id,
                sh(s(b, 0, 0)),
                sh(s(b, c10, 0)),
                sh(s(b, c25, 0)),
                sh(s(b, 0, d1))
            );
        }
        if let Some(t) = tmpl {
            let _ = write!(
                line,
                "; best template {} {} / {} / {} / {}",
                st.rows[t].id,
                sh(s(t, 0, 0)),
                sh(s(t, c10, 0)),
                sh(s(t, c25, 0)),
                sh(s(t, 0, d1))
            );
        }
        let _ = write!(
            line,
            ". Above SPY: survivors {} of {} at +0, {} at +10, {} at +25; templates {} of {} at +0, {} at +10.",
            above(&surv, 0),
            surv.len(),
            above(&surv, c10),
            above(&surv, c25),
            above(&tmpls, 0),
            tmpls.len(),
            above(&tmpls, c10),
        );
        v.push(line);
    }
    let be: Vec<BreakEven> = st
        .ranked("survivor", "screen")
        .iter()
        .map(|r| st.break_even(*r, "screen", 0))
        .collect();
    let bps_of: Vec<f64> = be.iter().map(|b| b.bps()).collect();
    let lo = be
        .iter()
        .copied()
        .filter(|b| b.bps().is_finite())
        .min_by(|a, b| a.bps().total_cmp(&b.bps()));
    let hi = be
        .iter()
        .copied()
        .filter(|b| b.bps().is_finite())
        .max_by(|a, b| a.bps().total_cmp(&b.bps()));
    let turn = |kind: &str| {
        median(
            &st.ranked(kind, "screen")
                .iter()
                .map(|r| st.cells[*r][0][0].turnover("screen"))
                .collect::<Vec<_>>(),
        )
    };
    v.push(format!(
        "Break-even on the screen (added bps per side where Sharpe meets hold SPY's): survivors median {:.0} (range {} to {}). Turnover medians: survivors {}, blends {}, templates {} a year. Cost drag is about turnover x total bps per side.",
        median(&bps_of),
        lo.map_or("-".into(), BreakEven::text),
        hi.map_or("-".into(), BreakEven::text),
        pc(turn("survivor")),
        pc(turn("blend")),
        pc(turn("template")),
    ));
    v
}

// ------------------------------------------------------------------ entry point

#[allow(clippy::too_many_arguments)]
pub fn main(
    out: &Path,
    chart: &Path,
    screen_seeds: u64,
    chain_first: u64,
    chain_seeds: u64,
    scenarios: &Option<Vec<String>>,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let read = |f: &str| {
        std::fs::read_to_string(out.join(f))
            .map_err(|e| format!("read {}: {e}", out.join(f).display()))
    };
    let surv_text = read("survivors.csv")?;
    let blends_text = read("blends.csv")?;
    let surv: Vec<Survivor> = read_survivors(&surv_text)?;
    let decor = decor_from_blends(&blends_text, &surv)?;
    let rows = chain_rows(&surv, &decor)?;
    let sets = scenario_sets(scenarios);
    if sets.is_empty() {
        return Err("no scenario matches --scenarios".into());
    }
    eprintln!(
        "generate --costs: {} rows, {} screening paths, {chain_seeds} chained paths, {} costs x {} delays, {threads} threads",
        rows.len(),
        sets.len() as u64 * screen_seeds,
        ADDED_BPS.len(),
        DELAYS.len()
    );
    let st = study(
        rows,
        &sets,
        screen_seeds,
        chain_first,
        chain_seeds,
        &ADDED_BPS,
        &DELAYS,
        threads,
    );
    let repro = reproduction(&st, &surv_text, Some(&blends_text));
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&st);
    write(&out.join("costs.csv"), &text)?;
    write(&out.join("costs.md"), &markdown(&st, command, &repro))?;
    let src = out.join("costs.csv").display().to_string();
    let svg = crate::cost_charts::costs_chart(&text, &src)?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    for l in &repro {
        println!("{l}");
    }
    for l in findings(&st) {
        println!("{l} (SYNTHETIC)");
    }
    eprintln!(
        "wrote {}/{{costs.csv,costs.md}} and {} in {:.0} s",
        out.display(),
        chart.display(),
        st.secs
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generated_blends::{blend_row, equity, template_spec, TEMPLATE};
    use crate::stress::Scenario;

    fn hold(sym: &str) -> RowDef {
        RowDef {
            id: format!("hold-{}", sym.to_lowercase()),
            name: format!("hold {sym}"),
            kind: "reference",
            item: Item::Hold(sym.into()),
            app: true,
            how: String::new(),
        }
    }

    fn rule(id: &str) -> RowDef {
        RowDef {
            id: id.into(),
            name: id.into(),
            kind: "survivor",
            item: Item::Rule(id.into()),
            app: true,
            how: String::new(),
        }
    }

    fn template() -> RowDef {
        blend_row(
            "crash-aware-core-and-satellite-60-40",
            "template",
            &template_spec(TEMPLATE).unwrap(),
            String::new(),
        )
        .unwrap()
    }

    fn world(rows: &[RowDef], sc: &str, seed: u64) -> World {
        let sc: Scenario = crate::stress::scenarios()
            .into_iter()
            .find(|s| s.id == sc)
            .unwrap();
        generate(&sc, seed, &need(rows))
    }

    /// `w` with every price after bar `cut` moved (a different future, the same past).
    fn new_future(w: &World, cut: usize) -> World {
        let t_cut = w.t[cut];
        let mut bars = w.bars.clone();
        for (k, v) in bars.values_mut().enumerate() {
            for (i, b) in v.iter_mut().enumerate().filter(|(_, b)| b.t > t_cut) {
                let f = 1.0 + 0.03 * (((i * 7 + k * 13) % 11) as f64 - 5.0) / 5.0;
                b.open *= f;
                b.high *= f * 1.01;
                b.low *= f * 0.99;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        World {
            t: w.t.clone(),
            start: w.start,
            phases: w.phases.clone(),
            bars,
            fallback: w.fallback.clone(),
        }
    }

    fn same(a: &[f64], b: &[f64]) -> bool {
        a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x == y || (x.is_nan() && y.is_nan()))
    }

    #[test]
    fn zero_cost_on_time_reproduces_the_existing_runs() {
        // SPY, a survivor and the crash-aware template, exactly as `generate`,
        // `generate --blend` and `generate --robust` run them.
        let rows = vec![hold("SPY"), rule("gen_0346"), template()];
        let w = world(&rows, "v_crash_2020", 1);
        let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let res = world_rows(&rows, &w, &[0.0], &[0], 2);
        let sc = crate::stress::scenarios()
            .into_iter()
            .find(|s| s.id == "v_crash_2020")
            .unwrap();
        let p = synthetic_path(&sc, &w, 1);
        let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
        for (d, r) in rows.iter().zip(&res) {
            let got = r[0][0].as_ref().unwrap();
            let (eq, x) = equity(d, &w, &index).unwrap();
            assert!(same(&got.eq, &eq), "{}", d.id);
            assert_eq!(got.exposure, x, "{}", d.id);
            assert_eq!(got.on_time, 0);
            let (a, b) = (
                score(&p, &got.eq, &rf, got.exposure),
                score(&p, &eq, &rf, x),
            );
            assert_eq!(a.0.oos.sharpe, b.0.oos.sharpe, "{}", d.id);
            assert!(a.0.oos.sharpe.is_finite());
            // It traded: turnover is positive, and a blend's includes its strategies' trades.
            assert!(turnover_per_year(got, &w.t, w.start) > 0.0, "{}", d.id);
        }
        // `generate`'s own call for the survivor gives the same out-of-sample Sharpe.
        let (own, _) = crate::generated::run_path(&p, "gen_0346", &[], &rf).unwrap();
        let got = res[1][0][0].as_ref().unwrap();
        assert_eq!(
            score(&p, &got.eq, &rf, got.exposure).0.oos.sharpe,
            own.oos.sharpe
        );
    }

    #[test]
    fn turnover_parts_add_up_and_the_slow_templates_trade_less() {
        // Every bar of a blend on time: own trading plus each kind of allocator move is the
        // total; rules and later delays carry no parts. The three round-17 slow templates
        // turn over less than the templates they slow down on a choppy path.
        let specs = bm_blend::templates::allocator_specs();
        let row = |name: &str| {
            let spec = specs.iter().find(|s| s.name == name).unwrap();
            blend_row(
                &crate::generated_robust::slug(name),
                "template",
                spec,
                String::new(),
            )
            .unwrap()
        };
        let pairs = [
            ("Levered trend rider", "Slow levered trend rider"),
            (
                "Family-balanced aggressive",
                "Slow family-balanced aggressive",
            ),
            (
                "Generated survivors core and satellite (60/40)",
                "Slow generated survivors core and satellite",
            ),
        ];
        let mut rows = vec![rule("gen_0346")];
        for (a, b) in pairs {
            rows.push(row(a));
            rows.push(row(b));
        }
        let w = world(&rows, "sideways_chop", 3);
        let res = world_rows(&rows, &w, &[0.0], &[0, 1], 2);
        assert!(res[0][0][0].as_ref().unwrap().parts.is_empty());
        let mut total = Vec::new();
        for (d, r) in rows.iter().zip(&res).skip(1) {
            let got = r[0][0].as_ref().unwrap();
            assert_eq!(got.parts.len(), got.turnover.len(), "{}", d.id);
            for (p, t) in got.parts.iter().zip(&got.turnover) {
                assert!((p.iter().sum::<f64>() - t).abs() < 1e-9, "{}", d.id);
            }
            assert!(r[0][1].as_ref().unwrap().parts.is_empty(), "{}", d.id);
            let per = parts_per_year(got, &w.t, w.start).unwrap();
            let all = turnover_per_year(got, &w.t, w.start);
            assert!((per.iter().sum::<f64>() - all).abs() < 1e-6, "{}", d.id);
            total.push(all);
        }
        for (k, (a, b)) in pairs.iter().enumerate() {
            assert!(
                total[2 * k + 1] < total[2 * k],
                "{b} {} vs {a} {}",
                total[2 * k + 1],
                total[2 * k]
            );
        }
    }

    #[test]
    fn more_cost_never_helps() {
        let rows = vec![hold("SPY"), rule("gen_0346"), rule("gen_0028"), template()];
        let w = world(&rows, "sideways_chop", 2);
        let res = world_rows(&rows, &w, &ADDED_BPS, &[0, 1], 2);
        let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
        for (d, r) in rows.iter().zip(&res) {
            for di in 0..2 {
                let last: Vec<f64> = r
                    .iter()
                    .map(|c| {
                        let e = &c[di].as_ref().unwrap().eq;
                        *e.iter().rev().find(|x| x.is_finite()).unwrap()
                    })
                    .collect();
                let sharpe: Vec<f64> = r
                    .iter()
                    .map(|c| chain_stats(&c[di].as_ref().unwrap().eq, &rf, &w.t, w.start).sharpe)
                    .collect();
                for k in 1..last.len() {
                    assert!(last[k] < last[k - 1], "{} delay {di}: {last:?}", d.id);
                    assert!(sharpe[k] <= sharpe[k - 1] + 1e-12, "{} {sharpe:?}", d.id);
                }
            }
        }
    }

    #[test]
    fn the_delay_wrapper_does_not_look_ahead() {
        let rows = vec![rule("gen_0346"), rule("gen_2261"), template()];
        let w = world(&rows, "slow_crash_2008", 1);
        let cut = w.start + (w.t.len() - w.start) / 2;
        let w2 = new_future(&w, cut);
        let a = world_rows(&rows, &w, &[0.0], &DELAYS, 2);
        let b = world_rows(&rows, &w2, &[0.0], &DELAYS, 2);
        for (k, d) in rows.iter().enumerate() {
            let on_time = &a[k][0][0].as_ref().unwrap().eq;
            for di in 0..DELAYS.len() {
                let (x, y) = (
                    &a[k][0][di].as_ref().unwrap().eq,
                    &b[k][0][di].as_ref().unwrap().eq,
                );
                // The same past gives the same equity up to the cut, whatever comes after.
                assert!(same(&x[..=cut], &y[..=cut]), "{} delay {di}", d.id);
                assert!(!same(x, y), "{} the future did change", d.id);
                if di > 0 {
                    assert!(!same(x, on_time), "{} delay {di} changed nothing", d.id);
                }
            }
        }
    }

    #[test]
    fn a_zero_day_replay_reproduces_the_on_time_run() {
        let rows = vec![rule("gen_0346")];
        let w = world(&rows, "slow_crash_2008", 3);
        let base = BacktestRequest {
            start: Some(w.t[w.start]),
            ..BacktestRequest::default()
        };
        for id in ["gen_0346", "gen_2261", "gen_1812"] {
            let req = Unit::rule(id).request(&base);
            let (info, strat) = bm_backtest::strategy(id, &req.params).unwrap();
            let uni = universe(&req, &info).unwrap();
            let mut rec = Recorder::new(strat, &uni);
            let on = bm_backtest::run_strategy(&req, &mut rec, &uni, &w.bars).unwrap();
            assert!(!rec.tape.options);
            let peek = Replay::peek(&rec.tape, info.clone());
            let mut rec2 = Recorder::new(Box::new(peek), &uni);
            let re = bm_backtest::run_strategy(&req, &mut rec2, &uni, &w.bars).unwrap();
            assert_eq!(on.equity.len(), re.equity.len());
            for (x, y) in on.equity.iter().zip(&re.equity) {
                assert!((x - y).abs() <= 1e-9 * x.abs(), "{id}: {x} vs {y}");
            }
            // The recorded holdings match too, so turnover is the same.
            for k in 0..rec.tape.len() {
                let (p, q) = (rec.tape.turnover(k), rec2.tape.turnover(k));
                assert!((p - q).abs() < 1e-9, "{id} bar {k}: {p} vs {q}");
            }
            // A delayed replay never reads past the bar it is on.
            assert!(rec.tape.targets(rec.tape.first + rec.tape.len()).is_empty());
        }
    }

    #[test]
    fn options_rules_get_no_delayed_number() {
        let rows = vec![rule("gen_1948")];
        let w = world(&rows, "v_crash_2020", 1);
        let res = world_rows(&rows, &w, &[0.0], &DELAYS, 1);
        assert!(res[0][0][0].is_ok());
        for r in res[0][0].iter().skip(1) {
            let e = r.as_ref().unwrap_err();
            assert!(e.contains("options"), "{e}");
        }
    }

    #[test]
    fn break_even_interpolates_and_flags() {
        let c = ADDED_BPS;
        let spy = [0.4, 0.4, 0.4, 0.4, 0.4];
        let b = break_even(&c, &[0.6, 0.5, 0.45, 0.3, 0.1], &spy);
        assert!(
            matches!(b, BreakEven::Within(_)) && (b.bps() - 15.0).abs() < 1e-9,
            "{b:?}"
        );
        let b = break_even(&c, &[0.6, 0.58, 0.56, 0.5, 0.45], &spy);
        assert!(
            matches!(b, BreakEven::Extrapolated(_)) && (b.bps() - 75.0).abs() < 1e-9,
            "{b:?}"
        );
        assert_eq!(
            break_even(&c, &[0.6, 0.6, 0.6, 0.6, 0.6], &spy),
            BreakEven::Never
        );
        assert_eq!(
            break_even(&c, &[0.3, 0.2, 0.1, 0.0, -0.1], &spy),
            BreakEven::Below
        );
        assert_eq!(
            break_even(&c, &[0.6, f64::NAN, 0.5, 0.4, 0.3], &spy),
            BreakEven::Unknown
        );
        assert_eq!(BreakEven::Extrapolated(80.4).text(), "~80");
    }

    #[test]
    fn unit_keys_match_sleeve_keys() {
        for spec in bm_blend::templates::allocator_specs() {
            if let Ok(b) = spec.blend() {
                for s in b.sleeves() {
                    assert_eq!(Unit::sleeve(&s).key(), s.key());
                }
            }
        }
        assert_eq!(
            Unit::rule("gen_0346").key(),
            SleeveSpec::new("gen_0346", &[], &[], 0.1).key()
        );
    }

    #[test]
    fn a_small_study_writes_labelled_files() {
        let rows = vec![hold("SPY"), hold("QQQ"), rule("gen_0346"), template()];
        let sets = scenario_sets(&Some(vec!["v_crash_2020".into()]));
        let st = study(rows, &sets, 1, COST_SEED, 1, &[0.0, 25.0], &[0, 1], 2);
        let text = csv(&st);
        assert!(text.starts_with("# SYNTHETIC scenarios, not market data"));
        let t = Table::parse(&text);
        assert_eq!(t.header, CSV_COLUMNS);
        // 2 sets x 4 rows x 2 delays x 2 costs.
        assert_eq!(t.rows.len(), 32);
        assert!(t.rows.iter().all(|r| t.get(r, "data") == "SYNTHETIC"));
        let r = t
            .rows
            .iter()
            .find(|r| {
                t.get(r, "set") == "chained"
                    && t.get(r, "row") == "gen_0346"
                    && t.get(r, "added_bps") == "25"
                    && t.get(r, "delay_days") == "1"
            })
            .unwrap();
        assert_eq!(t.get(r, "total_bps"), "27");
        assert_eq!(t.get(r, "paths"), "1");
        assert!(t.num(r, "turnover_per_year").unwrap() > 0.0);
        let md = markdown(&st, "bm-lab generate --costs", &[]);
        assert!(md.contains("SYNTHETIC scenarios, not market data"));
        assert!(md.contains("| gen_0346 | survivor |"));
        let svg = crate::cost_charts::costs_chart(&text, "costs.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
    }
}
