//! `bm-lab fold-blend`: proof-of-profit evidence for blend mode from the lab's real
//! walk-forward results (`docs/lab/*_folds.csv`), with no new market data.
//!
//! Each row of those files is one strategy on one symbol (or basket) over one yearly
//! out-of-sample fold: the lab tuned the strategy on the years before and recorded what the
//! chosen settings returned in the fold. Here, for each calendar year, a blend picks strategy
//! x symbol rows using only folds that ended before that year started (walk-forward), holds
//! them in equal shares for the year and rebalances at the next year. Strategies that trade
//! puts are excluded ([`bm_blend::uses_puts`]). The result is compared with SPY buy-and-hold
//! over the same years.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bm_backtest::{catalog, StrategyCategory};

use crate::proof::{day_of, parse_ymd, pct, period_stats, svg_chart, Line, PeriodStats};

/// One calendar-aligned fold of one strategy x symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct FoldRec {
    pub group: String,
    pub strategy: String,
    pub symbols: String,
    pub start: String,
    pub end: String,
    pub year: i64,
    /// The fold ends before its calendar year does (the last, incomplete year of data).
    pub partial: bool,
    pub ret: f64,
    pub bh: f64,
    pub cfg: String,
    pub trades: u64,
}

impl FoldRec {
    pub fn key(&self) -> String {
        format!("{} on {}", self.strategy, self.symbols)
    }
}

#[derive(Debug, Default)]
pub struct Loaded {
    pub recs: Vec<FoldRec>,
    pub files: Vec<String>,
    pub rows: usize,
    pub duplicates: usize,
    /// Rows whose fold does not line up with a calendar year (late listings, baskets whose
    /// folds start in another month): left out, by strategy.
    pub misaligned: BTreeMap<String, usize>,
    pub bad: usize,
}

pub const HEADER: &str = "group,strategy,symbols,score,fold,oos_start,oos_end,chosen_cfg,is_score,oos_score,oos_return,bh_return,default_return,oos_trades";

/// The calendar year a fold covers: it starts in the first ten days of January and ends in
/// the first ten days of the next January (or, for the last fold of the data, from November
/// on in the same year).
pub fn calendar_year(start: &str, end: &str) -> Option<(i64, bool)> {
    let (sy, sm, sd) = parse_ymd(start)?;
    let (ey, em, ed) = parse_ymd(end)?;
    if sm != 1 || sd > 10 {
        return None;
    }
    if ey == sy + 1 && em == 1 && ed <= 10 {
        Some((sy, false))
    } else if ey == sy && em >= 11 {
        Some((sy, true))
    } else {
        None
    }
}

/// Add the rows of one `*_folds.csv` text. Rows seen before (same strategy, symbols and
/// fold start, e.g. AAPL in both `tech` and `highvol`) are counted once.
pub fn parse_folds(text: &str, out: &mut Loaded, seen: &mut HashSet<String>) {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(HEADER) {
        out.bad += 1;
        return;
    }
    for line in lines.filter(|l| !l.trim().is_empty()) {
        out.rows += 1;
        let f: Vec<&str> = line.split(',').collect();
        if f.len() != 14 {
            out.bad += 1;
            continue;
        }
        let (Ok(ret), Ok(bh)) = (f[10].parse::<f64>(), f[11].parse::<f64>()) else {
            out.bad += 1;
            continue;
        };
        if !(ret.is_finite() && bh.is_finite() && ret > -1.0 - 1e-9) {
            out.bad += 1;
            continue;
        }
        let Some((year, partial)) = calendar_year(f[5], f[6]) else {
            *out.misaligned.entry(f[1].to_string()).or_default() += 1;
            continue;
        };
        if !seen.insert(format!("{}|{}|{}", f[1], f[2], f[5])) {
            out.duplicates += 1;
            continue;
        }
        out.recs.push(FoldRec {
            group: f[0].to_string(),
            strategy: f[1].to_string(),
            symbols: f[2].to_string(),
            start: f[5].to_string(),
            end: f[6].to_string(),
            year,
            partial,
            ret: ret.max(-1.0),
            bh,
            cfg: f[7].to_string(),
            trades: f[13].trim().parse().unwrap_or(0),
        });
    }
}

