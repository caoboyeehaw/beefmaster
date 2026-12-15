//! `bm-lab generate --blend`: blends of the generator's survivors (`survivors.csv`, written by
//! `bm-lab generate`) on the **SYNTHETIC** crash scenarios, not market data.
//!
//! * Blends, each an allocating blend run by the app's engine (`bm_blend::alloc::run`, as
//!   `stress_blends` runs the templates): the top 5, 10 and 20 survivors at equal weight; one
//!   survivor per entry family (`bm_blend::family`), family-balanced; a decorrelated greedy pick
//!   (start from the best survivor, add the one with the lowest mean out-of-sample daily return
//!   correlation to those picked, up to [`MAX_DECOR`]); that pick behind the SPY trend and VIX
//!   switch with the risk-off side of the "Aggressive with diversified risk-off" template; and
//!   the 60/40 core and satellite of the "Crash-aware core and satellite (60/40)" template with
//!   the first [`SATELLITE`] of the decorrelated pick as the satellite. Always-on blends trade
//!   back to their shares monthly.
//! * Round 19, aggressive blends (appended, so the rows above are unchanged): the first
//!   [`LEV_MEMBERS`] survivors traded as unlevered SPY or QQQ shares, equal weight, monthly,
//!   at 1x (`gen-shares`, the baseline that separates the members from the leverage) and four
//!   times under the allocator's leverage overlay (`bm_blend::Lever`): a constant 2x, the same with a
//!   drawdown brake (1x for a quarter after the blend is 20% under its peak), a 25% volatility
//!   target up to 2x with that brake, and a 20% volatility target up to 2x. Leverage above 1x
//!   needs margin, which the paper broker refuses, so these run in the lab only; they are
//!   modelled as borrowing at the cash yield plus [`LEV_SPREAD`], the cost of holding the
//!   share members' index exposure through 2x funds (QLD, SSO) instead, which keeps cash at or
//!   above zero because each member holds at most 100% of its capital in shares.
//! * References: buy-and-hold SPY and QQQ, the best single survivor (the first row of
//!   `survivors.csv`) and the "Crash-aware core and satellite (60/40)" template.
//! * Worlds: the six scenarios of `stress.md` from seed 1 and the six perturbed shapes of
//!   `unseen.md` from seed 1001, `--seeds` each (the paths of `bm-lab generate`'s full seeds).
//!   Each row is crash-tested as `stress_blends` does (median return and drawdown per scenario,
//!   crash-window return, blow-ups at a 75% drawdown) and scored on the in-sample and
//!   out-of-sample halves of each path as `generate` does.
//!
//! Writes `blends.csv` and `blends.md` next to `survivors.csv`.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use bm_backtest::stats::rf_series;
use bm_backtest::BacktestRequest;
use bm_blend::alloc::RegimeSpec;
use bm_blend::{
    Blend, Cadence, Lever, Node, SleeveSpec, WeightMode, Weighting, MAX_POOL_SLEEVES, MAX_SLEEVES,
};

use crate::cli::write;
use crate::generated::{
    cut, f4, md_label, scenario_sets, score, synthetic_path, Agg, PathData, PathStats, DSR_PASS,
    SYN,
};
use crate::research_report::Table;
use crate::stress::{
    agg, analyse, crash_window, generate, pct, Crash, RunStats, Scenario, World, BLOWUP_DD,
};

/// The template the survivor blends are measured against (and the core and satellite borrows
/// its core from).
pub const TEMPLATE: &str = "Crash-aware core and satellite (60/40)";
/// The template whose risk-off side the risk-off blend borrows.
pub const RISK_OFF_TEMPLATE: &str = "Aggressive with diversified risk-off";
/// Most members of the decorrelated pick.
pub const MAX_DECOR: usize = 8;
/// Survivors in the core and satellite's satellite, 10% each (as the template's four).
pub const SATELLITE: usize = 4;
/// Top-N equal-weight blends.
pub const TOPS: [usize; 3] = [5, 10, 20];
/// Members of the round-19 levered blends: the first survivors traded as unlevered shares.
pub const LEV_MEMBERS: usize = 10;
/// Most leverage of the levered blends: the 2x funds' multiple (`bm_blend::MAX_LEVER`).
pub const LEV_MAX: f64 = 2.0;
/// The brake: at this drawdown of the blend from its peak, at most [`LEV_BRAKE_TO`] for
/// [`LEV_COOLDOWN`] closes (as `consensus_lev_braked`: a 20% fall is the usual line of a bear
/// market, a quarter long enough for the trend rules to turn on their own).
pub const LEV_BRAKE: f64 = 0.20;
pub const LEV_BRAKE_TO: f64 = 1.0;
pub const LEV_COOLDOWN: u32 = 63;
/// Yearly cost over the cash yield of the borrowed half: about a 2x fund's expense ratio plus
/// its swap financing spread.
pub const LEV_SPREAD: f64 = 0.01;
/// Volatility targets of the overlay blends (aggressive, moderate).
pub const LEV_VOL_HIGH: f64 = 0.25;
pub const LEV_VOL_MID: f64 = 0.20;

// ------------------------------------------------------------------ survivors

/// One row of `survivors.csv`.
#[derive(Debug, Clone, PartialEq)]
pub struct Survivor {
    pub id: String,
    pub label: String,
    pub entry: String,
    /// `bm_blend::family` of the id (its entry block's family).
    pub family: &'static str,
    /// Out-of-sample Sharpe on the full seeds, as `generate` reported it.
    pub oos_sharpe: f64,
}

/// The survivors in file order (best out-of-sample Sharpe first), each a generated rule.
pub fn read_survivors(text: &str) -> Result<Vec<Survivor>, String> {
    let t = Table::parse(text);
    for c in ["id", "label", "entry", "full_oos_sharpe"] {
        if t.col(c).is_none() {
            return Err(format!("survivors.csv has no `{c}` column"));
        }
    }
    let mut out: Vec<Survivor> = Vec::new();
    for r in &t.rows {
        if t.col("survivor").is_some() && !t.flag(r, "survivor") {
            continue;
        }
        let id = t.get(r, "id").to_string();
        if bm_backtest::generated_spec(&id).is_none() {
            return Err(format!("survivors.csv: `{id}` is not a generated rule"));
        }
        if out.iter().any(|s| s.id == id) {
            continue;
        }
        out.push(Survivor {
            family: bm_blend::family(&id),
            label: t.get(r, "label").to_string(),
            entry: t.get(r, "entry").to_string(),
            oos_sharpe: t.num(r, "full_oos_sharpe").unwrap_or(f64::NAN),
            id,
        });
    }
    if out.is_empty() {
        return Err("survivors.csv lists no survivor".into());
    }
    Ok(out)
}

// ------------------------------------------------------------------ rows

/// What a row runs.
#[derive(Debug, Clone)]
pub enum Item {
    /// Buy and hold one symbol (`buy_hold`, as `generate`'s references).
    Hold(String),
    /// One generated rule on its own.
    Rule(String),
    /// An allocating blend, run by `bm_blend::alloc::run`.
    Blend(Blend),
}

/// One row of the report.
#[derive(Debug, Clone)]
pub struct RowDef {
    pub id: String,
    pub name: String,
    /// `reference`, `survivor`, `template` or `blend`.
    pub kind: &'static str,
    pub item: Item,
    /// The blend validates in the app (at most `MAX_SLEEVES` strategies, `MAX_POOL_SLEEVES` when all
    /// are generated rules); true for the rest.
    pub app: bool,
    /// What it holds and how, in a few words.
    pub how: String,
}

impl RowDef {
    /// The leverage overlay of a blend row (its first ALLOCATE's), if any.
    pub fn lever(&self) -> Option<&Lever> {
        let Item::Blend(b) = &self.item else {
            return None;
        };
        fn find(nodes: &[Node]) -> Option<&Lever> {
            nodes.iter().find_map(|n| match n {
                Node::Allocate { lever, .. } => lever.as_ref(),
                Node::If {
                    then, otherwise, ..
                } => find(then).or_else(|| find(otherwise)),
                Node::Prompt { children, .. } => find(children),
                Node::Action { .. } => None,
            })
        }
        find(&b.nodes)
    }

