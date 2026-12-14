//! `bm-lab stress`, crash guard section: every catalog strategy with the optional crash guard
//! (`crates/bm-backtest/src/strategies/guard.rs`) runs again at `guard` = 0, 1 and 2 through
//! the same synthetic worlds and seeds as the default rows.
//!
//! **Synthetic prices, not market data.** The question is narrow: in crashes of a known shape,
//! does the guard stop the blow-ups, and what does it cost in a steady bull and in sideways
//! chop (whipsaw)? Guard 0 is run explicitly, not copied, and checked against the default row
//! run by run, so the "before" column is the unguarded strategy itself.

use std::fmt::Write as _;

use bm_backtest::{catalog, StrategyInfo};

use crate::stress::{
    agg, median, pct, Agg, RowDef, RunStats, Scenario, ScenarioResult, BLOWUP_DD, LEVERED,
};

/// Guard levels each guarded strategy runs at (0 = off, the default).
pub const LEVELS: [u8; 3] = [0, 1, 2];

fn is_guarded(i: &StrategyInfo) -> bool {
    i.params.iter().any(|p| p.key == "guard") && !bm_blend::uses_puts(&i.id)
}

/// Catalog ids of the no-put strategies that take the `guard` parameter, in catalog order.
pub fn guarded_strategies() -> Vec<String> {
    catalog()
        .into_iter()
        .filter(is_guarded)
        .map(|i| i.id)
        .collect()
}

/// Row id of `strategy` at guard `level`.
pub fn row_id(strategy: &str, level: u8) -> String {
    format!("{strategy} (guard {level})")
}

/// One row per guarded strategy and level (kind "guarded", so the equal-weight blend of the
/// main report ignores them).
pub(crate) fn rows(only: Option<&[String]>) -> Vec<RowDef> {
    let lev = |s: &[String]| s.iter().any(|x| LEVERED.iter().any(|l| l.0 == x.as_str()));
    let mut v = Vec::new();
    for i in catalog().into_iter().filter(is_guarded) {
        if only.is_some_and(|o| !o.iter().any(|x| x == &i.id)) {
            continue;
        }
        for l in LEVELS {
            v.push(RowDef {
                id: row_id(&i.id, l),
                kind: "guarded",
                strategy: i.id.clone(),
                symbols: Vec::new(),
                family: bm_blend::family(&i.id),
                levered: lev(&i.required_symbols),
                params: vec![("guard".to_string(), f64::from(l))],
            });
        }
    }
    v
}

/// Strategies present in `defs`, in order.
fn strategies(defs: &[RowDef]) -> Vec<&str> {
    let mut v: Vec<&str> = Vec::new();
    for d in defs {
        if !v.contains(&d.strategy.as_str()) {
            v.push(&d.strategy);
        }
    }
    v
}

/// Whether two runs gave the same numbers (Debug prints f64 round-trip exact).
fn same(a: &RunStats, b: &RunStats) -> bool {
    format!("{a:?}") == format!("{b:?}")
}

/// (runs where guard 0 matched the default row, runs compared) for one strategy in one
/// scenario; (0, 0) when the default row did not run.
fn identity(r: &ScenarioResult, strategy: &str) -> (usize, usize) {
    match (r.stats.get(strategy), r.stats.get(&row_id(strategy, 0))) {
        (Some(d), Some(g)) => {
            let n = d.len().max(g.len());
            let k = d.iter().zip(g).filter(|(a, b)| same(a, b)).count();
            (k, n)
        }
        _ => (0, 0),
    }
}

