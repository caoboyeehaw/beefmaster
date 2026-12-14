//! Robustness of the 2020 holdout's return result (part of `bm-lab study`).
//!
//! The holdout's return choice (trailing-CAGR ranking) beat SPY after 2020, but most of its
//! profit came from two of today's winners. This module asks whether that survives:
//!
//! 1. **Leave-out.** The trailing-CAGR methods (and the unranked baseline) rerun on the
//!    holdout with one symbol, the top 1-3 profit symbols, or every semiconductor name taken
//!    out of the pool.
//! 2. **Costs.** Switching costs of 0, 10, 25 and 50 bps per unit of weight traded, with the
//!    2020 choices remade at each cost.
//! 3. **Family-balanced.** Equal money per no-put family, top rows by trailing CAGR inside
//!    each (a holdout method in `study`; its 2020 choice here uses the same rules).
//! 4. **Luck.** Random row sets from the same eligible pool, many fixed-seed draws: where
//!    does each method's holdout land?
//!
//! Every setting below was fixed before the first run.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use crate::foldblend::{FoldRec, Rank};
use crate::proof::{day_of, pct, PeriodStats};
use crate::study::{
    self, beat_words, choose, num, picks_in, stats_of, Choice, Config, Holdout, Inputs, Rows,
    Scored, SpyYears, DEV_LAST, HOLD_FIRST,
};
use crate::zoo::{self, Method, Pool, Rng, ZPick, ZYear};

// ------------------------------------------------------------------ settings (fixed first)

/// Switching costs tried, in bps per unit of weight traded (a full switch from one row to
/// another trades 2 units: the sale and the purchase).
pub const COSTS_BPS: [f64; 4] = [0.0, 10.0, 25.0, 50.0];
/// Semiconductor names in the lab's universes (SMCI builds servers and is not counted).
pub const SEMIS: [&str; 7] = ["NVDA", "AMD", "MU", "INTC", "AVGO", "QCOM", "TXN"];
/// A row leaves the pool when the removed names are at least this share of its symbols: a
/// single-name row or a small basket goes, a broad basket (one name of 7 or more) stays.
pub const DROP_SHARE: f64 = 0.2;
/// Top profit symbols removed, cumulatively.
pub const TOP_OUT: usize = 3;
/// How the family-balanced method weights inside a family, against the app and the stress
/// report (round 11; a note, no result changed).
const FAMILY_TILT_NOTE: &str = "**Weighting inside a family.** This method splits each \
family's money evenly among its picked rows, re-picked each January: no momentum tilt, like the \
app's family-balanced templates (`family` weighting, tilt 0). The stress report's \
family-balanced sets (`docs/lab/stress/stress.md`, Blends) use the weighting's default tilt of \
2 inside each family instead; its tilt note reruns them at tilt 0. No tilted holdout was run: \
the holdout scores yearly fold returns and has no daily equity to tilt on, so a tilt-2 \
sensitivity line here would need a new model, not a rerun.\n\n";
/// Random sets: rows per set, draws, seed.
pub const LUCK_KS: [usize; 2] = [5, 10];
pub const LUCK_DRAWS: usize = 2_000;
pub const LUCK_SEED: u64 = 0x57D7_2026_0000_0005;
/// The family-balanced grid's base id in `study::grid`.
pub const FAMILY_BASE: &str = "study:family_cagr";

// ------------------------------------------------------------------ 1. leave-out

/// Whether a row whose symbols are `symbols` leaves the pool when `out` is removed.
pub fn dropped(symbols: &str, out: &HashSet<&str>) -> bool {
    let names: Vec<&str> = symbols.split('+').collect();
    let k = names.iter().filter(|s| out.contains(*s)).count();
    k > 0 && k as f64 >= DROP_SHARE * names.len() as f64
}

