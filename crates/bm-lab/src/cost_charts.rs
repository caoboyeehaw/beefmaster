//! The chart of `bm-lab generate --costs` (`docs/lab/report/costs.svg`), drawn from
//! `costs.csv` alone so the research report can draw it from the file too.
//!
//! Two panels, both on the screening paths (out-of-sample halves, mean Sharpe): Sharpe against
//! the added cost per side for the top five survivors, the best survivor blend, the best
//! allocator template and buy-and-hold SPY (on time); and the median Sharpe each group loses
//! when every trade fills one or two days late (no added cost). Hand-written SVG in the style
//! of `report_charts`: transparent background, mid-tone colors, a title, axis labels, a legend,
//! the SYNTHETIC label and a source footer. Deterministic: the same CSV gives byte-identical
//! SVG.

use std::collections::BTreeMap;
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
    fn polyline(&mut self, pts: &[(f64, f64)], color: &str, width: f64, dash: &str, op: f64) {
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        let d = if dash.is_empty() {
            String::new()
        } else {
            format!(r#" stroke-dasharray="{dash}""#)
        };
        let _ = writeln!(
            self.s,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="{width}" stroke-opacity="{op}"{d}/>"#,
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
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: &str) {
        let _ = writeln!(
            self.s,
            r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{color}"/>"#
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
    /// Frame, y grid and labels; x ticks only when `xt` is given.
    fn axes(&self, svg: &mut Svg, title: &str, xl: &str, yl: &str, xt: Option<&[f64]>) {
        svg.text(self.x, self.y - 10.0, "start", 12.0, true, title);
        let (b, r) = (self.y + self.h, self.x + self.w);
        for v in xt.unwrap_or(&[]) {
            svg.grid(self.sx(*v), self.y, self.sx(*v), b);
            svg.text(self.sx(*v), b + 14.0, "middle", 10.0, false, &num2(*v));
        }
        for v in ticks(self.y0, self.y1, 5.0) {
            svg.grid(self.x, self.sy(v), r, self.sy(v));
            svg.text(self.x - 5.0, self.sy(v) + 3.5, "end", 10.0, false, &num2(v));
        }
        svg.line(self.x, self.y, self.x, b, TEXT, 1.0, "");
        svg.line(self.x, b, r, b, TEXT, 1.0, "");
        svg.text(self.x + self.w / 2.0, b + 30.0, "middle", 11.0, false, xl);
        svg.text_up(self.x - 42.0, self.y + self.h / 2.0, 11.0, yl);
    }
}

/// One row of the screening set: kind, and (added bps, delay) -> (Sharpe, change vs on time).
struct Row {
    kind: String,
    cells: BTreeMap<(i64, i64), (f64, f64)>,
}

impl Row {
    fn sharpe(&self, a: i64, d: i64) -> Option<f64> {
        self.cells
            .get(&(a, d))
            .map(|c| c.0)
            .filter(|x| x.is_finite())
    }
    fn loss(&self, d: i64) -> Option<f64> {
        self.cells
            .get(&(0, d))
            .map(|c| -c.1)
            .filter(|x| x.is_finite())
    }
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    v.retain(|x| x.is_finite());
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

/// The cost chart from the text of `costs.csv`; `source` names it in the footer.
pub fn costs_chart(csv: &str, source: &str) -> Result<String, String> {
    let t = Table::parse(csv);
    for c in [
        "set",
        "row",
        "kind",
        "added_bps",
        "delay_days",
        "sharpe",
        "sharpe_vs_on_time",
    ] {
        if t.col(c).is_none() {
            return Err(format!("{source}: no `{c}` column"));
        }
    }
    // Rows of the screening set, in file order.
    let mut order: Vec<String> = Vec::new();
    let mut rows: BTreeMap<String, Row> = BTreeMap::new();
    for r in t.rows.iter().filter(|r| t.get(r, "set") == "screen") {
        let id = t.get(r, "row").to_string();
        let (Some(a), Some(d)) = (t.num(r, "added_bps"), t.num(r, "delay_days")) else {
            continue;
        };
        let e = rows.entry(id.clone()).or_insert_with(|| {
            order.push(id.clone());
            Row {
                kind: t.get(r, "kind").to_string(),
                cells: BTreeMap::new(),
            }
        });
        e.cells.insert(
            (a.round() as i64, d.round() as i64),
            (
                t.num(r, "sharpe").unwrap_or(f64::NAN),
                t.num(r, "sharpe_vs_on_time").unwrap_or(f64::NAN),
            ),
        );
    }
    let costs: Vec<i64> = {
        let mut v: Vec<i64> = rows
            .values()
            .flat_map(|r| r.cells.keys().map(|k| k.0))
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let delays: Vec<i64> = {
        let mut v: Vec<i64> = rows
            .values()
            .flat_map(|r| r.cells.keys().map(|k| k.1))
            .filter(|d| *d > 0)
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let ranked = |kind: &str| -> Vec<&String> {
        let mut v: Vec<&String> = order
            .iter()
            .filter(|id| rows[*id].kind == kind && rows[*id].sharpe(0, 0).is_some())
            .collect();
        v.sort_by(|a, b| {
            let (x, y) = (rows[*a].sharpe(0, 0), rows[*b].sharpe(0, 0));
            y.unwrap_or(f64::NAN).total_cmp(&x.unwrap_or(f64::NAN))
        });
        v
    };
    let surv = ranked("survivor");
    let spy = order.iter().find(|id| *id == "hold-spy");
    if surv.is_empty() || spy.is_none() || costs.len() < 2 {
        return Err(format!(
            "{source}: needs survivors, hold-spy and two costs on the screening set"
        ));
    }
    // Lines: (id, color, dash, width).
    let mut lines: Vec<(&String, &str, &str, f64)> = Vec::new();
    for id in surv.iter().take(5) {
        lines.push((id, BLUE, "", 1.5));
    }
    if let Some(b) = ranked("blend").first() {
        lines.push((b, AQUA, "", 2.0));
    }
    if let Some(b) = ranked("template").first() {
        lines.push((b, ORANGE, "", 2.0));
    }
    if let Some(s) = spy {
        lines.push((s, TEXT, "5 3", 2.0));
    }
    // Groups for the delay panel.
    let refs: Vec<&String> = order
        .iter()
        .filter(|id| rows[*id].kind == "reference")
        .collect();
    let groups: Vec<(&str, Vec<&String>)> = vec![
        ("SPY, QQQ", refs),
        ("top 5 surv.", surv.iter().copied().take(5).collect()),
        ("all surv.", surv.clone()),
        ("blends", ranked("blend")),
        ("templates", ranked("template")),
    ];
    let losses: Vec<Vec<Option<f64>>> = groups
        .iter()
        .map(|(_, ids)| {
            delays
                .iter()
                .map(|d| median(ids.iter().filter_map(|id| rows[*id].loss(*d)).collect()))
                .collect()
        })
        .collect();

    let (pw, ph, top, left) = (400.0, 300.0, 120.0, 74.0);
    let xs: Vec<f64> = costs.iter().map(|c| *c as f64).collect();
    let ys: Vec<f64> = lines
        .iter()
        .flat_map(|(id, ..)| costs.iter().filter_map(|c| rows[*id].sharpe(*c, 0)))
        .collect();
    let (y0, y1) = span(&ys, 0.05);
    let p1 = Plot {
        x: left,
        y: top,
        w: pw,
        h: ph,
        x0: xs[0],
        x1: xs[xs.len() - 1],
        y0,
        y1,
    };
    let mut lv: Vec<f64> = losses.iter().flatten().flatten().copied().collect();
    lv.push(0.0);
    let (b0, b1) = span(&lv, 0.02);
    let p2 = Plot {
        x: left + pw + 120.0,
        y: top,
        w: pw,
        h: ph,
        x0: 0.0,
        x1: groups.len() as f64,
        y0: b0.min(0.0),
        y1: b1,
    };

    // Keys under the left panel: number, row, Sharpe at the first and last cost.
    let last = *costs.last().unwrap_or(&0);
    let keys: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, (id, ..))| {
            let r = &rows[*id];
            format!(
                "{} {} ({}): {} at +0, {} at +{last}",
                i + 1,
                id,
                r.kind,
                r.sharpe(0, 0).map_or("-".into(), num2),
                r.sharpe(last, 0).map_or("-".into(), num2)
            )
        })
        .collect();
    let notes = [
        "Right: median Sharpe lost (on time minus late)".to_string(),
        "when every trade fills 1 or 2 days late, +0 bps.".to_string(),
        "Rules that trade options have no delayed number.".to_string(),
        "Both panels: the 120 screening paths, OOS halves.".to_string(),
    ];
    let key_top = top + ph + 62.0;
    let w = (p2.x + pw + 40.0).max(left + keys.iter().map(|k| text_w(k, 10.0)).fold(0.0, f64::max));
    let hgt = key_top + keys.len().max(notes.len()) as f64 * 14.0 + 34.0;
    let title = "Trading costs and execution delay: Sharpe vs added cost, Sharpe lost to delay";
    let sub2 = "Left: mean out-of-sample Sharpe vs cost added per side (on top of 2 bps slippage), on time. Right: Sharpe lost to late fills.";
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, sub2]);
    let one = delays.first().map_or("right: 1 day late".to_string(), |d| {
        format!("right: {d} day late")
    });
    let two = delays.get(1).map_or("right: 2 days late".to_string(), |d| {
        format!("right: {d} days late")
    });
    svg.legend(
        16.0,
        82.0,
        &[
            (BLUE, false, "top 5 survivors"),
            (AQUA, false, "best blend"),
            (ORANGE, false, "best template"),
            (TEXT, true, "hold SPY"),
            (BLUE, false, &one),
            (ORANGE, false, &two),
        ],
    );

    p1.axes(
        &mut svg,
        "Sharpe vs added cost (bps per side)",
        "added cost, bps per side",
        "mean OOS Sharpe",
        Some(&xs),
    );
    let mut ends: Vec<f64> = Vec::new();
    for (i, (id, color, dash, width)) in lines.iter().enumerate() {
        let pts: Vec<(f64, f64)> = costs
            .iter()
            .filter_map(|c| {
                rows[*id]
                    .sharpe(*c, 0)
                    .map(|s| (p1.sx(*c as f64), p1.sy(s)))
            })
            .collect();
        if pts.is_empty() {
            continue;
        }
        let op = if *color == BLUE { 0.8 } else { 1.0 };
        svg.polyline(&pts, color, *width, dash, op);
        for (x, y) in &pts {
            svg.dot(*x, *y, 2.5, color);
        }
        // Number at the right end, nudged clear of earlier numbers.
        let (x, mut y) = pts[pts.len() - 1];
        while ends.iter().any(|e| (e - y).abs() < 10.0) {
            y += 10.0;
        }
        ends.push(y);
        svg.text(x + 6.0, y + 3.5, "start", 10.0, true, &format!("{}", i + 1));
    }

    p2.axes(
        &mut svg,
        "Sharpe lost to late execution",
        "group (median of its rows)",
        "Sharpe lost (on time - late)",
        None,
    );
    let zero = p2.sy(0.0);
    svg.line(p2.x, zero, p2.x + pw, zero, TEXT, 1.0, "");
    let slot = pw / groups.len() as f64;
    let colors = [BLUE, ORANGE];
    let bw = (slot * 0.7) / delays.len().max(1) as f64;
    for (g, (name, _)) in groups.iter().enumerate() {
        let gx = p2.x + slot * g as f64 + slot * 0.15;
        for (k, v) in losses[g].iter().enumerate() {
            let Some(v) = v else { continue };
            let (ya, yb) = (p2.sy(v.max(0.0)), p2.sy(v.min(0.0)));
            let x = gx + bw * k as f64;
            svg.rect(x, ya, bw - 2.0, (yb - ya).max(0.5), colors[k % 2]);
            let ty = if *v >= 0.0 { ya - 3.0 } else { yb + 11.0 };
            svg.text(x + (bw - 2.0) / 2.0, ty, "middle", 9.0, false, &num2(*v));
        }
        svg.text(
            p2.x + slot * (g as f64 + 0.5),
            p2.y + ph + 14.0,
            "middle",
            10.0,
            false,
            name,
        );
    }

    for (i, k) in keys.iter().enumerate() {
        svg.text(left, key_top + 14.0 * i as f64, "start", 10.0, false, k);
    }
    for (i, n) in notes.iter().enumerate() {
        svg.text(p2.x, key_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&format!(
        "Source: {source} (bm-lab generate --costs). SYNTHETIC: generated prices, not market data."
    )))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::generated_costs::CSV_COLUMNS;

    /// A small costs.csv fixture (also for the report tests).
    pub(crate) fn csv() -> String {
        let mut s = String::from("# SYNTHETIC test\n");
        s.push_str(&CSV_COLUMNS.join(","));
        s.push('\n');
        let col = |name: &str| CSV_COLUMNS.iter().position(|c| *c == name).unwrap();
        // (row, kind, Sharpe at +0, drop per 10 bps, loss 1d, loss 2d)
        let rows = [
            ("hold-spy", "reference", 0.41, 0.0, 0.0, 0.0),
            ("hold-qqq", "reference", 0.43, 0.0, 0.0, 0.01),
            ("gen_0346", "survivor", 0.61, 0.05, 0.04, 0.07),
            ("gen_2371", "survivor", 0.60, 0.03, 0.02, 0.05),
            ("gen_2240", "survivor", 0.58, 0.04, 0.03, 0.06),
            ("gen_0028", "survivor", 0.55, 0.06, 0.05, 0.09),
            ("gen_2261", "survivor", 0.54, 0.02, 0.01, 0.02),
            ("gen_0071", "survivor", 0.50, 0.08, 0.06, 0.10),
            ("gen-top-5", "blend", 0.62, 0.03, 0.03, 0.05),
            ("crash-aware-capped", "template", 0.45, 0.01, -0.01, 0.01),
        ];
        for (id, kind, s0, drop, l1, l2) in rows {
            for (d, loss) in [(0, 0.0), (1, l1), (2, l2)] {
                for a in [0.0, 5.0, 10.0, 25.0, 50.0] {
                    let mut v = vec![String::new(); CSV_COLUMNS.len()];
                    let sh: f64 = s0 - drop * a / 10.0 - loss;
                    for (c, x) in [
                        ("data", "SYNTHETIC".to_string()),
                        ("set", "screen".to_string()),
                        ("row", id.to_string()),
                        ("kind", kind.to_string()),
                        ("added_bps", format!("{a}")),
                        ("delay_days", format!("{d}")),
                        ("sharpe", format!("{sh:.4}")),
                        ("sharpe_vs_on_time", format!("{:.4}", -loss)),
                    ] {
                        v[col(c)] = x;
                    }
                    s.push_str(&v.join(","));
                    s.push('\n');
                    // A chained copy the chart must ignore.
                    v[col("set")] = "chained".into();
                    v[col("sharpe")] = "9.0".into();
                    s.push_str(&v.join(","));
                    s.push('\n');
                }
            }
        }
        s
    }

    #[test]
    fn chart_is_well_formed_labelled_and_deterministic() {
        let text = csv();
        let a = costs_chart(&text, "docs/lab/generated/costs.csv").unwrap();
        assert_eq!(
            a,
            costs_chart(&text, "docs/lab/generated/costs.csv").unwrap()
        );
        assert!(a.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
        assert!(a.ends_with("</svg>\n"));
        assert_eq!(a.matches("<svg").count(), 1);
        assert_eq!(a.matches("<text").count(), a.matches("</text>").count());
        assert!(a.contains("SYNTHETIC scenarios, not market data"));
        assert!(a.contains("Source: docs/lab/generated/costs.csv (bm-lab generate --costs)"));
        assert!(!a.contains("NaN") && !a.contains("inf"));
        for l in a.lines().filter(|l| l.starts_with("<text")) {
            assert_eq!(l.matches('<').count(), 2, "{l}");
        }
        // Keys: the top five survivors in Sharpe order, then the best blend, template, SPY.
        for k in [
            "1 gen_0346 (survivor): 0.61 at +0, 0.36 at +50",
            "2 gen_2371",
            "5 gen_2261",
            "6 gen-top-5 (blend)",
            "7 crash-aware-capped (template)",
            "8 hold-spy (reference)",
        ] {
            assert!(a.contains(k), "{k}");
        }
        assert!(
            !a.contains("gen_0071"),
            "only the top five survivors are drawn"
        );
        // The chained copy (Sharpe 9) is not drawn.
        assert!(!a.contains(">9<"));
        // Eight lines on the left, two bars per group on the right (5 groups).
        assert_eq!(a.matches("<polyline").count(), 8);
        assert_eq!(a.matches("<rect").count(), 10);
        for g in [
            "SPY, QQQ",
            "top 5 surv.",
            "all surv.",
            "blends",
            "templates",
        ] {
            assert!(a.contains(&format!(">{g}<")), "{g}");
        }
    }

    #[test]
    fn missing_columns_or_rows_are_errors() {
        assert!(costs_chart("set,row\nscreen,x\n", "f").is_err());
        let header = CSV_COLUMNS.join(",") + "\n";
        assert!(costs_chart(&header, "f").is_err());
    }
}