pub(crate) fn csv(scs: &[Scenario], defs: &[RowDef], res: &[ScenarioResult]) -> String {
    let mut s = String::from(
        "data,scenario,strategy,guard,family,leveraged,seeds,ret_median,ret_worst,max_dd_median,\
         max_dd_worst,time_in_market,crash_ret_median,cut_before_trough,exposed_seeds,\
         blowup_seeds,same_as_default,error\n",
    );
    let f = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.4}"));
    for (sc, r) in scs.iter().zip(res) {
        for d in defs {
            let level = d.params.first().map_or(0.0, |p| p.1);
            let a = r.stats.get(&d.id).map(|v| agg(v)).unwrap_or_default();
            let ok = a.n > 0;
            let err = r
                .errors
                .get(&d.id)
                .map_or(String::new(), |e| e.replace([',', '\n'], ";"));
            let same = if level == 0.0 {
                let (k, n) = identity(r, &d.strategy);
                if n == 0 {
                    String::new()
                } else {
                    (k == n).to_string()
                }
            } else {
                String::new()
            };
            let _ = writeln!(
                s,
                "synthetic,{},{},{level},{},{},{},{},{},{},{},{},{},{},{},{},{same},{err}",
                sc.id,
                d.strategy,
                d.family,
                d.levered,
                a.n,
                f(ok.then_some(a.ret)),
                f(ok.then_some(a.ret_worst)),
                f(ok.then_some(a.dd)),
                f(ok.then_some(a.dd_worst)),
                f(ok.then_some(a.exposure)),
                f(a.crash_ret),
                a.cut,
                a.exposed,
                a.blowups,
            );
        }
    }
    s
}

/// Seed summaries of one strategy at each level in one scenario.
fn levels(r: &ScenarioResult, strategy: &str) -> [Option<Agg>; 3] {
    LEVELS.map(|l| r.stats.get(&row_id(strategy, l)).map(|v| agg(v)))
}

