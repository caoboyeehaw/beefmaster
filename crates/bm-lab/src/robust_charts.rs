//! The chart of `bm-lab generate --robust` (`docs/lab/report/robust.svg`), drawn from
//! `robust.csv` alone so the research report can draw it from the file too.
//!
//! Two panels: each survivor's own out-of-sample Sharpe against its median neighbour's, with
//! the 75%-kept line (the stability test); and, on the 20-year chained-regime paths, every
//! row's CAGR 10th percentile against its worst drawdown (survivors, blends, templates, SPY,
//! QQQ). Hand-written SVG in the style of `report_charts`: transparent background, mid-tone
//! colors, a title, axis labels, a legend, the SYNTHETIC label and a source footer.
//! Deterministic: the same CSV gives byte-identical SVG.

use std::fmt::Write as _;

use crate::generated_robust::KEEP;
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
    fn dot(&mut self, x: f64, y: f64, r: f64, color: &str, opacity: f64) {
        let op = if opacity < 1.0 {
            format!(r#" fill-opacity="{opacity}""#)
        } else {
            String::new()
        };
        let _ = writeln!(
            self.s,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{r}" fill="{color}"{op}/>"#
        );
    }
    /// A row of legend keys (dots, or a dashed line for `dash`) starting at (x, y).
    fn legend(&mut self, mut x: f64, y: f64, items: &[(&str, bool, &str)]) {
        for (color, dash, label) in items {
            if *dash {
                self.line(x, y - 4.0, x + 16.0, y - 4.0, color, 1.5, "5 3");
            } else {
                self.dot(x + 8.0, y - 4.0, 4.0, color, 1.0);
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

fn pct0(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

/// A scatter panel: its frame in pixels and its data range.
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

impl Plot {
    fn sx(&self, v: f64) -> f64 {
        self.x + (v - self.x0) / (self.x1 - self.x0) * self.w
    }
    fn sy(&self, v: f64) -> f64 {
        self.y + self.h - (v - self.y0) / (self.y1 - self.y0) * self.h
    }
    fn inside(&self, x: f64, y: f64) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    #[allow(clippy::too_many_arguments)]
    fn axes(
        &self,
        svg: &mut Svg,
        title: &str,
        xl: &str,
        yl: &str,
        xt: fn(f64) -> String,
        yt: fn(f64) -> String,
    ) {
        svg.text(self.x, self.y - 10.0, "start", 12.0, true, title);
        let (b, r) = (self.y + self.h, self.x + self.w);
        for v in ticks(self.x0, self.x1, 5.0) {
            svg.grid(self.sx(v), self.y, self.sx(v), b);
            svg.text(self.sx(v), b + 14.0, "middle", 10.0, false, &xt(v));
        }
        for v in ticks(self.y0, self.y1, 5.0) {
            svg.grid(self.x, self.sy(v), r, self.sy(v));
            svg.text(self.x - 5.0, self.sy(v) + 3.5, "end", 10.0, false, &yt(v));
        }
        svg.line(self.x, self.y, self.x, b, TEXT, 1.0, "");
        svg.line(self.x, b, r, b, TEXT, 1.0, "");
        svg.text(self.x + self.w / 2.0, b + 30.0, "middle", 11.0, false, xl);
        svg.text_up(self.x - 42.0, self.y + self.h / 2.0, 11.0, yl);
    }
    /// The line y = k x across the panel, clipped to it, labelled at its right end.
    fn ray(&self, svg: &mut Svg, k: f64, color: &str, dash: &str, label: &str) {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for x in [self.x0, self.x1] {
            pts.push((x, k * x));
        }
        for y in [self.y0, self.y1] {
            pts.push((y / k, y));
        }
        let mut inside: Vec<(f64, f64)> = pts
            .into_iter()
            .filter(|(x, y)| {
                *x >= self.x0 - 1e-12
                    && *x <= self.x1 + 1e-12
                    && *y >= self.y0 - 1e-12
                    && *y <= self.y1 + 1e-12
            })
            .collect();
        inside.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let (Some(a), Some(b)) = (inside.first().copied(), inside.last().copied()) {
            svg.line(
                self.sx(a.0),
                self.sy(a.1),
                self.sx(b.0),
                self.sy(b.1),
                color,
                1.2,
                dash,
            );
            svg.text(
                self.sx(b.0) - 3.0,
                self.sy(b.1) + 12.0,
                "end",
                10.0,
                false,
                label,
            );
        }
    }
}

fn kind_color(kind: &str) -> &'static str {
    match kind {
        "survivor" => BLUE,
        "template" => ORANGE,
        "blend" => AQUA,
        _ => TEXT,
    }
}

/// The robustness chart from the text of `robust.csv`; `source` names it in the footer.
pub fn robust_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "part",
        "row",
        "kind",
        "own_oos_sharpe",
        "median_neighbour_sharpe",
        "stable",
        "cagr_p10",
        "worst_dd",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    // (own, median neighbour, stable)
    let surv: Vec<(f64, f64, bool)> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "survivor")
        .filter_map(|r| {
            Some((
                t.num(r, "own_oos_sharpe")?,
                t.num(r, "median_neighbour_sharpe")?,
                t.flag(r, "stable"),
            ))
        })
        .collect();
    // (row, kind, worst DD as a negative number, CAGR p10)
    let chained: Vec<(String, String, f64, f64)> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "part") == "chained")
        .filter_map(|r| {
            Some((
                t.get(r, "row").to_string(),
                t.get(r, "kind").to_string(),
                -t.num(r, "worst_dd")?,
                t.num(r, "cagr_p10")?,
            ))
        })
        .collect();
    if surv.is_empty() || chained.is_empty() {
        return Err(format!("{source}: no survivor or chained rows"));
    }
    let n_stable = surv.iter().filter(|s| s.2).count();
    let (pw, ph, top, left) = (400.0, 300.0, 120.0, 74.0);

    let mut xs: Vec<f64> = surv.iter().map(|s| s.0).collect();
    xs.push(0.0);
    let mut ys: Vec<f64> = surv.iter().map(|s| s.1).collect();
    ys.push(0.0);
    let ((x0, x1), (y0, y1)) = (span(&xs, 0.05), span(&ys, 0.05));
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
    let mut xs2: Vec<f64> = chained.iter().map(|c| c.2).collect();
    xs2.push(0.0);
    let ys2: Vec<f64> = chained.iter().map(|c| c.3).collect();
    let ((a0, a1), (b0, b1)) = (span(&xs2, 0.02), span(&ys2, 0.01));
    let p2 = Plot {
        x: left + pw + 120.0,
        y: top,
        w: pw,
        h: ph,
        x0: a0,
        x1: a1,
        y0: b0,
        y1: b1,
    };

    // Named points on the right: SPY, QQQ and the best (CAGR p10) of each kind.
    let mut named: Vec<usize> = Vec::new();
    for id in ["hold-spy", "hold-qqq"] {
        if let Some(k) = chained.iter().position(|c| c.0 == id) {
            named.push(k);
        }
    }
    for kind in ["survivor", "blend", "template"] {
        let best = (0..chained.len())
            .filter(|k| chained[*k].1 == kind)
            .max_by(|a, b| chained[*a].3.total_cmp(&chained[*b].3).then(b.cmp(a)));
        if let Some(k) = best {
            named.push(k);
        }
    }
    let keys: Vec<String> = named
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            let c = &chained[k];
            format!(
                "{} {} ({}): CAGR p10 {}, worst DD {}",
                i + 1,
                c.0,
                c.1,
                format_args!("{:+.1}%", c.3 * 100.0),
                pct0(c.2)
            )
        })
        .collect();
    let key_top = top + ph + 62.0;
    let notes = [
        format!(
            "Left: {} survivors, {n_stable} stable (blue): median neighbour",
            surv.len()
        ),
        format!(
            "keeps >= {:.0}% of own OOS Sharpe, no neighbour blows up.",
            KEEP * 100.0
        ),
        "Same 120 paths the survivors were picked on.".to_string(),
        "Right: 20-year chained regimes, fresh seeds; worst DD".to_string(),
        "= deepest drawdown of any path.".to_string(),
    ];
    let w = keys
        .iter()
        .map(|k| p2.x + text_w(k, 10.0) + 24.0)
        .fold(p2.x + pw + 40.0, f64::max);
    let hgt = key_top + keys.len().max(notes.len()) as f64 * 14.0 + 34.0;
    let title = format!(
        "Survivor robustness: {n_stable} of {} stable; chained 20-year paths",
        surv.len()
    );
    let sub2 = "Left: own out-of-sample Sharpe vs the median one-parameter neighbour. Right: CAGR 10th percentile vs worst drawdown on chained-regime paths.";
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, sub2]);
    svg.legend(
        16.0,
        82.0,
        &[
            (BLUE, false, "stable / survivors"),
            (ORANGE, false, "not stable / templates"),
            (AQUA, false, "survivor blends"),
            (TEXT, false, "SPY, QQQ"),
            (TEXT, true, "75% kept (left), SPY (right)"),
        ],
    );

    p1.axes(
        &mut svg,
        "Parameter neighbourhood (OOS Sharpe)",
        "own out-of-sample Sharpe",
        "median neighbour OOS Sharpe",
        num2,
        num2,
    );
    p1.ray(&mut svg, 1.0, TEXT, "1 3", "100%");
    p1.ray(&mut svg, KEEP, TEXT, "5 3", "75% kept");
    for (x, y, st) in &surv {
        if p1.inside(*x, *y) {
            let c = if *st { BLUE } else { ORANGE };
            svg.dot(p1.sx(*x), p1.sy(*y), 3.5, c, 0.85);
        }
    }

    p2.axes(
        &mut svg,
        "Chained regimes: CAGR p10 vs worst DD",
        "worst drawdown of any path",
        "CAGR, 10th percentile of paths",
        pct0,
        pct0,
    );
    if let Some(spy) = chained.iter().find(|c| c.0 == "hold-spy") {
        let y = p2.sy(spy.3);
        svg.line(p2.x, y, p2.x + pw, y, TEXT, 1.2, "5 3");
        svg.text(p2.x + pw - 3.0, y - 4.0, "end", 10.0, false, "SPY p10");
    }
    for (k, c) in chained.iter().enumerate() {
        if !named.contains(&k) {
            svg.dot(p2.sx(c.2), p2.sy(c.3), 3.0, kind_color(&c.1), 0.6);
        }
    }
    // Numbered named points, each number placed clear of the earlier ones.
    let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (i, &k) in named.iter().enumerate() {
        let c = &chained[k];
        let (x, y) = (p2.sx(c.2), p2.sy(c.3));
        svg.dot(x, y, 4.5, kind_color(&c.1), 1.0);
        let label = format!("{}", i + 1);
        let lw = text_w(&label, 10.0);
        let cands = [
            (x + 7.0, y + 3.5),
            (x - 7.0 - lw, y + 3.5),
            (x - lw / 2.0, y - 8.0),
            (x - lw / 2.0, y + 15.0),
            (x + 7.0, y - 7.0),
            (x - 7.0 - lw, y + 13.0),
        ];
        let free = |bx: &(f64, f64, f64, f64)| {
            !placed.iter().any(|q| {
                bx.0 < q.2 + 2.0 && q.0 < bx.2 + 2.0 && bx.1 < q.3 + 2.0 && q.1 < bx.3 + 2.0
            })
        };
        let (tx, ty) = cands
            .iter()
            .copied()
            .find(|(cx, cy)| free(&(*cx, cy - 8.0, cx + lw, cy + 2.5)))
            .unwrap_or(cands[0]);
        placed.push((tx, ty - 8.0, tx + lw, ty + 2.5));
        svg.text(tx, ty, "start", 10.0, true, &label);
    }
    for (i, k) in keys.iter().enumerate() {
        svg.text(p2.x, key_top + 14.0 * i as f64, "start", 10.0, false, k);
    }
    for (i, n) in notes.iter().enumerate() {
        svg.text(left, key_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --robust). SYNTHETIC: generated prices, not market data."
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_robust::CSV_COLUMNS;

    /// A small robust.csv fixture (also used by the report tests).
    pub(crate) fn csv() -> String {
        let mut s = String::from("# SYNTHETIC test\n");
        s.push_str(&CSV_COLUMNS.join(","));
        s.push('\n');
        let col = |name: &str| CSV_COLUMNS.iter().position(|c| *c == name).unwrap();
        let mut row = |cells: &[(&str, &str)]| {
            let mut v = vec![String::new(); CSV_COLUMNS.len()];
            for (c, x) in cells {
                v[col(c)] = x.to_string();
            }
            s.push_str(&v.join(","));
            s.push('\n');
        };
        for (id, own, med, st) in [
            ("gen_0001", "0.61", "0.55", "true"),
            ("gen_0002", "0.58", "0.30", "false"),
            ("gen_0003", "0.50", "0.45", "true"),
        ] {
            row(&[
                ("part", "survivor"),
                ("row", id),
                ("kind", "survivor"),
                ("own_oos_sharpe", own),
                ("median_neighbour_sharpe", med),
                ("stable", st),
            ]);
            row(&[
                ("part", "neighbour"),
                ("row", id),
                ("kind", "neighbour"),
                ("oos_sharpe", med),
            ]);
        }
        for (id, kind, p10, dd) in [
            ("hold-spy", "reference", "0.02", "0.62"),
            ("hold-qqq", "reference", "0.03", "0.70"),
            ("gen_0001", "survivor", "0.04", "0.22"),
            ("gen-top-5", "blend", "0.045", "0.18"),
            ("crash-aware-capped", "template", "0.01", "0.35"),
        ] {
            row(&[
                ("part", "chained"),
                ("row", id),
                ("kind", kind),
                ("cagr_p10", p10),
                ("worst_dd", dd),
            ]);
        }
        s
    }

    #[test]
    fn chart_is_well_formed_labelled_and_deterministic() {
        let text = csv();
        let a = robust_chart(&text, "docs/lab/generated/robust.csv").unwrap();
        assert_eq!(
            a,
            robust_chart(&text, "docs/lab/generated/robust.csv").unwrap()
        );
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<svg").count(), 1);
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains("Source: docs/lab/generated/robust.csv (bm-lab generate --robust)"));
        assert!(a.contains("2 of 3 stable"));
        assert!(a.contains("75% kept"));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        // Every element closes: no stray `<` inside text.
        for l in a.lines().filter(|l| l.starts_with("<text")) {
            assert_eq!(l.matches('<').count(), 2, "{l}");
        }
        // Both panels: numbered keys for SPY, QQQ and the best of each kind.
        for k in [
            "1 hold-spy",
            "2 hold-qqq",
            "3 gen_0001",
            "4 gen-top-5",
            "5 crash-aware-capped",
        ] {
            assert!(a.contains(k), "{k}");
        }
    }

    #[test]
    fn missing_columns_or_rows_are_errors() {
        assert!(robust_chart("part,row\nsurvivor,x\n", "f").is_err());
        let header = CSV_COLUMNS.join(",") + "\n";
        assert!(robust_chart(&header, "f").is_err());
    }
}