/// The same inputs with every row [`dropped`] by `out` removed (SPY's yearly returns stay: they
/// are the benchmark, not a holding).
pub fn without<'a>(inp: &Inputs<'a>, out: &HashSet<&str>) -> Inputs<'a> {
    let keep = |v: &Vec<&FoldRec>| v.first().is_some_and(|r| !dropped(&r.symbols, out));
    let zrows: Rows<'a> = inp
        .zrows
        .iter()
        .filter(|(_, v)| keep(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let prows: HashMap<String, Vec<&'a FoldRec>> = inp
        .prows
        .iter()
        .filter(|(_, v)| keep(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    Inputs {
        fam_rows: study::split_families(&zrows),
        zrows,
        pool: Pool {
            options: inp.pool.options.clone(),
            runnable: inp.pool.runnable.clone(),
            allow_puts: inp.pool.allow_puts,
        },
        prows,
        options: inp.options.clone(),
        spy: inp.spy.clone(),
    }
}

/// The config's holdout years, costed from its last development year's holdings (the same
/// numbers as the full run's holdout years).
pub fn hold_run(cfg: &Config, inp: &Inputs, cost: f64) -> Vec<ZYear> {
    let years: Vec<i64> = inp.spy.keys().copied().filter(|y| *y >= DEV_LAST).collect();
    let picks: Vec<Vec<ZPick>> = years.iter().map(|y| picks_in(cfg, inp, *y)).collect();
    let mut ys = zoo::costed(&years, picks, &inp.spy, cost);
    ys.retain(|y| y.year >= HOLD_FIRST);
    ys
}

fn hold_stats(ys: &[ZYear]) -> PeriodStats {
    stats_of(&ys.iter().collect::<Vec<_>>(), false)
}

/// Each symbol's share of a track's profit over `years` (a row's profit split equally across
/// its names), largest first.
pub fn profit_by_symbol(years: &[&ZYear]) -> Vec<(String, f64)> {
    let mut m: BTreeMap<String, f64> = BTreeMap::new();
    for (key, p) in study::profit_by_row(years) {
        let syms: Vec<&str> = key
            .split_once(" on ")
            .map_or("", |x| x.1)
            .split('+')
            .collect();
        for s in &syms {
            *m.entry((*s).to_string()).or_default() += p / syms.len() as f64;
        }
    }
    let mut v: Vec<(String, f64)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// One rerun with some names out of the pool.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub label: String,
    pub removed: Vec<String>,
    pub hold: PeriodStats,
    /// The rerun's two largest profit symbols.
    pub top: Vec<String>,
}

/// A config under every leave-out.
#[derive(Debug, Clone, PartialEq)]
pub struct Leave {
    /// Index into the holdout's `scored`.
    pub idx: usize,
    /// Why it is in the robustness set.
    pub role: String,
    pub hold: PeriodStats,
    /// Profit symbols, largest first (as of the holdout).
    pub top: Vec<(String, f64)>,
    /// Profit share of all positive symbol contributions taken by the top [`TOP_OUT`].
    pub top_share: f64,
    /// Without the top 1, 2, 3 profit symbols, then without every semiconductor name.
    pub cuts: Vec<Cut>,
    /// One symbol out at a time: every symbol whose removal drops a row the config held.
    pub loso: Vec<Cut>,
}

/// The configs the leave-out and cost checks rerun: the 2020 return choice, every published
/// trailing-CAGR method, the family-balanced method's 2020 CAGR choice and the zoo's unranked
/// baseline.
pub fn robust_set(h: &Holdout, fam: &[Choice]) -> Vec<(usize, String)> {
    let mut v: Vec<(usize, String)> = Vec::new();
    let mut add = |i: usize, role: &str| {
        if !v.iter().any(|x| x.0 == i) {
            v.push((i, role.to_string()));
        }
    };
    if let Some(c) = h.choices.get(1) {
        add(c.idx, "2020 return choice (best 2008-2020 CAGR)");
    }
    for (i, s) in h.scored.iter().enumerate() {
        if s.cfg.published && !s.cfg.baseline && rank_of(&s.cfg) == Rank::TrailingCagr {
            add(i, "published trailing-CAGR method");
        }
    }
    if let Some(c) = fam.get(1) {
        add(c.idx, "family-balanced, 2020 CAGR choice");
    }
    if let Some(i) = h.scored.iter().position(|s| s.cfg.id == "zoo:all_eligible") {
        add(i, "unranked baseline");
    }
    v
}

fn rank_of(c: &Config) -> Rank {
    c.kind.rank()
}

fn cut(cfg: &Config, inp: &Inputs, out: &[&str], label: String, cost: f64) -> Cut {
    let set: HashSet<&str> = out.iter().copied().collect();
    let sub = without(inp, &set);
    let ys = hold_run(cfg, &sub, cost);
    Cut {
        label,
        removed: out.iter().map(|s| (*s).to_string()).collect(),
        hold: hold_stats(&ys),
        top: profit_by_symbol(&ys.iter().collect::<Vec<_>>())
            .into_iter()
            .take(2)
            .map(|x| x.0)
            .collect(),
    }
}

pub fn leave_out(inp: &Inputs, h: &Holdout, idx: usize, role: &str, cost: f64) -> Leave {
    let s = &h.scored[idx];
    let hy = s.hold_years();
    let top = profit_by_symbol(&hy);
    let pos: f64 = top.iter().map(|x| x.1.max(0.0)).sum();
    let top_share = if pos > 0.0 {
        top.iter().take(TOP_OUT).map(|x| x.1.max(0.0)).sum::<f64>() / pos
    } else {
        0.0
    };
    let mut cuts = Vec::new();
    for k in 1..=TOP_OUT.min(top.len()) {
        let names: Vec<&str> = top[..k].iter().map(|x| x.0.as_str()).collect();
        cuts.push(cut(
            &s.cfg,
            inp,
            &names,
            format!("without top {k} ({})", names.join(", ")),
            cost,
        ));
    }
    cuts.push(cut(
        &s.cfg,
        inp,
        &SEMIS,
        "without semiconductors".into(),
        cost,
    ));
    // Only a symbol whose removal drops a held row can change the picks: every selection rule
    // walks one ranked list, so a row it never held does not move the others.
    let mut held: Vec<String> = Vec::new();
    for y in &hy {
        for p in &y.picks {
            for n in p.symbols.split('+') {
                let one: HashSet<&str> = [n].into_iter().collect();
                if dropped(&p.symbols, &one) && !held.iter().any(|x| x == n) {
                    held.push(n.to_string());
                }
            }
        }
    }
    held.sort();
    let loso = held
        .iter()
        .map(|n| cut(&s.cfg, inp, &[n.as_str()], format!("without {n}"), cost))
        .collect();
    Leave {
        idx,
        role: role.to_string(),
        hold: s.hold,
        top,
        top_share,
        cuts,
        loso,
    }
}

// ------------------------------------------------------------------ 2. costs

/// Mean yearly turnover (units of weight traded) over the holdout years, from the last
/// development year's holdings.
pub fn mean_turnover(s: &Scored) -> f64 {
    let mut prev: HashMap<&str, f64> = HashMap::new();
    let mut tot = Vec::new();
    for y in &s.years {
        let now: HashMap<&str, f64> = y.picks.iter().map(|p| (p.key.as_str(), p.weight)).collect();
        if y.year >= HOLD_FIRST {
            let keys: HashSet<&str> = now.keys().chain(prev.keys()).copied().collect();
            tot.push(
                keys.iter()
                    .map(|k| (now.get(k).unwrap_or(&0.0) - prev.get(k).unwrap_or(&0.0)).abs())
                    .sum::<f64>(),
            );
        }
        prev = now;
    }
    if tot.is_empty() {
        0.0
    } else {
        tot.iter().sum::<f64>() / tot.len() as f64
    }
}

/// The same picks at another switching cost.
pub fn recost(s: &Scored, spy: &SpyYears, cost: f64) -> Scored {
    let years: Vec<i64> = s.years.iter().map(|y| y.year).collect();
    let picks: Vec<Vec<ZPick>> = s.years.iter().map(|y| y.picks.clone()).collect();
    let ys = zoo::costed(&years, picks, spy, cost);
    let dev = stats_of(
        &ys.iter().filter(|y| y.year <= DEV_LAST).collect::<Vec<_>>(),
        false,
    );
    let hold = stats_of(
        &ys.iter()
            .filter(|y| y.year >= HOLD_FIRST)
            .collect::<Vec<_>>(),
        false,
    );
    Scored {
        cfg: s.cfg.clone(),
        years: ys,
        dev,
        hold,
    }
}

/// Every config rescored at one cost, with the three 2020 choices remade from it.
#[derive(Debug, Clone, PartialEq)]
pub struct CostRun {
    pub bps: f64,
    pub choices: Vec<Choice>,
    /// (index into the holdout's `scored`, development stats, holdout stats)
    pub scored: Vec<(PeriodStats, PeriodStats)>,
}

pub fn cost_runs(h: &Holdout, spy: &SpyYears) -> Vec<CostRun> {
    COSTS_BPS
        .iter()
        .map(|c| {
            let sc: Vec<Scored> = h.scored.iter().map(|s| recost(s, spy, *c)).collect();
            CostRun {
                bps: *c,
                choices: choose(&sc, &h.spy_dev),
                scored: sc.into_iter().map(|s| (s.dev, s.hold)).collect(),
            }
        })
        .collect()
}

// ------------------------------------------------------------------ 3. family-balanced

/// The three 2020 rules applied to the family-balanced grid alone (indices into `scored`).
pub fn family_choices(h: &Holdout) -> Vec<Choice> {
    let idx: Vec<usize> = (0..h.scored.len())
        .filter(|i| h.scored[*i].cfg.base == FAMILY_BASE)
        .collect();
    let sub: Vec<Scored> = idx.iter().map(|i| h.scored[*i].clone()).collect();
    choose(&sub, &h.spy_dev)
        .into_iter()
        .map(|c| Choice {
            rule: c.rule,
            idx: idx[c.idx],
        })
        .collect()
}

// ------------------------------------------------------------------ 4. luck

/// The holdout distribution of a random rule: each January, `k` rows drawn at random from the
/// pool the zoo's `top_cagr` rule ranks (no puts, runnable, no speculative names, 3 of the
/// last 5 folds), with its caps (2 per symbol, 3 per strategy), equal weight, the same costs.
#[derive(Debug, Clone, PartialEq)]
pub struct LuckDist {
    pub k: usize,
    /// Sorted ascending.
    pub cagr: Vec<f64>,
    pub sharpe: Vec<f64>,
    pub max_dd: Vec<f64>,
    /// Eligible rows per holdout year (fewest, most).
    pub pool: (usize, usize),
}

fn eligible(inp: &Inputs) -> Vec<(i64, Vec<ZPick>)> {
    let base = zoo::methods()
        .into_iter()
        .find(|m| m.id == "top_cagr")
        .expect("zoo has top_cagr");
    let m = Method {
        top: usize::MAX,
        max_per_symbol: usize::MAX,
        max_per_strategy: usize::MAX,
        ..base
    };
    inp.spy
        .iter()
        .filter(|(y, _)| **y >= DEV_LAST)
        .map(|(y, s)| {
            let ys = day_of(&s.1).unwrap_or(i64::MIN);
            (*y, zoo::select(&m, *y, ys, &inp.zrows, &inp.pool))
        })
        .collect()
}

pub fn luck(inp: &Inputs, k: usize, draws: usize, seed: u64, cost: f64) -> LuckDist {
    let pools = eligible(inp);
    let sizes: Vec<usize> = pools
        .iter()
        .filter(|p| p.0 >= HOLD_FIRST)
        .map(|p| p.1.len())
        .collect();
    let mut rng = Rng::new(seed ^ (k as u64).wrapping_mul(0x9E37_79B9));
    let (mut cagr, mut sharpe, mut dd) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..draws {
        let mut prev: HashMap<&str, f64> = HashMap::new();
        let mut ys: Vec<ZYear> = Vec::new();
        for (y, cands) in &pools {
            let mut order: Vec<usize> = (0..cands.len()).collect();
            let (mut sym, mut strat): (HashMap<&str, usize>, HashMap<&str, usize>) =
                Default::default();
            let mut pick: Vec<usize> = Vec::new();
            for i in 0..order.len() {
                if pick.len() >= k {
                    break;
                }
                let j = i + rng.index(order.len() - i);
                order.swap(i, j);
                let c = &cands[order[i]];
                let (a, b) = (
                    sym.entry(c.symbols.as_str()).or_default(),
                    strat.entry(c.strategy.as_str()).or_default(),
                );
                if *a >= 2 || *b >= 3 {
                    continue;
                }
                *a += 1;
                *b += 1;
                pick.push(order[i]);
            }
            let w = 1.0 / pick.len().max(1) as f64;
            let now: HashMap<&str, f64> =
                pick.iter().map(|i| (cands[*i].key.as_str(), w)).collect();
            let keys: HashSet<&str> = now.keys().chain(prev.keys()).copied().collect();
            let turn: f64 = keys
                .iter()
                .map(|x| (now.get(x).unwrap_or(&0.0) - prev.get(x).unwrap_or(&0.0)).abs())
                .sum();
            let c = turn * cost / 10_000.0;
            let gross: f64 = pick.iter().map(|i| w * cands[*i].ret).sum();
            if *y >= HOLD_FIRST {
                let (bh, start, end, partial) = inp.spy[y].clone();
                ys.push(ZYear {
                    year: *y,
                    start,
                    end,
                    partial,
                    ret: (1.0 + gross) * (1.0 - c) - 1.0,
                    cost: c,
                    spy: bh,
                    picks: Vec::new(),
                    avg_corr: None,
                });
            }
            prev = now;
        }
        let st = hold_stats(&ys);
        cagr.push(st.cagr);
        sharpe.push(st.sharpe);
        dd.push(st.max_dd);
    }
    for v in [&mut cagr, &mut sharpe, &mut dd] {
        v.sort_by(f64::total_cmp);
    }
    LuckDist {
        k,
        cagr,
        sharpe,
        max_dd: dd,
        pool: (
            sizes.iter().copied().min().unwrap_or(0),
            sizes.iter().copied().max().unwrap_or(0),
        ),
    }
}

/// Share of `sorted` below `x` (ties count half), as a percentile 0..100.
pub fn percentile(sorted: &[f64], x: f64) -> f64 {
    if sorted.is_empty() || !x.is_finite() {
        return f64::NAN;
    }
    let below = sorted.partition_point(|v| *v < x);
    let at_or_below = sorted.partition_point(|v| *v <= x);
    50.0 * (below + at_or_below) as f64 / sorted.len() as f64
}

/// Share of `sorted` strictly above `x`.
pub fn share_above(sorted: &[f64], x: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    (sorted.len() - sorted.partition_point(|v| *v <= x)) as f64 / sorted.len() as f64
}

// ------------------------------------------------------------------ run

pub struct Robust {
    pub cost: f64,
    pub fam: Vec<Choice>,
    pub leave: Vec<Leave>,
    pub costs: Vec<CostRun>,
    pub luck: Vec<LuckDist>,
}

pub fn run(inp: &Inputs, h: &Holdout, cost: f64, draws: usize) -> Robust {
    let fam = family_choices(h);
    let leave = robust_set(h, &fam)
        .iter()
        .map(|(i, role)| leave_out(inp, h, *i, role, cost))
        .collect();
    Robust {
        cost,
        leave,
        costs: cost_runs(h, &inp.spy),
        luck: LUCK_KS
            .iter()
            .map(|k| luck(inp, *k, draws, LUCK_SEED, cost))
            .collect(),
        fam,
    }
}

// ------------------------------------------------------------------ report

fn label(s: &Scored) -> String {
    format!("{} ({})", s.cfg.name, s.cfg.settings())
}

fn cell(p: &PeriodStats) -> String {
    format!("{} / {} / {}", pct(p.cagr), num(p.sharpe), pct(p.max_dd))
}

fn pctl(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.0}")
    } else {
        "n/a".into()
    }
}

fn ahead(p: &PeriodStats, spy: &PeriodStats) -> &'static str {
    match (p.cagr > spy.cagr, p.sharpe > spy.sharpe) {
        (true, true) => "ahead of SPY on both",
        (true, false) => "ahead of SPY on return only",
        (false, true) => "ahead of SPY on Sharpe only",
        (false, false) => "behind SPY on both",
    }
}