/// `a / b / c` for the three levels.
fn trio(v: &[Option<Agg>; 3], f: impl Fn(&Agg) -> String) -> String {
    v.iter()
        .map(|g| g.as_ref().map_or("-".into(), &f))
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Log of 1 + a return, floored so a total loss stays finite.
fn ln1(r: f64) -> f64 {
    (1.0 + r).max(1e-3).ln()
}

/// Effect of guard `l` against guard 0 for one strategy, in log wealth of the median
/// full-run return: the mean gain over the crash scenarios, and the loss in each scenario
/// without a crash (title, loss, return before, return after).
struct Net {
    save: f64,
    calm: Vec<(String, f64, f64, f64)>,
}

fn net(scs: &[Scenario], res: &[ScenarioResult], strategy: &str, l: usize) -> Option<Net> {
    let (mut save, mut calm) = (Vec::new(), Vec::new());
    for (sc, r) in scs.iter().zip(res) {
        let v = levels(r, strategy);
        let (Some(b), Some(g)) = (&v[0], &v[l]) else {
            continue;
        };
        let d = ln1(g.ret) - ln1(b.ret);
        if sc.crash.is_some() {
            save.push(d);
        } else {
            calm.push((sc.title.to_lowercase(), -d, b.ret, g.ret));
        }
    }
    (!save.is_empty() && !calm.is_empty()).then(|| Net {
        save: save.iter().sum::<f64>() / save.len() as f64,
        calm,
    })
}

/// Plain verdict on guard `l` for one strategy.
fn verdict(blow0: usize, blow: usize, crash0: f64, crash: f64, n: Option<&Net>) -> String {
    let Some(n) = n else {
        return "not enough scenarios to judge".into();
    };
    if blow >= blow0 && crash <= crash0 + 0.05 {
        return "does not help (no fewer blow-ups, no smaller crash-window loss)".into();
    }
    if n.save <= 0.0 {
        return "does not pay (smaller crash-window losses, but the crash runs end no richer)"
            .into();
    }
    let Some(worst) = n
        .calm
        .iter()
        .filter(|c| c.1 > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return format!(
            "helps at no cost in the calm runs (crash run {:+.2} log points)",
            n.save
        );
    };
    let k = n.save / worst.1;
    let terms = format!(
        "crash run {:+.2} log points, {} run {:+.2}",
        n.save, worst.0, -worst.1
    );
    if k < 1.0 {
        format!("costs more than it saves ({terms})")
    } else if k < 2.0 {
        format!("marginal ({terms}: pays only if a crash comes at least once per {k:.1} such runs)")
    } else {
        format!("helps ({terms}: pays at one crash per {k:.1} such runs)")
    }
}

pub(crate) fn markdown(scs: &[Scenario], defs: &[RowDef], res: &[ScenarioResult]) -> String {
    let strats = strategies(defs);
    if strats.is_empty() {
        return String::new();
    }
    let seeds = res
        .iter()
        .flat_map(|r| r.stats.values().map(Vec::len))
        .max()
        .unwrap_or(0);
    let crash_scs: Vec<(usize, &Scenario)> = scs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.crash.is_some())
        .collect();
    let calm_scs: Vec<(usize, &Scenario)> = scs
        .iter()
        .enumerate()
        .filter(|(_, s)| s.crash.is_none())
        .collect();
    let (mut same_k, mut same_n) = (0, 0);
    for r in res {
        for s in &strats {
            let (k, n) = identity(r, s);
            same_k += k;
            same_n += n;
        }
    }
    let ticks = |v: &[&str]| -> String {
        v.iter()
            .map(|s| format!("`{s}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let mut md = String::from("## Crash guard\n\n");
    let _ = write!(
        md,
        "{} strategies have an optional crash guard (`guard`, off by default; \
         `crates/bm-backtest/src/strategies/guard.rs`): {}. Each ran again at **guard 1** (market \
         signals: to cash while an equal-weight index of its symbols is below its 200-bar SMA or \
         ^VIX is above 35 or above ^VIX3M; scaled down while the index's 20-bar vol is above the \
         90th percentile of its past year) and **guard 2** (also an equity drawdown stop: 25% \
         below the peak, then 21 bars in cash), through the same worlds and seeds as the default \
         rows. The thresholds are the guard's round-number defaults, not fitted. ",
        strats.len(),
        ticks(&strats)
    );
    if same_n > 0 {
        let _ = write!(
            md,
            "Guard 0 was run, not copied: it reproduced the default row exactly in {same_k} of \
             {same_n} strategy-scenario-seed runs. "
        );
    }
    md.push_str(
        "Two things flatter the guard here: the synthetic ^VIX is a function of the synthetic \
         SPY's own volatility (a cleaner signal than the real one), and the model has no \
         overnight gaps, so exits and the drawdown stop fill near the prices that triggered \
         them. Read these as the most the guard could do, not what it will do.\n\n",
    );

    // ---- conclusions
    md.push_str("**Conclusions** (median of seeds unless counted)\n\n");
    let blowups = |strategy: &str, l: usize, which: &[(usize, &Scenario)]| -> usize {
        which
            .iter()
            .filter_map(|(i, _)| levels(&res[*i], strategy)[l].as_ref().map(|g| g.blowups))
            .sum()
    };
    let runs = seeds * scs.len();
    let all_scs: Vec<(usize, &Scenario)> = scs.iter().enumerate().collect();
    // Median across the crash scenarios of the per-scenario median crash-window return.
    let crash_mid = |strategy: &str, l: usize| -> f64 {
        let mut v: Vec<f64> = crash_scs
            .iter()
            .filter_map(|(i, _)| levels(&res[*i], strategy)[l].as_ref()?.crash_ret)
            .collect();
        median(&mut v)
    };
    let tot: Vec<usize> = (0..3)
        .map(|l| strats.iter().map(|s| blowups(s, l, &all_scs)).sum())
        .collect();
    let _ = writeln!(
        md,
        "- **Blow-ups** (runs with a drawdown of {:.0}% or more, of {runs} per strategy across \
         the {} scenarios), unguarded / guard 1 / guard 2: all {} together {} / {} / {}; {}.",
        100.0 * BLOWUP_DD,
        scs.len(),
        strats.len(),
        tot[0],
        tot[1],
        tot[2],
        strats
            .iter()
            .map(|s| format!(
                "`{s}` {} / {} / {}",
                blowups(s, 0, &all_scs),
                blowups(s, 1, &all_scs),
                blowups(s, 2, &all_scs)
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let still: Vec<String> = strats
        .iter()
        .filter_map(|s| {
            let w: Vec<String> = all_scs
                .iter()
                .filter_map(|(i, sc)| {
                    let g = levels(&res[*i], s)[2].clone()?;
                    (g.blowups > 0).then(|| format!("{} {}/{}", sc.id, g.blowups, g.n))
                })
                .collect();
            (!w.is_empty()).then(|| format!("`{s}` ({})", w.join(", ")))
        })
        .collect();
    let _ = writeln!(
        md,
        "- **Still blew up at guard 2**: {}.",
        if still.is_empty() {
            "none".to_string()
        } else {
            still.join(", ")
        }
    );
    if !crash_scs.is_empty() {
        let _ = writeln!(
            md,
            "- **Crash-window loss** (median across the {} crash shapes of the median return from \
             the crash asset's peak to its trough), unguarded / guard 1 / guard 2: {}.",
            crash_scs.len(),
            strats
                .iter()
                .map(|s| format!(
                    "`{s}` {} / {} / {}",
                    pct(crash_mid(s, 0)),
                    pct(crash_mid(s, 1)),
                    pct(crash_mid(s, 2))
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    for (i, sc) in &calm_scs {
        let spy = res[*i]
            .stats
            .get("hold SPY")
            .map_or("-".into(), |v| pct(agg(v).ret));
        let r = &res[*i];
        let worse: Vec<&str> = strats
            .iter()
            .copied()
            .filter(|s| {
                let v = levels(r, s);
                matches!((&v[0], &v[1]), (Some(b), Some(g)) if g.ret < b.ret - 0.05)
            })
            .collect();
        let _ = writeln!(
            md,
            "- **Cost in the {}** (SPY {spy}; whipsaw: return over the whole run), unguarded / \
             guard 1 / guard 2: {}. Guard 1 gave up more than 5 points in {} of {}.",
            sc.title.to_lowercase(),
            strats
                .iter()
                .map(|s| {
                    let v = levels(r, s);
                    format!("`{s}` {}", trio(&v, |g| pct(g.ret)))
                })
                .collect::<Vec<_>>()
                .join(", "),
            worse.len(),
            strats.len()
        );
    }
    let mut hurt: Vec<String> = Vec::new();
    for s in &strats {
        for (sc, r) in scs.iter().zip(res) {
            let v = levels(r, s);
            let (Some(b), Some(g1), Some(g2)) = (&v[0], &v[1], &v[2]) else {
                continue;
            };
            if g1.ret < b.ret - 0.05 && g2.ret < b.ret - 0.05 {
                hurt.push(format!(
                    "`{s}` {} {} to {} / {}",
                    sc.id,
                    pct(b.ret),
                    pct(g1.ret),
                    pct(g2.ret)
                ));
            }
        }
    }
    let _ = writeln!(
        md,
        "- **Where both guard levels lowered the median return by more than 5 points** \
         (unguarded to guard 1 / guard 2, whole run): {}.",
        if hurt.is_empty() {
            "none".to_string()
        } else {
            hurt.join(", ")
        }
    );
    md.push_str(
        "- **Verdict per strategy**, from the log-wealth change of the median whole-run return: \
         the mean over the crash scenarios against the costlier of the calm ones (the runs are \
         1.5 to 3 years long, so a break-even counts runs, not years; under 2 runs per crash is \
         marked marginal, since crashes this deep are rarer than that):\n",
    );
    for s in &strats {
        let parts: Vec<String> = [1usize, 2]
            .iter()
            .map(|&l| {
                let n = net(scs, res, s, l);
                format!(
                    "guard {l} {}",
                    verdict(
                        blowups(s, 0, &all_scs),
                        blowups(s, l, &all_scs),
                        crash_mid(s, 0),
                        crash_mid(s, l),
                        n.as_ref()
                    )
                )
            })
            .collect();
        let mut but: Vec<String> = Vec::new();
        let left = blowups(s, 2, &all_scs);
        if left > 0 {
            but.push(format!("blew up in {left} of {runs} runs"));
        }
        for (i, sc) in &calm_scs {
            if let Some(g) = &levels(&res[*i], s)[2] {
                if g.ret < 0.0 {
                    but.push(format!(
                        "lost {} in the {}",
                        pct(g.ret).trim_start_matches('-'),
                        sc.title.to_lowercase()
                    ));
                }
            }
        }
        let tail = if but.is_empty() {
            String::new()
        } else {
            let last = but.pop().unwrap_or_default();
            if but.is_empty() {
                format!("; but at guard 2 it still {last}")
            } else {
                format!("; but at guard 2 it still {} and {last}", but.join(", "))
            }
        };
        let _ = writeln!(md, "  - `{s}`: {}{tail}.", parts.join("; "));
    }
    md.push('\n');

    // ---- tables
    let head = |md: &mut String, title: &str, cols: &[&Scenario], extra: &str| {
        let _ = writeln!(md, "{title}\n");
        md.push_str("| strategy |");
        for c in cols {
            let _ = write!(md, " {} |", c.id);
        }
        md.push_str(extra);
        md.push_str("\n|---|");
        for _ in cols {
            md.push_str("---|");
        }
        if !extra.is_empty() {
            md.push_str("---|");
        }
        md.push('\n');
    };
    let all: Vec<&Scenario> = scs.iter().collect();
    head(
        &mut md,
        &format!(
            "**Blow-up seeds** (of {seeds}; drawdown of {:.0}% or more), unguarded / guard 1 / guard 2",
            100.0 * BLOWUP_DD
        ),
        &all,
        " total |",
    );
    for s in &strats {
        let _ = write!(md, "| `{s}` |");
        for r in res {
            let _ = write!(md, " {} |", trio(&levels(r, s), |g| g.blowups.to_string()));
        }
        let _ = writeln!(
            md,
            " {} / {} / {} |",
            blowups(s, 0, &all_scs),
            blowups(s, 1, &all_scs),
            blowups(s, 2, &all_scs)
        );
    }
    md.push('\n');
    if !crash_scs.is_empty() {
        let cols: Vec<&Scenario> = crash_scs.iter().map(|x| x.1).collect();
        head(
            &mut md,
            "**Crash-window return** (crash asset's peak to trough), unguarded / guard 1 / guard 2",
            &cols,
            "",
        );
        let _ = write!(md, "| crash asset |");
        for (i, sc) in &crash_scs {
            let base = res[*i]
                .stats
                .get(&format!("hold {}", sc.crash.unwrap_or("SPY")))
                .and_then(|v| agg(v).crash_ret);
            let _ = write!(
                md,
                " {} {} |",
                sc.crash.unwrap_or(""),
                base.map_or("-".into(), pct)
            );
        }
        md.push('\n');
        for s in &strats {
            let _ = write!(md, "| `{s}` |");
            for (i, _) in &crash_scs {
                let _ = write!(
                    md,
                    " {} |",
                    trio(&levels(&res[*i], s), |g| g
                        .crash_ret
                        .map_or("-".into(), pct))
                );
            }
            md.push('\n');
        }
        md.push('\n');
    }
    head(
        &mut md,
        "**Return over the whole run**, unguarded / guard 1 / guard 2",
        &all,
        "",
    );
    let _ = write!(md, "| hold SPY |");
    for r in res {
        let _ = write!(
            md,
            " {} |",
            r.stats
                .get("hold SPY")
                .map_or("-".into(), |v| pct(agg(v).ret))
        );
    }
    md.push('\n');
    for s in &strats {
        let _ = write!(md, "| `{s}` |");
        for r in res {
            let _ = write!(md, " {} |", trio(&levels(r, s), |g| pct(g.ret)));
        }
        md.push('\n');
    }
    md.push('\n');
    head(
        &mut md,
        &format!(
            "**Max drawdown**, unguarded / guard 1 / guard 2 (time in market in {} in brackets)",
            scs[0].id
        ),
        &all,
        "",
    );
    for s in &strats {
        let _ = write!(md, "| `{s}` |");
        for (k, r) in res.iter().enumerate() {
            let v = levels(r, s);
            let tim = if k == 0 {
                format!(" ({})", trio(&v, |g| format!("{:.0}%", 100.0 * g.exposure)))
            } else {
                String::new()
            };
            let _ = write!(md, " {}{tim} |", trio(&v, |g| pct(-g.dd)));
        }
        md.push('\n');
    }
    md.push('\n');
    md
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stress::{generate, run_world, scenarios};

    fn sc(id: &str) -> Scenario {
        scenarios().into_iter().find(|s| s.id == id).unwrap()
    }

    fn defs(strategy: &str) -> Vec<RowDef> {
        let mut v: Vec<RowDef> = crate::stress::rows(Some(&[strategy.to_string()]))
            .into_iter()
            .filter(|d| d.kind == "strategy")
            .collect();
        v.extend(rows(Some(&[strategy.to_string()])));
        v
    }

    #[test]
    fn the_nine_guarded_strategies_are_found() {
        let g = guarded_strategies();
        for s in [
            "daily_momentum",
            "daily_reversal",
            "breakout_runner",
            "gap_go",
            "momentum_calls",
            "iv_rank_covered_call",
            "high52_momentum",
            "lev_rotation",
            "lev_dual_momentum",
        ] {
            assert!(g.iter().any(|x| x == s), "{s} missing from {g:?}");
        }
        let r = rows(Some(&["lev_rotation".to_string()]));
        assert_eq!(r.len(), 3);
        assert_eq!(r[2].id, "lev_rotation (guard 2)");
        assert_eq!(r[2].params, vec![("guard".to_string(), 2.0)]);
        assert!(r.iter().all(|d| d.kind == "guarded"));
    }

    #[test]
    fn guard_0_rows_are_identical_to_the_default_rows() {
        for (scenario, strategy) in [
            ("slow_crash_2008", "daily_momentum"),
            ("sideways_chop", "lev_rotation"),
        ] {
            let s = sc(scenario);
            let w = generate(&s, 1, &[]);
            let (out, _) = run_world(&s, &w, &defs(strategy), 2);
            let get = |id: &str| -> RunStats {
                out.iter()
                    .find(|x| x.0 == id)
                    .unwrap_or_else(|| panic!("{id} missing"))
                    .1
                    .clone()
                    .unwrap()
            };
            let (d, g0, g1) = (
                get(strategy),
                get(&row_id(strategy, 0)),
                get(&row_id(strategy, 1)),
            );
            assert!(same(&d, &g0), "{scenario} {strategy}: {d:?} vs {g0:?}");
            // And the guard is not a no-op.
            assert!(
                !same(&d, &g1),
                "{scenario} {strategy}: guard 1 changed nothing"
            );
            // The guarded rows stay out of the equal-weight blend.
            let plain: Vec<RowDef> = defs(strategy)
                .into_iter()
                .filter(|d| d.kind == "strategy")
                .collect();
            let (alone, _) = run_world(&s, &w, &plain, 1);
            let blend = |v: &[(String, Result<RunStats, String>)]| -> RunStats {
                v.iter()
                    .find(|x| x.0 == "zoo_equal_weight")
                    .unwrap()
                    .1
                    .clone()
                    .unwrap()
            };
            assert!(same(&blend(&out), &blend(&alone)));
        }
    }

    #[test]
    fn the_guard_cuts_blow_ups_in_the_2008_shape() {
        let s = sc("slow_crash_2008");
        let strategy = "daily_momentum";
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for seed in 1..=3 {
            let w = generate(&s, seed, &[]);
            let (out, _) = run_world(&s, &w, &rows(Some(&[strategy.to_string()])), 2);
            for (id, r) in out {
                let r = r.unwrap();
                if id == row_id(strategy, 0) {
                    before.push(r);
                } else if id == row_id(strategy, 1) {
                    after.push(r);
                }
            }
        }
        let (b, a) = (agg(&before), agg(&after));
        assert_eq!(b.n, 3);
        assert!(
            a.blowups < b.blowups,
            "blow-ups {} unguarded vs {} at guard 1",
            b.blowups,
            a.blowups
        );
        assert!(a.crash_ret.unwrap() > b.crash_ret.unwrap());
    }
}
