//! Minimal PDF 1.4 writer: US-Letter pages, Helvetica (base-14, WinAnsi), text, lines, rects,
//! polylines. No dependencies. Just enough for strategy performance sheets.

use std::fmt::Write as _;

pub const PAGE_W: f64 = 612.0;
pub const PAGE_H: f64 = 792.0;

/// Helvetica advance widths for ASCII 32..=126 (1000 units per em).
const WIDTHS: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// WinAnsi byte for a char (`?` when there is none).
fn win_ansi(c: char) -> u8 {
    match c {
        ' '..='~' => c as u8,
        '\u{2014}' => 0x97,
        '\u{2013}' => 0x96,
        '\u{2018}' | '\u{2019}' => 0x92,
        '\u{201C}' => 0x93,
        '\u{201D}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2026}' => 0x85,
        '\u{00D7}' => 0xD7,
        '\u{00B7}' => 0xB7,
        '\u{00B1}' => 0xB1,
        '\u{00B0}' => 0xB0,
        '\u{2212}' => b'-',
        _ => b'?',
    }
}

fn char_width(c: char) -> f64 {
    match win_ansi(c) {
        b @ 32..=126 => WIDTHS[(b - 32) as usize] as f64,
        0x97 => 1000.0,
        0x96 | 0x95 => 556.0,
        0x85 => 1000.0,
        _ => 556.0,
    }
}

/// Text width in points.
pub fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(char_width).sum::<f64>() * size / 1000.0
}

/// Greedy word wrap to `max_w` points.
pub fn wrap(s: &str, size: f64, max_w: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            let cand = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if text_width(&cand, size) <= max_w || cur.is_empty() {
                cur = cand;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur = word.to_string();
            }
        }
        lines.push(cur);
    }
    lines
}

pub type Rgb = (f64, f64, f64);

/// One page's drawing operations. Origin is bottom-left, y grows upward.
#[derive(Default)]
pub struct Page {
    ops: String,
}

impl Page {
    pub fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, color: Rgb, s: &str) {
        let mut enc = String::new();
        for c in s.chars() {
            match win_ansi(c) {
                b'(' => enc.push_str("\\("),
                b')' => enc.push_str("\\)"),
                b'\\' => enc.push_str("\\\\"),
                b @ 32..=126 => enc.push(b as char),
                b => {
                    let _ = write!(enc, "\\{b:03o}");
                }
            }
        }
        let _ = writeln!(
            self.ops,
            "BT /{} {size:.2} Tf {:.3} {:.3} {:.3} rg {x:.2} {y:.2} Td ({enc}) Tj ET",
            if bold { "F2" } else { "F1" },
            color.0,
            color.1,
            color.2
        );
    }

    pub fn text_right(&mut self, x_right: f64, y: f64, size: f64, bold: bool, color: Rgb, s: &str) {
        self.text(x_right - text_width(s, size), y, size, bold, color, s);
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, w: f64, c: Rgb) {
        let _ = writeln!(
            self.ops,
            "{w:.2} w {:.3} {:.3} {:.3} RG {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S",
            c.0, c.1, c.2
        );
    }

    pub fn rect_fill(&mut self, x: f64, y: f64, w: f64, h: f64, c: Rgb) {
        let _ = writeln!(
            self.ops,
            "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {w:.2} {h:.2} re f",
            c.0, c.1, c.2
        );
    }

    pub fn rect_stroke(&mut self, x: f64, y: f64, w: f64, h: f64, lw: f64, c: Rgb) {
        let _ = writeln!(
            self.ops,
            "{lw:.2} w {:.3} {:.3} {:.3} RG {x:.2} {y:.2} {w:.2} {h:.2} re S",
            c.0, c.1, c.2
        );
    }

    pub fn polyline(&mut self, pts: &[(f64, f64)], w: f64, c: Rgb, dash: bool) {
        if pts.len() < 2 {
            return;
        }
        let _ = write!(
            self.ops,
            "{w:.2} w {:.3} {:.3} {:.3} RG {} ",
            c.0,
            c.1,
            c.2,
            if dash { "[3 2] 0 d" } else { "[] 0 d" }
        );
        for (i, (x, y)) in pts.iter().enumerate() {
            let _ = write!(
                self.ops,
                "{x:.2} {y:.2} {} ",
                if i == 0 { "m" } else { "l" }
            );
        }
        self.ops.push_str("S [] 0 d\n");
    }
}

