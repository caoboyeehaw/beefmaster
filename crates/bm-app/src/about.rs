//! The Research catalog's "about" pages: for every strategy, its entry in docs/RESEARCH.md,
//! the web sources that entry cites, and the conclusions the lab and the research crew reached.
//! The docs are compiled in, like the code viewer's source. Read-only.

use std::collections::BTreeSet;

use bm_agents::DocSummary;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::AppService;

const RESEARCH_MD: &str = include_str!("../../../docs/RESEARCH.md");
/// The walk-forward lab's per-symbol results (one row per strategy x symbol x score).
const LAB_CSVS: [&str; 8] = [
    include_str!("../../../docs/lab/assets.csv"),
    include_str!("../../../docs/lab/biotech.csv"),
    include_str!("../../../docs/lab/highrisk.csv"),
    include_str!("../../../docs/lab/highvol.csv"),
    include_str!("../../../docs/lab/index.csv"),
    include_str!("../../../docs/lab/largecap.csv"),
    include_str!("../../../docs/lab/pairs.csv"),
    include_str!("../../../docs/lab/tech.csv"),
];
const STRATEGY_LAB_MD: &str = include_str!("../../../docs/STRATEGY-LAB.md");
/// Focused studies: (strategies they cover, title, repo path, text).
const STUDIES: [(&[&str], &str, &str, &str); 2] = [
    (
        &["wheel", "cash_secured_put", "covered_call"],
        "Wheel and put selling across 30 ETFs",
        "docs/lab/wheel-etfs.md",
        include_str!("../../../docs/lab/wheel-etfs.md"),
    ),
    (
        &[
            "bull_put_spread",
            "iron_condor",
            "filtered_iron_condor",
            "jade_lizard",
            "collar",
            "calendar_spread",
        ],
        "Defined-risk spreads across 30 ETFs",
        "docs/lab/spreads-etfs.md",
        include_str!("../../../docs/lab/spreads-etfs.md"),
    ),
];

