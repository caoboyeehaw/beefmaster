//! The pool-size study of `bm-lab generate --holdout` (round 20), on **SYNTHETIC** prices
//! (generated, not market data): how many survivors should an equal-weight pool hold?
//!
//! For each k of [`POOL_KS`] the holdout runs, as equal-weight portfolios (equal money per rule,
//! traded back every `generated_holdout::REBALANCE` bars):
//!
//! * `top`: the first k survivors of `survivors.csv`, whose order is the screen's score (its
//!   full-seed out-of-sample Sharpe, best first);
//! * `family`: k survivors picked round-robin across entry families (`bm_blend::family`), the
//!   best of each family first, then the second best of each, and so on;
//! * `random`: [`POOL_DRAWS`] pools of k rules drawn at random from all generated rules;
//! * `random-survivors`: [`POOL_DRAWS`] pools of k survivors drawn at random (at k = all
//!   survivors, the one pool of all of them).
//!
//! Every pool was fixed before the run (draws from [`POOL_SEED`]). A random kind's numbers are
//! medians over its draws, with the 10th and 90th percentiles of the draws' median Sharpe (how
//! much picking k at random can miss by). The margins are paired over paths: on each path a
//! pool's Sharpe minus the mean Sharpe of the other kind's draws, with paths resampled within
//! each shape (`generated_holdout::paired_bootstrap`).

use std::fmt::Write as _;

use crate::generated::f4;
use crate::generated_holdout::{
    draw, line, paired_bootstrap, sum_cells, sum_on, Boot, Rng, Study, Sum, BOOT, BOOT_SEED,
};
use crate::generated_robust::quantile;
use crate::stress::pct;

/// Pool sizes.
pub const POOL_KS: [usize; 6] = [1, 3, 5, 10, 20, 50];
/// Random pools per size and kind.
pub const POOL_DRAWS: usize = 200;
/// Seed of every random pool.
pub const POOL_SEED: u64 = 0x4F1D_2026_0020_9001;
/// The pool kinds, in report order.
pub const KINDS: [&str; 4] = ["top", "family", "random-survivors", "random"];
/// The paired margins: (stat, pool kind, kind it is set against).
pub const MARGINS: [(&str, &str, &str); 4] = [
    ("top_minus_random", "top", "random"),
    ("family_minus_random", "family", "random"),
    (
        "random_survivors_minus_random",
        "random-survivors",
        "random",
    ),
    ("top_minus_random_survivors", "top", "random-survivors"),
];

/// One equal-weight pool: rule indices into `Study::rules`.
#[derive(Debug, Clone)]
pub struct Pool {
    pub kind: &'static str,
    pub k: usize,
    pub draw: usize,
    pub members: Vec<usize>,
}

/// Indices into the survivors, round-robin across families: the first of each family (in
/// order of first appearance), then the second of each, and so on.
pub fn family_order(fam: &[&str]) -> Vec<usize> {
    let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, f) in fam.iter().enumerate() {
        match groups.iter_mut().find(|g| g.0 == *f) {
            Some(g) => g.1.push(i),
            None => groups.push((f, vec![i])),
        }
    }
    let deepest = groups.iter().map(|g| g.1.len()).max().unwrap_or(0);
    (0..deepest)
        .flat_map(|r| groups.iter().filter_map(move |g| g.1.get(r).copied()))
        .collect()
}

