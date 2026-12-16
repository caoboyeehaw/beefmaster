//! `bm-lab zoo`: a strategy zoo. Every strategy x symbol row of the lab's real walk-forward
//! results (`docs/lab/*_folds.csv` and `docs/lab/*/*_folds.csv`) counts as one strategy; all
//! of them go on one leaderboard by their out-of-sample folds, and several blend constructions
//! combine them walk-forward (each year's weights read only folds that ended before the year
//! began). Every construction is reported, not just the best, next to SPY buy-and-hold, and
//! each one is exported as a `bm_blend` allocating blend plus its yearly history
//! ([`bm_blend::history::BlendRun`]) for the app. `bm-lab zoo --daily` (see [`crate::zoo_daily`])
//! does the same from daily bars when market data is available.
//!
//! Strategies that trade puts are on the leaderboard (marked) but never in a blend unless
//! `--allow-puts`. The methods and their settings below were fixed before the first run.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bm_backtest::Metrics;
use bm_blend::alloc::regime_nodes;
use bm_blend::history::{BlendRun, RunSource, SleeveContribution};
use bm_blend::{Blend, SleeveSpec, MAX_SLEEVES};

use crate::ci::{CiMethod, CI_DEFAULT, CI_LEVEL};
use crate::foldblend::{self, calendar_year, option_ids, spy_years, FoldRec, Rank, HEADER};
use crate::proof::{day_of, pct, period_stats, svg_chart, Line, PeriodStats};
use crate::universe::basket_costs;

// ------------------------------------------------------------------ loading

/// One out-of-sample fold of one strategy x symbol row, as the lab wrote it.
#[derive(Debug, Clone, PartialEq)]
pub struct RawFold {
    /// The file it came from (`tech`, `wheel/custom`, ...).
    pub source: String,
    pub group: String,
    pub strategy: String,
    pub symbols: String,
    pub start: String,
    pub end: String,
    pub ret: f64,
    pub bh: f64,
    pub cfg: String,
    pub trades: u64,
}

impl RawFold {
    pub fn key(&self) -> String {
        format!("{} on {}", self.strategy, self.symbols)
    }
}

#[derive(Debug, Default)]
pub struct Zoo {
    pub folds: Vec<RawFold>,
    pub files: Vec<String>,
    pub rows: usize,
    pub duplicates: usize,
    pub bad: usize,
}

/// Add one `*_folds.csv` text. Folds seen before (same strategy, symbols and start) count once.
pub fn parse_raw(text: &str, source: &str, out: &mut Zoo, seen: &mut HashSet<String>) {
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
        let dates = day_of(f[5]).zip(day_of(f[6]));
        if !(ret.is_finite() && bh.is_finite() && ret > -1.0 - 1e-9)
            || !dates.is_some_and(|(a, b)| b > a)
        {
            out.bad += 1;
            continue;
        }
        if !seen.insert(format!("{}|{}|{}", f[1], f[2], f[5])) {
            out.duplicates += 1;
            continue;
        }
        out.folds.push(RawFold {
            source: source.to_string(),
            group: f[0].to_string(),
            strategy: f[1].to_string(),
            symbols: f[2].to_string(),
            start: f[5].to_string(),
            end: f[6].to_string(),
            ret: ret.max(-1.0),
            bh,
            cfg: f[7].to_string(),
            trades: f[13].trim().parse().unwrap_or(0),
        });
    }
}

fn folds_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.is_file()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.ends_with("_folds.csv"))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Every `*_folds.csv` in `lab` and in its immediate subfolders (top level first).
pub fn load(lab: &Path) -> Result<Zoo, String> {
    let mut files: Vec<(String, PathBuf)> = folds_files(lab)
        .into_iter()
        .map(|p| (stem(&p, None), p))
        .collect();
    let mut subs: Vec<PathBuf> = std::fs::read_dir(lab)
        .map_err(|e| format!("read {}: {e}", lab.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    subs.sort();
    for d in subs {
        let name = d
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        for p in folds_files(&d) {
            files.push((stem(&p, Some(&name)), p));
        }
    }
    if files.is_empty() {
        return Err(format!("no *_folds.csv in {}", lab.display()));
    }
    let mut out = Zoo::default();
    let mut seen = HashSet::new();
    for (src, p) in &files {
        let text = std::fs::read_to_string(p).map_err(|e| format!("read {}: {e}", p.display()))?;
        parse_raw(&text, src, &mut out, &mut seen);
        out.files.push(match src.split_once('/') {
            Some((d, f)) => format!("{d}/{f}_folds.csv"),
            None => format!("{src}_folds.csv"),
        });
    }
    Ok(out)
}

fn stem(p: &Path, dir: Option<&str>) -> String {
    let f = p
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let f = f.trim_end_matches("_folds.csv").to_string();
    match dir {
        Some(d) => format!("{d}/{f}"),
        None => f,
    }
}

/// Folds grouped by row key, each sorted by start.
pub fn by_row(folds: &[RawFold]) -> BTreeMap<String, Vec<&RawFold>> {
    let mut m: BTreeMap<String, Vec<&RawFold>> = BTreeMap::new();
    for f in folds {
        m.entry(f.key()).or_default().push(f);
    }
    for v in m.values_mut() {
        v.sort_by_key(|f| day_of(&f.start));
    }
    m
}

/// Speculative and small-cap names: the lab's widest cost tier (10 bps slippage).
pub fn high_beta(symbols: &str) -> bool {
    let s: Vec<String> = symbols.split('+').map(str::to_string).collect();
    basket_costs(&s).slippage_bps >= 10.0
}

// ------------------------------------------------------------------ leaderboard

/// One row of the leaderboard: a strategy on a symbol (or basket) over all its folds.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub key: String,
    pub strategy: String,
    pub symbols: String,
    pub source: String,
    pub puts: bool,
    pub options: bool,
    pub high_beta: bool,
    /// Every fold starts in early January (usable by the strict blends).
    pub aligned: bool,
    /// The app can run it as a blend sleeve (see [`runnable`]).
    pub runnable: bool,
    pub folds: usize,
    pub full_folds: usize,
    pub first: String,
    pub last: String,
    pub stats: PeriodStats,
    pub bh: PeriodStats,
    /// Share of folds that beat buy-and-hold of the same symbol(s).
    pub hit: f64,
    /// Mean over standard deviation of the full folds, the spread floored at 5% (ranking only).
    pub score: f64,
    /// At least five full folds: ranked first.
    pub ranked: bool,
    pub last_cfg: String,
    /// Returns of the full (about a year) folds, in order: what the luck statistics read.
    pub yearly: Vec<f64>,
    /// Is it luck? (see [`Luck`]); needs at least [`MIN_LUCK_FOLDS`] full folds.
    pub luck: Luck,
}

// ------------------------------------------------------------------ is it luck?

/// Bootstrap draws per row and per blend method.
pub const BOOT_DRAWS: usize = 2_000;
/// Seed of every bootstrap (mixed with the row's key), so reruns give the same intervals.
pub const BOOT_SEED: u64 = 0x5EED_2026_0000_0001;
/// A row survives the deflated Sharpe test when DSR is at least this.
pub const DSR_PASS: f64 = 0.95;
/// Fewest full folds for intervals, PSR and DSR: the leaderboard's own bar for a ranked row.
/// With fewer, a few calm years give a tiny stdev and a Sharpe no test can take at face value.
pub const MIN_LUCK_FOLDS: usize = 5;

/// SplitMix64 (Steele, Lea & Flood 2014): small, fast, deterministic; enough for resampling.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1) from the top 53 bits.
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform index in 0..n (n > 0).
    pub fn index(&mut self, n: usize) -> usize {
        ((self.uniform() * n as f64) as usize).min(n - 1)
    }
}

/// FNV-1a of a string, to give each row its own (fixed) bootstrap stream.
pub fn seed_of(key: &str) -> u64 {
    key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    }) ^ BOOT_SEED
}

/// Linear-interpolated quantile of an already sorted slice (q in 0..1).
pub fn quantile_sorted(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let x = q.clamp(0.0, 1.0) * (v.len() - 1) as f64;
    let (i, f) = (x.floor() as usize, x - x.floor());
    if i + 1 < v.len() {
        v[i] * (1.0 - f) + v[i + 1] * f
    } else {
        v[i]
    }
}

/// Compound growth per period of `rets` (geometric mean return).
pub fn geo_mean(rets: &[f64]) -> f64 {
    if rets.is_empty() {
        return 0.0;
    }
    let g: f64 = rets.iter().map(|r| (1.0 + r).max(0.0)).product();
    g.powf(1.0 / rets.len() as f64) - 1.0
}

/// Mean over sample standard deviation; None when the returns do not vary.
pub fn sharpe_of(rets: &[f64]) -> Option<f64> {
    if rets.len() < 2 {
        return None;
    }
    let sd = stdev(rets);
    (sd > 1e-12).then(|| rets.iter().sum::<f64>() / rets.len() as f64 / sd)
}

/// A 5%..95% bootstrap interval.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

/// Bootstrap draws of yearly returns: `draws` resamples (with replacement, same length) of
/// `rets`, giving the sorted compound growth per year (CAGR) and the sorted mean/stdev
/// (Sharpe) of each draw. Draws with no spread have no Sharpe and are left out.
pub fn bootstrap_draws(rets: &[f64], draws: usize, seed: u64) -> Option<(Vec<f64>, Vec<f64>)> {
    if rets.len() < 2 || draws == 0 {
        return None;
    }
    let mut rng = Rng::new(seed);
    let n = rets.len();
    let mut buf = vec![0.0; n];
    let (mut cagr, mut sh) = (Vec::with_capacity(draws), Vec::with_capacity(draws));
    for _ in 0..draws {
        for b in buf.iter_mut() {
            *b = rets[rng.index(n)];
        }
        cagr.push(geo_mean(&buf));
        if let Some(s) = sharpe_of(&buf) {
            sh.push(s);
        }
    }
    cagr.sort_by(f64::total_cmp);
    sh.sort_by(f64::total_cmp);
    Some((cagr, sh))
}

/// Percentile bootstrap of yearly returns: 90% intervals (5th to 95th percentile of the
/// draws) of CAGR and Sharpe. See [`bootstrap_ci`] for the bias-corrected versions.
pub fn bootstrap(rets: &[f64], draws: usize, seed: u64) -> Option<(Interval, Interval)> {
    bootstrap_ci(rets, draws, seed, CiMethod::Percentile)
}

/// 90% intervals of CAGR and Sharpe of `rets` by `ci` (percentile, BCa or jackknife), from
/// the same fixed-seed draws. A Sharpe with no spread gives the point interval (0, 0); where
/// the jackknife is undefined (a leave-one-out sample with no spread) the percentile interval
/// stands in.
pub fn bootstrap_ci(
    rets: &[f64],
    draws: usize,
    seed: u64,
    ci: CiMethod,
) -> Option<(Interval, Interval)> {
    let (cagr, sh) = bootstrap_draws(rets, draws, seed)?;
    let geo = |x: &[f64]| Some(geo_mean(x));
    let c = crate::ci::interval(ci, rets, &cagr, geo, CI_LEVEL)
        .or_else(|| crate::ci::percentile(&cagr, CI_LEVEL))?;
    let s = if sh.is_empty() {
        Interval { lo: 0.0, hi: 0.0 }
    } else {
        crate::ci::interval(ci, rets, &sh, sharpe_of, CI_LEVEL)
            .or_else(|| crate::ci::percentile(&sh, CI_LEVEL))
            .unwrap_or(Interval { lo: 0.0, hi: 0.0 })
    };
    Some((c, s))
}

/// Mean, sample stdev, skewness and (non-excess) kurtosis; skew and kurtosis use the population
/// stdev, as in Bailey & Lopez de Prado.
pub fn moments(r: &[f64]) -> (f64, f64, f64, f64) {
    let n = r.len() as f64;
    if r.is_empty() {
        return (0.0, 0.0, 0.0, 3.0);
    }
    let m = r.iter().sum::<f64>() / n;
    let var = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / n;
    let sd = var.sqrt();
    if sd < 1e-12 || r.len() < 2 {
        return (m, 0.0, 0.0, 3.0);
    }
    let skew = r.iter().map(|x| ((x - m) / sd).powi(3)).sum::<f64>() / n;
    let kurt = r.iter().map(|x| ((x - m) / sd).powi(4)).sum::<f64>() / n;
    (m, sd * (n / (n - 1.0)).sqrt(), skew, kurt)
}

/// Probabilistic Sharpe ratio (Bailey & Lopez de Prado 2012): the probability that the true
/// per-period Sharpe is above `benchmark`, given the estimate from `rets` (n periods), its
/// skewness and kurtosis. None without spread or with fewer than two periods.
pub fn psr(rets: &[f64], benchmark: f64) -> Option<f64> {
    let (m, sd, skew, kurt) = moments(rets);
    if sd <= 0.0 || rets.len() < 2 {
        return None;
    }
    let sr = m / sd;
    let den = (1.0 - skew * sr + (kurt - 1.0) / 4.0 * sr * sr)
        .max(1e-12)
        .sqrt();
    Some(crate::target::norm_cdf(
        (sr - benchmark) * ((rets.len() - 1) as f64).sqrt() / den,
    ))
}

/// The Sharpe the best of `trials` skill-less strategies is expected to show by luck alone,
/// when the trials' Sharpe estimates vary with `sr_var` (Bailey & Lopez de Prado 2014):
/// sqrt(V) x ((1 - g) Z(1 - 1/N) + g Z(1 - 1/(N e))), g the Euler-Mascheroni constant.
pub fn expected_max_sharpe(sr_var: f64, trials: usize) -> f64 {
    if trials < 2 {
        return 0.0;
    }
    let g = std::f64::consts::EULER_GAMMA;
    let n = trials as f64;
    sr_var.max(0.0).sqrt()
        * ((1.0 - g) * crate::target::norm_inv(1.0 - 1.0 / n)
            + g * crate::target::norm_inv(1.0 - 1.0 / (n * std::f64::consts::E)))
}

/// Deflated Sharpe ratio: the PSR against the Sharpe expected from the best of `trials` by luck.
pub fn dsr(rets: &[f64], sr_var: f64, trials: usize) -> Option<f64> {
    psr(rets, expected_max_sharpe(sr_var, trials))
}