/// RESEARCH.md entries written before ids were added to the headings: entry number -> id.
const LEGACY: [(&str, &str); 31] = [
    ("S01", "buy_hold"),
    ("S02", "equal_weight"),
    ("S03", "sixty_forty"),
    ("S04", "permanent_portfolio"),
    ("S05", "faber_gtaa"),
    ("S06", "dual_momentum"),
    ("S07", "risk_parity"),
    ("S08", "vol_target"),
    ("S09", "golden_cross"),
    ("S10", "macd"),
    ("S11", "donchian"),
    ("S12", "tsmom"),
    ("S13", "xs_momentum"),
    ("S14", "high52_momentum"),
    ("S15", "sector_rotation"),
    ("S16", "rsi2"),
    ("S17", "bollinger"),
    ("S18", "st_reversal"),
    ("S19", "pairs_ratio_reversion"),
    ("S20", "turn_of_month"),
    ("S21", "sell_in_may"),
    ("S24", "low_vol_stocks"),
    ("S27", "covered_call"),
    ("S28", "cash_secured_put"),
    ("S29", "wheel"),
    ("S30", "bull_put_spread"),
    ("S31", "iron_condor"),
    ("S32", "long_straddle"),
    ("S33", "calendar_spread"),
    ("S34", "collar"),
    ("S35", "protective_put"),
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceLink {
    pub label: String,
    pub url: String,
}

/// A strategy's walk-forward lab results: medians across every symbol it was tested on,
/// out of sample, configs re-chosen on Sharpe each fold.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LabRow {
    pub symbols: u32,
    pub oos_sharpe: f64,
    pub bh_sharpe: f64,
    pub default_sharpe: f64,
    pub oos_cagr: f64,
    pub bh_cagr: f64,
    pub oos_maxdd: f64,
    pub bh_maxdd: f64,
    pub oos_calmar: f64,
    /// Trades per year.
    pub trades_per_year: f64,
    /// Share of walk-forward folds that made money.
    pub folds_profitable: f64,
    /// Symbols where the out-of-sample Sharpe beat buy-and-hold.
    pub beats_bh: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Study {
    pub title: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct StrategyAbout {
    pub id: String,
    /// 0-100 viability from the lab, relative to the best strategy (= 100); None if untested.
    pub rating: Option<u32>,
    /// Options priced by the model, not real quotes.
    pub synthetic: bool,
    /// The strategy's research entry (markdown), empty when it has none.
    pub entry: String,
    /// A (peer-reviewed), B (one paper or preprint), C (practitioner rule), or empty.
    pub evidence: String,
    /// Web sources the entry cites, plus its section's general evidence.
    pub sources: Vec<SourceLink>,
    /// Plain-sentence conclusions: lab walk-forward, the entry's own result, focused studies.
    pub conclusions: Vec<String>,
    pub lab: Option<LabRow>,
    pub studies: Vec<Study>,
    /// Research-crew sheets on this strategy, best rated first.
    pub sheets: Vec<DocSummary>,
}

/// `(id, entry text, section preamble)` for every RESEARCH.md / STRATEGY-LAB.md entry.
fn entries() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut preamble = String::new();
    let mut in_preamble = false;
    let mut cur: Option<(String, String)> = None;
    let flush = |cur: &mut Option<(String, String)>, out: &mut Vec<_>, pre: &str| {
        if let Some((id, text)) = cur.take() {
            out.push((id, text.trim_end().to_string(), pre.to_string()));
        }
    };
    for line in RESEARCH_MD.lines() {
        if line.starts_with("## ") || line.starts_with("### ") {
            flush(&mut cur, &mut out, &preamble);
            preamble.clear();
            in_preamble = line.starts_with("### ");
            continue;
        }
        if let Some(rest) = line.strip_prefix("**S") {
            flush(&mut cur, &mut out, &preamble);
            in_preamble = false;
            let num = format!("S{}", rest.chars().take(2).collect::<String>());
            let id = line.split('`').nth(1).map(str::to_string).or_else(|| {
                LEGACY
                    .iter()
                    .find(|(n, _)| *n == num)
                    .map(|(_, id)| id.to_string())
            });
            cur = id.map(|id| (id, format!("{line}\n")));
            continue;
        }
        if let Some((_, text)) = cur.as_mut() {
            text.push_str(line);
            text.push('\n');
        } else if in_preamble {
            preamble.push_str(line);
            preamble.push('\n');
        }
    }
    flush(&mut cur, &mut out, &preamble);
    // Round four (S62-S68) lives in a STRATEGY-LAB.md table: `| `id` (S62) | rule | configs |`.
    for line in STRATEGY_LAB_MD.lines() {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if cells.len() >= 4 && cells[1].contains("(S6") {
            if let Some(id) = cells[1].split('`').nth(1) {
                out.push((
                    id.to_string(),
                    format!("**{}**\n- Rule: {}", cells[1].replace('`', ""), cells[2]),
                    String::new(),
                ));
            }
        }
    }
    out
}

/// Markdown links `[label](url)`, labelled by the citation before them when the link text is
/// generic ("link", "summary"), plus `Src:` lines, which cite a work without a URL.
fn links(text: &str) -> Vec<SourceLink> {
    let mut out: Vec<SourceLink> = Vec::new();
    for line in text.lines() {
        if let Some(src) = line.trim().strip_prefix("- Src:") {
            out.push(SourceLink {
                label: clip_words(src.trim(), 200),
                url: String::new(),
            });
        }
    }
    // Join wrapped lines so a link on a continuation line keeps the citation before it.
    let flat = text.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    let mut rest = flat.as_str();
    while let Some(i) = rest.find("](http") {
        let open = rest[..i].rfind('[').unwrap_or(i);
        let label = rest[open + 1..i].trim();
        let after = &rest[i + 2..];
        let end = after.find(')').unwrap_or(after.len());
        let url = after[..end].trim().to_string();
        let before = rest[..open].trim_end_matches(['(', ' ']);
        let context = [". ", " - ", "; ", "): "]
            .iter()
            .filter_map(|sep| sentence_break(before, sep))
            .max()
            .map_or(before, |k| &before[k..]);
        let context = match context.split_once(": ") {
            Some((head, tail)) if head.len() <= 12 => tail,
            _ => context,
        };
        let label = if matches!(
            label,
            "link" | "summary" | "release" | "paper" | "methodology" | "data"
        ) {
            clip_words(context.trim(), 160)
        } else {
            label.to_string()
        };
        if !out.iter().any(|l| l.url == url) {
            out.push(SourceLink {
                label: if label.is_empty() { url.clone() } else { label },
                url,
            });
        }
        rest = &after[end.min(after.len())..];
    }
    out
}

/// Byte offset just past the last `sep` in `s`, skipping ". " after an initial ("J. Finance").
fn sentence_break(s: &str, sep: &str) -> Option<usize> {
    let mut end = s.len();
    while let Some(k) = s[..end].rfind(sep) {
        let initial = sep == ". "
            && s[..k]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_uppercase())
            && s[..k]
                .chars()
                .rev()
                .nth(1)
                .is_none_or(|c| !c.is_alphanumeric());
        if !initial {
            return Some(k + sep.len());
        }
        end = k;
    }
    None
}

