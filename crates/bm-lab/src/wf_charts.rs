//! The chart of `bm-lab generate --walk-forward` (`docs/lab/report/walkforward.svg`), drawn
//! from `walkforward.csv` alone so the research report can draw it from the file too.
//!
//! Two panels over the held years of the SYNTHETIC chained paths: each method's CAGR 10th
//! percentile against its worst drawdown (walk-forward picks, the static survivor blends, the
//! all-rules average, SPY and QQQ), and each method's selection skill (the share of held
//! path-years it beat the all-rules average) as bars against the 50% coin-flip line.
//! Hand-written SVG in the style of `robust_charts`: transparent background, mid-tone colors,
//! a title, axis labels, a legend, the SYNTHETIC label and a source footer. Deterministic: the
//! same CSV gives byte-identical SVG.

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

/// The color of a method: walk-forward picks by score, the static blends, the rest.
fn color(method: &str, kind: &str) -> &'static str {
    match kind {
        "walk-forward" if method.starts_with("wf-sharpe-dd") => AQUA,
        "walk-forward" => BLUE,
        "static" => ORANGE,
        _ => TEXT,
    }
}

struct Row {
    method: String,
    kind: String,
    /// Worst drawdown as a negative number.
    dd: f64,
    p10: f64,
    skill: Option<f64>,
}

