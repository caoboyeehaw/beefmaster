//! `bm-lab study`: honest studies on the lab's real walk-forward folds (`docs/lab/*_folds.csv`),
//! written to `docs/lab/study/`.
//!
//! The zoo's blend methods were designed with every fold in view, so their 2008-2026 numbers
//! are partly in-sample as a *choice of method*. These studies ask what would have held up:
//!
//! 1. **Holdout.** Every zoo method and fold-blend recipe, on a small grid of settings, is
//!    scored on 2008-2020 only; the method, its settings and the rows are chosen from that, and
//!    then scored on 2021-2026, which no choice read.
//! 2. **Persistence.** Does a row's top-quintile Sharpe or CAGR in one five-year block predict
//!    the next block?
//! 3. **Regimes.** Which no-put strategy families do best in up, flat and down SPY years, and
//!    does picking families by the prior year's regime help, walk-forward?
//! 4. **Intervals.** The percentile bootstrap against BCa and the jackknife, on simulated years
//!    with a known Sharpe and on the leaderboard's rows.
//!
//! Every setting below was fixed before the first run and is listed in the report.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::ci::{self, CiMethod, CI_LEVEL};
use crate::foldblend::{self, option_ids, spy_years, FoldRec, Rank, Variant};
use crate::proof::{day_of, pct, period_stats, svg_chart, Line, PeriodStats};
use crate::robust;
use crate::zoo::{self, geo_mean, sharpe_of, Method, Pool, Rng, ZPick, ZYear, Zoo};

// ------------------------------------------------------------------ settings (fixed first)

/// Last calendar year whose folds any holdout choice may read. The 2020 folds end on the first
/// trading day of 2021, where the 2021 folds start (folds are contiguous), so they hold no 2021
/// return.
pub const DEV_LAST: i64 = 2020;
/// First holdout year.
pub const HOLD_FIRST: i64 = DEV_LAST + 1;
/// The settings grid around each published method: its row count times these factors...
pub const TOP_MULTS: [f64; 3] = [0.5, 1.0, 2.0];
/// ... and these trailing-fold lookbacks.
pub const LOOKBACKS: [usize; 3] = [3, 5, 8];
/// Rows the frozen-row portfolios hold, and the dev folds a row needs.
pub const FROZEN_TOP: usize = 10;
pub const FROZEN_MIN_FOLDS: usize = 5;
/// Five-year blocks for persistence (2025 and the partial 2026 are left out).
pub const BLOCKS: [(i64, i64); 4] = [(2005, 2009), (2010, 2014), (2015, 2019), (2020, 2024)];
/// SPY's calendar return above this is an up year; below zero a down year; else flat.
pub const UP_ABOVE: f64 = 0.10;
/// Families held by the regime rules, past years a family needs, and past years with the
/// same prior regime a conditional score needs (else it uses every past year).
pub const REGIME_K: usize = 2;
pub const REGIME_MIN_PAST: usize = 3;
pub const REGIME_MIN_MATCH: usize = 2;
/// Rows a family needs in a year for its equal-weight return to count.
pub const FAMILY_MIN_ROWS: usize = 3;
/// Interval simulation: yearly returns ~ Normal(mean, sd), true Sharpe mean/sd.
pub const SIM_MEAN: f64 = 0.08;
pub const SIM_SD: f64 = 0.16;
pub const SIM_LENGTHS: [usize; 3] = [5, 10, 20];
pub const SIM_TRIALS: usize = 400;
pub const SIM_DRAWS: usize = 1_000;
pub const SIM_SEED: u64 = 0x57D7_2026_0000_0004;

// ------------------------------------------------------------------ small statistics

/// Ranks, 1 for the largest, ties sharing their average rank.
pub fn ranks_desc(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|a, b| v[*b].total_cmp(&v[*a]));
    let mut out = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
            j += 1;
        }
        let r = (i + j) as f64 / 2.0 + 1.0;
        for k in &idx[i..=j] {
            out[*k] = r;
        }
        i = j + 1;
    }
    out
}

/// Pearson correlation of two equal-length series.
pub fn pearson(a: &[f64], b: &[f64]) -> Option<f64> {
    if a.len() != b.len() || a.len() < 3 {
        return None;
    }
    let n = a.len() as f64;
    let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        sab += (x - ma) * (y - mb);
        saa += (x - ma).powi(2);
        sbb += (y - mb).powi(2);
    }
    (saa > 1e-15 && sbb > 1e-15).then(|| sab / (saa * sbb).sqrt())
}

/// Spearman rank correlation (Pearson of average ranks).
pub fn spearman(a: &[f64], b: &[f64]) -> Option<f64> {
    pearson(&ranks_desc(a), &ranks_desc(b))
}

/// P(X >= k) for X ~ Binomial(n, p), summed in log space.
pub fn binom_upper(k: usize, n: usize, p: f64) -> f64 {
    if k == 0 {
        return 1.0;
    }
    if k > n || p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    let (lp, lq) = (p.ln(), (1.0 - p).ln());
    let mut lpmf = n as f64 * lq;
    let mut tail = 0.0;
    for j in 0..=n {
        if j >= k {
            tail += lpmf.exp();
        }
        if j < n {
            lpmf += ((n - j) as f64 / (j + 1) as f64).ln() + lp - lq;
        }
    }
    tail.min(1.0)
}

pub(crate) fn stats_of(ys: &[&ZYear], spy: bool) -> PeriodStats {
    let rets: Vec<f64> = ys.iter().map(|y| if spy { y.spy } else { y.ret }).collect();
    let full: Vec<bool> = ys.iter().map(|y| !y.partial).collect();
    let span = match (ys.first(), ys.last()) {
        (Some(a), Some(b)) => match (day_of(&a.start), day_of(&b.end)) {
            (Some(x), Some(y)) => (y - x) as f64 / 365.25,
            _ => 0.0,
        },
        _ => 0.0,
    };
    period_stats(&rets, &full, span)
}

pub(crate) fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn opt2(x: Option<f64>) -> String {
    x.map_or_else(|| "n/a".into(), |v| format!("{v:.2}"))
}

// ------------------------------------------------------------------ 1. holdout

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Zoo(Method),
    Proof(Variant),
    /// Equal money across the no-put strategy families; inside each family the method's own
    /// rule (top `top` rows by its rank) picks the rows.
    Family(Method),
    /// The inner method under concentration caps (see `caps`).
    Capped {
        inner: Box<Kind>,
        caps: crate::caps::Caps,
    },
}

impl Kind {
    pub fn rank(&self) -> Rank {
        match self {
            Kind::Zoo(m) | Kind::Family(m) => m.rank,
            Kind::Proof(v) => v.rank,
            Kind::Capped { inner, .. } => inner.rank(),
        }
    }
    pub fn is_family(&self) -> bool {
        match self {
            Kind::Family(_) => true,
            Kind::Capped { inner, .. } => inner.is_family(),
            _ => false,
        }
    }
}

/// One method at one setting.
#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub id: String,
    /// The published method it varies (`zoo:top_sharpe`, `proof:balanced`, ...).
    pub base: String,
    pub name: String,
    /// The method at the settings the zoo and the proof publish.
    pub published: bool,
    pub baseline: bool,
    pub top: usize,
    pub lookback: usize,
    pub kind: Kind,
}

impl Config {
    pub fn settings(&self) -> String {
        if self.baseline {
            format!("every row, lookback {}", self.lookback)
        } else if self.kind.is_family() {
            format!("top {} per family, lookback {}", self.top, self.lookback)
        } else {
            format!("top {}, lookback {}", self.top, self.lookback)
        }
    }
}

/// The family-balanced method (fixed before its first run): each no-put family gets an equal
/// share of the money, and inside a family the top 3 rows by trailing CAGR (the zoo's
/// `top_cagr` rule: no speculative names, at most 2 per symbol and 3 per strategy) share it
/// equally. A family with no eligible row that year is left out and the others share its money.
pub fn family_method() -> Method {
    Method {
        id: "family_cagr",
        name: "Family-balanced: top 3 by trailing CAGR in each no-put family",
        top: 3,
        ..zoo::methods()
            .into_iter()
            .find(|m| m.id == "top_cagr")
            .expect("zoo has top_cagr")
    }
}

/// The family a row's strategy belongs to, for the family-balanced method (no puts, no
/// unclassified strategies).
pub fn balanced_family(strategy: &str) -> Option<&'static str> {
    match family(strategy) {
        "puts†" | "other" => None,
        f => Some(f),
    }
}

fn scaled(top: usize, mult: f64) -> usize {
    ((top as f64 * mult).round() as usize).max(2)
}

/// Every published zoo method and fold-blend recipe, and the grid around each (baselines only
/// at their published settings).
pub fn grid() -> Vec<Config> {
    let mut out = Vec::new();
    for m in zoo::methods() {
        let base = format!("zoo:{}", m.id);
        if m.baseline {
            out.push(Config {
                id: base.clone(),
                base,
                name: format!("Zoo: {}", m.name),
                published: true,
                baseline: true,
                top: m.top,
                lookback: m.lookback,
                kind: Kind::Zoo(m),
            });
            continue;
        }
        for mult in TOP_MULTS {
            for lb in LOOKBACKS {
                let top = scaled(m.top, mult);
                let published = mult == 1.0 && lb == m.lookback;
                out.push(Config {
                    id: if published {
                        base.clone()
                    } else {
                        format!("{base}:top{top}:lb{lb}")
                    },
                    base: base.clone(),
                    name: format!("Zoo: {}", m.name),
                    published,
                    baseline: false,
                    top,
                    lookback: lb,
                    kind: Kind::Zoo(Method {
                        top,
                        lookback: lb,
                        min_history: m.min_history.min(lb),
                        ..m.clone()
                    }),
                });
            }
        }
    }
    let m = family_method();
    let base = format!("study:{}", m.id);
    for mult in TOP_MULTS {
        for lb in LOOKBACKS {
            let top = scaled(m.top, mult);
            let published = mult == 1.0 && lb == m.lookback;
            out.push(Config {
                id: if published {
                    base.clone()
                } else {
                    format!("{base}:top{top}:lb{lb}")
                },
                base: base.clone(),
                name: format!("Study: {}", m.name),
                published,
                baseline: false,
                top,
                lookback: lb,
                kind: Kind::Family(Method {
                    top,
                    lookback: lb,
                    min_history: m.min_history.min(lb),
                    ..m.clone()
                }),
            });
        }
    }
    for v in foldblend::variants() {
        let base = format!("proof:{}", v.id);
        let baseline = v.rank == Rank::All;
        if baseline {
            out.push(Config {
                id: base.clone(),
                base,
                name: format!("Proof: {}", v.name),
                published: true,
                baseline: true,
                top: v.top,
                lookback: v.lookback,
                kind: Kind::Proof(v),
            });
            continue;
        }
        for mult in TOP_MULTS {
            for lb in LOOKBACKS {
                let top = scaled(v.top, mult);
                let published = mult == 1.0 && lb == v.lookback;
                out.push(Config {
                    id: if published {
                        base.clone()
                    } else {
                        format!("{base}:top{top}:lb{lb}")
                    },
                    base: base.clone(),
                    name: format!("Proof: {}", v.name),
                    published,
                    baseline: false,
                    top,
                    lookback: lb,
                    kind: Kind::Proof(Variant {
                        top,
                        lookback: lb,
                        min_history: v.min_history.min(lb),
                        ..v.clone()
                    }),
                });
            }
        }
    }
    out
}

pub type SpyYears = BTreeMap<i64, (f64, String, String, bool)>;
pub type Rows<'a> = BTreeMap<String, Vec<&'a FoldRec>>;

/// The rows and pools every config reads.
pub struct Inputs<'a> {
    pub zrows: Rows<'a>,
    /// `zrows` split by [`balanced_family`] (rows of no family left out).
    pub fam_rows: BTreeMap<&'static str, Rows<'a>>,
    pub pool: Pool,
    pub prows: HashMap<String, Vec<&'a FoldRec>>,
    pub options: HashSet<String>,
    pub spy: SpyYears,
}

impl<'a> Inputs<'a> {
    /// `zoo_recs`: the zoo's strict calendar-year records; `proof_recs`: the fold-blend proof's.
    pub fn new(zoo_recs: &'a [FoldRec], proof_recs: &'a [FoldRec]) -> Inputs<'a> {
        let mut zrows: BTreeMap<String, Vec<&FoldRec>> = BTreeMap::new();
        for r in zoo_recs {
            zrows.entry(r.key()).or_default().push(r);
        }
        let mut prows: HashMap<String, Vec<&FoldRec>> = HashMap::new();
        for r in proof_recs {
            prows.entry(r.key()).or_default().push(r);
        }
        let options = option_ids();
        let pool = Pool {
            options: options.clone(),
            runnable: zrows
                .iter()
                .filter(|(_, v)| zoo::runnable(&v[0].strategy, &v[0].symbols))
                .map(|(k, _)| k.clone())
                .collect(),
            allow_puts: false,
        };
        Inputs {
            fam_rows: split_families(&zrows),
            zrows,
            pool,
            prows,
            options,
            spy: spy_years(zoo_recs),
        }
    }
}

pub fn split_families<'a>(zrows: &Rows<'a>) -> BTreeMap<&'static str, Rows<'a>> {
    let mut out: BTreeMap<&'static str, Rows<'a>> = BTreeMap::new();
    for (k, v) in zrows {
        if let Some(f) = balanced_family(&v[0].strategy) {
            out.entry(f).or_default().insert(k.clone(), v.clone());
        }
    }
    out
}

/// The family-balanced picks for `year`: `m`'s own rule inside each family, then equal money
/// per family that picked something.
pub fn family_picks(
    m: &Method,
    year: i64,
    year_start: i64,
    fam_rows: &BTreeMap<&'static str, Rows>,
    pool: &Pool,
) -> Vec<ZPick> {
    let per: Vec<Vec<ZPick>> = fam_rows
        .values()
        .map(|rows| zoo::select(m, year, year_start, rows, pool))
        .filter(|p| !p.is_empty())
        .collect();
    let n = per.len() as f64;
    per.into_iter()
        .flatten()
        .map(|mut p| {
            p.weight /= n;
            p
        })
        .collect()
}

pub(crate) fn proof_pick(p: &foldblend::Pick) -> ZPick {
    ZPick {
        key: p.rec.key(),
        strategy: p.rec.strategy.clone(),
        symbols: p.rec.symbols.clone(),
        source: p.rec.group.clone(),
        weight: p.weight,
        score: p.score,
        history: p.history,
        ret: p.rec.ret,
        cfg: p.rec.cfg.clone(),
        options: p.options,
        high_beta: zoo::high_beta(&p.rec.symbols),
        puts: bm_blend::uses_puts(&p.rec.strategy),
        prior: BTreeMap::new(),
    }
}

/// The config's picks for every SPY year (empty where it has nothing to pick).
pub fn picks_of(cfg: &Config, inp: &Inputs) -> Vec<Vec<ZPick>> {
    inp.spy.keys().map(|y| picks_in(cfg, inp, *y)).collect()
}

/// The config's picks for one SPY year (empty where it has nothing to pick or no SPY row).
pub fn picks_in(cfg: &Config, inp: &Inputs, y: i64) -> Vec<ZPick> {
    let Some(s) = inp.spy.get(&y) else {
        return Vec::new();
    };
    let ys = day_of(&s.1).unwrap_or(i64::MIN);
    match &cfg.kind {
        Kind::Zoo(m) => zoo::select(m, y, ys, &inp.zrows, &inp.pool),
        Kind::Proof(v) => foldblend::select(v, y, &inp.prows, &inp.options)
            .iter()
            .map(proof_pick)
            .collect(),
        Kind::Family(m) => family_picks(m, y, ys, &inp.fam_rows, &inp.pool),
        Kind::Capped { inner, caps } => crate::caps::capped_picks(inner, caps, y, inp),
    }
}