fn clip_words(s: &str, n: usize) -> String {
    let s = s.replace(['*', '_'], "");
    if s.chars().count() <= n {
        return s;
    }
    let cut: String = s.chars().take(n).collect();
    format!("{}…", cut.rsplit_once(' ').map_or(cut.as_str(), |x| x.0))
}

fn evidence(text: &str) -> String {
    let head = text.lines().next().unwrap_or("");
    head.split("evidence ")
        .nth(1)
        .and_then(|s| s.chars().next())
        .filter(|c| matches!(c, 'A' | 'B' | 'C'))
        .map(String::from)
        .unwrap_or_default()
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

/// Every strategy's lab row, parsed once from the CSVs.
fn lab_rows() -> &'static std::collections::HashMap<String, LabRow> {
    static ROWS: std::sync::OnceLock<std::collections::HashMap<String, LabRow>> =
        std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let mut by: std::collections::HashMap<String, Vec<std::collections::HashMap<&str, &str>>> =
            std::collections::HashMap::new();
        for csv in LAB_CSVS {
            let mut lines = csv.lines();
            let Some(head) = lines.next() else { continue };
            let cols: Vec<&str> = head.split(',').collect();
            for line in lines {
                let row: std::collections::HashMap<&str, &str> =
                    cols.iter().copied().zip(line.split(',')).collect();
                if row.get("score") == Some(&"sharpe") {
                    if let Some(id) = row.get("strategy") {
                        by.entry(id.to_string()).or_default().push(row);
                    }
                }
            }
        }
        by.into_iter()
            .map(|(id, rows)| {
                let col = |k: &str| -> Vec<f64> {
                    rows.iter()
                        .map(|r| r.get(k).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN))
                        .collect()
                };
                let pair = |a: &str, b: &str| col(a).into_iter().zip(col(b));
                let row = LabRow {
                    symbols: rows.len() as u32,
                    oos_sharpe: median(col("oos_sharpe")),
                    bh_sharpe: median(col("bh_sharpe")),
                    default_sharpe: median(col("default_sharpe")),
                    oos_cagr: median(col("oos_cagr")),
                    bh_cagr: median(col("bh_cagr")),
                    oos_maxdd: median(col("oos_maxdd")),
                    bh_maxdd: median(col("bh_maxdd")),
                    oos_calmar: median(col("oos_calmar")),
                    trades_per_year: median(
                        pair("oos_trades", "oos_years")
                            .map(|(t, y)| if y > 0.0 { t / y } else { f64::NAN })
                            .collect(),
                    ),
                    folds_profitable: median(col("folds_profitable")),
                    beats_bh: pair("oos_sharpe", "bh_sharpe")
                        .filter(|(o, b)| o > b)
                        .count() as u32,
                };
                (id, row)
            })
            .collect()
    })
}

fn lab_row(id: &str) -> Option<LabRow> {
    lab_rows().get(id).cloned()
}

