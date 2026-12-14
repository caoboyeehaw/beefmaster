//! Lays a [`ResearchDoc`] out as a PDF: header, parameters, metrics table (strategy vs
//! buy-and-hold, plus in/out-of-sample), equity-curve chart, write-up, caveats.

use crate::doc::{DocMetrics, ResearchDoc};
use crate::pdf::{text_width, wrap, Page, Pdf, Rgb, PAGE_H, PAGE_W};

const INK: Rgb = (0.10, 0.10, 0.12);
const DIM: Rgb = (0.42, 0.43, 0.46);
const RULE: Rgb = (0.80, 0.81, 0.83);
const HEAD_BG: Rgb = (0.93, 0.94, 0.95);
const BLUE: Rgb = (0.10, 0.38, 0.78);
const GREY: Rgb = (0.45, 0.46, 0.50);
const GOOD: Rgb = (0.05, 0.50, 0.25);
const BAD: Rgb = (0.75, 0.15, 0.15);
const MARGIN: f64 = 48.0;
const BOTTOM: f64 = 56.0;
const WIDTH: f64 = PAGE_W - 2.0 * MARGIN;

struct Layout {
    pdf: Pdf,
    page: Page,
    y: f64,
}

impl Layout {
    fn new(title: &str) -> Self {
        Self {
            pdf: Pdf::new(title),
            page: Page::default(),
            y: PAGE_H - MARGIN,
        }
    }

    fn break_page(&mut self) {
        let done = std::mem::take(&mut self.page);
        self.pdf.add_page(done);
        self.y = PAGE_H - MARGIN;
    }

    /// Make room for `h` points, starting a new page when needed.
    fn ensure(&mut self, h: f64) {
        if self.y - h < BOTTOM {
            self.break_page();
        }
    }

    fn paragraph(&mut self, s: &str, size: f64, color: Rgb, indent: f64) {
        let lead = size * 1.4;
        for line in wrap(s, size, WIDTH - indent) {
            self.ensure(lead);
            self.y -= lead;
            self.page
                .text(MARGIN + indent, self.y, size, false, color, &line);
        }
    }

    fn heading(&mut self, s: &str) {
        self.ensure(30.0);
        self.y -= 22.0;
        self.page.text(MARGIN, self.y, 11.0, true, INK, s);
        self.y -= 4.0;
        self.page
            .line(MARGIN, self.y, MARGIN + WIDTH, self.y, 0.6, RULE);
    }

    fn finish(mut self) -> Vec<u8> {
        self.break_page();
        let n = self.pdf.page_count();
        for i in 0..n {
            self.pdf.footer(i, |p| {
                p.line(MARGIN, 40.0, MARGIN + WIDTH, 40.0, 0.5, RULE);
                p.text(
                    MARGIN,
                    28.0,
                    7.5,
                    false,
                    DIM,
                    "Beefmaster paper research. Backtests on historical data; not investment advice.",
                );
                p.text_right(MARGIN + WIDTH, 28.0, 7.5, false, DIM, &format!("{} / {n}", i + 1));
            });
        }
        self.pdf.finish()
    }
}

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}
fn num(x: f64) -> String {
    format!("{x:.2}")
}
fn opt_pct(x: Option<f64>) -> String {
    x.map_or("n/a".into(), pct)
}

/// (label, formatted value) rows of a metrics block.
fn metric_rows(m: &DocMetrics) -> Vec<String> {
    vec![
        pct(m.cagr),
        pct(m.total_return),
        num(m.sharpe),
        num(m.sortino),
        format!("-{}", pct(m.max_drawdown)),
        num(m.calmar),
        pct(m.vol),
        m.trades.to_string(),
        opt_pct(m.win_rate),
    ]
}

const LABELS: [&str; 9] = [
    "CAGR",
    "Total return",
    "Sharpe",
    "Sortino",
    "Max drawdown",
    "Calmar",
    "Volatility",
    "Trades",
    "Win rate",
];

