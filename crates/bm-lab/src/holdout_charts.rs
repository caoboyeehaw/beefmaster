//! The chart of `bm-lab generate --holdout` (`docs/lab/report/gen_holdout.svg`), drawn from
//! `holdout.csv` alone so the research report can draw it from the file too.
//!
//! Two panels on the holdout paths: each survivor's and each random rule's screen
//! out-of-sample Sharpe against its holdout Sharpe, with the median holdout Sharpe of all
//! generated rules by screen bin (does the screen predict the holdout?); and the median
//! holdout Sharpe with its 10th-90th percentile range for the references, the equal-weight
//! portfolios, the median rules, the survivor blends, the best templates and the consensus
//! rules. The survivors-vs-random tests are printed under the panels. Hand-written SVG in the
//! style of `report_charts`: transparent background, mid-tone colors, a title, axis labels, a
//! legend, the SYNTHETIC label and a source footer. Deterministic: the same CSV gives
//! byte-identical SVG.

use std::fmt::Write as _;

use crate::report_charts::{AQUA, BLUE, ORANGE, SYNTH, TEXT};
use crate::research_report::Table;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Approximate width of monospace text at `size` px.
fn text_w(s: &str, size: f64) -> f64 {
    s.chars().count() as f64 * size * 0.6
}

struct Svg {
    h: f64,
    s: String,
}

impl Svg {
    fn new(w: f64, h: f64, title: &str, sub: &[&str]) -> Svg {
        let w = sub
            .iter()
            .map(|l| text_w(l, 11.0))
            .chain(std::iter::once(text_w(title, 15.0)))
            .fold(w, |a, x| a.max(x + 32.0))
            .ceil();
        let mut s = String::new();
        let _ = writeln!(
            s,
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="monospace" font-size="11" fill="{TEXT}">"#
        );
        let _ = writeln!(s, "<title>{}</title>", esc(title));
        let mut svg = Svg { h, s };
        svg.text(16.0, 22.0, "start", 15.0, true, title);
        for (i, line) in sub.iter().enumerate() {
            let bold = line.contains("SYNTHETIC");
            svg.text(16.0, 40.0 + 15.0 * i as f64, "start", 11.0, bold, line);
        }
        svg
    }
    fn text(&mut self, x: f64, y: f64, anchor: &str, size: f64, bold: bool, t: &str) {
        let _ = writeln!(
            self.s,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" font-size="{size}"{}>{}</text>"#,
            if bold { r#" font-weight="bold""# } else { "" },
            esc(t)
        );
    }
    fn text_up(&mut self, x: f64, y: f64, size: f64, t: &str) {
        let _ = writeln!(
            self.s,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="middle" font-size="{size}" transform="rotate(-90 {x:.1} {y:.1})">{}</text>"#,
            esc(t)
        );
    }
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, color: &str, width: f64, dash: &str) {
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            self.s,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{color}" stroke-width="{width}"{d}/>"#
        );
    }
    fn polyline(&mut self, pts: &[(f64, f64)], color: &str, width: f64, dash: &str) {
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            self.s,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="{width}"{d}/>"#,
            p.join(" ")
        );
    }
    fn grid(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let _ = writeln!(
            self.s,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{TEXT}" stroke-opacity="0.25" stroke-width="1"/>"#
        );
    }
    fn dot(&mut self, x: f64, y: f64, r: f64, color: &str) {
        let _ = writeln!(
            self.s,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="{color}"/>"#
        );
    }
    /// A row of legend keys (a dot, or a dashed line for `dash`) starting at (x, y).
    fn legend(&mut self, mut x: f64, y: f64, items: &[(&str, bool, &str)]) {
        for (color, dash, label) in items {
            if *dash {
                self.line(x, y - 4.0, x + 16.0, y - 4.0, color, 1.5, "5 3");
            } else {
                self.dot(x + 8.0, y - 4.0, 4.0, color);
            }
            self.text(x + 21.0, y, "start", 11.0, false, label);
            x += 21.0 + text_w(label, 11.0) + 18.0;
        }
    }
    fn finish(mut self, footer: &str) -> String {
        let y = self.h - 10.0;
        self.text(16.0, y, "start", 10.0, false, footer);
        self.s.push_str("</svg>\n");
        self.s
    }
}