/// One row's luck statistics. None where the row has fewer than [`MIN_LUCK_FOLDS`] full folds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Luck {
    pub cagr: Option<Interval>,
    pub sharpe: Option<Interval>,
    /// PSR against a Sharpe of 0 (one strategy, no correction for trials).
    pub psr: Option<f64>,
    /// Deflated Sharpe ratio, corrected for every row tested.
    pub dsr: Option<f64>,
}

impl Luck {
    /// Passes the deflated Sharpe test (DSR at least [`DSR_PASS`]).
    pub fn survives(&self) -> bool {
        self.dsr.is_some_and(|d| d >= DSR_PASS)
    }
}

/// The trial set the deflated Sharpe ratio uses: (trials = every row tested, variance of the
/// annual Sharpe across the ranked rows, the Sharpe expected from the best of them by luck).
pub fn trial_stats(lb: &[Entry]) -> (usize, f64, f64) {
    let srs: Vec<f64> = lb
        .iter()
        .filter(|e| e.ranked)
        .map(|e| e.stats.sharpe)
        .collect();
    let n = srs.len() as f64;
    let var = if srs.len() > 1 {
        let m = srs.iter().sum::<f64>() / n;
        srs.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)
    } else {
        0.0
    };
    (lb.len(), var, expected_max_sharpe(var, lb.len()))
}

/// Fill every row's [`Luck`] with the default interval ([`CI_DEFAULT`]).
pub fn add_luck(lb: &mut [Entry]) {
    add_luck_with(lb, CI_DEFAULT);
}

/// Fill every row's [`Luck`]: intervals (by `ci`) and PSR from its own full folds, DSR against
/// the whole leaderboard.
pub fn add_luck_with(lb: &mut [Entry], ci: CiMethod) {
    let (trials, var, _) = trial_stats(lb);
    for e in lb.iter_mut() {
        if e.yearly.len() < MIN_LUCK_FOLDS {
            e.luck = Luck::default();
            continue;
        }
        let b = bootstrap_ci(&e.yearly, BOOT_DRAWS, seed_of(&e.key), ci);
        e.luck = Luck {
            cagr: b.map(|x| x.0),
            sharpe: b.map(|x| x.1),
            psr: psr(&e.yearly, 0.0),
            dsr: dsr(&e.yearly, var, trials),
        };
    }
}

/// A blend method's bootstrap: its full years resampled together with SPY's same years.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MethodLuck {
    pub years: usize,
    pub cagr: Interval,
    pub sharpe: Interval,
    /// Share of draws where the blend compounded faster than SPY.
    pub p_cagr_beats_spy: f64,
    /// Share of draws where the blend's Sharpe was above SPY's.
    pub p_sharpe_beats_spy: f64,
}

/// Resample the method's full years (paired with SPY's) `draws` times; default intervals.
pub fn method_luck(r: &ZResult, draws: usize, seed: u64) -> Option<MethodLuck> {
    method_luck_with(r, draws, seed, CI_DEFAULT)
}

/// Resample the method's full years (paired with SPY's) `draws` times: the chances of beating
/// SPY from the paired draws, the intervals by `ci` from the blend's side of the same draws.
pub fn method_luck_with(r: &ZResult, draws: usize, seed: u64, ci: CiMethod) -> Option<MethodLuck> {
    let ys: Vec<(f64, f64)> = r
        .years
        .iter()
        .filter(|y| !y.partial)
        .map(|y| (y.ret, y.spy))
        .collect();
    if ys.len() < MIN_LUCK_FOLDS || draws == 0 {
        return None;
    }
    let mut rng = Rng::new(seed);
    let n = ys.len();
    let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
    let (mut cagr, mut sh) = (Vec::with_capacity(draws), Vec::with_capacity(draws));
    let (mut beat_c, mut beat_s) = (0usize, 0usize);
    for _ in 0..draws {
        for k in 0..n {
            let (x, s) = ys[rng.index(n)];
            a[k] = x;
            b[k] = s;
        }
        let (ca, cb) = (geo_mean(&a), geo_mean(&b));
        cagr.push(ca);
        beat_c += usize::from(ca > cb);
        let (sa, sb) = (sharpe_of(&a), sharpe_of(&b));
        if let Some(x) = sa {
            sh.push(x);
        }
        beat_s += usize::from(sa.unwrap_or(0.0) > sb.unwrap_or(0.0));
    }
    cagr.sort_by(f64::total_cmp);
    sh.sort_by(f64::total_cmp);
    let own: Vec<f64> = ys.iter().map(|y| y.0).collect();
    let geo = |x: &[f64]| Some(geo_mean(x));
    let zero = Interval { lo: 0.0, hi: 0.0 };
    Some(MethodLuck {
        years: n,
        cagr: crate::ci::interval(ci, &own, &cagr, geo, CI_LEVEL)
            .or_else(|| crate::ci::percentile(&cagr, CI_LEVEL))
            .unwrap_or(zero),
        sharpe: crate::ci::interval(ci, &own, &sh, sharpe_of, CI_LEVEL)
            .or_else(|| crate::ci::percentile(&sh, CI_LEVEL))
            .unwrap_or(zero),
        p_cagr_beats_spy: beat_c as f64 / draws as f64,
        p_sharpe_beats_spy: beat_s as f64 / draws as f64,
    })
}

/// SPY's own bootstrap over the same full years (CAGR and Sharpe intervals, by `ci`).
pub fn spy_luck(
    r: &ZResult,
    draws: usize,
    seed: u64,
    ci: CiMethod,
) -> Option<(Interval, Interval)> {
    let s: Vec<f64> = r
        .years
        .iter()
        .filter(|y| !y.partial)
        .map(|y| y.spy)
        .collect();
    if s.len() < MIN_LUCK_FOLDS {
        return None;
    }
    bootstrap_ci(&s, draws, seed, ci)
}

/// A fold that covers less than about ten months (the data's last, partial fold).
fn is_full(f: &RawFold) -> bool {
    match (day_of(&f.start), day_of(&f.end)) {
        (Some(a), Some(b)) => b - a >= 300,
        _ => false,
    }
}

/// Mean over standard deviation of `rets` with the spread floored at 5%.
pub fn floored_sharpe(rets: &[f64]) -> f64 {
    foldblend::score(Rank::TrailingSharpe, rets)
}

/// Every row ranked, with the default intervals ([`CI_DEFAULT`]).
pub fn leaderboard(z: &Zoo) -> Vec<Entry> {
    leaderboard_with(z, CI_DEFAULT)
}

/// Every row ranked, with intervals by `ci`.
pub fn leaderboard_with(z: &Zoo, ci: CiMethod) -> Vec<Entry> {
    let opts = option_ids();
    let mut out: Vec<Entry> = by_row(&z.folds)
        .into_iter()
        .map(|(key, fs)| {
            let full: Vec<bool> = fs.iter().map(|f| is_full(f)).collect();
            let span = (day_of(&fs[fs.len() - 1].end).unwrap_or(0)
                - day_of(&fs[0].start).unwrap_or(0)) as f64
                / 365.25;
            let rets: Vec<f64> = fs.iter().map(|f| f.ret).collect();
            let bhs: Vec<f64> = fs.iter().map(|f| f.bh).collect();
            let full_rets: Vec<f64> = rets
                .iter()
                .zip(&full)
                .filter(|(_, f)| **f)
                .map(|(r, _)| *r)
                .collect();
            let f0 = fs[0];
            Entry {
                key,
                strategy: f0.strategy.clone(),
                symbols: f0.symbols.clone(),
                source: f0.source.clone(),
                puts: bm_blend::uses_puts(&f0.strategy),
                options: opts.contains(&f0.strategy),
                high_beta: high_beta(&f0.symbols),
                aligned: fs.iter().all(|f| calendar_year(&f.start, &f.end).is_some()),
                runnable: runnable(&f0.strategy, &f0.symbols),
                folds: fs.len(),
                full_folds: full_rets.len(),
                first: f0.start.clone(),
                last: fs[fs.len() - 1].end.clone(),
                stats: period_stats(&rets, &full, span),
                bh: period_stats(&bhs, &full, span),
                hit: fs.iter().filter(|f| f.ret > f.bh).count() as f64 / fs.len() as f64,
                score: if full_rets.len() > 1 {
                    floored_sharpe(&full_rets)
                } else {
                    f64::NEG_INFINITY
                },
                ranked: full_rets.len() >= 5,
                last_cfg: fs[fs.len() - 1].cfg.clone(),
                yearly: full_rets,
                luck: Luck::default(),
            }
        })
        .collect();
    add_luck_with(&mut out, ci);
    out.sort_by(|a, b| {
        b.ranked
            .cmp(&a.ranked)
            .then(b.score.total_cmp(&a.score))
            .then(b.stats.cagr.total_cmp(&a.stats.cagr))
            .then_with(|| a.key.cmp(&b.key))
    });
    out
}

// ------------------------------------------------------------------ calendar years

/// The calendar-year records of every row whose folds start in early January (no change to
/// any number), and, with `interpolate`, the other rows' folds spread onto calendar years:
/// a year's return is the product of each overlapping fold's growth raised to the share of
/// that fold inside the year (constant growth within a fold). A year needs folds from its
/// first ten days to its end (or to the data's end from November on). The record's `end` is
/// the last day of any fold it used, so no later year reads it before that fold has ended.
/// Returns the records and the number of rows taken as is and interpolated.
pub fn calendar_recs(z: &Zoo, interpolate: bool) -> (Vec<FoldRec>, usize, usize) {
    let mut out = Vec::new();
    let (mut aligned, mut interp) = (0, 0);
    for fs in by_row(&z.folds).into_values() {
        let cal: Vec<Option<(i64, bool)>> =
            fs.iter().map(|f| calendar_year(&f.start, &f.end)).collect();
        if cal.iter().all(Option::is_some) {
            aligned += 1;
            for (f, c) in fs.iter().zip(cal) {
                let (year, partial) = c.unwrap_or_default();
                out.push(rec(f, year, partial, &f.start, &f.end, f.ret, f.bh));
            }
            continue;
        }
        if !interpolate {
            continue;
        }
        let spans: Vec<(i64, i64)> = fs
            .iter()
            .filter_map(|f| day_of(&f.start).zip(day_of(&f.end)))
            .collect();
        if spans.len() != fs.len() {
            continue;
        }
        let (first, last) = (spans[0].0, spans[spans.len() - 1].1);
        let y0 = crate::proof::civil(first).0;
        let y1 = crate::proof::civil(last).0;
        let mut any = false;
        for y in y0..=y1 {
            let ys = crate::proof::days_from_civil(y, 1, 1);
            let ye_full = crate::proof::days_from_civil(y + 1, 1, 1);
            let ye = ye_full.min(last);
            let partial = ye < ye_full;
            if first > ys + 10 || (partial && ye < crate::proof::days_from_civil(y, 11, 1)) {
                continue;
            }
            // Folds are contiguous in the lab's output; skip a year with a gap.
            let mut covered = 0;
            let (mut g, mut gb) = (1.0f64, 1.0f64);
            let mut end = ys;
            for (f, (a, b)) in fs.iter().zip(&spans) {
                let o = (*b).min(ye) - (*a).max(ys);
                if o <= 0 {
                    continue;
                }
                let share = o as f64 / (b - a) as f64;
                g *= (1.0 + f.ret).max(0.0).powf(share);
                gb *= (1.0 + f.bh).max(0.0).powf(share);
                covered += o;
                end = end.max(*b);
            }
            if covered + 10 < ye - ys.max(first) {
                continue;
            }
            let f = fs[0];
            let start = crate::proof::ymd(ys * 86_400);
            let end_s = crate::proof::ymd(end * 86_400);
            let cfg = fs
                .iter()
                .zip(&spans)
                .filter(|(_, (a, b))| (*b).min(ye) > (*a).max(ys))
                .map(|(f, _)| f.cfg.as_str())
                .collect::<Vec<_>>()
                .join(" then ");
            let mut r = rec(f, y, partial, &start, &end_s, g - 1.0, gb - 1.0);
            r.cfg = cfg;
            out.push(r);
            any = true;
        }
        interp += usize::from(any);
    }
    (out, aligned, interp)
}

fn rec(
    f: &RawFold,
    year: i64,
    partial: bool,
    start: &str,
    end: &str,
    ret: f64,
    bh: f64,
) -> FoldRec {
    FoldRec {
        group: f.source.clone(),
        strategy: f.strategy.clone(),
        symbols: f.symbols.clone(),
        start: start.to_string(),
        end: end.to_string(),
        year,
        partial,
        ret,
        bh,
        cfg: f.cfg.clone(),
        trades: f.trades,
    }
}

// ------------------------------------------------------------------ methods

/// How a method weights the rows it picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weighting {
    Equal,
    /// Proportional to 1 / trailing stdev of yearly returns (floored at 5%).
    InverseVol,
    /// Inverse volatility times (1 - the row's mean trailing correlation with the other
    /// picks), floored at 0.1: a simple risk-parity / minimum-correlation weighting.
    MinCorr,
    /// Equal base tilted toward last year's winners: max(0.25, 1 + z) where z is the
    /// standardised last-fold return across the picks.
    Momentum,
}

/// A blend construction. Fixed before the first run; not tuned on the results.
#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub id: &'static str,
    pub name: &'static str,
    pub rank: Rank,
    pub top: usize,
    pub weighting: Weighting,
    /// Skip a candidate whose trailing yearly-return correlation with any row already picked
    /// is above this (at least three common years needed to judge).
    pub corr_cap: Option<f64>,
    /// Allow speculative / small-cap names (the lab's 10 bps cost tier).
    pub high_beta: bool,
    pub max_per_symbol: usize,
    pub max_per_strategy: usize,
    pub lookback: usize,
    pub min_history: usize,
    /// Every eligible row, equal weight: a baseline, not exported.
    pub baseline: bool,
}

