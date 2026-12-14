//! Walk-forward blend search: re-pick the blend on a rolling (or anchored) training window,
//! hold the pick through the next test window, step forward by the test window and stitch the
//! test windows into one out-of-sample curve.
//!
//! Every strategy runs once over the whole window (its equity at a close depends only on bars up
//! to that close), then each window ranks the same candidate blends as [`run`] on its training
//! bars only. A window's pick is decided at the last training close, so nothing it holds was
//! chosen with a bar of its own test window. Capital moves to the new pick at that close and
//! pays `slippage + commission` on every dollar moved, like any switch. Optionally the top K
//! candidates of each window are held in equal shares instead of the single best, traded back
//! to equal shares whenever one of them switches.

use super::*;
use crate::alloc::{replay, simulate_range};

/// Walk-forward windows, in trading days of the search's timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct WfSpec {
    /// Bars each pick is chosen on: the window just before each test window (60..=2520).
    pub train_days: u32,
    /// Bars each pick is held, out of sample, and the step between windows (5..=504).
    pub test_days: u32,
    /// Every training window starts at the first bar (growing) instead of rolling.
    pub anchored: bool,
    /// Also hold the top K candidates of each window in equal shares (1 = only the best; at
    /// most 10).
    pub top_k: u32,
}

impl Default for WfSpec {
    fn default() -> Self {
        Self {
            train_days: 756,
            test_days: 126,
            anchored: false,
            top_k: 3,
        }
    }
}

impl WfSpec {
    /// The windows actually used: `(train, test, top_k)`.
    pub fn bounded(&self) -> (usize, usize, usize) {
        (
            self.train_days.clamp(60, 2520) as usize,
            self.test_days.clamp(5, 504) as usize,
            self.top_k.clamp(1, 10) as usize,
        )
    }
}

/// One test window and what was held through it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfWindow {
    /// First and last training bar (unix seconds).
    #[ts(type = "number")]
    pub train_start: i64,
    #[ts(type = "number")]
    pub train_end: i64,
    /// First and last test bar (unix seconds).
    #[ts(type = "number")]
    pub test_start: i64,
    #[ts(type = "number")]
    pub test_end: i64,
    pub test_days: u32,
    /// The pick in short (`A + B (inverse vol)`), or `cash` when nothing passed the drawdown cap.
    pub pick: String,
    /// Risk-on strategies, as sleeve labels.
    pub sleeves: Vec<String>,
    /// `SPY above its 200-day average and VIX below 25`, or `always`.
    pub rule: String,
    pub risk_off: String,
    pub weighting: String,
    /// The pick's score and metrics on its training window.
    pub is_score: f64,
    pub is: Metrics,
    /// The pick on its own through the test window (no switching cost).
    pub oos_score: f64,
    pub oos: Metrics,
    /// The stitched curve over the window: the pick, after the cost of switching into it.
    pub oos_return: f64,
    /// The same for the top-K curve.
    pub top_k_return: Option<f64>,
    /// Buy-and-hold over the window.
    pub benchmark_return: f64,
    /// The pick differs from the previous window's.
    pub changed: bool,
    /// Candidates that passed the drawdown cap on the training window.
    pub passed: u32,
    /// The top K picks (best first), in short.
    pub top: Vec<String>,
}

/// One stitched out-of-sample curve.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfCurve {
    pub metrics: Metrics,
    /// On [`WfResult::t`], starting at 1 before the first switch's cost.
    pub equity: Vec<f64>,
    /// Changes of split (regime flips inside windows and new picks).
    pub switches: u32,
    /// Test windows it beat buy-and-hold in.
    pub windows_beat: u32,
    /// Each strategy's average share and profit (fraction of starting capital), by sleeve label.
    pub sleeves: Vec<WfSleeve>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfSleeve {
    pub label: String,
    pub weight: f64,
    pub contribution: f64,
}