fn nice_step(raw: f64) -> f64 {
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let p = 10f64.powf(raw.log10().floor());
    let m = raw / p;
    let n = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 2.5 {
        2.5
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    n * p
}

fn ticks(lo: f64, hi: f64, n: f64) -> Vec<f64> {
    let step = nice_step((hi - lo) / n);
    let first = (lo / step - 1e-9).ceil() as i64;
    let last = (hi / step + 1e-9).floor() as i64;
    (first..=last.min(first + 50))
        .map(|k| if k == 0 { 0.0 } else { k as f64 * step })
        .collect()
}

fn num2(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

fn span(v: &[f64], min_pad: f64) -> (f64, f64) {
    let (lo, hi) = v
        .iter()
        .filter(|x| x.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
            (a.min(*x), b.max(*x))
        });
    if !lo.is_finite() {
        return (0.0, 1.0);
    }
    let pad = ((hi - lo) * 0.08).max(min_pad);
    (lo - pad, hi + pad)
}

struct Plot {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    x0: f64,
    x1: f64,
    y0: f64,
    y1: f64,
}

impl Plot {
    fn sx(&self, v: f64) -> f64 {
        self.x + (v - self.x0) / (self.x1 - self.x0) * self.w
    }
    fn sy(&self, v: f64) -> f64 {
        self.y + self.h - (v - self.y0) / (self.y1 - self.y0) * self.h
    }
}

fn median(mut v: Vec<f64>) -> f64 {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// Bins of the screen Sharpe for the all-rules line.
const BINS: usize = 20;
/// Templates drawn on the right (best median Sharpe first).
const TEMPLATES: usize = 3;

/// One row of the right panel.
struct Bar {
    id: String,
    color: &'static str,
    med: f64,
    p10: f64,
    p90: f64,
}

/// The holdout chart from the text of `holdout.csv`; `source` names it in the footer.
pub fn holdout_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "part",
        "row",
        "kind",
        "shape",
        "sharpe_median",
        "sharpe_p10",
        "sharpe_p90",
        "screen_sharpe",
        "stat",
        "value",
        "ci_lo",
        "ci_hi",
        "p_value",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    // Left: every rule's (screen, holdout).
    let mut rules: Vec<(f64, f64, String)> = Vec::new();
    for r in t.rows.iter().filter(|r| t.get(r, "part") == "rule") {
        if let (Some(x), Some(y)) = (t.num(r, "screen_sharpe"), t.num(r, "sharpe_median")) {
            rules.push((x, y, t.get(r, "kind").to_string()));
        }
    }
    let is_surv = |k: &str| k.starts_with("survivor");
    let is_rand = |k: &str| k == "random" || k == "survivor+random";
    if !rules.iter().any(|r| is_surv(&r.2)) || !rules.iter().any(|r| is_rand(&r.2)) {
        return Err(format!(
            "{source}: needs survivor and random rules with screen and holdout Sharpe"
        ));
    }
    // Right: the main rows over all paths.
    let all: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "row" && t.get(r, "shape") == "all")
        .collect();
    let bar = |r: &Vec<String>, color: &'static str| -> Option<Bar> {
        Some(Bar {
            id: t.get(r, "row").to_string(),
            color,
            med: t.num(r, "sharpe_median")?,
            p10: t.num(r, "sharpe_p10").unwrap_or(f64::NAN),
            p90: t.num(r, "sharpe_p90").unwrap_or(f64::NAN),
        })
    };
    let mut bars: Vec<Bar> = Vec::new();
    let mut templates: Vec<Bar> = Vec::new();
    for r in &all {
        let (id, kind) = (t.get(r, "row"), t.get(r, "kind"));
        let color = match kind {
            "reference" => TEXT,
            "blend" => BLUE,
            "consensus" | "template" => AQUA,
            "ew" | "group" if id.contains("survivors") => BLUE,
            "ew" | "group" if id.contains("random") => ORANGE,
            "ew" | "group" => AQUA,
            _ => continue,
        };
        if let Some(b) = bar(r, color) {
            if kind == "template" {
                templates.push(b);
            } else {
                bars.push(b);
            }
        }
    }
    templates.sort_by(|a, b| b.med.total_cmp(&a.med));
    bars.extend(templates.into_iter().take(TEMPLATES));
    bars.sort_by(|a, b| b.med.total_cmp(&a.med).then(a.id.cmp(&b.id)));
    let spy = bars.iter().find(|b| b.id == "hold-spy").map(|b| b.med);
    if bars.is_empty() {
        return Err(format!("{source}: no summary rows"));
    }
    // Tests.
    let test = |stat: &str| {
        t.rows.iter().find(|r| {
            t.get(r, "part") == "test"
                && t.get(r, "stat") == stat
                && matches!(t.get(r, "shape"), "" | "all")
        })
    };
    let f = |r: &Vec<String>, c: &str| t.num(r, c).map_or("-".to_string(), |x| format!("{x:+.2}"));
    let p = |r: &Vec<String>| match t.num(r, "p_value") {
        Some(x) if x < 0.001 => "< 0.001".to_string(),
        Some(x) => format!("{x:.3}"),
        None => "-".to_string(),
    };
    let mut notes: Vec<String> = Vec::new();
    if let Some(r) = test("paired_bootstrap_mean_sharpe") {
        notes.push(format!(
            "Survivors minus random 50, mean Sharpe per path: {} (95% {} to {}), p {}",
            f(r, "value"),
            f(r, "ci_lo"),
            f(r, "ci_hi"),
            p(r)
        ));
    }
    if let Some(r) = test("paired_bootstrap_ew_sharpe") {
        notes.push(format!(
            "Same, equal-weight portfolios: {} (95% {} to {}), p {}",
            f(r, "value"),
            f(r, "ci_lo"),
            f(r, "ci_hi"),
            p(r)
        ));
    }
    if let Some(r) = test("subset_test_survivors") {
        notes.push(format!(
            "Survivors' mean holdout Sharpe {} vs 95% of random 50-rule subsets {} to {}: p {}",
            f(r, "value"),
            f(r, "ci_lo"),
            f(r, "ci_hi"),
            p(r)
        ));
    }
    let rho: Vec<String> = [
        ("spearman_screen_holdout_100", "survivors+random"),
        ("spearman_screen_holdout_all", "all rules"),
        ("spearman_screen_holdout_survivors", "within survivors"),
    ]
    .iter()
    .filter_map(|(s, l)| test(s).map(|r| format!("{l} {}", f(r, "value"))))
    .collect();
    if !rho.is_empty() {
        notes.push(format!(
            "Spearman screen vs holdout Sharpe: {}",
            rho.join(", ")
        ));
    }

    // Bins of all rules by screen Sharpe.
    let mut by: Vec<(f64, f64)> = rules.iter().map(|r| (r.0, r.1)).collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut line: Vec<(f64, f64)> = Vec::new();
    let bins = BINS.min(by.len());
    for b in 0..bins {
        let (lo, hi) = (b * by.len() / bins, (b + 1) * by.len() / bins);
        if hi > lo {
            let xs: Vec<f64> = by[lo..hi].iter().map(|p| p.0).collect();
            let ys: Vec<f64> = by[lo..hi].iter().map(|p| p.1).collect();
            line.push((median(xs), median(ys)));
        }
    }
    let shown: Vec<&(f64, f64, String)> = rules
        .iter()
        .filter(|r| is_surv(&r.2) || is_rand(&r.2))
        .collect();

    let (pw, ph, top, left) = (420.0, 330.0, 112.0, 74.0);
    let xs: Vec<f64> = shown
        .iter()
        .map(|r| r.0)
        .chain(line.iter().map(|p| p.0))
        .collect();
    let mut ys: Vec<f64> = shown
        .iter()
        .map(|r| r.1)
        .chain(line.iter().map(|p| p.1))
        .collect();
    ys.extend(spy);
    let (x0, x1) = span(&xs, 0.05);
    let (y0, y1) = span(&ys, 0.05);
    let p1 = Plot {
        x: left,
        y: top,
        w: pw,
        h: ph,
        x0,
        x1,
        y0,
        y1,
    };
    let label_w = bars.iter().map(|b| text_w(&b.id, 10.0)).fold(0.0, f64::max);
    let row_h = 14.0;
    let p2h = (bars.len() as f64 * row_h).max(ph);
    let vals: Vec<f64> = bars
        .iter()
        .flat_map(|b| [b.med, b.p10, b.p90])
        .chain([0.0])
        .collect();
    let (b0, b1) = span(&vals, 0.05);
    let p2 = Plot {
        x: left + pw + 70.0 + label_w,
        y: top,
        w: 300.0,
        h: p2h,
        x0: b0,
        x1: b1,
        y0: 0.0,
        y1: 1.0,
    };
    let notes_top = top + p2h.max(ph) + 52.0;
    let w =
        (p2.x + p2.w + 60.0).max(left + notes.iter().map(|n| text_w(n, 10.0)).fold(0.0, f64::max));
    let hgt = notes_top + notes.len() as f64 * 14.0 + 30.0;
    let title = "Holdout: do the survivors beat 50 rules drawn at random on new shapes?";
    let sub2 = format!("{} new shapes, fresh seeds, nothing selected on them. Left: screen vs holdout Sharpe. Right: median holdout Sharpe, p10-p90.", shape_count(&t));
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, &sub2]);
    svg.legend(
        16.0,
        82.0,
        &[
            (BLUE, false, "survivors (and their blends)"),
            (ORANGE, false, "random 50"),
            (AQUA, false, "all rules / templates / consensus"),
            (TEXT, true, "hold SPY"),
        ],
    );

    // Left panel.
    svg.text(
        p1.x,
        p1.y - 10.0,
        "start",
        12.0,
        true,
        "Screen OOS Sharpe vs holdout Sharpe, per rule",
    );
    let (b, r) = (p1.y + p1.h, p1.x + p1.w);
    for v in ticks(p1.x0, p1.x1, 5.0) {
        svg.grid(p1.sx(v), p1.y, p1.sx(v), b);
        svg.text(p1.sx(v), b + 14.0, "middle", 10.0, false, &num2(v));
    }
    for v in ticks(p1.y0, p1.y1, 5.0) {
        svg.grid(p1.x, p1.sy(v), r, p1.sy(v));
        svg.text(p1.x - 5.0, p1.sy(v) + 3.5, "end", 10.0, false, &num2(v));
    }
    svg.line(p1.x, p1.y, p1.x, b, TEXT, 1.0, "");
    svg.line(p1.x, b, r, b, TEXT, 1.0, "");
    svg.text(
        p1.x + p1.w / 2.0,
        b + 30.0,
        "middle",
        11.0,
        false,
        "screen out-of-sample Sharpe (bm-lab generate)",
    );
    svg.text_up(
        p1.x - 42.0,
        p1.y + p1.h / 2.0,
        11.0,
        "holdout Sharpe (median over paths)",
    );
    if let Some(s) = spy {
        svg.line(p1.x, p1.sy(s), r, p1.sy(s), TEXT, 1.5, "5 3");
        svg.text(r - 4.0, p1.sy(s) - 4.0, "end", 10.0, false, "hold SPY");
    }
    let pts: Vec<(f64, f64)> = line.iter().map(|(x, y)| (p1.sx(*x), p1.sy(*y))).collect();
    if pts.len() > 1 {
        svg.polyline(&pts, AQUA, 2.0, "");
        let (x, y) = pts[pts.len() - 1];
        svg.text(
            x - 4.0,
            y - 6.0,
            "end",
            10.0,
            false,
            "all rules, median by screen bin",
        );
    }
    for (x, y, k) in &shown {
        let c = if is_surv(k) { BLUE } else { ORANGE };
        svg.dot(p1.sx(*x), p1.sy(*y), 3.0, c);
    }

    // Right panel.
    svg.text(
        p2.x - label_w - 8.0,
        p2.y - 10.0,
        "start",
        12.0,
        true,
        "Holdout Sharpe by row (dot median, bar p10 to p90)",
    );
    let pb = p2.y + p2.h;
    for v in ticks(p2.x0, p2.x1, 5.0) {
        svg.grid(p2.sx(v), p2.y, p2.sx(v), pb);
        svg.text(p2.sx(v), pb + 14.0, "middle", 10.0, false, &num2(v));
    }
    svg.line(p2.sx(0.0), p2.y, p2.sx(0.0), pb, TEXT, 1.0, "");
    svg.line(p2.x, pb, p2.x + p2.w, pb, TEXT, 1.0, "");
    if let Some(s) = spy {
        svg.line(p2.sx(s), p2.y, p2.sx(s), pb, TEXT, 1.5, "5 3");
    }
    svg.text(
        p2.x + p2.w / 2.0,
        pb + 30.0,
        "middle",
        11.0,
        false,
        "Sharpe over the cash yield, per path",
    );
    for (i, bar) in bars.iter().enumerate() {
        let y = p2.y + row_h * (i as f64 + 0.5);
        svg.text(p2.x - 8.0, y + 3.5, "end", 10.0, false, &bar.id);
        if bar.p10.is_finite() && bar.p90.is_finite() {
            svg.line(p2.sx(bar.p10), y, p2.sx(bar.p90), y, bar.color, 2.0, "");
        }
        svg.dot(p2.sx(bar.med), y, 3.5, bar.color);
        svg.text(
            p2.x + p2.w + 6.0,
            y + 3.5,
            "start",
            10.0,
            false,
            &num2(bar.med),
        );
    }

    for (i, n) in notes.iter().enumerate() {
        svg.text(left, notes_top + 14.0 * i as f64, "start", 10.0, i == 0, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --holdout). SYNTHETIC: generated prices, not market data."
    )))
}