/// One config's walk-forward record, split at the holdout.
#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    pub cfg: Config,
    pub years: Vec<ZYear>,
    pub dev: PeriodStats,
    pub hold: PeriodStats,
}

impl Scored {
    pub fn dev_years(&self) -> Vec<&ZYear> {
        self.years.iter().filter(|y| y.year <= DEV_LAST).collect()
    }
    pub fn hold_years(&self) -> Vec<&ZYear> {
        self.years.iter().filter(|y| y.year >= HOLD_FIRST).collect()
    }
}

/// A pre-declared rule for choosing in 2020, and what it chose.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub rule: &'static str,
    pub idx: usize,
}

/// A frozen set of rows chosen from 2005-2020 folds and held, equal weight, from 2021.
#[derive(Debug, Clone, PartialEq)]
pub struct Frozen {
    pub name: &'static str,
    pub keys: Vec<String>,
    pub years: Vec<ZYear>,
    pub hold: PeriodStats,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Holdout {
    pub first: i64,
    pub last: i64,
    pub scored: Vec<Scored>,
    pub spy_dev: PeriodStats,
    pub spy_hold: PeriodStats,
    pub choices: Vec<Choice>,
    pub frozen: Vec<Frozen>,
    /// No-put pool rows with enough dev folds, and how many pass the deflated Sharpe test on
    /// their 2005-2020 folds alone.
    pub dsr_rows: usize,
    pub dsr_pass: usize,
}

/// The three pre-declared choices, made from 2008-2020 numbers only.
pub fn choose(scored: &[Scored], spy_dev: &PeriodStats) -> Vec<Choice> {
    let cand: Vec<usize> = (0..scored.len())
        .filter(|i| !scored[*i].cfg.baseline)
        .collect();
    let best = |f: &dyn Fn(&Scored) -> (f64, f64), set: &[usize]| -> Option<usize> {
        set.iter().copied().max_by(|a, b| {
            let (x, y) = (f(&scored[*a]), f(&scored[*b]));
            x.0.total_cmp(&y.0)
                .then(x.1.total_cmp(&y.1))
                .then_with(|| scored[*b].cfg.id.cmp(&scored[*a].cfg.id))
        })
    };
    let mut out = Vec::new();
    if let Some(i) = best(&|s| (s.dev.sharpe, s.dev.cagr), &cand) {
        out.push(Choice {
            rule: "Best 2008-2020 Sharpe",
            idx: i,
        });
    }
    if let Some(i) = best(&|s| (s.dev.cagr, s.dev.sharpe), &cand) {
        out.push(Choice {
            rule: "Best 2008-2020 CAGR",
            idx: i,
        });
    }
    let ok: Vec<usize> = cand
        .iter()
        .copied()
        .filter(|i| scored[*i].dev.sharpe >= spy_dev.sharpe)
        .collect();
    let agg = best(&|s| (s.dev.cagr, s.dev.sharpe), &ok)
        .or_else(|| best(&|s| (s.dev.cagr, s.dev.sharpe), &cand));
    if let Some(i) = agg {
        out.push(Choice {
            rule: "Aggressive: best 2008-2020 CAGR with Sharpe at least SPY's",
            idx: i,
        });
    }
    out
}

/// Rows of the zoo's strict pool (no puts, runnable, no speculative names) ranked by `rank` on
/// all their full 2005-2020 folds; the top [`FROZEN_TOP`] (at most 2 per symbol, 3 per
/// strategy) are held equal weight from 2021, each year among those with a fold that year.
pub fn frozen(inp: &Inputs, rank: Rank, name: &'static str, years: &[i64], cost: f64) -> Frozen {
    let mut cands: Vec<(f64, String, String, String)> = Vec::new();
    for (key, recs) in &inp.zrows {
        let r0 = recs[0];
        if bm_blend::uses_puts(&r0.strategy)
            || zoo::high_beta(&r0.symbols)
            || !inp.pool.runnable.contains(key)
        {
            continue;
        }
        let mut dev: Vec<&&FoldRec> = recs
            .iter()
            .filter(|r| r.year <= DEV_LAST && !r.partial)
            .collect();
        dev.sort_by_key(|r| r.year);
        if dev.len() < FROZEN_MIN_FOLDS {
            continue;
        }
        let rets: Vec<f64> = dev.iter().map(|r| r.ret).collect();
        cands.push((
            foldblend::score(rank, &rets),
            key.clone(),
            r0.symbols.clone(),
            r0.strategy.clone(),
        ));
    }
    cands.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let (mut sym, mut strat): (HashMap<String, usize>, HashMap<String, usize>) = Default::default();
    let mut keys = Vec::new();
    for (_, k, sy, st) in cands {
        if keys.len() >= FROZEN_TOP {
            break;
        }
        if sym.get(&sy).copied().unwrap_or(0) >= 2 || strat.get(&st).copied().unwrap_or(0) >= 3 {
            continue;
        }
        *sym.entry(sy).or_default() += 1;
        *strat.entry(st).or_default() += 1;
        keys.push(k);
    }
    let hold: Vec<i64> = years.iter().copied().filter(|y| *y >= HOLD_FIRST).collect();
    let picks: Vec<Vec<ZPick>> = hold
        .iter()
        .map(|y| {
            let mut v: Vec<ZPick> = keys
                .iter()
                .filter_map(|k| {
                    let r = inp.zrows.get(k)?.iter().find(|r| r.year == *y)?;
                    Some(ZPick {
                        key: k.clone(),
                        strategy: r.strategy.clone(),
                        symbols: r.symbols.clone(),
                        source: r.group.clone(),
                        weight: 0.0,
                        score: 0.0,
                        history: 0,
                        ret: r.ret,
                        cfg: r.cfg.clone(),
                        options: inp.options.contains(&r.strategy),
                        high_beta: false,
                        puts: false,
                        prior: BTreeMap::new(),
                    })
                })
                .collect();
            let w = 1.0 / v.len().max(1) as f64;
            v.iter_mut().for_each(|p| p.weight = w);
            v
        })
        .collect();
    let ys = zoo::costed(&hold, picks, &inp.spy, cost);
    let hs = stats_of(&ys.iter().collect::<Vec<_>>(), false);
    Frozen {
        name,
        keys,
        years: ys,
        hold: hs,
    }
}

/// How many no-put pool rows pass the deflated Sharpe test on their 2005-2020 folds alone.
fn dev_dsr(inp: &Inputs) -> (usize, usize) {
    let rows: Vec<Vec<f64>> = inp
        .zrows
        .iter()
        .filter(|(k, v)| !bm_blend::uses_puts(&v[0].strategy) && inp.pool.runnable.contains(*k))
        .map(|(_, v)| {
            let mut d: Vec<&&FoldRec> = v
                .iter()
                .filter(|r| r.year <= DEV_LAST && !r.partial)
                .collect();
            d.sort_by_key(|r| r.year);
            d.iter().map(|r| r.ret).collect::<Vec<f64>>()
        })
        .filter(|r| r.len() >= FROZEN_MIN_FOLDS)
        .collect();
    let srs: Vec<f64> = rows.iter().filter_map(|r| sharpe_of(r)).collect();
    let n = srs.len() as f64;
    let var = if srs.len() > 1 {
        let m = srs.iter().sum::<f64>() / n;
        srs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    let pass = rows
        .iter()
        .filter(|r| zoo::dsr(r, var, rows.len()).is_some_and(|d| d >= zoo::DSR_PASS))
        .count();
    (rows.len(), pass)
}

/// One config's picks for `ys`, costed and split at the holdout.
pub fn score_picks(
    cfg: Config,
    picks: Vec<Vec<ZPick>>,
    ys: &[i64],
    inp: &Inputs,
    cost: f64,
) -> Scored {
    let years = zoo::costed(ys, picks, &inp.spy, cost);
    let dev = stats_of(
        &years
            .iter()
            .filter(|y| y.year <= DEV_LAST)
            .collect::<Vec<_>>(),
        false,
    );
    let hold = stats_of(
        &years
            .iter()
            .filter(|y| y.year >= HOLD_FIRST)
            .collect::<Vec<_>>(),
        false,
    );
    Scored {
        cfg,
        years,
        dev,
        hold,
    }
}

/// Run the whole grid from the first year every published config can pick, split at 2020,
/// and make the pre-declared choices.
pub fn holdout(inp: &Inputs, cost: f64) -> Result<Holdout, String> {
    let cfgs = grid();
    let years: Vec<i64> = inp.spy.keys().copied().collect();
    let all: Vec<Vec<Vec<ZPick>>> = cfgs.iter().map(|c| picks_of(c, inp)).collect();
    let first = (0..years.len())
        .find(|&k| {
            cfgs.iter()
                .zip(&all)
                .filter(|(c, _)| c.published)
                .all(|(_, p)| !p[k].is_empty())
        })
        .ok_or("no year where every published method has a pick")?;
    if years[first] > DEV_LAST {
        return Err("no development years before the holdout".into());
    }
    let ys = &years[first..];
    let scored: Vec<Scored> = cfgs
        .into_iter()
        .zip(all)
        .map(|(cfg, p)| score_picks(cfg, p.into_iter().skip(first).collect(), ys, inp, cost))
        .collect();
    let s0 = &scored[0];
    let spy_dev = stats_of(&s0.dev_years(), true);
    let spy_hold = stats_of(&s0.hold_years(), true);
    let choices = choose(&scored, &spy_dev);
    let frozen = vec![
        frozen(
            inp,
            Rank::TrailingSharpe,
            "Frozen 10 rows, best 2005-2020 Sharpe",
            ys,
            cost,
        ),
        frozen(
            inp,
            Rank::TrailingCagr,
            "Frozen 10 rows, best 2005-2020 CAGR",
            ys,
            cost,
        ),
    ];
    let (dsr_rows, dsr_pass) = dev_dsr(inp);
    Ok(Holdout {
        first: ys[0],
        last: *ys.last().unwrap_or(&ys[0]),
        scored,
        spy_dev,
        spy_hold,
        choices,
        frozen,
        dsr_rows,
        dsr_pass,
    })
}

impl Holdout {
    pub fn published(&self) -> Vec<&Scored> {
        self.scored.iter().filter(|s| s.cfg.published).collect()
    }

    /// Spearman of 2008-2020 vs 2021-2026 (Sharpe, CAGR) over `set`.
    pub fn rank_corr(set: &[&Scored]) -> (Option<f64>, Option<f64>) {
        let ds: Vec<f64> = set.iter().map(|s| s.dev.sharpe).collect();
        let hs: Vec<f64> = set.iter().map(|s| s.hold.sharpe).collect();
        let dc: Vec<f64> = set.iter().map(|s| s.dev.cagr).collect();
        let hc: Vec<f64> = set.iter().map(|s| s.hold.cagr).collect();
        (spearman(&ds, &hs), spearman(&dc, &hc))
    }
}

// ------------------------------------------------------------------ 2. persistence

/// Strategy families, by what each strategy is designed to do (fixed before the first run).
pub fn family(strategy: &str) -> &'static str {
    if bm_blend::uses_puts(strategy) {
        return "puts†";
    }
    match strategy {
        "golden_cross" | "macd" | "donchian" | "kama_trend" | "keltner_breakout"
        | "trend_ensemble" | "tsmom" | "faber_gtaa" | "dual_momentum" => "trend",
        "xs_momentum" | "high52_momentum" | "sector_rotation" => "momentum",
        "rsi2"
        | "bollinger"
        | "ibs_reversion"
        | "double_sevens"
        | "st_reversal"
        | "pairs_ratio_reversion"
        | "vix_spike_reversion" => "mean reversion",
        "turn_of_month" | "sell_in_may" => "seasonal",
        "vol_target" | "low_vol_stocks" | "risk_parity" | "vrp_timing" | "vix_term_structure" => {
            "risk-managed"
        }
        "equal_weight" | "sixty_forty" | "permanent_portfolio" | "buy_hold" => "allocation",
        "covered_call" | "pmcc" | "momentum_calls" | "leaps_trend_call" | "call_debit_spread"
        | "call_butterfly" | "calendar_spread" => "calls†",
        _ => "other",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Sharpe,
    Cagr,
}

impl Metric {
    pub fn label(self) -> &'static str {
        match self {
            Metric::Sharpe => "Sharpe",
            Metric::Cagr => "CAGR",
        }
    }
}

/// Each row's score in the block: rows need every one of its years as a full calendar year.
/// Sharpe is mean/stdev with the stdev floored at 5% (the zoo's ranking score).
pub fn block_scores(recs: &[FoldRec], block: (i64, i64), metric: Metric) -> BTreeMap<String, f64> {
    let mut by: BTreeMap<String, BTreeMap<i64, f64>> = BTreeMap::new();
    for r in recs
        .iter()
        .filter(|r| !r.partial && r.year >= block.0 && r.year <= block.1)
    {
        by.entry(r.key()).or_default().insert(r.year, r.ret);
    }
    let need = (block.1 - block.0 + 1) as usize;
    by.into_iter()
        .filter(|(_, v)| v.len() == need)
        .map(|(k, v)| {
            let rets: Vec<f64> = v.into_values().collect();
            let s = match metric {
                Metric::Sharpe => foldblend::score(Rank::TrailingSharpe, &rets),
                Metric::Cagr => geo_mean(&rets),
            };
            (k, s)
        })
        .collect()
}

/// Quintile of each key among `keys` (0 = top fifth), by score, ties by key.
pub fn quintiles(scores: &BTreeMap<String, f64>, keys: &[String]) -> HashMap<String, usize> {
    let mut v: Vec<&String> = keys.iter().collect();
    v.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]).then_with(|| a.cmp(b)));
    let n = v.len();
    v.into_iter()
        .enumerate()
        .map(|(i, k)| (k.clone(), i * 5 / n.max(1)))
        .collect()
}

/// One row's move from one block to the next.
#[derive(Debug, Clone, PartialEq)]
pub struct Move {
    pub pair: usize,
    pub key: String,
    pub strategy: String,
    pub from: usize,
    pub to: usize,
}

/// Moves of every row present in both blocks of each consecutive pair (quintiles within the
/// rows present in both), and the Spearman correlation of the two blocks' scores per pair.
pub fn moves(recs: &[FoldRec], metric: Metric) -> (Vec<Move>, Vec<(usize, Option<f64>)>) {
    let strat: HashMap<String, String> =
        recs.iter().map(|r| (r.key(), r.strategy.clone())).collect();
    let blocks: Vec<BTreeMap<String, f64>> = BLOCKS
        .iter()
        .map(|b| block_scores(recs, *b, metric))
        .collect();
    let mut out = Vec::new();
    let mut corr = Vec::new();
    for p in 0..blocks.len().saturating_sub(1) {
        let (a, b) = (&blocks[p], &blocks[p + 1]);
        let keys: Vec<String> = a.keys().filter(|k| b.contains_key(*k)).cloned().collect();
        let (qa, qb) = (quintiles(a, &keys), quintiles(b, &keys));
        let xa: Vec<f64> = keys.iter().map(|k| a[k]).collect();
        let xb: Vec<f64> = keys.iter().map(|k| b[k]).collect();
        corr.push((keys.len(), spearman(&xa, &xb)));
        for k in keys {
            out.push(Move {
                pair: p,
                from: qa[&k],
                to: qb[&k],
                strategy: strat[&k].clone(),
                key: k,
            });
        }
    }
    (out, corr)
}

/// Pooled 5x5 transition counts (from quintile, to quintile).
pub fn transition_table(ms: &[Move]) -> [[usize; 5]; 5] {
    let mut t = [[0usize; 5]; 5];
    for m in ms {
        t[m.from][m.to] += 1;
    }
    t
}

