//! Charts for `bm-lab report`: hand-written SVG (no dependencies) drawn from the same lab files
//! the report reads, so a research-report issue carries its evidence as pictures.
//!
//! Read-only and deterministic: the same files give byte-identical SVG. Every chart has a
//! title, axis labels, a legend, the source file(s) in a footer line, and the caveat label
//! where the data is synthetic. Backgrounds are transparent and the series colors mid-tone, so
//! a chart reads on GitHub's light and dark themes alike; text and axes are a mid gray.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use crate::proof::{civil, day_of, days_from_civil, parse_ymd, period_stats};
use crate::research_report::{
    Input, Table, GENERATED, GENERATED_BLENDS, HOLDOUT, HOLDOUT_YEARS, LEAVEOUT, STRESS_BLENDS,
    STRESS_GUARD, UNSEEN,
};
use crate::study::{DEV_LAST, HOLD_FIRST};

/// Text, axes and the reference (SPY) series.
pub const TEXT: &str = "#8b949e";
pub const BLUE: &str = "#338ced";
pub const ORANGE: &str = "#e76624";
pub const AQUA: &str = "#00a888";

/// The label on every chart drawn from real market data.
pub const REAL: &str = "real data, walk-forward folds";
/// The label on every chart drawn from generated prices.
pub const SYNTH: &str = "SYNTHETIC scenarios, not market data";

pub const EQUITY_CSV: &str = "zoo/equity.csv";
pub const HISTORY_DIR: &str = "zoo/history";
/// Hand-maintained research history, one row per round, next to the charts it feeds.
pub const PROGRESS_CSV: &str = "report/progress.csv";

/// One chart: its file name, a caption for the report, and the SVG or why it was not drawn.
pub struct Chart {
    pub file: &'static str,
    pub caption: String,
    pub svg: Result<String, String>,
}