/// Distinct shapes of the `shape` rows (the shapes of the main run).
fn shape_count(t: &Table) -> usize {
    let mut v: Vec<&str> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "shape")
        .map(|r| t.get(r, "shape"))
        .collect();
    v.sort_unstable();
    v.dedup();
    v.len()
}

/// The pool kinds on the left: (kind, color, dashed, legend).
const POOL_SERIES: [(&str, &str, bool, &str); 4] = [
    ("top", BLUE, false, "top k survivors"),
    ("family", AQUA, false, "k survivors, family-balanced"),
    ("random-survivors", BLUE, true, "k survivors at random"),
    ("random", ORANGE, false, "k rules at random"),
];
/// The path sets on the right: (set, color, legend).
const MARGIN_SERIES: [(&str, &str, &str); 4] = [
    ("all", AQUA, "all shapes"),
    ("rising", BLUE, "rising"),
    ("flat", TEXT, "flat"),
    ("falling", ORANGE, "falling"),
];

/// The pool-size chart (`gen_holdout_pools.svg`) from the text of `holdout.csv`: the median
/// holdout Sharpe of each pool kind by pool size (random kinds with the 10th-90th percentile
/// of their draws), and the paired margin top k minus random k by shape group with its 95%
/// interval. Deterministic: the same CSV gives byte-identical SVG.
pub fn pools_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "part",
        "row",
        "kind",
        "shape",
        "stat",
        "k",
        "sharpe_median",
        "draw_p10",
        "draw_p90",
        "value",
        "ci_lo",
        "ci_hi",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    let kn = |r: &Vec<String>| t.num(r, "k").map(|x| x.round() as usize);
    // (kind, k, median, draw p10, draw p90) over all shapes.
    let mut pts: Vec<(String, usize, f64, f64, f64)> = Vec::new();
    for r in t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "pool" && t.get(r, "shape") == "all")
    {
        if let (Some(k), Some(m)) = (kn(r), t.num(r, "sharpe_median")) {
            pts.push((
                t.get(r, "kind").to_string(),
                k,
                m,
                t.num(r, "draw_p10").unwrap_or(f64::NAN),
                t.num(r, "draw_p90").unwrap_or(f64::NAN),
            ));
        }
    }
    // (set, k, value, lo, hi) of top_minus_random.
    let mut mar: Vec<(String, usize, f64, f64, f64)> = Vec::new();
    for r in t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "pool_test" && t.get(r, "stat") == "top_minus_random")
    {
        let set = t.get(r, "shape");
        if !MARGIN_SERIES.iter().any(|m| m.0 == set) {
            continue;
        }
        if let (Some(k), Some(v)) = (kn(r), t.num(r, "value")) {
            mar.push((
                set.to_string(),
                k,
                v,
                t.num(r, "ci_lo").unwrap_or(f64::NAN),
                t.num(r, "ci_hi").unwrap_or(f64::NAN),
            ));
        }
    }
    let mut ks: Vec<usize> = pts
        .iter()
        .map(|p| p.1)
        .chain(mar.iter().map(|m| m.1))
        .collect();
    ks.sort_unstable();
    ks.dedup();
    if pts.is_empty() || mar.is_empty() || ks.is_empty() {
        return Err(format!("{source}: no pool rows or pool margins"));
    }
    let spy = t
        .rows
        .iter()
        .find(|r| {
            t.get(r, "part") == "row" && t.get(r, "row") == "hold-spy" && t.get(r, "shape") == "all"
        })
        .and_then(|r| t.num(r, "sharpe_median"));

    let (pw, ph, top, left) = (420.0, 300.0, 130.0, 74.0);
    let slot = pw / ks.len() as f64;
    let at = |k: usize| {
        ks.iter()
            .position(|x| *x == k)
            .map(|i| (i as f64 + 0.5) * slot)
    };
    let mut ys: Vec<f64> = pts.iter().flat_map(|p| [p.2, p.3, p.4]).collect();
    ys.extend(spy);
    let (y0, y1) = span(&ys, 0.05);
    let p1 = Plot {
        x: left,
        y: top,
        w: pw,
        h: ph,
        x0: 0.0,
        x1: pw,
        y0,
        y1,
    };
    let mv: Vec<f64> = mar
        .iter()
        .flat_map(|m| [m.2, m.3, m.4])
        .chain([0.0])
        .collect();
    let (m0, m1) = span(&mv, 0.05);
    let p2 = Plot {
        x: left + pw + 110.0,
        y: top,
        w: pw,
        h: ph,
        x0: 0.0,
        x1: pw,
        y0: m0,
        y1: m1,
    };
    let find = |set: &str, k: usize| mar.iter().find(|m| m.0 == set && m.1 == k);
    let mut notes: Vec<String> = Vec::new();
    let mk = |k: usize| {
        find("all", k).map(|m| format!("k={k}: {:+.2} ({:+.2} to {:+.2})", m.2, m.3, m.4))
    };
    // Notes wrap at the plots' width: a lead, then its items, as many to a line as fit.
    let max_w = p2.x + p2.w - left;
    let wrap = |notes: &mut Vec<String>, lead: &str, items: Vec<String>| {
        let mut cur = lead.to_string();
        let mut first = true;
        for it in items {
            let next = if first {
                format!("{cur} {it}")
            } else {
                format!("{cur}, {it}")
            };
            if !first && text_w(&next, 10.0) > max_w {
                notes.push(format!("{cur},"));
                cur = format!("  {it}");
            } else {
                cur = next;
            }
            first = false;
        }
        notes.push(cur);
    };
    let parts: Vec<String> = ks.iter().filter_map(|k| mk(*k)).collect();
    wrap(
        &mut notes,
        "Top k minus random k, Sharpe per path, all shapes (95%):",
        parts,
    );
    let n_bold = notes.len();
    let pick: Vec<String> = pts
        .iter()
        .filter(|p| p.0 == "random-survivors" && p.3.is_finite())
        .map(|p| format!("k={}: {:.2} to {:.2}", p.1, p.3, p.4))
        .collect();
    wrap(
        &mut notes,
        "Pick risk, survivors at random (draws' median Sharpe, p10 to p90):",
        pick,
    );
    let notes_top = top + ph + 56.0;
    let w =
        (p2.x + p2.w + 30.0).max(left + notes.iter().map(|n| text_w(n, 10.0)).fold(0.0, f64::max));
    let hgt = notes_top + notes.len() as f64 * 14.0 + 30.0;
    let title = "Pool size on the holdout: top k survivors vs k drawn at random, equal weight";
    let sub2 = format!("{} shapes, fresh seeds, nothing selected on them. Left: median holdout Sharpe by pool size. Right: top k minus random k by shape group.", shape_count(&t));
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, &sub2]);
    let mut items: Vec<(&str, bool, &str)> = POOL_SERIES.iter().map(|s| (s.1, s.2, s.3)).collect();
    items.push((TEXT, true, "hold SPY"));
    svg.legend(16.0, 82.0, &items);
    let groups: Vec<(&str, bool, &str)> = MARGIN_SERIES.iter().map(|s| (s.1, false, s.2)).collect();
    svg.legend(16.0, 100.0, &groups);

    // Left panel.
    svg.text(
        p1.x,
        p1.y - 10.0,
        "start",
        12.0,
        true,
        "Median holdout Sharpe by pool size (bars: random draws p10-p90)",
    );
    let (b, r) = (p1.y + p1.h, p1.x + p1.w);
    for v in ticks(p1.y0, p1.y1, 5.0) {
        svg.grid(p1.x, p1.sy(v), r, p1.sy(v));
        svg.text(p1.x - 5.0, p1.sy(v) + 3.5, "end", 10.0, false, &num2(v));
    }
    for k in &ks {
        if let Some(x) = at(*k) {
            svg.text(p1.x + x, b + 14.0, "middle", 10.0, false, &k.to_string());
        }
    }
    svg.line(p1.x, p1.y, p1.x, b, TEXT, 1.0, "");
    svg.line(p1.x, b, r, b, TEXT, 1.0, "");
    svg.text(
        p1.x + p1.w / 2.0,
        b + 30.0,
        "middle",
        11.0,
        false,
        "rules in the pool (k)",
    );
    svg.text_up(
        p1.x - 42.0,
        p1.y + p1.h / 2.0,
        11.0,
        "Sharpe (median over paths)",
    );
    if let Some(s) = spy {
        svg.line(p1.x, p1.sy(s), r, p1.sy(s), TEXT, 1.5, "5 3");
    }
    for (j, (kind, color, dash, _)) in POOL_SERIES.iter().enumerate() {
        let off = (j as f64 - 1.5) * 5.0;
        let mut line: Vec<(f64, f64)> = Vec::new();
        for p in pts.iter().filter(|p| p.0 == *kind) {
            if let Some(x) = at(p.1) {
                let x = p1.x + x + off;
                if p.3.is_finite() && p.4.is_finite() {
                    svg.line(x, p1.sy(p.3), x, p1.sy(p.4), color, 1.5, "");
                }
                line.push((x, p1.sy(p.2)));
            }
        }
        if line.len() > 1 {
            svg.polyline(&line, color, 1.5, if *dash { "5 3" } else { "" });
        }
        for (x, y) in &line {
            svg.dot(*x, *y, 3.0, color);
        }
    }

    // Right panel.
    svg.text(
        p2.x,
        p2.y - 10.0,
        "start",
        12.0,
        true,
        "Top k minus random k, Sharpe per path (bars: 95%)",
    );
    let (b2, r2) = (p2.y + p2.h, p2.x + p2.w);
    for v in ticks(p2.y0, p2.y1, 5.0) {
        svg.grid(p2.x, p2.sy(v), r2, p2.sy(v));
        svg.text(p2.x - 5.0, p2.sy(v) + 3.5, "end", 10.0, false, &num2(v));
    }
    for k in &ks {
        if let Some(x) = at(*k) {
            svg.text(p2.x + x, b2 + 14.0, "middle", 10.0, false, &k.to_string());
        }
    }
    svg.line(p2.x, p2.y, p2.x, b2, TEXT, 1.0, "");
    svg.line(p2.x, b2, r2, b2, TEXT, 1.0, "");
    svg.line(p2.x, p2.sy(0.0), r2, p2.sy(0.0), TEXT, 1.0, "");
    svg.text(
        p2.x + p2.w / 2.0,
        b2 + 30.0,
        "middle",
        11.0,
        false,
        "rules in the pool (k)",
    );
    svg.text_up(p2.x - 42.0, p2.y + p2.h / 2.0, 11.0, "Sharpe difference");
    for (j, (set, color, _)) in MARGIN_SERIES.iter().enumerate() {
        let off = (j as f64 - 1.5) * 7.0;
        for k in &ks {
            if let (Some(x), Some(m)) = (at(*k), find(set, *k)) {
                let x = p2.x + x + off;
                if m.3.is_finite() && m.4.is_finite() {
                    svg.line(x, p2.sy(m.3), x, p2.sy(m.4), color, 1.5, "");
                }
                svg.dot(x, p2.sy(m.2), 3.0, color);
            }
        }
    }
    for (i, n) in notes.iter().enumerate() {
        svg.text(
            left,
            notes_top + 14.0 * i as f64,
            "start",
            10.0,
            i < n_bold,
            n,
        );
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --holdout). SYNTHETIC: generated prices, not market data."
    )))
}

