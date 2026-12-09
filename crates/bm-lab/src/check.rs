//! Sanity check of the synthetic option model against the real Cboe strategy indices.
//!
//! The engine prices options from a model (no free historical chains exist). Cboe publishes the
//! put-write index (`^PUT`, on Yahoo) built from real SPX option prices, so the model's
//! at-the-money, 30-day put-write can be compared with it over the shared history. (Yahoo has no
//! bars for the buy-write index `^BXM`.)

use std::collections::HashMap;
use std::fmt::Write as _;

use bm_backtest::{run, BacktestRequest};
use bm_core::Bar;

use crate::report::ymd;
use crate::stats::{returns, rf_series, stats, Stats};
use crate::universe::COMMISSION_BPS;

const CHECKS: [(&str, &str, &str); 1] = [("^PUT", "cash_secured_put", "Cboe PutWrite (PUT)")];

fn row(label: &str, s: &Stats) -> String {
    format!(
        "| {label} | {:.1}% | {:.1}% | {:.2} | {:.1}% | {:.0}% |
",
        s.cagr * 100.0,
        s.vol * 100.0,
        s.sharpe,
        s.max_dd * 100.0,
        s.total * 100.0
    )
}

/// Markdown table per index; `None` when SPY or the index has no data.
pub fn index_checks(all: &HashMap<String, Vec<Bar>>) -> Option<String> {
    let spy = all.get("SPY")?;
    let mut out = String::new();
    for (index, strategy, title) in CHECKS {
        let Some(ib) = all.get(index).filter(|b| b.len() > 300) else {
            continue;
        };
        let mut data: HashMap<String, Vec<Bar>> = HashMap::new();
        for s in ["SPY", "^VIX", "^IRX"] {
            if let Some(b) = all.get(s) {
                data.insert(s.into(), b.clone());
            }
        }
        let start = ib[0].t.max(spy[0].t);
        let req = BacktestRequest {
            strategy: strategy.into(),
            symbols: vec!["SPY".into()],
            params: HashMap::from([("delta".to_string(), 0.5), ("dte".to_string(), 30.0)]),
            start: Some(start),
            commission_bps: COMMISSION_BPS,
            slippage_bps: 2.0,
            option_commission: 0.65,
            option_half_spread_pct: 0.025,
            benchmark: Some("SPY".into()),
            ..BacktestRequest::default()
        };
        let Ok(res) = run(&req, &data) else { continue };
        // The index level on each model date (forward-filled by calendar day).
        let mut lvl: Vec<(i64, f64)> = ib
            .iter()
            .map(|b| (b.t.div_euclid(86_400), b.close))
            .collect();
        lvl.sort_by_key(|x| x.0);
        let mut p = 0;
        let mut last = f64::NAN;
        let idx: Vec<f64> = res
            .t
            .iter()
            .map(|t| {
                while p < lvl.len() && lvl[p].0 <= t.div_euclid(86_400) {
                    last = lvl[p].1;
                    p += 1;
                }
                last
            })
            .collect();
        if idx.iter().any(|x| !x.is_finite()) {
            continue;
        }
        let rf = rf_series(&res.t, data.get("^IRX").map(Vec::as_slice));
        let rf = &rf[..res.t.len() - 1];
        let days = (res.t[res.t.len() - 1] - res.t[0]) as f64 / 86_400.0;
        let st = |eq: &[f64]| stats(&returns(eq), rf, days);
        let _ = write!(
            out,
            "#### {title} vs the model `{strategy}` (SPY, 0.5 delta, 30 DTE), {} to {}\n\n\
             | Series | CAGR | Vol | Sharpe | MaxDD | Total return |\n\
             |---|---|---|---|---|---|\n{}{}{}\n",
            ymd(res.t[0]),
            ymd(res.t[res.t.len() - 1]),
            row(&format!("{index} (real chains)"), &st(&idx)),
            row("Model (synthetic prices, our costs)", &st(&res.equity)),
            row("SPY buy and hold", &st(&res.benchmark)),
        );
    }
    (!out.is_empty()).then_some(out)
}