/// Every pool of the study. `surv` are the survivors' rule indices in survivor order, `fam`
/// their families, `n_rules` the number of generated rules.
pub fn pools(surv: &[usize], fam: &[&str], n_rules: usize) -> Vec<Pool> {
    let mut rng = Rng::new(POOL_SEED);
    let order = family_order(fam);
    let mut out = Vec::new();
    for &k in &POOL_KS {
        if k <= surv.len() {
            out.push(Pool {
                kind: "top",
                k,
                draw: 0,
                members: surv[..k].to_vec(),
            });
            out.push(Pool {
                kind: "family",
                k,
                draw: 0,
                members: order[..k].iter().map(|i| surv[*i]).collect(),
            });
        }
        if k < surv.len() {
            for d in 0..POOL_DRAWS {
                let seed = rng.next_u64();
                out.push(Pool {
                    kind: "random-survivors",
                    k,
                    draw: d,
                    members: draw(surv.len(), k, seed)
                        .into_iter()
                        .map(|i| surv[i])
                        .collect(),
                });
            }
        } else if k == surv.len() {
            out.push(Pool {
                kind: "random-survivors",
                k,
                draw: 0,
                members: surv.to_vec(),
            });
        }
        for d in 0..POOL_DRAWS {
            let seed = rng.next_u64();
            out.push(Pool {
                kind: "random",
                k,
                draw: d,
                members: draw(n_rules, k, seed),
            });
        }
    }
    out
}

/// One kind and size over a path set.
#[derive(Debug, Clone, Copy)]
pub struct PoolRow {
    pub kind: &'static str,
    pub k: usize,
    pub draws: usize,
    /// One pool: its numbers; several: the median over the draws of each number.
    pub sum: Sum,
    /// 10th and 90th percentile over the draws of the median Sharpe (NaN for one pool).
    pub draw_p10: f64,
    pub draw_p90: f64,
}

fn of_kind<'a>(st: &'a Study, kind: &'a str, k: usize) -> impl Iterator<Item = usize> + 'a {
    st.pools
        .iter()
        .enumerate()
        .filter(move |(_, p)| p.kind == kind && p.k == k)
        .map(|(q, _)| q)
}

/// Every kind and size over the paths of `set` (see `Study::in_set`).
pub fn pool_rows(st: &Study, set: &str) -> Vec<PoolRow> {
    let mut out = Vec::new();
    for kind in KINDS {
        for k in POOL_KS {
            let sums: Vec<Sum> = of_kind(st, kind, k)
                .map(|q| sum_on(&st.pool_runs[q], &st.paths, |p| st.in_set(p, set)))
                .collect();
            if sums.is_empty() {
                continue;
            }
            let col = |f: fn(&Sum) -> f64| -> Vec<f64> { sums.iter().map(f).collect() };
            let (sum, lo, hi) = if sums.len() == 1 {
                (sums[0], f64::NAN, f64::NAN)
            } else {
                let med = |f: fn(&Sum) -> f64| quantile(&col(f), 0.5);
                let sh = col(|s| s.sharpe_median);
                (
                    Sum {
                        paths: sums[0].paths,
                        sharpe_median: med(|s| s.sharpe_median),
                        sharpe_p10: med(|s| s.sharpe_p10),
                        sharpe_p90: med(|s| s.sharpe_p90),
                        cagr_median: med(|s| s.cagr_median),
                        cagr_p10: med(|s| s.cagr_p10),
                        worst_dd: med(|s| s.worst_dd),
                        dd_median: med(|s| s.dd_median),
                        blowups: quantile(&col(|s| s.blowups as f64), 0.5).round() as usize,
                    },
                    quantile(&sh, 0.1),
                    quantile(&sh, 0.9),
                )
            };
            out.push(PoolRow {
                kind,
                k,
                draws: sums.len(),
                sum,
                draw_p10: lo,
                draw_p90: hi,
            });
        }
    }
    out
}

/// Per path of `set`: the mean Sharpe of the pools of `kind` and size `k` (NaN with none).
fn path_sharpe(st: &Study, kind: &str, k: usize, sel: &[usize]) -> Vec<f64> {
    let qs: Vec<usize> = of_kind(st, kind, k).collect();
    sel.iter()
        .map(|p| {
            let v: Vec<f64> = qs
                .iter()
                .filter_map(|q| st.pool_runs[*q].get(*p).copied().flatten())
                .map(|s| s.sharpe)
                .filter(|x| x.is_finite())
                .collect();
            if v.is_empty() {
                f64::NAN
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            }
        })
        .collect()
}