/// Raw strategy viability from its lab row: risk-adjusted return, edge over holding, how
/// often it beat holding across symbols (and on how many), and a drawdown penalty. 0 for a
/// losing strategy.
fn strategy_viability(l: &LabRow, synthetic: bool) -> f64 {
    let s = l.oos_sharpe.clamp(-1.0, 2.5);
    let edge = (l.oos_sharpe - l.bh_sharpe).clamp(-1.5, 1.5);
    let base = s + 0.5 * edge;
    if !base.is_finite() || base <= 0.0 || l.symbols == 0 {
        return 0.0;
    }
    // Shrunk toward half (one symbol beating holding proves little), and less confidence in
    // a result from few symbols.
    let share = (f64::from(l.beats_bh) + 1.0) / (f64::from(l.symbols) + 2.0);
    let confidence = 0.6 + 0.4 * (f64::from(l.symbols) / 10.0).min(1.0);
    let dd = 1.0 / (1.0 + 2.0 * (l.oos_maxdd - 0.25).max(0.0));
    base * (0.4 + 0.6 * share) * confidence * dd * if synthetic { 0.9 } else { 1.0 }
}

/// The bold lead of each bullet under a study's `## What it says`.
fn study_points(text: &str) -> Vec<String> {
    text.lines()
        .skip_while(|l| l.trim() != "## What it says")
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .filter_map(|l| l.trim().strip_prefix("- **"))
        .filter_map(|l| l.split("**").next())
        .map(|s| s.trim().to_string())
        .collect()
}

/// Every source URL the catalog links to (the only URLs `open_url` will open).
pub(crate) fn known_urls() -> BTreeSet<String> {
    let mut s: BTreeSet<String> = entries()
        .iter()
        .flat_map(|(_, e, p)| links(e).into_iter().chain(links(p)))
        .map(|l| l.url)
        .collect();
    s.extend(links(RESEARCH_MD).into_iter().map(|l| l.url));
    s.remove("");
    s
}

impl AppService {
    pub fn strategy_about(&self) -> Vec<StrategyAbout> {
        let entries = entries();
        let docs = self.research.library().list();
        let all: Vec<StrategyAbout> = bm_backtest::catalog()
            .into_iter()
            .map(|info| {
                let id = info.id.clone();
                let mine: Vec<&(String, String, String)> =
                    entries.iter().filter(|(e, _, _)| *e == id).collect();
                let mut entry = mine
                    .iter()
                    .map(|(_, t, _)| t.as_str())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                if entry.is_empty() {
                    // Not written up in RESEARCH.md yet: the catalog's own description.
                    entry = format!(
                        "**{} (`{id}`)**\n- Rule: {}\n- Src: {}",
                        info.name, info.description, info.citation
                    );
                }
                let mut sources = links(&entry);
                for (_, _, pre) in &mine {
                    for l in links(pre) {
                        if !sources.iter().any(|s| s.url == l.url) {
                            sources.push(l);
                        }
                    }
                }
                let lab = lab_row(&id);
                let mut conclusions = Vec::new();
                if let Some(l) = &lab {
                    conclusions.push(format!(
                        "Walk-forward lab, {} symbols: median out-of-sample Sharpe {:.2} vs {:.2} for buy-and-hold, CAGR {:.1}% vs {:.1}%; it beat buy-and-hold on Sharpe in {}/{} (max drawdown {:.0}% vs {:.0}%).",
                        l.symbols, l.oos_sharpe, l.bh_sharpe, l.oos_cagr * 100.0, l.bh_cagr * 100.0,
                        l.beats_bh, l.symbols, l.oos_maxdd * 100.0, l.bh_maxdd * 100.0
                    ));
                }
                for line in entry.lines() {
                    if let Some(i) = line.find("Our OOS") {
                        let s = line[i..]
                            .trim_start_matches("Our OOS result:")
                            .trim_start_matches("Our OOS:")
                            .trim();
                        conclusions.push(format!("Lab result: {}", clip_words(s, 320)));
                    }
                }
                let mut studies = Vec::new();
                for (ids, title, path, text) in STUDIES {
                    if ids.contains(&id.as_str()) {
                        studies.push(Study {
                            title: title.into(),
                            path: path.into(),
                        });
                        conclusions
                            .extend(study_points(text).into_iter().map(|p| format!("{title}: {p}")));
                    }
                }
                let mut sheets: Vec<DocSummary> =
                    docs.iter().filter(|d| d.strategy == id).cloned().collect();
                sheets.sort_by_key(|d| std::cmp::Reverse(d.rating));
                if let Some(best) = sheets.first() {
                    conclusions.push(format!(
                        "Research crew: {} sheet{}, best rated {}/100 ({}, by {}).",
                        sheets.len(),
                        if sheets.len() == 1 { "" } else { "s" },
                        best.rating,
                        best.title,
                        best.author_name
                    ));
                }
                StrategyAbout {
                    rating: None,
                    synthetic: info.synthetic_options,
                    evidence: mine.first().map(|(_, t, _)| evidence(t)).unwrap_or_default(),
                    id,
                    entry,
                    sources,
                    conclusions,
                    lab,
                    studies,
                    sheets,
                }
            })
            .collect();
        rate(all)
    }
}

