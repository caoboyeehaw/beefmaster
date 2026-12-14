//! `bm-lab zoo --daily`: the strategy zoo from daily bars, for when market data is available.
//!
//! Every catalog strategy's parameter grid (a few points per strategy x symbol, always
//! including the defaults) is crossed with the lab's symbol groups: well over a thousand
//! configurations, no puts unless `--allow-puts`. Each runs once over the window; configs are
//! ranked on the first `is_frac` of it (in-sample) and the rest (out-of-sample) is only
//! reported. The best few dozen distinct strategy x symbol configs then go to the blend search
//! ([`bm_blend::search::run`]) as candidates, which ranks blends on the same in-sample part,
//! and the top blends are exported with their daily history (`LabDaily`) next to the folds
//! zoo's exports.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::grid::{axes, configs, GridCtx};
use bm_backtest::{catalog, BacktestRequest, Metrics, StrategyCategory, StrategyInfo};
use bm_blend::alloc::{regime_nodes, Frame};
use bm_blend::history::{BlendRun, RunSource};
use bm_blend::search::{self, Score, SearchResult, SearchSpec};
use bm_blend::{Blend, SleeveSpec};
use bm_core::Bar;

use crate::cli::{ASSET_STRATEGIES, BASKET, EQUITY_SINGLE, VIX_STRATEGIES};
use crate::proof::{pct, ymd};
use crate::universe::{
    basket_costs, BIOTECH, COMMISSION_BPS, HIGHRISK, INDEX, LARGECAP, OPTION_COMMISSION, TECH,
    VIX_SYMBOLS,
};
use crate::zoo::{caveats, clear_exports, thousands, write_export};

/// One configuration: a catalog strategy on symbols with parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct ZooConfig {
    pub group: String,
    pub strategy: String,
    pub symbols: Vec<String>,
    pub params: BTreeMap<String, f64>,
}

impl ZooConfig {
    pub fn sleeve(&self) -> SleeveSpec {
        SleeveSpec {
            strategy: self.strategy.clone(),
            symbols: self.symbols.clone(),
            params: self.params.clone(),
            weight: 1.0,
        }
    }

    /// Strategy and symbols (parameters left out).
    pub fn row(&self) -> String {
        format!("{} on {}", self.strategy, self.symbols.join("+"))
    }
}

/// The lab's groups: single-symbol strategies on the index, tech, high-risk and biotech
/// symbols, basket strategies on each of those lists and the large caps, the multi-asset
/// strategies on their default ETFs, and the leveraged-ETF additions (`LEVERED_RUNS`).
/// (`highvol` is picked by live dollar volume and overlaps these; it is left out.)
pub fn default_groups() -> Vec<(String, Vec<String>)> {
    let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    vec![
        ("index".into(), v(INDEX)),
        ("tech".into(), v(TECH)),
        ("highrisk".into(), v(HIGHRISK)),
        ("biotech".into(), v(BIOTECH)),
        ("largecap".into(), v(LARGECAP)),
        ("assets".into(), Vec::new()),
        ("levered".into(), Vec::new()),
    ]
}

/// The `levered` group: catalog additions S69-S78, and the consensus rules (S106-S110, whose
/// panel reads fixed symbols), on fixed symbols (empty = the strategy's defaults). Leveraged
/// ETFs, sector baskets and Treasuries are in no other group.
const LEVERED_RUNS: &[(&str, &[&str])] = &[
    ("lev_rotation", &[]),
    ("lev_dual_momentum", &[]),
    ("lev_dip_buyer", &[]),
    ("lev_dip_buyer", &["SPY", "UPRO"]),
    ("lev_dip_buyer", &["SMH", "SOXL"]),
    ("sector_momentum_crash", &[]),
    ("high52_breakout_atr", &[]),
    ("lev_seasonal", &[]),
    ("lev_seasonal", &["UPRO"]),
    ("iv_rank_covered_call", &[]),
    ("iv_rank_covered_call", &["SOXL"]),
    ("momentum_overwrite", &["TQQQ"]),
    ("trend_call_overlay", &["TQQQ"]),
    ("consensus_trend", &[]),
    ("consensus_lev", &[]),
    ("consensus_calls", &[]),
    ("consensus_lev_braked", &[]),
    ("consensus_slow", &[]),
];

/// Additions (S69-S78) that also run as baskets on every group's own list.
const GROUP_BASKETS: [&str; 2] = ["accel_momentum", "high52_breakout_atr"];