/// Every `*_folds.csv` in `dir`, sorted by name.
pub fn load_dir(dir: &Path) -> Result<Loaded, String> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with("_folds.csv"))
        })
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("no *_folds.csv in {}", dir.display()));
    }
    let mut out = Loaded::default();
    let mut seen = HashSet::new();
    for p in &files {
        let text = std::fs::read_to_string(p).map_err(|e| format!("read {}: {e}", p.display()))?;
        parse_folds(&text, &mut out, &mut seen);
        out.files.push(
            p.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// Compound annual return over the trailing folds.
    TrailingCagr,
    /// Mean over standard deviation of the trailing folds' returns.
    TrailingSharpe,
    /// No ranking: every eligible row, equal weight (the "did selection help?" baseline).
    All,
}

/// A blend recipe. Fixed before the first run; not tuned on the results.
#[derive(Debug, Clone, PartialEq)]
pub struct Variant {
    pub id: &'static str,
    pub name: &'static str,
    pub rank: Rank,
    /// Rows held each year (ignored by `All`).
    pub top: usize,
    /// Trailing folds the score reads.
    pub lookback: usize,
    /// Prior folds a row needs before it can be picked.
    pub min_history: usize,
    pub max_per_symbol: usize,
    pub max_per_strategy: usize,
    /// Allow option strategies (synthetic option prices; never puts).
    pub options: bool,
}

pub fn variants() -> Vec<Variant> {
    vec![
        Variant {
            id: "aggressive",
            name: "Aggressive (top 5 by trailing CAGR)",
            rank: Rank::TrailingCagr,
            top: 5,
            lookback: 5,
            min_history: 3,
            max_per_symbol: 2,
            max_per_strategy: 2,
            options: true,
        },
        Variant {
            id: "balanced",
            name: "Balanced (top 10 by trailing Sharpe)",
            rank: Rank::TrailingSharpe,
            top: 10,
            lookback: 5,
            min_history: 3,
            max_per_symbol: 1,
            max_per_strategy: 2,
            options: true,
        },
        Variant {
            id: "aggressive_stock_only",
            name: "Aggressive, stock strategies only",
            rank: Rank::TrailingCagr,
            top: 5,
            lookback: 5,
            min_history: 3,
            max_per_symbol: 2,
            max_per_strategy: 2,
            options: false,
        },
        Variant {
            id: "all_eligible",
            name: "Every eligible row, equal weight",
            rank: Rank::All,
            top: usize::MAX,
            lookback: 5,
            min_history: 3,
            max_per_symbol: usize::MAX,
            max_per_strategy: usize::MAX,
            options: true,
        },
    ]
}

/// Trailing score of a row's prior returns, oldest first.
pub fn score(rank: Rank, prior: &[f64]) -> f64 {
    let n = prior.len() as f64;
    if prior.is_empty() {
        return f64::NEG_INFINITY;
    }
    match rank {
        Rank::TrailingCagr => {
            let g: f64 = prior.iter().map(|r| (1.0 + r).max(0.0)).product();
            g.powf(1.0 / n) - 1.0
        }
        Rank::TrailingSharpe => {
            let mean = prior.iter().sum::<f64>() / n;
            let sd = if prior.len() > 1 {
                (prior.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
            } else {
                0.0
            };
            // A floor so a row that barely traded does not rank on a near-zero spread.
            mean / sd.max(0.05)
        }
        Rank::All => 0.0,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pick {
    pub rec: FoldRec,
    pub weight: f64,
    pub score: f64,
    pub history: usize,
    pub options: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearResult {
    pub year: i64,
    pub start: String,
    pub end: String,
    pub partial: bool,
    /// Net of the rebalancing cost.
    pub ret: f64,
    pub cost: f64,
    pub spy: f64,
    pub picks: Vec<Pick>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VariantResult {
    pub variant: Variant,
    pub years: Vec<YearResult>,
}

/// SPY's buy-and-hold return and dates for each calendar year (from any SPY row).
pub fn spy_years(recs: &[FoldRec]) -> BTreeMap<i64, (f64, String, String, bool)> {
    let mut m = BTreeMap::new();
    for r in recs.iter().filter(|r| r.symbols == "SPY") {
        m.entry(r.year)
            .or_insert((r.bh, r.start.clone(), r.end.clone(), r.partial));
    }
    m
}

/// Catalog ids of option strategies (synthetic option prices).
pub fn option_ids() -> HashSet<String> {
    catalog()
        .into_iter()
        .filter(|i| i.category == StrategyCategory::Options || i.synthetic_options)
        .map(|i| i.id)
        .collect()
}

/// The picks for `year`: only rows of earlier years that ended by the time `year` starts.
pub fn select(
    v: &Variant,
    year: i64,
    by_key: &HashMap<String, Vec<&FoldRec>>,
    options: &HashSet<String>,
) -> Vec<Pick> {
    let mut cands: Vec<Pick> = Vec::new();
    for recs in by_key.values() {
        let Some(now) = recs.iter().find(|r| r.year == year) else {
            continue;
        };
        if bm_blend::uses_puts(&now.strategy) {
            continue;
        }
        let is_opt = options.contains(&now.strategy);
        if is_opt && !v.options {
            continue;
        }
        let start = day_of(&now.start).unwrap_or(i64::MIN);
        let mut prior: Vec<&FoldRec> = recs
            .iter()
            .filter(|r| {
                r.year < year
                    && r.year >= year - v.lookback as i64
                    && !r.partial
                    && day_of(&r.end).unwrap_or(i64::MAX) <= start
            })
            .copied()
            .collect();
        prior.sort_by_key(|r| r.year);
        if prior.len() < v.min_history {
            continue;
        }
        let rets: Vec<f64> = prior.iter().map(|r| r.ret).collect();
        cands.push(Pick {
            rec: (*now).clone(),
            weight: 0.0,
            score: score(v.rank, &rets),
            history: prior.len(),
            options: is_opt,
        });
    }
    cands.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.rec.key().cmp(&b.rec.key()))
    });
    let (mut per_sym, mut per_strat): (HashMap<String, usize>, HashMap<String, usize>) =
        Default::default();
    let mut out = Vec::new();
    for c in cands {
        if out.len() >= v.top {
            break;
        }
        let s = per_sym.entry(c.rec.symbols.clone()).or_default();
        let t = per_strat.entry(c.rec.strategy.clone()).or_default();
        if *s >= v.max_per_symbol || *t >= v.max_per_strategy {
            continue;
        }
        *s += 1;
        *t += 1;
        out.push(c);
    }
    let w = 1.0 / out.len().max(1) as f64;
    for p in &mut out {
        p.weight = w;
    }
    out
}

/// Run every variant over the years where all of them can pick and SPY has a row.
pub fn run(recs: &[FoldRec], vs: &[Variant], cost_bps: f64) -> Result<Vec<VariantResult>, String> {
    let spy = spy_years(recs);
    if spy.is_empty() {
        return Err("no SPY rows: cannot compare with buy-and-hold".into());
    }
    let mut by_key: HashMap<String, Vec<&FoldRec>> = HashMap::new();
    for r in recs {
        by_key.entry(r.key()).or_default().push(r);
    }
    let options = option_ids();
    let years: Vec<i64> = spy.keys().copied().collect();
    // Picks for every year and variant, then keep the years where every variant can pick.
    let picks: Vec<Vec<Vec<Pick>>> = vs
        .iter()
        .map(|v| {
            years
                .iter()
                .map(|y| select(v, *y, &by_key, &options))
                .collect()
        })
        .collect();
    let first = (0..years.len())
        .find(|&k| picks.iter().all(|p| !p[k].is_empty()))
        .ok_or("no year where every blend has a pick")?;
    let mut out = Vec::new();
    for (v, p) in vs.iter().zip(picks) {
        let mut prev: HashMap<String, f64> = HashMap::new();
        let mut yrs = Vec::new();
        for (k, picks) in p.into_iter().enumerate().skip(first) {
            if picks.is_empty() {
                return Err(format!("{}: no pick in {}", v.id, years[k]));
            }
            let (bh, start, end, partial) = spy[&years[k]].clone();
            let now: HashMap<String, f64> = picks.iter().map(|p| (p.rec.key(), p.weight)).collect();
            // Weight moved in and out (cash at the start).
            let keys: HashSet<&String> = now.keys().chain(prev.keys()).collect();
            let turnover: f64 = keys
                .iter()
                .map(|k| (now.get(*k).unwrap_or(&0.0) - prev.get(*k).unwrap_or(&0.0)).abs())
                .sum();
            let cost = turnover * cost_bps / 10_000.0;
            let gross: f64 = picks.iter().map(|p| p.weight * p.rec.ret).sum();
            yrs.push(YearResult {
                year: years[k],
                start,
                end,
                partial,
                ret: (1.0 + gross) * (1.0 - cost) - 1.0,
                cost,
                spy: bh,
                picks,
            });
            prev = now;
        }
        out.push(VariantResult {
            variant: v.clone(),
            years: yrs,
        });
    }
    Ok(out)
}

fn years_between(a: &str, b: &str) -> f64 {
    match (day_of(a), day_of(b)) {
        (Some(x), Some(y)) => (y - x) as f64 / 365.25,
        _ => 0.0,
    }
}

impl VariantResult {
    pub fn stats(&self) -> PeriodStats {
        let rets: Vec<f64> = self.years.iter().map(|y| y.ret).collect();
        self.curve_stats(&rets)
    }

    pub fn spy_stats(&self) -> PeriodStats {
        let rets: Vec<f64> = self.years.iter().map(|y| y.spy).collect();
        self.curve_stats(&rets)
    }

    fn curve_stats(&self, rets: &[f64]) -> PeriodStats {
        let full: Vec<bool> = self.years.iter().map(|y| !y.partial).collect();
        let span = match (self.years.first(), self.years.last()) {
            (Some(a), Some(b)) => years_between(&a.start, &b.end),
            _ => 0.0,
        };
        period_stats(rets, &full, span)
    }

    /// Sum over years of weight x return, by strategy (or by row with `by_row`), largest first.
    pub fn contributions(&self, by_row: bool) -> Vec<(String, f64, usize)> {
        let mut m: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        for y in &self.years {
            for p in &y.picks {
                let k = if by_row {
                    p.rec.key()
                } else {
                    p.rec.strategy.clone()
                };
                let e = m.entry(k).or_default();
                e.0 += p.weight * p.rec.ret;
                e.1 += 1;
            }
        }
        let mut v: Vec<(String, f64, usize)> = m.into_iter().map(|(k, (c, n))| (k, c, n)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        v
    }

    pub fn period(&self) -> String {
        match (self.years.first(), self.years.last()) {
            (Some(a), Some(b)) => format!("{} to {}", a.start, b.end),
            _ => String::new(),
        }
    }
}

// ------------------------------------------------------------------ report

fn equity_csv(res: &[VariantResult]) -> String {
    let mut s = String::from("year,start,end,partial,spy_return");
    for r in res {
        let _ = write!(s, ",{}_return", r.variant.id);
    }
    s.push_str(",spy_equity");
    for r in res {
        let _ = write!(s, ",{}_equity", r.variant.id);
    }
    s.push('\n');
    let n = res[0].years.len();
    let _ = write!(s, "start,{},,,", res[0].years[0].start);
    s.push_str(&",".repeat(res.len()));
    s.push_str(",1.0000");
    for _ in res {
        s.push_str(",1.0000");
    }
    s.push('\n');
    let mut eq = vec![1.0; res.len() + 1];
    for k in 0..n {
        let y = &res[0].years[k];
        let _ = write!(
            s,
            "{},{},{},{},{:.4}",
            y.year, y.start, y.end, y.partial, y.spy
        );
        for r in res {
            let _ = write!(s, ",{:.4}", r.years[k].ret);
        }
        eq[0] *= 1.0 + y.spy;
        let _ = write!(s, ",{:.4}", eq[0]);
        for (i, r) in res.iter().enumerate() {
            eq[i + 1] *= 1.0 + r.years[k].ret;
            let _ = write!(s, ",{:.4}", eq[i + 1]);
        }
        s.push('\n');
    }
    s
}

fn picks_csv(res: &[VariantResult]) -> String {
    let mut s = String::from(
        "variant,year,strategy,symbols,group,options,weight,trailing_score,prior_folds,return,contribution,chosen_cfg,trades\n",
    );
    for r in res.iter().filter(|r| r.variant.rank != Rank::All) {
        for y in &r.years {
            for p in &y.picks {
                let _ = writeln!(
                    s,
                    "{},{},{},{},{},{},{:.4},{:.4},{},{:.4},{:.4},{},{}",
                    r.variant.id,
                    y.year,
                    p.rec.strategy,
                    p.rec.symbols,
                    p.rec.group,
                    p.options,
                    p.weight,
                    p.score,
                    p.history,
                    p.rec.ret,
                    p.weight * p.rec.ret,
                    p.rec.cfg,
                    p.rec.trades
                );
            }
        }
    }
    s
}

fn chart(res: &[VariantResult]) -> String {
    let mut labels = vec![res[0].years[0].start[..4].to_string()];
    labels.extend(res[0].years.iter().map(|y| {
        if y.partial {
            y.end.clone()
        } else {
            format!("{}", y.year + 1)
        }
    }));
    let curve = |rets: Vec<f64>| {
        let mut v = vec![1.0];
        for r in rets {
            let e = v[v.len() - 1] * (1.0 + r);
            v.push(e);
        }
        v
    };
    let mut lines: Vec<Line> = res
        .iter()
        .filter(|r| r.variant.rank != Rank::All)
        .map(|r| Line {
            name: r.variant.id.replace('_', " "),
            values: curve(r.years.iter().map(|y| y.ret).collect()),
        })
        .collect();
    lines.push(Line {
        name: "SPY buy-and-hold".into(),
        values: curve(res[0].years.iter().map(|y| y.spy).collect()),
    });
    svg_chart(
        &format!(
            "Fold blends vs SPY, {} (yearly, walk-forward picks)",
            res[0].period()
        ),
        &labels,
        &lines,
    )
}

fn row(name: &str, s: &PeriodStats) -> String {
    format!(
        "| {name} | {} | {} | {:.2} | {} | {} | {} |\n",
        pct(s.total),
        pct(s.cagr),
        s.sharpe,
        pct(s.max_dd),
        pct(s.best),
        pct(s.worst)
    )
}

/// The headline lines, as printed at the top of `proof.md`.
pub fn headline(res: &[VariantResult]) -> String {
    let spy = res[0].spy_stats();
    let mut s = String::new();
    for r in res.iter().filter(|r| r.variant.rank != Rank::All).take(2) {
        let b = r.stats();
        let top: Vec<String> = r
            .contributions(false)
            .into_iter()
            .take(3)
            .map(|(k, c, _)| format!("{k} ({:+.0} pts)", c * 100.0))
            .collect();
        let _ = writeln!(
            s,
            "- **{}**, {}: total {} vs SPY {}; CAGR {} vs {}; Sharpe {:.2} vs {:.2}; max drawdown {} vs {} (year-end); {} of {} years ahead of SPY. Top contributors: {}.",
            r.variant.name,
            r.period(),
            pct(b.total),
            pct(spy.total),
            pct(b.cagr),
            pct(spy.cagr),
            b.sharpe,
            spy.sharpe,
            pct(b.max_dd),
            pct(spy.max_dd),
            r.years.iter().filter(|y| y.ret > y.spy).count(),
            r.years.len(),
            top.join(", ")
        );
    }
    s
}

fn verdict(res: &[VariantResult]) -> String {
    let spy = res[0].spy_stats();
    let mut s = String::new();
    for r in res {
        let b = r.stats();
        let cagr = if b.cagr > spy.cagr { "beat" } else { "lost to" };
        let sharpe = if b.sharpe > spy.sharpe {
            "higher"
        } else {
            "lower"
        };
        let dd = if b.max_dd > spy.max_dd {
            "deeper"
        } else {
            "shallower"
        };
        let _ = writeln!(
            s,
            "- {}: {cagr} SPY on CAGR ({} vs {}), {sharpe} Sharpe ({:.2} vs {:.2}), {dd} year-end drawdown ({} vs {}).",
            r.variant.name,
            pct(b.cagr),
            pct(spy.cagr),
            b.sharpe,
            spy.sharpe,
            pct(b.max_dd),
            pct(spy.max_dd)
        );
    }
    s
}

pub fn proof_md(res: &[VariantResult], loaded: &Loaded, cost_bps: f64, command: &str) -> String {
    let spy = res[0].spy_stats();
    let first = &res[0].years[0];
    let last = &res[0].years[res[0].years.len() - 1];
    let mut md = String::from(
        "# Blend mode: proof-of-profit evidence from the lab's walk-forward folds\n\n",
    );
    let _ = write!(
        md,
        "Generated by `{command}`. Do not edit by hand; rerun the command.\n\n\
         **Backtests and paper results do not guarantee live returns.** Everything below is a \
         historical simulation with the biases listed under Caveats; it can and does differ \
         from what real money would have earned.\n\n## Headline\n\n{}\n",
        headline(res)
    );
    let _ = write!(
        md,
        "Test period: {} to {} ({:.1} years, {} calendar years{}). Yearly rebalancing; \
         each year's picks use only folds that ended before that year began.\n\n",
        first.start,
        last.end,
        spy.years,
        res[0].years.len(),
        if last.partial {
            "; the last year is partial"
        } else {
            ""
        }
    );
    md.push_str("## Results\n\n| Blend | Total return | CAGR | Sharpe (annual) | Max drawdown (year-end) | Best year | Worst year |\n|---|---|---|---|---|---|---|\n");
    for r in res {
        md.push_str(&row(r.variant.name, &r.stats()));
    }
    md.push_str(&row("SPY buy-and-hold", &spy));
    let _ = write!(md, "\n{}", verdict(res));
    let cagrs: Vec<f64> = res.iter().map(|r| r.stats().cagr).collect();
    let (lo, hi) = cagrs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
            (a.min(*x), b.max(*x))
        });
    let _ = writeln!(
        md,
        "- Across the {} recipes CAGR runs from {} to {}. Small changes to a recipe move the result by points a year, so read the spread, not the best line, as the evidence.\n",
        res.len(),
        pct(lo),
        pct(hi)
    );
    md.push_str("![equity](equity.svg)\n\nCurves in `equity.csv`, every pick in `picks.csv`.\n\n## Year by year\n\n| Year | SPY |");
    for r in res {
        let _ = write!(md, " {} |", r.variant.id.replace('_', " "));
    }
    md.push_str("\n|---|---|");
    md.push_str(&"---|".repeat(res.len()));
    md.push('\n');
    for (k, y) in res[0].years.iter().enumerate() {
        let _ = write!(
            md,
            "| {}{} | {} |",
            y.year,
            if y.partial {
                " (to ".to_string() + &y.end + ")"
            } else {
                String::new()
            },
            pct(y.spy)
        );
        for r in res {
            let _ = write!(md, " {} |", pct(r.years[k].ret));
        }
        md.push('\n');
    }
    for r in res.iter().filter(|r| r.variant.rank != Rank::All) {
        let _ = write!(
            md,
            "\n## Contribution: {}\n\nSum over years of weight x that year's return, in percentage points of yearly return (they add up to the sum of the blend's yearly returns, not to its compounded total).\n\n| Strategy | Contribution | Picks |\n|---|---|---|\n",
            r.variant.name
        );
        let c = r.contributions(false);
        for (k, v, n) in &c {
            let _ = writeln!(md, "| {k} | {:+.1} pts | {n} |", v * 100.0);
        }
        md.push_str("\nLargest single rows (strategy on symbol):\n\n| Row | Contribution | Years held |\n|---|---|---|\n");
        let rows = r.contributions(true);
        for (k, v, n) in rows.iter().take(8) {
            let _ = writeln!(md, "| {k} | {:+.1} pts | {n} |", v * 100.0);
        }
        if rows.len() > 8 {
            for (k, v, n) in rows.iter().rev().take(3) {
                let _ = writeln!(md, "| {k} (worst) | {:+.1} pts | {n} |", v * 100.0);
            }
        }
    }
    md.push_str("\n## Method\n\n");
    let _ = writeln!(
        md,
        "- Source: {} real walk-forward result files from earlier lab runs on Yahoo daily data ({}). {} rows read; {} kept as calendar-year folds, {} duplicates dropped (the same row in two universes), {} rows whose folds do not line up with calendar years left out (late listings, and baskets/pairs whose folds start in another month), {} unreadable.",
        loaded.files.len(),
        loaded.files.join(", "),
        loaded.rows,
        loaded.recs.len(),
        loaded.duplicates,
        loaded.misaligned.values().sum::<usize>(),
        loaded.bad
    );
    let kept: HashSet<&str> = loaded.recs.iter().map(|r| r.strategy.as_str()).collect();
    let gone: Vec<&str> = loaded
        .misaligned
        .keys()
        .map(String::as_str)
        .filter(|k| !kept.contains(k))
        .collect();
    if !gone.is_empty() {
        let _ = writeln!(
            md,
            "- Strategies with no calendar-year folds, so absent from every blend: {}.",
            gone.join(", ")
        );
    }
    md.push_str("- Each row's return is already out of sample: the lab chose that strategy's settings on the three years before the fold (by Sharpe) and recorded the fold's return after costs (commission, per-symbol slippage tier, option commission and half-spread). Idle cash earns the engine's cash yield.\n");
    md.push_str("- Strategies that buy or sell puts are excluded (`bm_blend::uses_puts`). Option strategies left (covered calls, long calls, call spreads, ...) use synthetic Black-Scholes prices; the stock-only variant shows the result without them.\n");
    for v in res.iter().map(|r| &r.variant) {
        let rank = match v.rank {
            Rank::TrailingCagr => format!(
                "ranked by compound return over the last {} folds",
                v.lookback
            ),
            Rank::TrailingSharpe => format!(
                "ranked by mean/stdev of the last {} folds' returns (stdev floored at 5%)",
                v.lookback
            ),
            Rank::All => "every eligible row, no ranking".into(),
        };
        let caps = if v.rank == Rank::All {
            String::new()
        } else {
            format!(
                ", top {}, at most {} per symbol and {} per strategy",
                v.top, v.max_per_symbol, v.max_per_strategy
            )
        };
        let _ = writeln!(
            md,
            "- {}: {rank}{caps}; a row needs {} prior full folds; {}.",
            v.name,
            v.min_history,
            if v.options {
                "stock and non-put option strategies"
            } else {
                "stock strategies only"
            }
        );
    }
    let _ = writeln!(
        md,
        "- Equal weights, rebalanced once a year at the fold boundary; {cost_bps:.0} bps charged on every unit of weight moved. These recipes were fixed before the first run and not tuned on these results.\n\
         - Sharpe is the mean of the full calendar years' returns over their standard deviation, with no cash yield subtracted (the same for SPY), so it is not comparable with daily Sharpe ratios. The partial last year counts in the curve, total and CAGR but not in Sharpe.\n\
         - Benchmark: SPY buy-and-hold over the same folds (dividends included through adjusted prices)."
    );
    md.push_str("\n## Caveats\n\n");
    md.push_str("- **Backtests and paper results do not guarantee live returns.**\n");
    md.push_str("- Survivorship bias: the universes are today's tickers, including names that became famous because they went up (NVDA, TSLA, MARA, MSTR, COIN, ...). A blend that ranks on trailing return will find those names; nobody could have listed them in 2005. A row is also only eligible in a year if the lab has that year's fold, which needs the symbol to have traded through the whole year (delisted names never appear). Treat every number here as optimistic.\n");
    md.push_str("- Yearly granularity: the year-end drawdown understates the drawdown inside each year, which for concentrated high-beta picks can be far deeper (intra-year falls of 50% or more are common for these names).\n");
    md.push_str("- Selection on selection: each fold return is itself the out-of-sample result of a tuned configuration, and the blend then picks the rows that did best. Both steps use only past data, but thousands of rows were available to pick from, and luck that persists for a few years looks like skill.\n");
    md.push_str("- Option strategies use model prices (no historical option chains), and every fold assumes fills at the modelled spread.\n");
    md.push_str("- No taxes, no borrowing, no capacity limits; equal-weight shares are reset each January only.\n");
    md
}

const USAGE: &str =
    "usage: bm-lab fold-blend [--lab docs/lab] [--out docs/lab/blend-proof] [--cost-bps 10]";

/// `bm-lab fold-blend`.
pub fn main(args: &[String]) -> Result<(), String> {
    let mut lab = PathBuf::from("docs/lab");
    let mut out = PathBuf::from("docs/lab/blend-proof");
    let mut cost_bps = 10.0;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--lab" => lab = PathBuf::from(val()?),
            "--out" => out = PathBuf::from(val()?),
            "--cost-bps" => {
                cost_bps = val()?
                    .parse()
                    .ok()
                    .filter(|x: &f64| x.is_finite() && *x >= 0.0)
                    .ok_or("bad --cost-bps")?
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            x => return Err(format!("unknown argument '{x}'\n{USAGE}")),
        }
    }
    let loaded = load_dir(&lab)?;
    let res = run(&loaded.recs, &variants(), cost_bps)?;
    std::fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let command = if cost_bps == 10.0 {
        "bm-lab fold-blend".to_string()
    } else {
        format!("bm-lab fold-blend --cost-bps {cost_bps}")
    };
    crate::cli::write(
        &out.join("proof.md"),
        &proof_md(&res, &loaded, cost_bps, &command),
    )?;
    crate::cli::write(&out.join("equity.csv"), &equity_csv(&res))?;
    crate::cli::write(&out.join("picks.csv"), &picks_csv(&res))?;
    crate::cli::write(&out.join("equity.svg"), &chart(&res))?;
    print!("{}", headline(&res));
    eprintln!(
        "wrote {}/{{proof.md,equity.csv,equity.svg,picks.csv}}",
        out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny folds file: SPY plus three strategies over 2010-2015 (2015 partial).
    fn csv() -> String {
        let mut s = format!("{HEADER}\n");
        let years = [2010, 2011, 2012, 2013, 2014, 2015];
        let row = |s: &mut String, strat: &str, sym: &str, y: i64, r: f64, bh: f64| {
            let end = if y == 2015 {
                "2015-12-08".to_string()
            } else {
                format!("{}-01-04", y + 1)
            };
            let _ = writeln!(
                s,
                ",{strat},{sym},sharpe,1,{y}-01-04,{end},default,1.0,1.0,{r},{bh},{r},3"
            );
        };
        for (k, y) in years.iter().enumerate() {
            row(&mut s, "golden_cross", "SPY", *y, 0.05, 0.10);
            // Winner early, loser late: a trailing ranker must not see the future.
            let w = if k < 4 { 0.50 } else { -0.40 };
            row(&mut s, "macd", "NVDA", *y, w, 0.3);
            row(&mut s, "rsi2", "QQQ", *y, 0.02, 0.12);
            // A put strategy with the best returns: must never be picked.
            row(&mut s, "cash_secured_put", "QQQ", *y, 2.0, 0.12);
        }
        // Misaligned fold (late listing) and a duplicate of an existing row.
        let _ = writeln!(
            s,
            ",macd,COIN,sharpe,1,2021-04-15,2022-04-14,default,1,1,0.3,0.1,0.3,2"
        );
        let _ = writeln!(
            s,
            ",rsi2,QQQ,sharpe,1,2010-01-04,2011-01-04,default,1,1,0.02,0.12,0.02,3"
        );
        s
    }

    fn load() -> Loaded {
        let mut l = Loaded::default();
        parse_folds(&csv(), &mut l, &mut HashSet::new());
        l
    }

    #[test]
    fn parses_aligns_and_dedups() {
        let l = load();
        assert_eq!(l.duplicates, 1);
        assert_eq!(l.misaligned.get("macd"), Some(&1));
        assert_eq!(l.recs.len(), 24);
        assert!(l.recs.iter().filter(|r| r.year == 2015).all(|r| r.partial));
        assert_eq!(
            calendar_year("2008-01-04", "2009-01-05"),
            Some((2008, false))
        );
        assert_eq!(calendar_year("2008-09-29", "2009-09-29"), None);
    }

    fn top1() -> Variant {
        Variant {
            id: "t",
            name: "t",
            rank: Rank::TrailingCagr,
            top: 1,
            lookback: 5,
            min_history: 3,
            max_per_symbol: 1,
            max_per_strategy: 1,
            options: true,
        }
    }

    #[test]
    fn picks_use_only_past_folds_and_never_puts() {
        let l = load();
        let res = run(&l.recs, &[top1()], 0.0).unwrap();
        let r = &res[0];
        // Three prior folds needed: the first blend year is 2013.
        assert_eq!(r.years[0].year, 2013);
        for y in &r.years {
            assert_eq!(y.picks.len(), 1);
            assert!(!bm_blend::uses_puts(&y.picks[0].rec.strategy));
        }
        // 2013 and 2014 pick NVDA macd on its 2010-2012 record. In 2014 it loses 40%, and
        // the 2014 pick could not know that; it is still the best trailing CAGR in 2015.
        assert_eq!(r.years[0].picks[0].rec.symbols, "NVDA");
        assert!((r.years[0].ret - 0.50).abs() < 1e-12);
        assert!((r.years[1].ret + 0.40).abs() < 1e-12);
        assert!(r.years[2].partial);
        // Contribution sums to the sum of yearly returns.
        let c: f64 = r.contributions(false).iter().map(|x| x.1).sum();
        let s: f64 = r.years.iter().map(|y| y.ret).sum();
        assert!((c - s).abs() < 1e-12);
        let st = r.stats();
        assert!((st.total - (1.5 * 0.6 * (1.0 + r.years[2].ret) - 1.0)).abs() < 1e-12);
        // Peak 1.5 after 2013, then 0.9 and 0.54: 64% below the peak.
        assert!((st.max_dd - (1.0 - 1.5 * 0.6 * 0.6 / 1.5)).abs() < 1e-12);
    }

    #[test]
    fn rebalancing_cost_is_charged_on_weight_moved() {
        let l = load();
        let res = run(&l.recs, &[top1()], 100.0).unwrap();
        // First year: 100% bought from cash = 1.0 of turnover at 1%.
        assert!((res[0].years[0].cost - 0.01).abs() < 1e-12);
        // Same pick the next year: nothing moved.
        assert_eq!(res[0].years[1].cost, 0.0);
    }

    #[test]
    fn sharpe_ranking_and_report_render() {
        let l = load();
        let mut b = top1();
        b.rank = Rank::TrailingSharpe;
        b.top = 2;
        let res = run(&l.recs, &[top1(), b], 10.0).unwrap();
        assert_eq!(res[1].years[0].picks.len(), 2);
        let md = proof_md(&res, &l, 10.0, "bm-lab fold-blend");
        assert!(md.contains("do not guarantee live returns"));
        assert!(md.contains("Survivorship"));
        let eq = equity_csv(&res);
        assert_eq!(eq.lines().count(), 2 + res[0].years.len());
        assert!(picks_csv(&res).lines().count() > 3);
        assert!(chart(&res).contains("SPY buy-and-hold"));
    }

    #[test]
    fn score_math() {
        assert!((score(Rank::TrailingCagr, &[1.0, -0.5]) - 0.0).abs() < 1e-12);
        // Floor on the spread: identical returns do not give an infinite Sharpe.
        assert!((score(Rank::TrailingSharpe, &[0.1, 0.1, 0.1]) - 2.0).abs() < 1e-12);
    }
}