/// Fill in ratings: each strategy's viability scaled so the best one is 100. Recomputed on
/// every call, so a new lab run moves every rating.
fn rate(mut v: Vec<StrategyAbout>) -> Vec<StrategyAbout> {
    let raw: Vec<Option<f64>> = v
        .iter()
        .map(|a| a.lab.as_ref().map(|l| strategy_viability(l, a.synthetic)))
        .collect();
    let best = raw.iter().flatten().copied().fold(0.0, f64::max);
    for (a, r) in v.iter_mut().zip(raw) {
        a.rating = r.map(|r| {
            if best > 0.0 {
                (100.0 * r / best).round() as u32
            } else {
                0
            }
        });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_map_to_catalog_ids_and_carry_sources() {
        let e = entries();
        let ids: BTreeSet<&str> = e.iter().map(|(id, _, _)| id.as_str()).collect();
        for id in [
            "buy_hold",
            "cash_secured_put",
            "ibs_reversion",
            "trend_put_spread",
            "momentum_calls",
        ] {
            assert!(ids.contains(id), "{id}");
        }
        let catalog: BTreeSet<String> = bm_backtest::catalog().into_iter().map(|i| i.id).collect();
        for id in &ids {
            assert!(catalog.contains(*id), "entry for unknown id {id}");
        }
        let ibs = e.iter().find(|(id, _, _)| id == "ibs_reversion").unwrap();
        let l = links(&ibs.1);
        assert!(
            l.iter()
                .any(|l| l.url == "https://arxiv.org/abs/2306.12434"),
            "{l:?}"
        );
        assert!(
            l.iter()
                .all(|l| !l.label.is_empty() && !l.label.starts_with("http")),
            "{l:?}"
        );
        let csp = e
            .iter()
            .find(|(id, _, _)| id == "cash_secured_put")
            .unwrap();
        assert!(links(&csp.1)
            .iter()
            .any(|l| l.url.is_empty() && !l.label.is_empty()));
        assert_eq!(evidence(&ibs.1), "B");
        assert!(known_urls().len() >= 20);
        assert_eq!(sentence_break("x. Coval, J. Finance", ". "), Some(3));
    }

    #[test]
    fn lab_rows_and_study_points_parse() {
        let r = lab_row("cash_secured_put").unwrap();
        assert!(
            r.symbols > 10
                && r.oos_sharpe.is_finite()
                && r.oos_cagr.is_finite()
                && r.beats_bh <= r.symbols
        );
        assert!(lab_rows().len() >= 40);
        let good = LabRow {
            symbols: 10,
            oos_sharpe: 0.8,
            bh_sharpe: 0.5,
            oos_maxdd: 0.2,
            beats_bh: 8,
            ..Default::default()
        };
        let bad = LabRow {
            oos_sharpe: -0.4,
            ..good.clone()
        };
        assert!(strategy_viability(&good, false) > strategy_viability(&good, true));
        assert_eq!(strategy_viability(&bad, false), 0.0);
        let once = LabRow {
            symbols: 1,
            beats_bh: 1,
            ..good.clone()
        };
        assert!(strategy_viability(&once, false) < strategy_viability(&good, false));
        assert!(!study_points(STUDIES[0].3).is_empty());
        assert!(!study_points(STUDIES[1].3).is_empty());
    }
}
