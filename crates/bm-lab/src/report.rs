//! CSV and markdown output.

use std::fmt::Write;

use crate::lab::{FoldRow, Row, STAT_NAMES};

/// Unix seconds to `YYYY-MM-DD` (proleptic Gregorian, UTC).
pub fn ymd(t: i64) -> String {
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn rows_csv(rows: &[&Row]) -> String {
    let mut s = String::from(
        "group,basket,strategy,synthetic_options,symbols,score,configs_tried,folds,is_years,\
         trade_start,oos_start,oos_end,oos_years,oos_trades",
    );
    for p in ["oos", "bh", "default"] {
        for n in STAT_NAMES {
            let _ = write!(s, ",{p}_{n}");
        }
    }
    s.push_str(
        ",is_score_mean,oos_score_mean,folds_beat_bh,folds_profitable,distinct_cfgs,modal_cfg,modal_share\n",
    );
    for r in rows {
        let _ = write!(
            s,
            "{},{},{},{},{},{},{},{},{},{},{},{},{:.2},{}",
            r.group,
            r.basket,
            r.strategy,
            r.options,
            r.symbols,
            r.score,
            r.configs,
            r.folds,
            r.is_years,
            ymd(r.trade_start),
            ymd(r.oos_start),
            ymd(r.oos_end),
            r.oos_years,
            r.oos_trades
        );
        for a in [&r.oos, &r.bench, &r.default] {
            for x in a {
                let _ = write!(s, ",{x:.4}");
            }
        }
        let _ = writeln!(
            s,
            ",{:.4},{:.4},{:.3},{:.3},{},{},{:.3}",
            r.is_score_mean,
            r.oos_score_mean,
            r.folds_beat_bench,
            r.folds_profitable,
            r.distinct,
            r.modal,
            r.modal_share
        );
    }
    s
}

pub fn folds_csv(rows: &[&FoldRow]) -> String {
    let mut s = String::from(
        "group,strategy,symbols,score,fold,oos_start,oos_end,chosen_cfg,is_score,oos_score,\
         oos_return,bh_return,default_return,oos_trades\n",
    );
    for f in rows {
        let _ = writeln!(
            s,
            "{},{},{},{},{},{},{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{}",
            f.group,
            f.strategy,
            f.symbols,
            f.score,
            f.fold,
            ymd(f.oos_start),
            ymd(f.oos_end),
            f.chosen,
            f.is_score,
            f.oos_score,
            f.oos_ret,
            f.bench_ret,
            f.default_ret,
            f.oos_trades
        );
    }
    s
}

fn med(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

fn pct(x: f64) -> String {
    format!("{:.1}%", x * 100.0)
}

fn name(row: &Row) -> String {
    if row.options {
        format!("{} †", row.strategy)
    } else {
        row.strategy.clone()
    }
}

/// Median-across-symbols strategy table for one universe (scorer = `score`).
pub fn strategy_table(rows: &[&Row], score: &str) -> String {
    let mut ids: Vec<&str> = rows
        .iter()
        .filter(|r| r.score == score && r.basket == "single")
        .map(|r| r.strategy.as_str())
        .collect();
    ids.sort();
    ids.dedup();
    let mut lines: Vec<(f64, String)> = Vec::new();
    for id in ids {
        let rs: Vec<&&Row> = rows
            .iter()
            .filter(|r| r.score == score && r.basket == "single" && r.strategy == id)
            .collect();
        let m = |f: &dyn Fn(&Row) -> f64| med(rs.iter().map(|r| f(r)).collect());
        let beat_s = rs.iter().filter(|r| r.oos[3] > r.bench[3]).count();
        let beat_c = rs.iter().filter(|r| r.oos[6] > r.bench[6]).count();
        let beat_d = rs.iter().filter(|r| r.oos[3] > r.default[3]).count();
        let sharpe = m(&|r| r.oos[3]);
        lines.push((
            sharpe,
            format!(
                "| {} | {} | {:.2} | {:.2} | {:.2} | {} | {} | {} | {} | {}/{} | {}/{} | {}/{} |\n",
                name(rs[0]),
                rs.len(),
                sharpe,
                m(&|r| r.bench[3]),
                m(&|r| r.default[3]),
                pct(m(&|r| r.oos[1])),
                pct(m(&|r| r.bench[1])),
                pct(m(&|r| r.oos[5])),
                pct(m(&|r| r.bench[5])),
                beat_s,
                rs.len(),
                beat_c,
                rs.len(),
                beat_d,
                rs.len()
            ),
        ));
    }
    lines.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut s = String::from(
        "| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Default-params Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (i, (_, l)) in lines.iter().enumerate() {
        let _ = write!(s, "| {} {}", i + 1, l);
    }
    s
}

/// Best (strategy, symbol) pairs: need at least `min_folds` folds, ranked by OOS Sharpe.
pub fn top_pairs(rows: &[&Row], score: &str, min_folds: usize, n: usize) -> String {
    let mut v: Vec<&&Row> = rows
        .iter()
        .filter(|r| r.score == score && r.basket == "single" && r.folds >= min_folds)
        .collect();
    v.sort_by(|a, b| {
        b.oos[3]
            .partial_cmp(&a.oos[3])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut s = String::from(
        "| Strategy | Symbol | Folds | Configs | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | OOS Calmar | B&H Calmar | Beat B&H in folds | Most-chosen config (share of folds) |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for r in v.into_iter().take(n) {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {:.2} | {:.2} | {} | {} | {} | {} | {:.2} | {:.2} | {} | `{}` ({}) |",
            name(r),
            r.symbols,
            r.folds,
            r.configs,
            r.oos[3],
            r.bench[3],
            pct(r.oos[1]),
            pct(r.bench[1]),
            pct(r.oos[5]),
            pct(r.bench[5]),
            r.oos[6],
            r.bench[6],
            pct(r.folds_beat_bench),
            r.modal,
            pct(r.modal_share)
        );
    }
    s
}

/// Multi-asset basket results against 1/N monthly rebalance of the same symbols.
pub fn basket_table(rows: &[&Row], score: &str) -> String {
    let mut v: Vec<&&Row> = rows
        .iter()
        .filter(|r| r.score == score && r.basket != "single")
        .collect();
    v.sort_by(|a, b| {
        b.oos[3]
            .partial_cmp(&a.oos[3])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut s = String::from(
        "| Strategy | Basket | Symbols | Folds | Configs | OOS Sharpe | 1/N Sharpe | OOS CAGR | 1/N CAGR | OOS MaxDD | 1/N MaxDD | Most-chosen config |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for r in v {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {:.2} | {:.2} | {} | {} | {} | {} | `{}` |",
            r.strategy,
            r.basket,
            r.symbols.replace('+', " "),
            r.folds,
            r.configs,
            r.oos[3],
            r.bench[3],
            pct(r.oos[1]),
            pct(r.bench[1]),
            pct(r.oos[5]),
            pct(r.bench[5]),
            r.modal
        );
    }
    s
}

fn singles<'a>(rows: &[&'a Row], score: &str) -> Vec<&'a Row> {
    rows.iter()
        .copied()
        .filter(|r| r.score == score && r.basket == "single")
        .collect()
}

/// One line per strategy across every symbol tested: does it beat buy-and-hold, and does the
/// grid search beat the catalog defaults.
pub fn breadth_table(rows: &[&Row]) -> String {
    let sh = singles(rows, "sharpe");
    let ca = singles(rows, "calmar");
    let mut ids: Vec<&str> = sh.iter().map(|r| r.strategy.as_str()).collect();
    ids.sort();
    ids.dedup();
    let mut lines: Vec<(f64, String)> = Vec::new();
    for id in ids {
        let rs: Vec<&&Row> = sh.iter().filter(|r| r.strategy == id).collect();
        let n = rs.len();
        let m = |f: &dyn Fn(&Row) -> f64| med(rs.iter().map(|r| f(r)).collect());
        let cnt = |f: &dyn Fn(&Row) -> bool| rs.iter().filter(|r| f(r)).count();
        let calmar_sel = med(ca
            .iter()
            .filter(|r| r.strategy == id)
            .map(|r| r.oos[3])
            .collect());
        let d_sharpe = m(&|r| r.oos[3] - r.bench[3]);
        lines.push((
            d_sharpe,
            format!(
                "| {} | {} | {:.2} | {:.2} | {:+.2} | {:.2} | {:.2} | {} | {} | {}/{} | {}/{} | {}/{} |\n",
                name(rs[0]),
                n,
                m(&|r| r.oos[3]),
                m(&|r| r.bench[3]),
                d_sharpe,
                calmar_sel,
                m(&|r| r.default[3]),
                pct(m(&|r| r.oos[5])),
                pct(m(&|r| r.bench[5])),
                cnt(&|r| r.oos[3] > r.bench[3]),
                n,
                cnt(&|r| r.oos[6] > r.bench[6]),
                n,
                cnt(&|r| r.oos[3] > r.default[3]),
                n
            ),
        ));
    }
    lines.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut s = String::from(
        "| # | Strategy | Symbols | OOS Sharpe | B&H Sharpe | Median ΔSharpe | OOS Sharpe (Calmar-selected) | Default-params Sharpe | OOS MaxDD | B&H MaxDD | Beats B&H Sharpe | Beats B&H Calmar | Beats defaults |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for (i, (_, l)) in lines.iter().enumerate() {
        let _ = write!(s, "| {} {}", i + 1, l);
    }
    s
}

/// Pairs that clear every robustness gate: enough folds and trades, better than buy-and-hold on
/// both Sharpe and Calmar, profitable in most folds.
pub fn robust_pairs(rows: &[&Row], score: &str, n: usize) -> String {
    let mut v: Vec<&Row> = singles(rows, score)
        .into_iter()
        .filter(|r| {
            r.folds >= 8
                && r.oos_trades >= 30
                && r.oos[3] > r.bench[3]
                && r.oos[6] > r.bench[6]
                && r.folds_profitable >= 0.6
        })
        .collect();
    v.sort_by(|a, b| {
        (b.oos[3] - b.bench[3])
            .partial_cmp(&(a.oos[3] - a.bench[3]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut s = String::from(
        "| Strategy | Symbol | Folds | OOS trades | OOS Sharpe | B&H Sharpe | OOS CAGR | B&H CAGR | OOS MaxDD | B&H MaxDD | Profitable folds | Beat B&H in folds | Most-chosen config (share) |\n\
         |---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
    );
    for r in v.into_iter().take(n) {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {:.2} | {:.2} | {} | {} | {} | {} | {} | {} | `{}` ({}) |",
            name(r),
            r.symbols,
            r.folds,
            r.oos_trades,
            r.oos[3],
            r.bench[3],
            pct(r.oos[1]),
            pct(r.bench[1]),
            pct(r.oos[5]),
            pct(r.bench[5]),
            pct(r.folds_profitable),
            pct(r.folds_beat_bench),
            r.modal,
            pct(r.modal_share)
        );
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ymd_known_dates() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_704_067_200), "2024-01-01");
        assert_eq!(ymd(951_782_400), "2000-02-29");
    }
}