/// Symbols of one `LEVERED_RUNS` entry.
fn levered_symbols(info: &StrategyInfo, syms: &[&str]) -> Vec<String> {
    if syms.is_empty() {
        info.required_symbols.clone()
    } else {
        syms.iter().map(|s| s.to_string()).collect()
    }
}

fn is_single(info: &StrategyInfo) -> bool {
    (EQUITY_SINGLE.contains(&info.id.as_str()) || info.category == StrategyCategory::Options)
        && info.min_symbols <= 1
}

/// Up to `per_cell` grid points of one strategy: the defaults first, then evenly spaced
/// points of the rest of its grid.
fn cell(info: &StrategyInfo, ctx: GridCtx, per_cell: usize) -> Vec<BTreeMap<String, f64>> {
    let all = configs(&info.id, &axes(&info.id, ctx));
    let rest = &all[1..];
    let mut out: Vec<BTreeMap<String, f64>> = vec![BTreeMap::new()];
    let k = per_cell.saturating_sub(1).min(rest.len());
    for i in 0..k {
        let j = if k == 1 {
            rest.len() / 2
        } else {
            i * (rest.len() - 1) / (k - 1)
        };
        let c: BTreeMap<String, f64> = rest[j].iter().map(|(a, b)| (a.clone(), *b)).collect();
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Every configuration to test. `median` gives a symbol's median price (option widths).
pub fn generate(
    groups: &[(String, Vec<String>)],
    strategies: Option<&[String]>,
    allow_puts: bool,
    per_cell: usize,
    median: &dyn Fn(&str) -> f64,
) -> Vec<ZooConfig> {
    let infos: Vec<StrategyInfo> = catalog()
        .into_iter()
        .filter(|i| allow_puts || !bm_blend::uses_puts(&i.id))
        .filter(|i| strategies.is_none_or(|l| l.iter().any(|x| x == &i.id)))
        .collect();
    let mut out = Vec::new();
    let mut singles_done: BTreeSet<String> = BTreeSet::new();
    let push = |out: &mut Vec<ZooConfig>, g: &str, info: &StrategyInfo, syms: &[String]| {
        let ctx = GridCtx {
            median_price: median(&syms[0]),
            n_symbols: syms.len(),
        };
        for params in cell(info, ctx, per_cell) {
            out.push(ZooConfig {
                group: g.to_string(),
                strategy: info.id.clone(),
                symbols: syms.to_vec(),
                params,
            });
        }
    };
    for (g, syms) in groups {
        if g == "assets" {
            for info in infos
                .iter()
                .filter(|i| ASSET_STRATEGIES.contains(&i.id.as_str()))
            {
                if !info.required_symbols.is_empty() {
                    push(&mut out, g, info, &info.required_symbols);
                }
            }
            continue;
        }
        if g == "levered" {
            for (id, syms) in LEVERED_RUNS {
                if let Some(info) = infos.iter().find(|i| i.id == *id) {
                    push(&mut out, g, info, &levered_symbols(info, syms));
                }
            }
            continue;
        }
        if g != "largecap" {
            for s in syms {
                if !singles_done.insert(s.clone()) {
                    continue;
                }
                for info in infos.iter().filter(|i| is_single(i)) {
                    if VIX_STRATEGIES.contains(&info.id.as_str())
                        && !VIX_SYMBOLS.contains(&s.as_str())
                    {
                        continue;
                    }
                    push(&mut out, g, info, std::slice::from_ref(s));
                }
            }
        }
        for info in infos
            .iter()
            .filter(|i| BASKET.contains(&i.id.as_str()) || GROUP_BASKETS.contains(&i.id.as_str()))
        {
            if syms.len() >= info.min_symbols as usize && syms.len() <= info.max_symbols as usize {
                push(&mut out, g, info, syms);
            }
        }
    }
    out
}

/// One configuration's run.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigRun {
    pub cfg: ZooConfig,
    pub is: Metrics,
    pub oos: Metrics,
    pub full: Metrics,
    pub is_score: f64,
    pub oos_score: f64,
    pub synthetic_options: bool,
}

/// What the daily zoo was asked to do.
#[derive(Debug, Clone, PartialEq)]
pub struct DailySpec {
    pub from: i64,
    pub to: Option<i64>,
    pub is_frac: f64,
    pub per_cell: usize,
    /// Distinct configs handed to the blend search.
    pub candidates: usize,
    pub max_sleeves: u32,
    /// Blends exported.
    pub export: usize,
    pub score: Score,
    pub allow_puts: bool,
    pub strategies: Option<Vec<String>>,
    pub groups: Vec<(String, Vec<String>)>,
    pub threads: usize,
}

impl Default for DailySpec {
    fn default() -> Self {
        Self {
            from: crate::proof::day_of("2012-01-01").unwrap_or(0) * 86_400,
            to: None,
            is_frac: 0.7,
            per_cell: 3,
            candidates: 24,
            max_sleeves: 3,
            export: 3,
            score: Score::Aggressive,
            allow_puts: false,
            strategies: None,
            groups: default_groups(),
            threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        }
    }
}

pub struct DailyZoo {
    pub generated: usize,
    /// Configs that could not run (missing data or an engine error).
    pub failed: Vec<String>,
    pub runs: Vec<ConfigRun>,
    pub split_t: i64,
    pub t0: i64,
    pub t1: i64,
    pub search: SearchResult,
    pub spec: SearchSpec,
    pub exports: Vec<(Blend, BlendRun)>,
}

fn median_price(bars: &[Bar]) -> f64 {
    let mut v: Vec<f64> = bars
        .iter()
        .map(|b| b.close)
        .filter(|x| x.is_finite() && *x > 0.0)
        .collect();
    if v.is_empty() {
        return 100.0;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn window_metrics(f: &Frame, eq: &[f64], from: usize, to: usize) -> Metrics {
    let to = to.min(eq.len());
    if to < from + 2 {
        return Metrics::default();
    }
    let t: Vec<i64> = (from..to).map(|k| f.t(k)).collect();
    bm_backtest::compute_metrics(&eq[from..to], &f.rf()[from..to], &t, &[], 1.0)
}

/// Spearman rank correlation.
pub fn spearman(a: &[f64], b: &[f64]) -> f64 {
    let rank = |v: &[f64]| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|i, j| v[*i].total_cmp(&v[*j]));
        let mut r = vec![0.0; v.len()];
        for (k, i) in idx.into_iter().enumerate() {
            r[i] = k as f64;
        }
        r
    };
    let (ra, rb) = (rank(a), rank(b));
    let n = a.len() as f64;
    if a.len() < 3 {
        return 0.0;
    }
    let m = (n - 1.0) / 2.0;
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in ra.iter().zip(&rb) {
        sab += (x - m) * (y - m);
        saa += (x - m).powi(2);
        sbb += (y - m).powi(2);
    }
    if saa > 0.0 && sbb > 0.0 {
        sab / (saa * sbb).sqrt()
    } else {
        0.0
    }
}

/// Screen every config, search blends of the best, backtest and package the top blends.
/// `synthetic` marks the exported histories as made-up data (tests).
pub fn build(
    d: &DailySpec,
    data: &HashMap<String, Vec<Bar>>,
    synthetic: bool,
) -> Result<DailyZoo, String> {
    let mut spec = crate::daily::spec_for(d.from, d.to, "SPY", d.score, d.max_sleeves, d.is_frac);
    spec.allow_puts = d.allow_puts;
    spec.smas = vec![0, 200];
    spec.vix_max = vec![0.0, 30.0];
    spec.top = d.export.max(1) as u32;
    let probe = Blend {
        id: "zoo".into(),
        name: "zoo".into(),
        symbols: vec!["SPY".into()],
        nodes: regime_nodes(0, 0.0, &[], &[]),
        ..Default::default()
    };
    let f = Frame::new(&probe, &spec.request, data)?;
    let n = f.len();
    if n < 60 {
        return Err("the window has fewer than 60 trading days".into());
    }
    let split = ((n as f64) * spec.is_frac.clamp(0.5, 0.9)) as usize;
    let median = |s: &str| data.get(s).map_or(100.0, |b| median_price(b));
    let cfgs = generate(
        &d.groups,
        d.strategies.as_deref(),
        d.allow_puts,
        d.per_cell,
        &median,
    );
    let generated = cfgs.len();
    eprintln!("{} configs on {} threads", thousands(generated), d.threads);

    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, Result<ConfigRun, String>)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..d.threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(c) = cfgs.get(i) else { break };
                let res = run_one(c, &spec, &f, split, data);
                results
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((i, res));
                let k = done.fetch_add(1, Ordering::Relaxed) + 1;
                if k.is_multiple_of(250) || k == cfgs.len() {
                    eprintln!("  {k}/{} configs", cfgs.len());
                }
            });
        }
    });
    let mut results = results.into_inner().unwrap_or_else(|e| e.into_inner());
    results.sort_by_key(|x| x.0);
    let (mut runs, mut failed) = (Vec::new(), Vec::new());
    for (_, r) in results {
        match r {
            Ok(x) => runs.push(x),
            Err(e) => failed.push(e),
        }
    }
    runs.sort_by(|a, b| {
        b.is_score
            .total_cmp(&a.is_score)
            .then_with(|| a.cfg.row().cmp(&b.cfg.row()))
    });

    // The best distinct strategy x symbol configs, at most three per symbol set.
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut per_sym: HashMap<String, usize> = HashMap::new();
    let mut cands: Vec<SleeveSpec> = Vec::new();
    for r in runs
        .iter()
        .filter(|r| r.is_score.is_finite() && r.is.trades > 0)
    {
        if cands.len() >= d.candidates {
            break;
        }
        let sym = r.cfg.symbols.join("+");
        if per_sym.get(&sym).copied().unwrap_or(0) >= 3 || !seen.insert(r.cfg.row()) {
            continue;
        }
        *per_sym.entry(sym).or_default() += 1;
        cands.push(r.cfg.sleeve());
    }
    if cands.is_empty() {
        return Err("no configuration ran with trades in-sample".into());
    }
    spec.candidates = cands;
    let search = search::run(&spec, data)?;
    let split_t = f.t(split.min(n - 1));
    let mut exports = Vec::new();
    for (k, c) in search.candidates.iter().take(d.export).enumerate() {
        let mut b = c.blend.clone();
        b.id = format!("zoo-daily-{}", k + 1);
        let names: Vec<String> = b.sleeves().iter().map(SleeveSpec::label).collect();
        b.name = format!("Zoo daily #{}: {}", k + 1, names.join(" + "))
            .chars()
            .take(60)
            .collect();
        b.updated = f.t(n - 1);
        b.validate()?;
        let bt = bm_blend::backtest(&b, &spec.request, data)?;
        let mut run = BlendRun::from_result(&b, &bt, RunSource::LabDaily, f.t(n - 1));
        run.split_t = Some(split_t);
        run.is_metrics = Some(c.is.clone());
        run.oos_metrics = Some(c.oos.clone());
        run.synthetic_data = synthetic;
        let mut notes = vec![format!(
            "Strategy zoo (daily): {} configs screened in-sample ({} to {}), the best {} distinct ones searched as blends; this was #{} by in-sample {:?} score. Out of sample from {}.",
            thousands(generated),
            ymd(f.t(0)),
            ymd(split_t),
            spec.candidates.len(),
            k + 1,
            d.score,
            ymd(split_t)
        )];
        notes.extend(
            caveats()
                .into_iter()
                .filter(|c| !c.starts_with("Yearly points")),
        );
        for x in &run.notes {
            if !notes.contains(x) {
                notes.push(x.clone());
            }
        }
        run.notes = notes;
        exports.push((b, run));
    }
    Ok(DailyZoo {
        generated,
        failed,
        runs,
        split_t,
        t0: f.t(0),
        t1: f.t(n - 1),
        search,
        spec,
        exports,
    })
}