/// Top-quintile persistence of a set of moves: (rows in the top fifth, of them still there,
/// hit rate, chance = share of all `base` moves that land in the top fifth, one-sided
/// binomial p-value of the hits against chance).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub top: usize,
    pub stay: usize,
    pub rate: f64,
    pub chance: f64,
    pub p: f64,
}

pub fn hit(ms: &[&Move], base: &[Move]) -> Hit {
    let top: Vec<&&Move> = ms.iter().filter(|m| m.from == 0).collect();
    let stay = top.iter().filter(|m| m.to == 0).count();
    let chance = base.iter().filter(|m| m.to == 0).count() as f64 / base.len().max(1) as f64;
    Hit {
        top: top.len(),
        stay,
        rate: stay as f64 / top.len().max(1) as f64,
        chance,
        p: binom_upper(stay, top.len(), chance),
    }
}

/// The persistence study on one record set: for each population (all rows, no-put rows) and
/// metric, the moves and their per-pair correlations.
pub struct PersistRun {
    pub pool: &'static str,
    pub population: &'static str,
    pub metric: Metric,
    pub moves: Vec<Move>,
    pub corr: Vec<(usize, Option<f64>)>,
}

pub fn persistence(recs: &[FoldRec], pool: &'static str) -> Vec<PersistRun> {
    let noput: Vec<FoldRec> = recs
        .iter()
        .filter(|r| !bm_blend::uses_puts(&r.strategy))
        .cloned()
        .collect();
    let mut out = Vec::new();
    for (population, set) in [("all rows", recs), ("no-put rows", &noput[..])] {
        for metric in [Metric::Sharpe, Metric::Cagr] {
            let (moves, corr) = moves(set, metric);
            out.push(PersistRun {
                pool,
                population,
                metric,
                moves,
                corr,
            });
        }
    }
    out
}

impl PersistRun {
    pub fn overall(&self) -> Hit {
        hit(&self.moves.iter().collect::<Vec<_>>(), &self.moves)
    }

    pub fn by_family(&self) -> Vec<(&'static str, Hit, usize)> {
        let fams: BTreeSet<&'static str> = self.moves.iter().map(|m| family(&m.strategy)).collect();
        fams.into_iter()
            .map(|f| {
                let ms: Vec<&Move> = self
                    .moves
                    .iter()
                    .filter(|m| family(&m.strategy) == f)
                    .collect();
                let n = ms.len();
                (f, hit(&ms, &self.moves), n)
            })
            .collect()
    }
}

// ------------------------------------------------------------------ 3. regimes

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Regime {
    Up,
    Flat,
    Down,
}

impl Regime {
    pub fn label(self) -> &'static str {
        match self {
            Regime::Up => "up",
            Regime::Flat => "flat",
            Regime::Down => "down",
        }
    }
}

/// SPY's calendar year: up above +10%, down below 0, else flat.
pub fn classify(spy: f64) -> Regime {
    if spy > UP_ABOVE {
        Regime::Up
    } else if spy < 0.0 {
        Regime::Down
    } else {
        Regime::Flat
    }
}

/// Equal-weight yearly return of each no-put family over the zoo's default blend pool (no
/// puts, runnable, no speculative names), and SPY's years.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FamilyYears {
    /// year -> (SPY return, partial, length in years)
    pub spy: BTreeMap<i64, (f64, bool, f64)>,
    /// family -> year -> (mean return, rows)
    pub fam: BTreeMap<&'static str, BTreeMap<i64, (f64, usize)>>,
}

pub fn family_years(recs: &[FoldRec]) -> FamilyYears {
    let mut out = FamilyYears::default();
    for (y, s) in spy_years(recs) {
        let len = match (day_of(&s.1), day_of(&s.2)) {
            (Some(a), Some(b)) if s.3 => (b - a) as f64 / 365.25,
            _ => 1.0,
        };
        out.spy.insert(y, (s.0, s.3, len));
    }
    let mut sums: BTreeMap<&'static str, BTreeMap<i64, (f64, usize)>> = BTreeMap::new();
    for r in recs.iter().filter(|r| {
        !bm_blend::uses_puts(&r.strategy)
            && !zoo::high_beta(&r.symbols)
            && zoo::runnable(&r.strategy, &r.symbols)
    }) {
        let e = sums
            .entry(family(&r.strategy))
            .or_default()
            .entry(r.year)
            .or_default();
        e.0 += r.ret;
        e.1 += 1;
    }
    for (f, ys) in sums {
        let m: BTreeMap<i64, (f64, usize)> = ys
            .into_iter()
            .filter(|(_, (_, n))| *n >= FAMILY_MIN_ROWS)
            .map(|(y, (s, n))| (y, (s / n as f64, n)))
            .collect();
        if !m.is_empty() {
            out.fam.insert(f, m);
        }
    }
    out
}

impl FamilyYears {
    pub fn regime(&self, year: i64) -> Option<Regime> {
        self.spy.get(&year).map(|s| classify(s.0))
    }