/// A percentile as an ordinal: 1st, 2nd, 3rd, 4th, 11th, 72nd, 100th.
fn nth(x: f64) -> String {
    if !x.is_finite() {
        return "n/a".into();
    }
    let n = x.round() as i64;
    let suf = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suf}")
}

/// The configs the luck table places: every published method, the 2020 choices, the
/// family-balanced choices and the frozen portfolios (name, settings, holdout stats).
fn placed(h: &Holdout, r: &Robust) -> Vec<(String, String, PeriodStats)> {
    let mut idx: Vec<usize> = Vec::new();
    for (i, s) in h.scored.iter().enumerate() {
        if s.cfg.published {
            idx.push(i);
        }
    }
    for c in h.choices.iter().chain(&r.fam) {
        if !idx.contains(&c.idx) {
            idx.push(c.idx);
        }
    }
    let mut v: Vec<(String, String, PeriodStats)> = idx
        .iter()
        .map(|i| {
            let s = &h.scored[*i];
            (s.cfg.name.clone(), s.cfg.settings(), s.hold)
        })
        .collect();
    for f in &h.frozen {
        v.push((f.name.to_string(), format!("{} rows", f.keys.len()), f.hold));
    }
    v.sort_by(|a, b| b.2.cagr.total_cmp(&a.2.cagr).then_with(|| a.0.cmp(&b.0)));
    v
}