/// One paired margin of [`MARGINS`] at size `k` over a path set.
#[derive(Debug, Clone, Copy)]
pub struct PoolMargin {
    pub stat: &'static str,
    pub k: usize,
    pub boot: Boot,
}

/// Every margin of [`MARGINS`] at every size over the paths of `set`.
pub fn margins(st: &Study, set: &str) -> Vec<PoolMargin> {
    let sel: Vec<usize> = (0..st.paths.len())
        .filter(|p| st.in_set(&st.paths[*p], set))
        .collect();
    let shape: Vec<usize> = sel.iter().map(|p| st.paths[*p].shape).collect();
    let mut out = Vec::new();
    for (m, (stat, a, b)) in MARGINS.iter().enumerate() {
        for k in POOL_KS {
            let (x, y) = (path_sharpe(st, a, k, &sel), path_sharpe(st, b, k, &sel));
            if x.iter().chain(&y).all(|v| v.is_nan()) {
                continue;
            }
            let d: Vec<f64> = x.iter().zip(&y).map(|(p, q)| p - q).collect();
            let seed = BOOT_SEED ^ 0x2000 ^ ((k as u64) << 8) ^ m as u64;
            out.push(PoolMargin {
                stat,
                k,
                boot: paired_bootstrap(&d, &shape, BOOT, seed),
            });
        }
    }
    out
}

/// The `pool` and `pool_test` lines of `holdout.csv` for the paths of `set`, labelled `label`.
pub fn csv_lines(st: &Study, set: &str, label: &str) -> String {
    let mut s = String::new();
    for r in pool_rows(st, set) {
        let mut cells = vec![
            ("part", "pool".to_string()),
            ("row", format!("{}-{}", r.kind, r.k)),
            ("kind", r.kind.to_string()),
            ("label", label_of(r.kind, r.k)),
            ("shape", label.to_string()),
            ("k", r.k.to_string()),
            ("draws", r.draws.to_string()),
            ("draw_p10", f4(r.draw_p10)),
            ("draw_p90", f4(r.draw_p90)),
        ];
        cells.extend(sum_cells(&r.sum));
        s.push_str(&line(&cells));
    }
    for m in margins(st, set) {
        s.push_str(&line(&[
            ("part", "pool_test".into()),
            ("stat", m.stat.into()),
            ("shape", label.to_string()),
            ("k", m.k.to_string()),
            ("paths", m.boot.n.to_string()),
            ("value", f4(m.boot.value)),
            ("ci_lo", f4(m.boot.lo)),
            ("ci_hi", f4(m.boot.hi)),
            ("p_value", f4(m.boot.p)),
            ("note", "per path: the pool's Sharpe minus the mean Sharpe of the other kind's draws; paths resampled within shape; p = share of resampled means <= 0".into()),
        ]));
    }
    s
}