/// How often a strategy was picked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfPickCount {
    pub label: String,
    pub name: String,
    /// Windows whose best pick held it risk on.
    pub picks: u32,
    /// `picks` over the number of windows.
    pub share: f64,
    /// Windows where it was among the top K.
    pub in_top_k: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WfResult {
    pub train_days: u32,
    pub test_days: u32,
    pub anchored: bool,
    pub top_k: u32,
    pub windows: Vec<WfWindow>,
    /// Bar times of the stitched curves: the last training close of the first window, then
    /// every test bar.
    #[ts(type = "number[]")]
    pub t: Vec<i64>,
    /// First test bar (unix seconds).
    #[ts(type = "number")]
    pub oos_start: i64,
    /// The single best pick of each window, stitched.
    pub best: WfCurve,
    /// The top K of each window in equal shares, stitched (when `top_k` > 1).
    pub top: Option<WfCurve>,
    /// Buy-and-hold over the same bars, starting at 1.
    pub benchmark: Vec<f64>,
    pub benchmark_metrics: Metrics,
    pub benchmark_symbol: String,
    /// Windows whose pick differs from the one before.
    pub changes: u32,
    /// `changes` over the windows after the first (0..1).
    pub change_rate: f64,
    /// Average in-sample score of the picks, and what they then scored out of sample.
    pub mean_is_score: f64,
    pub mean_oos_score: f64,
    pub picks: Vec<WfPickCount>,
    /// The pick of the latest training window (ending at the last close): what to hold next,
    /// ready to save.
    pub latest: Option<Blend>,
    /// Its in-sample score, the close it was trained through and when to re-run.
    pub latest_is_score: f64,
    #[ts(type = "number | null")]
    pub latest_trained_to: Option<i64>,
    #[ts(type = "number | null")]
    pub next_run: Option<i64>,
    /// Blends tried per window.
    pub tried: u32,
    /// Each strategy alone (in-sample = the first training window).
    pub sleeves: Vec<SleeveStat>,
    pub skipped: Vec<String>,
    pub notes: Vec<String>,
}

/// Metrics of `eq`, whose first point is bar `start`.
fn metrics_from(f: &Frame, eq: &[f64], start: usize) -> Metrics {
    let len = eq.len();
    if len < 2 || start + len > f.len() {
        return Metrics::default();
    }
    let t: Vec<i64> = (start..start + len).map(|k| f.t(k)).collect();
    bm_backtest::compute_metrics(eq, &f.rf()[start..start + len], &t, &[], 1.0)
}

/// The split a simulation held at the close of bar `k` (all cash before its first set).
fn target_at(sets: &[(usize, Vec<f64>)], k: usize, m: usize) -> Vec<f64> {
    let i = sets.partition_point(|(j, _)| *j <= k);
    if i == 0 {
        vec![0.0; m]
    } else {
        sets[i - 1].1.clone()
    }
}