/// Draws every chart from the files under `lab`. A chart whose data is missing comes back
/// with the reason instead of the SVG.
pub fn draw(lab: &Path) -> Vec<Chart> {
    let eq = Input::load(lab, EQUITY_CSV);
    let hy = Input::load(lab, HOLDOUT_YEARS);
    let spy = spy_holdout(&hy, &eq);
    let hold = match &spy {
        Ok(s) => format!("{HOLD_FIRST}-{}", s.last_year),
        Err(_) => format!("{HOLD_FIRST} on"),
    };
    let unseen = UNSEEN
        .iter()
        .map(|p| Input::load(lab, p))
        .find(|i| i.table.is_some());
    vec![
        Chart {
            file: "progress.svg",
            caption: "Research progress per round: catalog size, strategy rows tested, allocator templates (hand-maintained)".into(),
            svg: progress(&Input::load(lab, PROGRESS_CSV)),
        },
        Chart {
            file: "equity.svg",
            caption: format!("Blend methods vs SPY, growth of $1, log scale ({REAL})"),
            svg: equity(lab, &eq),
        },
        Chart {
            file: "holdout.svg",
            caption: format!(
                "{hold} holdout: CAGR and Sharpe per published method vs SPY ({REAL})"
            ),
            svg: holdout(&Input::load(lab, HOLDOUT), &hy, &spy),
        },
        Chart {
            file: "leaveout.svg",
            caption: format!(
                "Leave-out: the {DEV_LAST} return choice's holdout CAGR without its best names vs SPY ({REAL})"
            ),
            svg: leaveout(&Input::load(lab, LEAVEOUT), &hy, &spy),
        },
        Chart {
            file: "stress_templates.svg",
            caption: format!(
                "Allocator templates: worst-scenario median drawdown and blow-ups ({SYNTH})"
            ),
            svg: templates(&Input::load(lab, STRESS_BLENDS)),
        },
        Chart {
            file: "guard.svg",
            caption: format!("Crash guard 0-4: blow-ups and steady-bull return cost ({SYNTH})"),
            svg: guard(&Input::load(lab, STRESS_GUARD)),
        },
        Chart {
            file: "unseen.svg",
            caption: format!(
                "S99-S105: worst drawdown in-sample vs fresh seeds vs unseen shapes ({SYNTH})"
            ),
            svg: match &unseen {
                Some(u) => unseen_chart(u),
                None => Err(format!(
                    "`unseen.csv`: not present (optional; looked in {})",
                    UNSEEN.join(", ")
                )),
            },
        },
        Chart {
            file: "generated.svg",
            caption: format!(
                "Generated rules: in-sample vs out-of-sample Sharpe, and survivor blends vs SPY/QQQ ({SYNTH})"
            ),
            svg: generated_chart(
                &Input::load(lab, GENERATED),
                &Input::load(lab, GENERATED_BLENDS),
            ),
        },
        Chart {
            file: "robust.svg",
            caption: format!(
                "Survivors with nudged settings, and 20-year chained-regime paths vs SPY, QQQ and templates ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_ROBUST);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::robust_charts::robust_chart(&csv, &format!("docs/lab/{GENERATED_ROBUST}")),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: "walkforward.svg",
            caption: format!(
                "Walk-forward picking from the past only vs holding every rule, SPY and QQQ ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_WF);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::wf_charts::walkforward_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_WF}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: "costs.svg",
            caption: format!(
                "Trading costs and late execution: Sharpe of survivors, blends and templates vs SPY ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_COSTS);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::cost_charts::costs_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_COSTS}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: "gen_holdout.svg",
            caption: format!(
                "Holdout on 12 new shapes: survivors vs 50 random rules, all rules, blends, templates and SPY ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_HOLDOUT);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::holdout_charts::holdout_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_HOLDOUT}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: crate::generated_holdout::POOLS_CHART,
            caption: format!(
                "Holdout pool size: equal-weight pools of the top k survivors vs k rules drawn at random, by shape group ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_HOLDOUT);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::holdout_charts::pools_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_HOLDOUT}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: crate::holdout_fresh::CHART,
            caption: format!(
                "Fresh sealed holdout (round 23): the three pre-registered comparisons on new seeds ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_HOLDOUT_FRESH);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::holdout_charts::fresh_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_HOLDOUT_FRESH}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
        Chart {
            file: crate::wf_fresh::CHART,
            caption: format!(
                "Walk-forward pools on fresh paths (round 25): the three pre-registered checks on new seeds ({SYNTH})"
            ),
            svg: {
                let p = lab.join(GENERATED_WF_FRESH);
                match std::fs::read_to_string(&p) {
                    Ok(csv) => crate::wf_charts::fresh_chart(
                        &csv,
                        &format!("docs/lab/{GENERATED_WF_FRESH}"),
                    ),
                    Err(_) => Err(format!("`{}`: missing, not read", p.display())),
                }
            },
        },
    ]
}

/// The fresh walk-forward file `bm-lab generate --walk-forward --fresh` writes (round 25).
pub const GENERATED_WF_FRESH: &str = "generated/walkforward_fresh.csv";

/// The fresh sealed holdout file `bm-lab generate --holdout --fresh` writes (round 23).
pub const GENERATED_HOLDOUT_FRESH: &str = "generated/holdout_fresh.csv";

/// The holdout file `bm-lab generate --holdout` writes.
pub const GENERATED_HOLDOUT: &str = "generated/holdout.csv";

/// The cost and delay file `bm-lab generate --costs` writes.
pub const GENERATED_COSTS: &str = "generated/costs.csv";

/// The walk-forward selection file `bm-lab generate --walk-forward` writes.
pub const GENERATED_WF: &str = "generated/walkforward.csv";

/// The survivor robustness file `bm-lab generate --robust` writes.
pub const GENERATED_ROBUST: &str = "generated/robust.csv";

// ---------------------------------------------------------------- SVG writer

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

enum Key {
    Box,
    Line,
    Dash,
    Dot,
}

struct Svg {
    h: f64,
    s: String,
}

impl Svg {
    /// Opens the document with a `<title>`, the visible title and up to two subtitle lines.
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
        let _ = writeln!(
            self.s,
            r#"<line x1="{x1:.1}" y1="{y1:.1}" x2="{x2:.1}" y2="{y2:.1}" stroke="{color}" stroke-width="{width}"{}/>"#,
            dash_attr(dash)
        );
    }

    /// Text rotated a quarter turn counterclockwise about (x, y), centred there (a y-axis label).
    fn text_up(&mut self, x: f64, y: f64, size: f64, t: &str) {
        let _ = writeln!(
            self.s,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="middle" font-size="{size}" transform="rotate(-90 {x:.1} {y:.1})">{}</text>"#,
            esc(t)
        );
    }

    /// A vertical (`vertical`) or horizontal line at `at` from `a` to `b` that leaves a gap
    /// wherever it would cross one of `boxes`, so it never runs through a label.
    fn gapped(&mut self, vertical: bool, at: f64, a: f64, b: f64, boxes: &[BBox], stroke: Stroke) {
        let holes: Vec<(f64, f64)> = boxes
            .iter()
            .filter_map(|bx| {
                let (lo, hi, from, to) = if vertical {
                    (bx.x0, bx.x1, bx.y0, bx.y1)
                } else {
                    (bx.y0, bx.y1, bx.x0, bx.x1)
                };
                (at > lo - GAP && at < hi + GAP).then_some((from - GAP, to + GAP))
            })
            .collect();
        for (p, q) in segments(a.min(b), a.max(b), holes) {
            let (x1, y1, x2, y2) = if vertical {
                (at, p, at, q)
            } else {
                (p, at, q, at)
            };
            match stroke {
                Stroke::Grid => self.grid(x1, y1, x2, y2),
                Stroke::Line(c, w, d) => self.line(x1, y1, x2, y2, c, w, d),
            }
        }
    }

    /// A faint grid line.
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

    /// A filled circle (a scatter point).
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

    fn poly(&mut self, pts: &[(f64, f64)], color: &str, width: f64, dash: &str) {
        let p: Vec<String> = pts.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        let _ = writeln!(
            self.s,
            r#"<polyline points="{}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linejoin="round"{}/>"#,
            p.join(" "),
            dash_attr(dash)
        );
    }

    /// A row of legend keys starting at (x, y).
    fn legend(&mut self, mut x: f64, y: f64, items: &[(&str, Key, &str)]) {
        for (color, key, label) in items {
            match key {
                Key::Box => self.rect(x, y - 9.0, 12.0, 10.0, color),
                Key::Line => self.line(x, y - 4.0, x + 16.0, y - 4.0, color, 2.0, ""),
                Key::Dash => self.line(x, y - 4.0, x + 16.0, y - 4.0, color, 2.0, "5 3"),
                Key::Dot => self.dot(x + 8.0, y - 4.0, 4.0, color, 1.0),
            }
            self.text(x + 21.0, y, "start", 11.0, false, label);
            x += 21.0 + text_w(label, 11.0) + 18.0;
        }
    }

    /// Writes the footer line (the sources) and closes the document.
    fn finish(mut self, footer: &str) -> String {
        let y = self.h - 10.0;
        self.text(16.0, y, "start", 10.0, false, footer);
        self.s.push_str("</svg>\n");
        self.s
    }
}

/// How a [`Svg::gapped`] line is drawn.
#[derive(Clone, Copy)]
enum Stroke {
    Grid,
    /// Color, width, dash pattern ("" for solid).
    Line(&'static str, f64, &'static str),
}

/// Space kept between a gapped line and a label.
const GAP: f64 = 2.0;

/// The approximate box a text occupies (monospace estimate, as [`text_w`]).
#[derive(Clone, Copy, Debug)]
struct BBox {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl BBox {
    /// The box of a horizontal text with baseline `y`.
    fn text(x: f64, y: f64, anchor: &str, size: f64, t: &str) -> BBox {
        let w = text_w(t, size);
        let x0 = match anchor {
            "middle" => x - w / 2.0,
            "end" => x - w,
            _ => x,
        };
        BBox {
            x0,
            y0: y - size * 0.8,
            x1: x0 + w,
            y1: y + size * 0.25,
        }
    }
}

/// The parts of `[a, b]` left after removing the `holes`, each at least a pixel long.
fn segments(a: f64, b: f64, mut holes: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    holes.sort_by(|p, q| p.0.total_cmp(&q.0));
    let mut out = Vec::new();
    let mut at = a;
    for (p, q) in holes {
        if p > at {
            out.push((at, p.min(b)));
        }
        at = at.max(q);
        if at >= b {
            break;
        }
    }
    if at < b {
        out.push((at, b));
    }
    out.retain(|(p, q)| q - p >= 1.0);
    out
}

fn dash_attr(dash: &str) -> String {
    if dash.is_empty() {
        String::new()
    } else {
        format!(r#" stroke-dasharray="{dash}""#)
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

fn pct1(v: f64) -> String {
    format!("{:.1}%", v * 100.0)
}

/// A tick value with as few decimals as it needs (up to two), so 0.25 steps read 0.25 and 0.75.
fn num1(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.into()
    }
}

fn num0(v: f64) -> String {
    format!("{v:.0}")
}

/// Footer naming the source files.
fn source(files: &[&str]) -> String {
    format!("Source: {} (bm-lab report)", files.join(", "))
}

// ---------------------------------------------------------------- horizontal bars

/// One row of a horizontal bar chart: a label and one or more bars (value, color, value text).
struct Row {
    label: String,
    bars: Vec<(f64, &'static str, String)>,
}

/// One panel (its own axis) of a horizontal bar chart.
struct Panel {
    x: f64,
    w: f64,
    title: String,
    axis: String,
    lo: f64,
    hi: f64,
    tick: fn(f64) -> String,
    /// A dashed reference line and its label.
    reference: Option<(f64, String)>,
}

impl Panel {
    /// A panel whose range covers zero, `vals` and the reference, with room for labels.
    fn fit(
        x: f64,
        w: f64,
        title: &str,
        axis: &str,
        vals: &[f64],
        tick: fn(f64) -> String,
        reference: Option<(f64, String)>,
    ) -> Panel {
        let all = vals.iter().copied().chain(reference.as_ref().map(|r| r.0));
        let (mut lo, mut hi) = all.fold((0.0f64, 0.0f64), |(a, b), v| (a.min(v), b.max(v)));
        if hi - lo < 1e-9 {
            hi = lo + 1.0;
        }
        let span = hi - lo;
        hi += span * 0.3;
        if lo < 0.0 {
            lo -= span * 0.05;
        }
        Panel {
            x,
            w,
            title: title.into(),
            axis: axis.into(),
            lo,
            hi,
            tick,
            reference,
        }
    }

    fn sx(&self, v: f64) -> f64 {
        self.x + (v - self.lo) / (self.hi - self.lo) * self.w
    }
}

const ROW_H: f64 = 20.0;

/// Draws the rows' labels (right-aligned at `label_right`) and the panels' bars, axes and
/// reference lines, starting at `top`. Panel `k` draws bar `k` of each row, or every bar of a
/// row when there is one panel. Returns the y below the axis labels.
fn hbars(svg: &mut Svg, label_right: f64, top: f64, rows: &[Row], panels: &[Panel]) -> f64 {
    let row_h = if panels.len() == 1 && rows.iter().any(|r| r.bars.len() > 1) {
        ROW_H * 1.6
    } else {
        ROW_H
    };
    let bottom = top + rows.len() as f64 * row_h;
    for (i, r) in rows.iter().enumerate() {
        let y = top + i as f64 * row_h + row_h / 2.0 + 4.0;
        svg.text(label_right, y, "end", 11.0, false, &r.label);
    }
    // Lay out every bar and its value label first, so grid and reference lines (drawn behind
    // the bars) can leave a gap at each label instead of running through it.
    struct Bar<'a> {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: &'a str,
        size: f64,
        label: &'a str,
    }
    let mut bars_of: Vec<Vec<Bar>> = Vec::new();
    for (k, p) in panels.iter().enumerate() {
        let zero = p.sx(0.0);
        let mut out = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let bars: Vec<&(f64, &str, String)> = if panels.len() == 1 {
                r.bars.iter().collect()
            } else {
                r.bars.get(k).into_iter().collect()
            };
            let n = bars.len().max(1) as f64;
            let bh = (row_h - 6.0) / n;
            for (j, (v, color, label)) in bars.into_iter().enumerate() {
                let y = top + i as f64 * row_h + 3.0 + j as f64 * bh;
                let (a, b) = (zero.min(p.sx(*v)), zero.max(p.sx(*v)));
                out.push(Bar {
                    x: a,
                    y: y + 1.0,
                    w: b - a,
                    h: bh - 2.0,
                    color,
                    size: if n > 1.0 { 9.0 } else { 10.0 },
                    label,
                });
            }
        }
        bars_of.push(out);
    }
    let label_at = |b: &Bar| (b.x + b.w + 4.0, b.y + b.h / 2.0 + b.size * 0.35);
    let boxes: Vec<BBox> = bars_of
        .iter()
        .flatten()
        .map(|b| {
            let (x, y) = label_at(b);
            BBox::text(x, y, "start", b.size, b.label)
        })
        .collect();
    for (p, bars) in panels.iter().zip(&bars_of) {
        svg.text(p.x, top - 22.0, "start", 12.0, true, &p.title);
        for v in ticks(p.lo, p.hi, 5.0) {
            let x = p.sx(v);
            svg.gapped(true, x, top - 4.0, bottom, &boxes, Stroke::Grid);
            svg.text(x, bottom + 14.0, "middle", 10.0, false, &(p.tick)(v));
        }
        svg.text(
            p.x + p.w / 2.0,
            bottom + 30.0,
            "middle",
            11.0,
            false,
            &p.axis,
        );
        // The reference sits behind the bars and breaks at every value label.
        if let Some((v, label)) = &p.reference {
            let x = p.sx(*v);
            let dash = Stroke::Line(TEXT, 1.5, "5 3");
            svg.gapped(true, x, top - 4.0, bottom, &boxes, dash);
            svg.text(x + 3.0, top - 8.0, "start", 10.0, false, label);
        }
        let zero = p.sx(0.0);
        svg.line(zero, top - 4.0, zero, bottom, TEXT, 1.0, "");
        for b in bars {
            svg.rect(b.x, b.y, b.w, b.h, b.color);
            let (x, y) = label_at(b);
            svg.text(x, y, "start", b.size, false, b.label);
        }
    }
    bottom + 34.0
}

/// Bar `k` of every row.
fn col(rows: &[Row], k: usize) -> Vec<f64> {
    rows.iter()
        .filter_map(|r| r.bars.get(k).map(|b| b.0))
        .collect()
}

/// Every bar of every row.
fn every(rows: &[Row]) -> Vec<f64> {
    rows.iter()
        .flat_map(|r| r.bars.iter().map(|b| b.0))
        .collect()
}

fn label_width(rows: &[Row]) -> f64 {
    rows.iter()
        .map(|r| text_w(&r.label, 11.0))
        .fold(0.0, f64::max)
        .max(60.0)
}

// ---------------------------------------------------------------- data helpers

/// Fractional year of `YYYY-MM-DD`.
fn year_of(s: &str) -> Option<f64> {
    let (y, _, _) = parse_ymd(s)?;
    let d = day_of(s)?;
    Some(y as f64 + (d - days_from_civil(y, 1, 1)) as f64 / 365.25)
}

/// Fractional year of a unix time in seconds.
fn year_of_unix(t: i64) -> f64 {
    let days = t.div_euclid(86_400);
    let (y, _, _) = civil(days);
    y as f64 + (days - days_from_civil(y, 1, 1)) as f64 / 365.25
}

/// SPY over the holdout years: (CAGR, Sharpe, last date). CAGR is over the calendar span of
/// the holdout (dates from `zoo/equity.csv`; whole years if it is missing), Sharpe over the
/// full years, as the study computes them.
struct Spy {
    cagr: f64,
    sharpe: f64,
    end: Option<String>,
    last_year: i64,
}

fn spy_holdout(hy: &Input, eq: &Input) -> Result<Spy, String> {
    let y = hy.need(&["year", "partial", "spy"])?;
    let mut years: Vec<(i64, bool, f64)> = y
        .rows
        .iter()
        .filter_map(|r| {
            let yr = y.num(r, "year")? as i64;
            Some((yr, y.flag(r, "partial"), y.num(r, "spy")?))
        })
        .filter(|x| x.0 >= HOLD_FIRST)
        .collect();
    years.sort_by_key(|x| x.0);
    let (Some(first), Some(last)) = (years.first(), years.last()) else {
        return Err(format!("`{}`: no SPY years from {HOLD_FIRST}", hy.path));
    };
    let dates = eq.table.as_ref().and_then(|t| {
        let find = |yr: i64, col: &str| {
            t.rows
                .iter()
                .find(|r| t.get(r, "year") == yr.to_string())
                .map(|r| t.get(r, col).to_string())
        };
        Some((find(first.0, "start")?, find(last.0, "end")?))
    });
    let (span, end) = match &dates {
        Some((a, b)) => match (day_of(a), day_of(b)) {
            (Some(x), Some(z)) if z > x => ((z - x) as f64 / 365.25, Some(b.clone())),
            _ => (years.len() as f64, None),
        },
        None => (years.len() as f64, None),
    };
    let rets: Vec<f64> = years.iter().map(|x| x.2).collect();
    let full: Vec<bool> = years.iter().map(|x| !x.1).collect();
    let s = period_stats(&rets, &full, span);
    Ok(Spy {
        cagr: s.cagr,
        sharpe: s.sharpe,
        end,
        last_year: last.0,
    })
}

fn spy_or_err(spy: &Result<Spy, String>) -> Result<&Spy, String> {
    spy.as_ref().map_err(|e| format!("SPY holdout: {e}"))
}

// ---------------------------------------------------------------- (a) equity curves

struct Series {
    id: String,
    pts: Vec<(f64, f64)>,
    synthetic_options: bool,
}

/// `zoo-top-cagr` -> `zoo:top_cagr`, the id the study uses.
fn study_id(blend_id: &str) -> String {
    match blend_id.split_once('-') {
        Some((a, b)) => format!("{a}:{}", b.replace('-', "_")),
        None => blend_id.to_string(),
    }
}

fn equity(lab: &Path, eq: &Input) -> Result<String, String> {
    let mut series: Vec<Series> = Vec::new();
    let mut spy: Vec<(f64, f64)> = Vec::new();
    let mut sources: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    match eq.need(&["year", "start", "end", "spy_equity"]) {
        Ok(t) => {
            sources.push(eq.path.clone());
            let x_of = |r: &[String]| {
                if t.get(r, "year") == "start" {
                    year_of(t.get(r, "start"))
                } else {
                    year_of(t.get(r, "end"))
                }
            };
            for col in t.header.iter().filter(|h| h.ends_with("_equity")) {
                let pts: Vec<(f64, f64)> = t
                    .rows
                    .iter()
                    .filter_map(|r| Some((x_of(r)?, t.num(r, col)?)))
                    .collect();
                let name = col.trim_end_matches("_equity");
                if name == "spy" {
                    spy = pts;
                } else if pts.len() >= 2 {
                    series.push(Series {
                        id: format!("zoo:{name}"),
                        pts,
                        synthetic_options: false,
                    });
                }
            }
        }
        Err(e) => notes.push(e),
    }
    // Fold histories of blends the CSV lacks (the proof blends), real data only.
    let dir = lab.join(HISTORY_DIR);
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut read_json = false;
    for f in &files {
        let Some(v) = std::fs::read_to_string(f)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        else {
            continue;
        };
        if v["source"].as_str() != Some("lab_folds") || v["synthetic_data"].as_bool() == Some(true)
        {
            continue;
        }
        let Some(bid) = v["blend_id"].as_str() else {
            continue;
        };
        let t: Vec<i64> = v["t"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
            .unwrap_or_default();
        let e: Vec<f64> = v["equity"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
            .unwrap_or_default();
        if t.len() != e.len() || t.len() < 2 {
            continue;
        }
        read_json = true;
        let id = study_id(bid);
        let opts = v["synthetic_option_prices"].as_bool() == Some(true);
        if let Some(s) = series.iter_mut().find(|s| s.id == id) {
            s.synthetic_options |= opts;
            continue;
        }
        if spy.is_empty() {
            let b: Vec<f64> = v["benchmark"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_f64()).collect())
                .unwrap_or_default();
            if b.len() == t.len() {
                spy = t.iter().map(|x| year_of_unix(*x)).zip(b).collect();
            }
        }
        series.push(Series {
            id,
            pts: t.iter().map(|x| year_of_unix(*x)).zip(e).collect(),
            synthetic_options: opts,
        });
    }
    if read_json {
        sources.push(format!("{}/*.json", dir.display()));
    }
    if series.is_empty() {
        notes.push(format!("`{}`: no real-data fold histories", dir.display()));
        return Err(notes.join("; "));
    }

    let all = series
        .iter()
        .flat_map(|s| s.pts.iter())
        .chain(spy.iter())
        .filter(|p| p.1 > 0.0);
    let (x0, x1, lo, hi) = all.fold(
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
        |(a, b, c, d), p| (a.min(p.0), b.max(p.0), c.min(p.1), d.max(p.1)),
    );
    // One log scale for every panel, snapped out to 1-2-5 ticks so every series fits inside it
    // and the top and bottom ticks bound the data.
    let yt = log_ticks(lo, hi);
    let (flo, fhi) = match (yt.first(), yt.last()) {
        (Some(a), Some(b)) if b > a => (a.ln(), b.ln()),
        _ => ((lo * 0.9).ln(), (hi * 1.1).ln()),
    };
    let cols = 4usize;
    let nrows = series.len().div_ceil(cols);
    let (pw, ph, gx, gy) = (190.0, 120.0, 46.0, 58.0);
    let (left, top) = (56.0, 104.0);
    let w = left + cols as f64 * (pw + gx);
    let h = top + nrows as f64 * (ph + gy) + 30.0;
    let first = x0.floor() as i64;
    let last = x1.ceil() as i64;
    let title = format!(
        "Blend methods vs SPY, growth of $1, {first}-{} (log scale)",
        x1.floor()
    );
    let sub = format!(
        "{REAL}: yearly out-of-sample returns; dotted line = {HOLD_FIRST} holdout start; \u{2020} includes option rows priced with Black-Scholes"
    );
    let mut svg = Svg::new(w, h, &title, &[&sub]);
    svg.legend(
        16.0,
        74.0,
        &[
            (BLUE, Key::Line, "blend method"),
            (TEXT, Key::Dash, "SPY buy and hold"),
        ],
    );
    let span = (last - first).max(1) as f64;
    let xt: Vec<i64> = (first..=last).filter(|y| y % 5 == 0).collect();
    for (i, s) in series.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let px = left + c as f64 * (pw + gx);
        let py = top + r as f64 * (ph + gy);
        let sx = |x: f64| px + (x - first as f64) / span * pw;
        let sy = |v: f64| py + ph * (1.0 - (v.ln() - flo) / (fhi - flo));
        let name = format!(
            "{}{}",
            s.id,
            if s.synthetic_options { "\u{2020}" } else { "" }
        );
        svg.text(px, py - 8.0, "start", 11.0, true, &name);
        let end = s.pts.last().map_or(f64::NAN, |p| p.1);
        let spy_end = spy.last().map(|p| p.1);
        let label = match spy_end {
            Some(b) => format!("{end:.1}x vs SPY {b:.1}x"),
            None => format!("{end:.1}x"),
        };
        let at = (px + 4.0, py + 12.0);
        let boxes = [BBox::text(at.0, at.1, "start", 10.0, &label)];
        for v in &yt {
            let y = sy(*v);
            svg.gapped(false, y, px, px + pw, &boxes, Stroke::Grid);
            svg.text(px - 4.0, y + 3.5, "end", 9.0, false, &format!("{v}x"));
        }
        for x in &xt {
            let xx = sx(*x as f64);
            svg.gapped(true, xx, py, py + ph, &boxes, Stroke::Grid);
            svg.text(xx, py + ph + 12.0, "middle", 9.0, false, &x.to_string());
        }
        svg.line(px, py, px, py + ph, TEXT, 1.0, "");
        svg.line(px, py + ph, px + pw, py + ph, TEXT, 1.0, "");
        let hx = sx(HOLD_FIRST as f64);
        if hx > px && hx < px + pw {
            let dot = Stroke::Line(TEXT, 1.0, "1 3");
            svg.gapped(true, hx, py, py + ph, &boxes, dot);
        }
        let pts = |v: &[(f64, f64)]| -> Vec<(f64, f64)> {
            v.iter()
                .filter(|p| p.1 > 0.0)
                .map(|p| (sx(p.0), sy(p.1)))
                .collect()
        };
        if !spy.is_empty() {
            svg.poly(&pts(&spy), TEXT, 1.5, "5 3");
        }
        svg.poly(&pts(&s.pts), BLUE, 2.0, "");
        svg.text(at.0, at.1, "start", 10.0, false, &label);
        if c == 0 {
            svg.text_up(px - 36.0, py + ph / 2.0, 10.0, "growth");
        }
        if r + 1 == nrows || i + cols >= series.len() {
            svg.text(px + pw / 2.0, py + ph + 26.0, "middle", 10.0, false, "year");
        }
    }
    Ok(svg.finish(&source(
        &sources.iter().map(String::as_str).collect::<Vec<_>>(),
    )))
}

/// 1-2-5 ticks from the largest one at or below `lo` to the smallest one at or above `hi`
/// (both positive), so a log axis on the first and last tick holds the whole range.
fn log_ticks(lo: f64, hi: f64) -> Vec<f64> {
    if !(lo > 0.0 && hi >= lo && hi.is_finite()) {
        return Vec::new();
    }
    let all: Vec<f64> = (-4..9)
        .flat_map(|e| [1.0, 2.0, 5.0].map(|m| m * 10f64.powi(e)))
        .collect();
    let first = all
        .iter()
        .rposition(|v| *v <= lo * (1.0 + 1e-9))
        .unwrap_or(0);
    let last = all
        .iter()
        .position(|v| *v >= hi * (1.0 - 1e-9))
        .unwrap_or(all.len() - 1);
    all[first..=last.max(first)].to_vec()
}

// ---------------------------------------------------------------- (b) holdout bars

fn holdout(h: &Input, hy: &Input, spy: &Result<Spy, String>) -> Result<String, String> {
    let t = h.need(&["id", "published", "hold_cagr", "hold_sharpe"])?;
    let spy = spy_or_err(spy)?;
    let mut publ: Vec<(String, f64, f64)> = t
        .rows
        .iter()
        .filter(|r| t.flag(r, "published"))
        .filter_map(|r| {
            Some((
                t.get(r, "id").to_string(),
                t.num(r, "hold_cagr")?,
                t.num(r, "hold_sharpe")?,
            ))
        })
        .collect();
    if publ.is_empty() {
        return Err(format!("`{}`: no published methods", h.path));
    }
    publ.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut rows: Vec<Row> = publ
        .iter()
        .map(|(id, c, s)| Row {
            label: id.clone(),
            bars: vec![(*c, BLUE, pct1(*c)), (*s, BLUE, format!("{s:.2}"))],
        })
        .collect();
    rows.push(Row {
        label: "SPY buy and hold".into(),
        bars: vec![
            (spy.cagr, TEXT, pct1(spy.cagr)),
            (spy.sharpe, TEXT, format!("{:.2}", spy.sharpe)),
        ],
    });
    let lw = label_width(&rows) + 24.0;
    let pw = 280.0;
    let p1 = Panel::fit(
        lw,
        pw,
        "CAGR",
        "CAGR (a year)",
        &col(&rows, 0),
        pct0,
        Some((spy.cagr, format!("SPY {}", pct1(spy.cagr)))),
    );
    let p2 = Panel::fit(
        lw + pw + 70.0,
        pw,
        "Sharpe",
        "Sharpe (yearly, full years)",
        &col(&rows, 1),
        num1,
        Some((spy.sharpe, format!("SPY {:.2}", spy.sharpe))),
    );
    let top = 118.0;
    let w = lw + 2.0 * pw + 140.0;
    let hgt = top + rows.len() as f64 * ROW_H + 70.0;
    let to = spy
        .end
        .clone()
        .unwrap_or_else(|| "the data's end".to_string());
    let title = format!(
        "{HOLD_FIRST}-{} holdout: {} published blend methods vs SPY",
        spy.last_year,
        publ.len()
    );
    let sub1 = format!("{REAL}; methods and settings fixed on data through {DEV_LAST}, scored {HOLD_FIRST} to {to} (last year partial)");
    let mut svg = Svg::new(w, hgt, &title, &[&sub1]);
    svg.legend(
        16.0,
        70.0,
        &[
            (BLUE, Key::Box, "blend method (published)"),
            (TEXT, Key::Box, "SPY buy and hold"),
            (TEXT, Key::Dash, "SPY level"),
        ],
    );
    hbars(&mut svg, lw - 10.0, top, &rows, &[p1, p2]);
    Ok(svg.finish(&source(&[&h.path, &hy.path])))
}

// ---------------------------------------------------------------- (c) leave-out

fn leaveout(lo: &Input, hy: &Input, spy: &Result<Spy, String>) -> Result<String, String> {
    let t = lo.need(&["config", "role", "cut", "hold_cagr", "beat_spy_cagr"])?;
    let spy = spy_or_err(spy)?;
    let Some(cfg) = t
        .rows
        .iter()
        .find(|r| t.get(r, "role").contains("return choice"))
        .map(|r| t.get(r, "config").to_string())
    else {
        return Err(format!(
            "`{}`: no config with role \"return choice\"",
            lo.path
        ));
    };
    let mine: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "config") == cfg)
        .collect();
    let pick = |pred: &dyn Fn(&str) -> bool| mine.iter().find(|r| pred(t.get(r, "cut")));
    let wanted: [&dyn Fn(&str) -> bool; 5] = [
        &|c| c == "as run",
        &|c| c.starts_with("without top 1"),
        &|c| c.starts_with("without top 2"),
        &|c| c.starts_with("without top 3"),
        &|c| c == "without semiconductors",
    ];
    let mut rows = Vec::new();
    for w in wanted {
        if let Some(r) = pick(w) {
            if let Some(v) = t.num(r, "hold_cagr") {
                let beat = t.flag(r, "beat_spy_cagr");
                rows.push(Row {
                    label: t.get(r, "cut").to_string(),
                    bars: vec![(v, if beat { BLUE } else { ORANGE }, pct1(v))],
                });
            }
        }
    }
    if rows.is_empty() {
        return Err(format!("`{}`: no cuts for `{cfg}`", lo.path));
    }
    let lw = label_width(&rows) + 24.0;
    let pw = 420.0;
    let p = Panel::fit(
        lw,
        pw,
        "Holdout CAGR",
        &format!("CAGR a year, {HOLD_FIRST} on"),
        &col(&rows, 0),
        pct0,
        Some((spy.cagr, format!("SPY {}", pct1(spy.cagr)))),
    );
    let top = 118.0;
    let w = (lw + pw + 90.0).max(760.0);
    let hgt = top + rows.len() as f64 * ROW_H + 70.0;
    let title = format!("Leave-out: the {DEV_LAST} return choice without its best names");
    let sub = format!(
        "{REAL}; {cfg} rerun on the {HOLD_FIRST}-{} holdout with names removed",
        spy.last_year
    );
    let mut svg = Svg::new(w, hgt, &title, &[&sub]);
    svg.legend(
        16.0,
        70.0,
        &[
            (BLUE, Key::Box, "beat SPY's CAGR"),
            (ORANGE, Key::Box, "behind SPY's CAGR"),
            (TEXT, Key::Dash, "SPY holdout CAGR"),
        ],
    );
    hbars(&mut svg, lw - 10.0, top, &rows, &[p]);
    Ok(svg.finish(&source(&[&lo.path, &hy.path])))
}

// ---------------------------------------------------------------- (d) stress templates

fn templates(sb: &Input) -> Result<String, String> {
    let t = sb.need(&[
        "scenario",
        "blend",
        "source",
        "seeds",
        "max_dd_median",
        "blowup_seeds",
    ])?;
    struct Agg {
        dd: f64,
        scen: String,
        blow: f64,
        seeds: f64,
    }
    let mut by: Vec<(String, Agg)> = Vec::new();
    let mut spy_dd: Option<(f64, String)> = None;
    for r in t
        .rows
        .iter()
        .filter(|r| t.get(r, "source") == "template" && t.get(r, "error").is_empty())
    {
        let name = t.get(r, "blend").to_string();
        let scen = t.get(r, "scenario").to_string();
        let dd = t.num(r, "max_dd_median").unwrap_or(0.0);
        let i = match by.iter().position(|(n, _)| *n == name) {
            Some(i) => i,
            None => {
                by.push((
                    name,
                    Agg {
                        dd: f64::MIN,
                        scen: String::new(),
                        blow: 0.0,
                        seeds: 0.0,
                    },
                ));
                by.len() - 1
            }
        };
        let a = &mut by[i].1;
        if dd > a.dd {
            a.dd = dd;
            a.scen = scen.clone();
        }
        a.blow += t.num(r, "blowup_seeds").unwrap_or(0.0);
        a.seeds += t.num(r, "seeds").unwrap_or(0.0);
        if let Some(s) = t.num(r, "spy_max_dd_median") {
            if spy_dd.as_ref().is_none_or(|x| s > x.0) {
                spy_dd = Some((s, scen));
            }
        }
    }
    if by.is_empty() {
        return Err(format!("`{}`: no template rows", sb.path));
    }
    by.sort_by(|a, b| a.1.dd.total_cmp(&b.1.dd).then_with(|| a.0.cmp(&b.0)));
    let rows: Vec<Row> = by
        .iter()
        .map(|(n, a)| Row {
            label: n.clone(),
            bars: vec![
                (a.dd, BLUE, format!("{} ({})", pct0(a.dd), a.scen)),
                (a.blow, ORANGE, format!("{:.0} of {:.0}", a.blow, a.seeds)),
            ],
        })
        .collect();
    let lw = label_width(&rows) + 24.0;
    let (pw1, pw2) = (330.0, 200.0);
    let p1 = Panel::fit(
        lw,
        pw1,
        "Worst-scenario median max drawdown",
        "median max drawdown, worst scenario",
        &col(&rows, 0),
        pct0,
        spy_dd
            .as_ref()
            .map(|(v, s)| (*v, format!("SPY {} ({s})", pct0(*v)))),
    );
    let p2 = Panel::fit(
        lw + pw1 + 90.0,
        pw2,
        "Blow-ups",
        "seeds with drawdown >= 75%",
        &col(&rows, 1),
        num0,
        None,
    );
    let top = 136.0;
    let w = lw + pw1 + pw2 + 200.0;
    let hgt = top + rows.len() as f64 * ROW_H + 70.0;
    let scen: BTreeSet<&str> = t.rows.iter().map(|r| t.get(r, "scenario")).collect();
    let title = format!(
        "Allocator templates under {} synthetic crash scenarios",
        scen.len()
    );
    let sub2 = "Worst scenario = the one with the deepest median drawdown; a blow-up is a seed with a drawdown of 75% or more.";
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, sub2]);
    let mut keys = vec![
        (BLUE, Key::Box, "median drawdown (scenario)"),
        (ORANGE, Key::Box, "blow-up seeds (of all seeds)"),
    ];
    if spy_dd.is_some() {
        keys.push((TEXT, Key::Dash, "SPY, worst scenario"));
    }
    svg.legend(16.0, 86.0, &keys);
    hbars(&mut svg, lw - 10.0, top, &rows, &[p1, p2]);
    Ok(svg.finish(&source(&[&sb.path])))
}

// ---------------------------------------------------------------- (e) crash guard

fn median(v: &mut [f64]) -> Option<f64> {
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

fn guard(sg: &Input) -> Result<String, String> {
    let t = sg.need(&[
        "scenario",
        "strategy",
        "guard",
        "seeds",
        "ret_median",
        "blowup_seeds",
    ])?;
    let ok: Vec<&Vec<String>> = t
        .rows
        .iter()
        .filter(|r| t.get(r, "error").is_empty())
        .collect();
    // guard -> (blow-up seeds, seeds)
    let mut blow: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
    // (strategy, guard) -> steady-bull median return
    let mut bull: BTreeMap<(String, i64), f64> = BTreeMap::new();
    for r in &ok {
        let Some(g) = t.num(r, "guard").map(|g| g as i64) else {
            continue;
        };
        let e = blow.entry(g).or_default();
        e.0 += t.num(r, "blowup_seeds").unwrap_or(0.0);
        e.1 += t.num(r, "seeds").unwrap_or(0.0);
        if t.get(r, "scenario") == "steady_bull" {
            if let Some(x) = t.num(r, "ret_median") {
                bull.insert((t.get(r, "strategy").to_string(), g), x);
            }
        }
    }
    if blow.is_empty() {
        return Err(format!("`{}`: no guard rows", sg.path));
    }
    let strategies: BTreeSet<&str> = ok.iter().map(|r| t.get(r, "strategy")).collect();
    let mut rows = Vec::new();
    let mut paired = 0usize;
    for (g, (b, n)) in &blow {
        let mut d: Vec<f64> = bull
            .iter()
            .filter(|((_, gg), _)| gg == g)
            .filter_map(|((s, _), x)| Some(x - bull.get(&(s.clone(), 0))?))
            .collect();
        paired = paired.max(d.len());
        let cost = median(&mut d).unwrap_or(0.0);
        rows.push(Row {
            label: format!("guard {g}"),
            bars: vec![
                (*b, ORANGE, format!("{b:.0} of {n:.0}")),
                (cost * 100.0, BLUE, format!("{:+.1} pts", cost * 100.0)),
            ],
        });
    }
    let lw = label_width(&rows) + 24.0;
    let pw = 260.0;
    let p1 = Panel::fit(
        lw,
        pw,
        "Blow-ups",
        "seeds with drawdown >= 75%",
        &col(&rows, 0),
        num0,
        None,
    );
    let p2 = Panel::fit(
        lw + pw + 90.0,
        pw,
        "Steady-bull return cost",
        "median change vs guard 0 (points)",
        &col(&rows, 1),
        num0,
        None,
    );
    let top = 136.0;
    let w = lw + 2.0 * pw + 180.0;
    let hgt = top + rows.len() as f64 * ROW_H + 70.0;
    let title = format!(
        "Crash guard levels on {} guarded strategies",
        strategies.len()
    );
    let sub2 = format!("Blow-ups over all scenarios and seeds; return cost = median over {paired} strategies of steady_bull median return minus guard 0's.");
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, &sub2]);
    svg.legend(
        16.0,
        86.0,
        &[
            (ORANGE, Key::Box, "blow-up seeds (of all seeds)"),
            (BLUE, Key::Box, "steady-bull return change"),
        ],
    );
    hbars(&mut svg, lw - 10.0, top, &rows, &[p1, p2]);
    Ok(svg.finish(&source(&[&sg.path])))
}

// ---------------------------------------------------------------- (f) unseen

const SETS: [(&str, &str, &str); 3] = [
    ("in_sample", "in-sample (seeds 1-10)", BLUE),
    ("fresh_seeds", "fresh seeds", AQUA),
    ("unseen", "unseen shapes", ORANGE),
];

fn table_rows<'a>(t: &'a Table, row: &'a str, set: &'a str) -> impl Iterator<Item = f64> + 'a {
    t.rows
        .iter()
        .filter(move |r| {
            t.get(r, "row") == row && t.get(r, "set") == set && t.get(r, "error").is_empty()
        })
        .filter_map(|r| t.num(r, "max_dd_worst"))
}

fn unseen_chart(u: &Input) -> Result<String, String> {
    let t = u.need(&["set", "row", "max_dd_worst"])?;
    let mut rows = Vec::new();
    for (code, name) in crate::stress_unseen::ROUND11 {
        let bars: Vec<(f64, &'static str, String)> = SETS
            .iter()
            .filter_map(|(set, _, color)| {
                let worst = table_rows(t, name, set).fold(f64::NAN, f64::max);
                worst
                    .is_finite()
                    .then(|| (worst, *color, format!("-{}", pct0(worst))))
            })
            .collect();
        if !bars.is_empty() {
            rows.push(Row {
                label: format!("{code} {name}"),
                bars,
            });
        }
    }
    if rows.is_empty() {
        return Err(format!("`{}`: no S99-S105 rows", u.path));
    }
    let lw = label_width(&rows) + 24.0;
    let pw = 460.0;
    let p = Panel::fit(
        lw,
        pw,
        "Worst drawdown of any run",
        "max drawdown, worst seed and scenario",
        &every(&rows),
        pct0,
        Some((0.75, "blow-up line 75%".into())),
    );
    let top = 136.0;
    let w = lw + pw + 100.0;
    let hgt = top + rows.len() as f64 * ROW_H * 1.6 + 70.0;
    let title = "S99-S105 crash-aware rules: worst drawdown in-sample vs out of sample";
    let sub2 = "In-sample = the six original shapes, seeds 1-10; fresh = same shapes, new seeds; unseen = perturbed shapes, new seeds.";
    let mut svg = Svg::new(w, hgt, title, &[SYNTH, sub2]);
    let keys: Vec<(&str, Key, &str)> = SETS
        .iter()
        .map(|(_, label, c)| (*c, Key::Box, *label))
        .chain(std::iter::once((TEXT, Key::Dash, "blow-up line")))
        .collect();
    svg.legend(16.0, 86.0, &keys);
    hbars(&mut svg, lw - 10.0, top, &rows, &[p]);
    Ok(svg.finish(&source(&[&u.path])))
}

// ---------------------------------------------------------------- (g) research progress

/// The progress columns drawn, each in its own panel: column, panel title, color.
const PROGRESS: [(&str, &str, &str); 3] = [
    ("strategies_in_catalog", "Strategies in the catalog", BLUE),
    (
        "strategy_rows_tested",
        "Strategy rows tested (zoo leaderboard rows)",
        AQUA,
    ),
    ("templates", "Allocator templates", ORANGE),
];

/// A progress panel: title, color, and (round index, value) for each recorded cell.
type ProgressPanel = (&'static str, &'static str, Vec<(usize, f64)>);

fn progress(pr: &Input) -> Result<String, String> {
    let mut cols = vec!["round"];
    cols.extend(PROGRESS.iter().map(|p| p.0));
    let t = pr.need(&cols)?;
    let mut rounds: Vec<(i64, &Vec<String>)> = t
        .rows
        .iter()
        .filter_map(|r| Some((t.num(r, "round")? as i64, r)))
        .collect();
    rounds.sort_by_key(|x| x.0);
    rounds.dedup_by_key(|x| x.0);
    // Panels with at least one recorded value; empty cells are skipped, never drawn as zero.
    let panels: Vec<ProgressPanel> = PROGRESS
        .iter()
        .map(|(col, title, color)| {
            let vals: Vec<(usize, f64)> = rounds
                .iter()
                .enumerate()
                .filter_map(|(i, (_, r))| Some((i, t.num(r, col)?)))
                .collect();
            (*title, *color, vals)
        })
        .filter(|p| !p.2.is_empty())
        .collect();
    if panels.is_empty() {
        return Err(format!("`{}`: no recorded values", pr.path));
    }
    let notes: Vec<String> = rounds
        .iter()
        .filter(|(_, r)| !t.get(r, "notes").is_empty())
        .map(|(n, r)| format!("round {n}: {}", t.get(r, "notes")))
        .collect();
    let (cw, ph, gy) = (46.0, 78.0, 62.0);
    let (left, top) = (64.0, 112.0);
    let pw = rounds.len() as f64 * cw;
    let notes_top = top + panels.len() as f64 * (ph + gy) - 18.0;
    let h = notes_top + notes.len() as f64 * 14.0 + 30.0;
    let w = notes
        .iter()
        .map(|n| text_w(n, 10.0) + 32.0)
        .fold(left + pw + 40.0, f64::max)
        .max(560.0);
    let (a, b) = (rounds[0].0, rounds[rounds.len() - 1].0);
    let title = format!("Research progress, rounds {a}-{b}");
    let sub = "Hand-maintained history, one row per round; empty cells (not recorded) are left out, not drawn as zero.";
    let mut svg = Svg::new(w, h, &title, &[sub]);
    for (k, (ptitle, color, vals)) in panels.iter().enumerate() {
        let py = top + k as f64 * (ph + gy);
        let max = vals.iter().map(|v| v.1).fold(0.0, f64::max);
        // Headroom above the tallest bar for its value label.
        let hi = (max * 1.25).max(1.0);
        let sy = |v: f64| py + ph * (1.0 - v / hi);
        svg.text(left, py - 22.0, "start", 11.0, true, ptitle);
        let boxes: Vec<BBox> = vals
            .iter()
            .map(|(i, v)| {
                let x = left + (*i as f64 + 0.5) * cw;
                BBox::text(x, sy(*v) - 4.0, "middle", 10.0, &num0(*v))
            })
            .collect();
        for v in ticks(0.0, hi, 3.0) {
            let y = sy(v);
            svg.gapped(false, y, left, left + pw, &boxes, Stroke::Grid);
            svg.text(left - 5.0, y + 3.5, "end", 9.0, false, &num0(v));
        }
        svg.line(left, py, left, py + ph, TEXT, 1.0, "");
        svg.line(left, py + ph, left + pw, py + ph, TEXT, 1.0, "");
        for (i, (n, _)) in rounds.iter().enumerate() {
            let x = left + (i as f64 + 0.5) * cw;
            svg.text(x, py + ph + 13.0, "middle", 9.0, false, &format!("R{n}"));
        }
        for (i, v) in vals {
            let x = left + (*i as f64 + 0.5) * cw;
            let bw = cw * 0.6;
            svg.rect(x - bw / 2.0, sy(*v), bw, ph - (sy(*v) - py), color);
            svg.text(x, sy(*v) - 4.0, "middle", 10.0, false, &num0(*v));
        }
        if k + 1 == panels.len() {
            svg.text(
                left + pw / 2.0,
                py + ph + 28.0,
                "middle",
                10.0,
                false,
                "round",
            );
        }
    }
    for (i, n) in notes.iter().enumerate() {
        svg.text(16.0, notes_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&source(&[&pr.path])))
}

// ---------------------------------------------------------------- (h) generated rules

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

impl Plot {
    /// A panel whose range covers `xs` and `ys` with a margin.
    fn fit(x: f64, y: f64, w: f64, h: f64, xs: &[f64], ys: &[f64]) -> Plot {
        let span = |v: &[f64]| {
            let (lo, hi) = v
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                    (a.min(*x), b.max(*x))
                });
            let pad = ((hi - lo) * 0.08).max(0.05);
            (lo - pad, hi + pad)
        };
        let ((x0, x1), (y0, y1)) = (span(xs), span(ys));
        Plot {
            x,
            y,
            w,
            h,
            x0,
            x1,
            y0,
            y1,
        }
    }
    fn sx(&self, v: f64) -> f64 {
        self.x + (v - self.x0) / (self.x1 - self.x0) * self.w
    }
    fn sy(&self, v: f64) -> f64 {
        self.y + self.h - (v - self.y0) / (self.y1 - self.y0) * self.h
    }
    /// Title, grid, tick labels, axis labels and the frame.
    fn axes(&self, svg: &mut Svg, title: &str, xl: &str, yl: &str, xt: fn(f64) -> String) {
        svg.text(self.x, self.y - 10.0, "start", 12.0, true, title);
        let (b, r) = (self.y + self.h, self.x + self.w);
        for v in ticks(self.x0, self.x1, 5.0) {
            svg.grid(self.sx(v), self.y, self.sx(v), b);
            svg.text(self.sx(v), b + 14.0, "middle", 10.0, false, &xt(v));
        }
        for v in ticks(self.y0, self.y1, 5.0) {
            svg.grid(self.x, self.sy(v), r, self.sy(v));
            svg.text(self.x - 5.0, self.sy(v) + 3.5, "end", 10.0, false, &num1(v));
        }
        svg.line(self.x, self.y, self.x, b, TEXT, 1.0, "");
        svg.line(self.x, b, r, b, TEXT, 1.0, "");
        svg.text(self.x + self.w / 2.0, b + 30.0, "middle", 11.0, false, xl);
        svg.text_up(self.x - 38.0, self.y + self.h / 2.0, 11.0, yl);
    }
    /// A dashed reference line (vertical at x = `v`, or horizontal at y = `v`) and its label.
    fn reference(&self, svg: &mut Svg, vertical: bool, v: f64, label: &str) {
        if vertical {
            let x = self.sx(v);
            svg.line(x, self.y, x, self.y + self.h, TEXT, 1.2, "5 3");
            svg.text(x + 3.0, self.y + 12.0, "start", 10.0, false, label);
        } else {
            let y = self.sy(v);
            svg.line(self.x, y, self.x + self.w, y, TEXT, 1.2, "5 3");
            let x = self.x + self.w - 3.0;
            svg.text(x, y - 4.0, "end", 10.0, false, label);
        }
    }
}

