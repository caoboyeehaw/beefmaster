//! Round 22: how much of SPY's moves the holdout rows take (`bm-lab generate --holdout`), on
//! **SYNTHETIC** prices (generated, not market data).
//!
//! The survivor pool beat SPY on the round-20 holdout by losing less, but made less than SPY in
//! the rising shapes. Per row and path this measures:
//!
//! * time in market: the capital-weighted share of the row in strategies holding a position at
//!   each close (`alloc::Run::time_in_market` for a blend; the engine's share of closes holding
//!   anything for a rule; 1 for buy and hold; the members' mean for an equal-weight row);
//! * up and down capture: over the path's months ([`MONTH`]-bar blocks from the start of
//!   trading) in which SPY rose, the row's summed return over SPY's; the same for the months SPY
//!   fell. Pooled over a path set: sums over all its paths' months, so each month counts once;
//! * beta of the row's daily returns to SPY's (median over paths).
//!
//! Nothing here selects anything: the rows are fixed before the run, as the holdout rule says.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;

use crate::generated::{f4, md_label};
use crate::generated_blends::{blend_row, read_survivors, Item, RowDef};
use crate::generated_holdout::{
    line, main_shapes, row_on, run, PathInfo, Study, EW_IDS, GROUPS, SET_NEW, SET_R19,
};
use crate::generated_robust::{quantile, slug};
use crate::generated_wf::{rules, survivor_columns};
use crate::stress::{pct, World};

/// Bars of one "month" of the capture.
pub const MONTH: usize = 21;

/// One row on one path.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Capture {
    pub exposure: f64,
    /// Summed monthly returns of the row and of SPY over the months SPY rose, and fell.
    pub up_row: f64,
    pub up_spy: f64,
    pub down_row: f64,
    pub down_spy: f64,
    pub beta: f64,
}

/// SPY's adjusted close on the world calendar (NaN where it has no bar).
pub fn spy_curve(w: &World, index: &HashMap<i64, usize>) -> Vec<f64> {
    let mut v = vec![f64::NAN; w.t.len()];
    for b in w.bars.get("SPY").map_or(&[][..], Vec::as_slice) {
        if let Some(&i) = index.get(&b.t) {
            v[i] = b.adj_close;
        }
    }
    v
}

/// [`Capture`] of `eq` against `spy` from bar `start` (both on the world calendar).
pub fn capture(eq: &[f64], spy: &[f64], start: usize, exposure: f64) -> Capture {
    let mut c = Capture {
        exposure,
        beta: f64::NAN,
        ..Capture::default()
    };
    let n = eq.len().min(spy.len());
    if n == 0 {
        return c;
    }
    let last = n - 1;
    let ok = |x: f64| x.is_finite() && x > 0.0;
    let mut b = start;
    while b < last {
        let e = (b + MONTH).min(last);
        if ok(eq[b]) && ok(eq[e]) && ok(spy[b]) && ok(spy[e]) {
            let (r, s) = (eq[e] / eq[b] - 1.0, spy[e] / spy[b] - 1.0);
            if s > 0.0 {
                c.up_row += r;
                c.up_spy += s;
            } else if s < 0.0 {
                c.down_row += r;
                c.down_spy += s;
            }
        }
        b = e;
    }
    let pairs: Vec<(f64, f64)> = (start.max(1)..n)
        .filter(|&i| ok(eq[i]) && ok(eq[i - 1]) && ok(spy[i]) && ok(spy[i - 1]))
        .map(|i| (eq[i] / eq[i - 1] - 1.0, spy[i] / spy[i - 1] - 1.0))
        .collect();
    if pairs.len() > 2 {
        let m = pairs.len() as f64;
        let (mr, ms) = pairs
            .iter()
            .fold((0.0, 0.0), |a, (r, s)| (a.0 + r / m, a.1 + s / m));
        let cov: f64 = pairs.iter().map(|(r, s)| (r - mr) * (s - ms)).sum();
        let var: f64 = pairs.iter().map(|(_, s)| (s - ms).powi(2)).sum();
        if var > 0.0 {
            c.beta = cov / var;
        }
    }
    c
}

/// A row over a set of paths.
#[derive(Debug, Clone, Copy, Default)]
pub struct CaptureSum {
    pub paths: usize,
    /// Mean over paths.
    pub exposure: f64,
    /// Pooled over the paths' months: summed row returns over summed SPY returns.
    pub up: f64,
    pub down: f64,
    /// Median over paths.
    pub beta: f64,
}

