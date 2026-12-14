//! `bm-lab stress`, crash guard section: every catalog strategy with the optional crash guard
//! (`crates/bm-backtest/src/strategies/guard.rs`) runs again at `guard` = 0 to 4 (off, market
//! signals, plus a drawdown stop, scaled, fast re-entry) through the same synthetic worlds and
//! seeds as the default rows.
//!
//! **Synthetic prices, not market data.** The question is narrow: in crashes of a known shape,
//! does the guard stop the blow-ups, and what does it cost in a steady bull and in sideways
//! chop (whipsaw)? Guard 0 is run explicitly, not copied, and checked against the default row
//! run by run, so the "before" column is the unguarded strategy itself. Each mode is then
//! judged by one fixed rule ([`per_run`]: one crash run in [`CRASH_EVERY`], the rest calm), the
//! same for every strategy.

use std::fmt::Write as _;

use bm_backtest::{catalog, StrategyInfo};

use crate::stress::{
    agg, median, pct, Agg, RowDef, RunStats, Scenario, ScenarioResult, BLOWUP_DD, LEVERED,
};

/// Guard levels each guarded strategy runs at (0 = off, the default).
pub const LEVELS: [u8; 5] = [0, 1, 2, 3, 4];
/// Number of levels.
const NL: usize = LEVELS.len();
/// The guard-mode rule assumes one run in this many holds a crash (see [`per_run`]).
pub const CRASH_EVERY: f64 = 4.0;
/// Modes closer than this per run (log points) are reported as a tie (not a rule change: the
/// best is still the one that pays most).
const TIE: f64 = 0.02;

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
fn levels(r: &ScenarioResult, strategy: &str) -> [Option<Agg>; NL] {
    LEVELS.map(|l| r.stats.get(&row_id(strategy, l)).map(|v| agg(v)))
}

/// `a / b / c / d / e` for the levels.
fn trio(v: &[Option<Agg>; NL], f: impl Fn(&Agg) -> String) -> String {
    v.iter()
        .map(|g| g.as_ref().map_or("-".into(), &f))
        .collect::<Vec<_>>()
        .join(" / ")
}

/// The same for plain numbers, one per level.
fn join<T: ToString>(v: &[T]) -> String {
    v.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" / ")
}

/// Log of 1 + a return, floored so a total loss stays finite.
fn ln1(r: f64) -> f64 {
    (1.0 + r).max(1e-3).ln()
}

/// Effect of guard `l` against guard 0 for one strategy, in log wealth of the median
/// full-run return: the mean gain over the crash scenarios, and the change in each scenario
/// without a crash (title, loss, return before, return after).
pub(crate) struct Net {
    pub(crate) save: f64,
    pub(crate) calm: Vec<(String, f64, f64, f64)>,
}

impl Net {
    /// The costlier calm scenario's loss in log points, 0 when the guard lost nothing in any.
    pub(crate) fn cost(&self) -> f64 {
        self.calm.iter().map(|c| c.1).fold(0.0, f64::max)
    }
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

/// The fixed rule every mode of every strategy is judged by: one run in [`CRASH_EVERY`] has
/// a crash (worth the mean crash-scenario gain), the others are calm at the costlier calm
/// outcome. Returns the expected change in log wealth per run; the mode pays when it is
/// above 0 and it adds no blow-ups.
pub(crate) fn per_run(save: f64, cost: f64) -> f64 {
    (save - (CRASH_EVERY - 1.0) * cost) / CRASH_EVERY
}

/// How often a crash has to come for the mode to break even: one crash per this many runs
/// (infinite when it costs nothing in the calm runs, `None` when it loses in the crashes).
pub(crate) fn break_even(save: f64, cost: f64) -> Option<f64> {
    if save <= 0.0 {
        None
    } else if cost <= 0.0 {
        Some(f64::INFINITY)
    } else {
        Some(1.0 + save / cost)
    }
}

/// The break-even as a phrase.
fn even_txt(k: Option<f64>) -> String {
    match k {
        None => "never breaks even".into(),
        Some(k) if k.is_infinite() => "costs nothing in the calm runs".into(),
        Some(k) => format!("breaks even at one crash in {k:.1} runs"),
    }
}

fn runs_txt(k: Option<f64>) -> String {
    match k {
        None => "never".into(),
        Some(k) if k.is_infinite() => "any rate".into(),
        Some(k) => format!("1 in {k:.1}"),
    }
}

/// One mode of one strategy, as judged by the rule.
struct Judged {
    level: u8,
    blowups: usize,
    save: f64,
    cost: f64,
    value: f64,
    pays: bool,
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
    let modes = "unguarded / guard 1 / 2 / 3 / 4";