fn q(v: &[f64], p: f64) -> f64 {
    zoo::quantile_sorted(v, p)
}

/// The plain-words summary for the report's "What to trust" list.
pub fn trust_bullet(r: &Robust, h: &Holdout) -> String {
    let spy = &h.spy_hold;
    let Some(l) = r.leave.first() else {
        return String::new();
    };
    let (Some(two), Some(semis)) = (l.cuts.get(1), l.cuts.last()) else {
        return String::new();
    };
    let mut s = format!(
        "- **Robustness of the return result.** The return choice's {} a year after 2020 (SPY {}) is {} {} and still beat SPY's return in {} of {} reruns with one held name taken out, but falls to {} {} and is {} {}: ",
        pct(l.hold.cagr),
        pct(spy.cagr),
        l.cuts.first().map_or("n/a".into(), |c| pct(c.hold.cagr)),
        l.cuts.first().map_or("", |c| c.label.as_str()),
        l.loso.iter().filter(|c| c.hold.cagr > spy.cagr).count(),
        l.loso.len(),
        pct(two.hold.cagr),
        two.label,
        pct(semis.hold.cagr),
        semis.label,
    );
    s.push_str(
        match (two.hold.cagr > spy.cagr, semis.hold.cagr > spy.cagr) {
            (true, true) => "it still beats SPY's return without them, by less. ",
            (false, false) => "without those names it no longer beats SPY's return. ",
            (true, false) => {
                "it still beats SPY without its top two names, but not without semiconductors. "
            }
            (false, true) => {
                "it does not survive losing its two best names, though it stays ahead without the semiconductor rows because the rule then finds other winners among today's tickers. "
            }
        },
    );
    if l.cuts.iter().all(|c| c.hold.sharpe <= spy.sharpe) {
        s.push_str("Its Sharpe stays below SPY's in every cut. ");
    }
    if let Some(c) = r.costs.last() {
        let x = &c.scored[l.idx].1;
        let _ = write!(
            s,
            "Costs do not decide it: {} a year at {:.0} bps per unit traded. ",
            pct(x.cagr),
            c.bps
        );
    }
    let lk = r.luck.iter().find(|d| d.k == l.top_n(h)).or(r.luck.first());
    if let Some(d) = lk {
        let med = q(&d.cagr, 0.5);
        let _ = write!(
            s,
            "Random {}-row sets from the same pool made a median {} a year ({} of draws beat SPY's return); the return choice is at the {} percentile of them on CAGR but only the {} on Sharpe{}",
            d.k,
            pct(med),
            pct(share_above(&d.cagr, spy.cagr)),
            nth(percentile(&d.cagr, l.hold.cagr)),
            nth(percentile(&d.sharpe, l.hold.sharpe)),
            if med > spy.cagr {
                ": part of its lead is what today's survivors give any rule, and the rest rests on a few names."
            } else {
                ". Random sets of today's tickers mostly trailed SPY, so the ranking did find something, but what it found was a few names, chosen with today's tickers."
            }
        );
    }
    if let Some(f) = r.fam.get(1).map(|c| &h.scored[c.idx]) {
        let fl = r.leave.iter().find(|x| std::ptr::eq(&h.scored[x.idx], f));
        let _ = write!(
            s,
            " The family-balanced version ({}) made {} with a Sharpe of {} after 2020{}.",
            f.cfg.settings(),
            pct(f.hold.cagr),
            num(f.hold.sharpe),
            fl.and_then(|x| x.cuts.last())
                .map_or(String::new(), |c| format!(
                    ", but {} {}",
                    pct(c.hold.cagr),
                    c.label
                ))
        );
    }
    s
}

impl Leave {
    /// Rows the config holds a year (its `top`), to match a random set of the same size.
    fn top_n(&self, h: &Holdout) -> usize {
        h.scored[self.idx].cfg.top
    }
}