#[derive(Default)]
pub struct Pdf {
    pages: Vec<Page>,
    pub title: String,
}

impl Pdf {
    pub fn new(title: &str) -> Self {
        Self {
            pages: Vec::new(),
            title: title.to_string(),
        }
    }

    pub fn add_page(&mut self, p: Page) {
        self.pages.push(p);
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// Draw extra content (footer, page number) on page `i`.
    pub fn footer(&mut self, i: usize, draw: impl FnOnce(&mut Page)) {
        if let Some(p) = self.pages.get_mut(i) {
            draw(p);
        }
    }

    /// Serialise: catalog, page tree, two fonts, then (page, content) pairs, xref, trailer.
    pub fn finish(&self) -> Vec<u8> {
        let n = self.pages.len().max(1);
        // Objects: 1 catalog, 2 pages, 3 F1, 4 F2, 5 info, then page i = 6+2i, content = 7+2i.
        let mut objs: Vec<String> = Vec::new();
        objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
        objs.push(format!(
            "<< /Type /Pages /Kids [{}] /Count {n} >>",
            kids.join(" ")
        ));
        objs.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .into(),
        );
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".into());
        let title: String = self
            .title
            .chars()
            .map(|c| match win_ansi(c) {
                b'(' | b')' | b'\\' => ' ',
                b @ 32..=126 => b as char,
                _ => '?',
            })
            .collect();
        objs.push(format!("<< /Title ({title}) /Producer (Beefmaster) >>"));
        let empty = Page::default();
        for i in 0..n {
            let page = self.pages.get(i).unwrap_or(&empty);
            objs.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>",
                7 + 2 * i
            ));
            objs.push(format!(
                "<< /Length {} >>\nstream\n{}endstream",
                page.ops.len(),
                page.ops
            ));
        }
        let mut out: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes(),
        );
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_and_wrap() {
        assert!((text_width("AAAA", 10.0) - 26.68).abs() < 1e-9);
        let lines = wrap("the quick brown fox jumps over the lazy dog", 10.0, 80.0);
        assert!(lines.len() > 1);
        assert!(lines.iter().all(|l| text_width(l, 10.0) <= 80.0));
        assert_eq!(wrap("a\n\nb", 10.0, 100.0), vec!["a", "", "b"]);
    }

    #[test]
    fn valid_structure_and_xref() {
        let mut p = Page::default();
        p.text(10.0, 10.0, 12.0, true, (0.0, 0.0, 0.0), "Hi (there) \\ — x");
        p.polyline(&[(0.0, 0.0), (5.0, 5.0)], 1.0, (1.0, 0.0, 0.0), false);
        let mut pdf = Pdf::new("T");
        pdf.add_page(p);
        pdf.add_page(Page::default());
        let b = pdf.finish();
        let s = String::from_utf8(b.clone()).expect("ascii pdf");
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.contains("/Count 2"));
        assert!(s.trim_end().ends_with("%%EOF"));
        // every xref offset points at "<n> 0 obj"
        let xr = s.find("\nxref\n").unwrap() + 1;
        let startxref: usize = s
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .lines()
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(startxref, xr);
        let table: Vec<&str> = s[xr..].lines().skip(3).take(9).collect();
        for (i, l) in table.iter().enumerate() {
            let off: usize = l[..10].parse().unwrap();
            assert!(
                s[off..].starts_with(&format!("{} 0 obj", i + 1)),
                "obj {}",
                i + 1
            );
        }
    }
}