pub fn methods() -> Vec<Method> {
    let base = Method {
        id: "",
        name: "",
        rank: Rank::TrailingSharpe,
        top: 10,
        weighting: Weighting::Equal,
        corr_cap: None,
        high_beta: false,
        max_per_symbol: 2,
        max_per_strategy: 3,
        lookback: 5,
        min_history: 3,
        baseline: false,
    };
    vec![
        Method {
            id: "top_sharpe",
            name: "Top 10 by trailing Sharpe, equal weight",
            ..base.clone()
        },
        Method {
            id: "top_cagr",
            name: "Top 10 by trailing CAGR, equal weight",
            rank: Rank::TrailingCagr,
            ..base.clone()
        },
        Method {
            id: "corr_greedy",
            name: "Correlation-aware greedy (cap 0.5), top 10 by Sharpe",
            corr_cap: Some(0.5),
            ..base.clone()
        },
        Method {
            id: "inverse_vol",
            name: "Top 10 by Sharpe, inverse-volatility weights",
            weighting: Weighting::InverseVol,
            ..base.clone()
        },
        Method {
            id: "risk_parity",
            name: "Top 10 by Sharpe, risk-parity/min-correlation weights",
            weighting: Weighting::MinCorr,
            ..base.clone()
        },
        Method {
            id: "momentum_tilt",
            name: "Top 10 by Sharpe, tilted to last year's winners",
            weighting: Weighting::Momentum,
            ..base.clone()
        },
        Method {
            id: "concentrated",
            name: "Aggressive: top 4 by trailing CAGR, high-beta allowed",
            rank: Rank::TrailingCagr,
            top: 4,
            high_beta: true,
            max_per_symbol: 1,
            max_per_strategy: 2,
            ..base.clone()
        },
        Method {
            id: "all_eligible",
            name: "Baseline: every eligible row, equal weight",
            rank: Rank::All,
            top: usize::MAX,
            high_beta: true,
            max_per_symbol: usize::MAX,
            max_per_strategy: usize::MAX,
            baseline: true,
            ..base
        },
    ]
}

/// Pearson correlation of two yearly series on their common years (at least three).
pub fn corr(a: &BTreeMap<i64, f64>, b: &BTreeMap<i64, f64>) -> Option<f64> {
    let pairs: Vec<(f64, f64)> = a
        .iter()
        .filter_map(|(y, x)| b.get(y).map(|z| (*x, *z)))
        .collect();
    if pairs.len() < 3 {
        return None;
    }
    let n = pairs.len() as f64;
    let (ma, mb) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
    for (x, z) in &pairs {
        sab += (x - ma) * (z - mb);
        saa += (x - ma).powi(2);
        sbb += (z - mb).powi(2);
    }
    (saa > 1e-12 && sbb > 1e-12).then(|| sab / (saa * sbb).sqrt())
}

fn stdev(v: &[f64]) -> f64 {
    let n = v.len() as f64;
    if v.len() < 2 {
        return 0.0;
    }
    let m = v.iter().sum::<f64>() / n;
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
}

/// One row held in one year.
#[derive(Debug, Clone, PartialEq)]
pub struct ZPick {
    pub key: String,
    pub strategy: String,
    pub symbols: String,
    pub source: String,
    pub weight: f64,
    /// The ranking score on the trailing folds.
    pub score: f64,
    /// Trailing folds read.
    pub history: usize,
    /// The year's out-of-sample return.
    pub ret: f64,
    pub cfg: String,
    pub options: bool,
    pub high_beta: bool,
    pub puts: bool,
    /// Trailing yearly returns (year -> return) the choice read.
    pub prior: BTreeMap<i64, f64>,
}

impl ZPick {
    pub fn sleeve(&self, weight: f64) -> SleeveSpec {
        SleeveSpec {
            strategy: self.strategy.clone(),
            symbols: self.symbols.split('+').map(str::to_string).collect(),
            params: BTreeMap::new(),
            weight,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZYear {
    pub year: i64,
    pub start: String,
    pub end: String,
    pub partial: bool,
    /// Net of the rebalancing cost.
    pub ret: f64,
    pub cost: f64,
    pub spy: f64,
    pub picks: Vec<ZPick>,
    /// Mean trailing pairwise correlation of the picks (None when fewer than two can be
    /// compared).
    pub avg_corr: Option<f64>,
}

/// One blend's walk-forward history.
#[derive(Debug, Clone, PartialEq)]
pub struct ZResult {
    /// Export id (`zoo-top-sharpe`, `proof-aggressive`, ...).
    pub id: String,
    pub method: String,
    pub name: String,
    /// How it picks and weights, for the blend's description.
    pub how: String,
    pub baseline: bool,
    pub years: Vec<ZYear>,
}

/// What a blend may hold besides the method's own rules.
pub struct Pool {
    /// Option strategies (synthetic prices).
    pub options: HashSet<String>,
    /// Row keys the app can run as a sleeve.
    pub runnable: HashSet<String>,
    pub allow_puts: bool,
}

/// The row can be a sleeve of a blend in today's catalog: the strategy exists and takes that
/// many symbols (some lab baskets hold more names than the strategy allows a sleeve).
pub fn runnable(strategy: &str, symbols: &str) -> bool {
    SleeveSpec {
        strategy: strategy.to_string(),
        symbols: symbols.split('+').map(str::to_string).collect(),
        params: BTreeMap::new(),
        weight: 0.5,
    }
    .check()
    .is_ok()
}

/// The rows a method holds in `year`, with weights summing to 1 (or nothing). Only folds
/// that ended by `year_start` (the blend's rebalancing day) and by the row's own fold start
/// are read.
pub fn select(
    m: &Method,
    year: i64,
    year_start: i64,
    rows: &BTreeMap<String, Vec<&FoldRec>>,
    pool: &Pool,
) -> Vec<ZPick> {
    let mut cands: Vec<ZPick> = Vec::new();
    for (key, recs) in rows {
        let Some(now) = recs.iter().find(|r| r.year == year) else {
            continue;
        };
        let puts = bm_blend::uses_puts(&now.strategy);
        let hb = high_beta(&now.symbols);
        if (puts && !pool.allow_puts) || (hb && !m.high_beta) || !pool.runnable.contains(key) {
            continue;
        }
        let start = day_of(&now.start).unwrap_or(i64::MIN).min(year_start);
        let prior: BTreeMap<i64, f64> = recs
            .iter()
            .filter(|r| {
                r.year < year
                    && r.year >= year - m.lookback as i64
                    && !r.partial
                    && day_of(&r.end).unwrap_or(i64::MAX) <= start
            })
            .map(|r| (r.year, r.ret))
            .collect();
        if prior.len() < m.min_history {
            continue;
        }
        let rets: Vec<f64> = prior.values().copied().collect();
        cands.push(ZPick {
            key: key.clone(),
            strategy: now.strategy.clone(),
            symbols: now.symbols.clone(),
            source: now.group.clone(),
            weight: 0.0,
            score: foldblend::score(m.rank, &rets),
            history: prior.len(),
            ret: now.ret,
            cfg: now.cfg.clone(),
            options: pool.options.contains(&now.strategy),
            high_beta: hb,
            puts,
            prior,
        });
    }
    cands.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| a.key.cmp(&b.key)));
    let (mut per_sym, mut per_strat): (HashMap<String, usize>, HashMap<String, usize>) =
        Default::default();
    let mut out: Vec<ZPick> = Vec::new();
    for c in cands {
        if out.len() >= m.top {
            break;
        }
        if per_sym.get(&c.symbols).copied().unwrap_or(0) >= m.max_per_symbol
            || per_strat.get(&c.strategy).copied().unwrap_or(0) >= m.max_per_strategy
        {
            continue;
        }
        if let Some(cap) = m.corr_cap {
            if out
                .iter()
                .any(|p| corr(&p.prior, &c.prior).is_some_and(|r| r > cap))
            {
                continue;
            }
        }
        *per_sym.entry(c.symbols.clone()).or_default() += 1;
        *per_strat.entry(c.strategy.clone()).or_default() += 1;
        out.push(c);
    }
    weigh(m.weighting, &mut out);
    out
}

/// Set the weights of `picks` (summing to 1).
pub fn weigh(w: Weighting, picks: &mut [ZPick]) {
    if picks.is_empty() {
        return;
    }
    let sd = |p: &ZPick| stdev(&p.prior.values().copied().collect::<Vec<_>>()).max(0.05);
    let raw: Vec<f64> = match w {
        Weighting::Equal => vec![1.0; picks.len()],
        Weighting::InverseVol => picks.iter().map(|p| 1.0 / sd(p)).collect(),
        Weighting::MinCorr => picks
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let cs: Vec<f64> = picks
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .filter_map(|(_, q)| corr(&p.prior, &q.prior))
                    .collect();
                let avg = if cs.is_empty() {
                    0.0
                } else {
                    cs.iter().sum::<f64>() / cs.len() as f64
                };
                (1.0 - avg).max(0.1) / sd(p)
            })
            .collect(),
        Weighting::Momentum => {
            let last: Vec<f64> = picks
                .iter()
                .map(|p| p.prior.values().last().copied().unwrap_or(0.0))
                .collect();
            let n = last.len() as f64;
            let m = last.iter().sum::<f64>() / n;
            let s = stdev(&last);
            last.iter()
                .map(|x| {
                    if s > 1e-12 {
                        (1.0 + (x - m) / s).max(0.25)
                    } else {
                        1.0
                    }
                })
                .collect()
        }
    };
    let total: f64 = raw.iter().sum();
    for (p, r) in picks.iter_mut().zip(raw) {
        p.weight = r / total;
    }
}