/// The fresh sealed holdout chart (`gen_holdout_fresh.svg`, round 23) from the text of
/// `holdout_fresh.csv`: the median Sharpe (p10 to p90) and the worst drawdown of every row the
/// pre-registered comparisons read, and each paired margin with its 95% interval, the three
/// verdicts printed under the panels. Deterministic: the same CSV gives byte-identical SVG.
pub fn fresh_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "part",
        "id",
        "label",
        "paths",
        "sharpe_median",
        "sharpe_p10",
        "sharpe_p90",
        "worst_dd",
        "value",
        "ci_lo",
        "ci_hi",
        "verdict",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    let tt = &t;
    let part = |p: &'static str| -> Vec<&Vec<String>> {
        tt.rows.iter().filter(|r| tt.get(r, "part") == p).collect()
    };
    let color = |id: &str| match id {
        "hold-spy" => TEXT,
        "ew-random-50" => ORANGE,
        "ew-survivors" => BLUE,
        id if id.starts_with("top-") => BLUE,
        _ => AQUA,
    };
    // (label, color, median, p10, p90, worst DD)
    let rows: Vec<(String, &str, f64, f64, f64, f64)> = part("row")
        .into_iter()
        .filter_map(|r| {
            Some((
                t.get(r, "label").to_string(),
                color(t.get(r, "id")),
                t.num(r, "sharpe_median")?,
                t.num(r, "sharpe_p10").unwrap_or(f64::NAN),
                t.num(r, "sharpe_p90").unwrap_or(f64::NAN),
                t.num(r, "worst_dd").unwrap_or(f64::NAN),
            ))
        })
        .collect();
    if rows.is_empty() {
        return Err(format!("{source}: no `row` lines"));
    }
    // (label, value, lo, hi)
    let tests: Vec<(String, f64, f64, f64)> = part("test")
        .into_iter()
        .filter_map(|r| {
            Some((
                t.get(r, "label").to_string(),
                t.num(r, "value")?,
                t.num(r, "ci_lo")?,
                t.num(r, "ci_hi")?,
            ))
        })
        .collect();
    let notes: Vec<String> = part("verdict")
        .into_iter()
        .map(|r| {
            format!(
                "({}) {}: the claim holds if {}",
                t.get(r, "id"),
                t.get(r, "verdict"),
                t.get(r, "label")
            )
        })
        .collect();
    let paths = rows_paths(&t);

    let (top, left, row_h) = (112.0, 16.0, 18.0);
    let label_w = rows
        .iter()
        .map(|r| text_w(&r.0, 10.0))
        .chain(tests.iter().map(|x| text_w(&x.0, 10.0)))
        .fold(0.0, f64::max);
    let vals: Vec<f64> = rows
        .iter()
        .flat_map(|r| [r.2, r.3, r.4])
        .chain([0.0])
        .collect();
    let (s0, s1) = span(&vals, 0.05);
    let ph = rows.len() as f64 * row_h;
    let p1 = Plot {
        x: left + label_w + 8.0,
        y: top,
        w: 300.0,
        h: ph,
        x0: s0,
        x1: s1,
        y0: 0.0,
        y1: 1.0,
    };
    let dd_hi = rows.iter().map(|r| r.5).fold(0.0, f64::max).max(0.1) * 1.1;
    let p2 = Plot {
        x: p1.x + p1.w + 60.0,
        y: top,
        w: 220.0,
        h: ph,
        x0: 0.0,
        x1: dd_hi,
        y0: 0.0,
        y1: 1.0,
    };
    let t_top = top + ph + 76.0;
    let tv: Vec<f64> = tests
        .iter()
        .flat_map(|x| [x.1, x.2, x.3])
        .chain([0.0])
        .collect();
    let (m0, m1) = span(&tv, 0.05);
    let p3 = Plot {
        x: p1.x,
        y: t_top,
        w: 300.0,
        h: (tests.len().max(1) as f64) * row_h,
        x0: m0,
        x1: m1,
        y0: 0.0,
        y1: 1.0,
    };
    let notes_top = p3.y + p3.h + 52.0;
    let w =
        (p2.x + p2.w + 70.0).max(left + notes.iter().map(|n| text_w(n, 10.0)).fold(0.0, f64::max));
    let hgt = notes_top + notes.len() as f64 * 14.0 + 30.0;
    let title = "Fresh sealed holdout: do the pre-registered claims hold on new seeds?";
    let sub2 = format!("12 shapes, {paths} paths on seeds no earlier step used (23001 and 27001 up); only comparisons (a), (b) and (c) were computed.");
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, &sub2]);
    svg.legend(
        16.0,
        82.0,
        &[
            (BLUE, false, "survivors (equal weight, top-k pools)"),
            (AQUA, false, "survivor pool template"),
            (ORANGE, false, "random 50"),
            (TEXT, false, "hold SPY"),
        ],
    );

    // Sharpe.
    svg.text(
        p1.x,
        p1.y - 10.0,
        "start",
        12.0,
        true,
        "Sharpe (dot median, bar p10 to p90)",
    );
    let b1 = p1.y + p1.h;
    for v in ticks(p1.x0, p1.x1, 5.0) {
        svg.grid(p1.sx(v), p1.y, p1.sx(v), b1);
        svg.text(p1.sx(v), b1 + 14.0, "middle", 10.0, false, &num2(v));
    }
    svg.line(p1.sx(0.0), p1.y, p1.sx(0.0), b1, TEXT, 1.0, "");
    svg.line(p1.x, b1, p1.x + p1.w, b1, TEXT, 1.0, "");
    svg.text(
        p1.x + p1.w / 2.0,
        b1 + 30.0,
        "middle",
        11.0,
        false,
        "Sharpe over the cash yield, per path",
    );
    // Worst drawdown.
    svg.text(
        p2.x,
        p2.y - 10.0,
        "start",
        12.0,
        true,
        "Worst drawdown, any path",
    );
    let b2 = p2.y + p2.h;
    for v in ticks(0.0, p2.x1, 4.0) {
        svg.grid(p2.sx(v), p2.y, p2.sx(v), b2);
        svg.text(
            p2.sx(v),
            b2 + 14.0,
            "middle",
            10.0,
            false,
            &format!("{:.0}%", v * 100.0),
        );
    }
    svg.line(p2.x, p2.y, p2.x, b2, TEXT, 1.0, "");
    svg.line(p2.x, b2, p2.x + p2.w, b2, TEXT, 1.0, "");
    for (i, (label, c, med, lo, hi, dd)) in rows.iter().enumerate() {
        let y = p1.y + row_h * (i as f64 + 0.5);
        svg.text(p1.x - 8.0, y + 3.5, "end", 10.0, false, label);
        if lo.is_finite() && hi.is_finite() {
            svg.line(p1.sx(*lo), y, p1.sx(*hi), y, c, 2.0, "");
        }
        svg.dot(p1.sx(*med), y, 3.5, c);
        svg.text(
            p1.x + p1.w + 6.0,
            y + 3.5,
            "start",
            10.0,
            false,
            &num2(*med),
        );
        if dd.is_finite() {
            svg.line(p2.x, y, p2.sx(*dd), y, c, 8.0, "");
            svg.text(
                p2.sx(*dd) + 6.0,
                y + 3.5,
                "start",
                10.0,
                false,
                &format!("{:.0}%", dd * 100.0),
            );
        }
    }
    // Margins.
    svg.text(
        p3.x,
        p3.y - 10.0,
        "start",
        12.0,
        true,
        "Paired margins, mean per path (dot), 95% interval (bar)",
    );
    let b3 = p3.y + p3.h;
    for v in ticks(p3.x0, p3.x1, 5.0) {
        svg.grid(p3.sx(v), p3.y, p3.sx(v), b3);
        svg.text(p3.sx(v), b3 + 14.0, "middle", 10.0, false, &num2(v));
    }
    svg.line(p3.sx(0.0), p3.y, p3.sx(0.0), b3, TEXT, 1.5, "5 3");
    svg.line(p3.x, b3, p3.x + p3.w, b3, TEXT, 1.0, "");
    svg.text(
        p3.x + p3.w / 2.0,
        b3 + 30.0,
        "middle",
        11.0,
        false,
        "Sharpe difference per path",
    );
    for (i, (label, v, lo, hi)) in tests.iter().enumerate() {
        let y = p3.y + row_h * (i as f64 + 0.5);
        svg.text(p3.x - 8.0, y + 3.5, "end", 10.0, false, label);
        svg.line(p3.sx(*lo), y, p3.sx(*hi), y, AQUA, 2.0, "");
        svg.dot(p3.sx(*v), y, 3.5, AQUA);
        svg.text(
            p3.x + p3.w + 6.0,
            y + 3.5,
            "start",
            10.0,
            false,
            &format!("{v:+.2} ({lo:+.2} to {hi:+.2})"),
        );
    }
    for (i, n) in notes.iter().enumerate() {
        svg.text(left, notes_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --holdout --fresh). SYNTHETIC: generated prices, not market data."
    )))
}