    /// The app column: `yes`, or why the row runs in the lab only.
    pub fn app_text(&self) -> &'static str {
        if self.app {
            "yes"
        } else if self.lever().is_some_and(|l| l.max > 1.0) {
            "no, leverage needs margin"
        } else {
            "no, too many strategies"
        }
    }

    /// Its strategies, labelled as the blend engine labels sleeves.
    pub fn members(&self) -> Vec<String> {
        match &self.item {
            Item::Hold(s) => vec![format!("buy_hold on {s}")],
            Item::Rule(id) => vec![id.clone()],
            Item::Blend(b) => b.sleeves().iter().map(SleeveSpec::label).collect(),
        }
    }

    /// Symbols the world must generate for it (traded and signal series).
    pub(crate) fn symbols(&self) -> Vec<String> {
        match &self.item {
            Item::Hold(s) => vec![s.clone()],
            Item::Rule(id) => bm_backtest::strategy(id, &HashMap::new())
                .map(|(i, _)| {
                    i.required_symbols
                        .into_iter()
                        .chain(i.optional_symbols)
                        .collect()
                })
                .unwrap_or_default(),
            Item::Blend(b) => {
                let (req, opt) = b.data_symbols();
                req.into_iter().chain(opt).collect()
            }
        }
    }
}

fn monthly(mode: WeightMode) -> Weighting {
    Weighting {
        mode,
        lookback: 63,
        rebalance: Cadence::Monthly,
        tilt: 0.0,
        band: None,
    }
}

/// `ids` as sleeves on their defaults, equal shares of `total` (to 0.01%, rounded down so they
/// never sum past it).
fn equal(ids: &[&str], total: f64) -> Vec<SleeveSpec> {
    let w = (total / ids.len().max(1) as f64 * 10_000.0).floor() / 10_000.0;
    ids.iter()
        .map(|id| SleeveSpec::new(id, &[], &[], w))
        .collect()
}

pub(crate) fn template_spec(name: &str) -> Result<RegimeSpec, String> {
    bm_blend::templates::allocator_specs()
        .into_iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("no allocator template '{name}'"))
}

/// A row for `spec`. A spec over the app's strategy cap (`MAX_SLEEVES`, or `MAX_POOL_SLEEVES`
/// for generated rules only) does not validate; it is
/// built with the same tree (always on: one ALLOCATE) and run in the lab only.
pub(crate) fn blend_row(
    id: &str,
    kind: &'static str,
    spec: &RegimeSpec,
    how: String,
) -> Result<RowDef, String> {
    let n = spec.risk_on.len() + spec.risk_off.len();
    let (mut blend, app) = match spec.blend() {
        Ok(b) => (b, true),
        Err(_) if n > MAX_SLEEVES && spec.sma == 0 && spec.vix_max == 0.0 => (
            Blend {
                name: spec.name.clone(),
                description: spec.description.clone(),
                symbols: vec!["SPY".into()],
                nodes: bm_blend::alloc::regime_nodes_full(
                    0,
                    0.0,
                    &[],
                    &spec.risk_on,
                    &[],
                    spec.weighting.clone(),
                    None,
                ),
                ..Blend::default()
            },
            false,
        ),
        Err(e) => return Err(format!("{}: {e}", spec.name)),
    };
    blend.id = id.to_string();
    Ok(RowDef {
        id: id.to_string(),
        name: spec.name.clone(),
        kind,
        item: Item::Blend(blend),
        app,
        how,
    })
}

/// The first survivor of each entry family, in survivor order.
pub fn family_pick(surv: &[Survivor]) -> Vec<usize> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = Vec::new();
    for (i, s) in surv.iter().enumerate() {
        if !seen.contains(&s.family) {
            seen.push(s.family);
            out.push(i);
        }
    }
    out
}

/// Greedy decorrelated pick from a correlation matrix: the first row, then repeatedly the row
/// with the lowest mean correlation to those picked (ties to the lower index), up to `max`.
pub fn decorrelated(corr: &[Vec<f64>], max: usize) -> Vec<usize> {
    let mut pick: Vec<usize> = Vec::new();
    if corr.is_empty() || max == 0 {
        return pick;
    }
    pick.push(0);
    while pick.len() < max.min(corr.len()) {
        let mean = |j: usize| pick.iter().map(|&p| corr[j][p]).sum::<f64>() / pick.len() as f64;
        let next = (0..corr.len())
            .filter(|j| !pick.contains(j))
            .min_by(|&a, &b| mean(a).total_cmp(&mean(b)).then(a.cmp(&b)));
        match next {
            Some(j) => pick.push(j),
            None => break,
        }
    }
    pick
}

/// Pearson correlation over the days where both series have a return; 0 when either is flat.
fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .zip(b)
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|(x, y)| (*x, *y))
        .collect();
    let n = pairs.len() as f64;
    if n < 3.0 {
        return 0.0;
    }
    let (ma, mb) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in &pairs {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    if saa <= 0.0 || sbb <= 0.0 {
        0.0
    } else {
        sab / (saa * sbb).sqrt()
    }
}

/// Pairwise correlation of the series (1 on the diagonal).
pub fn correlations(series: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = series.len();
    let mut c = vec![vec![1.0; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            let r = pearson(&series[i], &series[j]);
            c[i][j] = r;
            c[j][i] = r;
        }
    }
    c
}

/// The survivor blends, built from `surv` and the decorrelated pick `decor` (indices into
/// `surv`). Deterministic: the same inputs give the same blends.
pub fn blend_rows(surv: &[Survivor], decor: &[usize]) -> Result<Vec<RowDef>, String> {
    let ids = |idx: &[usize]| -> Vec<&str> { idx.iter().map(|&i| surv[i].id.as_str()).collect() };
    let list = |idx: &[usize]| -> String { ids(idx).join(", ") };
    let mut out = Vec::new();
    let mut done: Vec<usize> = Vec::new();
    for n in TOPS {
        let n = n.min(surv.len());
        if done.contains(&n) {
            continue;
        }
        done.push(n);
        let idx: Vec<usize> = (0..n).collect();
        let spec = RegimeSpec {
            name: format!("Survivors top {n}, equal weight"),
            description: format!("The {n} generated survivors with the best out-of-sample Sharpe, equal money, always on, traded back monthly. SYNTHETIC screen only."),
            regime: "SPY".into(),
            risk_on: equal(&ids(&idx), 1.0),
            weighting: Some(monthly(WeightMode::Equal)),
            ..Default::default()
        };
        out.push(blend_row(
            &format!("gen-top-{n}"),
            "blend",
            &spec,
            format!("top {n} by OOS Sharpe, equal weight, always on, monthly"),
        )?);
    }
    let fam = family_pick(surv);
    let fams: Vec<String> = fam
        .iter()
        .map(|&i| format!("{} {}", surv[i].family, surv[i].id))
        .collect();
    out.push(blend_row(
        "gen-family",
        "blend",
        &RegimeSpec {
            name: "Survivors family-balanced".into(),
            description: "The best generated survivor of each entry family (momentum, trend, breakout, mean reversion, rotation), equal money per family, always on, traded back monthly. SYNTHETIC screen only.".into(),
            regime: "SPY".into(),
            risk_on: equal(&ids(&fam), 1.0),
            weighting: Some(monthly(WeightMode::Family)),
            ..Default::default()
        },
        format!("one per entry family ({}), family weighting, always on, monthly", fams.join(", ")),
    )?);
    out.push(blend_row(
        "gen-decorrelated",
        "blend",
        &RegimeSpec {
            name: "Survivors decorrelated".into(),
            description: "Generated survivors picked greedily for the lowest out-of-sample return correlation to each other, equal money, always on, traded back monthly. SYNTHETIC screen only.".into(),
            regime: "SPY".into(),
            risk_on: equal(&ids(decor), 1.0),
            weighting: Some(monthly(WeightMode::Equal)),
            ..Default::default()
        },
        format!("greedy lowest OOS return correlation ({}), equal weight, always on, monthly", list(decor)),
    )?);
    let off = template_spec(RISK_OFF_TEMPLATE)?;
    out.push(blend_row(
        "gen-risk-off",
        "blend",
        &RegimeSpec {
            name: "Survivors with diversified risk-off".into(),
            description: "While SPY is above its 200-day average and the VIX is under 30, the decorrelated generated survivors at equal money; otherwise managed futures, bond trend rotation and gold/commodity trend by inverse volatility (the risk-off side of Aggressive with diversified risk-off). SYNTHETIC screen only.".into(),
            risk_on: equal(&ids(decor), 1.0),
            weighting: Some(monthly(WeightMode::Equal)),
            ..off
        },
        format!(
            "the decorrelated pick behind SPY > 200d SMA and VIX < 30, else the risk-off side of {}",
            RISK_OFF_TEMPLATE
        ),
    )?);
    let sat: Vec<usize> = decor.iter().copied().take(SATELLITE).collect();
    out.push(blend_row(
        "gen-core-satellite",
        "blend",
        &core_satellite(&ids(&sat))?,
        format!(
            "{TEMPLATE} with the satellite replaced by {} at 10% each",
            list(&sat)
        ),
    )?);
    out.extend(levered_rows(surv)?);
    Ok(out)
}