fn run_one(
    c: &ZooConfig,
    spec: &SearchSpec,
    f: &Frame,
    split: usize,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<ConfigRun, String> {
    if let Some(s) = c.symbols.iter().find(|s| !data.contains_key(*s)) {
        return Err(format!("{}: no data for {s}", c.row()));
    }
    let costs = basket_costs(&c.symbols);
    let req = BacktestRequest {
        strategy: c.strategy.clone(),
        symbols: c.symbols.clone(),
        params: c.params.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        commission_bps: COMMISSION_BPS,
        slippage_bps: costs.slippage_bps,
        option_commission: OPTION_COMMISSION,
        option_half_spread_pct: costs.option_half_spread_pct,
        ..spec.request.clone()
    };
    let r = bm_backtest::run(&req, data).map_err(|e| format!("{}: {e}", c.row()))?;
    let ratios = f.ratios(&r);
    let n = f.len();
    let mut eq = vec![1.0; n];
    for k in 1..n {
        eq[k] = eq[k - 1] * ratios[k];
    }
    let mut is = window_metrics(f, &eq, 0, split);
    // Trades in the in-sample part (a strategy idle until a late listing has none).
    is.trades = r.trades.iter().filter(|t| t.entry_t < f.t(split)).count() as u32;
    let oos = window_metrics(f, &eq, split, n);
    Ok(ConfigRun {
        is_score: spec.score.of(&is),
        oos_score: spec.score.of(&oos),
        full: window_metrics(f, &eq, 0, n),
        is,
        oos,
        cfg: c.clone(),
        synthetic_options: r.synthetic_option_prices,
    })
}

fn params_text(p: &BTreeMap<String, f64>) -> String {
    if p.is_empty() {
        return "defaults".into();
    }
    p.iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// Write `daily/zoo-daily.md`, `daily/configs.csv` and the exports under `out`.
pub fn write(z: &DailyZoo, d: &DailySpec, out: &Path, command: &str) -> Result<(), String> {
    let dir = out.join("daily");
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    clear_exports(out, &["zoo-daily-"], None);
    for (b, r) in &z.exports {
        write_export(out, b, r, "daily")?;
    }
    let mut csv = String::from("is_rank,group,strategy,symbols,params,synthetic_options,is_score,oos_score,is_cagr,is_sharpe,is_maxdd,oos_cagr,oos_sharpe,oos_maxdd,full_cagr,full_sharpe,full_maxdd\n");
    for (i, r) in z.runs.iter().enumerate() {
        let _ = writeln!(
            csv,
            "{},{},{},{},{},{},{:.4},{:.4},{:.4},{:.3},{:.4},{:.4},{:.3},{:.4},{:.4},{:.3},{:.4}",
            i + 1,
            r.cfg.group,
            r.cfg.strategy,
            r.cfg.symbols.join("+"),
            params_text(&r.cfg.params),
            r.synthetic_options,
            r.is_score,
            r.oos_score,
            r.is.cagr,
            r.is.sharpe,
            r.is.max_drawdown,
            r.oos.cagr,
            r.oos.sharpe,
            r.oos.max_drawdown,
            r.full.cagr,
            r.full.sharpe,
            r.full.max_drawdown
        );
    }
    crate::cli::write(&dir.join("configs.csv"), &csv)?;

    let split = ymd(z.split_t);
    let is_s: Vec<f64> = z.runs.iter().map(|r| r.is_score).collect();
    let oos_s: Vec<f64> = z.runs.iter().map(|r| r.oos_score).collect();
    let med = |v: &mut Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
    };
    let top_n = d.candidates.min(z.runs.len());
    let mut md = String::from("# Strategy zoo from daily bars\n\n");
    let _ = write!(
        md,
        "Generated by `{command}`. Do not edit by hand; rerun the command.\n\n\
         **Backtests and paper results do not guarantee live returns.**\n\n\
         - Configs tested: **{}** ({} ran, {} could not run), {} per strategy x symbol cell from the catalog's parameter grids, {}.\n\
         - Window {} to {}; ranked on {} to {split} (in-sample, {:?} score); {split} to {} is out of sample and never used to choose.\n\
         - In-sample vs out-of-sample score, Spearman rank correlation across all configs: {:.2}. Median out-of-sample score of the top {top_n} by in-sample score {:.2} vs {:.2} for all configs.\n\n",
        thousands(z.generated),
        thousands(z.runs.len()),
        z.failed.len(),
        d.per_cell,
        if d.allow_puts { "puts allowed" } else { "no strategies that trade puts" },
        ymd(z.t0),
        ymd(z.t1),
        ymd(z.t0),
        d.score,
        ymd(z.t1),
        spearman(&is_s, &oos_s),
        med(&mut z.runs.iter().take(top_n).map(|r| r.oos_score).collect()),
        med(&mut oos_s.clone()),
    );
    md.push_str("## Top 25 configs by in-sample score\n\n| # | Strategy | Symbols | Params | IS CAGR | IS Sharpe | OOS CAGR | OOS Sharpe | OOS max DD |\n|---|---|---|---|---|---|---|---|---|\n");
    for (i, r) in z.runs.iter().take(25).enumerate() {
        let syms = r.cfg.symbols.join("+");
        let _ = writeln!(
            md,
            "| {} | {}{} | {} | {} | {} | {:.2} | {} | {:.2} | {} |",
            i + 1,
            r.cfg.strategy,
            if r.synthetic_options { " †" } else { "" },
            if syms.len() > 30 {
                format!("{} symbols", r.cfg.symbols.len())
            } else {
                syms
            },
            params_text(&r.cfg.params),
            pct(r.is.cagr),
            r.is.sharpe,
            pct(r.oos.cagr),
            r.oos.sharpe,
            pct(r.oos.max_drawdown)
        );
    }
    let _ = write!(
        md,
        "\n## Blends of the top {} distinct configs\n\n{} blends tried by `bm_blend::search` (up to {} strategies, trend filters {:?}, VIX ceilings {:?}), ranked in-sample.\n\n| # | Blend | IS CAGR | IS Sharpe | OOS CAGR | OOS Sharpe | OOS max DD | Held up |\n|---|---|---|---|---|---|---|---|\n",
        z.spec.candidates.len(),
        thousands(z.search.tried as usize),
        z.spec.max_sleeves,
        z.spec.smas,
        z.spec.vix_max
    );
    for c in &z.search.candidates {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.2} | {} | {:.2} | {} | {} |",
            c.rank,
            c.blend.name,
            pct(c.is.cagr),
            c.is.sharpe,
            pct(c.oos.cagr),
            c.oos.sharpe,
            pct(c.oos.max_drawdown),
            if c.held_up { "yes" } else { "no" }
        );
    }
    let _ = writeln!(
        md,
        "| | SPY buy-and-hold | {} | {:.2} | {} | {:.2} | {} | |",
        pct(z.search.benchmark_is.cagr),
        z.search.benchmark_is.sharpe,
        pct(z.search.benchmark_oos.cagr),
        z.search.benchmark_oos.sharpe,
        pct(z.search.benchmark_oos.max_drawdown)
    );
    md.push_str("\nExported: ");
    let ids: Vec<String> = z
        .exports
        .iter()
        .map(|(b, _)| format!("`{}`", b.id))
        .collect();
    md.push_str(&ids.join(", "));
    md.push_str(" (`blends/<id>.json`, `history/<id>-daily.json`).\n\n## Caveats\n\n");
    md.push_str("- The screen runs each config at the lab's per-symbol cost tier; the blend search reruns the chosen ones at its uniform costs (3 bps slippage, 4% option half-spread).\n- Daily Sharpe here is annualised and in excess of the cash yield, unlike the folds zoo's yearly Sharpe.\n");
    for c in caveats().iter().filter(|c| !c.starts_with("Yearly points")) {
        let _ = writeln!(md, "- {c}");
    }
    for nte in &z.search.notes {
        let _ = writeln!(md, "- {nte}");
    }
    if !z.failed.is_empty() {
        let shown: Vec<&str> = z.failed.iter().take(10).map(String::as_str).collect();
        let _ = writeln!(
            md,
            "- Could not run ({}): {}{}.",
            z.failed.len(),
            shown.join("; "),
            if z.failed.len() > 10 { "; ..." } else { "" }
        );
    }
    crate::cli::write(&dir.join("zoo-daily.md"), &md)
}