#[allow(clippy::too_many_lines)]
pub fn robust_md(r: &Robust, h: &Holdout) -> String {
    let spy = &h.spy_hold;
    let mut md = String::from("## Robustness: does the return result survive?\n\n");
    let ret = r.leave.first();
    // ---------- conclusions first
    md.push_str("In plain words:\n\n");
    let semi_note = |l: &Leave| -> String {
        l.cuts
            .last()
            .filter(|c| !c.top.is_empty())
            .map_or(String::new(), |c| {
                format!(
                    " (its profit then came mostly from {})",
                    c.top.join(" and ")
                )
            })
    };
    let semi_top = |l: &Leave| -> String {
        l.cuts
            .last()
            .filter(|c| !c.top.is_empty())
            .map_or(String::new(), |c| {
                format!(
                    "; without semiconductors its profit came mostly from {}",
                    c.top.join(" and ")
                )
            })
    };
    if let Some(l) = ret {
        let s = &h.scored[l.idx];
        let names: Vec<String> = l.top.iter().take(TOP_OUT).map(|x| x.0.clone()).collect();
        let _ = writeln!(
            md,
            "- **Concentration.** The return choice, {}, made {} a year after 2020 (SPY {}, Sharpe {} vs {}); {:.0}% of the profit from its winning names came from {} (a row's profit split equally across its names).",
            label(s),
            pct(l.hold.cagr),
            pct(spy.cagr),
            num(l.hold.sharpe),
            num(spy.sharpe),
            l.top_share * 100.0,
            names.join(", ")
        );
        let parts: Vec<String> = l
            .cuts
            .iter()
            .map(|c| {
                format!(
                    "{} {} a year, Sharpe {}",
                    c.label,
                    pct(c.hold.cagr),
                    num(c.hold.sharpe)
                )
            })
            .collect();
        let beat: Vec<&Cut> = l.cuts.iter().filter(|c| c.hold.cagr > spy.cagr).collect();
        let lost: Vec<&Cut> = l.cuts.iter().filter(|c| c.hold.cagr <= spy.cagr).collect();
        let verdict = if lost.is_empty() {
            "The return lead survives every cut, at a lower level, so it is not only its top names."
                .to_string()
        } else if beat.is_empty() {
            "The return lead survives none of these cuts: the result is a bet on a few of today's winners, not on the rule.".to_string()
        } else {
            format!(
                "It still beats SPY's return {}, but not {}: the lead rests on a handful of names. The cuts are not nested in effect, because the rule picks other rows when a row leaves{}.",
                beat.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" or "),
                lost.iter().map(|c| c.label.as_str()).collect::<Vec<_>>().join(" or "),
                semi_top(l)
            )
        };
        let _ = writeln!(
            md,
            "- **Leave-out.** Taking names out of the pool and letting the rule pick again from what is left: {}. {} Its Sharpe beat SPY's in {} of {} cuts.",
            parts.join("; "),
            verdict,
            l.cuts.iter().filter(|c| c.hold.sharpe > spy.sharpe).count(),
            l.cuts.len()
        );
        let n = l.loso.len();
        let beat = l.loso.iter().filter(|c| c.hold.cagr > spy.cagr).count();
        if let Some(w) = l
            .loso
            .iter()
            .min_by(|a, b| a.hold.cagr.total_cmp(&b.hold.cagr))
        {
            let _ = writeln!(
                md,
                "- **One symbol out.** Taking out one name at a time (the {n} names whose rows it held), it still beat SPY's return {beat} of {n} times and SPY's Sharpe {} of {n} times; the worst was {} ({} a year).",
                l.loso.iter().filter(|c| c.hold.sharpe > spy.sharpe).count(),
                w.label,
                pct(w.hold.cagr)
            );
        }
        let others: Vec<&Leave> = r
            .leave
            .iter()
            .skip(1)
            .filter(|x| !h.scored[x.idx].cfg.baseline)
            .collect();
        if !others.is_empty() {
            let surv = |k: usize| {
                others
                    .iter()
                    .filter(|x| x.cuts.get(k).is_some_and(|c| c.hold.cagr > spy.cagr))
                    .count()
            };
            let semi_k = others.first().map_or(0, |x| x.cuts.len().saturating_sub(1));
            let up: Vec<String> = others
                .iter()
                .filter(|x| x.cuts.last().is_some_and(|c| c.hold.cagr > x.hold.cagr))
                .map(|x| format!("{}{}", label(&h.scored[x.idx]), semi_note(x)))
                .collect();
            let _ = writeln!(
                md,
                "- **Other trailing-CAGR methods.** Of the {} others (table below), {} beat SPY's return as run, {} without their own top two profit names and {} without semiconductors.{}",
                others.len(),
                others.iter().filter(|x| x.hold.cagr > spy.cagr).count(),
                surv(1.min(semi_k)),
                surv(semi_k),
                if up.is_empty() {
                    String::new()
                } else {
                    format!(
                        " Taking out semiconductors raised the return of {}: the rule moved to other names that are in the pool because they survived, so this is not evidence of robustness either.",
                        up.join("; ")
                    )
                }
            );
        }
    }
    if let (Some(c0), Some(c50)) = (r.costs.first(), r.costs.last()) {
        let mut moved: Vec<(usize, Vec<&str>)> = Vec::new();
        for (c, b) in c50.choices.iter().zip(&c0.choices) {
            if c.idx != b.idx {
                match moved.iter_mut().find(|x| x.0 == c.idx) {
                    Some(x) => x.1.push(c.rule),
                    None => moved.push((c.idx, vec![c.rule])),
                }
            }
        }
        let changed: Vec<String> = moved
            .iter()
            .map(|(i, rules)| {
                format!(
                    "{} {} to {}, which made {} a year after 2020 with a Sharpe of {}",
                    rules.join(" and "),
                    if rules.len() > 1 {
                        "switch"
                    } else {
                        "switches"
                    },
                    label(&h.scored[*i]),
                    pct(c50.scored[*i].1.cagr),
                    num(c50.scored[*i].1.sharpe)
                )
            })
            .collect();
        let turns: Vec<f64> = r
            .leave
            .iter()
            .map(|l| mean_turnover(&h.scored[l.idx]))
            .chain(h.choices.iter().map(|c| mean_turnover(&h.scored[c.idx])))
            .filter(|t| *t > 0.01)
            .collect();
        let tmax = turns.iter().copied().fold(0.0, f64::max);
        let tmin = turns.iter().copied().fold(f64::INFINITY, f64::min);
        let _ = writeln!(
            md,
            "- **Costs.** Rebalancing once a year, these methods trade {:.1} to {:.1} units of weight a year, so even {:.0} bps costs at most about {:.1}% a year.{} {}",
            tmin,
            tmax,
            c50.bps,
            tmax * c50.bps / 100.0,
            ret.map_or(String::new(), |l| format!(
                " The return choice made {} a year at 0 bps and {} at {:.0} bps per unit traded.",
                pct(c0.scored[l.idx].1.cagr),
                pct(c50.scored[l.idx].1.cagr),
                c50.bps
            )),
            if changed.is_empty() {
                format!(
                    "The 2020 rules choose the same configs at every cost from 0 to {:.0} bps.",
                    c50.bps
                )
            } else {
                format!(
                    "At {:.0} bps the 2020 rules would have chosen differently: {}.",
                    c50.bps,
                    changed.join("; ")
                )
            }
        );
    }
    if r.fam.len() >= 2 {
        let a = &h.scored[r.fam[0].idx];
        let b = &h.scored[r.fam[1].idx];
        let pubf = h
            .scored
            .iter()
            .find(|s| s.cfg.base == FAMILY_BASE && s.cfg.published);
        let bl = r.leave.iter().find(|x| x.idx == r.fam[1].idx);
        let _ = writeln!(
            md,
            "- **Family-balanced.** Equal money per no-put family, top rows by trailing CAGR inside each. The 2020 rules chose {} by Sharpe ({} a year after 2020, Sharpe {}, {}) and {} by CAGR ({}, Sharpe {}, {}){}. {}{}",
            a.cfg.settings(),
            pct(a.hold.cagr),
            num(a.hold.sharpe),
            ahead(&a.hold, spy),
            b.cfg.settings(),
            pct(b.hold.cagr),
            num(b.hold.sharpe),
            ahead(&b.hold, spy),
            pubf.map_or(String::new(), |p| format!(
                "; the published settings ({}) made {} with a Sharpe of {}",
                p.cfg.settings(),
                pct(p.hold.cagr),
                num(p.hold.sharpe)
            )),
            if b.hold.cagr > spy.cagr && b.hold.sharpe > spy.sharpe {
                if b.hold.max_dd < spy.max_dd {
                    "Spreading the bet across families kept a return lead and gained a Sharpe lead, which the plain ranking did not, with a smaller drawdown than SPY's."
                } else {
                    "Spreading the bet across families kept a return lead and gained a Sharpe lead, which the plain ranking did not."
                }
            } else if b.hold.cagr > spy.cagr {
                "Spreading the bet across families kept a return lead but not a Sharpe lead."
            } else if b.hold.sharpe > spy.sharpe {
                "Spreading the bet across families bought a better Sharpe than SPY at the cost of the return lead."
            } else {
                "Spreading the bet across families gave up the return lead without buying a better Sharpe."
            },
            bl.map_or(String::new(), |l| {
                let two = l.cuts.get(1);
                let semi = l.cuts.last();
                format!(
                    " It is not free of the same names: {}{}. With one held name out at a time it stayed ahead of SPY's return {} of {} times and of its Sharpe {} of {}{}.",
                    two.map_or(String::new(), |c| format!("{} it made {}", c.label, pct(c.hold.cagr))),
                    semi.map_or(String::new(), |c| format!(", {} {} (Sharpe {})", c.label, pct(c.hold.cagr), num(c.hold.sharpe))),
                    l.loso.iter().filter(|c| c.hold.cagr > spy.cagr).count(),
                    l.loso.len(),
                    l.loso.iter().filter(|c| c.hold.sharpe > spy.sharpe).count(),
                    l.loso.len(),
                    if semi.is_some_and(|c| c.hold.cagr <= spy.cagr) {
                        ": it survives losing one name, not losing the semiconductor group"
                    } else {
                        ""
                    }
                )
            })
        );
    }
    if let Some(d) = r.luck.iter().max_by_key(|d| d.k) {
        let base = h.scored.iter().find(|s| s.cfg.id == "zoo:all_eligible");
        let med = q(&d.cagr, 0.5);
        let _ = writeln!(
            md,
            "- **Luck baseline.** Picking {k} rows at random each January from the same eligible pool ({} draws) made a median {} a year after 2020 (middle 90%: {} to {}) with a median Sharpe of {}; {} of draws beat SPY's return and {} its Sharpe. {}{} Percentiles for every method are in the table below.",
            d.cagr.len(),
            pct(med),
            pct(q(&d.cagr, 0.05)),
            pct(q(&d.cagr, 0.95)),
            num(q(&d.sharpe, 0.5)),
            pct(share_above(&d.cagr, spy.cagr)),
            pct(share_above(&d.sharpe, spy.sharpe)),
            if med > spy.cagr {
                "Today's tickers alone beat SPY here, so a return lead by itself says little."
            } else {
                "Random rows from today's tickers mostly trailed SPY's return, so beating it was not automatic; a Sharpe near SPY's was common."
            },
            base.map_or(String::new(), |b| format!(
                " The unranked baseline lands at the {} percentile on CAGR and the {} on Sharpe.",
                nth(percentile(&d.cagr, b.hold.cagr)),
                nth(percentile(&d.sharpe, b.hold.sharpe))
            )),
            k = d.k
        );
        if let Some(l) = ret {
            let d5 = r.luck.iter().find(|x| x.k == l.top_n(h)).unwrap_or(d);
            let _ = writeln!(
                md,
                "- **Where the return choice lands.** Against random {}-row sets it is at the {} percentile on CAGR and the {} on Sharpe (against random {}-row sets: {} and {}). {}",
                d5.k,
                nth(percentile(&d5.cagr, l.hold.cagr)),
                nth(percentile(&d5.sharpe, l.hold.sharpe)),
                d.k,
                nth(percentile(&d.cagr, l.hold.cagr)),
                nth(percentile(&d.sharpe, l.hold.sharpe)),
                if percentile(&d5.cagr, l.hold.cagr) >= 95.0 {
                    "Its return is far out in the tail of chance and its Sharpe is ordinary: the ranking concentrated the money in the few names that went up most, which is what trailing CAGR is built to do, and the leave-out shows those names carry the result. With today's tickers that is survivor bias as much as skill."
                } else {
                    "Its return is within what random row sets reach: the ranking rule is not distinguishable from luck on this holdout."
                }
            );
        }
    }
    md.push_str("- **Read with care.** Leave-out reruns use hindsight on purpose (the top names are the holdout's winners); they show how much one result hangs on a few names, not what a 2020 investor could have known. Every row is still one of today's tickers, so even the random sets carry the survivor bias. The cost model charges changes in target weights only, not the yearly trade back to equal weight after drift, so every method's costs are understated alike.\n\n");

    // ---------- leave-out table
    let _ = writeln!(
        md,
        "### Leave-out: names taken out of the pool, {HOLD_FIRST}-{}\n\nEach cell: CAGR / Sharpe / max drawdown (year-end), {HOLD_FIRST}-{}. A row leaves the pool when the removed names are at least {:.0}% of its symbols (a single-name row or a small basket; a broad basket stays). The rule then picks again from what is left, with the same settings and costs. Top names are the config's own largest profit contributors in the holdout. Semiconductors: {}. SPY: {}.\n",
        h.last,
        h.last,
        DROP_SHARE * 100.0,
        SEMIS.join(", "),
        cell(spy)
    );
    md.push_str("| Config | Role | As run | Without top 1 | Without top 2 | Without top 3 | Without semiconductors (its top names then) | One symbol out: beat SPY CAGR / Sharpe | One symbol out: worst CAGR |\n|---|---|---|---|---|---|---|---|---|\n");
    for l in &r.leave {
        let s = &h.scored[l.idx];
        let c = |k: usize| {
            l.cuts.get(k).map_or("n/a".into(), |c| {
                format!("{} (no {})", cell(&c.hold), c.removed.join(", "))
            })
        };
        let semis = l.cuts.last().map_or("n/a".into(), |c| {
            format!("{} ({})", cell(&c.hold), c.top.join(", "))
        });
        let n = l.loso.len();
        let worst = l
            .loso
            .iter()
            .min_by(|a, b| a.hold.cagr.total_cmp(&b.hold.cagr))
            .map_or("n/a".into(), |w| {
                format!(
                    "{} ({})",
                    pct(w.hold.cagr),
                    w.label.replace("without ", "no ")
                )
            });
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {} | {} | {} | {} / {} of {} | {} |",
            label(s),
            l.role,
            cell(&l.hold),
            c(0),
            c(1),
            c(2),
            semis,
            l.loso.iter().filter(|x| x.hold.cagr > spy.cagr).count(),
            l.loso.iter().filter(|x| x.hold.sharpe > spy.sharpe).count(),
            n,
            worst
        );
    }
    md.push_str("\nEvery rerun: `robust_leaveout.csv`.\n\n");

    // ---------- cost table
    let _ = writeln!(
        md,
        "### Switching costs\n\nThe same picks at {} bps per unit of weight traded (selling one row and buying another trades 2 units; the folds already include each strategy's own trading costs). The 2020 rules are remade at each cost from {}-{DEV_LAST} numbers only. The report's other sections use {:.0} bps.\n",
        COSTS_BPS
            .iter()
            .map(|c| format!("{c:.0}"))
            .collect::<Vec<_>>()
            .join(", "),
        h.first,
        r.cost
    );
    md.push_str("| Cost (bps) | Rule fixed before the run | Chose (in 2020) | 2008-2020 CAGR / Sharpe | 2021-2026 CAGR / Sharpe / max DD | Beat SPY after? |\n|---|---|---|---|---|---|\n");
    for c in &r.costs {
        for ch in &c.choices {
            let (d, hh) = &c.scored[ch.idx];
            let _ = writeln!(
                md,
                "| {:.0} | {} | {} | {} / {} | {} | {} |",
                c.bps,
                ch.rule,
                label(&h.scored[ch.idx]),
                pct(d.cagr),
                num(d.sharpe),
                cell(hh),
                beat_words(hh, spy)
            );
        }
    }
    let _ = writeln!(
        md,
        "\nFixed configs, {HOLD_FIRST}-{} CAGR / Sharpe at each cost (mean yearly turnover in units of weight):\n",
        h.last
    );
    let _ = write!(md, "| Config | Turnover a year |");
    for c in &r.costs {
        let _ = write!(md, " {:.0} bps |", c.bps);
    }
    md.push_str("\n|---|---|");
    for _ in &r.costs {
        md.push_str("---|");
    }
    md.push('\n');
    let mut fixed: Vec<usize> = r.leave.iter().map(|l| l.idx).collect();
    if let Some(c) = h.choices.first() {
        if !fixed.contains(&c.idx) {
            fixed.push(c.idx);
        }
    }
    for i in fixed {
        let _ = write!(
            md,
            "| {} | {:.2} |",
            label(&h.scored[i]),
            mean_turnover(&h.scored[i])
        );
        for c in &r.costs {
            let _ = write!(
                md,
                " {} / {} |",
                pct(c.scored[i].1.cagr),
                num(c.scored[i].1.sharpe)
            );
        }
        md.push('\n');
    }
    md.push_str("\nEvery config at every cost: `robust_costs.csv`.\n\n");

    // ---------- family-balanced
    let _ = writeln!(
        md,
        "### Family-balanced method\n\n{}. Families: trend, momentum, mean reversion, seasonal, risk-managed, allocation, calls† (puts and unclassified strategies left out). It is in the headline table above as a published method and its grid is in `holdout_configs.csv`; the 2020 rules applied to its own {} settings chose:\n",
        study::family_method().name,
        h.scored
            .iter()
            .filter(|s| s.cfg.base == FAMILY_BASE)
            .count()
    );
    md.push_str("| Rule fixed before the run | Chose (in 2020) | 2008-2020 CAGR / Sharpe | 2021-2026 CAGR / Sharpe / max DD | Beat SPY after? |\n|---|---|---|---|---|\n");
    for c in &r.fam {
        let s = &h.scored[c.idx];
        let _ = writeln!(
            md,
            "| {} | {} | {} / {} | {} | {} |",
            c.rule,
            s.cfg.settings(),
            pct(s.dev.cagr),
            num(s.dev.sharpe),
            cell(&s.hold),
            beat_words(&s.hold, spy)
        );
    }
    let _ = writeln!(
        md,
        "| SPY buy-and-hold | | {} / {} | {} | |\n",
        pct(h.spy_dev.cagr),
        num(h.spy_dev.sharpe),
        cell(spy)
    );
    md.push_str(FAMILY_TILT_NOTE);

    // ---------- luck
    let _ = writeln!(
        md,
        "### Luck baseline: random row sets, {HOLD_FIRST}-{}\n\nEach January a random rule draws k rows from the pool the zoo's trailing-CAGR rule ranks ({} eligible rows a year: no puts, runnable, no speculative names, 3 of the last 5 folds), with the same caps (2 per symbol, 3 per strategy), equal weight, {:.0} bps per unit traded; {} draws per k, seed {:#x}.\n",
        h.last,
        r.luck.first().map_or(String::new(), |d| if d.pool.0 == d.pool.1 {
            d.pool.0.to_string()
        } else {
            format!("{} to {}", d.pool.0, d.pool.1)
        }),
        r.cost,
        r.luck.first().map_or(0, |d| d.cagr.len()),
        LUCK_SEED
    );
    md.push_str("| Random rule | CAGR 5% / 25% / 50% / 75% / 95% | Sharpe 5% / 50% / 95% | Median max DD | Draws beating SPY's CAGR | Draws beating SPY's Sharpe |\n|---|---|---|---|---|---|\n");
    for d in &r.luck {
        let _ = writeln!(
            md,
            "| {} random rows a year | {} / {} / {} / {} / {} | {} / {} / {} | {} | {} | {} |",
            d.k,
            pct(q(&d.cagr, 0.05)),
            pct(q(&d.cagr, 0.25)),
            pct(q(&d.cagr, 0.5)),
            pct(q(&d.cagr, 0.75)),
            pct(q(&d.cagr, 0.95)),
            num(q(&d.sharpe, 0.05)),
            num(q(&d.sharpe, 0.5)),
            num(q(&d.sharpe, 0.95)),
            pct(q(&d.max_dd, 0.5)),
            pct(share_above(&d.cagr, spy.cagr)),
            pct(share_above(&d.sharpe, spy.sharpe))
        );
    }
    md.push_str("\nWhere each method lands (percentile among the random draws; 50 = a typical random set):\n\n| Method | Settings | 2021-2026 CAGR | Sharpe |");
    for d in &r.luck {
        let _ = write!(
            md,
            " CAGR pctile vs {k} random | Sharpe pctile vs {k} random |",
            k = d.k
        );
    }
    md.push_str("\n|---|---|---|---|");
    for _ in &r.luck {
        md.push_str("---|---|");
    }
    md.push('\n');
    for (name, set, st) in placed(h, r) {
        let _ = write!(
            md,
            "| {name} | {set} | {} | {} |",
            pct(st.cagr),
            num(st.sharpe)
        );
        for d in &r.luck {
            let _ = write!(
                md,
                " {} | {} |",
                pctl(percentile(&d.cagr, st.cagr)),
                pctl(percentile(&d.sharpe, st.sharpe))
            );
        }
        md.push('\n');
    }
    let _ = write!(
        md,
        "| SPY buy-and-hold | | {} | {} |",
        pct(spy.cagr),
        num(spy.sharpe)
    );
    for d in &r.luck {
        let _ = write!(
            md,
            " {} | {} |",
            pctl(percentile(&d.cagr, spy.cagr)),
            pctl(percentile(&d.sharpe, spy.sharpe))
        );
    }
    md.push_str("\n\nDistributions and percentiles: `robust_luck.csv`.\n\n");
    md
}