/// A generated rule that holds SPY or QQQ shares (no 2x or 3x fund, no option, no basket): its
/// index exposure is at most its capital, so a 2x fund can carry twice it without margin.
pub fn share_vehicle(id: &str) -> bool {
    bm_backtest::generated_spec(id).is_some_and(|g| {
        g.vehicle.leverage() == 1 && !g.uses_options() && !g.vehicle.base().is_empty()
    })
}

/// Round 19's rows: the first [`LEV_MEMBERS`] share-vehicle survivors at equal weight,
/// monthly, unlevered (`gen-shares`) and under four leverage overlays (no rows when no
/// survivor trades shares).
pub fn levered_rows(surv: &[Survivor]) -> Result<Vec<RowDef>, String> {
    let idx: Vec<usize> = (0..surv.len())
        .filter(|&i| share_vehicle(&surv[i].id))
        .take(LEV_MEMBERS)
        .collect();
    if idx.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = idx.iter().map(|&i| surv[i].id.as_str()).collect();
    let n = ids.len();
    let brake = |l: Lever| Lever {
        brake_dd: LEV_BRAKE,
        brake_to: LEV_BRAKE_TO,
        cooldown_days: LEV_COOLDOWN,
        ..l
    };
    let fixed = Lever {
        target_vol: 0.0,
        max: LEV_MAX,
        borrow_spread: LEV_SPREAD,
        ..Lever::default()
    };
    let vol = |t: f64| Lever {
        target_vol: t,
        ..fixed.clone()
    };
    let defs: [(&str, String, Option<Lever>); 5] = [
        ("gen-shares", "Survivors (shares) at 1x".into(), None),
        (
            "gen-lev2",
            format!("Survivors (shares) at {LEV_MAX}x"),
            Some(fixed.clone()),
        ),
        (
            "gen-lev2-brake",
            format!("Survivors (shares) at {LEV_MAX}x, braked"),
            Some(brake(fixed.clone())),
        ),
        (
            "gen-vol25-brake",
            format!(
                "Survivors (shares), vol target {:.0}%, braked",
                LEV_VOL_HIGH * 100.0
            ),
            Some(brake(vol(LEV_VOL_HIGH))),
        ),
        (
            "gen-vol20",
            format!("Survivors (shares), vol target {:.0}%", LEV_VOL_MID * 100.0),
            Some(vol(LEV_VOL_MID)),
        ),
    ];
    let mut out = Vec::new();
    for (id, name, lever) in defs {
        let how = lever.as_ref().map_or("unlevered".to_string(), Lever::text);
        let spec = RegimeSpec {
            name,
            description: match &lever {
                None => format!("The {n} best generated survivors that trade SPY or QQQ shares, equal money, always on, traded back monthly, unlevered: the baseline of the round-19 levered blends. SYNTHETIC screen only."),
                Some(l) => format!("The {n} best generated survivors that trade SPY or QQQ shares, equal money, always on, traded back monthly, under a leverage overlay ({}). Leverage above 1x is modelled as borrowing at the cash yield plus {:.0}% a year (holding the shares' index exposure through 2x funds instead keeps cash at or above zero); the paper broker refuses margin, so it runs in the lab only. SYNTHETIC screen only.", l.text(), LEV_SPREAD * 100.0),
            },
            regime: "SPY".into(),
            risk_on: equal(&ids, 1.0),
            weighting: Some(monthly(WeightMode::Equal)),
            ..Default::default()
        };
        let mut row = blend_row(
            id,
            "blend",
            &spec,
            format!(
                "top {n} share-vehicle survivors ({}), equal weight, always on, monthly; {}",
                ids.join(", "),
                how
            ),
        )?;
        if let Some(l) = &lever {
            let Item::Blend(b) = &mut row.item else {
                return Err(format!("{id}: not a blend"));
            };
            set_lever(&mut b.nodes, l);
            row.app = b.clone().validate().is_ok();
        }
        out.push(row);
    }
    Ok(out)
}

/// Put `lever` on every ALLOCATE of `nodes`.
fn set_lever(nodes: &mut [Node], lever: &Lever) {
    for n in nodes {
        match n {
            Node::Allocate { lever: l, .. } => *l = Some(lever.clone()),
            Node::If {
                then, otherwise, ..
            } => {
                set_lever(then, lever);
                set_lever(otherwise, lever);
            }
            Node::Prompt { children, .. } => set_lever(children, lever),
            Node::Action { .. } => {}
        }
    }
}

/// The 60/40 core and satellite with `satellite` (up to four generated rules, 10% each) in
/// place of the crash-aware template's satellite: `bm_blend::templates`' own builder, so the
/// candidate is the template it would become.
pub fn core_satellite(satellite: &[&str]) -> Result<RegimeSpec, String> {
    template_spec(TEMPLATE)?;
    Ok(bm_blend::templates::generated_core_and_satellite_with(
        satellite,
    ))
}

/// The reference rows: buy-and-hold SPY and QQQ and the best single survivor.
fn reference_rows(best: &Survivor) -> Vec<RowDef> {
    let mut v: Vec<RowDef> = ["SPY", "QQQ"]
        .iter()
        .map(|s| RowDef {
            id: format!("hold-{}", s.to_lowercase()),
            name: format!("hold {s}"),
            kind: "reference",
            item: Item::Hold(s.to_string()),
            app: true,
            how: format!("buy and hold {s}"),
        })
        .collect();
    v.push(survivor_row(best, "best single survivor"));
    v
}

fn survivor_row(s: &Survivor, how: &str) -> RowDef {
    RowDef {
        id: s.id.clone(),
        name: s.id.clone(),
        kind: "survivor",
        item: Item::Rule(s.id.clone()),
        app: true,
        how: format!("{how}: {}", s.label),
    }
}

fn template_row() -> Result<RowDef, String> {
    let spec = template_spec(TEMPLATE)?;
    blend_row(
        "crash-aware-core-and-satellite-60-40",
        "template",
        &spec,
        "the existing allocator template".into(),
    )
}

// ------------------------------------------------------------------ the run

/// One row on one world.
#[derive(Debug, Clone)]
struct Obs {
    path: (PathStats, crate::generated::Moments),
    stress: RunStats,
    /// Out-of-sample daily returns (NaN where it has no bar), when asked for.
    oos: Option<Vec<f64>>,
}

/// The row's equity on the world calendar (NaN where it has no bar) and its time in market,
/// with the same engine calls as `generate` (single rules) and `stress_blends` (blends).
pub(crate) fn equity(
    d: &RowDef,
    w: &World,
    index: &HashMap<i64, usize>,
) -> Result<(Vec<f64>, f64), String> {
    equity_with(d, w, index, false)
}

/// [`equity`], with a blend's time in market weighted by capital (`alloc::Run::time_in_market`:
/// the share of the blend in strategies holding a position) instead of the share of closes it
/// holds any strategy at all (round 22's holdout capture table).
pub(crate) fn equity_weighted(
    d: &RowDef,
    w: &World,
    index: &HashMap<i64, usize>,
) -> Result<(Vec<f64>, f64), String> {
    equity_with(d, w, index, true)
}

fn equity_with(
    d: &RowDef,
    w: &World,
    index: &HashMap<i64, usize>,
    weighted: bool,
) -> Result<(Vec<f64>, f64), String> {
    let req = BacktestRequest {
        start: Some(w.t[w.start]),
        ..BacktestRequest::default()
    };
    let mut eq = vec![f64::NAN; w.t.len()];
    let single = |strategy: &str, symbols: Vec<String>| -> Result<(Vec<f64>, f64), String> {
        let r = BacktestRequest {
            strategy: strategy.to_string(),
            symbols,
            ..req.clone()
        };
        let res = bm_backtest::run(&r, &w.bars).map_err(|e| e.to_string())?;
        let mut eq = vec![f64::NAN; w.t.len()];
        for (t, e) in res.t.iter().zip(&res.equity) {
            if let Some(&i) = index.get(t) {
                eq[i] = *e;
            }
        }
        Ok((eq, res.metrics.exposure))
    };
    match &d.item {
        Item::Hold(s) => single("buy_hold", vec![s.clone()]),
        Item::Rule(id) => single(id, Vec::new()),
        Item::Blend(b) => {
            let run = bm_blend::alloc::run(b, &req, &w.bars)?;
            for (k, e) in run
                .sim
                .combined
                .equity
                .iter()
                .enumerate()
                .take(run.frame.len())
            {
                if let Some(&i) = index.get(&run.frame.t(k)) {
                    eq[i] = *e;
                }
            }
            let exposure = if weighted {
                run.time_in_market()
            } else {
                run.sim.combined.exposure
            };
            Ok((eq, exposure))
        }
    }
}