impl CaptureSum {
    pub fn of<'a>(caps: impl Iterator<Item = &'a Capture>) -> Self {
        let v: Vec<&Capture> = caps.collect();
        let sum = |f: fn(&Capture) -> f64| v.iter().map(|c| f(c)).sum::<f64>();
        let ratio = |a: f64, b: f64| if b.abs() > 1e-12 { a / b } else { f64::NAN };
        let betas: Vec<f64> = v.iter().map(|c| c.beta).filter(|b| b.is_finite()).collect();
        CaptureSum {
            paths: v.len(),
            exposure: if v.is_empty() {
                f64::NAN
            } else {
                sum(|c| c.exposure) / v.len() as f64
            },
            up: ratio(sum(|c| c.up_row), sum(|c| c.up_spy)),
            down: ratio(sum(|c| c.down_row), sum(|c| c.down_spy)),
            beta: quantile(&betas, 0.5),
        }
    }
}

/// The captures of `caps` on the paths of `st` in `set`.
fn sum_on(st: &Study, caps: &[Option<Capture>], set: &str) -> CaptureSum {
    let keep = |p: &PathInfo| st.in_set(p, set);
    CaptureSum::of(
        caps.iter()
            .zip(&st.paths)
            .filter(|(_, p)| keep(p))
            .filter_map(|(c, _)| c.as_ref()),
    )
}

/// Every row with a capture: (id, kind, label, captures per path).
fn rows(st: &Study) -> Vec<(String, &'static str, String, &[Option<Capture>])> {
    let mut v: Vec<(String, &'static str, String, &[Option<Capture>])> = st
        .rows
        .iter()
        .zip(&st.row_caps)
        .map(|(d, c)| (d.id.clone(), d.kind, d.name.clone(), c.as_slice()))
        .collect();
    for (e, id) in EW_IDS.iter().enumerate() {
        if let Some(c) = st.ew_caps.get(e) {
            v.push((id.to_string(), "ew", id.to_string(), c.as_slice()));
        }
    }
    v
}

/// Path sets of the capture lines and tables: all shapes, the three groups, then the two sets.
fn sets() -> Vec<&'static str> {
    let mut v = vec!["all"];
    v.extend(GROUPS);
    v.extend([SET_R19, SET_NEW]);
    v
}

/// The `capture` lines of `holdout.csv`: every row over every path set of [`sets`].
pub fn csv_lines(st: &Study) -> String {
    let mut s = String::new();
    for set in sets() {
        for (id, kind, label, caps) in rows(st) {
            let c = sum_on(st, caps, set);
            if c.paths == 0 {
                continue;
            }
            s.push_str(&line(&[
                ("part", "capture".into()),
                ("row", id),
                ("kind", kind.into()),
                ("label", label),
                ("shape", set.into()),
                ("paths", c.paths.to_string()),
                ("exposure", f4(c.exposure)),
                ("up_capture", f4(c.up)),
                ("down_capture", f4(c.down)),
                ("beta", f4(c.beta)),
            ]));
        }
    }
    s
}

/// Is this a row of the survivor-pool family (the pool template, round 22's variants and
/// round 23's concentrated pool and breadth-timed SPY)?
pub fn is_pool_row(kind: &str, name: &str) -> bool {
    kind == "template"
        && (name.starts_with("Survivor pool")
            || name.starts_with("Levered survivor pool")
            || name.starts_with("Survivor breadth-timed"))
}

/// The rows of the capture tables, in order: SPY, QQQ, the survivors' equal weight, then the
/// survivor-pool templates.
fn table_ids(st: &Study) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Vec::new();
    for id in ["hold-spy", "hold-qqq"] {
        if let Some(d) = st.rows.iter().find(|d| d.id == id) {
            v.push((d.id.clone(), d.name.clone()));
        }
    }
    v.push((
        "ew-survivors".into(),
        format!("the {} survivors, equal weight", st.surv.len()),
    ));
    for d in st.rows.iter().filter(|d| is_pool_row(d.kind, &d.name)) {
        v.push((d.id.clone(), d.name.clone()));
    }
    v
}

fn caps_of<'a>(st: &'a Study, id: &str) -> Option<&'a [Option<Capture>]> {
    if let Some(i) = st.rows.iter().position(|d| d.id == id) {
        return st.row_caps.get(i).map(Vec::as_slice);
    }
    let e = EW_IDS.iter().position(|x| *x == id)?;
    st.ew_caps.get(e).map(Vec::as_slice)
}