/// The walk-forward chart from the text of `walkforward.csv`; `source` names it in the footer.
pub fn walkforward_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in ["scope", "method", "kind", "cagr_p10", "worst_dd", "skill"] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    let rows: Vec<Row> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "scope") == "all")
        .filter_map(|r| {
            Some(Row {
                method: t.get(r, "method").to_string(),
                kind: t.get(r, "kind").to_string(),
                dd: -t.num(r, "worst_dd")?,
                p10: t.num(r, "cagr_p10")?,
                skill: t.num(r, "skill"),
            })
        })
        .collect();
    if rows.is_empty() {
        return Err(format!("{source}: no `all` rows"));
    }
    let (pw, ph, top, left) = (420.0, 330.0, 120.0, 74.0);

    // ---- left: CAGR p10 vs worst DD
    let mut xs: Vec<f64> = rows.iter().map(|r| r.dd).collect();
    xs.push(0.0);
    let mut ys: Vec<f64> = rows.iter().map(|r| r.p10).collect();
    ys.push(0.0);
    let ((x0, x1), (y0, y1)) = (span(&xs, 0.02), span(&ys, 0.01));
    let sx = |v: f64| left + (v - x0) / (x1 - x0) * pw;
    let sy = |v: f64| top + ph - (v - y0) / (y1 - y0) * ph;

    // ---- right: skill bars
    let bars: Vec<&Row> = rows.iter().filter(|r| r.skill.is_some()).collect();
    let bx = left + pw + 250.0;
    let bw = 300.0;
    let bh = (ph / bars.len().max(1) as f64).min(22.0);
    let label_w = bars
        .iter()
        .map(|r| text_w(&r.method, 10.0))
        .fold(0.0, f64::max);

    let keys: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            format!(
                "{:>2} {}: CAGR p10 {:+.1}%, worst DD {}",
                i + 1,
                r.method,
                r.p10 * 100.0,
                pct0(r.dd)
            )
        })
        .collect();
    let key_top = top + ph + 62.0;
    let key_col = keys.iter().map(|k| text_w(k, 10.0)).fold(0.0, f64::max) + 24.0;
    let per_col = keys.len().div_ceil(2);
    let notes = [
        "Each year from the third: rules scored on the trailing 2 years only,",
        "held at equal weight for a year, 10 bps per unit of turnover.",
        "Static rows: survivors fixed, picked with hindsight on other paths.",
        "Skill: share of held path-years beating the all-rules average.",
    ];
    let w = (bx + bw + 60.0).max(left + 2.0 * key_col);
    let hgt = key_top + per_col.max(notes.len()) as f64 * 14.0 + notes.len() as f64 * 14.0 + 40.0;
    let wf: Vec<&Row> = rows.iter().filter(|r| r.kind == "walk-forward").collect();
    let sk: Vec<f64> = wf.iter().filter_map(|r| r.skill).collect();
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
    let sub2 = "Left: CAGR 10th percentile vs worst drawdown over the held years. Right: selection skill (share of path-years beating all rules).";
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, sub2]);
    svg.legend(
        16.0,
        82.0,
        &[
            (BLUE, false, "walk-forward, Sharpe"),
            (AQUA, false, "walk-forward, Sharpe - DD"),
            (ORANGE, false, "static survivors (hindsight)"),
            (TEXT, false, "SPY, QQQ, consensus, all rules"),
            (TEXT, true, "SPY p10 (left), 50% (right)"),
        ],
    );

    // Left axes.
    svg.text(
        left,
        top - 10.0,
        "start",
        12.0,
        true,
        "CAGR p10 vs worst drawdown",
    );
    let (b, r) = (top + ph, left + pw);
    for v in ticks(x0, x1, 5.0) {
        svg.grid(sx(v), top, sx(v), b);
        svg.text(sx(v), b + 14.0, "middle", 10.0, false, &pct0(v));
    }
    for v in ticks(y0, y1, 5.0) {
        svg.grid(left, sy(v), r, sy(v));
        svg.text(left - 5.0, sy(v) + 3.5, "end", 10.0, false, &pct0(v));
    }
    svg.line(left, top, left, b, TEXT, 1.0, "");
    svg.line(left, b, r, b, TEXT, 1.0, "");
    svg.text(
        left + pw / 2.0,
        b + 30.0,
        "middle",
        11.0,
        false,
        "worst drawdown of any path",
    );
    svg.text_up(
        left - 42.0,
        top + ph / 2.0,
        11.0,
        "CAGR, 10th percentile of paths",
    );
    if let Some(spy) = rows.iter().find(|r| r.method == "hold-spy") {
        let y = sy(spy.p10);
        svg.line(left, y, r, y, TEXT, 1.2, "5 3");
        svg.text(r - 3.0, y - 4.0, "end", 10.0, false, "SPY p10");
    }
    let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let (x, y) = (sx(row.dd), sy(row.p10));
        svg.dot(x, y, 4.0, color(&row.method, &row.kind));
        let label = format!("{}", i + 1);
        let lw = text_w(&label, 10.0);
        let cands = [
            (x + 6.0, y + 3.5),
            (x - 6.0 - lw, y + 3.5),
            (x - lw / 2.0, y - 7.0),
            (x - lw / 2.0, y + 14.0),
            (x + 6.0, y - 6.0),
            (x - 6.0 - lw, y + 12.0),
            (x + 6.0, y + 12.0),
            (x - 6.0 - lw, y - 6.0),
        ];
        let free = |q: &(f64, f64, f64, f64)| {
            !placed
                .iter()
                .any(|p| q.0 < p.2 + 1.0 && p.0 < q.2 + 1.0 && q.1 < p.3 + 1.0 && p.1 < q.3 + 1.0)
        };
        let (tx, ty) = cands
            .iter()
            .copied()
            .find(|(cx, cy)| free(&(*cx, cy - 8.0, cx + lw, cy + 2.5)))
            .unwrap_or(cands[0]);
        placed.push((tx, ty - 8.0, tx + lw, ty + 2.5));
        svg.text(tx, ty, "start", 10.0, true, &label);
    }

    // Right: skill bars, 0 to 100%.
    svg.text(
        bx - label_w - 8.0,
        top - 10.0,
        "start",
        12.0,
        true,
        "Selection skill (years beating all rules)",
    );
    let bsx = |v: f64| bx + v.clamp(0.0, 1.0) * bw;
    for k in 0..=4 {
        let v = k as f64 * 0.25;
        svg.grid(bsx(v), top, bsx(v), top + bh * bars.len() as f64);
        svg.text(
            bsx(v),
            top + bh * bars.len() as f64 + 14.0,
            "middle",
            10.0,
            false,
            &pct0(v),
        );
    }
    for (k, row) in bars.iter().enumerate() {
        let y = top + bh * k as f64;
        let s = row.skill.unwrap_or(0.0);
        svg.text(bx - 6.0, y + bh * 0.7, "end", 10.0, false, &row.method);
        svg.rect(
            bx,
            y + bh * 0.15,
            bsx(s) - bx,
            bh * 0.7,
            color(&row.method, &row.kind),
        );
        svg.text(bsx(s) + 4.0, y + bh * 0.7, "start", 10.0, false, &pct0(s));
    }
    let base = top + bh * bars.len() as f64;
    svg.line(bsx(0.5), top - 2.0, bsx(0.5), base, TEXT, 1.2, "5 3");
    svg.line(bx, top, bx, base, TEXT, 1.0, "");
    svg.text(
        bx + bw / 2.0,
        base + 30.0,
        "middle",
        11.0,
        false,
        "share of held path-years",
    );

    for (i, k) in keys.iter().enumerate() {
        let (col, row) = (i / per_col, i % per_col);
        svg.text(
            left + col as f64 * key_col,
            key_top + 14.0 * row as f64,
            "start",
            10.0,
            false,
            k,
        );
    }
    let notes_top = key_top + 14.0 * per_col as f64 + 10.0;
    for (i, n) in notes.iter().enumerate() {
        svg.text(left, notes_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --walk-forward). SYNTHETIC: generated prices, not market data."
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
        // Six points with keys (the per-path row is not drawn), five skill bars (all-rules has
        // none).
        assert_eq!(a.matches("<circle").count(), 6 + 4);
        assert_eq!(a.matches("<rect").count(), 5);
        for k in [" 1 wf-sharpe-top-5", " 3 hold-spy", " 6 all-rules"] {
            assert!(a.contains(k), "{k}");
        }
    }

    #[test]
    fn missing_columns_or_rows_are_errors() {
        assert!(walkforward_chart("scope,method\nall,x\n", "f").is_err());
        let header = CSV_COLUMNS.join(",") + "\n";
        assert!(walkforward_chart(&header, "f").is_err());
    }
}
