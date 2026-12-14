//! Shared pieces of the blend "proof of profit" reports (`bm-lab fold-blend`, `bm-lab blend`):
//! curve statistics, date helpers and a dependency-free SVG line chart.

use std::fmt::Write as _;

/// Civil date (y, m, d) of a day count since 1970-01-01.
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Days since 1970-01-01 of a civil date.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYY-MM-DD` -> (y, m, d).
pub fn parse_ymd(s: &str) -> Option<(i64, u32, u32)> {
    let mut p = s.trim().split('-');
    let y = p.next()?.parse().ok()?;
    let m = p.next()?.parse().ok()?;
    let d = p.next()?.parse().ok()?;
    (p.next().is_none() && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

/// `YYYY-MM-DD` -> days since 1970-01-01.
pub fn day_of(s: &str) -> Option<i64> {
    let (y, m, d) = parse_ymd(s)?;
    Some(days_from_civil(y, i64::from(m), i64::from(d)))
}

/// Unix seconds -> `YYYY-MM-DD`.
pub fn ymd(t: i64) -> String {
    let (y, m, d) = civil(t.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// Statistics of a curve sampled once per period (a year for the fold blend).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PeriodStats {
    pub total: f64,
    pub cagr: f64,
    /// Mean over standard deviation of the full periods' returns (cash yield not subtracted).
    pub sharpe: f64,
    /// Standard deviation of the full periods' returns.
    pub vol: f64,
    /// Deepest fall of the period-end curve from its running peak (positive fraction).
    pub max_dd: f64,
    pub years: f64,
    pub best: f64,
    pub worst: f64,
}

/// `rets` are the periods' simple returns; `full[k]` marks the complete periods (Sharpe and
/// volatility use those only); `years` is the calendar length of the whole curve.
pub fn period_stats(rets: &[f64], full: &[bool], years: f64) -> PeriodStats {
    let mut eq = 1.0;
    let mut peak = 1.0;
    let mut max_dd: f64 = 0.0;
    for r in rets {
        eq *= 1.0 + r;
        peak = f64::max(peak, eq);
        max_dd = max_dd.max(1.0 - eq / peak);
    }
    let fr: Vec<f64> = rets
        .iter()
        .zip(full)
        .filter(|(_, f)| **f)
        .map(|(r, _)| *r)
        .collect();
    let n = fr.len() as f64;
    let mean = fr.iter().sum::<f64>() / n.max(1.0);
    let sd = if fr.len() > 1 {
        (fr.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
    } else {
        0.0
    };
    PeriodStats {
        total: eq - 1.0,
        cagr: if years > 0.0 && eq > 0.0 {
            eq.powf(1.0 / years) - 1.0
        } else {
            0.0
        },
        sharpe: if sd > 0.0 { mean / sd } else { 0.0 },
        vol: sd,
        max_dd,
        years,
        best: rets.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        worst: rets.iter().copied().fold(f64::INFINITY, f64::min),
    }
}

/// `0.1234` -> `12.3%`.
pub fn pct(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

/// One line of the chart: its name and its value at each x position.
pub struct Line {
    pub name: String,
    pub values: Vec<f64>,
}

const COLORS: [&str; 6] = [
    "#d9480f", "#1971c2", "#2f9e44", "#ae3ec9", "#e8590c", "#495057",
];
/// The benchmark (last line) is drawn grey and dashed.
const BENCH: &str = "#868e96";

/// A plain SVG line chart of growth curves (start = 1.0) over shared x labels, log scaled
/// when the values span more than 10x. The last line is drawn as the benchmark.
pub fn svg_chart(title: &str, x_labels: &[String], lines: &[Line]) -> String {
    let (w, h) = (900.0, 480.0);
    let (l, r, t, b) = (70.0, 190.0, 40.0, 50.0);
    let n = x_labels.len().max(2);
    let vals = lines
        .iter()
        .flat_map(|x| x.values.iter())
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0);
    let (lo, hi) = vals.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
        (a.min(v), b.max(v))
    });
    let (lo, hi) = if lo.is_finite() && hi > lo {
        (lo, hi)
    } else {
        (0.5, 2.0)
    };
    let log = hi / lo > 10.0;
    let f = |v: f64| if log { v.ln() } else { v };
    let (flo, fhi) = (f(lo * 0.95), f(hi * 1.05));
    let x = |k: usize| l + (w - l - r) * k as f64 / (n - 1) as f64;
    let y = |v: f64| t + (h - t - b) * (1.0 - (f(v) - flo) / (fhi - flo));
    let mut s = String::new();
    let _ = writeln!(
        s,
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="monospace" font-size="12">"##
    );
    let _ = writeln!(s, r##"<rect width="{w}" height="{h}" fill="#ffffff"/>"##);
    let _ = writeln!(
        s,
        r##"<text x="{l}" y="22" font-size="14" fill="#212529">{}</text>"##,
        esc(title)
    );
    // Horizontal grid: powers/multiples that fall in range.
    let mut ticks: Vec<f64> = Vec::new();
    if log {
        for e in -3..8 {
            for m in [1.0, 2.0, 5.0] {
                let v = m * 10f64.powi(e);
                if v >= lo * 0.95 && v <= hi * 1.05 {
                    ticks.push(v);
                }
            }
        }
    } else {
        let step = nice_step((hi - lo) / 6.0);
        let mut v = (lo / step).floor() * step;
        while v <= hi * 1.05 {
            if v >= lo * 0.95 {
                ticks.push(v);
            }
            v += step;
        }
    }
    for v in ticks {
        let yy = y(v);
        let _ = writeln!(
            s,
            r##"<line x1="{l}" x2="{}" y1="{yy:.1}" y2="{yy:.1}" stroke="#e9ecef"/><text x="{}" y="{:.1}" text-anchor="end" fill="#495057">{}x</text>"##,
            w - r,
            l - 6.0,
            yy + 4.0,
            trim_num(v)
        );
    }
    // X labels: about eight.
    let every = (x_labels.len() / 8).max(1);
    for (k, lab) in x_labels.iter().enumerate() {
        if k % every == 0 || k + 1 == x_labels.len() {
            let _ = writeln!(
                s,
                r##"<text x="{:.1}" y="{}" text-anchor="middle" fill="#495057">{}</text>"##,
                x(k),
                h - b + 18.0,
                esc(lab)
            );
        }
    }
    let _ = writeln!(
        s,
        r##"<line x1="{l}" x2="{l}" y1="{t}" y2="{}" stroke="#adb5bd"/><line x1="{l}" x2="{}" y1="{}" y2="{}" stroke="#adb5bd"/>"##,
        h - b,
        w - r,
        h - b,
        h - b
    );
    for (i, line) in lines.iter().enumerate() {
        let bench = i + 1 == lines.len() && lines.len() > 1;
        let color = if bench {
            BENCH
        } else {
            COLORS[i % COLORS.len()]
        };
        let pts: Vec<String> = line
            .values
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_finite() && **v > 0.0)
            .map(|(k, v)| format!("{:.1},{:.1}", x(k), y(*v)))
            .collect();
        let dash = if bench {
            r#" stroke-dasharray="6 4""#
        } else {
            ""
        };
        let _ = writeln!(
            s,
            r##"<polyline fill="none" stroke="{color}" stroke-width="2"{dash} points="{}"/>"##,
            pts.join(" ")
        );
        let last = line.values.last().copied().unwrap_or(f64::NAN);
        let _ = writeln!(
            s,
            r##"<line x1="{}" x2="{}" y1="{}" y2="{}" stroke="{color}" stroke-width="2"{dash}/><text x="{}" y="{}" fill="#212529">{} {}x</text>"##,
            w - r + 10.0,
            w - r + 30.0,
            t + 10.0 + 18.0 * i as f64,
            t + 10.0 + 18.0 * i as f64,
            w - r + 34.0,
            t + 14.0 + 18.0 * i as f64,
            esc(&line.name),
            trim_num(last)
        );
    }
    let _ = writeln!(
        s,
        r##"<text x="{l}" y="{}" fill="#868e96">growth of 1 ({} scale)</text>"##,
        h - 8.0,
        if log { "log" } else { "linear" }
    );
    s.push_str("</svg>\n");
    s
}

fn nice_step(raw: f64) -> f64 {
    if !(raw.is_finite() && raw > 0.0) {
        return 1.0;
    }
    let mag = 10f64.powf(raw.log10().floor());
    let m = raw / mag;
    let nice = if m <= 1.0 {
        1.0
    } else if m <= 2.0 {
        2.0
    } else if m <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

fn trim_num(v: f64) -> String {
    if !v.is_finite() {
        "n/a".into()
    } else if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// At most `max` evenly spaced indices of `0..n`, always keeping the last.
pub fn thin(n: usize, max: usize) -> Vec<usize> {
    if n <= max || max < 2 {
        return (0..n).collect();
    }
    let mut v: Vec<usize> = (0..max - 1).map(|k| k * (n - 1) / (max - 1)).collect();
    v.push(n - 1);
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_round_trip() {
        for s in ["1970-01-01", "2000-02-29", "2008-12-31", "2026-12-08"] {
            assert_eq!(ymd(day_of(s).unwrap() * 86_400), s);
        }
        assert!(parse_ymd("2020-13-01").is_none());
    }

    #[test]
    fn period_stats_on_known_curve() {
        // +100%, -50%, +21%: ends at 1.21, peak 2.0, drawdown 50%.
        let s = period_stats(&[1.0, -0.5, 0.21], &[true, true, true], 3.0);
        assert!((s.total - 0.21).abs() < 1e-12);
        assert!((s.max_dd - 0.5).abs() < 1e-12);
        assert!((s.cagr - (1.21f64.powf(1.0 / 3.0) - 1.0)).abs() < 1e-12);
        let mean = (1.0 - 0.5 + 0.21) / 3.0;
        let sd = (([1.0, -0.5, 0.21f64]
            .iter()
            .map(|r| (r - mean).powi(2))
            .sum::<f64>())
            / 2.0)
            .sqrt();
        assert!((s.sharpe - mean / sd).abs() < 1e-12);
        // A partial last period counts in the curve but not in Sharpe.
        let p = period_stats(&[0.1, 0.1, -0.9], &[true, true, false], 2.9);
        assert_eq!(p.sharpe, 0.0, "identical full periods: no dispersion");
        assert!(p.max_dd > 0.89);
    }

    #[test]
    fn chart_is_valid_svg_with_every_line() {
        let svg = svg_chart(
            "t <x>",
            &["2008".into(), "2009".into(), "2010".into()],
            &[
                Line {
                    name: "blend".into(),
                    values: vec![1.0, 3.0, 40.0],
                },
                Line {
                    name: "SPY".into(),
                    values: vec![1.0, 0.6, 0.9],
                },
            ],
        );
        assert!(svg.starts_with("<svg") && svg.trim_end().ends_with("</svg>"));
        assert_eq!(svg.matches("<polyline").count(), 2);
        assert!(svg.contains("log scale") && svg.contains("t &lt;x&gt;"));
        assert_eq!(thin(10, 4), vec![0, 3, 6, 9]);
    }
}