const USAGE: &str =
    "usage: bm-lab zoo --daily [--from 2012-01-01] [--to YYYY-MM-DD] [--out docs/lab/zoo] \
[--is-frac 0.7] [--per-cell 3] [--candidates 24] [--max-sleeves 3] [--export 3] \
[--score aggressive|sharpe|cagr] [--strategies a,b] [--symbols A,B] [--allow-puts] [--threads N]";

fn parse(args: &[String]) -> Result<Option<(DailySpec, PathBuf)>, String> {
    let date = |s: &str| {
        crate::proof::day_of(s)
            .map(|d| d * 86_400)
            .ok_or_else(|| format!("bad date '{s}', want YYYY-MM-DD"))
    };
    let list = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let mut d = DailySpec::default();
    let mut out = PathBuf::from("docs/lab/zoo");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--from" => d.from = date(val()?)?,
            "--to" => d.to = Some(date(val()?)?),
            "--out" => out = PathBuf::from(val()?),
            "--is-frac" => d.is_frac = val()?.parse().map_err(|_| "bad --is-frac")?,
            "--per-cell" => d.per_cell = val()?.parse().map_err(|_| "bad --per-cell")?,
            "--candidates" => d.candidates = val()?.parse().map_err(|_| "bad --candidates")?,
            "--max-sleeves" => d.max_sleeves = val()?.parse().map_err(|_| "bad --max-sleeves")?,
            "--export" => d.export = val()?.parse().map_err(|_| "bad --export")?,
            "--score" => d.score = Score::parse(val()?).ok_or("bad --score")?,
            "--strategies" => d.strategies = Some(list(val()?)),
            "--symbols" => {
                let s: Vec<String> = list(val()?).into_iter().map(|x| x.to_uppercase()).collect();
                d.groups = vec![("custom".into(), s)];
            }
            "--allow-puts" => d.allow_puts = true,
            "--threads" => d.threads = val()?.parse().map_err(|_| "bad --threads")?,
            "-h" | "--help" => return Ok(None),
            x => return Err(format!("unknown argument '{x}'\n{USAGE}")),
        }
    }
    if !(0.5..=0.9).contains(&d.is_frac) {
        return Err("--is-frac is 0.5 to 0.9".into());
    }
    d.per_cell = d.per_cell.clamp(1, 50);
    d.candidates = d.candidates.clamp(2, 40);
    Ok(Some((d, out)))
}