/// Paths of the first `row` line of `holdout_fresh.csv`.
fn rows_paths(t: &Table) -> String {
    t.rows
        .iter()
        .find(|r| t.get(r, "part") == "row")
        .map_or("?".into(), |r| t.get(r, "paths").to_string())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_holdout::CSV_COLUMNS;

    /// A small holdout.csv fixture (also for the report tests).
    pub(crate) fn csv() -> String {
        let mut s = String::from("# SYNTHETIC test\n");
        s.push_str(&CSV_COLUMNS.join(","));
        s.push('\n');
        let col = |name: &str| CSV_COLUMNS.iter().position(|c| *c == name).unwrap();
        let mut put = |cells: &[(&str, String)]| {
            let mut v = vec![String::new(); CSV_COLUMNS.len()];
            for (c, x) in cells {
                v[col(c)] = x.clone();
            }
            s.push_str(&v.join(","));
            s.push('\n');
        };
        // (row, kind, median, p10, p90)
        for (id, kind, m, lo, hi) in [
            ("hold-spy", "reference", 0.30, -0.4, 0.8),
            ("hold-qqq", "reference", 0.25, -0.5, 0.9),
            ("ew-survivors", "ew", 0.22, -0.2, 0.6),
            ("ew-random-50", "ew", 0.12, -0.3, 0.5),
            ("ew-all-rules", "ew", 0.10, -0.3, 0.5),
            ("gen-top-10", "blend", 0.20, -0.2, 0.6),
            ("crash-aware", "template", 0.18, -0.1, 0.5),
            ("slow-trend", "template", 0.15, -0.1, 0.4),
            ("aggr", "template", 0.05, -0.3, 0.4),
            ("worst-template", "template", -0.10, -0.5, 0.2),
            ("consensus_trend", "consensus", 0.14, -0.2, 0.5),
            ("group-survivors", "group", 0.16, -0.3, 0.6),
            ("group-random-50", "group", 0.08, -0.4, 0.5),
            ("group-all-rules", "group", 0.07, -0.4, 0.5),
        ] {
            put(&[
                ("part", "row".into()),
                ("row", id.into()),
                ("kind", kind.into()),
                ("shape", "all".into()),
                ("sharpe_median", format!("{m}")),
                ("sharpe_p10", format!("{lo}")),
                ("sharpe_p90", format!("{hi}")),
            ]);
            // A per-shape copy the chart must ignore.
            put(&[
                ("part", "shape".into()),
                ("row", id.into()),
                ("kind", kind.into()),
                ("shape", "japan_decline".into()),
                ("sharpe_median", "9.5".into()),
            ]);
        }
        for i in 0..60 {
            let x = i as f64 / 60.0;
            let kind = match i {
                0..=4 => "survivor",
                5 => "survivor+random",
                6..=10 => "random",
                _ => "rule",
            };
            put(&[
                ("part", "rule".into()),
                ("row", format!("gen_{i:04}")),
                ("kind", kind.into()),
                ("shape", "all".into()),
                ("screen_sharpe", format!("{:.4}", 0.8 - x)),
                (
                    "sharpe_median",
                    format!("{:.4}", 0.1 + 0.2 * x - 0.1 * x * x),
                ),
            ]);
        }
        // Pool rows: (kind, k, median, draw p10, draw p90); a rising copy the chart ignores.
        for (kind, rand) in [
            ("top", false),
            ("family", false),
            ("random-survivors", true),
            ("random", true),
        ] {
            for k in [1usize, 5, 50] {
                let m = 0.02 * k as f64 / 50.0 + if rand { 0.0 } else { 0.05 };
                let (lo, hi) = if rand && k < 50 {
                    (format!("{:.4}", m - 0.2), format!("{:.4}", m + 0.2))
                } else {
                    (String::new(), String::new())
                };
                for shape in ["all", "rising"] {
                    put(&[
                        ("part", "pool".into()),
                        ("row", format!("{kind}-{k}")),
                        ("kind", kind.into()),
                        ("shape", shape.into()),
                        ("k", k.to_string()),
                        ("sharpe_median", format!("{m:.4}")),
                        ("draw_p10", lo.clone()),
                        ("draw_p90", hi.clone()),
                    ]);
                }
            }
        }
        for set in ["all", "rising", "flat", "falling", "r19"] {
            for k in [1usize, 5, 50] {
                put(&[
                    ("part", "pool_test".into()),
                    ("stat", "top_minus_random".into()),
                    ("shape", set.into()),
                    ("k", k.to_string()),
                    ("value", "0.1000".into()),
                    ("ci_lo", "0.0500".into()),
                    ("ci_hi", "0.1500".into()),
                ]);
            }
        }
        for (stat, v, lo, hi, p) in [
            (
                "paired_bootstrap_mean_sharpe",
                "0.0500",
                "-0.0100",
                "0.1100",
                "0.0700",
            ),
            (
                "paired_bootstrap_ew_sharpe",
                "0.0300",
                "-0.0200",
                "0.0800",
                "0.1200",
            ),
            (
                "subset_test_survivors",
                "0.1500",
                "0.0900",
                "0.1600",
                "0.0004",
            ),
            ("spearman_screen_holdout_100", "0.1200", "", "", ""),
            ("spearman_screen_holdout_all", "0.0800", "", "", ""),
        ] {
            put(&[
                ("part", "test".into()),
                ("stat", stat.into()),
                ("value", v.into()),
                ("ci_lo", lo.into()),
                ("ci_hi", hi.into()),
                ("p_value", p.into()),
            ]);
        }
        s
    }

    #[test]
    fn chart_is_well_formed_labelled_and_deterministic() {
        let text = csv();
        let src = "docs/lab/generated/holdout.csv";
        let a = holdout_chart(&text, src).unwrap();
        assert_eq!(a, holdout_chart(&text, src).unwrap());
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<svg").count(), 1);
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains("Source: docs/lab/generated/holdout.csv (bm-lab generate --holdout)"));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        for l in a.lines().filter(|l| l.starts_with("<text")) {
            assert_eq!(l.matches('<').count(), 2, "{l}");
        }
        // The best three templates only; per-shape copies ignored.
        for k in [
            ">crash-aware<",
            ">slow-trend<",
            ">aggr<",
            ">ew-survivors<",
            ">group-all-rules<",
        ] {
            assert!(a.contains(k), "{k}");
        }
        assert!(!a.contains(">worst-template<"));
        assert!(!a.contains(">9.5<"));
        // 11 survivor and random dots, 13 dots on the right, 4 in the legend.
        assert_eq!(a.matches("<circle").count(), 11 + 13 + 3);
        assert!(a.contains(
            "Survivors minus random 50, mean Sharpe per path: +0.05 (95% -0.01 to +0.11), p 0.070"
        ));
        assert!(a.contains(
            "Spearman screen vs holdout Sharpe: survivors+random +0.12, all rules +0.08"
        ));
        assert!(a.contains("random 50-rule subsets +0.09 to +0.16: p &lt; 0.001"));
    }

    #[test]
    fn pools_chart_is_well_formed_and_deterministic() {
        let text = csv();
        let src = "docs/lab/generated/holdout.csv";
        let a = pools_chart(&text, src).unwrap();
        assert_eq!(a, pools_chart(&text, src).unwrap());
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains("Source: docs/lab/generated/holdout.csv (bm-lab generate --holdout)"));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        assert!(!a.contains("style=") && !a.contains("filter") && !a.contains("<rect"));
        // Left: 4 kinds x 3 sizes; right: 4 sets x 3 sizes (r19 ignored); legend dots 3 + 4
        // (the random survivors' key is a dashed line).
        assert_eq!(a.matches("<circle").count(), 12 + 12 + 3 + 4);
        assert!(a.contains("k=1: +0.10 (+0.05 to +0.15)"));
        assert!(a.contains("Pick risk, survivors at random"));
        assert!(pools_chart(&CSV_COLUMNS.join(","), src).is_err());
    }

    #[test]
    fn missing_columns_or_rows_are_errors() {
        assert!(holdout_chart("part,row\nrow,x\n", "f").is_err());
        let header = CSV_COLUMNS.join(",") + "\n";
        assert!(holdout_chart(&header, "f").is_err());
    }
}