fn oos_returns(eq: &[f64], p: &PathData) -> Vec<f64> {
    (p.split + 1..p.t.len())
        .map(|i| {
            if eq[i].is_finite() && eq[i - 1].is_finite() && eq[i - 1] > 0.0 {
                eq[i] / eq[i - 1] - 1.0
            } else {
                f64::NAN
            }
        })
        .collect()
}

/// Every row on one world, `threads` at a time; results in `defs` order.
fn run_world(
    w: &World,
    p: &PathData,
    rf: &[f64],
    crash: Option<(&str, Crash)>,
    defs: &[RowDef],
    keep_oos: bool,
    threads: usize,
) -> Vec<Result<Obs, String>> {
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(defs.len()));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(d) = defs.get(k) else { break };
                let r = equity(d, w, &index).map(|(eq, x)| Obs {
                    path: score(p, &eq, rf, x),
                    stress: analyse(&eq, x, w, crash),
                    oos: keep_oos.then(|| oos_returns(&eq, p)),
                });
                out.lock().unwrap_or_else(|e| e.into_inner()).push((k, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Everything one row did.
#[derive(Debug, Clone, Default)]
pub struct RowResult {
    /// `generate`'s aggregate over every path (paths named `scenario#seed`).
    pub all: Agg,
    /// Stress stats per scenario (in the scenario order of the run), one per seed.
    pub by_scenario: Vec<Vec<RunStats>>,
    /// Out-of-sample daily returns over every path, concatenated in path order (pass one).
    pub oos: Vec<f64>,
}

/// Run `defs` on `seeds` seeds of every scenario of `sets`.
fn run_rows(
    defs: &[RowDef],
    sets: &[(Scenario, u64)],
    seeds: u64,
    keep_oos: bool,
    threads: usize,
    tag: &str,
) -> Vec<RowResult> {
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for d in defs {
        for s in d.symbols() {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let mut out = vec![
        RowResult {
            by_scenario: vec![Vec::new(); sets.len()],
            ..RowResult::default()
        };
        defs.len()
    ];
    for (si, (sc, first)) in sets.iter().enumerate() {
        for k in 0..seeds {
            let seed = first + k;
            let w = generate(sc, seed, &need);
            let p = synthetic_path(sc, &w, seed);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let crash = sc.crash.and_then(|a| crash_window(&w, a).map(|c| (a, c)));
            let res = run_world(&w, &p, &rf, crash, defs, keep_oos, threads);
            for (r, o) in out.iter_mut().zip(res) {
                match o {
                    Ok(o) => {
                        r.all.push(&p.scenario, Ok(o.path));
                        r.by_scenario[si].push(o.stress);
                        if let Some(v) = o.oos {
                            r.oos.extend(v);
                        }
                    }
                    Err(e) => {
                        r.all.push(&p.scenario, Err(e));
                        if keep_oos {
                            r.oos.extend(std::iter::repeat_n(
                                f64::NAN,
                                p.t.len().saturating_sub(p.split + 1),
                            ));
                        }
                    }
                }
            }
            eprintln!("generate --blend {tag}: {} seed {seed} done", sc.id);
        }
    }
    out
}

// ------------------------------------------------------------------ the study

/// The finished comparison.
pub struct BlendStudy {
    pub survivors: Vec<Survivor>,
    /// Indices into `survivors`.
    pub decor: Vec<usize>,
    /// Mean pairwise out-of-sample correlation among all survivors, and among the pick.
    pub corr_all: f64,
    pub corr_pick: f64,
    /// References, best single, template, then the blends.
    pub rows: Vec<RowDef>,
    pub results: Vec<RowResult>,
    pub scenarios: Vec<String>,
    pub seeds: u64,
    pub first_seeds: Vec<u64>,
    /// Deflated Sharpe trials (every generated rule plus the blends) and the per-day Sharpe
    /// variance across the generated rules (from `generated.csv`), when known.
    pub trials: usize,
    pub sr_var: Option<f64>,
}

fn mean_offdiag(c: &[Vec<f64>], idx: &[usize]) -> f64 {
    let mut v = Vec::new();
    for (a, &i) in idx.iter().enumerate() {
        for &j in &idx[a + 1..] {
            v.push(c[i][j]);
        }
    }
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Sample variance of the generated rules' per-day out-of-sample Sharpe (`oos_daily_sharpe`
/// of `generated.csv`), the variance `generate` deflates with.
pub fn sr_variance(generated_csv: &str) -> Option<f64> {
    let t = Table::parse(generated_csv);
    t.col("oos_daily_sharpe")?;
    let v: Vec<f64> = t
        .rows
        .iter()
        .filter_map(|r| t.num(r, "oos_daily_sharpe"))
        .collect();
    if v.len() < 2 {
        return None;
    }
    let n = v.len() as f64;
    let m = v.iter().sum::<f64>() / n;
    Some(v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0))
}

/// Run the study on `sets`, `seeds` seeds each.
pub fn study(
    survivors: Vec<Survivor>,
    sets: &[(Scenario, u64)],
    seeds: u64,
    threads: usize,
    sr_var: Option<f64>,
) -> Result<BlendStudy, String> {
    // Pass one: the references and every survivor alone (their out-of-sample returns give the
    // correlations the decorrelated pick reads).
    let mut first: Vec<RowDef> = reference_rows(&survivors[0])[..2].to_vec();
    first.extend(survivors.iter().map(|s| survivor_row(s, "survivor")));
    let res1 = run_rows(&first, sets, seeds, true, threads, "survivors");
    let series: Vec<Vec<f64>> = res1[2..].iter().map(|r| r.oos.clone()).collect();
    let corr = correlations(&series);
    let decor = decorrelated(&corr, MAX_DECOR);
    let all_idx: Vec<usize> = (0..survivors.len()).collect();
    // Pass two: the template and the blends.
    let mut second = vec![template_row()?];
    second.extend(blend_rows(&survivors, &decor)?);
    let res2 = run_rows(&second, sets, seeds, false, threads, "blends");

    let refs = reference_rows(&survivors[0]);
    let mut rows = refs;
    let mut results: Vec<RowResult> = res1[..3].to_vec();
    rows.extend(second);
    results.extend(res2);
    for r in &mut results {
        r.oos = Vec::new();
    }
    let blends = rows.iter().filter(|r| r.kind == "blend").count();
    Ok(BlendStudy {
        corr_all: mean_offdiag(&corr, &all_idx),
        corr_pick: mean_offdiag(&corr, &decor),
        survivors,
        decor,
        rows,
        results,
        scenarios: sets.iter().map(|(s, _)| s.id.to_string()).collect(),
        seeds,
        first_seeds: sets.iter().map(|(_, f)| *f).collect(),
        trials: bm_backtest::generated_specs().len() + blends,
        sr_var,
    })
}

/// Per-row summary numbers.
#[derive(Debug, Clone, Copy)]
pub struct Summary {
    pub paths: usize,
    pub is_sharpe: f64,
    pub oos_sharpe: f64,
    pub oos_cagr: f64,
    pub oos_worst_dd: f64,
    pub worst_dd: f64,
    pub blowups: usize,
    /// Deepest per-scenario median max drawdown, and its scenario index.
    pub worst_scen_dd: f64,
    pub worst_scen: usize,
    pub dsr: Option<f64>,
}

impl BlendStudy {
    pub fn summary(&self, k: usize) -> Summary {
        let r = &self.results[k];
        let a = &r.all;
        let (mut wd, mut ws) = (f64::NAN, 0);
        for (si, v) in r.by_scenario.iter().enumerate() {
            if v.is_empty() {
                continue;
            }
            let g = agg(v);
            if !wd.is_finite() || g.dd > wd {
                wd = g.dd;
                ws = si;
            }
        }
        Summary {
            paths: a.paths.len(),
            is_sharpe: a.is_sharpe(),
            oos_sharpe: a.oos_sharpe(),
            oos_cagr: a.oos_cagr(),
            oos_worst_dd: a.oos_worst_dd(),
            worst_dd: a.worst_dd(),
            blowups: a.blowups(),
            worst_scen_dd: wd,
            worst_scen: ws,
            dsr: self.sr_var.and_then(|v| a.oos_moments.dsr(v, self.trials)),
        }
    }

    fn row(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }

    /// The core and satellite blend beats the template: a shallower worst-scenario median
    /// drawdown and no blow-up.
    pub fn satellite_beats_template(&self) -> Option<bool> {
        let (c, t) = (
            self.row("gen-core-satellite")?,
            self.row("crash-aware-core-and-satellite-60-40")?,
        );
        let (c, t) = (self.summary(c), self.summary(t));
        (c.paths > 0 && t.paths > 0).then_some(c.blowups == 0 && c.worst_scen_dd < t.worst_scen_dd)
    }
}

// ------------------------------------------------------------------ outputs

pub fn csv(st: &BlendStudy) -> String {
    let mut s = String::from("# SYNTHETIC scenarios: survivor blends (bm-lab generate --blend). Generated prices, not market data. is_ / oos_: first / second half of each path's trading window; worst_dd and blowups over the whole window; ret_ / max_dd_ / crash_ret_: medians over seeds as in stress_blends.csv; scenario `all` pools every path.\n");
    s.push_str("data,row,name,kind,app_valid,sleeves,members,scenario,paths,errors,is_sharpe,oos_sharpe,oos_cagr,oos_worst_dd,worst_dd,blowups,ret_median,ret_worst,max_dd_median,max_dd_worst,crash_ret_median,time_in_market,worst_scenario,worst_scenario_dd_median,dsr\n");
    let o = |x: Option<f64>| x.map_or(String::new(), f4);
    for (k, d) in st.rows.iter().enumerate() {
        let r = &st.results[k];
        let sm = st.summary(k);
        let members = d.members().join(" + ").replace(',', ";");
        let mut cells: Vec<(String, Agg, Vec<RunStats>)> = vec![(
            "all".into(),
            r.all.clone(),
            r.by_scenario.iter().flatten().cloned().collect(),
        )];
        for (si, sc) in st.scenarios.iter().enumerate() {
            let paths = r
                .all
                .paths
                .iter()
                .filter(|p| p.0.split('#').next() == Some(sc))
                .cloned()
                .collect();
            cells.push((
                sc.clone(),
                Agg {
                    paths,
                    ..Agg::default()
                },
                r.by_scenario[si].clone(),
            ));
        }
        for (sc, a, rs) in cells {
            let g = agg(&rs);
            let some = |x: f64| o((g.n > 0).then_some(x));
            let all = sc == "all";
            let _ = writeln!(
                s,
                "synthetic,{},{},{},{},{},{members},{sc},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                d.id,
                d.name.replace(',', ";"),
                d.kind,
                d.app,
                d.members().len(),
                a.paths.len(),
                if all { a.errors } else { 0 },
                f4(a.is_sharpe()),
                f4(a.oos_sharpe()),
                f4(a.oos_cagr()),
                f4(a.oos_worst_dd()),
                f4(a.worst_dd()),
                a.blowups(),
                some(g.ret),
                some(g.ret_worst),
                some(g.dd),
                some(g.dd_worst),
                o(g.crash_ret),
                some(g.exposure),
                if all { st.scenarios.get(sm.worst_scen).cloned().unwrap_or_default() } else { String::new() },
                if all { f4(sm.worst_scen_dd) } else { String::new() },
                if all { o(sm.dsr) } else { String::new() },
            );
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

pub fn markdown(st: &BlendStudy, command: &str) -> String {
    let n = st.rows.len();
    let sums: Vec<Summary> = (0..n).map(|k| st.summary(k)).collect();
    let by_id = |id: &str| st.row(id).map(|k| (k, sums[k]));
    let spy = by_id("hold-spy");
    let qqq = by_id("hold-qqq");
    let tpl = by_id("crash-aware-core-and-satellite-60-40");
    let best = st
        .rows
        .iter()
        .position(|r| r.kind == "survivor")
        .map(|k| (k, sums[k]));
    let blends: Vec<usize> = (0..n).filter(|k| st.rows[*k].kind == "blend").collect();
    let name = |k: usize| format!("`{}`", st.rows[k].id);

    let mut md = String::new();
    let _ = writeln!(md, "# Survivor blends on {SYN} (not market data)\n");
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths (`bm-lab stress` scenarios and the `unseen` shapes); none has been checked on real bars. The survivors were chosen by their out-of-sample Sharpe on these same paths, so no number below is out of sample for that choice.\n");
    let _ = writeln!(md, "Command: `{command}`\n");

    let _ = writeln!(md, "## Setup ({SYN})\n");
    let _ = writeln!(md, "- **Survivors**: the {} rules of `survivors.csv` (`bm-lab generate`: no blow-up on the full seeds, out-of-sample Sharpe above 0 and above buy-and-hold SPY), best first. Families by entry block (`bm_blend::family`): {}.", st.survivors.len(), {
        let mut f: Vec<(&str, usize)> = Vec::new();
        for s in &st.survivors {
            match f.iter_mut().find(|x| x.0 == s.family) {
                Some(x) => x.1 += 1,
                None => f.push((s.family, 1)),
            }
        }
        f.iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>().join(", ")
    });
    let _ = writeln!(md, "- **Worlds**: {} scenarios ({}), {} seeds each from seed {} (the six of `stress.md`, as `bm-lab stress` runs them) and from seed {} (the six perturbed shapes of `unseen.md`): {} paths, the full-seed paths of `bm-lab generate`.", st.scenarios.len(), st.scenarios.join(", "), st.seeds, st.first_seeds.first().copied().unwrap_or(1), st.first_seeds.last().copied().unwrap_or(1), sums.first().map_or(0, |s| s.paths));
    let _ = writeln!(md, "- **Engine**: blends and the template run with the app's allocating-blend engine (`bm_blend::alloc::run`), as `stress_blends` crash-tests the templates; single rules and buy-and-hold with `bm_backtest::run`, as `generate` does. Every row starts trading on the same bar.");
    let _ = writeln!(md, "- **Scores**: each path's trading window is cut in half, in-sample then out-of-sample, as in `generated.md`. **Sharpe** annualised over the cash yield, averaged over paths; **CAGR** the median over paths; **worst DD** the deepest drawdown of any path's whole window; a **blow-up** is a path with a drawdown of {:.0}% or more; **worst-scenario DD** the deepest per-scenario median max drawdown (what the `stress_templates` chart ranks templates by).", 100.0 * BLOWUP_DD);
    match st.sr_var {
        Some(v) => {
            let _ = writeln!(md, "- **Deflated Sharpe** of each row's pooled out-of-sample daily excess returns with N = {} trials (every generated rule plus these {} blends) and the per-day Sharpe variance of the generated rules ({v:.2e}, from `generated.csv`); a pass is DSR >= {DSR_PASS}.", st.trials, blends.len());
        }
        None => {
            let _ = writeln!(md, "- **Deflated Sharpe**: not computed (`generated.csv` with `oos_daily_sharpe` not found).");
        }
    }
    let _ = writeln!(md, "- **Decorrelated pick**: start from the best survivor, then add the survivor with the lowest mean correlation of out-of-sample daily returns (pooled over every path) to those already picked, up to {MAX_DECOR}. Mean pairwise correlation: all {} survivors {:.2}, the pick {:.2}.\n", st.survivors.len(), st.corr_all, st.corr_pick);

    let _ = writeln!(md, "## Rows ({SYN})\n");
    let _ = writeln!(
        md,
        "| row | kind | strategies | app | how |\n|---|---|---:|---|---|"
    );
    for (k, d) in st.rows.iter().enumerate() {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} |",
            name(k),
            d.kind,
            d.members().len(),
            d.app_text(),
            md_label(&cut(&d.how, 200))
        );
    }

    let _ = writeln!(
        md,
        "\n## Results ({SYN}, {} paths)\n",
        sums.first().map_or(0, |s| s.paths)
    );
    let _ = writeln!(md, "| row | IS Sharpe | OOS Sharpe | OOS CAGR | worst DD | blow-ups | worst-scenario median DD | DSR |\n|---|---:|---:|---:|---:|---:|---|---:|");
    for (k, s) in sums.iter().enumerate() {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {}/{} | {} ({}) | {} |",
            name(k),
            sh(s.is_sharpe),
            sh(s.oos_sharpe),
            pct(s.oos_cagr),
            pct(-s.worst_dd),
            s.blowups,
            s.paths,
            pct(-s.worst_scen_dd),
            st.scenarios.get(s.worst_scen).map_or("-", String::as_str),
            s.dsr.map_or("-".into(), |d| format!("{d:.2}"))
        );
    }

    let _ = writeln!(md, "\n## Against the references ({SYN})\n");
    let beat =
        |r: Option<(usize, Summary)>, f: &dyn Fn(&Summary, &Summary) -> bool| -> Vec<String> {
            r.map_or_else(Vec::new, |(_, b)| {
                blends
                    .iter()
                    .filter(|&&k| f(&sums[k], &b))
                    .map(|&k| name(k))
                    .collect()
            })
        };
    let list = |v: &[String]| {
        if v.is_empty() {
            "none".to_string()
        } else {
            v.join(", ")
        }
    };
    if let Some((_, s)) = spy {
        let _ = writeln!(md, "- **Hold SPY** (OOS Sharpe {}, worst DD {}): {} of {} blends had a higher OOS Sharpe ({}); {} had a shallower worst drawdown.", sh(s.oos_sharpe), pct(-s.worst_dd), beat(spy, &|a, b| a.oos_sharpe > b.oos_sharpe).len(), blends.len(), list(&beat(spy, &|a, b| a.oos_sharpe > b.oos_sharpe)), beat(spy, &|a, b| a.worst_dd < b.worst_dd).len());
    }
    if let Some((_, s)) = qqq {
        let _ = writeln!(md, "- **Hold QQQ** (OOS Sharpe {}, worst DD {}): {} of {} blends had a higher OOS Sharpe ({}).", sh(s.oos_sharpe), pct(-s.worst_dd), beat(qqq, &|a, b| a.oos_sharpe > b.oos_sharpe).len(), blends.len(), list(&beat(qqq, &|a, b| a.oos_sharpe > b.oos_sharpe)));
    }
    if let Some((k, s)) = best {
        let _ = writeln!(md, "- **Best single survivor** {} (OOS Sharpe {}, OOS CAGR {}, worst DD {}): {} blends had a higher OOS Sharpe ({}); {} a higher OOS CAGR; {} a shallower worst drawdown.", name(k), sh(s.oos_sharpe), pct(s.oos_cagr), pct(-s.worst_dd), beat(best, &|a, b| a.oos_sharpe > b.oos_sharpe).len(), list(&beat(best, &|a, b| a.oos_sharpe > b.oos_sharpe)), beat(best, &|a, b| a.oos_cagr > b.oos_cagr).len(), beat(best, &|a, b| a.worst_dd < b.worst_dd).len());
    }
    if let Some((k, s)) = tpl {
        let _ = writeln!(md, "- **{TEMPLATE}** template {} (OOS Sharpe {}, OOS CAGR {}, worst-scenario median DD {} in {}, {} blow-ups): {} blends had a shallower worst-scenario median drawdown with no blow-up ({}); {} a higher OOS Sharpe.", name(k), sh(s.oos_sharpe), pct(s.oos_cagr), pct(-s.worst_scen_dd), st.scenarios.get(s.worst_scen).map_or("-", String::as_str), s.blowups, beat(tpl, &|a, b| a.blowups == 0 && a.worst_scen_dd < b.worst_scen_dd).len(), list(&beat(tpl, &|a, b| a.blowups == 0 && a.worst_scen_dd < b.worst_scen_dd)), beat(tpl, &|a, b| a.oos_sharpe > b.oos_sharpe).len());
    }
    if let (Some(win), Some(c)) = (st.satellite_beats_template(), by_id("gen-core-satellite")) {
        let t = tpl.map(|x| x.1);
        let _ = writeln!(md, "- **Template candidate** (`gen-core-satellite`, Generated survivors core and satellite (60/40)): worst-scenario median DD {} vs the template's {}, {} blow-ups: {}.", pct(-c.1.worst_scen_dd), t.map_or("-".into(), |t| pct(-t.worst_scen_dd)), c.1.blowups, if win { "beats it (shallower, no blow-up)" } else { "does not beat it" });
    }
    let bl: Vec<Summary> = blends.iter().map(|&k| sums[k]).collect();
    let blew = blends.iter().filter(|&&k| sums[k].blowups > 0).count();
    let pass = (0..n)
        .filter(|&k| sums[k].dsr.is_some_and(|d| d >= DSR_PASS))
        .count();
    if st.sr_var.is_some() {
        let _ = writeln!(
            md,
            "- Deflated Sharpe: {pass} of {n} rows reach {DSR_PASS} (N = {}); the best is {}.",
            st.trials,
            (0..n)
                .filter(|&k| sums[k].dsr.is_some())
                .max_by(|&a, &b| sums[a]
                    .dsr
                    .unwrap_or(0.0)
                    .total_cmp(&sums[b].dsr.unwrap_or(0.0)))
                .map_or("-".into(), |k| format!(
                    "{} at {:.2}",
                    name(k),
                    sums[k].dsr.unwrap_or(0.0)
                ))
        );
    }
    let _ = writeln!(md, "- Blow-ups: {blew} of {} blends had a path with a drawdown of {:.0}% or more; the blends' worst drawdowns ran from {} to {}.", blends.len(), 100.0 * BLOWUP_DD, pct(-bl.iter().map(|s| s.worst_dd).fold(f64::INFINITY, f64::min)), pct(-bl.iter().map(|s| s.worst_dd).fold(0.0, f64::max)));

    let _ = writeln!(
        md,
        "\n## Per scenario ({SYN}): median return / median max drawdown (crash-window return)\n"
    );
    let _ = write!(md, "Median over seeds of each path's whole trading window, as in `stress_blends.csv`; `!` = a blow-up on some seed.\n\n| row |");
    for sc in &st.scenarios {
        let _ = write!(md, " {sc} |");
    }
    md.push_str("\n|---|");
    for _ in &st.scenarios {
        md.push_str("---|");
    }
    md.push('\n');
    for (k, r) in st.results.iter().enumerate() {
        let _ = write!(md, "| {} |", name(k));
        for v in &r.by_scenario {
            if v.is_empty() {
                md.push_str(" error |");
                continue;
            }
            let g = agg(v);
            let c = g
                .crash_ret
                .map_or(String::new(), |c| format!(" ({})", pct(c)));
            let _ = write!(
                md,
                " {} / {}{c}{} |",
                pct(g.ret),
                pct(-g.dd),
                if g.blowups > 0 { " !" } else { "" }
            );
        }
        md.push('\n');
    }

    let _ = writeln!(md, "\n## Decorrelated pick ({SYN})\n");
    let _ = writeln!(
        md,
        "| # | id | family | rule | OOS Sharpe (generate) |\n|---:|---|---|---|---:|"
    );
    for (j, &i) in st.decor.iter().enumerate() {
        let s = &st.survivors[i];
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} |",
            j + 1,
            s.id,
            s.family,
            md_label(&s.label),
            sh(s.oos_sharpe)
        );
    }

    let _ = writeln!(md, "\n## Caveats ({SYN})\n");
    let _ = writeln!(md, "- Generated prices from a five-factor model with hand-made crash shapes, not market data. The survivors were selected on the out-of-sample halves of these same paths and the decorrelated pick reads their out-of-sample returns, so the blends' out-of-sample numbers are in-sample for those choices. The DSR column deflates for the {} trials; no row reaching {DSR_PASS} means none of these out-of-sample Sharpes is distinguishable from the best of that many skill-less rules.", st.trials);
    let _ = writeln!(md, "- Most survivors are QQQ trend and momentum rules with a VIX term-structure or credit filter: they hold the same asset at the same times, so mixing them diversifies little.");
    if st
        .rows
        .iter()
        .any(|r| r.app_text() == "no, too many strategies")
    {
        let _ = writeln!(md, "- Rows marked `no, too many strategies` hold more strategies than the app allows in one blend (`MAX_SLEEVES` = {MAX_SLEEVES}, or `MAX_POOL_SLEEVES` = {MAX_POOL_SLEEVES} when all are generated rules); they run in the lab only.");
    }
    if st
        .rows
        .iter()
        .any(|r| r.app_text() == "no, leverage needs margin")
    {
        let _ = writeln!(md, "- Rows marked `no, leverage needs margin` (round 19) scale their split above 1x. The paper broker refuses margin (cash after an order must stay at or above zero), so the app does not accept them; the lab models the leverage as borrowing at the cash yield plus {:.0}% a year, about what holding the share members' index exposure through 2x funds (QLD, SSO) would cost. Daily-reset funds rebalance every day where the lab trues the multiple up weekly, so their volatility drag differs somewhat.", LEV_SPREAD * 100.0);
    }
    md
}

// ------------------------------------------------------------------ command line

/// `bm-lab generate --blend`: read `<out>/survivors.csv`, run the blends, write `blends.csv` and
/// `blends.md` to `out`.
pub fn main(
    out: &Path,
    seeds: u64,
    scenarios: &Option<Vec<String>>,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let path = out.join("survivors.csv");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "generate --blend: cannot read {} ({e}); run `bm-lab generate` first",
            path.display()
        )
    })?;
    let surv = read_survivors(&text)?;
    let sr_var = std::fs::read_to_string(out.join("generated.csv"))
        .ok()
        .and_then(|t| sr_variance(&t));
    let sets = scenario_sets(scenarios);
    if sets.is_empty() {
        return Err("no scenario matches --scenarios".into());
    }
    eprintln!(
        "generate --blend: {} survivors, {} scenarios x {seeds} seeds, {threads} threads",
        surv.len(),
        sets.len()
    );
    let st = study(surv, &sets, seeds, threads, sr_var)?;
    write(&out.join("blends.csv"), &csv(&st))?;
    write(&out.join("blends.md"), &markdown(&st, command))?;
    for k in 0..st.rows.len() {
        let s = st.summary(k);
        println!(
            "{} ({}): OOS Sharpe {}, OOS CAGR {}, worst DD {}, worst-scenario median DD {}, blow-ups {}/{} (SYNTHETIC)",
            st.rows[k].id,
            st.rows[k].kind,
            sh(s.oos_sharpe),
            pct(s.oos_cagr),
            pct(-s.worst_dd),
            pct(-s.worst_scen_dd),
            s.blowups,
            s.paths
        );
    }
    if let Some(win) = st.satellite_beats_template() {
        println!(
            "gen-core-satellite {} {TEMPLATE} on worst-scenario median drawdown with no blow-up",
            if win { "beats" } else { "does not beat" }
        );
    }
    eprintln!("wrote {}/{{blends.csv,blends.md}}", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURV: &str =
        "# SYNTHETIC scenarios: test\nsource,id,label,entry,full_oos_sharpe,survivor\n\
SYNTHETIC,gen_0346,a,SMA 20/100 cross,0.61,true\n\
SYNTHETIC,gen_0028,b,TSMOM 63d,0.59,true\n\
SYNTHETIC,gen_0389,c,SMA 20/100 cross,0.58,true\n\
SYNTHETIC,gen_0583,d,Donchian 55/20 breakout,0.50,true\n\
SYNTHETIC,gen_0912,e,Dual momentum 126d vs IEF,0.49,true\n\
SYNTHETIC,gen_0051,f,TSMOM 63d,0.48,true\n\
SYNTHETIC,gen_0071,g,TSMOM 63d,0.47,true\n";

    #[test]
    fn survivors_parse_in_order_with_families() {
        let s = read_survivors(SURV).unwrap();
        assert_eq!(s.len(), 7);
        assert_eq!(s[0].id, "gen_0346");
        assert_eq!(
            s.iter().map(|x| x.family).collect::<Vec<_>>(),
            ["trend", "momentum", "trend", "breakout", "rotation", "momentum", "momentum"]
        );
        assert_eq!(family_pick(&s), [0, 1, 3, 4]);
        assert!(read_survivors("id,label\n").is_err());
        assert!(read_survivors("id,label,entry,full_oos_sharpe\nbuy_hold,x,y,1\n").is_err());
    }

    #[test]
    fn greedy_pick_takes_the_least_correlated() {
        let c = vec![
            vec![1.0, 0.9, 0.1, 0.5],
            vec![0.9, 1.0, 0.2, 0.4],
            vec![0.1, 0.2, 1.0, 0.3],
            vec![0.5, 0.4, 0.3, 1.0],
        ];
        // From 0: 2 (0.1); then mean to {0, 2}: 1 -> 0.55, 3 -> 0.4.
        assert_eq!(decorrelated(&c, 3), [0, 2, 3]);
        assert_eq!(decorrelated(&c, 10), [0, 2, 3, 1]);
        assert!(decorrelated(&[], 3).is_empty());
        let a = [0.01, -0.02, 0.03, f64::NAN, 0.0];
        let b = [0.02, -0.04, 0.06, 0.5, 0.0];
        assert!((pearson(&a, &b) - 1.0).abs() < 1e-12);
        assert_eq!(pearson(&a, &[0.0; 5]), 0.0, "flat series");
        let m = correlations(&[a.to_vec(), b.to_vec()]);
        assert_eq!(m[0][0], 1.0);
        assert_eq!(m[0][1].to_bits(), m[1][0].to_bits());
    }

    #[test]
    fn blends_from_survivors_are_deterministic_and_well_formed() {
        let s = read_survivors(SURV).unwrap();
        let decor = vec![0, 4, 3, 1, 6];
        let a = blend_rows(&s, &decor).unwrap();
        let b = blend_rows(&s, &decor).unwrap();
        let json = |v: &[RowDef]| -> Vec<String> {
            v.iter()
                .map(|r| match &r.item {
                    Item::Blend(b) => serde_json::to_string(b).unwrap(),
                    _ => panic!("{} is not a blend", r.id),
                })
                .collect()
        };
        assert_eq!(json(&a), json(&b));
        let ids: Vec<&str> = a.iter().map(|r| r.id.as_str()).collect();
        // Seven survivors: the top 10 and top 20 are both all seven, built once; the round-19
        // levered rows (if any survivor trades shares) follow.
        assert_eq!(
            &ids[..6],
            [
                "gen-top-5",
                "gen-top-7",
                "gen-family",
                "gen-decorrelated",
                "gen-risk-off",
                "gen-core-satellite"
            ]
        );
        let sleeves = |r: &RowDef| -> Vec<SleeveSpec> {
            match &r.item {
                Item::Blend(b) => b.sleeves(),
                _ => Vec::new(),
            }
        };
        let lev = levered_rows(&s).unwrap();
        assert_eq!(
            ids[6..],
            lev.iter().map(|r| r.id.as_str()).collect::<Vec<_>>()[..]
        );
        for r in a.iter().filter(|r| r.lever().is_none()) {
            assert!(r.app, "{}", r.id);
            let Item::Blend(b) = &r.item else { panic!() };
            assert!(b.is_allocator() && !b.uses_puts(), "{}", r.id);
            let mut c = b.clone();
            c.validate().unwrap();
        }
        let top5: Vec<String> = sleeves(&a[0]).iter().map(|x| x.strategy.clone()).collect();
        assert_eq!(
            top5,
            ["gen_0346", "gen_0028", "gen_0389", "gen_0583", "gen_0912"]
        );
        assert!(sleeves(&a[0]).iter().all(|x| x.weight == 0.2));
        let fam: Vec<String> = sleeves(&a[2]).iter().map(|x| x.strategy.clone()).collect();
        assert_eq!(fam, ["gen_0346", "gen_0028", "gen_0583", "gen_0912"]);
        // Risk-off: the pick on, the three diversifiers off.
        let ro = sleeves(&a[4]);
        assert_eq!(ro.len(), 5 + 3);
        assert!(ro.iter().any(|x| x.strategy == "managed_futures_trend"));
        // Core and satellite: four survivors at 10%, the template's 60% core.
        let cs = sleeves(&a[5]);
        let sat: Vec<&SleeveSpec> = cs
            .iter()
            .filter(|x| x.strategy.starts_with("gen_"))
            .collect();
        assert_eq!(
            sat.iter().map(|x| x.strategy.as_str()).collect::<Vec<_>>(),
            ["gen_0346", "gen_0912", "gen_0583", "gen_0028"]
        );
        assert!(sat.iter().all(|x| x.weight == 0.1));
        let core: f64 = cs
            .iter()
            .filter(|x| !x.strategy.starts_with("gen_"))
            .map(|x| x.weight)
            .sum();
        assert!((core - 0.6).abs() < 1e-9, "{core}");
        let tpl = template_row().unwrap();
        assert_eq!(tpl.members().len(), cs.len());

        // Over the app's limit (50 generated rules): built unvalidated, flagged, same tree
        // shape. Up to 50 generated rules validate (round 21's survivor pool).
        let many: String = (1..=MAX_POOL_SLEEVES + 1)
            .map(|k| format!("SYNTHETIC,gen_{:04},x,y,0.5,true\n", k))
            .collect();
        let s2 = read_survivors(&format!(
            "source,id,label,entry,full_oos_sharpe,survivor\n{many}"
        ))
        .unwrap();
        let rows = blend_rows(&s2, &[0, 1, 2, 3]).unwrap();
        assert!(rows.iter().find(|r| r.id == "gen-top-20").unwrap().app);
        let top = rows.iter().find(|r| r.id == "gen-top-51").is_none();
        assert!(top, "TOPS stop at 20");
        let wide = RegimeSpec {
            name: "wide".into(),
            regime: "SPY".into(),
            risk_on: equal(&s2.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), 1.0),
            weighting: Some(monthly(WeightMode::Equal)),
            ..Default::default()
        };
        let top = blend_row("gen-top-51", "blend", &wide, String::new()).unwrap();
        assert!(!top.app && top.app_text() == "no, too many strategies");
        assert_eq!(top.members().len(), MAX_POOL_SLEEVES + 1);
        assert!(rows.iter().filter(|r| r.lever().is_none()).all(|r| r.app));
    }

    fn committed(name: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/lab/generated")
                .join(name),
        )
        .unwrap()
    }

    /// The seven rows of round 18, rebuilt from the committed survivors and decorrelated pick:
    /// the same members as the committed `blends.csv`, no leverage overlay, and blend JSON
    /// without a `lever` key (so their runs are the old runs); round 19's rows follow them.
    #[test]
    fn old_rows_reproduce_and_levered_rows_follow() {
        let surv = read_survivors(&committed("survivors.csv")).unwrap();
        let csv = committed("blends.csv");
        let decor = crate::generated_robust::decor_from_blends(&csv, &surv).unwrap();
        let rows = blend_rows(&surv, &decor).unwrap();
        let old = [
            "gen-top-5",
            "gen-top-10",
            "gen-top-20",
            "gen-family",
            "gen-decorrelated",
            "gen-risk-off",
            "gen-core-satellite",
        ];
        let t = Table::parse(&csv);
        for (r, id) in rows.iter().zip(old) {
            assert_eq!(r.id, id);
            let line = t
                .rows
                .iter()
                .find(|x| t.get(x, "row") == id && t.get(x, "scenario") == "all")
                .unwrap();
            assert_eq!(
                r.members().join(" + ").replace(',', ";"),
                t.get(line, "members"),
                "{id}"
            );
            assert!(r.lever().is_none(), "{id}");
            let Item::Blend(b) = &r.item else { panic!() };
            assert!(!serde_json::to_string(b).unwrap().contains("lever"), "{id}");
        }
        let lev: Vec<&RowDef> = rows[old.len()..].iter().collect();
        assert_eq!(
            lev.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
            [
                "gen-shares",
                "gen-lev2",
                "gen-lev2-brake",
                "gen-vol25-brake",
                "gen-vol20"
            ]
        );
        // The baseline: the same members at 1x, valid in the app.
        assert!(lev[0].lever().is_none() && lev[0].app);
        let lev = &lev[1..];
        for r in lev {
            assert_eq!(r.members(), rows[old.len()].members());
            let l = r.lever().unwrap();
            assert!(
                l.max <= LEV_MAX && LEV_MAX <= bm_blend::MAX_LEVER,
                "{}",
                r.id
            );
            assert_eq!(l.borrow_spread, LEV_SPREAD);
            assert_eq!(r.members().len(), LEV_MEMBERS, "{}", r.id);
            assert!(r.members().iter().all(|m| share_vehicle(m)), "{}", r.id);
            assert!(!r.app && r.app_text() == "no, leverage needs margin");
            let Item::Blend(b) = &r.item else { panic!() };
            assert!(b.clone().validate().unwrap_err().contains("margin"));
            assert!(!b.uses_puts());
        }
        // The members: the first ten share-vehicle survivors, in survivor order.
        let first: Vec<String> = surv
            .iter()
            .filter(|s| share_vehicle(&s.id))
            .take(LEV_MEMBERS)
            .map(|s| s.id.clone())
            .collect();
        assert_eq!(lev[0].members(), first);
        assert_eq!(lev[1].lever().unwrap().brake_dd, LEV_BRAKE);
        assert_eq!(lev[2].lever().unwrap().target_vol, LEV_VOL_HIGH);
        assert_eq!(lev[3].lever().unwrap().brake_dd, 0.0);
    }

    /// On a crash world the levered rows' splits never pass the cap, a braked row holds at
    /// most 1x through each brake's cooldown, and the split at each close is the one set at the
    /// latest close up to it (the overlay reads no later bar: `bm_blend`'s tests).
    #[test]
    fn levered_rows_stay_under_the_cap_on_a_crash_world() {
        let surv = read_survivors(&committed("survivors.csv")).unwrap();
        let rows = levered_rows(&surv).unwrap();
        let sets = scenario_sets(&Some(vec!["fast_crash_2008".into()]));
        let (sc, seed) = &sets[0];
        let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
        for d in &rows {
            for s in d.symbols() {
                if !need.contains(&s) {
                    need.push(s);
                }
            }
        }
        let w = generate(sc, *seed, &need);
        let req = BacktestRequest {
            start: Some(w.t[w.start]),
            ..BacktestRequest::default()
        };
        for r in rows.iter().filter(|r| r.lever().is_some()) {
            let Item::Blend(b) = &r.item else { panic!() };
            let l = r.lever().unwrap();
            let run = bm_blend::alloc::run(b, &req, &w.bars).unwrap();
            let gross: Vec<(usize, f64)> = run
                .sim
                .sets
                .iter()
                .map(|(k, x)| (*k, x.iter().sum::<f64>()))
                .collect();
            assert!(
                gross.iter().all(|g| g.1 <= l.max + 1e-9 && g.1 >= 0.0),
                "{}",
                r.id
            );
            let guards: Vec<usize> = run
                .sim
                .sets
                .iter()
                .zip(&run.sim.causes)
                .filter(|(_, c)| c.kind == bm_blend::alloc::SetKind::Guard)
                .map(|((k, _), _)| *k)
                .collect();
            if l.brake_dd > 0.0 {
                if r.id == "gen-lev2-brake" {
                    assert!(
                        !guards.is_empty(),
                        "a constant 2x book brakes in a fast crash"
                    );
                }
                for &g in guards.iter().step_by(2) {
                    for &(k, x) in &gross {
                        if k >= g && k < g + l.cooldown_days as usize {
                            assert!(x <= l.brake_to + 1e-9, "{} bar {k}: {x}", r.id);
                        }
                    }
                }
            } else {
                assert!(guards.is_empty(), "{}", r.id);
            }
        }
    }

    #[test]
    fn the_satellite_template_is_the_lab_candidate() {
        let ids = bm_blend::templates::GENERATED_SATELLITE;
        let spec = core_satellite(&ids).unwrap();
        let row = blend_row("x", "blend", &spec, String::new()).unwrap();
        let Item::Blend(lab) = row.item else {
            panic!("a blend")
        };
        let tpl = bm_blend::templates::allocator_templates()
            .into_iter()
            .find(|b| b.name == spec.name)
            .expect("the template");
        assert_eq!(
            serde_json::to_value(&lab.nodes).unwrap(),
            serde_json::to_value(&tpl.nodes).unwrap()
        );
        assert_eq!(lab.symbols, tpl.symbols);
        assert!(ids
            .iter()
            .all(|id| bm_backtest::generated_spec(id).is_some()));
    }

    #[test]
    fn a_small_study_is_deterministic_and_labelled() {
        let s = read_survivors(SURV).unwrap()[..3].to_vec();
        let sets: Vec<(Scenario, u64)> = scenario_sets(&Some(vec!["v_crash_2020".into()]));
        let a = study(s.clone(), &sets, 1, 2, Some(1e-4)).unwrap();
        let b = study(s, &sets, 1, 3, Some(1e-4)).unwrap();
        let (ca, cb) = (csv(&a), csv(&b));
        assert_eq!(ca, cb, "threads do not matter");
        assert!(ca.starts_with("# SYNTHETIC scenarios"));
        let md = markdown(&a, "test");
        assert_eq!(md, markdown(&b, "test"));
        for line in md.lines().filter(|l| l.starts_with('#')) {
            assert!(
                line.contains("SYNTHETIC"),
                "header without SYNTHETIC: {line}"
            );
        }
        let ids: Vec<&str> = a.rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(
            &ids[..4],
            [
                "hold-spy",
                "hold-qqq",
                "gen_0346",
                "crash-aware-core-and-satellite-60-40"
            ]
        );
        for (k, r) in a.rows.iter().enumerate() {
            let sm = a.summary(k);
            assert_eq!(sm.paths, 1, "{}", r.id);
            assert!(sm.oos_sharpe.is_finite() && sm.worst_dd > 0.0, "{}", r.id);
            assert_eq!(a.results[k].all.errors, 0, "{}", r.id);
        }
        // One `all` row and one row per scenario for each row, after two header lines.
        assert_eq!(ca.lines().count(), 2 + a.rows.len() * 2);
        assert!(a.satellite_beats_template().is_some());
        assert_eq!(a.decor.len(), 3);
    }
}