fn label_of(kind: &str, k: usize) -> String {
    match kind {
        "top" => format!("the top {k} survivors by screen score, equal weight"),
        "family" => format!("{k} survivors round-robin across families, equal weight"),
        "random-survivors" => format!("{k} survivors drawn at random, equal weight"),
        _ => format!("{k} rules drawn at random from all rules, equal weight"),
    }
}

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn dd(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn ci(b: &Boot) -> String {
    if b.value.is_finite() {
        format!("{:+.2} ({:+.2} to {:+.2})", b.value, b.lo, b.hi)
    } else {
        "n/a".into()
    }
}

/// A table by pool size with, per column (label, study, path set): the top k's and the random
/// k's median Sharpe and the margin top k - random k.
pub fn set_table(cols: &[(String, &Study, &str)]) -> String {
    let mut md = String::new();
    let mut head = String::from("| k |");
    let mut sep = String::from("|---:|");
    for (label, st, set) in cols {
        let n = st.paths.iter().filter(|p| st.in_set(p, set)).count();
        let _ = write!(
            head,
            " {label} ({n} paths): top / random | {label}: top - random |"
        );
        sep.push_str("---:|---:|");
    }
    let _ = writeln!(md, "{head}\n{sep}");
    let per: Vec<(Vec<PoolRow>, Vec<PoolMargin>)> = cols
        .iter()
        .map(|(_, st, set)| (pool_rows(st, set), margins(st, set)))
        .collect();
    for k in POOL_KS {
        let mut l = format!("| {k} |");
        for (rows, ms) in &per {
            let t = find(rows, "top", k).map_or(f64::NAN, |x| x.sum.sharpe_median);
            let r = find(rows, "random", k).map_or(f64::NAN, |x| x.sum.sharpe_median);
            let m = margin(ms, "top_minus_random", k).map_or("n/a".into(), |b| ci(&b));
            let _ = write!(l, " {} / {} | {m} |", sh(t), sh(r));
        }
        let _ = writeln!(md, "{l}");
    }
    md
}

fn find(rows: &[PoolRow], kind: &str, k: usize) -> Option<PoolRow> {
    rows.iter().find(|r| r.kind == kind && r.k == k).copied()
}

fn margin(ms: &[PoolMargin], stat: &str, k: usize) -> Option<Boot> {
    ms.iter()
        .find(|m| m.stat == stat && m.k == k)
        .map(|m| m.boot)
}

/// The pool-size section of `holdout.md`. `groups` are the path sets to break the margins
/// down by (label, set).
pub fn markdown(st: &Study, groups: &[(&str, &str)]) -> String {
    let mut md = String::new();
    let rows = pool_rows(st, "all");
    let ms = margins(st, "all");
    let n = st.paths.len();
    let _ = writeln!(md, "## Pool size (SYNTHETIC scenarios)\n");
    let _ = writeln!(md, "How many survivors should an equal-weight pool hold? Each pool holds equal money in k rules, traded back every {} bars. `top k`: the first k survivors by screen score (`survivors.csv` order: the screen's full-seed out-of-sample Sharpe, best first). `family k`: k survivors round-robin across entry families (the best of each family, then the second best, ...). `random survivors`: {POOL_DRAWS} pools of k survivors drawn at random. `random k`: {POOL_DRAWS} pools of k rules drawn at random from all {} rules. A random kind shows the median over its draws, with the 10th to 90th percentile of the draws' median Sharpe in brackets. Over all {n} paths.\n", crate::generated_holdout::REBALANCE, st.rules.len());
    let _ = writeln!(md, "| k | top k: Sharpe median (p10) | top k: CAGR median / p10 | top k: worst DD | family k: Sharpe | random survivors: Sharpe (draws p10 to p90) | random k: Sharpe (draws p10 to p90) | random k: CAGR median / p10 | random k: worst DD |");
    let _ = writeln!(md, "|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    for k in POOL_KS {
        let t = find(&rows, "top", k);
        let f = find(&rows, "family", k);
        let s = find(&rows, "random-survivors", k);
        let r = find(&rows, "random", k);
        let draws = |x: &Option<PoolRow>| {
            x.map_or("n/a".into(), |x| {
                if x.draws > 1 {
                    format!(
                        "{} ({} to {})",
                        sh(x.sum.sharpe_median),
                        sh(x.draw_p10),
                        sh(x.draw_p90)
                    )
                } else {
                    sh(x.sum.sharpe_median)
                }
            })
        };
        let _ = writeln!(
            md,
            "| {k} | {} | {} | {} | {} | {} | {} | {} | {} |",
            t.map_or("n/a".into(), |x| format!(
                "{} ({})",
                sh(x.sum.sharpe_median),
                sh(x.sum.sharpe_p10)
            )),
            t.map_or("n/a".into(), |x| format!(
                "{} / {}",
                pct(x.sum.cagr_median),
                pct(x.sum.cagr_p10)
            )),
            t.map_or("n/a".into(), |x| dd(x.sum.worst_dd)),
            f.map_or("n/a".into(), |x| sh(x.sum.sharpe_median)),
            draws(&s),
            draws(&r),
            r.map_or("n/a".into(), |x| format!(
                "{} / {}",
                pct(x.sum.cagr_median),
                pct(x.sum.cagr_p10)
            )),
            r.map_or("n/a".into(), |x| dd(x.sum.worst_dd)),
        );
    }
    let _ = writeln!(md, "\nPaired margins in Sharpe per path (95% bootstrap interval, paths resampled within shape; all {n} paths):\n");
    let _ = writeln!(
        md,
        "| k | top k - random k | family k - random k | random survivors - random k | top k - random survivors |"
    );
    let _ = writeln!(md, "|---:|---:|---:|---:|---:|");
    for k in POOL_KS {
        let c = |stat: &str| margin(&ms, stat, k).map_or("n/a".into(), |b| ci(&b));
        let _ = writeln!(
            md,
            "| {k} | {} | {} | {} | {} |",
            c("top_minus_random"),
            c("family_minus_random"),
            c("random_survivors_minus_random"),
            c("top_minus_random_survivors")
        );
    }
    if !groups.is_empty() {
        let _ = writeln!(md, "\nBy shape group: median Sharpe of the top k and of the random k (median draw), and the margin top k - random k (95% interval):\n");
        let cols: Vec<(String, &Study, &str)> = groups
            .iter()
            .map(|(label, set)| (label.to_string(), st, *set))
            .collect();
        md.push_str(&set_table(&cols));
    }
    let _ = writeln!(md, "\nChart: `docs/lab/report/gen_holdout_pools.svg` (left: median Sharpe by pool size for each kind, with the random draws' 10th-90th percentile; right: the margin top k - random k by shape group, with its 95% interval).\n");
    md
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_order_is_round_robin() {
        let fam = [
            "trend", "trend", "momentum", "trend", "breakout", "momentum",
        ];
        assert_eq!(family_order(&fam), vec![0, 2, 4, 1, 5, 3]);
        assert!(family_order(&[]).is_empty());
    }

    #[test]
    fn pools_are_fixed_and_well_formed() {
        let surv: Vec<usize> = (100..150).collect();
        let fam: Vec<&str> = (0..50)
            .map(|i| ["trend", "momentum", "breakout"][i % 3])
            .collect();
        let a = pools(&surv, &fam, 5243);
        let b = pools(&surv, &fam, 5243);
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
        for k in POOL_KS {
            let n = |kind: &str| a.iter().filter(|p| p.kind == kind && p.k == k).count();
            assert_eq!(n("top"), 1);
            assert_eq!(n("family"), 1);
            assert_eq!(n("random"), POOL_DRAWS);
            assert_eq!(n("random-survivors"), if k < 50 { POOL_DRAWS } else { 1 });
        }
        for p in &a {
            assert_eq!(p.members.len(), p.k, "{} {}", p.kind, p.k);
            let mut m = p.members.clone();
            m.sort_unstable();
            m.dedup();
            assert_eq!(m.len(), p.k);
            if p.kind != "random" {
                assert!(p.members.iter().all(|i| surv.contains(i)));
            }
        }
        let top3 = a.iter().find(|p| p.kind == "top" && p.k == 3).unwrap();
        assert_eq!(top3.members, vec![100, 101, 102]);
        let fam3 = a.iter().find(|p| p.kind == "family" && p.k == 3).unwrap();
        assert_eq!(fam3.members, vec![100, 101, 102]);
        let fam5 = a.iter().find(|p| p.kind == "family" && p.k == 5).unwrap();
        assert_eq!(fam5.members, vec![100, 101, 102, 103, 104]);
        // The random draws of one size differ.
        let r: Vec<&Pool> = a
            .iter()
            .filter(|p| p.kind == "random" && p.k == 5)
            .collect();
        assert_ne!(r[0].members, r[1].members);
    }
}