pub fn date_of(t: i64) -> String {
    chrono::DateTime::from_timestamp(t, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn table(l: &mut Layout, cols: &[(&str, Vec<String>)]) {
    let row_h = 15.0;
    let label_w = 120.0;
    let col_w = (WIDTH - label_w) / cols.len() as f64;
    l.ensure(row_h * (LABELS.len() as f64 + 1.0) + 6.0);
    l.y -= row_h;
    l.page.rect_fill(MARGIN, l.y - 4.0, WIDTH, row_h, HEAD_BG);
    l.page.text(MARGIN + 6.0, l.y, 8.5, true, INK, "Metric");
    for (i, (name, _)) in cols.iter().enumerate() {
        l.page.text_right(
            MARGIN + label_w + col_w * (i as f64 + 1.0) - 6.0,
            l.y,
            8.5,
            true,
            INK,
            name,
        );
    }
    for (r, label) in LABELS.iter().enumerate() {
        l.y -= row_h;
        l.page
            .line(MARGIN, l.y - 4.0, MARGIN + WIDTH, l.y - 4.0, 0.3, RULE);
        l.page.text(MARGIN + 6.0, l.y, 9.0, false, DIM, label);
        for (i, (_, vals)) in cols.iter().enumerate() {
            l.page.text_right(
                MARGIN + label_w + col_w * (i as f64 + 1.0) - 6.0,
                l.y,
                9.0,
                false,
                INK,
                &vals[r],
            );
        }
    }
    l.y -= 6.0;
}

fn chart(l: &mut Layout, d: &ResearchDoc) {
    let (w, h) = (WIDTH, 190.0);
    l.ensure(h + 36.0);
    l.heading("Equity curve (strategy vs buy-and-hold)");
    l.y -= 8.0;
    let (left, right, top, bottom) = (MARGIN + 52.0, MARGIN + w - 8.0, l.y, l.y - h + 24.0);
    let n = d.t.len().min(d.equity.len());
    if n < 2 {
        l.y -= 14.0;
        l.page
            .text(MARGIN, l.y, 9.0, false, DIM, "No equity curve recorded.");
        return;
    }
    let bench: Vec<f64> = if d.benchmark.len() >= n {
        d.benchmark[..n].to_vec()
    } else {
        Vec::new()
    };
    let all = d.equity[..n].iter().chain(bench.iter());
    let (mut lo, mut hi) = all.fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    let pad = (hi - lo) * 0.05;
    lo -= pad;
    hi += pad;
    let (x0, x1) = (d.t[0] as f64, d.t[n - 1] as f64);
    let px = |t: f64| left + (t - x0) / (x1 - x0).max(1.0) * (right - left);
    let py = |v: f64| bottom + (v - lo) / (hi - lo).max(1e-9) * (top - bottom);
    for k in 0..=4 {
        let v = lo + (hi - lo) * k as f64 / 4.0;
        l.page.line(left, py(v), right, py(v), 0.3, RULE);
        l.page.text_right(
            left - 4.0,
            py(v) - 3.0,
            7.5,
            false,
            DIM,
            &if v.abs() >= 10_000.0 {
                format!("{:.0}k", v / 1000.0)
            } else {
                format!("{v:.0}")
            },
        );
    }
    for k in 0..=4 {
        let t = x0 + (x1 - x0) * k as f64 / 4.0;
        let label = date_of(t as i64);
        l.page.text(
            (px(t) - text_width(&label, 7.5) / 2.0).clamp(left - 20.0, right - 30.0),
            bottom - 12.0,
            7.5,
            false,
            DIM,
            &label,
        );
    }
    l.page
        .rect_stroke(left, bottom, right - left, top - bottom, 0.5, RULE);
    let pts = |ys: &[f64]| -> Vec<(f64, f64)> {
        (0..n).map(|i| (px(d.t[i] as f64), py(ys[i]))).collect()
    };
    if !bench.is_empty() {
        l.page.polyline(&pts(&bench), 1.0, GREY, true);
    }
    if let Some(split) = d.split_date.as_deref() {
        if let Some(i) = (0..n).find(|&i| date_of(d.t[i]).as_str() >= split) {
            let x = px(d.t[i] as f64);
            l.page.line(x, bottom, x, top, 0.5, DIM);
            l.page
                .text(x + 3.0, top - 9.0, 7.0, false, DIM, "out-of-sample");
        }
    }
    l.page.polyline(&pts(&d.equity[..n]), 1.4, BLUE, false);
    // Legend.
    l.page.line(
        left + 8.0,
        top - 9.0 + 3.0,
        left + 26.0,
        top - 9.0 + 3.0,
        1.4,
        BLUE,
    );
    l.page
        .text(left + 30.0, top - 9.0, 7.5, false, INK, "Strategy");
    l.page.line(
        left + 76.0,
        top - 9.0 + 3.0,
        left + 94.0,
        top - 9.0 + 3.0,
        1.0,
        GREY,
    );
    l.page.text(
        left + 98.0,
        top - 9.0,
        7.5,
        false,
        INK,
        &format!("Buy & hold {}", d.benchmark_symbol),
    );
    l.y = bottom - 20.0;
}

pub fn render_pdf(d: &ResearchDoc) -> Vec<u8> {
    let mut l = Layout::new(&d.title);
    l.y -= 8.0;
    l.page.text(
        MARGIN,
        l.y,
        8.0,
        true,
        BLUE,
        "BEEFMASTER  PAPER RESEARCH  STRATEGY PERFORMANCE SHEET",
    );
    l.y -= 4.0;
    for line in wrap(&d.title, 18.0, WIDTH) {
        l.ensure(26.0);
        l.y -= 24.0;
        l.page.text(MARGIN, l.y, 18.0, true, INK, &line);
    }
    let when = chrono::DateTime::from_timestamp(d.created_at, 0)
        .map(|t| t.format("%Y-%m-%d %H:%M UTC").to_string())
        .unwrap_or_default();
    let mut by = format!("{} ({})  |  {when}", d.author_name, d.author_model);
    if let Some(r) = &d.review {
        if !r.is_empty() {
            by.push_str("  |  reviewed by the lead");
        }
    }
    l.y -= 6.0;
    l.paragraph(&by, 9.0, DIM, 0.0);
    if !d.goal.is_empty() {
        l.paragraph(&format!("Round goal: {}", d.goal), 9.0, DIM, 0.0);
    }

    l.heading("Setup");
    let params = if d.params.is_empty() {
        "strategy defaults".to_string()
    } else {
        d.params
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for (k, v) in [
        ("Strategy", format!("{} ({})", d.strategy_name, d.strategy)),
        ("Symbols", d.symbols.join(", ")),
        ("Period", format!("{} to {}", d.start, d.end)),
        ("Benchmark", format!("buy-and-hold {}", d.benchmark_symbol)),
        ("Parameters", params),
    ]
    .into_iter()
    .chain(
        serde_json::from_str::<serde_json::Value>(&d.blend)
            .ok()
            .filter(|b| b.is_object())
            .map(|b| ("Blend", crate::research::blend_label(&b))),
    ) {
        let lines = wrap(&v, 9.0, WIDTH - 90.0);
        l.ensure(13.0 * lines.len() as f64);
        for (i, line) in lines.iter().enumerate() {
            l.y -= 13.0;
            if i == 0 {
                l.page.text(MARGIN, l.y, 9.0, false, DIM, k);
            }
            l.page.text(MARGIN + 90.0, l.y, 9.0, false, INK, line);
        }
    }

    l.heading("Performance vs buy-and-hold");
    let mut cols = vec![
        ("Strategy", metric_rows(&d.metrics)),
        ("Buy & hold", metric_rows(&d.benchmark_metrics)),
    ];
    if let (Some(a), Some(b)) = (&d.is_metrics, &d.oos_metrics) {
        cols.push(("In-sample", metric_rows(a)));
        cols.push(("Out-of-sample", metric_rows(b)));
    }
    l.y -= 4.0;
    table(&mut l, &cols);
    let edge = d.metrics.cagr - d.benchmark_metrics.cagr;
    l.y -= 4.0;
    l.ensure(14.0);
    l.y -= 12.0;
    l.page.text(
        MARGIN,
        l.y,
        9.0,
        true,
        if edge >= 0.0 { GOOD } else { BAD },
        &format!(
            "{} CAGR vs buy-and-hold: {:+.1} points",
            if edge >= 0.0 { "Beats" } else { "Trails" },
            edge * 100.0
        ),
    );
    if let Some(s) = &d.split_date {
        l.y -= 12.0;
        l.ensure(12.0);
        l.page.text(
            MARGIN,
            l.y,
            8.0,
            false,
            DIM,
            &format!("In-sample / out-of-sample split at {s}; same parameters on both halves (not a refit walk-forward)."),
        );
    }
    chart(&mut l, d);

    l.heading("Write-up");
    l.y -= 2.0;
    l.paragraph(&d.writeup, 9.5, INK, 0.0);
    if let Some(r) = d.review.as_deref().filter(|r| !r.is_empty()) {
        l.heading("Lead review");
        l.y -= 2.0;
        l.paragraph(r, 9.5, INK, 0.0);
    }
    let mut caveats = d.caveats.clone();
    if d.synthetic_options {
        caveats.push("Option legs are priced with a model (no free historical option chains), not historical quotes.".into());
    }
    if !caveats.is_empty() {
        l.heading("Caveats");
        l.y -= 2.0;
        for c in &caveats {
            let lines = wrap(c, 9.5, WIDTH - 14.0);
            l.ensure(13.3 * lines.len() as f64);
            for (i, line) in lines.iter().enumerate() {
                l.y -= 13.3;
                if i == 0 {
                    l.page.text(MARGIN + 2.0, l.y, 9.5, false, DIM, "-");
                }
                l.page.text(MARGIN + 14.0, l.y, 9.5, false, INK, line);
            }
        }
    }
    if !d.sources.is_empty() {
        l.heading("Sources");
        l.y -= 2.0;
        for (n, s) in d.sources.iter().enumerate() {
            let mut text = format!("{}. {}", n + 1, s.title);
            if !s.detail.is_empty() {
                text.push_str(&format!(" - {}", s.detail));
            }
            if s.kind == "reference" {
                text.push_str(" (cited by the author, not verified)");
            }
            if let Some(u) = &s.url {
                text.push_str(&format!(" {u}"));
            }
            let lines = wrap(&text, 8.5, WIDTH - 6.0);
            l.ensure(12.0 * lines.len() as f64);
            for line in &lines {
                l.y -= 12.0;
                l.page.text(MARGIN + 2.0, l.y, 8.5, false, INK, line);
            }
        }
    }
    l.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn sample() -> ResearchDoc {
        let n = 120;
        ResearchDoc {
            id: "demo".into(),
            title: "SMA cross on SPY: trend with a 200 day filter".into(),
            author: "research-2".into(),
            author_name: "Quill".into(),
            author_model: "sonnet/high".into(),
            created_at: 1_760_000_000,
            strategy: "sma_cross".into(),
            strategy_name: "SMA crossover".into(),
            symbols: vec!["SPY".into()],
            benchmark_symbol: "SPY".into(),
            start: "2022-01-03".into(),
            end: "2025-01-03".into(),
            metrics: DocMetrics {
                cagr: 0.08,
                sharpe: 0.9,
                trades: 12,
                win_rate: Some(0.5),
                ..Default::default()
            },
            benchmark_metrics: DocMetrics {
                cagr: 0.1,
                ..Default::default()
            },
            is_metrics: Some(DocMetrics::default()),
            oos_metrics: Some(DocMetrics::default()),
            split_date: Some("2024-01-02".into()),
            t: (0..n).map(|i| 1_640_995_200 + i * 86_400 * 9).collect(),
            equity: (0..n).map(|i| 100_000.0 + i as f64 * 120.0).collect(),
            benchmark: (0..n).map(|i| 100_000.0 + i as f64 * 150.0).collect(),
            writeup: "Long write-up. ".repeat(200),
            caveats: vec!["Single instrument; one regime.".into()],
            review: Some("Lead: fine.".into()),
            ..Default::default()
        }
    }

    #[test]
    fn renders_multi_page_pdf() {
        let b = render_pdf(&sample());
        let s = String::from_utf8(b).unwrap();
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("/Count 2") || s.contains("/Count 3"));
        assert!(s.contains("Sharpe") && s.contains("Out-of-sample") && s.contains("Write-up"));
    }
}