// ------------------------------------------------------------------ files

pub fn leaveout_csv(r: &Robust, h: &Holdout) -> String {
    let mut s = String::from(
        "config,role,cut,removed,hold_cagr,hold_sharpe,hold_max_dd,beat_spy_cagr,beat_spy_sharpe\n",
    );
    let spy = &h.spy_hold;
    for l in &r.leave {
        let id = &h.scored[l.idx].cfg.id;
        let mut row = |cutname: &str, removed: &str, p: &PeriodStats| {
            let _ = writeln!(
                s,
                "{id},{},{},{},{:.4},{:.3},{:.4},{},{}",
                l.role.replace(',', ";"),
                cutname.replace(',', ";"),
                removed,
                p.cagr,
                p.sharpe,
                p.max_dd,
                p.cagr > spy.cagr,
                p.sharpe > spy.sharpe
            );
        };
        row("as run", "", &l.hold);
        for c in l.cuts.iter().chain(&l.loso) {
            row(&c.label, &c.removed.join("+"), &c.hold);
        }
    }
    s
}

pub fn costs_csv(r: &Robust, h: &Holdout) -> String {
    let mut s = String::from("cost_bps,config,dev_cagr,dev_sharpe,hold_cagr,hold_sharpe,hold_max_dd,mean_turnover,chosen_by\n");
    let turn: Vec<f64> = h.scored.iter().map(mean_turnover).collect();
    for c in &r.costs {
        for (i, (d, hh)) in c.scored.iter().enumerate() {
            let by: Vec<&str> = c
                .choices
                .iter()
                .filter(|x| x.idx == i)
                .map(|x| x.rule)
                .collect();
            let _ = writeln!(
                s,
                "{:.0},{},{:.4},{:.3},{:.4},{:.3},{:.4},{:.3},{}",
                c.bps,
                h.scored[i].cfg.id,
                d.cagr,
                d.sharpe,
                hh.cagr,
                hh.sharpe,
                hh.max_dd,
                turn[i],
                by.join(" / ").replace(',', ";")
            );
        }
    }
    s
}

