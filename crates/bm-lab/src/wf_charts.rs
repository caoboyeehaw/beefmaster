//! The chart of `bm-lab generate --walk-forward` (`docs/lab/report/walkforward.svg`), drawn
//! from `walkforward.csv` alone so the research report can draw it from the file too.
//!
//! One row per method over the held years of the SYNTHETIC chained paths, grouped and coloured
//! by score family (the round-17 and round-18 walk-forward scores, the round-23 and round-24
//! pools, buy and hold, the consensus rules, the static survivor blends, the all-rules
//! average), and one column of bars per
//! measure: CAGR 10th percentile, median Sharpe, worst drawdown, selection skill (the share of
//! held path-years it beat the all-rules average, from the 50% coin flip), and, when the CSV
//! has them, the Sharpe and skill with every held rule paying 10 bps per side on its own
//! trading. Hand-written SVG in the style of `robust_charts`: transparent background, mid-tone
//! colours, flat square bars, a title, column titles and ticks, the SYNTHETIC label and a
//! source footer. Deterministic: the same CSV gives byte-identical SVG.

use std::fmt::Write as _;

use crate::generated_wf::{
    GROWTH_MAX_DD, LONG_LOOKBACK_YEARS, POOL_TOP, POOL_WIDE, RULE_COST, SHRINK_DAYS,
    SHRINK_DAYS_STRONG, TURNOVER_CAP,
};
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
    fn grid(&mut self, x1: f64, y1: f64, x2: f64, y2: f64) {
        let _ = writeln!(
            self.s,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{TEXT}" stroke-opacity="0.25" stroke-width="1"/>"#
        );
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: &str) {
        let _ = writeln!(
            self.s,
            r#"<rect x="{x:.1}" y="{y:.1}" width="{:.1}" height="{:.1}" fill="{color}"/>"#,
            w.max(0.0),
            h.max(0.0)
        );
    }
    fn legend(&mut self, mut x: f64, y: f64, items: &[(&str, bool, &str)]) {
        for (color, dash, label) in items {
            if *dash {
                self.line(x, y - 4.0, x + 16.0, y - 4.0, color, 1.5, "5 3");
            } else {
                self.rect(x + 3.5, y - 8.5, 9.0, 9.0, color);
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

fn pct0(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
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

// Mid-tone colours for the round-18 score families (read on light and dark backgrounds).
const PURPLE: &str = "#a371f7";
const GOLD: &str = "#c69026";
const TAN: &str = "#b08968";
const GREEN: &str = "#5f9e3a";
const CRIMSON: &str = "#d6336c";
// The round-23 walk-forward pools.
const YELLOW: &str = "#d4a72c";
const INDIGO: &str = "#6e7bf2";
// The round-24 walk-forward pools (the wide pool shares round 23's `net-sharpe-5y-cap-pool`).
const OLIVE: &str = "#8a8f2b";
const ROSE: &str = "#e8738a";
const SLATE: &str = "#5c7c99";
const MAGENTA: &str = "#c450c4";
// The round-25 walk-forward pools (`shrunk60` a darker shade of round 24's `shrunk`).
const BROWN: &str = "#b5651d";
const DEEP_ROSE: &str = "#b04a5e";

/// The group of a row: a walk-forward method's score (`wf-<score>-<pick>` -> `<score>`; a
/// round-23 or round-24 pool `wf-<score>-pool-<k>` -> `<score>-pool`, so the pools of one score
/// and different sizes share a group, labelled by size), or its kind for the rest.
fn group_of(method: &str, kind: &str) -> String {
    if kind != "walk-forward" {
        return kind.to_string();
    }
    let rest = method.strip_prefix("wf-").unwrap_or(method);
    if let Some(i) = rest.rfind("-pool-") {
        return format!("{}-pool", &rest[..i]);
    }
    for pick in ["-top-", "-family-", "-decor-"] {
        if let Some(i) = rest.rfind(pick) {
            return rest[..i].to_string();
        }
    }
    rest.to_string()
}

/// A walk-forward row's pick (`top-10`, `decor-8`), or the method id for the rest.
fn row_label(method: &str, kind: &str) -> String {
    if kind == "walk-forward" {
        let g = group_of(method, kind);
        let g = g.strip_suffix("-pool").unwrap_or(&g);
        if let Some(p) = method.strip_prefix(&format!("wf-{g}-")) {
            return p.to_string();
        }
    }
    method.to_string()
}

/// The title and colour of a group.
fn group_style(group: &str) -> (String, &'static str) {
    let cap = format!("turnover under {:.0}%/yr", TURNOVER_CAP * 100.0);
    let net = format!("net of {:.0} bps/side", RULE_COST * 10_000.0);
    let long = format!("{LONG_LOOKBACK_YEARS} years");
    match group {
        "sharpe" => ("walk-forward: Sharpe, 2 years (round 17)".into(), BLUE),
        "sharpe-dd" => (
            "walk-forward: Sharpe - 2 x max DD, 2 years (round 17)".into(),
            AQUA,
        ),
        "net-sharpe" => (
            format!("walk-forward: Sharpe {net}, 2 years (round 18)"),
            PURPLE,
        ),
        "sharpe-5y" => (format!("walk-forward: Sharpe, {long} (round 18)"), GOLD),
        "sharpe-exp" => (
            "walk-forward: Sharpe, all past years (round 18)".into(),
            TAN,
        ),
        "sharpe-cap" => (
            format!("walk-forward: Sharpe, 2 years, {cap} (round 18)"),
            GREEN,
        ),
        "net-sharpe-5y-cap" => (
            format!("walk-forward: Sharpe {net}, {long}, {cap} (round 18)"),
            CRIMSON,
        ),
        "net-sharpe-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by Sharpe {net}, 2 years (round 23)"),
            YELLOW,
        ),
        "net-sharpe-5y-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} (round 23) or {POOL_WIDE} (round 24) by Sharpe {net}, {long}, {cap}"),
            INDIGO,
        ),
        "persist-5y-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by median yearly rank, Sharpe {net}, {long}, {cap} (round 24)"),
            OLIVE,
        ),
        "shrunk-5y-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by Sharpe {net} shrunk by days traded (k = {SHRINK_DAYS}), {long}, {cap} (round 24)"),
            ROSE,
        ),
        "net-sharpe-exp-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by Sharpe {net}, all past years, {cap} (round 24)"),
            SLATE,
        ),
        "growth-5y-cap-pool" => (
            format!(
                "walk-forward pool: top {POOL_TOP} by CAGR {net}, max DD under {:.0}%, {long}, {cap} (round 24)",
                GROWTH_MAX_DD * 100.0
            ),
            MAGENTA,
        ),
        "combo-5y-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by the mean rank under shrunk and all-past-years Sharpe {net}, {cap} (round 25)"),
            BROWN,
        ),
        "shrunk60-5y-cap-pool" => (
            format!("walk-forward pool: top {POOL_TOP} by Sharpe {net} shrunk by days traded (k = {SHRINK_DAYS_STRONG}), {long}, {cap} (round 25)"),
            DEEP_ROSE,
        ),
        "reference" => ("buy and hold".into(), TEXT),
        "consensus" => ("consensus rules (panel vote, no picking)".into(), TEXT),
        "static" => ("static survivors (picked with hindsight)".into(), ORANGE),
        "all-rules" => ("every rule, equal weight (the baseline)".into(), TEXT),
        g => (format!("walk-forward: {g}"), BLUE),
    }
}