/// One point of the blends panel: id, kind, OOS Sharpe, worst drawdown, blow-ups.
struct BlendPoint {
    row: String,
    kind: String,
    sharpe: f64,
    dd: f64,
    blowups: f64,
}

fn kind_color(kind: &str) -> &'static str {
    match kind {
        "survivor" => BLUE,
        "template" => ORANGE,
        "blend" => AQUA,
        _ => TEXT,
    }
}

fn generated_chart(gen: &Input, bl: &Input) -> Result<String, String> {
    let g = gen.need(&["id", "is_sharpe", "oos_sharpe", "survivor"])?;
    let b = bl.need(&[
        "row",
        "kind",
        "scenario",
        "is_sharpe",
        "oos_sharpe",
        "worst_dd",
        "blowups",
    ])?;
    // (IS Sharpe, OOS Sharpe, survivor) of every rule that ran.
    let rules: Vec<(f64, f64, bool)> = g
        .rows
        .iter()
        .filter_map(|r| {
            Some((
                g.num(r, "is_sharpe")?,
                g.num(r, "oos_sharpe")?,
                g.flag(r, "survivor"),
            ))
        })
        .collect();
    if rules.len() < 2 {
        return Err(format!("`{}`: no rules", gen.path));
    }
    let points: Vec<BlendPoint> = b
        .rows
        .iter()
        .filter(|r| b.get(r, "scenario") == "all")
        .filter_map(|r| {
            Some(BlendPoint {
                row: b.get(r, "row").to_string(),
                kind: b.get(r, "kind").to_string(),
                sharpe: b.num(r, "oos_sharpe")?,
                dd: -b.num(r, "worst_dd")?,
                blowups: b.num(r, "blowups").unwrap_or(0.0),
            })
        })
        .collect();
    let spy = b
        .rows
        .iter()
        .find(|r| b.get(r, "scenario") == "all" && b.get(r, "row") == "hold-spy")
        .and_then(|r| Some((b.num(r, "is_sharpe")?, b.num(r, "oos_sharpe")?)));
    if points.is_empty() {
        return Err(format!("`{}`: no `all` rows", bl.path));
    }
    let (is_v, oos_v): (Vec<f64>, Vec<f64>) = rules.iter().map(|r| (r.0, r.1)).unzip();
    let rho = crate::zoo_daily::spearman(&is_v, &oos_v);
    let n_surv = rules.iter().filter(|r| r.2).count();

    let (pw, ph, top) = (400.0, 300.0, 120.0);
    let left = 70.0;
    let mut xs1 = is_v.clone();
    let mut ys1 = oos_v.clone();
    if let Some((si, so)) = spy {
        xs1.push(si);
        ys1.push(so);
    }
    let p1 = Plot::fit(left, top, pw, ph, &xs1, &ys1);
    let mut xs2: Vec<f64> = points.iter().map(|p| p.dd).collect();
    xs2.push(0.0);
    let ys2: Vec<f64> = points.iter().map(|p| p.sharpe).collect();
    let p2 = Plot::fit(left + pw + 110.0, top, pw, ph, &xs2, &ys2);

    let key_top = top + ph + 62.0;
    let keys: Vec<String> = points
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "{} {} ({}): OOS Sharpe {:.2}, worst DD {}, {:.0} blow-ups",
                i + 1,
                p.row,
                p.kind,
                p.sharpe,
                pct0(p.dd),
                p.blowups
            )
        })
        .collect();
    let w = keys
        .iter()
        .map(|k| p2.x + text_w(k, 10.0) + 24.0)
        .fold(p2.x + pw + 40.0, f64::max);
    let hgt = key_top + keys.len() as f64 * 14.0 + 30.0;
    let title = format!(
        "Generated rules: {} rules, {n_surv} survivors and their blends",
        rules.len()
    );
    let sub2 = format!(
        "Left: in-sample vs out-of-sample Sharpe (first vs second half of each path), Spearman rank correlation {rho:.2}. Right: survivor blends over every path."
    );
    let mut svg = Svg::new(w, hgt, &title, &[SYNTH, &sub2]);
    svg.legend(
        16.0,
        82.0,
        &[
            (TEXT, Key::Dot, "other rules / SPY, QQQ"),
            (BLUE, Key::Dot, "survivors"),
            (AQUA, Key::Dot, "survivor blends"),
            (ORANGE, Key::Dot, "crash-aware C&S template"),
            (TEXT, Key::Dash, "hold SPY"),
        ],
    );

    p1.axes(
        &mut svg,
        "Every rule: in-sample vs out-of-sample Sharpe",
        "in-sample Sharpe",
        "out-of-sample Sharpe",
        num1,
    );
    if let Some((si, so)) = spy {
        p1.reference(&mut svg, true, si, &format!("SPY IS {si:.2}"));
        p1.reference(&mut svg, false, so, &format!("SPY OOS {so:.2}"));
    }
    for (x, y, _) in rules.iter().filter(|r| !r.2) {
        svg.dot(p1.sx(*x), p1.sy(*y), 2.0, TEXT, 0.45);
    }
    for (x, y, _) in rules.iter().filter(|r| r.2) {
        svg.dot(p1.sx(*x), p1.sy(*y), 3.5, BLUE, 1.0);
    }

    p2.axes(
        &mut svg,
        "Blends: out-of-sample Sharpe vs worst drawdown",
        "worst drawdown of any path",
        "out-of-sample Sharpe",
        pct0,
    );
    if let Some((_, so)) = spy {
        p2.reference(&mut svg, false, so, &format!("SPY OOS {so:.2}"));
    }
    // Numbers beside the points, each placed where it overlaps no earlier number.
    let mut placed: Vec<BBox> = Vec::new();
    let mut labels: Vec<(f64, f64, String)> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        let (x, y) = (p2.sx(p.dd), p2.sy(p.sharpe));
        let t = format!("{}", i + 1);
        let cands = [
            (x + 6.0, y + 3.5, "start"),
            (x - 6.0, y + 3.5, "end"),
            (x, y - 7.0, "middle"),
            (x, y + 14.0, "middle"),
            (x + 6.0, y - 6.0, "start"),
            (x - 6.0, y + 12.0, "end"),
        ];
        let pick = cands
            .iter()
            .map(|(cx, cy, a)| (*cx, *cy, *a, BBox::text(*cx, *cy, a, 10.0, &t)))
            .find(|(_, _, _, bx)| !placed.iter().any(|q| overlaps(q, bx)))
            .unwrap_or_else(|| {
                let (cx, cy, a) = cands[0];
                (cx, cy, a, BBox::text(cx, cy, a, 10.0, &t))
            });
        placed.push(pick.3);
        let anchored = match pick.2 {
            "end" => pick.0 - text_w(&t, 10.0),
            "middle" => pick.0 - text_w(&t, 10.0) / 2.0,
            _ => pick.0,
        };
        labels.push((anchored, pick.1, t));
        svg.dot(x, y, 4.0, kind_color(&p.kind), 1.0);
    }
    for (x, y, t) in &labels {
        svg.text(*x, *y, "start", 10.0, false, t);
    }
    for (i, k) in keys.iter().enumerate() {
        svg.text(p2.x, key_top + 14.0 * i as f64, "start", 10.0, false, k);
    }
    let notes = [
        format!("Left: {} rules, {n_surv} survivors in blue.", rules.len()),
        "SPY lines: hold SPY over every path (blends file).".to_string(),
        "Right: worst DD = deepest drawdown of any path;".to_string(),
        "a blow-up is a path with a drawdown of 75% or more.".to_string(),
    ];
    for (i, n) in notes.iter().enumerate() {
        svg.text(left, key_top + 14.0 * i as f64, "start", 10.0, false, n);
    }
    Ok(svg.finish(&source(&[&gen.path, &bl.path])))
}