fn pc0(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

/// `holdout.md`'s capture section: time in market and capture by group, then CAGR, Sharpe and
/// worst drawdown by group, for [`table_ids`].
pub fn markdown(st: &Study) -> String {
    let mut md = String::new();
    let groups: Vec<&str> = std::iter::once("all")
        .chain(GROUPS)
        .filter(|g| st.paths.iter().any(|p| st.in_set(p, g)))
        .collect();
    let count = |set: &str| st.paths.iter().filter(|p| st.in_set(p, set)).count();
    let _ = writeln!(md, "## Exposure and capture vs SPY (SYNTHETIC scenarios)\n");
    let _ = writeln!(md, "Round 22. Time in market is the capital-weighted share of the row in strategies holding a position at each close (mean over paths). Up / down capture: over the {MONTH}-bar months in which SPY rose (fell), the row's summed return over SPY's, pooled over the group's paths. Beta: of daily returns to SPY's, median over paths. The survivor-pool rows are the pool template and round 22's variants (a 40% SPY or SPY covered-call core, the pool's idle money in a 10-month SPY trend rule, the levered-fund survivors with a 25% drawdown brake) and round 23's (the pool with idle money shared among the survivors holding a position, each at most 2x its share; SPY shares at 0%, 50% or 100% by the share of the top 30 survivors holding a position), fixed before this run.\n");
    let mut head = String::from("| row |");
    let mut sep = String::from("|---|");
    for g in &groups {
        let label = if *g == "all" { "all shapes" } else { g };
        let _ = write!(head, " {label} ({} paths) |", count(g));
        sep.push_str("---:|");
    }
    let ids = table_ids(st);
    let _ = writeln!(md, "Time in market / up capture / down capture / beta:\n");
    let _ = writeln!(md, "{head}\n{sep}");
    for (id, name) in &ids {
        let Some(caps) = caps_of(st, id) else {
            continue;
        };
        let mut l = format!("| {} |", md_label(name));
        for g in &groups {
            let c = sum_on(st, caps, g);
            let _ = write!(
                l,
                " {} / {} / {} / {} |",
                pc0(c.exposure),
                pc0(c.up),
                pc0(c.down),
                if c.beta.is_finite() {
                    format!("{:.2}", c.beta)
                } else {
                    "n/a".into()
                }
            );
        }
        let _ = writeln!(md, "{l}");
    }
    let _ = writeln!(
        md,
        "\nCAGR median / Sharpe median (over cash) / worst drawdown of any path:\n"
    );
    let _ = writeln!(md, "{head}\n{sep}");
    for (id, name) in &ids {
        let mut l = format!("| {} |", md_label(name));
        for g in &groups {
            let c = row_on(st, id, g).map_or("n/a".into(), |x| {
                format!(
                    "{} / {:.2} / {:.0}%",
                    pct(x.cagr_median),
                    x.sharpe_median,
                    x.worst_dd * 100.0
                )
            });
            let _ = write!(l, " {c} |");
        }
        let _ = writeln!(md, "{l}");
    }
    md.push('\n');
    md
}

/// `bm-lab generate --holdout --pool-only`: SPY, QQQ, the survivors (for their equal weight)
/// and the survivor-pool templates on the main holdout shapes, `seeds` seeds each from `first`
/// (and the round-20 shapes from their own first seed); prints [`markdown`], writes nothing.
pub fn quick(out: &Path, first: u64, seeds: u64, threads: usize) -> Result<(), String> {
    let path = out.join("survivors.csv");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let survivors = read_survivors(&text)?;
    let all = rules();
    let cols = survivor_columns(&survivors, &all)?;
    let kept: Vec<_> = cols.iter().map(|&i| all[i].clone()).collect();
    let mut rows: Vec<RowDef> = ["SPY", "QQQ"]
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
    for spec in bm_blend::templates::allocator_specs() {
        if is_pool_row("template", &spec.name) {
            rows.push(blend_row(
                &slug(&spec.name),
                "template",
                &spec,
                "allocator template".into(),
            )?);
        }
    }
    eprintln!(
        "holdout --pool-only: {} rows and {} survivors on {} shapes x {seeds} seeds (SYNTHETIC)",
        rows.len(),
        kept.len(),
        main_shapes(first).len()
    );
    let n = kept.len();
    let st = run(
        main_shapes(first),
        seeds,
        rows,
        kept,
        (0..n).collect(),
        Vec::new(),
        Vec::new(),
        threads,
    );
    println!(
        "# Holdout pool check (SYNTHETIC scenarios, {seeds} seeds per shape, nothing written)\n"
    );
    print!("{}", markdown(&st));
    Ok(())
}