/// `bm-lab zoo --daily`: loads bars through the lab's usual path (Yahoo with the cache).
pub fn main(args: &[String]) -> Result<(), String> {
    let Some((d, out)) = parse(args)? else {
        println!("{USAGE}");
        return Ok(());
    };
    let mut need: BTreeSet<String> = ["SPY", "^IRX", "^TNX", "^VIX", "^VIX3M", "AGG"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for (g, syms) in &d.groups {
        need.extend(syms.iter().cloned());
        if g == "assets" {
            for info in catalog()
                .iter()
                .filter(|i| ASSET_STRATEGIES.contains(&i.id.as_str()))
            {
                need.extend(info.required_symbols.iter().cloned());
            }
        }
        if g == "levered" {
            let cat = catalog();
            for (id, syms) in LEVERED_RUNS {
                if let Some(info) = cat.iter().find(|i| i.id == *id) {
                    need.extend(levered_symbols(info, syms));
                }
            }
        }
    }
    let yahoo = bm_data::Yahoo::new(crate::cli::cache_dir());
    let load_from = d.from - 2 * 365 * 86_400;
    let to = d.to.unwrap_or_else(bm_data::now);
    eprintln!(
        "loading {} symbols (cache: {})",
        need.len(),
        crate::cli::cache_dir().display()
    );
    let mut data = HashMap::new();
    for s in &need {
        match crate::cli::fetch(&yahoo, s, load_from, to) {
            Ok(b) => {
                data.insert(s.clone(), b);
            }
            Err(e) => eprintln!("  {s}: {e}"),
        }
    }
    if !data.contains_key("SPY") {
        return Err("no data for SPY: this command needs daily bars (run it where Yahoo is reachable, or with a filled cache)".into());
    }
    let z = build(&d, &data, false)?;
    let mut command = String::from("bm-lab zoo --daily");
    for a in args {
        command.push(' ');
        command.push_str(a);
    }
    write(&z, &d, &out, &command)?;
    for (b, r) in &z.exports {
        let oos = r.oos_metrics.clone().unwrap_or_default();
        println!(
            "{}: OOS CAGR {} Sharpe {:.2} max DD {} (SPY OOS CAGR {} Sharpe {:.2})",
            b.name,
            pct(oos.cagr),
            oos.sharpe,
            pct(oos.max_drawdown),
            pct(z.search.benchmark_oos.cagr),
            z.search.benchmark_oos.sharpe
        );
    }
    eprintln!(
        "wrote {}/daily/{{zoo-daily.md,configs.csv}} and {} blends",
        out.display(),
        z.exports.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    static N: AtomicU32 = AtomicU32::new(0);

    fn tmp(name: &str) -> PathBuf {
        let n = N.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("bm-lab-zoo-{}-{n}-{name}", std::process::id()))
    }

    /// A drifting random walk on weekdays from 2010.
    fn walk(n: usize, seed: u64, drift: f64, vol: f64) -> Vec<Bar> {
        let (mut x, mut px) = (seed, 100.0f64);
        let mut out = Vec::new();
        let mut day = crate::proof::day_of("2010-01-04").unwrap();
        while out.len() < n {
            if (day + 3).rem_euclid(7) < 5 {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let u = (x >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
                px *= 1.0 + drift + vol * u;
                out.push(Bar {
                    t: day * 86_400 + 75_600,
                    open: px,
                    high: px * 1.01,
                    low: px * 0.99,
                    close: px,
                    adj_close: px,
                    volume: 1e6,
                });
            }
            day += 1;
        }
        out
    }

    fn data() -> HashMap<String, Vec<Bar>> {
        HashMap::from([
            ("SPY".to_string(), walk(1_500, 1, 0.0004, 0.025)),
            ("QQQ".to_string(), walk(1_500, 2, 0.0006, 0.03)),
            ("AAA".to_string(), walk(1_500, 3, 0.0012, 0.05)),
        ])
    }

    #[test]
    fn the_default_grid_has_over_a_thousand_configs_and_no_puts() {
        let g = generate(&default_groups(), None, false, 3, &|_| 100.0);
        assert!(g.len() >= 1000, "{}", g.len());
        let cells: BTreeSet<String> = g.iter().map(ZooConfig::row).collect();
        eprintln!(
            "default grid: {} configs in {} strategy x symbol cells",
            g.len(),
            cells.len()
        );
        assert!(g.iter().all(|c| !bm_blend::uses_puts(&c.strategy)));
        // Defaults first in each cell, no duplicates.
        let keys: BTreeSet<String> = g
            .iter()
            .map(|c| format!("{}|{:?}", c.row(), c.params))
            .collect();
        assert_eq!(keys.len(), g.len());
        // Every config is a valid sleeve.
        for c in &g {
            c.sleeve()
                .check()
                .unwrap_or_else(|e| panic!("{}: {e}", c.row()));
        }
        // The VIX strategies stay on the index ETFs.
        assert!(g
            .iter()
            .filter(|c| VIX_STRATEGIES.contains(&c.strategy.as_str()))
            .all(|c| VIX_SYMBOLS.contains(&c.symbols[0].as_str())));
        // Every S69-S78 addition is in the grid; the leveraged ones on their 3x ETFs.
        for (id, _) in LEVERED_RUNS {
            assert!(g.iter().any(|c| c.strategy == *id), "{id}");
        }
        for id in GROUP_BASKETS {
            assert!(g.iter().filter(|c| c.strategy == id).count() > 5, "{id}");
        }
        assert!(g
            .iter()
            .any(|c| c.strategy == "lev_dip_buyer" && c.symbols == ["SMH", "SOXL"]));
        let with = generate(&default_groups(), None, true, 3, &|_| 100.0);
        assert!(with.len() > g.len());
        assert!(with.iter().any(|c| bm_blend::uses_puts(&c.strategy)));
    }

    #[test]
    fn daily_zoo_on_synthetic_bars() {
        let d = data();
        let spec = DailySpec {
            from: d["SPY"][300].t,
            per_cell: 3,
            candidates: 6,
            max_sleeves: 2,
            export: 2,
            strategies: Some(
                [
                    "rsi2",
                    "golden_cross",
                    "donchian",
                    "covered_call",
                    "cash_secured_put",
                ]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            ),
            groups: vec![(
                "custom".into(),
                vec!["QQQ".into(), "AAA".into(), "SPY".into()],
            )],
            threads: 2,
            ..DailySpec::default()
        };
        let z = build(&spec, &d, true).unwrap();
        assert!(z.generated >= 30, "{}", z.generated);
        assert!(z.runs.iter().all(|r| r.cfg.strategy != "cash_secured_put"));
        // Ranked by in-sample score only.
        assert!(z.runs.windows(2).all(|w| w[0].is_score >= w[1].is_score));
        assert!(z.spec.candidates.len() <= 6 && !z.spec.candidates.is_empty());
        let distinct: BTreeSet<String> = z
            .spec
            .candidates
            .iter()
            .map(|s| format!("{}|{:?}", s.strategy, s.symbols))
            .collect();
        assert_eq!(distinct.len(), z.spec.candidates.len());
        assert!(!z.exports.is_empty() && z.exports.len() <= 2);
        for (b, r) in &z.exports {
            let mut v = b.clone();
            v.validate().unwrap();
            assert!(b.id.starts_with("zoo-daily-") && !b.uses_puts());
            let total: f64 = b.sleeves().iter().map(|s| s.weight).sum();
            assert!(total <= 1.0 + 1e-9);
            assert_eq!(r.source, RunSource::LabDaily);
            assert_eq!(r.split_t, Some(z.split_t));
            assert!(r.is_metrics.is_some() && r.oos_metrics.is_some());
            assert!(r.synthetic_data);
            assert_eq!(r.equity.len(), r.t.len());
            assert!((r.equity[0] - 1.0).abs() < 1e-12);
            let back: BlendRun = serde_json::from_str(&serde_json::to_string(r).unwrap()).unwrap();
            crate::zoo::tests::same_json(
                &serde_json::to_value(&back).unwrap(),
                &serde_json::to_value(r).unwrap(),
            );
            let inner: Blend = serde_json::from_str(&r.blend_json).unwrap();
            assert_eq!(&inner, b);
        }
        let out = tmp("out");
        write(&z, &spec, &out, "bm-lab zoo --daily (test)").unwrap();
        for f in ["daily/zoo-daily.md", "daily/configs.csv"] {
            assert!(out.join(f).exists(), "{f}");
        }
        assert!(out.join("blends/zoo-daily-1.json").exists());
        assert!(out.join("history/zoo-daily-1-daily.json").exists());
        let md = std::fs::read_to_string(out.join("daily/zoo-daily.md")).unwrap();
        assert!(md.contains("do not guarantee live returns"));
        let _ = std::fs::remove_dir_all(&out);
    }

    #[test]
    fn spearman_ranks() {
        assert!((spearman(&[1.0, 2.0, 3.0, 4.0], &[10.0, 20.0, 30.0, 40.0]) - 1.0).abs() < 1e-12);
        assert!((spearman(&[1.0, 2.0, 3.0, 4.0], &[4.0, 3.0, 2.0, 1.0]) + 1.0).abs() < 1e-12);
    }
}