fn overlaps(a: &BBox, b: &BBox) -> bool {
    a.x0 < b.x1 + GAP && b.x0 < a.x1 + GAP && a.y0 < b.y1 + GAP && b.y0 < a.y1 + GAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_and_ids() {
        assert_eq!(num1(0.25), "0.25");
        assert_eq!(num1(-0.5), "-0.5");
        assert_eq!(num1(0.0), "0");
        assert_eq!(nice_step(0.07), 0.1);
        assert_eq!(nice_step(0.3), 0.5);
        assert_eq!(ticks(0.0, 1.0, 4.0), vec![0.0, 0.25, 0.5, 0.75, 1.0]);
        let t = ticks(-0.1, 0.3, 4.0);
        assert_eq!(t.len(), 5);
        assert!((t[0] + 0.1).abs() < 1e-12 && t[1] == 0.0 && (t[4] - 0.3).abs() < 1e-12);
        assert_eq!(study_id("zoo-top-cagr"), "zoo:top_cagr");
        assert_eq!(
            study_id("proof-aggressive-stock-only"),
            "proof:aggressive_stock_only"
        );
        assert!((year_of("2021-01-01").unwrap() - 2021.0).abs() < 1e-9);
        assert!((year_of_unix(1_609_459_200) - 2021.0).abs() < 1e-9);
        assert_eq!(esc("a<b & \"c\""), "a&lt;b &amp; &quot;c&quot;");
    }

    #[test]
    fn log_axis_covers_the_data() {
        // The zoo:top_cagr case: 34.8x must sit under the top tick, not above 20x.
        assert_eq!(
            log_ticks(0.6729, 34.8),
            vec![0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0]
        );
        assert_eq!(log_ticks(1.0, 2.0), vec![1.0, 2.0]);
        assert!(log_ticks(0.0, 2.0).is_empty());
    }

    #[test]
    fn gapped_lines_skip_labels() {
        assert_eq!(
            segments(0.0, 100.0, vec![(40.0, 50.0), (10.0, 20.0)]),
            vec![(0.0, 10.0), (20.0, 40.0), (50.0, 100.0)]
        );
        assert_eq!(segments(0.0, 10.0, vec![(-5.0, 9.5)]), vec![]);
        let mut svg = Svg::new(200.0, 100.0, "t", &[]);
        let label = BBox::text(50.0, 50.0, "start", 10.0, "41% (sideways_chop)");
        svg.gapped(
            true,
            60.0,
            0.0,
            100.0,
            &[label],
            Stroke::Line(TEXT, 1.0, "5 3"),
        );
        let out = svg.finish("f");
        assert_eq!(out.matches("<line ").count(), 2, "{out}");
        assert!(out.contains(r#"y2="40.0""#) && out.contains(r#"y1="54.5""#));
    }
}