pub fn mean_corr(picks: &[ZPick]) -> Option<f64> {
    let mut v = Vec::new();
    for (i, a) in picks.iter().enumerate() {
        for b in &picks[i + 1..] {
            if let Some(c) = corr(&a.prior, &b.prior) {
                v.push(c);
            }
        }
    }
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

/// Turnover cost of moving from `prev` to `now` weights (cash at the start).
fn turnover(prev: &HashMap<String, f64>, now: &HashMap<String, f64>) -> f64 {
    let keys: HashSet<&String> = now.keys().chain(prev.keys()).collect();
    keys.iter()
        .map(|k| (now.get(*k).unwrap_or(&0.0) - prev.get(*k).unwrap_or(&0.0)).abs())
        .sum()
}

/// Turn picks per year into a costed history.
pub fn costed(
    years: &[i64],
    picks: Vec<Vec<ZPick>>,
    spy: &BTreeMap<i64, (f64, String, String, bool)>,
    cost_bps: f64,
) -> Vec<ZYear> {
    let mut prev: HashMap<String, f64> = HashMap::new();
    let mut out = Vec::new();
    for (y, p) in years.iter().zip(picks) {
        let (bh, start, end, partial) = spy[y].clone();
        let now: HashMap<String, f64> = p.iter().map(|x| (x.key.clone(), x.weight)).collect();
        let cost = turnover(&prev, &now) * cost_bps / 10_000.0;
        let gross: f64 = p.iter().map(|x| x.weight * x.ret).sum();
        out.push(ZYear {
            year: *y,
            start,
            end,
            partial,
            ret: (1.0 + gross) * (1.0 - cost) - 1.0,
            cost,
            spy: bh,
            avg_corr: mean_corr(&p),
            picks: p,
        });
        prev = now;
    }
    out
}

pub fn export_id(prefix: &str, id: &str) -> String {
    format!("{prefix}-{}", id.replace('_', "-"))
}

/// Run every method over the years where all of them can pick and SPY has a row.
pub fn run(
    recs: &[FoldRec],
    ms: &[Method],
    cost_bps: f64,
    allow_puts: bool,
) -> Result<Vec<ZResult>, String> {
    let spy = spy_years(recs);
    if spy.is_empty() {
        return Err("no SPY rows: cannot compare with buy-and-hold".into());
    }
    let mut rows: BTreeMap<String, Vec<&FoldRec>> = BTreeMap::new();
    for r in recs {
        rows.entry(r.key()).or_default().push(r);
    }
    let pool = Pool {
        options: option_ids(),
        runnable: rows
            .iter()
            .filter(|(_, v)| runnable(&v[0].strategy, &v[0].symbols))
            .map(|(k, _)| k.clone())
            .collect(),
        allow_puts,
    };
    let years: Vec<i64> = spy.keys().copied().collect();
    let picks: Vec<Vec<Vec<ZPick>>> = ms
        .iter()
        .map(|m| {
            years
                .iter()
                .map(|y| {
                    let ys = day_of(&spy[y].1).unwrap_or(i64::MIN);
                    select(m, *y, ys, &rows, &pool)
                })
                .collect()
        })
        .collect();
    let first = (0..years.len())
        .find(|&k| picks.iter().all(|p| !p[k].is_empty()))
        .ok_or("no year where every blend has a pick")?;
    let mut out = Vec::new();
    for (m, p) in ms.iter().zip(picks) {
        let p: Vec<Vec<ZPick>> = p.into_iter().skip(first).collect();
        if let Some(k) = p.iter().position(Vec::is_empty) {
            return Err(format!("{}: no pick in {}", m.id, years[first + k]));
        }
        out.push(ZResult {
            id: export_id("zoo", m.id),
            method: m.id.to_string(),
            name: m.name.to_string(),
            how: describe(m),
            baseline: m.baseline,
            years: costed(&years[first..], p, &spy, cost_bps),
        });
    }
    Ok(out)
}

pub fn describe(m: &Method) -> String {
    let rank = match m.rank {
        Rank::TrailingCagr => format!("ranked by compound return of the last {} folds", m.lookback),
        Rank::TrailingSharpe => format!(
            "ranked by mean/stdev of the last {} folds (stdev floored at 5%)",
            m.lookback
        ),
        Rank::All => "every eligible row, no ranking".into(),
    };
    let weights = match m.weighting {
        Weighting::Equal => "equal weights",
        Weighting::InverseVol => "weights 1/stdev of trailing yearly returns (floored at 5%)",
        Weighting::MinCorr => {
            "weights (1 - mean trailing correlation with the other picks, floored at 0.1) / stdev"
        }
        Weighting::Momentum => {
            "weights max(0.25, 1 + z), z = last fold's return standardised across the picks"
        }
    };
    let mut s = format!("{rank}; {weights}");
    if m.top != usize::MAX {
        let _ = write!(
            s,
            "; top {}, at most {} per symbol and {} per strategy",
            m.top, m.max_per_symbol, m.max_per_strategy
        );
    }
    if let Some(c) = m.corr_cap {
        let _ = write!(
            s,
            "; skips a candidate whose trailing yearly-return correlation with a pick is above {c}"
        );
    }
    let _ = write!(
        s,
        "; needs {} prior full folds; {}",
        m.min_history,
        if m.high_beta {
            "speculative/small-cap names allowed"
        } else {
            "no speculative/small-cap names (the lab's 10 bps tier)"
        }
    );
    s
}

/// The fold-blend proof recipes in the zoo's form (for export).
pub fn from_proof(v: &foldblend::VariantResult) -> ZResult {
    let options = option_ids();
    ZResult {
        id: export_id("proof", v.variant.id),
        method: v.variant.id.to_string(),
        name: v.variant.name.to_string(),
        how: format!(
            "{} top {}, at most {} per symbol and {} per strategy, equal weights, {}",
            match v.variant.rank {
                Rank::TrailingCagr => "trailing-CAGR rank,",
                Rank::TrailingSharpe => "trailing-Sharpe rank,",
                Rank::All => "every eligible row,",
            },
            v.variant.top,
            v.variant.max_per_symbol,
            v.variant.max_per_strategy,
            if v.variant.options {
                "stock and non-put option strategies"
            } else {
                "stock strategies only"
            }
        ),
        baseline: v.variant.rank == Rank::All,
        years: v
            .years
            .iter()
            .map(|y| ZYear {
                year: y.year,
                start: y.start.clone(),
                end: y.end.clone(),
                partial: y.partial,
                ret: y.ret,
                cost: y.cost,
                spy: y.spy,
                avg_corr: None,
                picks: y
                    .picks
                    .iter()
                    .map(|p| ZPick {
                        key: p.rec.key(),
                        strategy: p.rec.strategy.clone(),
                        symbols: p.rec.symbols.clone(),
                        source: p.rec.group.clone(),
                        weight: p.weight,
                        score: p.score,
                        history: p.history,
                        ret: p.rec.ret,
                        cfg: p.rec.cfg.clone(),
                        options: options.contains(&p.rec.strategy),
                        high_beta: high_beta(&p.rec.symbols),
                        puts: bm_blend::uses_puts(&p.rec.strategy),
                        prior: BTreeMap::new(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

impl ZResult {
    fn curve(&self, rets: &[f64]) -> PeriodStats {
        let full: Vec<bool> = self.years.iter().map(|y| !y.partial).collect();
        let span = match (self.years.first(), self.years.last()) {
            (Some(a), Some(b)) => match (day_of(&a.start), day_of(&b.end)) {
                (Some(x), Some(y)) => (y - x) as f64 / 365.25,
                _ => 0.0,
            },
            _ => 0.0,
        };
        period_stats(rets, &full, span)
    }

    pub fn stats(&self) -> PeriodStats {
        self.curve(&self.years.iter().map(|y| y.ret).collect::<Vec<_>>())
    }

    pub fn spy_stats(&self) -> PeriodStats {
        self.curve(&self.years.iter().map(|y| y.spy).collect::<Vec<_>>())
    }

    pub fn period(&self) -> String {
        match (self.years.first(), self.years.last()) {
            (Some(a), Some(b)) => format!("{} to {}", a.start, b.end),
            _ => String::new(),
        }
    }

    pub fn ahead(&self) -> usize {
        self.years.iter().filter(|y| y.ret > y.spy).count()
    }

    pub fn avg_picks(&self) -> f64 {
        self.years.iter().map(|y| y.picks.len()).sum::<usize>() as f64
            / self.years.len().max(1) as f64
    }

    /// Profit each row added in units of starting capital (equity before the year x weight x
    /// return), and the rebalancing costs; they sum to the total return.
    pub fn contributions(&self) -> (Vec<(String, f64, f64, usize)>, f64) {
        let mut m: BTreeMap<String, (f64, f64, usize)> = BTreeMap::new();
        let mut eq = 1.0;
        let mut costs = 0.0;
        for y in &self.years {
            let gross: f64 = y.picks.iter().map(|p| p.weight * p.ret).sum();
            for p in &y.picks {
                let e = m.entry(p.key.clone()).or_default();
                e.0 += eq * p.weight * p.ret;
                e.1 += p.weight;
                e.2 += 1;
            }
            costs -= eq * y.cost * (1.0 + gross);
            eq *= 1.0 + y.ret;
        }
        let n = self.years.len().max(1) as f64;
        let mut v: Vec<(String, f64, f64, usize)> = m
            .into_iter()
            .map(|(k, (c, w, k2))| (k, c, w / n, k2))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        (v, costs)
    }
}

// ------------------------------------------------------------------ export

fn metrics_of(s: &PeriodStats) -> Metrics {
    Metrics {
        total_return: s.total,
        cagr: s.cagr,
        vol: s.vol,
        sharpe: s.sharpe,
        max_drawdown: s.max_dd,
        calmar: if s.max_dd > 0.0 {
            s.cagr / s.max_dd
        } else {
            0.0
        },
        ..Metrics::default()
    }
}

fn unix(date: &str) -> i64 {
    day_of(date).unwrap_or(0) * 86_400
}

/// The blend as of the last year's picks: an always-on allocating blend on SPY whose sleeves
/// are the picked rows at their weights (catalog default parameters). Validated.
pub fn export_blend(r: &ZResult) -> Result<Blend, String> {
    let last = r.years.last().ok_or("no years")?;
    if last.picks.len() > MAX_SLEEVES {
        return Err(format!(
            "{}: {} picks, more than {MAX_SLEEVES} sleeves",
            r.id,
            last.picks.len()
        ));
    }
    // Weights rounded down to 0.01%, so they never sum above 100%.
    let sleeves: Vec<SleeveSpec> = last
        .picks
        .iter()
        .map(|p| p.sleeve((p.weight * 10_000.0).floor() / 10_000.0))
        .collect();
    let mut desc = format!(
        "Strategy zoo, {} ({}). Picks for {} from the lab's yearly walk-forward folds; sleeves run with catalog defaults (the configs the lab chose each year are in the history notes). Backtests do not guarantee live returns.",
        r.name,
        r.how,
        last.year
    );
    if desc.chars().count() > 500 {
        desc = format!(
            "Strategy zoo, {}. Picks for {} from the lab's yearly walk-forward folds; sleeves run with catalog defaults (yearly configs in the history notes). Backtests do not guarantee live returns.",
            r.name, last.year
        );
    }
    let name = match r.id.split_once('-') {
        Some(("proof", _)) => format!("Proof: {}", r.name),
        _ => format!("Zoo: {}", r.name),
    };
    let mut b = Blend {
        id: r.id.clone(),
        name: name.chars().take(60).collect(),
        description: desc.chars().take(500).collect(),
        symbols: vec!["SPY".into()],
        nodes: regime_nodes(0, 0.0, &sleeves, &[]),
        updated: unix(&last.end),
    };
    b.validate().map_err(|e| format!("{}: {e}", r.id))?;
    Ok(b)
}

/// The caveats every exported history carries.
pub fn caveats() -> Vec<String> {
    vec![
        "Backtests and paper results do not guarantee live returns.".into(),
        "Yearly points: the year-end drawdown understates the drawdown inside each year, which for concentrated high-beta picks can be far deeper.".into(),
        "Survivorship bias: the universes are today's tickers, and a row is only eligible in a year if that symbol traded through the year. Treat every number as optimistic.".into(),
        "Selection on selection: each fold is the out-of-sample result of a configuration the lab tuned on the three years before it, and the blend then picks rows by their trailing folds. Both use only past data, but many rows were available and persistent luck looks like skill.".into(),
        "Sharpe is the mean of full calendar years' returns over their standard deviation, with no cash yield subtracted; it is not comparable with daily Sharpe ratios.".into(),
        "Option strategies use synthetic Black-Scholes prices (no historical option chains).".into(),
        "No taxes, borrowing or capacity limits; weights are reset each January and 10 bps is charged per unit of weight moved.".into(),
    ]
}

/// The run's yearly history as a [`BlendRun`].
pub fn history(
    r: &ZResult,
    blend: &Blend,
    rows: &BTreeMap<String, Vec<&FoldRec>>,
    extra_notes: &[String],
) -> BlendRun {
    let mut t: Vec<i64> = r.years.iter().map(|y| unix(&y.start)).collect();
    t.push(r.years.last().map_or(0, |y| unix(&y.end)));
    let curve = |rets: Vec<f64>| {
        let mut v = vec![1.0];
        for x in rets {
            let e = v[v.len() - 1] * (1.0 + x);
            v.push(e);
        }
        v
    };
    let (contrib, costs) = r.contributions();
    let years: BTreeSet<i64> = r.years.iter().map(|y| y.year).collect();
    let mut sleeves: Vec<SleeveContribution> = contrib
        .iter()
        .map(|(key, c, w, _)| {
            let alone = rows.get(key).and_then(|recs| {
                let mine: Vec<&&FoldRec> =
                    recs.iter().filter(|x| years.contains(&x.year)).collect();
                let (a, b) = (mine.first()?, mine.last()?);
                let rets: Vec<f64> = mine.iter().map(|x| x.ret).collect();
                let full: Vec<bool> = mine.iter().map(|x| !x.partial).collect();
                let span = (day_of(&b.end)? - day_of(&a.start)?) as f64 / 365.25;
                Some(metrics_of(&period_stats(&rets, &full, span)))
            });
            let label = r
                .years
                .iter()
                .flat_map(|y| &y.picks)
                .find(|p| &p.key == key)
                .map_or_else(|| key.clone(), |p| p.sleeve(*w).label());
            SleeveContribution {
                label,
                weight: *w,
                contribution: *c,
                alone,
            }
        })
        .collect();
    sleeves.push(SleeveContribution {
        label: "rebalancing costs".into(),
        weight: 0.0,
        contribution: costs,
        alone: None,
    });
    let at = t.last().copied().unwrap_or(0);
    let mut notes = caveats();
    notes.push(format!("Method: {}.", r.how));
    if let Some(last) = r.years.last() {
        for p in &last.picks {
            notes.push(format!(
                "{} ({:.1}%): the lab's chosen config in {} was `{}`; the exported sleeve uses catalog defaults.",
                p.sleeve(p.weight).label(),
                p.weight * 100.0,
                last.year,
                if p.cfg.is_empty() { "default" } else { &p.cfg }
            ));
        }
    }
    notes.extend(extra_notes.iter().cloned());
    BlendRun {
        id: format!("{}-{}", blend.id, at * 1000),
        blend_id: blend.id.clone(),
        blend_name: blend.name.clone(),
        at,
        source: RunSource::LabFolds,
        t,
        equity: curve(r.years.iter().map(|y| y.ret).collect()),
        benchmark: curve(r.years.iter().map(|y| y.spy).collect()),
        benchmark_symbol: "SPY".into(),
        split_t: None,
        metrics: metrics_of(&r.stats()),
        benchmark_metrics: metrics_of(&r.spy_stats()),
        is_metrics: None,
        oos_metrics: None,
        sleeves,
        bars: "yearly".into(),
        synthetic_option_prices: r.years.iter().flat_map(|y| &y.picks).any(|p| p.options),
        synthetic_data: false,
        notes,
        blend_json: serde_json::to_string(blend).unwrap_or_default(),
        effective_bets: None,
    }
}

/// Write `blends/<id>.json` and `history/<id>-<suffix>.json` under `out`.
pub fn write_export(out: &Path, blend: &Blend, run: &BlendRun, suffix: &str) -> Result<(), String> {
    let (b, h) = (out.join("blends"), out.join("history"));
    for d in [&b, &h] {
        std::fs::create_dir_all(d).map_err(|e| format!("create {}: {e}", d.display()))?;
    }
    let bj = serde_json::to_string_pretty(blend).map_err(|e| e.to_string())? + "\n";
    let hj = serde_json::to_string_pretty(run).map_err(|e| e.to_string())? + "\n";
    crate::cli::write(&b.join(format!("{}.json", blend.id)), &bj)?;
    crate::cli::write(&h.join(format!("{}-{suffix}.json", blend.id)), &hj)?;
    Ok(())
}

// ------------------------------------------------------------------ report

/// `1564` -> `1,564`.
pub fn thousands(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn leaderboard_csv(lb: &[Entry]) -> String {
    let mut s = String::from(
        "rank,ranked,strategy,symbols,source,puts,options_synthetic,high_beta,calendar_aligned,app_runnable,folds,full_folds,first_start,last_end,years,total_return,cagr,sharpe_annual,rank_score,vol_annual,max_dd_year_end,best_fold,worst_fold,bh_total_return,bh_cagr,bh_sharpe_annual,bh_max_dd_year_end,hit_rate_vs_bh,cagr_lo90,cagr_hi90,sharpe_lo90,sharpe_hi90,psr,dsr,survives_dsr,last_cfg\n",
    );
    let f = |x: Option<f64>, d: usize| x.map_or_else(String::new, |v| format!("{v:.d$}"));
    for (i, e) in lb.iter().enumerate() {
        let l = &e.luck;
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.2},{:.4},{:.4},{:.3},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.4},{:.3},{},{},{},{},{},{},{},{}",
            i + 1,
            e.ranked,
            e.strategy,
            e.symbols,
            e.source,
            e.puts,
            e.options,
            e.high_beta,
            e.aligned,
            e.runnable,
            e.folds,
            e.full_folds,
            e.first,
            e.last,
            e.stats.years,
            e.stats.total,
            e.stats.cagr,
            e.stats.sharpe,
            if e.score.is_finite() { e.score } else { 0.0 },
            e.stats.vol,
            e.stats.max_dd,
            e.stats.best,
            e.stats.worst,
            e.bh.total,
            e.bh.cagr,
            e.bh.sharpe,
            e.bh.max_dd,
            e.hit,
            f(l.cagr.map(|x| x.lo), 4),
            f(l.cagr.map(|x| x.hi), 4),
            f(l.sharpe.map(|x| x.lo), 3),
            f(l.sharpe.map(|x| x.hi), 3),
            f(l.psr, 4),
            f(l.dsr, 4),
            l.survives(),
            e.last_cfg.replace(',', ";")
        );
    }
    s
}

pub fn blends_csv(pools: &[(&str, &[ZResult])]) -> String {
    let mut s = String::from(
        "pool,method,year,strategy,symbols,source,puts,options_synthetic,high_beta,weight,trailing_score,prior_folds,return,weighted_return,chosen_cfg\n",
    );
    for (pool, res) in pools {
        for r in res.iter().filter(|r| !r.baseline) {
            for y in &r.years {
                for p in &y.picks {
                    let _ = writeln!(
                        s,
                        "{pool},{},{},{},{},{},{},{},{},{:.4},{:.4},{},{:.4},{:.4},{}",
                        r.method,
                        y.year,
                        p.strategy,
                        p.symbols,
                        p.source,
                        p.puts,
                        p.options,
                        p.high_beta,
                        p.weight,
                        p.score,
                        p.history,
                        p.ret,
                        p.weight * p.ret,
                        p.cfg.replace(',', ";")
                    );
                }
            }
        }
    }
    s
}

pub fn equity_csv(res: &[ZResult]) -> String {
    let mut s = String::from("year,start,end,partial,spy_return");
    for r in res {
        let _ = write!(s, ",{}_return", r.method);
    }
    s.push_str(",spy_equity");
    for r in res {
        let _ = write!(s, ",{}_equity", r.method);
    }
    s.push('\n');
    let _ = write!(s, "start,{},,,", res[0].years[0].start);
    s.push_str(&",".repeat(res.len()));
    s.push_str(",1.0000");
    for _ in res {
        s.push_str(",1.0000");
    }
    s.push('\n');
    let mut eq = vec![1.0; res.len() + 1];
    for (k, y) in res[0].years.iter().enumerate() {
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

pub fn chart(res: &[ZResult]) -> String {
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
        .map(|r| Line {
            name: r.method.replace('_', " "),
            values: curve(r.years.iter().map(|y| y.ret).collect()),
        })
        .collect();
    lines.push(Line {
        name: "SPY buy-and-hold".into(),
        values: curve(res[0].years.iter().map(|y| y.spy).collect()),
    });
    svg_chart(
        &format!(
            "Strategy zoo blends vs SPY, {} (yearly, walk-forward picks)",
            res[0].period()
        ),
        &labels,
        &lines,
    )
}

/// Correlation of full-year returns among the blendable rows: (pairs, mean, share above 0.5,
/// mean for same-symbol pairs, mean for different-symbol pairs).
pub fn pool_correlation(recs: &[FoldRec], allow_puts: bool) -> (usize, f64, f64, f64, f64) {
    let mut rows: BTreeMap<String, (String, BTreeMap<i64, f64>)> = BTreeMap::new();
    for r in recs
        .iter()
        .filter(|r| !r.partial && (allow_puts || !bm_blend::uses_puts(&r.strategy)))
    {
        rows.entry(r.key())
            .or_insert_with(|| (r.symbols.clone(), BTreeMap::new()))
            .1
            .insert(r.year, r.ret);
    }
    let v: Vec<&(String, BTreeMap<i64, f64>)> = rows.values().filter(|x| x.1.len() >= 8).collect();
    let (mut all, mut same, mut diff) = (Vec::new(), Vec::new(), Vec::new());
    for (i, a) in v.iter().enumerate() {
        for b in &v[i + 1..] {
            let common = a.1.keys().filter(|y| b.1.contains_key(y)).count();
            if common < 8 {
                continue;
            }
            if let Some(c) = corr(&a.1, &b.1) {
                all.push(c);
                if a.0 == b.0 {
                    same.push(c);
                } else {
                    diff.push(c);
                }
            }
        }
    }
    let mean = |x: &[f64]| x.iter().sum::<f64>() / x.len().max(1) as f64;
    (
        all.len(),
        mean(&all),
        all.iter().filter(|c| **c > 0.5).count() as f64 / all.len().max(1) as f64,
        mean(&same),
        mean(&diff),
    )
}

fn method_row(r: &ZResult) -> String {
    let s = r.stats();
    let (c, _) = r.contributions();
    let opts: HashSet<&str> = r
        .years
        .iter()
        .flat_map(|y| &y.picks)
        .filter(|p| p.options)
        .map(|p| p.key.as_str())
        .collect();
    let gross: f64 = c.iter().map(|x| x.1).sum();
    let opt: f64 = c
        .iter()
        .filter(|x| opts.contains(x.0.as_str()))
        .map(|x| x.1)
        .sum();
    let share = if gross.abs() > 1e-9 {
        format!("{:.0}%", opt / gross * 100.0)
    } else {
        "n/a".into()
    };
    format!(
        "| {} | {} | {} | {:.2} | {} | {} | {} | {} of {} | {:.1} | {share} |\n",
        r.name,
        pct(s.cagr),
        pct(s.total),
        s.sharpe,
        pct(s.max_dd),
        pct(s.best),
        pct(s.worst),
        r.ahead(),
        r.years.len(),
        r.avg_picks()
    )
}

fn methods_table(res: &[ZResult]) -> String {
    let mut md = String::from("| Method | CAGR | Total return | Sharpe (annual) | Max drawdown (year-end) | Best year | Worst year | Years ahead of SPY | Avg rows held | Profit from option rows† |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for r in res {
        md.push_str(&method_row(r));
    }
    let s = res[0].spy_stats();
    let _ = writeln!(
        md,
        "| SPY buy-and-hold | {} | {} | {:.2} | {} | {} | {} | | | |",
        pct(s.cagr),
        pct(s.total),
        s.sharpe,
        pct(s.max_dd),
        pct(s.best),
        pct(s.worst)
    );
    md
}

fn spread(res: &[ZResult]) -> (f64, f64, f64, f64) {
    res.iter().filter(|r| !r.baseline).map(|r| r.stats()).fold(
        (
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ),
        |(a, b, c, d), s| {
            (
                a.min(s.cagr),
                b.max(s.cagr),
                c.min(s.sharpe),
                d.max(s.sharpe),
            )
        },
    )
}

const LB_HEAD: &str = "| # | Strategy | Symbols | CAGR | CAGR 90% CI | B&H CAGR | Sharpe | Sharpe 90% CI | DSR | Max DD (year-end) | B&H max DD | Folds beating B&H | Folds (years) | Flags |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n";

/// `1.2% to 9.8%`, or a dash.
fn iv_pct(i: Option<Interval>) -> String {
    i.map_or_else(|| "–".into(), |i| format!("{} to {}", pct(i.lo), pct(i.hi)))
}

/// `0.41 to 2.30`, or a dash.
fn iv_num(i: Option<Interval>) -> String {
    i.map_or_else(|| "–".into(), |i| format!("{:.2} to {:.2}", i.lo, i.hi))
}

/// The first `n` leaderboard rows that trade no puts, with their leaderboard positions.
pub fn top_no_puts(lb: &[Entry], n: usize) -> Vec<(usize, &Entry)> {
    lb.iter()
        .enumerate()
        .filter(|(_, e)| !e.puts)
        .take(n)
        .collect()
}

fn entry_row(i: usize, e: &Entry) -> String {
    let mut flags = Vec::new();
    if e.puts {
        flags.push("PUTS");
    }
    if e.options {
        flags.push("options†");
    }
    if e.high_beta {
        flags.push("high-beta");
    }
    if !e.aligned {
        flags.push("mid-year folds");
    }
    if !e.runnable {
        flags.push("not runnable");
    }
    if !e.luck.survives() {
        flags.push("luck?");
    }
    format!(
        "| {} | {} | {} | {} | {} | {} | {:.2} | {} | {} | {} | {} | {:.0}% | {} ({:.1}) | {} |\n",
        i + 1,
        e.strategy,
        e.symbols,
        pct(e.stats.cagr),
        iv_pct(e.luck.cagr),
        pct(e.bh.cagr),
        e.stats.sharpe,
        iv_num(e.luck.sharpe),
        e.luck.dsr.map_or_else(|| "–".into(), |d| format!("{d:.2}")),
        pct(e.stats.max_dd),
        pct(e.bh.max_dd),
        e.hit * 100.0,
        e.folds,
        e.stats.years,
        flags.join(", ")
    )
}

/// How the leaderboard's intervals are built, in words.
pub fn ci_text(ci: CiMethod) -> String {
    let base = format!(
        "The row's yearly returns are resampled with replacement {} times (fixed seed, so reruns match), and the 90% interval of the compound growth per year (CAGR) and of the Sharpe is read from the draws.",
        thousands(BOOT_DRAWS)
    );
    match ci {
        CiMethod::Percentile => format!("{base} It runs from the 5th to the 95th percentile of the draws. With 5 to 22 yearly points this interval leans high on Sharpe (a resample repeats years, which narrows its spread and lifts mean/stdev), so read the lower end; `--ci bca` corrects it."),
        CiMethod::Bca => format!("{base} It is bias-corrected and accelerated (BCa, Efron 1987): the plain 5th-to-95th percentile interval leaned high with 5 to 22 yearly points (a resample repeats years, which narrows its spread and lifts mean/stdev), so BCa moves both ends by the draws' median bias against the row's own estimate and by the skew a leave-one-out jackknife measures. `docs/lab/study/study.md` compares it with the percentile and jackknife intervals on these rows and checks coverage on simulated years with a known Sharpe."),
        CiMethod::Jackknife => "Leave-one-out jackknife: the bias-corrected estimate plus or minus Student's t (n - 1 degrees of freedom) times the jackknife standard error; no resampling.".to_string(),
    }
}

/// The "Is it luck?" section of `zoo.md`: deflated Sharpe survivors and the blends' bootstrap.
pub fn luck_md(lb: &[Entry], strict: &[ZResult], ci: CiMethod) -> String {
    let (trials, var, sr0) = trial_stats(lb);
    let ranked = lb.iter().filter(|e| e.ranked).count();
    let pass = |v: &[&Entry]| v.iter().filter(|e| e.luck.survives()).count();
    let top10: Vec<&Entry> = lb.iter().take(10).collect();
    let top50: Vec<&Entry> = lb.iter().take(50).collect();
    let all: Vec<&Entry> = lb.iter().collect();
    let np: Vec<&Entry> = top_no_puts(lb, 10).into_iter().map(|x| x.1).collect();
    let tested = lb
        .iter()
        .filter(|e| e.yearly.len() >= MIN_LUCK_FOLDS)
        .count();
    let psr_pass = lb
        .iter()
        .filter(|e| e.luck.psr.is_some_and(|p| p >= DSR_PASS))
        .count();
    let survivors: Vec<&Entry> = lb.iter().filter(|e| e.luck.survives()).collect();
    let mut md = String::from("## Is it luck?\n\n");
    let _ = writeln!(
        md,
        "{} strategy x symbol rows were tested, so the best of them look good partly by chance. Three checks, all on each row's full yearly out-of-sample folds:\n",
        thousands(trials)
    );
    let _ = writeln!(
        md,
        "- **Interval ({}).** {} A wide interval means a few years carry the number.\n\
         - **PSR** (probabilistic Sharpe ratio, Bailey and Lopez de Prado 2012): the chance that the row's true Sharpe is above 0, given how many years it has, their skew and their fat tails, as if it were the only strategy ever tried.\n\
         - **DSR** (deflated Sharpe ratio, Bailey and Lopez de Prado 2014): the same chance, measured against the Sharpe that the best of {} strategies with no skill at all would show by luck. Annual Sharpe varies across the {} rows with at least five full folds with a variance of {:.2}, so the luckiest of {} coin-flippers is expected to show an annual Sharpe of about **{:.2}**. A row survives when its DSR is at least {:.2}; rows that do not are marked `luck?` on the leaderboard. Rows with fewer than {} full folds get no interval, PSR or DSR, and count as not surviving.\n",
        ci.label(),
        ci_text(ci),
        thousands(trials),
        thousands(ranked),
        var,
        thousands(trials),
        sr0,
        DSR_PASS,
        MIN_LUCK_FOLDS
    );
    let _ = writeln!(
        md,
        "**{} of the top 10 leaderboard rows, {} of the top 50 and {} of all {} rows survive the deflated Sharpe test ({} of the top 10 without puts).** Ignoring how many rows were tried, {} of the {} rows with enough folds would pass a plain PSR test at {:.2}: that gap is the luck a one-strategy backtest would not show.\n",
        pass(&top10),
        pass(&top50),
        thousands(pass(&all)),
        thousands(trials),
        pass(&np),
        thousands(psr_pass),
        thousands(tested),
        DSR_PASS
    );
    if survivors.is_empty() {
        let _ = writeln!(
            md,
            "In plain words: no single row's record is long and steady enough to be told apart from the best of {} lucky draws. With at most about 20 yearly folds, a row needs a Sharpe well above {:.2} with few bad years to pass. Read every Sharpe on the leaderboard as an upper bound, and prefer the blends, which pick walk-forward.\n",
            thousands(trials),
            sr0
        );
    } else {
        let names: Vec<String> = survivors
            .iter()
            .take(10)
            .map(|e| {
                format!(
                    "{} on {} (Sharpe {:.2}, DSR {:.2}, {} full folds{})",
                    e.strategy,
                    e.symbols,
                    e.stats.sharpe,
                    e.luck.dsr.unwrap_or(0.0),
                    e.yearly.len(),
                    if e.puts { ", puts" } else { "" }
                )
            })
            .collect();
        let _ = writeln!(
            md,
            "In plain words: most rows near the top of the table could be the luckiest of {} draws rather than skill. The ones whose record is long and steady enough to clear the bar{}: {}.{}\n",
            thousands(trials),
            if survivors.len() > 10 { " (first 10)" } else { "" },
            names.join("; "),
            match survivors.iter().filter(|e| !e.puts).count() {
                0 if survivors.iter().all(|e| e.options) => " None of them could go in a blend: every survivor trades puts, which stay out of the blends, and is priced with Black-Scholes model prices rather than historical option chains, so even these may be flattered.".to_string(),
                0 => " None of them could go in a blend: every survivor trades puts, which stay out of the blends.".to_string(),
                k if k < survivors.len() => format!(" {k} of them trade no puts; rows that trade puts stay out of every blend whatever their DSR."),
                _ => String::new(),
            }
        );
    }
    let _ = write!(md, "Blends: each method's full calendar years are resampled together with SPY's same years ({} draws). The chance it beat SPY is the share of draws in which the blend compounded faster than SPY (or had the higher Sharpe). Intervals: {}, from the blend's side of the same draws. The partial last year is left out of the intervals, so they can sit apart from the CAGR over the whole span.", thousands(BOOT_DRAWS), ci.label());
    md.push_str(" The methods pick walk-forward and are not deflated by the number of rows, but seven methods are seven tries: the best of them is flattered too.\n\n");
    md.push_str("| Method | Full years | CAGR | CAGR 90% CI | Sharpe | Sharpe 90% CI | Chance CAGR beat SPY | Chance Sharpe beat SPY |\n|---|---|---|---|---|---|---|---|\n");
    for r in strict {
        let s = r.stats();
        match method_luck_with(r, BOOT_DRAWS, seed_of(&r.id), ci) {
            Some(l) => {
                let _ = writeln!(
                    md,
                    "| {} | {} | {} | {} | {:.2} | {} | {:.0}% | {:.0}% |",
                    r.name,
                    l.years,
                    pct(s.cagr),
                    iv_pct(Some(l.cagr)),
                    s.sharpe,
                    iv_num(Some(l.sharpe)),
                    l.p_cagr_beats_spy * 100.0,
                    l.p_sharpe_beats_spy * 100.0
                );
            }
            None => {
                let _ = writeln!(
                    md,
                    "| {} | – | {} | – | {:.2} | – | – | – |",
                    r.name,
                    pct(s.cagr),
                    s.sharpe
                );
            }
        }
    }
    if let Some(r) = strict.first() {
        let s = r.spy_stats();
        let iv = spy_luck(r, BOOT_DRAWS, seed_of("SPY"), ci);
        let _ = writeln!(
            md,
            "| SPY buy-and-hold | {} | {} | {} | {:.2} | {} | | |",
            r.years.iter().filter(|y| !y.partial).count(),
            pct(s.cagr),
            iv_pct(iv.map(|x| x.0)),
            s.sharpe,
            iv_num(iv.map(|x| x.1))
        );
    }
    md.push('\n');
    md
}

/// The whole of `zoo.md`.
#[allow(clippy::too_many_arguments)]
pub fn zoo_md(
    z: &Zoo,
    lb: &[Entry],
    strict: &[ZResult],
    interp: &[ZResult],
    counts: (usize, usize, usize),
    corr_stats: (usize, f64, f64, f64, f64),
    exported: &[String],
    cost_bps: f64,
    allow_puts: bool,
    command: &str,
    ci: CiMethod,
) -> String {
    let (aligned, interpolated, strict_pool) = counts;
    let strategies: BTreeSet<&str> = lb.iter().map(|e| e.strategy.as_str()).collect();
    let symbols: BTreeSet<&str> = lb.iter().map(|e| e.symbols.as_str()).collect();
    let puts = lb.iter().filter(|e| e.puts).count();
    let spy = strict[0].spy_stats();
    let mut md =
        String::from("# Strategy zoo: every lab strategy x symbol, blended walk-forward\n\n");
    let _ = write!(
        md,
        "Generated by `{command}`. Do not edit by hand; rerun the command.\n\n\
         **Backtests and paper results do not guarantee live returns.** Everything below is a \
         historical simulation on yearly out-of-sample folds with the biases listed under \
         Caveats; read the spread across methods, not the best line.\n\n## Headline\n\n"
    );
    let _ = writeln!(
        md,
        "- Strategies tested: **{}** strategy x symbol rows ({} strategies on {} symbols and baskets), {} out-of-sample folds from {} result files of earlier lab runs on real daily data. {} rows trade puts: they are on the leaderboard, marked, and {} blend.",
        thousands(lb.len()),
        strategies.len(),
        symbols.len(),
        thousands(z.folds.len()),
        z.files.len(),
        thousands(puts),
        if allow_puts { "allowed in every" } else { "in no" }
    );
    let _ = writeln!(
        md,
        "- Blend pool: {} rows have calendar-year folds and are blended as recorded; {} of those trade no puts and can run as an app sleeve. ({} rows in all are baskets larger than their strategy's symbol limit in today's catalog: leaderboard only.) The other {} rows start their folds mid-year (late listings, other runs); they enter only the interpolated sensitivity check below ({} of them have at least one usable calendar year).",
        thousands(aligned),
        thousands(strict_pool),
        thousands(lb.iter().filter(|e| !e.runnable).count()),
        thousands(lb.len() - aligned),
        thousands(interpolated)
    );
    let _ = writeln!(
        md,
        "- Test period: {} ({} calendar years{}), yearly rebalancing, each year's weights from folds that ended before it began, {cost_bps:.0} bps per unit of weight moved.\n",
        strict[0].period(),
        strict[0].years.len(),
        if strict[0].years.last().is_some_and(|y| y.partial) {
            ", the last one partial"
        } else {
            ""
        }
    );
    md.push_str(&methods_table(strict));
    md.push_str("\n† Share of the blend's profit (before costs) that came from option strategies, whose prices are synthetic (Black-Scholes model prices, no historical chains).\n");
    let (clo, chi, slo, shi) = spread(strict);
    let _ = writeln!(
        md,
        "\nAcross the {} constructions (baseline excluded) CAGR runs from {} to {} and Sharpe from {:.2} to {:.2}; SPY: {} CAGR, Sharpe {:.2}, year-end drawdown {}. The methods and their settings were fixed before the first run and none was tuned on these results.\n",
        strict.iter().filter(|r| !r.baseline).count(),
        pct(clo),
        pct(chi),
        slo,
        shi,
        pct(spy.cagr),
        spy.sharpe,
        pct(spy.max_dd)
    );
    let top_puts = lb.iter().take(10).filter(|e| e.puts).count();
    let _ = write!(
        md,
        "Top 10 single strategies without puts (from the leaderboard below, which ranks by annual Sharpe with the stdev floored at 5%, rows with at least five full folds first; {top_puts} of the overall top 10 trade puts):\n\n"
    );
    md.push_str(LB_HEAD);
    for (i, e) in top_no_puts(lb, 10) {
        md.push_str(&entry_row(i, e));
    }
    let beat = top_no_puts(lb, 10)
        .iter()
        .filter(|(_, e)| e.stats.cagr > e.bh.cagr)
        .count();
    let _ = write!(
        md,
        "\n{beat} of these 10 had a higher CAGR than buy-and-hold of their own symbols over the same folds; where they lead, it is on Sharpe and drawdown, not return."
    );
    md.push_str("\nPicking these ten by their whole-period numbers is hindsight; only the blends above choose walk-forward.\n\n![equity](equity.svg)\n\nCurves in `equity.csv`, every pick in `blends.csv`, every row in `leaderboard.csv`.\n\n");

    md.push_str(&luck_md(lb, strict, ci));

    md.push_str("## Sensitivity: all rows, folds interpolated onto calendar years\n\n");
    md.push_str("The same methods on every row, with mid-year folds spread onto calendar years (constant growth inside a fold, a year's record readable only after its last fold ended). Interpolation smooths yearly returns, which flatters Sharpe and drawdown, and part of a year's return comes from the next year's months, so this table is a check on whether the wider pool changes the picture, not a result to trade on. It is not exported.\n\n");
    if interp.is_empty() {
        md.push_str("Not run: no year where every method could pick.\n\n");
    } else {
        let _ = writeln!(md, "Period: {}.\n", interp[0].period());
        md.push_str(&methods_table(interp));
        let (a, b, c, d) = spread(interp);
        let _ = writeln!(
            md,
            "\nCAGR from {} to {}, Sharpe from {c:.2} to {d:.2}.\n",
            pct(a),
            pct(b)
        );
    }

    md.push_str("## Year by year (strict pool)\n\n| Year | SPY |");
    for r in strict {
        let _ = write!(md, " {} |", r.method.replace('_', " "));
    }
    md.push_str("\n|---|---|");
    md.push_str(&"---|".repeat(strict.len()));
    md.push('\n');
    for (k, y) in strict[0].years.iter().enumerate() {
        let _ = write!(
            md,
            "| {}{} | {} |",
            y.year,
            if y.partial {
                format!(" (to {})", y.end)
            } else {
                String::new()
            },
            pct(y.spy)
        );
        for r in strict {
            let _ = write!(md, " {} |", pct(r.years[k].ret));
        }
        md.push('\n');
    }

    let (pairs, mean, above, same, diff) = corr_stats;
    md.push_str("\n## Correlation\n\n");
    let _ = writeln!(
        md,
        "- Among the blendable rows with at least eight full calendar years in common ({} pairs), yearly returns correlate {:.2} on average and {:.0}% of pairs are above 0.5. Rows on the same symbol correlate {:.2} on average, rows on different symbols {:.2}. The low average mostly reflects strategies that sit in cash much of the time; it does not make a thousand rows a thousand independent edges. With 8 to 19 yearly points per pair a correlation has to be beyond roughly +/-0.5 to be told apart from zero, so the correlation-aware method filters on a noisy signal.",
        thousands(pairs),
        mean,
        above * 100.0,
        same,
        diff
    );
    md.push_str("- Mean trailing pairwise correlation of each method's picks (averaged over years; from at most five yearly points per pair, so noisy):\n\n| Method | Mean correlation of picks |\n|---|---|\n");
    for r in strict.iter().filter(|r| !r.baseline) {
        let v: Vec<f64> = r.years.iter().filter_map(|y| y.avg_corr).collect();
        let _ = writeln!(
            md,
            "| {} | {} |",
            r.name,
            if v.is_empty() {
                "n/a".to_string()
            } else {
                format!("{:.2}", v.iter().sum::<f64>() / v.len() as f64)
            }
        );
    }

    md.push_str("\n## Exported blends\n\nEach construction's picks for its last year, as an always-on allocating blend on SPY (no trend filter: none of the methods used one), sleeves at the catalog's default parameters (the configs the lab chose each year are in `blends.csv` and in each history's notes), weights rounded down to 0.01%. Files: `blends/<id>.json` (a `bm_blend::Blend`) and `history/<id>-folds.json` (a `bm_blend::history::BlendRun` with the yearly curve). The fold-blend proof recipes are exported the same way (`proof-*`).\n\n");
    for r in strict.iter().filter(|r| !r.baseline) {
        if let Some(y) = r.years.last() {
            let picks: Vec<String> = y
                .picks
                .iter()
                .map(|p| format!("{} {}", p.sleeve(p.weight).label(), pct(p.weight)))
                .collect();
            let _ = writeln!(md, "- `{}` ({}): {}.", r.id, y.year, picks.join(", "));
        }
    }
    let _ = writeln!(md, "\nWritten: {}.", exported.join(", "));

    let _ = write!(md, "\n## Leaderboard (top 50)\n\nEvery row's own folds chained: CAGR over its whole span, Sharpe = mean/stdev of its full yearly folds (no cash yield subtracted), max drawdown at fold ends. Ranked by Sharpe with the stdev floored at 5% (so a row that barely trades does not top the table), rows with fewer than five full folds after the rest. 90% CI: {} of the row's full folds; DSR: deflated Sharpe ratio; `luck?`: DSR below 0.95 or too few folds to test (see Is it luck?). † synthetic option prices. All rows in `leaderboard.csv`.\n\n", ci.label());
    md.push_str(LB_HEAD);
    for (i, e) in lb.iter().take(50).enumerate() {
        md.push_str(&entry_row(i, e));
    }

    md.push_str("\n## Methods\n\n");
    let _ = writeln!(
        md,
        "- Source: {} ({} rows read, {} folds kept, {} duplicates dropped, {} unreadable).",
        z.files.join(", "),
        thousands(z.rows),
        thousands(z.folds.len()),
        thousands(z.duplicates),
        z.bad
    );
    md.push_str("- Each fold's return is already out of sample: the lab chose the strategy's settings on the three years before the fold (by Sharpe) and recorded the fold's return after costs (commission, per-symbol slippage tier, option commission and half-spread). Idle cash earns the engine's cash yield.\n");
    for m in methods() {
        let _ = writeln!(md, "- {} (`{}`): {}.", m.name, m.id, describe(&m));
    }
    let _ = writeln!(
        md,
        "- All methods: put strategies {}; non-put option strategies allowed; weights reset each January; {cost_bps:.0} bps per unit of weight moved (cash at the start).\n\
         - Sharpe here is the mean of full calendar years' returns over their standard deviation with no cash yield subtracted (the same for SPY), so it is not comparable with daily Sharpe ratios. The partial last year counts in the curve, total and CAGR but not in Sharpe.\n\
         - Benchmark: SPY buy-and-hold over the same folds (dividends included through adjusted prices).",
        if allow_puts { "allowed (--allow-puts)" } else { "excluded" }
    );
    md.push_str("\n## Caveats\n\n");
    for c in caveats() {
        let _ = writeln!(md, "- {c}");
    }
    md.push_str("- High-beta names (COIN, MSTR, MARA, ...) have few folds and huge drawdowns inside a year; the concentrated method can hold them. Size anything built from it at the minimum.\n");
    md.push_str("- The exported blends rerun the picks with catalog default parameters, not the tuned configs, so a daily backtest of an exported blend will not match its fold history.\n");
    md
}

// ------------------------------------------------------------------ command

const USAGE: &str = "usage: bm-lab zoo [--lab docs/lab] [--out docs/lab/zoo] [--cost-bps 10] [--allow-puts] [--no-proof] [--ci bca|jackknife|percentile]
       bm-lab zoo --daily --help  (the same from daily bars; needs market data)";

/// Remove earlier exports whose file name starts with one of `prefixes` (and not `keep`).
pub fn clear_exports(out: &Path, prefixes: &[&str], keep: Option<&str>) {
    for d in ["blends", "history"] {
        let Ok(rd) = std::fs::read_dir(out.join(d)) else {
            continue;
        };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".json")
                && prefixes.iter().any(|p| n.starts_with(p))
                && !keep.is_some_and(|k| n.starts_with(k))
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// `bm-lab zoo`.
pub fn main(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a == "--daily") {
        let rest: Vec<String> = args.iter().filter(|a| *a != "--daily").cloned().collect();
        return crate::zoo_daily::main(&rest);
    }
    let mut lab = PathBuf::from("docs/lab");
    let mut out = PathBuf::from("docs/lab/zoo");
    let mut cost_bps = 10.0;
    let mut allow_puts = false;
    let mut proof = true;
    let mut ci = CI_DEFAULT;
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
            "--allow-puts" => allow_puts = true,
            "--no-proof" => proof = false,
            "--ci" => {
                ci = CiMethod::parse(val()?.as_str())
                    .ok_or("bad --ci (bca, jackknife or percentile)")?
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            x => return Err(format!("unknown argument '{x}'\n{USAGE}")),
        }
    }
    let z = load(&lab)?;
    let lb = leaderboard_with(&z, ci);
    let ms = methods();
    let (strict_recs, aligned, _) = calendar_recs(&z, false);
    let strict = run(&strict_recs, &ms, cost_bps, allow_puts)?;
    let (interp_recs, _, interpolated) = calendar_recs(&z, true);
    let interp = run(&interp_recs, &ms, cost_bps, allow_puts).unwrap_or_default();
    let strict_pool = lb
        .iter()
        .filter(|e| e.aligned && e.runnable && (allow_puts || !e.puts))
        .count();

    std::fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
    clear_exports(&out, &["zoo-", "proof-"], Some("zoo-daily-"));
    let mut exported = Vec::new();
    let mut rows: BTreeMap<String, Vec<&FoldRec>> = BTreeMap::new();
    for r in &strict_recs {
        rows.entry(r.key()).or_default().push(r);
    }
    for r in strict.iter().filter(|r| !r.baseline) {
        let b = export_blend(r)?;
        write_export(&out, &b, &history(r, &b, &rows, &[]), "folds")?;
        exported.push(format!("`{}`", r.id));
    }
    if proof {
        let l = foldblend::load_dir(&lab)?;
        let pr = foldblend::run(&l.recs, &foldblend::variants(), cost_bps)?;
        let mut prow: BTreeMap<String, Vec<&FoldRec>> = BTreeMap::new();
        for r in &l.recs {
            prow.entry(r.key()).or_default().push(r);
        }
        let note = vec![
            "Converted from the fold-blend proof (docs/lab/blend-proof/proof.md); same picks and numbers.".to_string(),
        ];
        for v in pr.iter().filter(|v| v.variant.rank != Rank::All) {
            let r = from_proof(v);
            let b = export_blend(&r)?;
            write_export(&out, &b, &history(&r, &b, &prow, &note), "folds")?;
            exported.push(format!("`{}`", r.id));
        }
    }
    let mut command = String::from("bm-lab zoo");
    for a in args {
        command.push(' ');
        command.push_str(a);
    }
    let corr_stats = pool_correlation(&strict_recs, allow_puts);
    crate::cli::write(
        &out.join("zoo.md"),
        &zoo_md(
            &z,
            &lb,
            &strict,
            &interp,
            (aligned, interpolated, strict_pool),
            corr_stats,
            &exported,
            cost_bps,
            allow_puts,
            &command,
            ci,
        ),
    )?;
    crate::cli::write(&out.join("leaderboard.csv"), &leaderboard_csv(&lb))?;
    crate::cli::write(
        &out.join("blends.csv"),
        &blends_csv(&[("strict", &strict), ("interpolated", &interp)]),
    )?;
    crate::cli::write(&out.join("equity.csv"), &equity_csv(&strict))?;
    crate::cli::write(&out.join("equity.svg"), &chart(&strict))?;
    println!(
        "{} strategy x symbol rows tested; {} blendable without interpolation",
        thousands(lb.len()),
        thousands(strict_pool)
    );
    let spy = strict[0].spy_stats();
    for r in &strict {
        let s = r.stats();
        println!(
            "{:<14} CAGR {:>6} Sharpe {:.2} maxDD {:>6} total {:>8}",
            r.method,
            pct(s.cagr),
            s.sharpe,
            pct(s.max_dd),
            pct(s.total)
        );
    }
    println!(
        "{:<14} CAGR {:>6} Sharpe {:.2} maxDD {:>6} total {:>8}  ({})",
        "SPY",
        pct(spy.cagr),
        spy.sharpe,
        pct(spy.max_dd),
        pct(spy.total),
        strict[0].period()
    );
    println!("top 10 single strategies without puts (leaderboard rank):");
    for (i, e) in top_no_puts(&lb, 10) {
        println!(
            "  #{} {} on {}: CAGR {} Sharpe {:.2} maxDD {} ({} folds)",
            i + 1,
            e.strategy,
            e.symbols,
            pct(e.stats.cagr),
            e.stats.sharpe,
            pct(e.stats.max_dd),
            e.folds
        );
    }
    eprintln!(
        "wrote {}/{{zoo.md,leaderboard.csv,blends.csv,equity.csv,equity.svg,blends/,history/}}",
        out.display()
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn line(s: &mut String, strat: &str, sym: &str, start: &str, end: &str, r: f64, bh: f64) {
        let _ = writeln!(
            s,
            ",{strat},{sym},sharpe,1,{start},{end},cfg{r},1.0,1.0,{r},{bh},{r},3"
        );
    }

    /// SPY and a few rows over 2010-2018 (2018 partial), one put row, one high-beta row and
    /// one row whose folds start in May.
    fn csv() -> String {
        let mut s = format!("{HEADER}\n");
        for y in 2010..=2018 {
            let (st, en) = (
                format!("{y}-01-04"),
                if y == 2018 {
                    "2018-12-07".to_string()
                } else {
                    format!("{}-01-04", y + 1)
                },
            );
            let k = (y - 2010) as f64;
            line(&mut s, "golden_cross", "SPY", &st, &en, 0.05, 0.10);
            line(
                &mut s,
                "macd",
                "QQQ",
                &st,
                &en,
                0.10 + 0.02 * (k % 3.0),
                0.12,
            );
            line(
                &mut s,
                "rsi2",
                "QQQ",
                &st,
                &en,
                0.10 + 0.02 * (k % 3.0),
                0.12,
            );
            line(
                &mut s,
                "donchian",
                "IWM",
                &st,
                &en,
                0.08 - 0.03 * (k % 2.0),
                0.09,
            );
            line(
                &mut s,
                "bollinger",
                "AAPL",
                &st,
                &en,
                0.2 * ((k * 1.7).sin()),
                0.2,
            );
            line(&mut s, "macd", "MARA", &st, &en, 0.9 - 0.4 * (k % 2.0), 0.5);
            line(&mut s, "cash_secured_put", "QQQ", &st, &en, 3.0, 0.12);
        }
        for y in 2010..=2017 {
            line(
                &mut s,
                "rsi2",
                "NVDA",
                &format!("{y}-05-28"),
                &format!("{}-05-28", y + 1),
                0.3,
                0.4,
            );
        }
        line(&mut s, "rsi2", "NVDA", "2018-05-28", "2018-12-07", 0.1, 0.1);
        s
    }

    /// Equal JSON, numbers to 1e-12 (the parser may differ in the last bit).
    pub(crate) fn same_json(a: &serde_json::Value, b: &serde_json::Value) {
        use serde_json::Value;
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
                assert!((x - y).abs() <= 1e-12 * x.abs().max(1.0), "{x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len());
                x.iter().zip(y).for_each(|(p, q)| same_json(p, q));
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(x.keys().collect::<Vec<_>>(), y.keys().collect::<Vec<_>>());
                x.iter().for_each(|(k, v)| same_json(v, &y[k]));
            }
            _ => assert_eq!(a, b),
        }
    }

    fn zoo() -> Zoo {
        let mut z = Zoo::default();
        parse_raw(&csv(), "test", &mut z, &mut HashSet::new());
        z
    }

    fn rows_of(recs: &[FoldRec]) -> BTreeMap<String, Vec<&FoldRec>> {
        let mut m: BTreeMap<String, Vec<&FoldRec>> = BTreeMap::new();
        for r in recs {
            m.entry(r.key()).or_default().push(r);
        }
        m
    }

    #[test]
    fn leaderboard_has_every_row_and_marks_puts() {
        let z = zoo();
        assert_eq!(z.bad, 0);
        let lb = leaderboard(&z);
        assert_eq!(lb.len(), 8);
        let put = lb
            .iter()
            .find(|e| e.strategy == "cash_secured_put")
            .unwrap();
        assert!(put.puts && put.aligned);
        let nv = lb.iter().find(|e| e.symbols == "NVDA").unwrap();
        assert!(!nv.aligned && nv.folds == 9 && nv.full_folds == 8);
        assert!(lb.iter().find(|e| e.symbols == "MARA").unwrap().high_beta);
        assert!(!lb.iter().find(|e| e.symbols == "AAPL").unwrap().high_beta);
        // Ranked rows come first, in score order.
        for w in lb.windows(2) {
            assert!(w[0].ranked >= w[1].ranked);
            if w[0].ranked == w[1].ranked {
                assert!(w[0].score >= w[1].score);
            }
        }
        // Constant 30% folds: 30% CAGR over the full folds.
        assert!((nv.stats.sharpe - 0.0).abs() < 1e-12);
        let csv = leaderboard_csv(&lb);
        assert_eq!(csv.lines().count(), 9);
    }

    #[test]
    fn interpolation_keeps_growth_and_never_reads_unfinished_folds() {
        let z = zoo();
        let (strict, aligned, interp0) = calendar_recs(&z, false);
        assert_eq!((aligned, interp0), (7, 0));
        assert!(strict.iter().all(|r| r.symbols != "NVDA"));
        let (all, _, interp) = calendar_recs(&z, true);
        assert_eq!(interp, 1);
        let nv: Vec<&FoldRec> = all.iter().filter(|r| r.symbols == "NVDA").collect();
        // 2010 starts in May: no record. 2011..2017 are full years of constant 30% growth.
        assert_eq!(nv.first().unwrap().year, 2011);
        for r in nv.iter().filter(|r| !r.partial) {
            // Constant growth per day inside each fold: a leap-year fold shifts it slightly.
            assert!((r.ret - 0.3).abs() < 2e-3, "{} {}", r.year, r.ret);
            // The record ends when its last fold ends (in May of the next year).
            assert!(day_of(&r.end).unwrap() > day_of(&format!("{}-12-31", r.year)).unwrap());
        }
        // 2018: Jan-May of the 30% fold and the partial fold to December.
        let last = nv.last().unwrap();
        assert!(last.partial && last.year == 2018);
    }

    #[test]
    fn walk_forward_has_no_lookahead() {
        let z = zoo();
        for interpolate in [false, true] {
            let (recs, _, _) = calendar_recs(&z, interpolate);
            let base = run(&recs, &methods(), 10.0, false).unwrap();
            for y in 2013..=2018 {
                // Rewrite every record that ends after `y` begins: the picks up to `y` must
                // not move.
                let ys = day_of(&format!("{y}-01-04")).unwrap();
                let mut z2 = zoo();
                for f in &mut z2.folds {
                    if day_of(&f.end).unwrap() > ys {
                        f.ret = if f.symbols == "AAPL" { 5.0 } else { -0.9 };
                    }
                }
                let (recs2, _, _) = calendar_recs(&z2, interpolate);
                let other = run(&recs2, &methods(), 10.0, false).unwrap();
                for (a, b) in base.iter().zip(&other) {
                    for (ya, yb) in a.years.iter().zip(&b.years).filter(|(ya, _)| ya.year <= y) {
                        let ka: Vec<(&str, String)> = ya
                            .picks
                            .iter()
                            .map(|p| (p.key.as_str(), format!("{:.12}", p.weight)))
                            .collect();
                        let kb: Vec<(&str, String)> = yb
                            .picks
                            .iter()
                            .map(|p| (p.key.as_str(), format!("{:.12}", p.weight)))
                            .collect();
                        assert_eq!(ka, kb, "{} {} interpolate={interpolate}", a.method, ya.year);
                    }
                }
            }
            // Every pick read only records that ended before its year began.
            let rows = rows_of(&recs);
            for r in &base {
                for y in &r.years {
                    for p in &y.picks {
                        for py in p.prior.keys() {
                            let rec = rows[&p.key].iter().find(|x| x.year == *py).unwrap();
                            assert!(day_of(&rec.end).unwrap() <= day_of(&y.start).unwrap());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn puts_and_high_beta_stay_out_unless_allowed() {
        let (recs, _, _) = calendar_recs(&zoo(), false);
        let res = run(&recs, &methods(), 10.0, false).unwrap();
        for r in &res {
            for p in r.years.iter().flat_map(|y| &y.picks) {
                assert!(!p.puts, "{}", r.method);
                if r.method != "concentrated" && r.method != "all_eligible" {
                    assert!(!p.high_beta, "{}", r.method);
                }
            }
        }
        assert!(res
            .iter()
            .find(|r| r.method == "concentrated")
            .unwrap()
            .years
            .iter()
            .flat_map(|y| &y.picks)
            .any(|p| p.symbols == "MARA"));
        let with = run(&recs, &methods(), 10.0, true).unwrap();
        assert!(with[1].years.iter().flat_map(|y| &y.picks).any(|p| p.puts));
    }

    #[test]
    fn correlation_cap_skips_twins() {
        let (recs, _, _) = calendar_recs(&zoo(), false);
        let rows = rows_of(&recs);
        let pool = Pool {
            options: option_ids(),
            runnable: rows.keys().cloned().collect(),
            allow_puts: false,
        };
        let ms = methods();
        let plain = ms.iter().find(|m| m.id == "top_sharpe").unwrap();
        let capped = ms.iter().find(|m| m.id == "corr_greedy").unwrap();
        // macd on QQQ and rsi2 on QQQ have identical histories (correlation 1).
        let twins = |picks: &[ZPick]| picks.iter().filter(|p| p.symbols == "QQQ").count();
        let ys = day_of("2016-01-04").unwrap();
        let a = select(plain, 2016, ys, &rows, &pool);
        let b = select(capped, 2016, ys, &rows, &pool);
        assert_eq!(twins(&a), 2);
        assert_eq!(twins(&b), 1);
        for (i, p) in b.iter().enumerate() {
            for q in &b[i + 1..] {
                assert!(corr(&p.prior, &q.prior).is_none_or(|c| c <= 0.5));
            }
        }
        let x: BTreeMap<i64, f64> = [(1, 0.1), (2, 0.2), (3, 0.3)].into();
        let y: BTreeMap<i64, f64> = [(1, -0.1), (2, -0.2), (3, -0.3), (4, 9.0)].into();
        assert!((corr(&x, &y).unwrap() + 1.0).abs() < 1e-12);
        assert!(corr(&x, &[(1, 0.1), (2, 0.2)].into()).is_none());
    }

    #[test]
    fn weights_sum_to_one_and_exports_validate() {
        let (recs, _, _) = calendar_recs(&zoo(), false);
        let res = run(&recs, &methods(), 10.0, false).unwrap();
        let rows = rows_of(&recs);
        for r in &res {
            for y in &r.years {
                let s: f64 = y.picks.iter().map(|p| p.weight).sum();
                assert!((s - 1.0).abs() < 1e-9, "{} {}", r.method, y.year);
                assert!(y.picks.iter().all(|p| p.weight > 0.0));
            }
            if r.baseline {
                continue;
            }
            let b = export_blend(r).unwrap();
            assert!(b.is_allocator() && !b.uses_puts());
            assert!(b.sleeves().len() <= MAX_SLEEVES);
            let total: f64 = b.sleeves().iter().map(|s| s.weight).sum();
            assert!(total <= 1.0 + 1e-12 && total > 0.99);
            // The JSON a reader gets back validates too.
            let mut back: Blend =
                serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
            back.validate().unwrap();
            assert_eq!(back, b);

            let h = history(r, &b, &rows, &[]);
            assert_eq!(h.t.len(), r.years.len() + 1);
            assert_eq!(h.equity.len(), h.t.len());
            assert_eq!(h.benchmark.len(), h.t.len());
            assert_eq!((h.equity[0], h.benchmark[0]), (1.0, 1.0));
            assert!(h.t.windows(2).all(|w| w[0] < w[1]));
            assert_eq!(h.source, RunSource::LabFolds);
            assert_eq!(h.bars, "yearly");
            assert!(!h.synthetic_data);
            let last = h.equity[h.equity.len() - 1];
            assert!((last - 1.0 - h.metrics.total_return).abs() < 1e-9);
            let sum: f64 = h.sleeves.iter().map(|s| s.contribution).sum();
            assert!((sum - h.metrics.total_return).abs() < 1e-9, "{}", r.method);
            let text = serde_json::to_string(&h).unwrap();
            let back: BlendRun = serde_json::from_str(&text).unwrap();
            assert_eq!(
                (&back.id, &back.t, &back.sleeves.len()),
                (&h.id, &h.t, &h.sleeves.len())
            );
            same_json(
                &serde_json::to_value(&back).unwrap(),
                &serde_json::to_value(&h).unwrap(),
            );
            let inner: Blend = serde_json::from_str(&h.blend_json).unwrap();
            assert_eq!(inner, b);
        }
        // Too many sleeves for one blend: the baseline cannot be exported.
        let base = res.iter().find(|r| r.baseline).unwrap();
        let mut big = base.clone();
        let p = big.years.last().unwrap().picks[0].clone();
        big.years.last_mut().unwrap().picks = (0..13)
            .map(|i| ZPick {
                key: format!("k{i}"),
                symbols: format!("S{i}"),
                ..p.clone()
            })
            .collect();
        assert!(export_blend(&big).is_err());
    }

    #[test]
    fn rng_is_deterministic_and_uniform() {
        let take = |seed: u64| {
            let mut r = Rng::new(seed);
            (0..5).map(|_| r.next_u64()).collect::<Vec<_>>()
        };
        assert_eq!(take(7), take(7));
        assert_ne!(take(7), take(8));
        // SplitMix64's published first output for seed 0.
        assert_eq!(Rng::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);
        let mut r = Rng::new(BOOT_SEED);
        let mut counts = [0usize; 10];
        let mut sum = 0.0;
        for _ in 0..100_000 {
            let u = r.uniform();
            assert!((0.0..1.0).contains(&u));
            sum += u;
            counts[r.index(10)] += 1;
        }
        assert!((sum / 100_000.0 - 0.5).abs() < 0.005);
        assert!(
            counts.iter().all(|c| (*c as f64 - 10_000.0).abs() < 500.0),
            "{counts:?}"
        );
        assert_eq!(seed_of("a on B"), seed_of("a on B"));
        assert_ne!(seed_of("a on B"), seed_of("a on C"));
        // Same seed, same intervals.
        let rets = [0.1, -0.05, 0.2, 0.03, 0.12, -0.1, 0.07];
        assert_eq!(bootstrap(&rets, 500, 1), bootstrap(&rets, 500, 1));
    }

    #[test]
    fn bootstrap_interval_on_a_known_series() {
        // Ten years alternating 0% and 20%: a resample's growth depends only on how many 20%
        // years it drew, K ~ Binomial(10, 1/2). P(K <= 2) = 5.5% and P(K <= 7) = 94.5%, so the
        // 5th and 95th percentiles sit at K = 2 and K = 8.
        let rets: Vec<f64> = (0..10)
            .map(|i| if i % 2 == 0 { 0.0 } else { 0.2 })
            .collect();
        let (c, s) = bootstrap(&rets, 50_000, 42).unwrap();
        let g = |k: f64| 1.2f64.powf(k / 10.0) - 1.0;
        assert!((c.lo - g(2.0)).abs() < 1e-12, "{}", c.lo);
        assert!((c.hi - g(8.0)).abs() < 1e-12, "{}", c.hi);
        // Sharpe of K 20% years in ten: 0.02 K / (0.2 sqrt(K (10 - K) / 90)).
        let sh = |k: f64| 0.02 * k / (0.2 * (k * (10.0 - k) / 90.0).sqrt());
        assert!((s.lo - sh(2.0)).abs() < 1e-9, "{}", s.lo);
        assert!((s.hi - sh(8.0)).abs() < 1e-9, "{}", s.hi);
        // The point estimates sit inside.
        let point = geo_mean(&rets);
        assert!(c.lo < point && point < c.hi);
        let sp = sharpe_of(&rets).unwrap();
        assert!(s.lo < sp && sp < s.hi);
        // A constant series has no spread: a point interval and no Sharpe draws.
        let (c, s) = bootstrap(&[0.1; 6], 100, 3).unwrap();
        assert!((c.lo - 0.1).abs() < 1e-12 && (c.hi - 0.1).abs() < 1e-12);
        assert_eq!((s.lo, s.hi), (0.0, 0.0));
        assert!(bootstrap(&[0.1], 100, 3).is_none());
        // Quantiles interpolate.
        assert!((quantile_sorted(&[0.0, 1.0, 2.0, 3.0, 4.0], 0.05) - 0.2).abs() < 1e-12);
        assert!((geo_mean(&[0.21, 0.0]) - 0.1).abs() < 1e-12);
    }

    #[test]
    fn bca_and_jackknife_intervals_correct_the_percentile_lean() {
        let rets = [0.12, 0.08, 0.15, -0.05, 0.10, 0.07, 0.20, 0.02];
        assert_eq!(
            bootstrap_ci(&rets, 2_000, 9, CiMethod::Percentile),
            bootstrap(&rets, 2_000, 9)
        );
        let (pc, ps) = bootstrap(&rets, 2_000, 9).unwrap();
        let (bc, bs) = bootstrap_ci(&rets, 2_000, 9, CiMethod::Bca).unwrap();
        let (jc, js) = bootstrap_ci(&rets, 2_000, 9, CiMethod::Jackknife).unwrap();
        let sh = sharpe_of(&rets).unwrap();
        // The bootstrap Sharpe's median sits above the estimate: BCa moves the interval down.
        let (draws_c, draws_s) = bootstrap_draws(&rets, 2_000, 9).unwrap();
        assert!(quantile_sorted(&draws_s, 0.5) > sh);
        assert!(bs.hi < ps.hi && bs.lo < ps.lo, "{bs:?} {ps:?}");
        for iv in [bs, js] {
            assert!(iv.lo < sh && sh < iv.hi);
        }
        for iv in [pc, bc, jc] {
            let g = geo_mean(&rets);
            assert!(iv.lo < g && g < iv.hi);
        }
        assert_eq!(draws_c.len(), 2_000);
        // Same seed, same BCa interval; a constant series still gives the point interval.
        assert_eq!(
            bootstrap_ci(&rets, 2_000, 9, CiMethod::Bca),
            bootstrap_ci(&rets, 2_000, 9, CiMethod::Bca)
        );
        let (c, s) = bootstrap_ci(&[0.1; 6], 100, 3, CiMethod::Bca).unwrap();
        assert!((c.lo - 0.1).abs() < 1e-12 && (c.hi - 0.1).abs() < 1e-12);
        assert_eq!((s.lo, s.hi), (0.0, 0.0));
    }

    #[test]
    fn psr_and_dsr_match_hand_computed_values() {
        // Mean 10%, sample stdev 7.07%: Sharpe sqrt(2), skew 0, kurtosis 2.5.
        // PSR(0) = N(sqrt(2) x 2 / sqrt(1 + 1.5 / 4 x 2)) = N(2.13809) = 0.983745.
        let r = [0.1, 0.2, 0.0, 0.1, 0.1];
        let (m, sd, sk, ku) = moments(&r);
        assert!((m - 0.1).abs() < 1e-12 && (sd - 0.005f64.sqrt()).abs() < 1e-12);
        assert!(sk.abs() < 1e-12 && (ku - 2.5).abs() < 1e-9);
        assert!((psr(&r, 0.0).unwrap() - 0.983_745).abs() < 1e-5);
        // 100 trials whose Sharpes vary with variance 0.25: the luckiest is expected at
        // 0.5 x (0.4228 Z(0.99) + 0.5772 Z(1 - 1/(100 e))) = 1.265301, and DSR = 0.589062.
        assert!((expected_max_sharpe(0.25, 100) - 1.265_301).abs() < 1e-5);
        assert!((dsr(&r, 0.25, 100).unwrap() - 0.589_062).abs() < 1e-4);
        // A skewed series: Sharpe 0.4905, skew -0.5545, kurtosis 2.8879.
        let r2 = [0.3, 0.05, 0.1, -0.2, 0.15, 0.08];
        assert!((psr(&r2, 0.0).unwrap() - 0.824_280).abs() < 1e-5);
        assert!((expected_max_sharpe(0.3, 1564) - 1.851_419).abs() < 1e-5);
        assert!((dsr(&r2, 0.3, 1564).unwrap() - 0.004_865).abs() < 1e-5);
        // More trials, higher bar; no spread, no answer.
        assert!(dsr(&r, 0.25, 10_000).unwrap() < dsr(&r, 0.25, 100).unwrap());
        assert!(psr(&[0.1; 5], 0.0).is_none());
        assert_eq!(expected_max_sharpe(0.25, 1), 0.0);
    }

    #[test]
    fn leaderboard_and_blends_carry_luck() {
        let z = zoo();
        let lb = leaderboard(&z);
        let (trials, var, sr0) = trial_stats(&lb);
        assert_eq!(trials, lb.len());
        assert!(var > 0.0 && sr0 > 0.0);
        for e in &lb {
            if e.yearly.len() >= MIN_LUCK_FOLDS && e.stats.vol > 1e-9 {
                let (c, s) = (e.luck.cagr.unwrap(), e.luck.sharpe.unwrap());
                assert!(c.lo <= c.hi && s.lo <= s.hi, "{}", e.key);
                let p = e.luck.psr.unwrap();
                let d = e.luck.dsr.unwrap();
                assert!((0.0..=1.0).contains(&p) && d <= p, "{}", e.key);
                assert_eq!(e.luck.survives(), d >= DSR_PASS);
            }
            assert_eq!(e.yearly.len(), e.full_folds);
        }
        // The CSV carries the new columns in every row.
        let csv = leaderboard_csv(&lb);
        let head: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
        for c in ["cagr_lo90", "sharpe_hi90", "psr", "dsr", "survives_dsr"] {
            assert!(head.contains(&c), "{c}");
        }
        assert!(csv.lines().all(|l| l.split(',').count() == head.len()));
        let (recs, _, _) = calendar_recs(&z, false);
        let res = run(&recs, &methods(), 10.0, false).unwrap();
        for r in &res {
            let l = method_luck(r, 1_000, seed_of(&r.id)).unwrap();
            assert_eq!(l.years, r.years.iter().filter(|y| !y.partial).count());
            assert!(l.cagr.lo <= l.cagr.hi);
            assert!((0.0..=1.0).contains(&l.p_cagr_beats_spy));
            assert_eq!(Some(l), method_luck(r, 1_000, seed_of(&r.id)));
        }
        let md = luck_md(&lb, &res, CI_DEFAULT);
        assert!(md.contains("## Is it luck?") && md.contains("survive the deflated Sharpe test"));
        assert!(md.contains("| SPY buy-and-hold |"));
    }

    #[test]
    fn weightings() {
        let pick = |key: &str, prior: &[f64]| ZPick {
            key: key.into(),
            strategy: "macd".into(),
            symbols: key.into(),
            source: String::new(),
            weight: 0.0,
            score: 0.0,
            history: prior.len(),
            ret: 0.0,
            cfg: String::new(),
            options: false,
            high_beta: false,
            puts: false,
            prior: prior
                .iter()
                .enumerate()
                .map(|(i, r)| (i as i64, *r))
                .collect(),
        };
        let mut v = vec![
            pick("A", &[0.1, 0.3, 0.1, 0.3]),
            pick("B", &[0.1, 0.1, 0.1, 0.5]),
            pick("C", &[0.4, -0.2, 0.4, -0.2]),
        ];
        for w in [
            Weighting::Equal,
            Weighting::InverseVol,
            Weighting::MinCorr,
            Weighting::Momentum,
        ] {
            weigh(w, &mut v);
            let s: f64 = v.iter().map(|p| p.weight).sum();
            assert!((s - 1.0).abs() < 1e-12);
        }
        // Momentum: B had the best last year.
        weigh(Weighting::Momentum, &mut v);
        assert!(v[1].weight > v[0].weight && v[0].weight > v[2].weight);
        // Inverse vol: C is the most volatile.
        weigh(Weighting::InverseVol, &mut v);
        assert!(v[2].weight < v[0].weight);
    }

    #[test]
    fn report_and_proof_conversion() {
        let z = zoo();
        let lb = leaderboard(&z);
        let (recs, aligned, _) = calendar_recs(&z, false);
        let res = run(&recs, &methods(), 10.0, false).unwrap();
        let (irecs, _, ni) = calendar_recs(&z, true);
        let ires = run(&irecs, &methods(), 10.0, false).unwrap();
        let md = zoo_md(
            &z,
            &lb,
            &res,
            &ires,
            (aligned, ni, 6),
            pool_correlation(&recs, false),
            &["`zoo-top-sharpe`".into()],
            10.0,
            false,
            "bm-lab zoo (test)",
            CI_DEFAULT,
        );
        assert!(md.contains("BCa bootstrap"));
        assert!(md.contains("do not guarantee live returns"));
        assert!(md.contains("Strategies tested: **8**"));
        assert!(md.contains("Survivorship"));
        assert!(md.contains("## Is it luck?"));
        assert!(equity_csv(&res).lines().count() == res[0].years.len() + 2);
        assert!(chart(&res).contains("SPY buy-and-hold"));
        assert!(blends_csv(&[("strict", &res)]).lines().count() > 10);
        assert_eq!(thousands(1564), "1,564");
        assert_eq!(thousands(25334), "25,334");
        assert_eq!(thousands(12), "12");

        let mut l = foldblend::Loaded::default();
        foldblend::parse_folds(&csv(), &mut l, &mut HashSet::new());
        let pr = foldblend::run(&l.recs, &foldblend::variants(), 10.0).unwrap();
        for v in &pr {
            let r = from_proof(v);
            assert_eq!(r.stats(), v.stats());
            assert!(r.id.starts_with("proof-") && !r.id.contains('_'));
            if !r.baseline {
                assert!(export_blend(&r).unwrap().name.starts_with("Proof: "));
            }
        }
    }
}