    let mut md = String::from("## Crash guard\n\n");
    let _ = write!(
        md,
        "{} strategies have an optional crash guard (`guard`, off by default; \
         `crates/bm-backtest/src/strategies/guard.rs`): {}. Each ran again at **guard 1** (market \
         signals: to cash while an equal-weight index of its symbols is below its 200-bar SMA or \
         ^VIX is above 35 or above ^VIX3M; scaled down while the index's 20-bar vol is above the \
         90th percentile of its past year), **guard 2** (also an equity drawdown stop: 25% \
         below the peak, then 21 bars in cash), **guard 3** (scaled, never all out: exposure is \
         the product of a vol factor, 1.5 times the index's median 20-bar vol of the past year \
         over the vol now, capped at 1; a trend factor, 1 at or above the 200-bar SMA falling to \
         0.25 at 10% below it; and a VIX factor, halved above 35 and halved again above ^VIX3M) \
         and **guard 4** (guard 1's exits, plus a fast re-entry: back in once the index closes \
         above its 20-bar SMA with vol below its level on the exit bar and no VIX signal), \
         through the same worlds and seeds as the default rows. The thresholds are the guard's \
         round-number defaults, not fitted. ",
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
    let _ = write!(
        md,
        "**The rule for \"worth it\"** (fixed before the guard 3 and 4 runs, the same for every \
         strategy and mode): take the change in log wealth of the median whole-run return \
         against the unguarded rule; assume one run in {n:.0} holds a crash (worth the mean \
         change over the {c} crash scenarios) and the other {m:.0} are calm at the costlier of \
         the {k} calm scenarios (steady bull or sideways chop, whichever the mode hurts more). \
         A mode pays when that expected change per run is above zero, that is when its crash \
         gain is more than {m:.0} times its calm cost, and it has no more blow-ups than the \
         unguarded rule; the mode worth using is the one that pays most. One in {n:.0}: \
         drawdowns this deep in US stocks or the Nasdaq came about five times in 40 years \
         (1987, 2000-02, 2008, 2020, 2022), and these runs are 1.5 to 3 years long. Medians and \
         one crash rate are crude: blow-ups are counted beside the rule, not inside it.\n\n",
        n = CRASH_EVERY,
        m = CRASH_EVERY - 1.0,
        c = crash_scs.len(),
        k = calm_scs.len(),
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
    let judged: Vec<Vec<Judged>> = strats
        .iter()
        .map(|s| {
            let b0 = blowups(s, 0, &all_scs);
            (1..NL)
                .filter_map(|l| {
                    let n = net(scs, res, s, l)?;
                    let (save, cost) = (n.save, n.cost());
                    let value = per_run(save, cost);
                    let b = blowups(s, l, &all_scs);
                    Some(Judged {
                        level: LEVELS[l],
                        blowups: b,
                        save,
                        cost,
                        value,
                        pays: value > 0.0 && b <= b0,
                    })
                })
                .collect()
        })
        .collect();
    let best = |j: &[Judged]| -> Option<usize> {
        (0..j.len())
            .filter(|&k| j[k].pays)
            .max_by(|&a, &b| j[a].value.total_cmp(&j[b].value))
    };
    let tot: Vec<usize> = (0..NL)
        .map(|l| strats.iter().map(|s| blowups(s, l, &all_scs)).sum())
        .collect();
    let _ = writeln!(
        md,
        "- **Blow-ups** (runs with a drawdown of {:.0}% or more, of {runs} per strategy across \
         the {} scenarios), {modes}: all {} together {}; {}.",
        100.0 * BLOWUP_DD,
        scs.len(),
        strats.len(),
        join(&tot),
        strats
            .iter()
            .map(|s| format!(
                "`{s}` {}",
                join(&(0..NL).map(|l| blowups(s, l, &all_scs)).collect::<Vec<_>>())
            ))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (l, level) in LEVELS.iter().enumerate().skip(2) {
        let still: Vec<String> = strats
            .iter()
            .filter_map(|s| {
                let w: Vec<String> = all_scs
                    .iter()
                    .filter_map(|(i, sc)| {
                        let g = levels(&res[*i], s)[l].clone()?;
                        (g.blowups > 0).then(|| format!("{} {}/{}", sc.id, g.blowups, g.n))
                    })
                    .collect();
                (!w.is_empty()).then(|| format!("`{s}` ({})", w.join(", ")))
            })
            .collect();
        let _ = writeln!(
            md,
            "- **Still blew up at guard {level}**: {}.",
            if still.is_empty() {
                "none".to_string()
            } else {
                still.join(", ")
            }
        );
    }
    if !crash_scs.is_empty() {
        let _ = writeln!(
            md,
            "- **Crash-window loss** (median across the {} crash shapes of the median return from \
             the crash asset's peak to its trough), {modes}: {}.",
            crash_scs.len(),
            strats
                .iter()
                .map(|s| format!(
                    "`{s}` {}",
                    join(&(0..NL).map(|l| pct(crash_mid(s, l))).collect::<Vec<_>>())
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
        let worse: Vec<usize> = (1..NL)
            .map(|l| {
                strats
                    .iter()
                    .filter(|s| {
                        let v = levels(r, s);
                        matches!((&v[0], &v[l]), (Some(b), Some(g)) if g.ret < b.ret - 0.05)
                    })
                    .count()
            })
            .collect();
        let _ = writeln!(
            md,
            "- **Cost in the {}** (SPY {spy}; whipsaw: return over the whole run), {modes}: {}. \
             Strategies that gave up more than 5 points (of {}), guard 1 / 2 / 3 / 4: {}.",
            sc.title.to_lowercase(),
            strats
                .iter()
                .map(|s| {
                    let v = levels(r, s);
                    format!("`{s}` {}", trio(&v, |g| pct(g.ret)))
                })
                .collect::<Vec<_>>()
                .join(", "),
            strats.len(),
            join(&worse)
        );
    }
    let mut hurt: Vec<String> = Vec::new();
    for s in &strats {
        for (sc, r) in scs.iter().zip(res) {
            let v = levels(r, s);
            let Some(b) = &v[0] else {
                continue;
            };
            let g: Vec<&Agg> = v[1..].iter().flatten().collect();
            if g.len() == NL - 1 && g.iter().all(|g| g.ret < b.ret - 0.05) {
                hurt.push(format!(
                    "`{s}` {} {} to {}",
                    sc.id,
                    pct(b.ret),
                    join(&g.iter().map(|g| pct(g.ret)).collect::<Vec<_>>())
                ));
            }
        }
    }
    let _ = writeln!(
        md,
        "- **Where every guard mode lowered the median return by more than 5 points** \
         (unguarded to guard 1 / 2 / 3 / 4, whole run): {}.",
        if hurt.is_empty() {
            "none".to_string()
        } else {
            hurt.join(", ")
        }
    );
    let n_pays: Vec<usize> = (1..NL)
        .map(|l| {
            judged
                .iter()
                .filter(|j| j.iter().any(|x| x.level == LEVELS[l] && x.pays))
                .count()
        })
        .collect();
    let n_best: Vec<usize> = (1..NL)
        .map(|l| {
            judged
                .iter()
                .filter(|j| best(j).is_some_and(|k| j[k].level == LEVELS[l]))
                .count()
        })
        .collect();
    let _ = writeln!(
        md,
        "- **Under the rule** (one crash run in {:.0}), strategies where the mode pays, guard \
         1 / 2 / 3 / 4: {} of {}; where it is the best mode: {}; no mode pays: {}.",
        CRASH_EVERY,
        join(&n_pays),
        strats.len(),
        join(&n_best),
        judged.iter().filter(|j| best(j).is_none()).count()
    );
    md.push_str("- **Mode worth using, per strategy** (by the rule above):\n");
    for (s, j) in strats.iter().zip(&judged) {
        let b0 = blowups(s, 0, &all_scs);
        let calm_of = |l: usize| -> String {
            calm_scs
                .iter()
                .map(|(i, sc)| {
                    let v = levels(&res[*i], s);
                    format!(
                        "{} {} to {}",
                        sc.title.to_lowercase(),
                        v[0].as_ref().map_or("-".into(), |g| pct(g.ret)),
                        v[l].as_ref().map_or("-".into(), |g| pct(g.ret))
                    )
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        let line = match best(j) {
            Some(k) => {
                let x = &j[k];
                let l = LEVELS.iter().position(|&v| v == x.level).unwrap_or(0);
                let others: Vec<String> = j
                    .iter()
                    .filter(|y| y.pays && y.level != x.level)
                    .map(|y| format!("guard {} ({:+.2})", y.level, y.value))
                    .collect();
                let ties: Vec<String> = j
                    .iter()
                    .filter(|y| y.pays && y.level != x.level && x.value - y.value < TIE)
                    .map(|y| format!("guard {}", y.level))
                    .collect();
                format!(
                    "**guard {}**: {:+.2} log points a run (crash gain {:+.2}, calm cost {:.2}, \
                     {}); blow-ups {b0} to {}, crash-window \
                     loss {} to {}, {}{}",
                    x.level,
                    x.value,
                    x.save,
                    x.cost,
                    even_txt(break_even(x.save, x.cost)),
                    x.blowups,
                    pct(crash_mid(s, 0)),
                    pct(crash_mid(s, l)),
                    calm_of(l),
                    if others.is_empty() {
                        ". No other mode pays".to_string()
                    } else {
                        format!(". Also pays: {}", others.join(", "))
                    }
                ) + &if ties.is_empty() {
                    String::new()
                } else {
                    format!(
                        "; {} within {TIE} log points of it: no real difference at this precision",
                        ties.join(", ")
                    )
                }
            }
            None => {
                let near = j.iter().max_by(|a, b| a.value.total_cmp(&b.value));
                match near {
                    Some(x) => format!(
                        "**none** pays at one crash in {:.0}; the closest is guard {} ({:+.2} \
                         log points a run: crash gain {:+.2}, calm cost {:.2}, {}{})",
                        CRASH_EVERY,
                        x.level,
                        x.value,
                        x.save,
                        x.cost,
                        even_txt(break_even(x.save, x.cost)),
                        if x.blowups > b0 {
                            format!("; blow-ups {b0} to {}", x.blowups)
                        } else {
                            String::new()
                        }
                    ),
                    None => "not enough scenarios to judge".into(),
                }
            }
        };
        let _ = writeln!(md, "  - `{s}`: {line}.");
    }
    md.push('\n');

    // ---- the cost table
    let _ = writeln!(
        md,
        "**Guard modes by the rule** (log points of wealth against unguarded; crash gain = mean \
         over the crash scenarios, calm cost = the costlier calm scenario, floored at 0; per run \
         = (crash gain - {m:.0} x calm cost) / {n:.0}; blow-ups of {runs})\n",
        m = CRASH_EVERY - 1.0,
        n = CRASH_EVERY,
    );
    md.push_str("| strategy | mode | blow-ups | crash-window loss |");
    for (_, sc) in &calm_scs {
        let _ = write!(md, " {} |", sc.id);
    }
    md.push_str(" crash gain | calm cost | breaks even at | per run | pays |\n|---|---|---|---|");
    for _ in &calm_scs {
        md.push_str("---|");
    }
    md.push_str("---|---|---|---|---|\n");
    for (s, j) in strats.iter().zip(&judged) {
        let b = best(j).map(|k| j[k].level);
        for (l, &level) in LEVELS.iter().enumerate() {
            let x = j.iter().find(|x| x.level == level);
            let _ = write!(
                md,
                "| {} | {} | {} | {} |",
                if l == 0 {
                    format!("`{s}`")
                } else {
                    String::new()
                },
                if l == 0 {
                    "off".to_string()
                } else if b == Some(level) {
                    format!("**guard {level}**")
                } else {
                    format!("guard {level}")
                },
                blowups(s, l, &all_scs),
                pct(crash_mid(s, l))
            );
            for (i, _) in &calm_scs {
                let _ = write!(
                    md,
                    " {} |",
                    levels(&res[*i], s)[l]
                        .as_ref()
                        .map_or("-".into(), |g| pct(g.ret))
                );
            }
            match x {
                Some(x) => {
                    let _ = writeln!(
                        md,
                        " {:+.2} | {:.2} | {} | {:+.2} | {} |",
                        x.save,
                        x.cost,
                        runs_txt(break_even(x.save, x.cost)),
                        x.value,
                        if x.pays { "yes" } else { "no" }
                    );
                }
                None => md.push_str(" | | | | |\n"),
            }
        }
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
            "**Blow-up seeds** (of {seeds}; drawdown of {:.0}% or more), {modes}",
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
            " {} |",
            join(&(0..NL).map(|l| blowups(s, l, &all_scs)).collect::<Vec<_>>())
        );
    }
    md.push('\n');
    if !crash_scs.is_empty() {
        let cols: Vec<&Scenario> = crash_scs.iter().map(|x| x.1).collect();
        head(
            &mut md,
            &format!("**Crash-window return** (crash asset's peak to trough), {modes}"),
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
        &format!("**Return over the whole run**, {modes}"),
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
            "**Max drawdown**, {modes} (time in market in {} in brackets)",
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
        assert_eq!(r.len(), 5);
        assert_eq!(r[2].id, "lev_rotation (guard 2)");
        assert_eq!(r[2].params, vec![("guard".to_string(), 2.0)]);
        assert_eq!(r[4].id, "lev_rotation (guard 4)");
        assert_eq!(r[4].params, vec![("guard".to_string(), 4.0)]);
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

    #[test]
    fn guard_3_and_4_rows_are_deterministic_and_not_no_ops() {
        let s = sc("slow_crash_2008");
        let w = generate(&s, 2, &[]);
        for strategy in ["daily_momentum", "lev_rotation"] {
            let d = rows(Some(&[strategy.to_string()]));
            let (a, _) = run_world(&s, &w, &d, 1);
            let (b, _) = run_world(&s, &generate(&s, 2, &[]), &d, 3);
            let get = |v: &[(String, Result<RunStats, String>)], l: u8| -> RunStats {
                let id = row_id(strategy, l);
                v.iter()
                    .find(|x| x.0 == id)
                    .unwrap_or_else(|| panic!("{id} missing"))
                    .1
                    .clone()
                    .unwrap()
            };
            for l in [3, 4] {
                assert!(
                    same(&get(&a, l), &get(&b, l)),
                    "{strategy} guard {l} differs between two runs"
                );
                assert!(
                    !same(&get(&a, 0), &get(&a, l)),
                    "{strategy} guard {l} changed nothing in the 2008 shape"
                );
            }
        }
    }

    #[test]
    fn the_rule_weighs_one_crash_against_three_calm_runs() {
        assert_eq!(CRASH_EVERY, 4.0);
        // Gain 0.9 in the crash, cost 0.3 in each calm run: exactly break-even.
        assert!(per_run(0.9, 0.3).abs() < 1e-12);
        assert!(per_run(1.0, 0.3) > 0.0 && per_run(0.8, 0.3) < 0.0);
        assert!((break_even(0.9, 0.3).unwrap() - 4.0).abs() < 1e-12);
        assert_eq!(break_even(0.5, 0.0), Some(f64::INFINITY));
        assert_eq!(break_even(-0.1, 0.2), None);
        let n = Net {
            save: 0.5,
            calm: vec![
                ("steady bull".into(), -0.1, 0.0, 0.0),
                ("sideways chop".into(), -0.2, 0.0, 0.0),
            ],
        };
        // A guard that gained in both calm runs costs nothing (not a negative cost).
        assert_eq!(n.cost(), 0.0);
    }
}