    /// Mean return of `f` over full years `t` where `pick(t)` holds.
    pub fn mean_where(&self, f: &str, pick: impl Fn(i64) -> bool) -> (f64, usize) {
        let v: Vec<f64> = self
            .fam
            .get(f)
            .map(|m| {
                m.iter()
                    .filter(|(y, _)| !self.spy.get(y).is_some_and(|s| s.1) && pick(**y))
                    .map(|(_, x)| x.0)
                    .collect()
            })
            .unwrap_or_default();
        (
            if v.is_empty() {
                f64::NAN
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            },
            v.len(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// Top families by their mean return in past years that followed the same SPY regime as
    /// last year (walk-forward).
    PriorRegime,
    /// Top families by their mean return in all past years (walk-forward).
    Unconditional,
    /// Every family, equal weight.
    AllFamilies,
    /// Top families by their mean return in past years of the same regime as *this* year:
    /// needs this year's SPY return, so it is hindsight (an upper bound, not tradeable).
    SameYearHindsight,
}

impl Rule {
    pub fn label(self) -> &'static str {
        match self {
            Rule::PriorRegime => "Top 2 families by last year's regime (walk-forward)",
            Rule::Unconditional => "Top 2 families by all past years (walk-forward)",
            Rule::AllFamilies => "Every family, equal weight",
            Rule::SameYearHindsight => "Top 2 families by this year's regime (hindsight)",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Rule::PriorRegime => "prior_regime",
            Rule::Unconditional => "unconditional",
            Rule::AllFamilies => "all_families",
            Rule::SameYearHindsight => "same_year_hindsight",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WfYear {
    pub year: i64,
    pub partial: bool,
    /// Length in years (1 for a full year).
    pub len: f64,
    pub prior: Option<Regime>,
    pub picks: Vec<&'static str>,
    pub ret: f64,
    pub spy: f64,
}

/// One rule's families for `year`, reading only years before it (and, for the hindsight rule,
/// this year's SPY regime).
pub fn rule_picks(fy: &FamilyYears, rule: Rule, year: i64) -> Vec<&'static str> {
    let elig: Vec<&'static str> = fy
        .fam
        .iter()
        .filter(|(_, m)| {
            m.contains_key(&year)
                && m.keys()
                    .filter(|t| **t < year && !fy.spy.get(t).is_some_and(|s| s.1))
                    .count()
                    >= REGIME_MIN_PAST
        })
        .map(|(f, _)| *f)
        .collect();
    if rule == Rule::AllFamilies {
        return elig;
    }
    let target = match rule {
        Rule::PriorRegime => fy.regime(year - 1),
        Rule::SameYearHindsight => fy.regime(year),
        _ => None,
    };
    let mut scored: Vec<(f64, &'static str)> = elig
        .iter()
        .map(|f| {
            let all = fy.mean_where(f, |t| t < year).0;
            let s = match (rule, target) {
                (Rule::PriorRegime, Some(r)) => {
                    let (m, n) = fy.mean_where(f, |t| t < year && fy.regime(t - 1) == Some(r));
                    if n >= REGIME_MIN_MATCH {
                        m
                    } else {
                        all
                    }
                }
                (Rule::SameYearHindsight, Some(r)) => {
                    let (m, n) = fy.mean_where(f, |t| t < year && fy.regime(t) == Some(r));
                    if n >= REGIME_MIN_MATCH {
                        m
                    } else {
                        all
                    }
                }
                _ => all,
            };
            (s, *f)
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    scored.into_iter().take(REGIME_K).map(|x| x.1).collect()
}

/// Run a rule from `first` to the last SPY year, equal weight across its families, 10 bps
/// (or `cost`) per unit of family weight moved.
pub fn regime_wf(fy: &FamilyYears, rule: Rule, first: i64, cost_bps: f64) -> Vec<WfYear> {
    let first = first.max(fy.spy.keys().next().copied().unwrap_or(first) + 1);
    let mut prev: HashMap<&'static str, f64> = HashMap::new();
    let mut out = Vec::new();
    for (&y, &(spy, partial, len)) in fy.spy.range(first..) {
        let picks = rule_picks(fy, rule, y);
        let w = 1.0 / picks.len().max(1) as f64;
        let now: HashMap<&'static str, f64> = picks.iter().map(|f| (*f, w)).collect();
        let keys: BTreeSet<&&str> = now.keys().chain(prev.keys()).collect();
        let turn: f64 = keys
            .iter()
            .map(|k| (now.get(**k).unwrap_or(&0.0) - prev.get(**k).unwrap_or(&0.0)).abs())
            .sum();
        let gross: f64 = picks.iter().map(|f| w * fy.fam[f][&y].0).sum();
        out.push(WfYear {
            year: y,
            partial,
            len,
            prior: fy.regime(y - 1),
            picks,
            ret: (1.0 + gross) * (1.0 - turn * cost_bps / 10_000.0) - 1.0,
            spy,
        });
        prev = now;
    }
    out
}

fn wf_stats(ys: &[&WfYear], spy: bool) -> PeriodStats {
    let rets: Vec<f64> = ys.iter().map(|y| if spy { y.spy } else { y.ret }).collect();
    let full: Vec<bool> = ys.iter().map(|y| !y.partial).collect();
    let span: f64 = ys.iter().map(|y| y.len).sum();
    period_stats(&rets, &full, span)
}

// ------------------------------------------------------------------ 4. intervals

/// Coverage of 90% intervals of the Sharpe on simulated normal yearly returns with a known
/// Sharpe: (n, method, share covering, share entirely above the truth, share entirely below,
/// mean lower end, mean upper end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coverage {
    pub n: usize,
    pub method: CiMethod,
    pub cover: f64,
    pub above: f64,
    pub below: f64,
    pub lo: f64,
    pub hi: f64,
}

fn normal(rng: &mut Rng) -> f64 {
    let u1 = rng.uniform().max(1e-300);
    let u2 = rng.uniform();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

pub fn coverage(n: usize, trials: usize, draws: usize, seed: u64) -> Vec<Coverage> {
    let truth = SIM_MEAN / SIM_SD;
    let ms = [CiMethod::Percentile, CiMethod::Bca, CiMethod::Jackknife];
    let mut acc = [[0.0f64; 5]; 3];
    let mut rng = Rng::new(seed ^ n as u64);
    let mut ok = 0usize;
    for t in 0..trials {
        let x: Vec<f64> = (0..n)
            .map(|_| SIM_MEAN + SIM_SD * normal(&mut rng))
            .collect();
        let Some((_, sh)) = zoo::bootstrap_draws(&x, draws, seed.wrapping_add(t as u64)) else {
            continue;
        };
        let ivs: Vec<Option<zoo::Interval>> = ms
            .iter()
            .map(|m| ci::interval(*m, &x, &sh, sharpe_of, CI_LEVEL))
            .collect();
        if ivs.iter().any(Option::is_none) {
            continue;
        }
        ok += 1;
        for (k, iv) in ivs.into_iter().flatten().enumerate() {
            acc[k][0] += f64::from(u8::from(iv.lo <= truth && truth <= iv.hi));
            acc[k][1] += f64::from(u8::from(iv.lo > truth));
            acc[k][2] += f64::from(u8::from(iv.hi < truth));
            acc[k][3] += iv.lo;
            acc[k][4] += iv.hi;
        }
    }
    let d = ok.max(1) as f64;
    ms.iter()
        .zip(acc)
        .map(|(m, a)| Coverage {
            n,
            method: *m,
            cover: a[0] / d,
            above: a[1] / d,
            below: a[2] / d,
            lo: a[3] / d,
            hi: a[4] / d,
        })
        .collect()
}

/// The leaderboard's ranked rows under each interval method: (method, rows, mean Sharpe lower
/// end, mean upper end, rows whose lower end is above 0, rows whose interval misses the point
/// estimate).
pub fn leaderboard_ci(z: &Zoo) -> Vec<(CiMethod, usize, f64, f64, usize, usize)> {
    [CiMethod::Percentile, CiMethod::Bca, CiMethod::Jackknife]
        .into_iter()
        .map(|m| {
            let lb = zoo::leaderboard_with(z, m);
            let iv: Vec<(f64, zoo::Interval)> = lb
                .iter()
                .filter_map(|e| e.luck.sharpe.map(|s| (e.stats.sharpe, s)))
                .collect();
            let n = iv.len().max(1) as f64;
            (
                m,
                iv.len(),
                iv.iter().map(|x| x.1.lo).sum::<f64>() / n,
                iv.iter().map(|x| x.1.hi).sum::<f64>() / n,
                iv.iter().filter(|x| x.1.lo > 0.0).count(),
                iv.iter().filter(|x| x.0 < x.1.lo || x.0 > x.1.hi).count(),
            )
        })
        .collect()
}

// ------------------------------------------------------------------ report

fn hold_row(s: &Scored, dev_rank: &str, hold_rank: &str, spy_hold: &PeriodStats) -> String {
    format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
        s.cfg.name,
        s.cfg.settings(),
        pct(s.dev.cagr),
        num(s.dev.sharpe),
        dev_rank,
        pct(s.hold.cagr),
        num(s.hold.sharpe),
        hold_rank,
        pct(s.hold.max_dd),
        match (s.hold.cagr > spy_hold.cagr, s.hold.sharpe > spy_hold.sharpe) {
            (true, true) => "yes, both",
            (true, false) => "CAGR only",
            (false, true) => "Sharpe only",
            (false, false) => "no",
        }
    )
}

fn fmt_rank(r: f64) -> String {
    if r.fract() == 0.0 {
        format!("{r:.0}")
    } else {
        format!("{r:.1}")
    }
}

/// The holdout's headline table: every published method, ranked on 2008-2020 and on
/// 2021-2026 by Sharpe, next to SPY.
/// `extra` rows (the capped published methods) follow, unranked.
pub fn holdout_table(h: &Holdout, extra: &[&Scored]) -> String {
    let pubs = h.published();
    let dr = ranks_desc(&pubs.iter().map(|s| s.dev.sharpe).collect::<Vec<_>>());
    let hr = ranks_desc(&pubs.iter().map(|s| s.hold.sharpe).collect::<Vec<_>>());
    let mut md = format!(
        "| Method | Settings | {f}-{d} CAGR | {f}-{d} Sharpe | Rank {f}-{d} | {hf}-{l} CAGR | {hf}-{l} Sharpe | Rank {hf}-{l} | {hf}-{l} max DD (year-end) | Beat SPY {hf}-{l}? |\n|---|---|---|---|---|---|---|---|---|---|\n",
        f = h.first,
        d = DEV_LAST,
        hf = HOLD_FIRST,
        l = h.last
    );
    let mut order: Vec<usize> = (0..pubs.len()).collect();
    order.sort_by(|a, b| dr[*a].total_cmp(&dr[*b]));
    for i in order {
        md.push_str(&hold_row(
            pubs[i],
            &fmt_rank(dr[i]),
            &fmt_rank(hr[i]),
            &h.spy_hold,
        ));
    }
    for s in extra {
        md.push_str(&hold_row(s, "-", "-", &h.spy_hold));
    }
    let _ = writeln!(
        md,
        "| SPY buy-and-hold | | {} | {} | | {} | {} | | {} | |",
        pct(h.spy_dev.cagr),
        num(h.spy_dev.sharpe),
        pct(h.spy_hold.cagr),
        num(h.spy_hold.sharpe),
        pct(h.spy_hold.max_dd)
    );
    if !extra.is_empty() {
        md.push_str("\nRows marked capped are the published methods under concentration caps (unranked; see \"Concentration caps\" below).\n");
    }
    md
}

fn choice_table(h: &Holdout) -> String {
    let mut md = format!(
        "| Rule fixed before the run | Chose (in 2020) | {f}-{d} CAGR | {f}-{d} Sharpe | {hf}-{l} CAGR | {hf}-{l} Sharpe | {hf}-{l} max DD | SPY {hf}-{l} CAGR / Sharpe | Beat SPY after? |\n|---|---|---|---|---|---|---|---|---|\n",
        f = h.first,
        d = DEV_LAST,
        hf = HOLD_FIRST,
        l = h.last
    );
    for c in &h.choices {
        let s = &h.scored[c.idx];
        let _ = writeln!(
            md,
            "| {} | {} ({}) | {} | {} | {} | {} | {} | {} / {} | {} |",
            c.rule,
            s.cfg.name,
            s.cfg.settings(),
            pct(s.dev.cagr),
            num(s.dev.sharpe),
            pct(s.hold.cagr),
            num(s.hold.sharpe),
            pct(s.hold.max_dd),
            pct(h.spy_hold.cagr),
            num(h.spy_hold.sharpe),
            beat_words(&s.hold, &h.spy_hold)
        );
    }
    for f in &h.frozen {
        let _ = writeln!(
            md,
            "| {} | {} rows (listed below) | in-sample | in-sample | {} | {} | {} | {} / {} | {} |",
            f.name,
            f.keys.len(),
            pct(f.hold.cagr),
            num(f.hold.sharpe),
            pct(f.hold.max_dd),
            pct(h.spy_hold.cagr),
            num(h.spy_hold.sharpe),
            beat_words(&f.hold, &h.spy_hold)
        );
    }
    md
}

pub(crate) fn beat_words(s: &PeriodStats, spy: &PeriodStats) -> &'static str {
    match (s.cagr > spy.cagr, s.sharpe > spy.sharpe) {
        (true, true) => "yes: CAGR and Sharpe",
        (true, false) => "CAGR yes, Sharpe no",
        (false, true) => "Sharpe yes, CAGR no",
        (false, false) => "no",
    }
}

/// How a rank correlation reads against what chance alone gives (`band`).
fn rank_words(r: Option<f64>, band: f64) -> &'static str {
    match r {
        None => "could not be compared",
        Some(x) if x >= band => "carried over",
        Some(x) if x > 0.0 => "carried over only weakly, within what chance gives,",
        Some(x) if x > -band => "did not carry over",
        _ => "reversed",
    }
}

/// The rank correlation chance alone exceeds 5% of the time (one-sided) with `n` items:
/// about 1.645 / sqrt(n - 1).
pub fn chance_rho(n: usize) -> f64 {
    1.645 / ((n.max(2) - 1) as f64).sqrt()
}

/// Each row's share of a track's profit over `years` (weight x return x equity before the
/// year), largest first: (row, contribution in units of starting capital).
pub fn profit_by_row(years: &[&ZYear]) -> Vec<(String, f64)> {
    let mut m: BTreeMap<String, f64> = BTreeMap::new();
    let mut eq = 1.0;
    for y in years {
        for p in &y.picks {
            *m.entry(p.key.clone()).or_default() += eq * p.weight * p.ret;
        }
        eq *= 1.0 + y.ret;
    }
    let mut v: Vec<(String, f64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// A row key with a long basket shortened: `xs_momentum on AAPL+MSFT+AMZN+... (50 names)`.
pub fn short_key(key: &str) -> String {
    match key.split_once(" on ") {
        Some((st, sy)) if sy.split('+').count() > 5 => {
            let v: Vec<&str> = sy.split('+').collect();
            format!("{st} on {}+... ({} names)", v[..3].join("+"), v.len())
        }
        _ => key.to_string(),
    }
}

fn hit_cell(h: &Hit) -> String {
    format!(
        "{:.0}% ({} of {}), chance {:.0}%, p {}",
        h.rate * 100.0,
        h.stay,
        h.top,
        h.chance * 100.0,
        pval(h.p)
    )
}

fn pval(p: f64) -> String {
    if p < 0.001 {
        "<0.001".into()
    } else {
        format!("{p:.3}")
    }
}

/// A persistent family: at least 10 top-fifth rows, hit rate at least 1.5x chance and p < 0.05.
pub fn persistent(h: &Hit) -> bool {
    h.top >= 10 && h.rate >= 1.5 * h.chance && h.p < 0.05
}

pub struct Study {
    pub holdout: Holdout,
    pub persist: Vec<PersistRun>,
    pub persist_strict: Vec<PersistRun>,
    pub fy: FamilyYears,
    pub wf: Vec<(Rule, Vec<WfYear>)>,
    pub coverage: Vec<Coverage>,
    pub lb_ci: Vec<(CiMethod, usize, f64, f64, usize, usize)>,
    pub method_ci: Vec<(String, Vec<(CiMethod, zoo::MethodLuck)>)>,
    pub robust: robust::Robust,
    pub caps: crate::caps::CapStudy,
}

fn wf_row(name: &str, ys: &[&WfYear], spy: &PeriodStats) -> String {
    let s = wf_stats(ys, false);
    format!(
        "| {} | {} | {} | {} | {} | {} |\n",
        name,
        pct(s.cagr),
        num(s.sharpe),
        pct(s.max_dd),
        ys.iter().filter(|y| y.ret > y.spy).count(),
        beat_words(&s, spy)
    )
}

#[allow(clippy::too_many_lines)]
pub fn study_md(st: &Study, command: &str, zoo_rows: usize) -> String {
    let h = &st.holdout;
    let mut md = String::from("# Honest studies on the lab's walk-forward folds\n\n");
    let _ = write!(
        md,
        "Generated by `{command}`. Do not edit by hand; rerun the command.\n\n\
         **Backtests do not guarantee live returns.** Everything here reads the yearly out-of-sample folds in `docs/lab/*_folds.csv` (real daily data, earlier lab runs); option rows (†) use synthetic Black-Scholes prices; the universes are today's tickers (survivor bias). Paper money only.\n\n"
    );

    // ---------- what to trust
    let pubs = h.published();
    let (rho_s, rho_c) = Holdout::rank_corr(&pubs);
    let nb: Vec<&Scored> = h.scored.iter().filter(|s| !s.cfg.baseline).collect();
    let (grho_s, grho_c) = Holdout::rank_corr(&nb);
    let picks_beat: Vec<(&Choice, bool, bool)> = h
        .choices
        .iter()
        .map(|c| {
            let s = &h.scored[c.idx];
            (
                c,
                s.hold.cagr > h.spy_hold.cagr,
                s.hold.sharpe > h.spy_hold.sharpe,
            )
        })
        .collect();
    let np_runs: Vec<&PersistRun> = st
        .persist
        .iter()
        .filter(|r| r.population == "no-put rows")
        .collect();
    let mut fam_persist: BTreeSet<String> = BTreeSet::new();
    for r in &np_runs {
        for (f, hh, _) in r.by_family() {
            if persistent(&hh) {
                fam_persist.insert(format!("{f} ({})", r.metric.label()));
            }
        }
    }
    let wf = |rule: Rule| -> Vec<&WfYear> {
        st.wf
            .iter()
            .find(|x| x.0 == rule)
            .map(|x| x.1.iter().collect())
            .unwrap_or_default()
    };
    let (pr, un) = (wf(Rule::PriorRegime), wf(Rule::Unconditional));
    let (prs, uns) = (wf_stats(&pr, false), wf_stats(&un, false));
    let prh: Vec<&WfYear> = pr
        .iter()
        .copied()
        .filter(|y| y.year >= HOLD_FIRST)
        .collect();
    let unh: Vec<&WfYear> = un
        .iter()
        .copied()
        .filter(|y| y.year >= HOLD_FIRST)
        .collect();
    let (prhs, unhs) = (wf_stats(&prh, false), wf_stats(&unh, false));

    md.push_str("## What to trust\n\n");
    let band = chance_rho(pubs.len());
    let gband = chance_rho(nb.len());
    let _ = writeln!(
        md,
        "- **The 2020 holdout.** The {} published blend methods' ranking on {}-{} {} to {}-{}: Spearman {} on Sharpe and {} on CAGR, where chance alone reaches about {:.2} with {} methods (over all {} grid settings: {} and {}, chance about {:.2}, though settings of one method are not independent). {}",
        pubs.len(),
        h.first,
        DEV_LAST,
        rank_words(rho_s, band),
        HOLD_FIRST,
        h.last,
        opt2(rho_s),
        opt2(rho_c),
        band,
        pubs.len(),
        nb.len(),
        opt2(grho_s),
        opt2(grho_c),
        gband,
        picks_beat
            .iter()
            .map(|(c, bc, bs)| format!(
                "{} chose {} ({}): {} vs SPY {} CAGR, Sharpe {} vs {}{}.",
                c.rule,
                h.scored[c.idx].cfg.name,
                h.scored[c.idx].cfg.settings(),
                pct(h.scored[c.idx].hold.cagr),
                pct(h.spy_hold.cagr),
                num(h.scored[c.idx].hold.sharpe),
                num(h.spy_hold.sharpe),
                match (bc, bs) {
                    (true, true) => ", beating SPY on both",
                    (true, false) => ", ahead on return only",
                    (false, true) => ", ahead on Sharpe only",
                    (false, false) => ", behind SPY on both",
                }
            ))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let beat_any = picks_beat.iter().filter(|x| x.1).count();
    let sharpe_beat = picks_beat.iter().filter(|x| x.2).count();
    let who = |b: bool| {
        let mut seen: Vec<usize> = Vec::new();
        for x in picks_beat.iter().filter(|x| x.1 == b) {
            if !seen.contains(&x.0.idx) {
                seen.push(x.0.idx);
            }
        }
        seen.iter()
            .map(|i| {
                let rules: Vec<&str> = h
                    .choices
                    .iter()
                    .filter(|c| c.idx == *i)
                    .map(|c| c.rule)
                    .collect();
                format!(
                    "{} ({}; chosen by: {}) made {} a year",
                    h.scored[*i].cfg.name,
                    h.scored[*i].cfg.settings(),
                    rules.join("; "),
                    pct(h.scored[*i].hold.cagr)
                )
            })
            .collect::<Vec<_>>()
            .join(" and ")
    };
    let so = if beat_any == 0 {
        "no method a researcher could have chosen in 2020 beat SPY's return afterwards; what survives is lower drawdown, not higher return.".to_string()
    } else if beat_any == picks_beat.len() {
        "every pre-declared 2020 choice beat SPY's return afterwards.".to_string()
    } else {
        format!(
            "which rule you used mattered more than the evidence behind it. After 2020, {}, beating SPY's {}; {}, behind it.",
            who(true),
            pct(h.spy_hold.cagr),
            who(false)
        )
    };
    let _ = writeln!(
        md,
        "- **So:** {so} {} The holdout has only {} full years plus {} to December 8, one bull market with one bear year (2022), so a method can win or lose it by luck; treat it as one more draw, not a verdict.",
        if sharpe_beat == 0 {
            "None of the 2020 choices beat SPY's Sharpe afterwards: the blends' Sharpe lead in the zoo's 2008-2026 table does not survive the holdout."
        } else {
            "Some 2020 choices also beat SPY's Sharpe afterwards."
        },
        h.scored[0].hold_years().iter().filter(|y| !y.partial).count(),
        h.last
    );
    let rank_of = |s: &Scored| s.cfg.kind.rank();
    let group = |r: Rank| -> Vec<&Scored> {
        pubs.iter()
            .copied()
            .filter(|s| !s.cfg.baseline && rank_of(s) == r)
            .collect()
    };
    let (sr, cr) = (group(Rank::TrailingSharpe), group(Rank::TrailingCagr));
    let range = |v: &[&Scored], f: &dyn Fn(&Scored) -> f64| -> String {
        let lo = v.iter().map(|s| f(s)).fold(f64::INFINITY, f64::min);
        let hi = v.iter().map(|s| f(s)).fold(f64::NEG_INFINITY, f64::max);
        format!("{} to {}", pct(lo), pct(hi))
    };
    let count = |v: &[&Scored], f: &dyn Fn(&Scored) -> bool| v.iter().filter(|s| f(s)).count();
    let base_best = pubs
        .iter()
        .filter(|s| s.cfg.baseline)
        .map(|s| s.hold.sharpe)
        .fold(f64::NEG_INFINITY, f64::max);
    let ranked_best = pubs
        .iter()
        .filter(|s| !s.cfg.baseline)
        .map(|s| s.hold.sharpe)
        .fold(f64::NEG_INFINITY, f64::max);
    let _ = writeln!(
        md,
        "- **Survives the holdout:** the Sharpe-ranked methods' small drawdowns ({} of {} kept a year-end drawdown below SPY's {} after 2020: {}), and the trailing-CAGR methods' high return ({} of {} beat SPY's {} a year: {}), though the return choice leans on a few of today's winners (below). **Does not survive:** the Sharpe-ranked methods' Sharpe lead ({} of {} beat SPY's Sharpe in {}-{}, {} of {} after 2020) and their return ({} a year after 2020); and the ranking of methods itself. {}",
        count(&sr, &|s| s.hold.max_dd < h.spy_hold.max_dd),
        sr.len(),
        pct(h.spy_hold.max_dd),
        range(&sr, &|s| s.hold.max_dd),
        count(&cr, &|s| s.hold.cagr > h.spy_hold.cagr),
        cr.len(),
        pct(h.spy_hold.cagr),
        range(&cr, &|s| s.hold.cagr),
        count(&sr, &|s| s.dev.sharpe > h.spy_dev.sharpe),
        sr.len(),
        h.first,
        DEV_LAST,
        count(&sr, &|s| s.hold.sharpe > h.spy_hold.sharpe),
        sr.len(),
        range(&sr, &|s| s.hold.cagr),
        if base_best >= ranked_best {
            format!("The unranked baseline (every eligible row, equal weight) had the best Sharpe of all after 2020 ({}), so ranking rows added nothing risk-adjusted out of sample.", num(base_best))
        } else {
            String::new()
        }
    );
    let tb = robust::trust_bullet(&st.robust, h);
    if !tb.is_empty() {
        md.push_str(&tb);
        md.push('\n');
    }
    let cb = crate::caps::trust_bullet(&st.caps, h);
    if !cb.is_empty() {
        md.push_str(&cb);
        md.push('\n');
    }
    let ov = |pop: &str, m: Metric| -> Option<Hit> {
        st.persist
            .iter()
            .find(|r| r.population == pop && r.metric == m)
            .map(PersistRun::overall)
    };
    let _ = writeln!(
        md,
        "- **Persistence.** A row in the top fifth of one five-year block stays there the next block: Sharpe {}, CAGR {} for all rows; no-put rows: Sharpe {}, CAGR {} (chance about 20%). {} No-put families that persist beyond chance (at least 10 top-fifth rows, 1.5x chance, p < 0.05): {}. Rows are not independent (same symbols, same years), so the p-values overstate the evidence.",
        ov("all rows", Metric::Sharpe).map_or("n/a".into(), |h| format!("{:.0}%", h.rate * 100.0)),
        ov("all rows", Metric::Cagr).map_or("n/a".into(), |h| format!("{:.0}%", h.rate * 100.0)),
        ov("no-put rows", Metric::Sharpe).map_or("n/a".into(), |h| format!("{:.0}%", h.rate * 100.0)),
        ov("no-put rows", Metric::Cagr).map_or("n/a".into(), |h| format!("{:.0}%", h.rate * 100.0)),
        match (ov("all rows", Metric::Sharpe), ov("no-put rows", Metric::Sharpe)) {
            (Some(_), Some(b)) if b.p >= 0.05 => "Without puts the row ranking carries no reliable information.",
            (Some(a), Some(b)) if a.rate > b.rate + 0.05 => "Ranking rows by their past carries information, but the put rows carry much of it.",
            _ => "Ranking rows by their past carries some information.",
        },
        if fam_persist.is_empty() {
            "none".to_string()
        } else {
            let both: Vec<String> = fam_persist
                .iter()
                .filter_map(|f| f.strip_suffix(" (Sharpe)"))
                .filter(|f| fam_persist.contains(&format!("{f} (CAGR)")))
                .map(str::to_string)
                .collect();
            format!(
                "{}{}",
                fam_persist.iter().cloned().collect::<Vec<_>>().join(", "),
                if both.is_empty() {
                    String::new()
                } else {
                    format!("; on both metrics only {}", both.join(", "))
                }
            )
        }
    );
    let al = wf(Rule::AllFamilies);
    let hs = wf(Rule::SameYearHindsight);
    let (als, hss) = (wf_stats(&al, false), wf_stats(&hs, false));
    let level = |a: f64, b: f64| {
        if a - b > 0.1 {
            "ahead of"
        } else if b - a > 0.1 {
            "behind"
        } else {
            "about level with"
        }
    };
    let _ = writeln!(
        md,
        "- **Regimes.** Holding the two families that did best after years like last year (SPY up, flat or down) was {} the same rule without the regime over {}-{} (Sharpe {} vs {}, CAGR {} vs {}) and {} it in {}-{} ({} vs {}, {} vs {}). {} Plain equal weight across all no-put families had a Sharpe of {} and a year-end drawdown of {} over the whole span. With {} down years in the data the regime averages rest on very few years: do not trade on it.",
        level(prs.sharpe, uns.sharpe),
        pr.first().map_or(0, |y| y.year),
        pr.last().map_or(0, |y| y.year),
        num(prs.sharpe),
        num(uns.sharpe),
        pct(prs.cagr),
        pct(uns.cagr),
        level(prhs.sharpe, unhs.sharpe),
        HOLD_FIRST,
        h.last,
        num(prhs.sharpe),
        num(unhs.sharpe),
        pct(prhs.cagr),
        pct(unhs.cagr),
        if hss.sharpe <= uns.sharpe + 0.1 {
            format!("A control that knows this year's regime in advance (hindsight) did no better ({} Sharpe), so knowing the regime does not by itself pick the winning family, and the prior-regime rule's holdout lead is more likely luck than a regime effect.", num(hss.sharpe))
        } else {
            format!("A control that knows this year's regime in advance did better ({} Sharpe), so regimes matter, but last year's regime is a weak guide to this year's.", num(hss.sharpe))
        },
        num(als.sharpe),
        pct(als.max_dd),
        st.fy.spy.values().filter(|s| !s.1 && classify(s.0) == Regime::Down).count(),
    );
    let bca = st.lb_ci.iter().find(|x| x.0 == CiMethod::Bca);
    let pctl = st.lb_ci.iter().find(|x| x.0 == CiMethod::Percentile);
    let cov = |n: usize, m: CiMethod| st.coverage.iter().find(|c| c.n == n && c.method == m);
    if let (Some(b), Some(p), Some(c10p), Some(c10b)) = (
        bca,
        pctl,
        cov(10, CiMethod::Percentile),
        cov(10, CiMethod::Bca),
    ) {
        let _ = writeln!(
            md,
            "- **Intervals.** The zoo now prints BCa intervals. On 10 simulated years with a known Sharpe, the 90% percentile interval covered the truth {:.0}% of the time (it sat wholly above it {:.0}%), BCa {:.0}% ({:.0}% above). On the leaderboard the mean Sharpe interval moved from {:.2} to {:.2} (percentile) to {:.2} to {:.2} (BCa); rows whose lower end is above zero: {} to {}. With 5 years every interval still undercovers or overcovers: read any 5-fold row as unknown.",
            c10p.cover * 100.0,
            c10p.above * 100.0,
            c10b.cover * 100.0,
            c10b.above * 100.0,
            p.2,
            p.3,
            b.2,
            b.3,
            p.4,
            b.4
        );
    }
    let _ = writeln!(
        md,
        "- **Deflated Sharpe in 2020.** Of the {} no-put blendable rows with at least {} full folds by 2020, {} passed the deflated Sharpe test on 2005-2020 folds alone: no single no-put row was distinguishable from luck before the holdout either.",
        h.dsr_rows, FROZEN_MIN_FOLDS, h.dsr_pass
    );
    // The watch list names the exported blends behind the 2020 choices.
    let exported = |s: &Scored| -> String {
        let (kind, id) = s.cfg.base.split_once(':').unwrap_or(("", ""));
        zoo::export_id(kind, id)
    };
    let cagr_pick = h.choices.get(1).map(|c| &h.scored[c.idx]);
    let sharpe_pick = h.choices.first().map(|c| &h.scored[c.idx]);
    let mut watch = Vec::new();
    if let Some(c) = cagr_pick {
        let pubm = h
            .scored
            .iter()
            .find(|s| s.cfg.published && s.cfg.base == c.cfg.base);
        watch.push(format!(
            "`{}` (trailing-CAGR ranking, the return choice): expect returns near its holdout ({} a year{}) with year-end drawdowns of {} or more and a Sharpe below SPY's; its lead depends on a few of today's winners staying in the pool",
            exported(c),
            pct(c.hold.cagr),
            pubm.map_or(String::new(), |p| format!("; {} at the exported settings", pct(p.hold.cagr))),
            pct(c.hold.max_dd)
        ));
    }
    if let Some(s) = sharpe_pick {
        watch.push(format!(
            "`{}` and the other Sharpe-ranked blends: expect about half of SPY's return in a bull market ({} a year in the holdout) with a small drawdown; judge them in the next down year, not on return",
            exported(s),
            pct(s.hold.cagr)
        ));
    }
    if !fam_persist.is_empty() {
        watch.push(format!(
            "each January, whether last block's top rows in {} are still in the top fifth",
            fam_persist.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    watch.push("the share of profit from † option rows, whose prices are modelled".into());
    let _ = writeln!(
        md,
        "- **What the forward paper track should watch:** {}.\n",
        watch
            .iter()
            .enumerate()
            .map(|(i, w)| format!("({}) {w}", i + 1))
            .collect::<Vec<_>>()
            .join("; ")
    );

    // ---------- headline
    let _ = write!(
        md,
        "## Headline: the 2020 holdout\n\nEvery blend method was scored on {f}-{d} only, the method, its settings and its rows were chosen by rules fixed before the run, and then all were scored on {hf}-{l} ({hf}-{y5} full years plus {l} to the data's end), which no choice read. Sharpe is the mean of full calendar years over their standard deviation (no cash yield subtracted); CAGR includes the partial last year. Ranks are by Sharpe among the {n} published methods (1 = best).\n\n",
        f = h.first,
        d = DEV_LAST,
        hf = HOLD_FIRST,
        l = h.last,
        y5 = h.last - 1,
        n = pubs.len()
    );
    let capped_pubs: Vec<&Scored> = st
        .caps
        .h
        .scored
        .iter()
        .filter(|s| s.cfg.published)
        .collect();
    md.push_str(&holdout_table(h, &capped_pubs));
    let _ = writeln!(
        md,
        "\nRank correlation (Spearman) between the {f}-{d} and {hf}-{l} rankings of these {n} methods: Sharpe {a}, CAGR {b} (chance alone exceeds about {band:.2} one time in twenty with {n} methods). Over all {g} grid settings (not counting the two baselines): Sharpe {c}, CAGR {e} (chance about {gband:.2}, but the settings of one method move together, so the real bar is higher).\n",
        f = h.first,
        d = DEV_LAST,
        hf = HOLD_FIRST,
        l = h.last,
        n = pubs.len(),
        a = opt2(rho_s),
        b = opt2(rho_c),
        g = nb.len(),
        c = opt2(grho_s),
        e = opt2(grho_c),
        band = band,
        gband = gband
    );
    md.push_str("What a researcher in January 2021 would have chosen, by rules fixed before this run, and what happened next:\n\n");
    md.push_str(&choice_table(h));
    md.push('\n');
    let best = &h.choices.first().map(|c| &h.scored[c.idx]);
    if let Some(b) = best {
        let _ = writeln!(
            md,
            "**Verdict in plain words.** The method with the best 2008-2020 Sharpe was {} ({}). After 2020 it {} SPY on return ({} a year vs {}) and {} on Sharpe ({} vs {}). The 2008-2020 ranking of methods {} to the years after. The zoo's 2008-2026 table mixes the years the methods were designed on with the years after; read the right-hand columns above as the honest estimate.\n",
            b.cfg.name,
            b.cfg.settings(),
            if b.hold.cagr > h.spy_hold.cagr { "beat" } else { "trailed" },
            pct(b.hold.cagr),
            pct(h.spy_hold.cagr),
            if b.hold.sharpe > h.spy_hold.sharpe { "beat it" } else { "trailed it" },
            num(b.hold.sharpe),
            num(h.spy_hold.sharpe),
            rank_words(rho_s, band),
        );
    }
    if let Some(c) = h.choices.get(1).map(|c| &h.scored[c.idx]) {
        let hy = c.hold_years();
        let rows = profit_by_row(&hy);
        let total: f64 = rows.iter().map(|x| x.1).sum();
        if total > 0.0 && rows.len() >= 3 {
            let top3: f64 = rows.iter().take(3).map(|x| x.1).sum();
            let _ = writeln!(
                md,
                "The return choice ({}, {}) held {} different rows over {}-{}; {:.0}% of its profit before costs came from three of them: {}. These are today's winners, in the universe because they survived and grew (survivor bias), so its holdout return is flattered.\n",
                c.cfg.name,
                c.cfg.settings(),
                rows.len(),
                HOLD_FIRST,
                h.last,
                top3 / total * 100.0,
                rows.iter()
                    .take(3)
                    .map(|x| short_key(&x.0))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    for f in &h.frozen {
        let _ = writeln!(
            md,
            "- {}: {}.",
            f.name,
            f.keys
                .iter()
                .map(|k| short_key(k))
                .collect::<Vec<_>>()
                .join("; ")
        );
        let rows = profit_by_row(&f.years.iter().collect::<Vec<_>>());
        let total: f64 = rows.iter().map(|x| x.1).sum();
        if total > 0.0 && rows.len() >= 3 {
            let top3: f64 = rows.iter().take(3).map(|x| x.1).sum();
            let _ = writeln!(
                md,
                "  {:.0}% of its {}-{} profit came from {}.",
                top3 / total * 100.0,
                HOLD_FIRST,
                h.last,
                rows.iter()
                    .take(3)
                    .map(|x| short_key(&x.0))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    let _ = writeln!(
        md,
        "\nEvery config's numbers: `holdout_configs.csv`; year by year: `holdout_years.csv`; chart: ![holdout](holdout.svg)\n"
    );

    md.push_str(&robust::robust_md(&st.robust, h));
    md.push_str(&crate::caps::caps_md(&st.caps, h, &st.robust));

    // ---------- 2. persistence
    md.push_str("## Persistence: does a top-fifth five-year block predict the next?\n\n");
    let _ = writeln!(
        md,
        "Blocks: {}. A row is scored in a block when it has all five calendar years there (mid-year folds spread onto calendar years, as in the zoo's sensitivity check; {} rows in all). Sharpe = mean/stdev of the five years with the stdev floored at 5% (the zoo's ranking score); CAGR = compound growth per year. Quintiles are taken among the rows present in both blocks of a pair; the three pairs are pooled. Chance is the share of all rows that land in the top fifth (about 20%). The p-value is one-sided binomial and treats rows as independent, which they are not (same symbols, same years), so it overstates the evidence.\n",
        BLOCKS
            .iter()
            .map(|b| format!("{}-{}", b.0, b.1))
            .collect::<Vec<_>>()
            .join(", "),
        zoo::thousands(zoo_rows)
    );
    md.push_str("| Population | Metric | Top fifth stays top fifth (all rows, interpolated) | Same, calendar-aligned rows only | Bottom fifth jumps to top fifth | Spearman per block pair (rows) |\n|---|---|---|---|---|---|\n");
    for r in &st.persist {
        let strict = st
            .persist_strict
            .iter()
            .find(|x| x.population == r.population && x.metric == r.metric)
            .map_or("n/a".into(), |x| hit_cell(&x.overall()));
        let bottom = r.moves.iter().filter(|m| m.from == 4).count();
        let jump = r.moves.iter().filter(|m| m.from == 4 && m.to == 0).count();
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {:.0}% ({jump} of {bottom}) | {} |",
            r.population,
            r.metric.label(),
            hit_cell(&r.overall()),
            strict,
            jump as f64 / bottom.max(1) as f64 * 100.0,
            r.corr
                .iter()
                .enumerate()
                .map(|(i, (n, c))| format!(
                    "{}->{}: {} ({n})",
                    BLOCKS[i].0,
                    BLOCKS[i + 1].0,
                    opt2(*c)
                ))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }
    for r in st.persist.iter().filter(|r| r.population == "no-put rows") {
        let t = transition_table(&r.moves);
        let _ = write!(
            md,
            "\nTransitions, no-put rows, {} (rows: quintile in the earlier block, 1 = top; columns: quintile in the next block):\n\n| From \\ to | 1 | 2 | 3 | 4 | 5 |\n|---|---|---|---|---|---|\n",
            r.metric.label()
        );
        for (i, row) in t.iter().enumerate() {
            let tot: usize = row.iter().sum();
            let _ = writeln!(
                md,
                "| {} | {} |",
                i + 1,
                row.iter()
                    .map(|c| format!("{c} ({:.0}%)", *c as f64 / tot.max(1) as f64 * 100.0))
                    .collect::<Vec<_>>()
                    .join(" | ")
            );
        }
    }
    md.push_str("\nBy strategy family (top-fifth hit rate within the family; quintiles over the whole population; † option rows, synthetic prices):\n\n| Population | Family | Row moves | Sharpe: stays top fifth | CAGR: stays top fifth |\n|---|---|---|---|---|\n");
    for pop in ["no-put rows", "all rows"] {
        let rs: Vec<&PersistRun> = st.persist.iter().filter(|r| r.population == pop).collect();
        let (Some(sr), Some(cr)) = (
            rs.iter().find(|r| r.metric == Metric::Sharpe),
            rs.iter().find(|r| r.metric == Metric::Cagr),
        ) else {
            continue;
        };
        let cf: HashMap<&str, Hit> = cr.by_family().into_iter().map(|x| (x.0, x.1)).collect();
        for (f, hs, n) in sr.by_family() {
            let c = cf.get(f);
            let _ = writeln!(
                md,
                "| {pop} | {f} | {n} | {}{} | {}{} |",
                hit_cell(&hs),
                if persistent(&hs) {
                    " **persistent**"
                } else {
                    ""
                },
                c.map_or("n/a".into(), hit_cell),
                if c.is_some_and(persistent) {
                    " **persistent**"
                } else {
                    ""
                },
            );
        }
    }
    md.push_str("\nAll counts in `persistence.csv` and `persistence_family.csv`.\n\n");

    // ---------- 3. regimes
    md.push_str("## Regimes: which no-put families do best in up, flat and down years?\n\n");
    let _ = writeln!(
        md,
        "SPY's calendar year is **up** above +{:.0}%, **down** below 0 and **flat** in between. A family's yearly return is the equal-weight mean of its rows in the zoo's default blend pool (no puts, runnable as an app sleeve, no speculative names; a family needs {} rows in a year). The 2026 partial year is left out of the averages.\n",
        UP_ABOVE * 100.0,
        FAMILY_MIN_ROWS
    );
    let regs = [Regime::Up, Regime::Flat, Regime::Down];
    let years_in = |r: Regime| -> Vec<i64> {
        st.fy
            .spy
            .iter()
            .filter(|(_, s)| !s.1 && classify(s.0) == r)
            .map(|(y, _)| *y)
            .collect()
    };
    md.push_str("| Regime | Years | SPY mean |\n|---|---|---|\n");
    for r in regs {
        let ys = years_in(r);
        let m = ys.iter().map(|y| st.fy.spy[y].0).sum::<f64>() / ys.len().max(1) as f64;
        let _ = writeln!(
            md,
            "| {} | {} ({}) | {} |",
            r.label(),
            ys.iter().map(i64::to_string).collect::<Vec<_>>().join(", "),
            ys.len(),
            pct(m)
        );
    }
    for (title, prior) in [
        (
            "Mean yearly return by this year's regime (descriptive: you only know it afterwards)",
            false,
        ),
        (
            "Mean yearly return by the prior year's regime (known when the year starts)",
            true,
        ),
    ] {
        let _ = write!(
            md,
            "\n{title}:\n\n| Family | Up | Flat | Down |\n|---|---|---|---|\n"
        );
        let spy_row: Vec<String> = regs
            .iter()
            .map(|r| {
                let v: Vec<f64> = st
                    .fy
                    .spy
                    .iter()
                    .filter(|(y, s)| {
                        !s.1 && if prior {
                            st.fy.regime(**y - 1) == Some(*r)
                        } else {
                            classify(s.0) == *r
                        }
                    })
                    .map(|(_, s)| s.0)
                    .collect();
                format!(
                    "{} ({})",
                    pct(v.iter().sum::<f64>() / v.len().max(1) as f64),
                    v.len()
                )
            })
            .collect();
        let _ = writeln!(md, "| SPY | {} |", spy_row.join(" | "));
        for f in st.fy.fam.keys() {
            let cells: Vec<String> = regs
                .iter()
                .map(|r| {
                    let (m, n) = st.fy.mean_where(f, |t| {
                        if prior {
                            st.fy.regime(t - 1) == Some(*r)
                        } else {
                            st.fy.regime(t) == Some(*r)
                        }
                    });
                    if n == 0 {
                        "–".into()
                    } else {
                        format!("{} ({n})", pct(m))
                    }
                })
                .collect();
            let _ = writeln!(md, "| {f} | {} |", cells.join(" | "));
        }
    }
    let first_wf = pr.first().map_or(0, |y| y.year);
    let _ = write!(
        md,
        "\nWalk-forward test, {first_wf}-{l}: each January a rule holds {k} families in equal weight, scored only on past years (a family needs {mp} past years; the regime rule needs {mm} past years that followed the same regime, else it falls back to all past years); {bps} bps per unit of family weight moved.\n\n| Rule | CAGR | Sharpe | Max DD (year-end) | Years ahead of SPY | Beat SPY? |\n|---|---|---|---|---|---|\n",
        l = h.last,
        k = REGIME_K,
        mp = REGIME_MIN_PAST,
        mm = REGIME_MIN_MATCH,
        bps = 10
    );
    let spy_wf = wf_stats(&pr, true);
    for (rule, ys) in &st.wf {
        let v: Vec<&WfYear> = ys.iter().collect();
        md.push_str(&wf_row(rule.label(), &v, &spy_wf));
    }
    let _ = writeln!(
        md,
        "| SPY buy-and-hold | {} | {} | {} | | |",
        pct(spy_wf.cagr),
        num(spy_wf.sharpe),
        pct(spy_wf.max_dd)
    );
    let _ = write!(
        md,
        "\nThe same rules, holdout years only ({HOLD_FIRST}-{l}):\n\n| Rule | CAGR | Sharpe | Max DD (year-end) | Years ahead of SPY | Beat SPY? |\n|---|---|---|---|---|---|\n",
        l = h.last
    );
    let spy_h = wf_stats(&prh, true);
    for (rule, ys) in &st.wf {
        let v: Vec<&WfYear> = ys.iter().filter(|y| y.year >= HOLD_FIRST).collect();
        md.push_str(&wf_row(rule.label(), &v, &spy_h));
    }
    let _ = writeln!(
        md,
        "| SPY buy-and-hold | {} | {} | {} | | |",
        pct(spy_h.cagr),
        num(spy_h.sharpe),
        pct(spy_h.max_dd)
    );
    let agree = pr
        .iter()
        .zip(&un)
        .filter(|(a, b)| {
            let (x, y): (BTreeSet<_>, BTreeSet<_>) =
                (a.picks.iter().collect(), b.picks.iter().collect());
            x == y
        })
        .count();
    let _ = writeln!(
        md,
        "\nThe regime rule and the unconditional rule held the same families in {agree} of {} years. Year by year in `regime_years.csv` and `regime_wf.csv`; chart: ![regime](regime.svg)\n",
        pr.len()
    );

    // ---------- 4. intervals
    md.push_str("## Intervals: fixing the bootstrap's lean\n\n");
    md.push_str("The zoo's first leaderboard used the plain percentile bootstrap, which leans high on Sharpe with 5 to 22 yearly points. It now uses BCa (`bm-lab zoo --ci bca`, the default; `--ci percentile` and `--ci jackknife` give the others). Check on simulated years: yearly returns drawn from a normal with mean ");
    let _ = write!(
        md,
        "{} and standard deviation {} (true Sharpe {:.2}), {} samples per length, {} bootstrap draws each, 90% intervals:\n\n| Years | Interval | Covers the true Sharpe | Wholly above it | Wholly below it | Mean lower end | Mean upper end |\n|---|---|---|---|---|---|---|\n",
        pct(SIM_MEAN),
        pct(SIM_SD),
        SIM_MEAN / SIM_SD,
        SIM_TRIALS,
        SIM_DRAWS
    );
    for c in &st.coverage {
        let _ = writeln!(
            md,
            "| {} | {} | {:.0}% | {:.0}% | {:.0}% | {:.2} | {:.2} |",
            c.n,
            c.method.label(),
            c.cover * 100.0,
            c.above * 100.0,
            c.below * 100.0,
            c.lo,
            c.hi
        );
    }
    md.push_str("\nOn the zoo's leaderboard (rows with at least five full folds):\n\n| Interval | Rows | Mean Sharpe lower end | Mean upper end | Rows with lower end above 0 | Rows whose interval misses their own Sharpe |\n|---|---|---|---|---|---|\n");
    for (m, n, lo, hi, pos, miss) in &st.lb_ci {
        let _ = writeln!(
            md,
            "| {} | {n} | {lo:.2} | {hi:.2} | {pos} | {miss} |",
            m.label()
        );
    }
    md.push_str("\nBlend methods (full years resampled with SPY's, Sharpe interval):\n\n| Method | Percentile | BCa | Jackknife |\n|---|---|---|---|\n");
    for (name, v) in &st.method_ci {
        let cell = |m: CiMethod| {
            v.iter().find(|x| x.0 == m).map_or("n/a".into(), |x| {
                format!("{:.2} to {:.2}", x.1.sharpe.lo, x.1.sharpe.hi)
            })
        };
        let _ = writeln!(
            md,
            "| {name} | {} | {} | {} |",
            cell(CiMethod::Percentile),
            cell(CiMethod::Bca),
            cell(CiMethod::Jackknife)
        );
    }
    md.push_str("\nPer-row intervals under all three methods: `intervals.csv`.\n\n");

    // ---------- settings and caveats
    md.push_str("## Settings fixed before the first run\n\n");
    let _ = writeln!(
        md,
        "- Holdout: development years are those whose folds ended by the first trading day of {HOLD_FIRST} (calendar years to {DEV_LAST}; the 2020 folds end on 2021-01-04, where the 2021 folds start, so they hold no {HOLD_FIRST} return). Scoring starts in the first year every published method can pick ({}). Grid: each published method's row count times {:?} (at least 2) and lookbacks {:?} folds: {} settings, plus the two every-row baselines as published. Choices: best development Sharpe; best development CAGR; best development CAGR among settings with a development Sharpe at least SPY's. Frozen rows: the zoo's default pool (no puts, runnable, no speculative names), at least {} full folds to 2020, ranked by all of them, top {} with at most 2 per symbol and 3 per strategy, held equal weight from {HOLD_FIRST}.",
        h.first,
        TOP_MULTS,
        LOOKBACKS,
        nb.len(),
        FROZEN_MIN_FOLDS,
        FROZEN_TOP
    );
    let _ = writeln!(
        md,
        "- Persistence: blocks {}; populations all rows and no-put rows; metrics Sharpe (stdev floored at 5%) and CAGR; quintiles within the rows present in both blocks; a family counts as persistent with at least 10 top-fifth rows, a hit rate at least 1.5x chance and p < 0.05.",
        BLOCKS
            .iter()
            .map(|b| format!("{}-{}", b.0, b.1))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let _ = writeln!(
        md,
        "- Regimes: up above +{:.0}%, down below 0; families by design (trend, momentum, mean reversion, seasonal, risk-managed, allocation, calls†; puts excluded); {} families held, {} past years needed, {} same-regime years needed; scored from {first_wf}.",
        UP_ABOVE * 100.0,
        REGIME_K,
        REGIME_MIN_PAST,
        REGIME_MIN_MATCH
    );
    let _ = writeln!(
        md,
        "- Concentration caps: {}; each cap set applied to every ranked holdout config (no baselines); a capped method holds at least {} rows and walks its own ranked list past rows that break a cap; money over a cap after weighting goes to rows with room, else cash; sectors from the explicit map in `caps.rs`; leave-out cuts no MU, no MU and NVDA, the uncapped config's own top three, no semiconductors.",
        crate::caps::CAP_SETS
            .iter()
            .map(|c| format!("{} = {}", c.id, c.label()))
            .collect::<Vec<_>>()
            .join("; "),
        crate::caps::CAP_SETS[0].min_rows()
    );
    let _ = writeln!(
        md,
        "- Intervals: 90%, {} bootstrap draws per row (the zoo's fixed seeds); simulation with seed {SIM_SEED:#x}.",
        zoo::BOOT_DRAWS
    );
    md.push_str("\n## Caveats\n\n");
    md.push_str("- The strategy catalog, the lab's grids and the zoo's methods were all built with every year in view; the holdout removes the last of these choices (which method, which settings, which rows), not the first ones. The holdout is still the most honest number here.\n");
    md.push_str("- Six holdout years (the last partial) are one market path: a strong bull market with one bear year. A Sharpe from five yearly points has a standard error of roughly 0.5.\n");
    md.push_str("- Survivorship: the universes are today's tickers. Rows exist only while the symbol traded.\n");
    md.push_str("- Option rows (†) use synthetic prices; put strategies are excluded from every blend, family rule and frozen portfolio.\n");
    md.push_str(
        "- Yearly points: drawdowns are year-end and understate drawdowns inside a year.\n",
    );
    md
}

// ------------------------------------------------------------------ csv and charts

pub fn holdout_configs_csv(h: &Holdout) -> String {
    let mut s = String::from("id,base,published,baseline,top,lookback,dev_cagr,dev_sharpe,dev_max_dd,hold_cagr,hold_sharpe,hold_max_dd,hold_total,beat_spy_cagr,beat_spy_sharpe,chosen_by\n");
    for (i, x) in h.scored.iter().enumerate() {
        let chosen: Vec<&str> = h
            .choices
            .iter()
            .filter(|c| c.idx == i)
            .map(|c| c.rule)
            .collect();
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{:.4},{:.3},{:.4},{:.4},{:.3},{:.4},{:.4},{},{},{}",
            x.cfg.id,
            x.cfg.base,
            x.cfg.published,
            x.cfg.baseline,
            if x.cfg.baseline { 0 } else { x.cfg.top },
            x.cfg.lookback,
            x.dev.cagr,
            x.dev.sharpe,
            x.dev.max_dd,
            x.hold.cagr,
            x.hold.sharpe,
            x.hold.max_dd,
            x.hold.total,
            x.hold.cagr > h.spy_hold.cagr,
            x.hold.sharpe > h.spy_hold.sharpe,
            chosen.join(" / ").replace(',', ";")
        );
    }
    s
}

pub fn holdout_years_csv(h: &Holdout) -> String {
    let pubs = h.published();
    let mut s = String::from("year,partial,spy");
    for p in &pubs {
        let _ = write!(s, ",{}", p.cfg.id);
    }
    for (k, _) in h.choices.iter().enumerate() {
        let _ = write!(s, ",choice{}", k + 1);
    }
    for (k, _) in h.frozen.iter().enumerate() {
        let _ = write!(s, ",frozen{}", k + 1);
    }
    s.push('\n');
    for (k, y) in h.scored[0].years.iter().enumerate() {
        let _ = write!(s, "{},{},{:.4}", y.year, y.partial, y.spy);
        for p in &pubs {
            let _ = write!(s, ",{:.4}", p.years[k].ret);
        }
        for c in &h.choices {
            let _ = write!(s, ",{:.4}", h.scored[c.idx].years[k].ret);
        }
        for f in &h.frozen {
            match f.years.iter().find(|x| x.year == y.year) {
                Some(x) => {
                    let _ = write!(s, ",{:.4}", x.ret);
                }
                None => s.push(','),
            }
        }
        s.push('\n');
    }
    s
}

pub fn persistence_csv(runs: &[&PersistRun]) -> String {
    let mut s = String::from("pool,population,metric,pair,from_quintile,to_quintile,rows\n");
    for r in runs {
        for p in 0..BLOCKS.len() - 1 {
            let ms: Vec<Move> = r.moves.iter().filter(|m| m.pair == p).cloned().collect();
            let t = transition_table(&ms);
            for (i, row) in t.iter().enumerate() {
                for (j, c) in row.iter().enumerate() {
                    let _ = writeln!(
                        s,
                        "{},{},{},{}-{},{},{},{}",
                        r.pool,
                        r.population,
                        r.metric.label(),
                        BLOCKS[p].0,
                        BLOCKS[p + 1].0,
                        i + 1,
                        j + 1,
                        c
                    );
                }
            }
        }
    }
    s
}

pub fn persistence_family_csv(runs: &[&PersistRun]) -> String {
    let mut s = String::from(
        "pool,population,metric,family,row_moves,top_fifth,stayed,hit_rate,chance,p_value\n",
    );
    for r in runs {
        for (f, h, n) in r.by_family() {
            let _ = writeln!(
                s,
                "{},{},{},{},{},{},{},{:.4},{:.4},{:.5}",
                r.pool,
                r.population,
                r.metric.label(),
                f.replace('†', ""),
                n,
                h.top,
                h.stay,
                h.rate,
                h.chance,
                h.p
            );
        }
    }
    s
}

pub fn regime_years_csv(fy: &FamilyYears) -> String {
    let mut s = String::from("year,partial,spy,regime,prior_regime");
    for f in fy.fam.keys() {
        let _ = write!(s, ",{}", f.replace('†', "").replace(' ', "_"));
    }
    s.push('\n');
    for (y, (spy, partial, _)) in &fy.spy {
        let _ = write!(
            s,
            "{y},{partial},{spy:.4},{},{}",
            classify(*spy).label(),
            fy.regime(y - 1).map_or("", Regime::label)
        );
        for m in fy.fam.values() {
            match m.get(y) {
                Some((r, _)) => {
                    let _ = write!(s, ",{r:.4}");
                }
                None => s.push(','),
            }
        }
        s.push('\n');
    }
    s
}

pub fn regime_wf_csv(wf: &[(Rule, Vec<WfYear>)]) -> String {
    let mut s = String::from("rule,year,partial,prior_regime,families,return,spy\n");
    for (rule, ys) in wf {
        for y in ys {
            let _ = writeln!(
                s,
                "{},{},{},{},{},{:.4},{:.4}",
                rule.id(),
                y.year,
                y.partial,
                y.prior.map_or("", Regime::label),
                y.picks
                    .iter()
                    .map(|f| f.replace('†', ""))
                    .collect::<Vec<_>>()
                    .join("+"),
                y.ret,
                y.spy
            );
        }
    }
    s
}

pub fn intervals_csv(z: &Zoo) -> String {
    let lbs: Vec<Vec<zoo::Entry>> = [CiMethod::Percentile, CiMethod::Bca, CiMethod::Jackknife]
        .iter()
        .map(|m| zoo::leaderboard_with(z, *m))
        .collect();
    let mut s = String::from("strategy,symbols,puts,full_folds,sharpe,pct_lo,pct_hi,bca_lo,bca_hi,jack_lo,jack_hi,cagr,cagr_pct_lo,cagr_pct_hi,cagr_bca_lo,cagr_bca_hi,cagr_jack_lo,cagr_jack_hi\n");
    let idx: Vec<HashMap<&str, &zoo::Entry>> = lbs
        .iter()
        .map(|lb| lb.iter().map(|e| (e.key.as_str(), e)).collect())
        .collect();
    for e in lbs[0].iter().filter(|e| e.luck.sharpe.is_some()) {
        let g = |k: usize| idx[k].get(e.key.as_str()).map(|x| x.luck);
        let f = |x: Option<zoo::Interval>| {
            x.map_or_else(|| ",".to_string(), |i| format!("{:.3},{:.3}", i.lo, i.hi))
        };
        let _ = writeln!(
            s,
            "{},{},{},{},{:.3},{},{},{},{:.4},{},{},{}",
            e.strategy,
            e.symbols,
            e.puts,
            e.full_folds,
            e.stats.sharpe,
            f(g(0).and_then(|l| l.sharpe)),
            f(g(1).and_then(|l| l.sharpe)),
            f(g(2).and_then(|l| l.sharpe)),
            e.stats.cagr,
            f(g(0).and_then(|l| l.cagr)),
            f(g(1).and_then(|l| l.cagr)),
            f(g(2).and_then(|l| l.cagr)),
        );
    }
    s
}

fn curve(rets: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut v = vec![1.0];
    for r in rets {
        let e = v[v.len() - 1] * (1.0 + r);
        v.push(e);
    }
    v
}

pub fn holdout_chart(h: &Holdout) -> String {
    let hy = h.scored[0].hold_years();
    let mut labels = vec![HOLD_FIRST.to_string()];
    labels.extend(hy.iter().map(|y| {
        if y.partial {
            y.end.clone()
        } else {
            (y.year + 1).to_string()
        }
    }));
    let mut lines: Vec<Line> = h
        .choices
        .iter()
        .map(|c| {
            let s = &h.scored[c.idx];
            Line {
                name: format!("{} {}", s.cfg.base, s.cfg.settings().replace(", ", " ")),
                values: curve(s.hold_years().iter().map(|y| y.ret)),
            }
        })
        .collect();
    for f in &h.frozen {
        lines.push(Line {
            name: f.name.replace("Frozen 10 rows, best ", "frozen rows "),
            values: curve(f.years.iter().map(|y| y.ret)),
        });
    }
    lines.push(Line {
        name: "SPY buy-and-hold".into(),
        values: curve(hy.iter().map(|y| y.spy)),
    });
    svg_chart(
        &format!(
            "Holdout {HOLD_FIRST}-{}: methods chosen on {}-{DEV_LAST} vs SPY",
            h.last, h.first
        ),
        &labels,
        &lines,
    )
}

pub fn regime_chart(wf: &[(Rule, Vec<WfYear>)]) -> String {
    let Some((_, first)) = wf.first() else {
        return String::new();
    };
    let mut labels = vec![first.first().map_or(String::new(), |y| y.year.to_string())];
    labels.extend(first.iter().map(|y| {
        if y.partial {
            format!("{} (part)", y.year)
        } else {
            (y.year + 1).to_string()
        }
    }));
    let mut lines: Vec<Line> = wf
        .iter()
        .map(|(r, ys)| Line {
            name: r.id().replace('_', " "),
            values: curve(ys.iter().map(|y| y.ret)),
        })
        .collect();
    lines.push(Line {
        name: "SPY buy-and-hold".into(),
        values: curve(first.iter().map(|y| y.spy)),
    });
    svg_chart(
        "Family rules by SPY regime, walk-forward, vs SPY",
        &labels,
        &lines,
    )
}

// ------------------------------------------------------------------ command

const USAGE: &str =
    "usage: bm-lab study [--lab docs/lab] [--out docs/lab/study] [--cost-bps 10] [--quick]";

/// Run every study on loaded data.
pub fn run_all(
    z: &Zoo,
    proof_recs: &[FoldRec],
    cost: f64,
    sim_trials: usize,
) -> Result<Study, String> {
    let (strict, _, _) = zoo::calendar_recs(z, false);
    let (all, _, _) = zoo::calendar_recs(z, true);
    let inp = Inputs::new(&strict, proof_recs);
    let holdout = holdout(&inp, cost)?;
    let draws = if sim_trials < SIM_TRIALS {
        robust::LUCK_DRAWS / 10
    } else {
        robust::LUCK_DRAWS
    };
    let robust = robust::run(&inp, &holdout, cost, draws);
    let caps = crate::caps::run(&inp, &holdout, &robust, cost);
    let persist = persistence(&all, "all rows, interpolated");
    let persist_strict = persistence(&strict, "calendar-aligned rows");
    let fy = family_years(&strict);
    let wf: Vec<(Rule, Vec<WfYear>)> = [
        Rule::PriorRegime,
        Rule::Unconditional,
        Rule::AllFamilies,
        Rule::SameYearHindsight,
    ]
    .into_iter()
    .map(|r| (r, regime_wf(&fy, r, holdout.first, cost)))
    .collect();
    let coverage: Vec<Coverage> = SIM_LENGTHS
        .iter()
        .flat_map(|n| coverage(*n, sim_trials, SIM_DRAWS, SIM_SEED))
        .collect();
    let lb_ci = leaderboard_ci(z);
    let zres = zoo::run(&strict, &zoo::methods(), cost, false)?;
    let method_ci = zres
        .iter()
        .map(|r| {
            (
                r.name.clone(),
                [CiMethod::Percentile, CiMethod::Bca, CiMethod::Jackknife]
                    .into_iter()
                    .filter_map(|m| {
                        zoo::method_luck_with(r, zoo::BOOT_DRAWS, zoo::seed_of(&r.id), m)
                            .map(|l| (m, l))
                    })
                    .collect(),
            )
        })
        .collect();
    Ok(Study {
        holdout,
        persist,
        persist_strict,
        fy,
        wf,
        coverage,
        lb_ci,
        method_ci,
        robust,
        caps,
    })
}

/// `bm-lab study`.
pub fn main(args: &[String]) -> Result<(), String> {
    let mut lab = PathBuf::from("docs/lab");
    let mut out = PathBuf::from("docs/lab/study");
    let mut cost = 10.0;
    let mut trials = SIM_TRIALS;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--lab" => lab = PathBuf::from(val()?),
            "--out" => out = PathBuf::from(val()?),
            "--cost-bps" => {
                cost = val()?
                    .parse()
                    .ok()
                    .filter(|x: &f64| x.is_finite() && *x >= 0.0)
                    .ok_or("bad --cost-bps")?
            }
            "--quick" => trials = 50,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            x => return Err(format!("unknown argument '{x}'\n{USAGE}")),
        }
    }
    let z = zoo::load(&lab)?;
    let proof = foldblend::load_dir(&lab)?;
    let st = run_all(&z, &proof.recs, cost, trials)?;
    let rows = zoo::by_row(&z.folds).len();
    let mut command = String::from("bm-lab study");
    for a in args {
        command.push(' ');
        command.push_str(a);
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let w = |name: &str, text: &str| crate::cli::write(&out.join(name), text);
    w("study.md", &study_md(&st, &command, rows))?;
    w("holdout_configs.csv", &holdout_configs_csv(&st.holdout))?;
    w("holdout_years.csv", &holdout_years_csv(&st.holdout))?;
    let runs: Vec<&PersistRun> = st.persist.iter().chain(&st.persist_strict).collect();
    w("persistence.csv", &persistence_csv(&runs))?;
    w("persistence_family.csv", &persistence_family_csv(&runs))?;
    w("regime_years.csv", &regime_years_csv(&st.fy))?;
    w("regime_wf.csv", &regime_wf_csv(&st.wf))?;
    w("intervals.csv", &intervals_csv(&z))?;
    w("holdout.svg", &holdout_chart(&st.holdout))?;
    w("regime.svg", &regime_chart(&st.wf))?;
    w(
        "robust_leaveout.csv",
        &robust::leaveout_csv(&st.robust, &st.holdout),
    )?;
    w(
        "robust_costs.csv",
        &robust::costs_csv(&st.robust, &st.holdout),
    )?;
    w(
        "robust_luck.csv",
        &robust::luck_csv(&st.robust, &st.holdout),
    )?;
    w(
        "caps_configs.csv",
        &crate::caps::configs_csv(&st.caps, &st.holdout),
    )?;
    w(
        "caps_leaveout.csv",
        &crate::caps::leaveout_csv(&st.caps, &st.holdout),
    )?;
    w(
        "caps_sectors.csv",
        &crate::caps::sectors_csv(&st.caps, &st.holdout),
    )?;
    println!("{}", crate::caps::coverage_line(&st.caps));
    let h = &st.holdout;
    for c in &h.choices {
        let s = &h.scored[c.idx];
        println!(
            "{}: {} ({}) dev CAGR {} Sharpe {} -> holdout CAGR {} Sharpe {}",
            c.rule,
            s.cfg.name,
            s.cfg.settings(),
            pct(s.dev.cagr),
            num(s.dev.sharpe),
            pct(s.hold.cagr),
            num(s.hold.sharpe)
        );
    }
    println!(
        "SPY dev CAGR {} Sharpe {} -> holdout CAGR {} Sharpe {}",
        pct(h.spy_dev.cagr),
        num(h.spy_dev.sharpe),
        pct(h.spy_hold.cagr),
        num(h.spy_hold.sharpe)
    );
    println!("wrote {}/study.md and CSVs", out.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::foldblend::HEADER;

    fn rec(strategy: &str, symbols: &str, year: i64, ret: f64, bh: f64) -> FoldRec {
        let partial = year == 2026;
        FoldRec {
            group: "test".into(),
            strategy: strategy.into(),
            symbols: symbols.into(),
            start: format!("{year}-01-04"),
            end: if partial {
                "2026-12-08".into()
            } else {
                format!("{}-01-04", year + 1)
            },
            year,
            partial,
            ret,
            bh,
            cfg: format!("c{year}"),
            trades: 3,
        }
    }

    /// SPY and a dozen runnable rows over 2005-2026 (2026 partial), plus a put row.
    fn recs() -> Vec<FoldRec> {
        let rows = [
            ("golden_cross", "SPY"),
            ("macd", "QQQ"),
            ("rsi2", "QQQ"),
            ("donchian", "IWM"),
            ("bollinger", "AAPL"),
            ("vol_target", "DIA"),
            ("turn_of_month", "SPY"),
            ("sell_in_may", "DIA"),
            ("kama_trend", "MSFT"),
            ("trend_ensemble", "AAPL"),
            ("ibs_reversion", "SPY"),
            ("golden_cross", "MSFT"),
            ("cash_secured_put", "QQQ"),
        ];
        let mut out = Vec::new();
        for y in 2005..=2026 {
            let spy = 0.02 * ((y * 7) % 9) as f64 - 0.05;
            for (k, (s, sym)) in rows.iter().enumerate() {
                let r = 0.01 * (((y as usize * 3 + k * 5) % 13) as f64) - 0.03 + 0.002 * k as f64;
                out.push(rec(s, sym, y, r, if *sym == "SPY" { spy } else { 0.1 }));
            }
        }
        out
    }

    fn picks_key(y: &ZYear) -> Vec<(String, String)> {
        y.picks
            .iter()
            .map(|p| (p.key.clone(), format!("{:.12}", p.weight)))
            .collect()
    }

    #[test]
    fn holdout_choices_never_read_the_holdout() {
        let base = recs();
        let inp = Inputs::new(&base, &base);
        let h = holdout(&inp, 10.0).unwrap();
        assert_eq!(h.first, 2008);
        assert_eq!(h.last, 2026);
        assert_eq!(h.choices.len(), 3);
        assert_eq!(h.scored.len(), 101);
        assert_eq!(h.published().len(), 13);
        // Rewrite every fold after 2020 (returns and SPY): no 2020 choice may move.
        let mut other = recs();
        for (i, r) in other.iter_mut().enumerate() {
            if r.year >= HOLD_FIRST {
                r.ret = if i % 3 == 0 { 3.0 } else { -0.6 };
                r.bh = -0.4;
            }
        }
        let inp2 = Inputs::new(&other, &other);
        let h2 = holdout(&inp2, 10.0).unwrap();
        assert_eq!(h.spy_dev, h2.spy_dev);
        assert_ne!(h.spy_hold, h2.spy_hold);
        assert_eq!(h.choices, h2.choices);
        assert_eq!((h.dsr_rows, h.dsr_pass), (h2.dsr_rows, h2.dsr_pass));
        for (a, b) in h.frozen.iter().zip(&h2.frozen) {
            assert_eq!(a.keys, b.keys);
            assert!(!a.keys.is_empty());
        }
        let mut moved = 0;
        for (a, b) in h.scored.iter().zip(&h2.scored) {
            assert_eq!(a.cfg, b.cfg);
            // Equal to the last bits (turnover sums over a hash set, in any order).
            let close = |x: f64, y: f64| (x - y).abs() <= 1e-12 * x.abs().max(1.0);
            for (x, y) in [
                (a.dev.cagr, b.dev.cagr),
                (a.dev.sharpe, b.dev.sharpe),
                (a.dev.max_dd, b.dev.max_dd),
                (a.dev.total, b.dev.total),
            ] {
                assert!(close(x, y), "{} {x} {y}", a.cfg.id);
            }
            for (ya, yb) in a.years.iter().zip(&b.years) {
                if ya.year <= DEV_LAST {
                    assert_eq!(picks_key(ya), picks_key(yb), "{} {}", a.cfg.id, ya.year);
                    assert!(close(ya.ret, yb.ret));
                }
            }
            moved += usize::from(a.hold != b.hold);
        }
        assert!(moved > 0, "the perturbation must reach the holdout");
        // No blend ever holds the put row; every pick read only folds that ended by its year.
        for s in &h.scored {
            for y in &s.years {
                assert!(y.picks.iter().all(|p| !p.puts), "{}", s.cfg.id);
                for p in &y.picks {
                    for py in p.prior.keys() {
                        assert!(*py < y.year);
                    }
                }
            }
        }
        // The report and its files carry the table.
        let md = holdout_table(&h, &[]);
        assert!(md.contains("SPY buy-and-hold") && md.contains("Rank 2021-2026"));
        assert_eq!(holdout_configs_csv(&h).lines().count(), h.scored.len() + 1);
        assert_eq!(
            holdout_years_csv(&h).lines().count(),
            h.scored[0].years.len() + 1
        );
        assert!(holdout_chart(&h).contains("SPY buy-and-hold"));
    }

    #[test]
    fn family_balanced_splits_money_by_family_and_robustness_reruns_match() {
        let base = recs();
        let inp = Inputs::new(&base, &base);
        let h = holdout(&inp, 10.0).unwrap();
        let fam = h
            .scored
            .iter()
            .find(|s| s.cfg.id == robust::FAMILY_BASE)
            .unwrap();
        for y in &fam.years {
            let total: f64 = y.picks.iter().map(|p| p.weight).sum();
            assert!((total - 1.0).abs() < 1e-9, "{}", y.year);
            let mut per: BTreeMap<&str, f64> = BTreeMap::new();
            for p in &y.picks {
                assert!(!p.puts);
                *per.entry(balanced_family(&p.strategy).unwrap())
                    .or_default() += p.weight;
            }
            for w in per.values() {
                assert!((w - 1.0 / per.len() as f64).abs() < 1e-9, "{}", y.year);
            }
        }
        // The holdout-only rerun gives the full run's holdout numbers.
        for s in h.published() {
            let ys = robust::hold_run(&s.cfg, &inp, 10.0);
            let st = stats_of(&ys.iter().collect::<Vec<_>>(), false);
            assert!((st.cagr - s.hold.cagr).abs() < 1e-12, "{}", s.cfg.id);
            assert!((st.sharpe - s.hold.sharpe).abs() < 1e-9, "{}", s.cfg.id);
        }
        // Taking a symbol out removes its rows and never moves the benchmark.
        let out: HashSet<&str> = ["QQQ"].into_iter().collect();
        let sub = robust::without(&inp, &out);
        assert!(sub.zrows.values().all(|v| v[0].symbols != "QQQ"));
        assert!(sub.zrows.len() < inp.zrows.len());
        assert_eq!(sub.spy, inp.spy);
        // Zero cost reproduces the zero-cost holdout; the luck draws are deterministic.
        let r = robust::run(&inp, &h, 10.0, 50);
        let h0 = holdout(&inp, 0.0).unwrap();
        let c0 = &r.costs[0];
        assert_eq!(c0.choices, h0.choices);
        for (a, b) in c0.scored.iter().zip(&h0.scored) {
            assert!((a.1.cagr - b.hold.cagr).abs() < 1e-12);
        }
        let again = robust::run(&inp, &h, 10.0, 50);
        assert_eq!(r.luck, again.luck);
        assert!(r.luck.iter().all(|d| d.cagr.len() == 50));
        assert!(!r.leave.is_empty() && r.fam.len() == 3);
        let md = robust::robust_md(&r, &h);
        assert!(md.contains("### Leave-out") && md.contains("### Switching costs"));
        assert!(robust::leaveout_csv(&r, &h).lines().count() > r.leave.len());
        assert_eq!(
            robust::costs_csv(&r, &h).lines().count(),
            1 + robust::COSTS_BPS.len() * h.scored.len()
        );
        assert!(robust::luck_csv(&r, &h).contains("SPY buy-and-hold"));
    }

    #[test]
    fn caps_off_reproduce_every_method_and_caps_on_hold() {
        use crate::caps::{self, Caps, CAP_SETS};
        let base = recs();
        let inp = Inputs::new(&base, &base);
        let off = Caps {
            id: "off",
            rows_per_symbol: usize::MAX,
            symbol_money: 1.0,
            sector_money: 1.0,
        };
        for cfg in grid().into_iter().filter(|c| !c.baseline) {
            for y in inp.spy.keys() {
                let plain = picks_in(&cfg, &inp, *y);
                let capped = caps::capped_picks(&cfg.kind, &off, *y, &inp);
                let k = |v: &[ZPick]| -> Vec<(String, String)> {
                    v.iter()
                        .map(|p| (p.key.clone(), format!("{:.12}", p.weight)))
                        .collect()
                };
                assert_eq!(k(&plain), k(&capped), "{} {y}", cfg.id);
            }
        }
        let h = holdout(&inp, 10.0).unwrap();
        let r = robust::run(&inp, &h, 10.0, 50);
        let c = caps::run(&inp, &h, &r, 10.0);
        assert_eq!(c.h.scored.len(), CAP_SETS.len() * (h.scored.len() - 2));
        assert_eq!(c.h.choices.len(), 3);
        assert_eq!(c.combined.len(), 3);
        for s in &c.h.scored {
            let k = match &s.cfg.kind {
                Kind::Capped { caps, .. } => *caps,
                _ => panic!("uncapped config in the capped grid"),
            };
            for y in &s.years {
                let sh = caps::sector_shares(&y.picks);
                assert!(
                    sh[..10].iter().all(|x| *x <= k.sector_money + 1e-6),
                    "{} {}",
                    s.cfg.id,
                    y.year
                );
                assert!(sh[10] >= -1e-9 && sh[10] <= 1.0);
                let mut sym: BTreeMap<&str, f64> = BTreeMap::new();
                for p in &y.picks {
                    let n: Vec<&str> = p.symbols.split('+').collect();
                    for x in &n {
                        *sym.entry(x).or_default() += p.weight / n.len() as f64;
                    }
                }
                assert!(
                    sym.values().all(|w| *w <= k.symbol_money + 1e-6),
                    "{} {}",
                    s.cfg.id,
                    y.year
                );
            }
        }
        // Every group compares an uncapped config with both capped twins under four cuts.
        assert!(!c.groups.is_empty());
        for g in &c.groups {
            assert_eq!(g.rows.len(), 1 + CAP_SETS.len());
            assert!(g.rows.iter().all(|x| x.cuts.len() == 4));
        }
        let md = caps::caps_md(&c, &h, &r);
        assert!(md.contains("### The 2020 rules with caps") && md.contains("**Verdict.**"));
        assert!(caps::sectors_csv(&c, &h).lines().count() > 1);
        assert_eq!(
            caps::configs_csv(&c, &h).lines().count(),
            1 + c.h.scored.len()
        );
        assert!(caps::leaveout_csv(&c, &h).lines().count() > c.groups.len());
    }

    #[test]
    fn grid_marks_the_published_settings() {
        let g = grid();
        let ids: BTreeSet<&str> = g.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), g.len(), "ids are unique");
        for m in zoo::methods() {
            let p: Vec<&Config> = g
                .iter()
                .filter(|c| c.published && c.base == format!("zoo:{}", m.id))
                .collect();
            assert_eq!(p.len(), 1);
            assert_eq!(p[0].kind, Kind::Zoo(m.clone()));
        }
        for v in foldblend::variants() {
            let p: Vec<&Config> = g
                .iter()
                .filter(|c| c.published && c.base == format!("proof:{}", v.id))
                .collect();
            assert_eq!(p.len(), 1);
            assert_eq!(p[0].kind, Kind::Proof(v.clone()));
        }
        assert_eq!(scaled(4, 0.5), 2);
        assert_eq!(scaled(5, 0.5), 3);
        assert_eq!(scaled(10, 2.0), 20);
    }

    /// Ten rows over 2005-2024 with constant returns inside each five-year block, so the
    /// block order is known: blocks 1 and 3 rank r0..r9; blocks 2 and 4 rank r0, r9, r1..r8.
    /// An eleventh row stops in 2012 and never has two blocks.
    fn persistence_csv_text() -> String {
        let strats = [
            "golden_cross",
            "macd",
            "rsi2",
            "donchian",
            "bollinger",
            "vol_target",
            "turn_of_month",
            "sell_in_may",
            "kama_trend",
            "cash_secured_put",
        ];
        let order2 = [0usize, 9, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut s = format!("{HEADER}\n");
        for y in 2005..=2024 {
            let block = ((y - 2005) / 5) as usize;
            for (i, st) in strats.iter().enumerate() {
                let pos = if block.is_multiple_of(2) {
                    i
                } else {
                    order2.iter().position(|x| *x == i).unwrap()
                };
                let r = 0.01 * (10 - pos) as f64;
                let _ = writeln!(
                    s,
                    ",{st},SPY,sharpe,1,{y}-01-04,{}-01-04,cfg,1.0,1.0,{r},0.1,{r},3",
                    y + 1
                );
            }
            if y <= 2012 {
                let _ = writeln!(
                    s,
                    ",ibs_reversion,SPY,sharpe,1,{y}-01-04,{}-01-04,cfg,1.0,1.0,0.5,0.1,0.5,3",
                    y + 1
                );
            }
        }
        s
    }

    #[test]
    fn persistence_counts_on_a_tiny_csv() {
        let mut z = Zoo::default();
        zoo::parse_raw(&persistence_csv_text(), "test", &mut z, &mut HashSet::new());
        assert_eq!(z.bad, 0);
        let (all, _, _) = zoo::calendar_recs(&z, true);
        for metric in [Metric::Sharpe, Metric::Cagr] {
            let (ms, corr) = moves(&all, metric);
            assert_eq!(ms.len(), 30, "ten rows, three block pairs");
            assert_eq!(corr.iter().map(|c| c.0).collect::<Vec<_>>(), vec![10; 3]);
            let t = transition_table(&ms);
            let want = [
                [3, 2, 0, 0, 1],
                [1, 3, 2, 0, 0],
                [0, 1, 3, 2, 0],
                [0, 0, 1, 3, 2],
                [2, 0, 0, 1, 3],
            ];
            assert_eq!(t, want, "{metric:?}");
            let h = hit(&ms.iter().collect::<Vec<_>>(), &ms);
            assert_eq!((h.top, h.stay), (6, 3));
            assert!((h.rate - 0.5).abs() < 1e-12 && (h.chance - 0.2).abs() < 1e-12);
            assert!((h.p - binom_upper(3, 6, 0.2)).abs() < 1e-15);
        }
        // Without the put row: nine rows per pair.
        let runs = persistence(&all, "test");
        let np = runs
            .iter()
            .find(|r| r.population == "no-put rows" && r.metric == Metric::Sharpe)
            .unwrap();
        assert_eq!(np.moves.len(), 27);
        assert!(np.moves.iter().all(|m| family(&m.strategy) != "puts†"));
        let fams: BTreeMap<&str, usize> = np.by_family().into_iter().map(|x| (x.0, x.2)).collect();
        assert_eq!(fams["trend"], 12);
        assert_eq!(fams["risk-managed"], 3);
        let csv = persistence_csv(&runs.iter().collect::<Vec<_>>());
        // 4 runs x 3 pairs x 25 cells, plus the header.
        assert_eq!(csv.lines().count(), 4 * 3 * 25 + 1);
        assert!(!persistence_family_csv(&runs.iter().collect::<Vec<_>>()).contains('†'));
    }

    #[test]
    fn small_statistics() {
        assert_eq!(ranks_desc(&[3.0, 1.0, 3.0, 2.0]), vec![1.5, 4.0, 1.5, 3.0]);
        assert!(
            (spearman(&[1.0, 2.0, 3.0, 4.0], &[10.0, 20.0, 30.0, 40.0]).unwrap() - 1.0).abs()
                < 1e-12
        );
        assert!(
            (spearman(&[1.0, 2.0, 3.0, 4.0], &[4.0, 3.0, 2.0, 1.0]).unwrap() + 1.0).abs() < 1e-12
        );
        assert!(spearman(&[1.0, 1.0, 1.0], &[1.0, 2.0, 3.0]).is_none());
        assert!((binom_upper(1, 1, 0.2) - 0.2).abs() < 1e-12);
        assert!((binom_upper(2, 3, 0.5) - 0.5).abs() < 1e-12);
        assert!((binom_upper(3, 6, 0.2) - 0.098_88).abs() < 1e-5);
        assert_eq!(binom_upper(0, 5, 0.3), 1.0);
        assert_eq!(binom_upper(6, 5, 0.3), 0.0);
        assert!((chance_rho(12) - 1.645 / 11f64.sqrt()).abs() < 1e-12);
        assert_eq!(short_key("macd on AAPL"), "macd on AAPL");
        assert_eq!(
            short_key("xs_momentum on A+B+C+D+E+F"),
            "xs_momentum on A+B+C+... (6 names)"
        );
    }

    #[test]
    fn regimes_classify_and_rules_never_read_ahead() {
        assert_eq!(classify(0.25), Regime::Up);
        assert_eq!(classify(0.1001), Regime::Up);
        assert_eq!(classify(0.10), Regime::Flat);
        assert_eq!(classify(0.0), Regime::Flat);
        assert_eq!(classify(-0.001), Regime::Down);
        let base = recs();
        let fy = family_years(&base);
        // Families of the runnable, no-put, non-speculative rows with at least three rows.
        assert!(fy.fam.contains_key("trend") && fy.fam.contains_key("mean reversion"));
        assert!(!fy.fam.contains_key("puts†"));
        assert!(!fy.fam.contains_key("risk-managed"), "one row only");
        assert_eq!(fy.regime(2005), Some(classify(fy.spy[&2005].0)));
        assert!(fy.spy[&2026].1 && fy.spy[&2026].2 < 1.0);
        let wf0: Vec<Vec<WfYear>> = [Rule::PriorRegime, Rule::Unconditional, Rule::AllFamilies]
            .iter()
            .map(|r| regime_wf(&fy, *r, 2008, 10.0))
            .collect();
        for y in 2009..=2026 {
            // Rewrite every row's return from `y` on (not SPY): earlier years' picks hold.
            let mut other = recs();
            for r in other.iter_mut().filter(|r| r.year >= y) {
                r.ret = -0.5 + 0.1 * (r.strategy.len() % 7) as f64;
            }
            let fy2 = family_years(&other);
            for (k, rule) in [Rule::PriorRegime, Rule::Unconditional, Rule::AllFamilies]
                .into_iter()
                .enumerate()
            {
                let wf = regime_wf(&fy2, rule, 2008, 10.0);
                for (a, b) in wf0[k].iter().zip(&wf).filter(|(a, _)| a.year <= y) {
                    assert_eq!(a.picks, b.picks, "{rule:?} {}", a.year);
                }
            }
        }
        let p = &wf0[0];
        assert_eq!(p[0].year, 2008);
        assert!(p
            .iter()
            .all(|y| y.picks.len() <= REGIME_K && !y.picks.is_empty()));
        assert_eq!(p[0].prior, fy.regime(2007));
        let csv = regime_wf_csv(&[(Rule::PriorRegime, p.clone())]);
        assert_eq!(csv.lines().count(), p.len() + 1);
        assert_eq!(regime_years_csv(&fy).lines().count(), fy.spy.len() + 1);
    }

    #[test]
    fn interval_coverage_simulation_runs_and_bca_fixes_the_lean() {
        let c = coverage(10, 120, 400, 7);
        assert_eq!(c.len(), 3);
        let get = |m: CiMethod| c.iter().find(|x| x.method == m).unwrap();
        let (p, b) = (get(CiMethod::Percentile), get(CiMethod::Bca));
        for x in &c {
            assert!((x.cover + x.above + x.below - 1.0).abs() < 1e-9);
            assert!(x.lo < x.hi);
        }
        // The percentile interval sits above the truth more often than BCa's.
        assert!(p.above >= b.above, "{p:?} {b:?}");
        assert!(b.hi < p.hi);
    }

    #[test]
    fn report_renders_on_synthetic_data() {
        let base = recs();
        let mut z = Zoo::default();
        let mut text = format!("{HEADER}\n");
        for r in &base {
            let _ = writeln!(
                text,
                ",{},{},sharpe,1,{},{},{},1.0,1.0,{},{},{},3",
                r.strategy, r.symbols, r.start, r.end, r.cfg, r.ret, r.bh, r.ret
            );
        }
        zoo::parse_raw(&text, "test", &mut z, &mut HashSet::new());
        let st = run_all(&z, &base, 10.0, 20).unwrap();
        let md = study_md(&st, "bm-lab study (test)", 13);
        for s in [
            "## What to trust",
            "## Headline: the 2020 holdout",
            "## Robustness: does the return result survive?",
            "### Luck baseline",
            "## Concentration caps",
            "### Leave-out, capped next to uncapped",
            "## Persistence",
            "## Regimes",
            "## Intervals",
            "## Settings fixed before the first run",
            "do not guarantee live returns",
        ] {
            assert!(md.contains(s), "{s}");
        }
        assert!(intervals_csv(&z).lines().count() > 1);
        assert!(regime_chart(&st.wf).contains("SPY buy-and-hold"));
    }
}