struct Row {
    method: String,
    kind: String,
    group: String,
    /// Values by panel (None where the CSV has none).
    v: Vec<Option<f64>>,
}

/// One column of bars: a CSV column, its title, the value bars start from, and its format.
struct Panel {
    col: &'static str,
    title: &'static str,
    base: f64,
    /// Plot the negative of the value (drawdowns).
    neg: bool,
    fmt: fn(f64) -> String,
}

fn pct1(v: f64) -> String {
    format!("{:+.1}%", v * 100.0)
}

fn num2(v: f64) -> String {
    format!("{v:.2}")
}

/// The walk-forward chart from the text of `walkforward.csv`; `source` names it in the footer.
/// One row per method, grouped and coloured by score family; one column of bars per measure
/// (CAGR p10, median Sharpe, worst drawdown, skill, and the +10 bps Sharpe and skill when the
/// CSV has them), with the all-rules average as a dashed line (skill: the 50% coin flip).
pub fn walkforward_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in ["scope", "method", "kind", "cagr_p10", "worst_dd", "skill"] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    let all_panels = [
        Panel {
            col: "cagr_p10",
            title: "CAGR p10",
            base: 0.0,
            neg: false,
            fmt: pct1,
        },
        Panel {
            col: "sharpe_median",
            title: "Sharpe",
            base: 0.0,
            neg: false,
            fmt: num2,
        },
        Panel {
            col: "worst_dd",
            title: "worst DD",
            base: 0.0,
            neg: true,
            fmt: pct0,
        },
        Panel {
            col: "skill",
            title: "skill",
            base: 0.5,
            neg: false,
            fmt: pct0,
        },
        Panel {
            col: "sharpe_median_plus10bps",
            title: "Sharpe +10 bps",
            base: 0.0,
            neg: false,
            fmt: num2,
        },
        Panel {
            col: "skill_plus10bps",
            title: "skill +10 bps",
            base: 0.5,
            neg: false,
            fmt: pct0,
        },
    ];
    let panels: Vec<&Panel> = all_panels
        .iter()
        .filter(|p| t.col(p.col).is_some())
        .collect();
    let rows: Vec<Row> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "scope") == "all")
        .map(|r| {
            let (method, kind) = (t.get(r, "method").to_string(), t.get(r, "kind").to_string());
            Row {
                group: group_of(&method, &kind),
                v: panels
                    .iter()
                    .map(|p| t.num(r, p.col).map(|x| if p.neg { -x } else { x }))
                    .collect(),
                method,
                kind,
            }
        })
        .collect();
    if rows.is_empty() {
        return Err(format!("{source}: no `all` rows"));
    }
    let mut groups: Vec<String> = Vec::new();
    for r in &rows {
        if !groups.contains(&r.group) {
            groups.push(r.group.clone());
        }
    }
    let base_row = rows.iter().find(|r| r.kind == "all-rules");

    // Geometry.
    let (row_h, head_h, top) = (14.0, 20.0, 148.0);
    let label_w = rows
        .iter()
        .map(|r| text_w(&row_label(&r.method, &r.kind), 10.0))
        .fold(0.0, f64::max)
        + 30.0;
    let left = 16.0 + label_w;
    let (pw, val_w, gap) = (130.0, 48.0, 14.0);
    let px = |k: usize| left + k as f64 * (pw + val_w + gap);
    let body_h = groups.len() as f64 * head_h + rows.len() as f64 * row_h;
    let bottom = top + body_h;

    let wf: Vec<&Row> = rows.iter().filter(|r| r.kind == "walk-forward").collect();
    let skill_k = panels.iter().position(|p| p.col == "skill");
    let sk: Vec<f64> = wf
        .iter()
        .filter_map(|r| skill_k.and_then(|k| r.v[k]))
        .collect();
    let (lo, hi) = sk
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
            (a.min(*x), b.max(*x))
        });
    let title = if sk.is_empty() {
        "Walk-forward selection of the generated rules".to_string()
    } else {
        format!(
            "Walk-forward selection: {} methods beat all rules in {:.0}-{:.0}% of years (50% = no skill)",
            wf.len(),
            lo * 100.0,
            hi * 100.0
        )
    };
    let sub2 = "One row per method, grouped by how it scores rules. Bars start at 0 (skill at the 50% coin flip); dashed line: the all-rules average.";
    let sub3 = format!(
        "+10 bps: every held rule also pays {:.0} bps per side on its own trading (the all-rules line too).",
        RULE_COST * 10_000.0
    );
    let notes = [
        "Each year from the third: rules scored on a trailing window (2 years; 5 or all past years where the family says so),",
        "held at equal weight for a year, 10 bps per unit of turnover between rules. Skill: share of held path-years beating all rules.",
        "Static rows: survivors fixed, picked with hindsight on other paths. Round-18 and round-24 constants fixed before their runs, not tuned.",
    ];
    let w = px(panels.len()) + 16.0;
    let hgt = bottom + 40.0 + notes.len() as f64 * 14.0 + 30.0;
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, sub2, &sub3]);
    svg.legend(
        16.0,
        96.0,
        &[
            (TEXT, true, "all-rules average (skill: 50%)"),
            (ORANGE, false, "static survivors (hindsight)"),
            (TEXT, false, "SPY, QQQ, consensus, all rules"),
        ],
    );

    // Panel frames, titles, ticks, reference lines.
    for (k, p) in panels.iter().enumerate() {
        let vals: Vec<f64> = rows.iter().filter_map(|r| r.v[k]).collect();
        let mut dom = vals.clone();
        dom.push(p.base);
        let (x0, x1) = span(&dom, if p.base == 0.5 { 0.05 } else { 0.01 });
        let sx = |v: f64| px(k) + (v - x0) / (x1 - x0) * pw;
        svg.text(px(k), top - 24.0, "start", 11.0, true, p.title);
        for v in ticks(x0, x1, 4.0) {
            svg.grid(sx(v), top - 4.0, sx(v), bottom);
            svg.text(sx(v), top - 8.0, "middle", 9.0, false, &(p.fmt)(v));
        }
        svg.line(sx(p.base), top - 4.0, sx(p.base), bottom, TEXT, 1.0, "");
        let refv = if p.base == 0.5 {
            Some(0.5)
        } else {
            base_row.and_then(|r| r.v[k])
        };
        if let Some(v) = refv {
            svg.line(sx(v), top - 4.0, sx(v), bottom, TEXT, 1.2, "5 3");
        }
    }

    // Rows.
    let mut y = top;
    for g in &groups {
        let (name, color) = group_style(g);
        svg.rect(16.0, y + 6.0, 9.0, 9.0, color);
        svg.text(30.0, y + 14.5, "start", 11.0, true, &name);
        y += head_h;
        for r in rows.iter().filter(|r| &r.group == g) {
            svg.text(
                30.0,
                y + 10.5,
                "start",
                10.0,
                false,
                &row_label(&r.method, &r.kind),
            );
            for (k, p) in panels.iter().enumerate() {
                let vals: Vec<f64> = rows.iter().filter_map(|r| r.v[k]).collect();
                let mut dom = vals;
                dom.push(p.base);
                let (x0, x1) = span(&dom, if p.base == 0.5 { 0.05 } else { 0.01 });
                let sx = |v: f64| px(k) + (v - x0) / (x1 - x0) * pw;
                let Some(v) = r.v[k] else {
                    svg.text(px(k) + pw + 4.0, y + 10.5, "start", 10.0, false, "-");
                    continue;
                };
                let (a, b) = (sx(p.base).min(sx(v)), sx(p.base).max(sx(v)));
                svg.rect(a, y + 2.5, (b - a).max(1.0), row_h - 5.0, color);
                svg.text(
                    px(k) + pw + 4.0,
                    y + 10.5,
                    "start",
                    10.0,
                    false,
                    &(p.fmt)(v),
                );
            }
            y += row_h;
        }
    }
    let notes_top = bottom + 30.0;
    for (i, n) in notes.iter().enumerate() {
        svg.text(16.0, notes_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --walk-forward). SYNTHETIC: generated prices, not market data."
    )))
}