fn date(t: i64) -> String {
    let (y, m, d) = bm_backtest::indicators::civil_from_days(t.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// One window's ranking: `(score, pick index, in-sample metrics)` best first, at most `keep`,
/// and how many candidates passed the drawdown cap.
type Ranked = (Vec<(f64, usize, Metrics)>, u32);

/// Rank every pick on bars `[s, a)` only.
fn rank(spec: &SearchSpec, pool: &Pool, picks: &[Pick], s: usize, a: usize, keep: usize) -> Ranked {
    let mut rows: Vec<(f64, usize, Metrics)> = Vec::new();
    for (i, p) in picks.iter().enumerate() {
        let plan = pool.plan(spec, p);
        let sim = simulate_range(
            &pool.f,
            &pool.ratios,
            &plan,
            &pool.labels,
            1.0,
            pool.cost,
            s,
            a,
        );
        let is = metrics_from(&pool.f, &sim.combined.equity, s);
        if is.max_drawdown > spec.max_drawdown {
            continue;
        }
        let score = spec.score.of(&is);
        rows.push((if score.is_finite() { score } else { f64::MIN }, i, is));
    }
    let passed = rows.len() as u32;
    rows.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
    rows.truncate(keep);
    (rows, passed)
}

/// Rank every window (in parallel: windows are independent).
fn rank_all(
    spec: &SearchSpec,
    pool: &Pool,
    picks: &[Pick],
    spans: &[(usize, usize)],
    keep: usize,
) -> Vec<Ranked> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |x| x.get())
        .clamp(1, 8)
        .min(spans.len().max(1));
    let mut out: Vec<Option<Ranked>> = vec![None; spans.len()];
    std::thread::scope(|sc| {
        let handles: Vec<_> = (0..threads)
            .map(|tid| {
                sc.spawn(move || {
                    (tid..spans.len())
                        .step_by(threads)
                        .map(|w| (w, rank(spec, pool, picks, spans[w].0, spans[w].1, keep)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            let done = h.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
            for (w, r) in done {
                out[w] = Some(r);
            }
        }
    });
    out.into_iter().map(|r| r.unwrap_or_default()).collect()
}

/// Average share and profit per sleeve of a stitched curve.
fn sleeve_shares(
    pool: &Pool,
    moves: &[Option<Vec<f64>>],
    c: &crate::alloc::Combined,
    from: usize,
    initial: f64,
) -> Vec<WfSleeve> {
    let m = pool.all.len();
    let n = pool.f.len();
    let mut w = vec![0.0; m];
    let mut cur = vec![0.0; m];
    for mv in moves.iter().take(n).skip(from) {
        if let Some(x) = mv {
            cur = x.clone();
        }
        for (a, b) in w.iter_mut().zip(&cur) {
            *a += b;
        }
    }
    let days = n.saturating_sub(from).max(1) as f64;
    let mut out: Vec<WfSleeve> = (0..m)
        .map(|i| WfSleeve {
            label: pool.labels[i].clone(),
            weight: w[i] / days,
            contribution: c
                .trades
                .iter()
                .filter(|t| t.symbol == pool.labels[i])
                .map(|t| t.pnl)
                .sum::<f64>()
                / initial,
        })
        .filter(|s| s.weight > 1e-9 || s.contribution.abs() > 1e-12)
        .collect();
    out.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    out
}

/// Run the walk-forward search over daily bars keyed by symbol (see [`data_symbols`]):
/// `spec` is the search (its `is_frac` and `top` are not used), `wf` the windows.
pub fn walk_forward(
    spec: &SearchSpec,
    wf: &WfSpec,
    data: &HashMap<String, Vec<Bar>>,
) -> Result<WfResult, String> {
    let (train, test, k_top) = wf.bounded();
    let max_sleeves = spec.max_sleeves.clamp(1, 4) as usize;
    let pool = prepare(spec, data, &|n| train.min(n))?;
    let f = &pool.f;
    let n = f.len();
    let m = pool.all.len();
    if n < train + 2 {
        return Err(format!(
            "the window has {n} trading days; walk-forward needs more than the {train} training days (start earlier or train on fewer days)"
        ));
    }
    // (train start, test start, test end) per window; then the live window ending at the last
    // close, whose pick is what to hold next.
    let mut wins: Vec<(usize, usize, usize)> = Vec::new();
    let mut a = train;
    while a + 1 < n {
        let b = (a + test).min(n);
        wins.push((if wf.anchored { 0 } else { a - train }, a, b));
        a += test;
    }
    let live_start = if wf.anchored { 0 } else { n - train };
    let mut spans: Vec<(usize, usize)> = wins.iter().map(|w| (w.0, w.1)).collect();
    spans.push((live_start, n));

    let picks = pool.picks(max_sleeves);
    let ranked = rank_all(spec, &pool, &picks, &spans, k_top);
    let short = |p: &Pick| {
        let (names, _, _) = pool.describe(spec, p);
        format!(
            "{}{}{}",
            names.join(" + "),
            mode_tag(p.mode),
            pool.rule_tag(p)
        )
    };

    // Each window: the members' simulations from their training start through the test end;
    // the stitched moves read the split each held at every close of the test window.
    let mut best_moves: Vec<Option<Vec<f64>>> = vec![None; n];
    let mut top_moves: Vec<Option<Vec<f64>>> = vec![None; n];
    let mut windows: Vec<WfWindow> = Vec::new();
    let mut counts: Vec<(u32, u32)> = vec![(0, 0); m];
    let mut prev: Option<usize> = None;
    let mut changes = 0u32;
    let (mut is_sum, mut oos_sum, mut scored) = (0.0, 0.0, 0u32);
    for (w, &(s, a, b)) in wins.iter().enumerate() {
        let (rows, passed) = &ranked[w];
        let sims: Vec<(usize, crate::alloc::Simulated)> = rows
            .iter()
            .map(|(_, i, _)| {
                let plan = pool.plan(spec, &picks[*i]);
                let sim =
                    simulate_range(f, &pool.ratios, &plan, &pool.labels, 1.0, pool.cost, s, b);
                (*i, sim)
            })
            .collect();
        // Best: its split at the last training close, then every set inside the window.
        best_moves[a - 1] = Some(
            sims.first()
                .map_or_else(|| vec![0.0; m], |(_, x)| target_at(&x.sets, a - 1, m)),
        );
        if let Some((_, x)) = sims.first() {
            for (k, wt) in x.sets.iter().filter(|(k, _)| *k >= a && *k < b) {
                best_moves[*k] = Some(wt.clone());
            }
        }
        // Top K: equal shares of each member's split, re-set whenever one of them sets.
        if k_top > 1 {
            let mut at: Vec<usize> = vec![a - 1];
            for (_, x) in &sims {
                at.extend(x.sets.iter().map(|(k, _)| *k).filter(|k| *k >= a && *k < b));
            }
            at.sort_unstable();
            at.dedup();
            for k in at {
                let mut avg = vec![0.0; m];
                for (_, x) in &sims {
                    for (s, v) in avg.iter_mut().zip(target_at(&x.sets, k, m)) {
                        *s += v / sims.len() as f64;
                    }
                }
                top_moves[k] = Some(avg);
            }
        }
        let best = rows.first();
        let pick = best.map(|r| &picks[r.1]);
        let changed = w > 0 && best.map(|r| r.1) != prev;
        if changed {
            changes += 1;
        }
        prev = best.map(|r| r.1);
        if let Some(p) = pick {
            for &i in &p.set {
                counts[i].0 += 1;
            }
        }
        for (_, i, _) in rows {
            for &j in &picks[*i].set {
                counts[j].1 += 1;
            }
        }
        let mut win = WfWindow {
            train_start: f.t(s),
            train_end: f.t(a - 1),
            test_start: f.t(a),
            test_end: f.t(b - 1),
            test_days: (b - a) as u32,
            changed,
            passed: *passed,
            top: rows.iter().map(|r| short(&picks[r.1])).collect(),
            pick: "cash".into(),
            rule: "nothing passed the drawdown cap".into(),
            risk_off: "cash".into(),
            weighting: String::new(),
            ..Default::default()
        };
        if let (Some(p), Some((_, sim))) = (pick, sims.first()) {
            let (_, rule, off) = pool.describe(spec, p);
            let r = best.map(|r| r.2.clone()).unwrap_or_default();
            let oos = metrics_from(f, &sim.combined.equity[a - 1 - s..], a - 1);
            win.pick = short(p);
            win.sleeves = p.set.iter().map(|i| pool.labels[*i].clone()).collect();
            win.rule = if rule.is_empty() {
                "always".into()
            } else {
                rule.join(" and ")
            };
            win.risk_off = off;
            win.weighting =
                weighting_of(spec, p.mode).map_or_else(|| "equal shares".to_string(), |w| w.text());
            win.is_score = spec.score.of(&r);
            win.oos_score = spec.score.of(&oos);
            win.is = r;
            win.oos = oos;
            if win.is_score.is_finite() && win.oos_score.is_finite() {
                is_sum += win.is_score;
                oos_sum += win.oos_score;
                scored += 1;
            }
        }
        windows.push(win);
    }

    // Stitch: from the first window's last training close to the last bar.
    let from = wins[0].1 - 1;
    let initial = 1.0;
    let stitch = |moves: &[Option<Vec<f64>>]| {
        let (c, before) = replay(
            f,
            &pool.ratios,
            moves,
            &pool.labels,
            initial,
            pool.cost,
            from,
            n,
        );
        // Start at the value before the first move, so its cost is in the first day's return.
        let mut eq = c.equity.clone();
        eq[0] = before[0];
        (c, before, eq)
    };
    let bench: Vec<f64> = {
        let b0 = f.base.benchmark[from];
        f.base.benchmark[from..n]
            .iter()
            .map(|x| if b0 > 0.0 { x / b0 } else { 1.0 })
            .collect()
    };
    let rel = |k: usize| k - from;
    // A window's return: from the value before its first move to the value before the next
    // window's (the last window: its last close).
    let window_ret = |before: &[f64], eq: &[f64], a: usize, b: usize| {
        let start = before[rel(a - 1)];
        let end = if b >= n {
            eq[rel(n - 1)]
        } else {
            before[rel(b - 1)]
        };
        if start > 0.0 {
            end / start - 1.0
        } else {
            0.0
        }
    };
    let (bc, b_before, b_eq) = stitch(&best_moves);
    let mut best_beat = 0u32;
    for (win, &(_, a, b)) in windows.iter_mut().zip(&wins) {
        win.oos_return = window_ret(&b_before, &b_eq, a, b);
        win.benchmark_return = bench[rel(b - 1)] / bench[rel(a - 1)] - 1.0;
        if win.oos_return > win.benchmark_return {
            best_beat += 1;
        }
    }
    let best = WfCurve {
        metrics: metrics_from(f, &b_eq, from),
        sleeves: sleeve_shares(&pool, &best_moves, &bc, from, initial),
        equity: b_eq,
        switches: bc.switches,
        windows_beat: best_beat,
    };
    let top = (k_top > 1).then(|| {
        let (tc, t_before, t_eq) = stitch(&top_moves);
        let mut beat = 0u32;
        for (win, &(_, a, b)) in windows.iter_mut().zip(&wins) {
            let r = window_ret(&t_before, &t_eq, a, b);
            if r > win.benchmark_return {
                beat += 1;
            }
            win.top_k_return = Some(r);
        }
        WfCurve {
            metrics: metrics_from(f, &t_eq, from),
            sleeves: sleeve_shares(&pool, &top_moves, &tc, from, initial),
            equity: t_eq,
            switches: tc.switches,
            windows_beat: beat,
        }
    });

    let nw = windows.len() as u32;
    let mut pick_counts: Vec<WfPickCount> = counts
        .iter()
        .enumerate()
        .filter(|(_, c)| c.0 > 0 || c.1 > 0)
        .map(|(i, c)| WfPickCount {
            label: pool.labels[i].clone(),
            name: pool.all[i].stat.name.clone(),
            picks: c.0,
            share: c.0 as f64 / nw.max(1) as f64,
            in_top_k: c.1,
        })
        .collect();
    pick_counts.sort_by(|a, b| {
        b.picks
            .cmp(&a.picks)
            .then(b.in_top_k.cmp(&a.in_top_k))
            .then(a.label.cmp(&b.label))
    });

    // What to hold next: the best pick of the window ending at the last close.
    let live = ranked.last().and_then(|(rows, _)| rows.first());
    let trained_to = f.t(n - 1);
    let next_run = trained_to + (test as i64 * 7 / 5).max(1) * 86_400;
    let latest = live.map(|(score, i, _)| {
        let p = &picks[*i];
        let (names, rule, off) = pool.describe(spec, p);
        let wt = weighting_of(spec, p.mode);
        let description = format!(
            "Walk-forward pick ({:?} score, trained on the {} trading days{} through {}). Risk on{}: {}{}. Risk off: {}. In-sample score {:.2}. Re-run the walk-forward every {} trading days (next around {}) and save the new pick if it changes.",
            spec.score,
            n - live_start,
            if wf.anchored { " since the start" } else { "" },
            date(trained_to),
            if rule.is_empty() {
                " always".to_string()
            } else {
                format!(" while {}", rule.join(" and "))
            },
            names.join(" + "),
            wt.as_ref()
                .map(|w| format!(" ({})", w.text()))
                .unwrap_or_default(),
            off,
            score,
            test,
            date(next_run),
        );
        pool.blend(
            spec,
            p,
            format!(
                "WF pick{}{}: {}",
                mode_tag(p.mode),
                pool.rule_tag(p),
                names.join(" + ")
            ),
            description,
        )
    });

    let best_m = &best.metrics;
    let bench_m = metrics_from(f, &bench, from);
    let mut notes = vec![
        format!(
            "{} test windows of {} trading days, each holding the best blend of a {} training window ({} bars before it); every pick was decided at the last training close, so no window's pick saw its own test bars.",
            nw,
            test,
            if wf.anchored { "growing (anchored)" } else { "rolling" },
            if wf.anchored { "all".to_string() } else { train.to_string() }
        ),
        format!(
            "Stitched out of sample: Sharpe {:.2}, CAGR {:.1}%, max drawdown {:.1}% vs buy-and-hold Sharpe {:.2}, CAGR {:.1}%, max drawdown {:.1}%; moving to a new pick pays {:.1} bps on every dollar moved.",
            best_m.sharpe,
            best_m.cagr * 100.0,
            best_m.max_drawdown * 100.0,
            bench_m.sharpe,
            bench_m.cagr * 100.0,
            bench_m.max_drawdown * 100.0,
            pool.cost
        ),
        format!(
            "The pick changed in {} of {} windows; picks scored {:.2} in-sample on average and {:.2} in the window after.",
            changes,
            nw.saturating_sub(1),
            is_sum / scored.max(1) as f64,
            oos_sum / scored.max(1) as f64
        ),
        "Today's tickers are survivors and every window reuses the same strategy pool, so treat the numbers as optimistic.".into(),
    ];
    if let Some(t) = &top {
        notes.insert(
            2,
            format!(
                "Top {k_top} in equal shares: Sharpe {:.2}, CAGR {:.1}%, max drawdown {:.1}% (traded back to equal shares whenever one of them switches).",
                t.metrics.sharpe,
                t.metrics.cagr * 100.0,
                t.metrics.max_drawdown * 100.0
            ),
        );
    }
    notes.extend(pool_notes(spec, &pool));
    let t: Vec<i64> = (from..n).map(|k| f.t(k)).collect();
    Ok(WfResult {
        train_days: train as u32,
        test_days: test as u32,
        anchored: wf.anchored,
        top_k: k_top as u32,
        oos_start: f.t(wins[0].1),
        t,
        changes,
        change_rate: changes as f64 / nw.saturating_sub(1).max(1) as f64,
        mean_is_score: is_sum / scored.max(1) as f64,
        mean_oos_score: oos_sum / scored.max(1) as f64,
        picks: pick_counts,
        latest_is_score: live.map_or(0.0, |r| r.0),
        latest_trained_to: latest.as_ref().map(|_| trained_to),
        next_run: latest.as_ref().map(|_| next_run),
        latest,
        tried: picks.len() as u32,
        sleeves: pool.all.iter().map(|x| x.stat.clone()).collect(),
        skipped: pool.skipped.clone(),
        benchmark_symbol: f.base.benchmark_symbol.clone(),
        benchmark_metrics: bench_m,
        benchmark: bench,
        windows,
        best,
        top,
        notes,
    })
}

#[cfg(test)]
#[path = "search_wf_tests.rs"]
mod tests;