pub fn luck_csv(r: &Robust, h: &Holdout) -> String {
    let mut s = String::from("kind,name,settings,k,hold_cagr,hold_sharpe,cagr_pctile,sharpe_pctile,p05,p25,p50,p75,p95\n");
    for d in &r.luck {
        for (stat, v) in [
            ("cagr", &d.cagr),
            ("sharpe", &d.sharpe),
            ("max_dd", &d.max_dd),
        ] {
            let _ = writeln!(
                s,
                "random,{stat} of {} draws,,{},,,,,{:.4},{:.4},{:.4},{:.4},{:.4}",
                v.len(),
                d.k,
                q(v, 0.05),
                q(v, 0.25),
                q(v, 0.5),
                q(v, 0.75),
                q(v, 0.95)
            );
        }
    }
    let mut rows = placed(h, r);
    rows.push(("SPY buy-and-hold".into(), String::new(), h.spy_hold));
    for (name, set, st) in rows {
        for d in &r.luck {
            let _ = writeln!(
                s,
                "method,{},{},{},{:.4},{:.3},{:.1},{:.1},,,,,",
                name.replace(',', ";"),
                set.replace(',', ";"),
                d.k,
                st.cagr,
                st.sharpe,
                percentile(&d.cagr, st.cagr),
                percentile(&d.sharpe, st.sharpe)
            );
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_rule_keeps_broad_baskets() {
        let one: HashSet<&str> = ["NVDA"].into_iter().collect();
        assert!(dropped("NVDA", &one));
        assert!(dropped("NVDA+AMD+AGG", &one));
        assert!(dropped("SPY+QQQ+IWM+NVDA+DIA", &one));
        assert!(!dropped(
            "AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX",
            &one
        ));
        assert!(!dropped("MU", &one));
        let semis: HashSet<&str> = SEMIS.into_iter().collect();
        assert!(dropped(
            "AAPL+MSFT+NVDA+GOOGL+AMZN+META+TSLA+AMD+AVGO+NFLX",
            &semis
        ));
        assert!(!dropped("SPY+QQQ", &semis));
    }

    #[test]
    fn percentiles_count_ties_half() {
        let v = [1.0, 2.0, 2.0, 3.0];
        assert!((percentile(&v, 2.0) - 50.0).abs() < 1e-12);
        assert!((percentile(&v, 0.0) - 0.0).abs() < 1e-12);
        assert!((percentile(&v, 9.0) - 100.0).abs() < 1e-12);
        assert!((share_above(&v, 2.0) - 0.25).abs() < 1e-12);
    }
}