/// The fresh walk-forward chart (`gen_walkforward_fresh.svg`, round 25) from the text of
/// `walkforward_fresh.csv`: one row per method with bars for the median held-year Sharpe, the
/// same at +10 bps per side and the worst drawdown (the all-rules average a dashed line); the
/// paired per-path margins against the round-23 pool with their 95% intervals; the three
/// pre-registered verdicts printed under the panels. Deterministic: the same CSV gives
/// byte-identical SVG.
pub fn fresh_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "part",
        "id",
        "kind",
        "paths",
        "sharpe_median",
        "sharpe_median_plus10bps",
        "worst_dd",
        "value",
        "ci_lo",
        "ci_hi",
        "verdict",
        "label",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    let tt = &t;
    let part = |p: &'static str| -> Vec<&Vec<String>> {
        tt.rows.iter().filter(|r| tt.get(r, "part") == p).collect()
    };
    // (id, colour, [Sharpe, Sharpe +10 bps, worst DD])
    let rows: Vec<(String, &str, [Option<f64>; 3])> = part("row")
        .into_iter()
        .map(|r| {
            let (id, kind) = (t.get(r, "id"), t.get(r, "kind"));
            (
                id.to_string(),
                group_style(&group_of(id, kind)).1,
                [
                    t.num(r, "sharpe_median"),
                    t.num(r, "sharpe_median_plus10bps"),
                    t.num(r, "worst_dd"),
                ],
            )
        })
        .collect();
    if rows.is_empty() {
        return Err(format!("{source}: no `row` lines"));
    }
    // (label, value, lo, hi): the margins with an interval.
    let tests: Vec<(String, f64, f64, f64)> = part("test")
        .into_iter()
        .filter_map(|r| {
            let id = t.get(r, "id");
            let name = id.strip_prefix("desc:").map_or_else(
                || "(a) shrunk pool, pre-registered".to_string(),
                |x| x.to_string(),
            );
            Some((
                name,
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
                "({}) {}: the check holds if {}",
                t.get(r, "id"),
                t.get(r, "verdict"),
                t.get(r, "label")
            )
        })
        .collect();
    let paths = part("row")
        .first()
        .map_or("?".to_string(), |r| t.get(r, "paths").to_string());
    let all_rules = rows.iter().find(|r| r.0 == "all-rules").map(|r| r.2);

    let (row_h, top, left) = (16.0, 120.0, 16.0);
    let label_w = rows
        .iter()
        .map(|r| text_w(&r.0, 10.0))
        .chain(tests.iter().map(|x| text_w(&x.0, 10.0)))
        .fold(0.0, f64::max);
    let (pw, val_w, gap) = (150.0, 44.0, 16.0);
    let x0 = left + label_w + 10.0;
    let px = |k: usize| x0 + k as f64 * (pw + val_w + gap);
    let titles = ["Sharpe", "Sharpe +10 bps", "worst DD"];
    let fmts: [fn(f64) -> String; 3] = [num2, num2, pct0];
    let doms: Vec<(f64, f64)> = (0..3)
        .map(|k| {
            let mut v: Vec<f64> = rows.iter().filter_map(|r| r.2[k]).collect();
            v.push(0.0);
            span(&v, 0.01)
        })
        .collect();
    let bottom = top + rows.len() as f64 * row_h;
    let t_top = bottom + 70.0;
    let mut tv: Vec<f64> = tests.iter().flat_map(|x| [x.1, x.2, x.3]).collect();
    tv.push(0.0);
    let (m0, m1) = span(&tv, 0.02);
    let mw = 2.0 * pw + val_w + gap;
    let msx = |v: f64| x0 + (v - m0) / (m1 - m0) * mw;
    let t_bottom = t_top + tests.len().max(1) as f64 * row_h;
    let notes_top = t_bottom + 48.0;
    let w =
        (px(3) + 16.0).max(left + notes.iter().map(|n| text_w(n, 10.0)).fold(0.0, f64::max) + 16.0);
    let hgt = notes_top + notes.len() as f64 * 14.0 + 30.0;
    let title = "Walk-forward pools on fresh paths: do round 24's findings hold on new seeds?";
    let sub2 = format!(
        "{paths} chained 20-year paths on seeds no earlier run used (31001 and up); only the pools and the references were computed."
    );
    let sub3 = format!(
        "Sharpe: median held-year Sharpe over cash. +10 bps: every held rule also pays {:.0} bps per side on its own trading. Dashed: all rules.",
        RULE_COST * 10_000.0
    );
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, &sub2, &sub3]);
    svg.legend(
        16.0,
        96.0,
        &[
            (INDIGO, false, "round 23 pool"),
            (ROSE, false, "round 24 shrunk pool"),
            (BROWN, false, "round 25 pools"),
            (ORANGE, false, "static survivors (hindsight)"),
            (TEXT, false, "SPY, QQQ, all rules"),
        ],
    );
    for (k, title) in titles.iter().enumerate() {
        let (a, b) = doms[k];
        let sx = |v: f64| px(k) + (v - a) / (b - a) * pw;
        svg.text(px(k), top - 24.0, "start", 11.0, true, title);
        for v in ticks(a, b, 4.0) {
            svg.grid(sx(v), top - 4.0, sx(v), bottom);
            svg.text(sx(v), top - 8.0, "middle", 9.0, false, &(fmts[k])(v));
        }
        svg.line(sx(0.0), top - 4.0, sx(0.0), bottom, TEXT, 1.0, "");
        if k < 2 {
            if let Some(v) = all_rules.and_then(|r| r[k]) {
                svg.line(sx(v), top - 4.0, sx(v), bottom, TEXT, 1.2, "5 3");
            }
        }
    }
    for (i, (id, color, v)) in rows.iter().enumerate() {
        let y = top + i as f64 * row_h;
        svg.text(x0 - 8.0, y + 11.5, "end", 10.0, false, id);
        for k in 0..3 {
            let (a, b) = doms[k];
            let sx = |v: f64| px(k) + (v - a) / (b - a) * pw;
            let Some(x) = v[k] else {
                svg.text(px(k) + pw + 4.0, y + 11.5, "start", 10.0, false, "-");
                continue;
            };
            let (l, r) = (sx(0.0).min(sx(x)), sx(0.0).max(sx(x)));
            svg.rect(l, y + 3.0, (r - l).max(1.0), row_h - 6.0, color);
            svg.text(
                px(k) + pw + 4.0,
                y + 11.5,
                "start",
                10.0,
                false,
                &(fmts[k])(x),
            );
        }
    }
    svg.text(
        x0,
        t_top - 24.0,
        "start",
        11.0,
        true,
        "Each pool minus the round-23 pool, held-year Sharpe per path: mean (square), 95% interval (bar)",
    );
    for v in ticks(m0, m1, 6.0) {
        svg.grid(msx(v), t_top - 4.0, msx(v), t_bottom);
        svg.text(msx(v), t_top - 8.0, "middle", 9.0, false, &num2(v));
    }
    svg.line(msx(0.0), t_top - 4.0, msx(0.0), t_bottom, TEXT, 1.5, "5 3");
    for (i, (label, v, lo, hi)) in tests.iter().enumerate() {
        let y = t_top + i as f64 * row_h + row_h / 2.0;
        let color = if label.starts_with("(a)") { ROSE } else { TEXT };
        svg.text(x0 - 8.0, y + 3.5, "end", 10.0, false, label);
        svg.rect(
            msx(*lo),
            y - 1.0,
            (msx(*hi) - msx(*lo)).max(1.0),
            2.0,
            color,
        );
        svg.rect(msx(*v) - 3.5, y - 3.5, 7.0, 7.0, color);
        svg.text(
            x0 + mw + 6.0,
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
        "Source: {source} (bm-lab generate --walk-forward --fresh). SYNTHETIC: generated prices, not market data."
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_wf::CSV_COLUMNS;

    /// A small walkforward.csv fixture (also used by the report tests).
    pub(crate) fn csv() -> String {
        let mut s = String::from("# SYNTHETIC test\n");
        s.push_str(&CSV_COLUMNS.join(","));
        s.push('\n');
        let col = |name: &str| CSV_COLUMNS.iter().position(|c| *c == name).unwrap();
        for (scope, m, kind, p10, dd, skill) in [
            (
                "all",
                "wf-sharpe-top-5",
                "walk-forward",
                "0.03",
                "0.40",
                "0.61",
            ),
            (
                "all",
                "wf-sharpe-dd-top-5",
                "walk-forward",
                "0.02",
                "0.35",
                "0.44",
            ),
            ("all", "hold-spy", "reference", "-0.04", "0.93", "0.40"),
            ("all", "hold-qqq", "reference", "-0.05", "0.94", "0.41"),
            ("all", "static-top-10", "static", "0.04", "0.34", "0.70"),
            ("all", "all-rules", "all-rules", "0.01", "0.30", ""),
            ("7001", "hold-spy", "reference", "0.50", "0.10", "1"),
        ] {
            let mut v = vec![String::new(); CSV_COLUMNS.len()];
            for (c, x) in [
                ("scope", scope),
                ("method", m),
                ("kind", kind),
                ("cagr_p10", p10),
                ("worst_dd", dd),
                ("skill", skill),
            ] {
                v[col(c)] = x.to_string();
            }
            s.push_str(&v.join(","));
            s.push('\n');
        }
        s
    }

    #[test]
    fn chart_is_well_formed_labelled_and_deterministic() {
        let text = csv();
        let src = "docs/lab/generated/walkforward.csv";
        let a = walkforward_chart(&text, src).unwrap();
        assert_eq!(a, walkforward_chart(&text, src).unwrap());
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<svg").count(), 1);
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains(
            "Source: docs/lab/generated/walkforward.csv (bm-lab generate --walk-forward)"
        ));
        assert!(a.contains("2 methods beat all rules in 44-61% of years (50% = no skill)"));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        for l in a.lines().filter(|l| l.starts_with("<text")) {
            assert_eq!(l.matches('<').count(), 2, "{l}");
        }
        // Six rows (the per-path row is not drawn) in five groups; bars for CAGR p10 and
        // worst DD on every row, skill on five (all-rules has none), none for the empty
        // columns; two legend squares and one per group.
        assert_eq!(a.matches("<rect").count(), 2 + 5 + 6 + 6 + 5);
        for g in [
            "walk-forward: Sharpe, 2 years (round 17)",
            "walk-forward: Sharpe - 2 x max DD, 2 years (round 17)",
            "buy and hold",
            "static survivors (picked with hindsight)",
            "every rule, equal weight (the baseline)",
        ] {
            assert!(a.contains(&format!(">{g}</text>")), "{g}");
        }
        for k in [">top-5<", ">hold-spy<", ">all-rules<", ">static-top-10<"] {
            assert!(a.contains(k), "{k}");
        }
        for k in [
            ">CAGR p10<",
            ">Sharpe<",
            ">worst DD<",
            ">skill<",
            ">skill +10 bps<",
        ] {
            assert!(a.contains(k), "{k}");
        }
        // Flat and square: no circles, no rounded corners, no CSS.
        assert!(!a.contains("<circle") && !a.contains(" rx=") && !a.contains("<style"));
    }

    #[test]
    fn rows_group_by_score_family() {
        assert_eq!(group_of("wf-sharpe-top-10", "walk-forward"), "sharpe");
        assert_eq!(
            group_of("wf-sharpe-dd-family-5", "walk-forward"),
            "sharpe-dd"
        );
        assert_eq!(
            group_of("wf-net-sharpe-5y-cap-decor-8", "walk-forward"),
            "net-sharpe-5y-cap"
        );
        assert_eq!(group_of("hold-spy", "reference"), "reference");
        assert_eq!(row_label("wf-sharpe-exp-top-20", "walk-forward"), "top-20");
        assert_eq!(
            group_of("wf-net-sharpe-5y-cap-pool-30", "walk-forward"),
            "net-sharpe-5y-cap-pool"
        );
        assert_eq!(
            group_of("wf-net-sharpe-pool-30", "walk-forward"),
            "net-sharpe-pool"
        );
        assert_eq!(
            row_label("wf-net-sharpe-pool-30", "walk-forward"),
            "pool-30"
        );
        // Round 24: each new score is its own group; the wide pool joins round 23's group.
        for (m, g, l) in [
            (
                "wf-persist-5y-cap-pool-30",
                "persist-5y-cap-pool",
                "pool-30",
            ),
            ("wf-shrunk-5y-cap-pool-30", "shrunk-5y-cap-pool", "pool-30"),
            (
                "wf-net-sharpe-exp-cap-pool-30",
                "net-sharpe-exp-cap-pool",
                "pool-30",
            ),
            (
                "wf-net-sharpe-5y-cap-pool-60",
                "net-sharpe-5y-cap-pool",
                "pool-60",
            ),
            ("wf-growth-5y-cap-pool-30", "growth-5y-cap-pool", "pool-30"),
            ("wf-combo-5y-cap-pool-30", "combo-5y-cap-pool", "pool-30"),
            (
                "wf-shrunk60-5y-cap-pool-30",
                "shrunk60-5y-cap-pool",
                "pool-30",
            ),
        ] {
            assert_eq!(group_of(m, "walk-forward"), g, "{m}");
            assert_eq!(row_label(m, "walk-forward"), l, "{m}");
            assert!(group_style(g).0.contains("pool"), "{g}");
        }
        assert_eq!(row_label("consensus_trend", "consensus"), "consensus_trend");
        // Every round-18 family has its own colour.
        let colours: Vec<&str> = [
            "sharpe",
            "sharpe-dd",
            "net-sharpe",
            "sharpe-5y",
            "sharpe-exp",
            "sharpe-cap",
            "net-sharpe-5y-cap",
            "net-sharpe-pool",
            "net-sharpe-5y-cap-pool",
            "persist-5y-cap-pool",
            "shrunk-5y-cap-pool",
            "net-sharpe-exp-cap-pool",
            "growth-5y-cap-pool",
            "combo-5y-cap-pool",
            "shrunk60-5y-cap-pool",
            "static",
        ]
        .iter()
        .map(|g| group_style(g).1)
        .collect();
        let mut d = colours.clone();
        d.sort();
        d.dedup();
        assert_eq!(d.len(), colours.len());
    }

    #[test]
    fn missing_columns_or_rows_are_errors() {
        assert!(walkforward_chart("scope,method\nall,x\n", "f").is_err());
        let header = CSV_COLUMNS.join(",") + "\n";
        assert!(walkforward_chart(&header, "f").is_err());
    }

    #[test]
    fn fresh_chart_is_well_formed_labelled_and_deterministic() {
        let text = crate::wf_fresh::tests::csv_fixture();
        let src = "docs/lab/generated/walkforward_fresh.csv";
        let a = fresh_chart(&text, src).unwrap();
        assert_eq!(a, fresh_chart(&text, src).unwrap());
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains(
            "Source: docs/lab/generated/walkforward_fresh.csv (bm-lab generate --walk-forward --fresh)"
        ));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        for id in [
            ">wf-shrunk-5y-cap-pool-30<",
            ">wf-combo-5y-cap-pool-30<",
            ">wf-shrunk60-5y-cap-pool-30<",
            ">static-50<",
            ">hold-spy<",
            ">(a) shrunk pool, pre-registered<",
        ] {
            assert!(a.contains(id), "{id}");
        }
        assert_eq!(a.matches(": the check holds if ").count(), 3);
        // Five legend squares, three bars per row (14 rows), and a bar and a square per margin
        // (the pre-registered one and eight descriptive ones).
        assert_eq!(a.matches("<rect").count(), 5 + 3 * 14 + 2 * 9);
        // Flat and square: no circles, no rounded corners, no CSS.
        assert!(!a.contains("<circle") && !a.contains(" rx=") && !a.contains("<style"));
        assert!(fresh_chart("part,id\nrow,x\n", "f").is_err());
        let header = crate::wf_fresh::CSV_COLUMNS.join(",") + "\n";
        assert!(fresh_chart(&header, "f").is_err());
    }
}
