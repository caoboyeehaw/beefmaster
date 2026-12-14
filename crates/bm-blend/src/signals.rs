//! Market-condition (regime) signals that IF nodes can read besides the symbol's own bars.
//!
//! Some read other series the blend declares as data (loaded as optional symbols, like `^VIX`):
//! the VIX term structure (`^VIX` / `^VIX3M`), credit risk appetite (HYG / IEF against its own
//! average), the yield curve (`^TNX` - `^IRX`) and a breadth proxy (RSP / SPY against its own
//! average). Others read the symbol's own bars: trend strength in ATRs, the realized-volatility
//! percentile and the drawdown from the high. [`Src::RiskScore`] counts four risk-on signals.
//!
//! Extra series are aligned to the bars being decided: the value at bar k is the last close on
//! or before that bar's day, so a condition at close k never reads a later bar. A series that is
//! missing (never loaded, or not yet trading) makes the condition false, and the trace says which
//! symbol was missing.

use std::collections::HashMap;

use bm_backtest::indicators as ind;
use bm_core::Bar;

use crate::{Inputs, Src};

/// Extra closes keyed by symbol, each aligned to the decided bars (index k = as of bar k).
pub type Aux = HashMap<String, Vec<f64>>;

/// Credit risk appetite: high yield over Treasuries.
pub const CREDIT: (&str, &str) = ("HYG", "IEF");
/// Breadth proxy: equal-weight over cap-weight S&P 500.
pub const BREADTH: (&str, &str) = ("RSP", "SPY");
/// Volatility term structure: spot VIX over 3-month VIX.
pub const VIX_TERM: (&str, &str) = ("^VIX", "^VIX3M");
/// Yield curve: 10-year over 13-week T-bill yields (percent).
pub const CURVE: (&str, &str) = ("^TNX", "^IRX");
/// Trailing days the realized-volatility percentile ranks against.
pub const VOL_RANK_DAYS: usize = 252;
/// ATR period of the trend-strength operand.
pub const TREND_ATR: usize = 14;
/// Average the risk score's credit and breadth signals compare against.
pub const SCORE_AVG: usize = 50;

/// Every symbol a regime signal may read (a backtest frame aligns those it is given).
pub const SIGNAL_SYMBOLS: &[&str] = &["^VIX", "^VIX3M", "HYG", "IEF", "RSP", "SPY", "^TNX", "^IRX"];

impl Src {
    /// Extra series the operand reads (beyond the symbol's own bars).
    pub fn needs(self) -> &'static [&'static str] {
        match self {
            Src::VixTerm => &["^VIX", "^VIX3M"],
            Src::Credit => &["HYG", "IEF"],
            Src::Curve => &["^TNX", "^IRX"],
            Src::Breadth => &["RSP", "SPY"],
            Src::RiskScore => &["^VIX", "^VIX3M", "HYG", "IEF", "RSP", "SPY"],
            _ => &[],
        }
    }

    /// True when the operand uses its lookback.
    pub fn has_period(self) -> bool {
        !matches!(
            self,
            Src::Price | Src::Vix | Src::Value | Src::VixTerm | Src::Curve
        )
    }

    /// One plain sentence on a market-condition operand, for agents and the editor (`None` for
    /// the plain price operands).
    pub fn explain(self) -> Option<&'static str> {
        Some(match self {
            Src::VixTerm => "VIX / VIX3M is spot over 3-month implied volatility: below 1 (contango) markets are calm, above 1 (backwardation) fear is acute.",
            Src::Credit => "Credit is HYG / IEF (high-yield bonds over Treasuries) against its own average, in %: above 0 credit investors are taking risk, below 0 they are pulling back.",
            Src::Curve => "Yield curve is the 10-year minus the 13-week T-bill yield, in percentage points: below 0 the curve is inverted (a classic late-cycle warning).",
            Src::Breadth => "Breadth is RSP / SPY (equal weight over cap weight S&P 500) against its own average, in %: above 0 the average stock is keeping up, below 0 a few giants carry the index.",
            Src::TrendAtr => "Trend strength is how far price sits above (+) or below (-) its moving average, in 14-day ATRs: above 1 is a firm uptrend, below -1 a firm downtrend.",
            Src::VolPct => "Vol percentile ranks today's realized volatility against the last 252 days, 0 to 100: above 80 is a turbulent market, below 20 a quiet one.",
            Src::Drawdown => "Drawdown is how far price is below its highest close of the lookback, in %: 0 at a new high, 20 in a bear market.",
            Src::RiskScore => "Risk-on score counts four signals, 0 to 4: price above its average (trend), VIX below VIX3M, credit above its 50-day average and breadth above its 50-day average.",
            _ => return None,
        })
    }
}

impl Inputs<'_> {
    /// The extra series `sym`, aligned to these bars (`None` when it was not supplied).
    pub fn series(&self, sym: &str) -> Option<&[f64]> {
        let v = self.aux?.get(sym)?;
        (v.len() >= self.close.len()).then(|| &v[..self.close.len()])
    }

    /// Symbols the operand reads that have no value at the decided bar.
    pub fn missing(&self, src: Src) -> Vec<&'static str> {
        src.needs()
            .iter()
            .copied()
            .filter(|s| {
                self.series(s)
                    .and_then(|v| v.last())
                    .is_none_or(|x| !x.is_finite())
            })
            .collect()
    }
}

/// Last value of `a / b` against its own `n`-bar average, in % (`None` without `n` finite ratios).
fn ratio_vs_avg(x: &Inputs, (a, b): (&str, &str), n: usize) -> Option<f64> {
    let (a, b) = (x.series(a)?, x.series(b)?);
    let len = a.len().min(b.len());
    if n == 0 || len < n {
        return None;
    }
    let r: Vec<f64> = (len - n..len)
        .map(|k| if b[k] > 0.0 { a[k] / b[k] } else { f64::NAN })
        .collect();
    if r.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return None;
    }
    let avg = r.iter().sum::<f64>() / n as f64;
    Some((r[n - 1] / avg - 1.0) * 100.0)
}

fn last2(x: &Inputs, (a, b): (&str, &str)) -> Option<(f64, f64)> {
    let (a, b) = (*x.series(a)?.last()?, *x.series(b)?.last()?);
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

/// `(close - SMA(n)) / ATR(14)`.
pub fn trend_atr(x: &Inputs, n: usize) -> Option<f64> {
    let c = x.close;
    let m = ind::sma(c, n)?;
    let a = ind::atr(x.high, x.low, c, TREND_ATR)?;
    let last = *c.last()?;
    (a > 0.0).then(|| (last - m) / a)
}

/// Percentile (0..100) of today's `n`-day realized volatility among the last
/// [`VOL_RANK_DAYS`] days' values (ties count as at or below).
pub fn vol_pct(c: &[f64], n: usize) -> Option<f64> {
    let need = n + VOL_RANK_DAYS;
    if n < 2 || c.len() < need + 1 {
        return None;
    }
    let w = &c[c.len() - need - 1..];
    let r: Vec<f64> = w
        .windows(2)
        .map(|p| {
            if p[0] > 0.0 && p[1] > 0.0 {
                (p[1] / p[0]).ln()
            } else {
                f64::NAN
            }
        })
        .collect();
    if r.iter().any(|v| !v.is_finite()) {
        return None;
    }
    // Rolling variance of n returns ending at each of the last VOL_RANK_DAYS returns.
    let (mut s, mut s2) = (0.0, 0.0);
    for v in &r[..n] {
        s += v;
        s2 += v * v;
    }
    let nf = n as f64;
    let var = |s: f64, s2: f64| ((s2 - s * s / nf) / (nf - 1.0)).max(0.0);
    let mut vols = Vec::with_capacity(VOL_RANK_DAYS);
    vols.push(var(s, s2));
    for k in n..r.len() {
        s += r[k] - r[k - n];
        s2 += r[k] * r[k] - r[k - n] * r[k - n];
        vols.push(var(s, s2));
    }
    let now = *vols.last()?;
    let ranked = &vols[vols.len() - VOL_RANK_DAYS..];
    let at_or_below = ranked.iter().filter(|v| **v <= now * (1.0 + 1e-12)).count();
    Some(at_or_below as f64 / VOL_RANK_DAYS as f64 * 100.0)
}

/// Percent below the highest close of the last `n` bars (0 at a new high).
pub fn drawdown(c: &[f64], n: usize) -> Option<f64> {
    let h = ind::highest(c, n)?;
    let last = *c.last()?;
    (h > 0.0).then(|| (1.0 - last / h).max(0.0) * 100.0)
}

/// The four risk-on signals of [`Src::RiskScore`]: `(name, on)` (`None` = cannot be read).
pub fn score_parts(x: &Inputs, trend_n: usize) -> [(&'static str, Option<bool>); 4] {
    let trend = ind::sma(x.close, trend_n)
        .and_then(|m| x.close.last().map(|c| *c > m))
        .filter(|_| trend_n > 0);
    let term = last2(x, VIX_TERM)
        .filter(|(_, b)| *b > 0.0)
        .map(|(a, b)| a < b);
    let credit = ratio_vs_avg(x, CREDIT, SCORE_AVG).map(|v| v > 0.0);
    let breadth = ratio_vs_avg(x, BREADTH, SCORE_AVG).map(|v| v > 0.0);
    [
        ("trend", trend),
        ("VIX term", term),
        ("credit", credit),
        ("breadth", breadth),
    ]
}

/// Value of a market-condition operand (`None` = not one, or not enough data).
pub(crate) fn eval(src: Src, n: usize, x: &Inputs) -> Option<f64> {
    match src {
        Src::VixTerm => last2(x, VIX_TERM)
            .filter(|(_, b)| *b > 0.0)
            .map(|(a, b)| a / b),
        Src::Credit => ratio_vs_avg(x, CREDIT, n),
        Src::Curve => last2(x, CURVE).map(|(a, b)| a - b),
        Src::Breadth => ratio_vs_avg(x, BREADTH, n),
        Src::TrendAtr => trend_atr(x, n),
        Src::VolPct => vol_pct(x.close, n),
        Src::Drawdown => drawdown(x.close, n),
        Src::RiskScore => {
            let parts = score_parts(x, n);
            parts
                .iter()
                .try_fold(0.0, |acc, (_, on)| on.map(|on| acc + f64::from(on as u8)))
        }
        _ => None,
    }
}

/// `trend yes, VIX term yes, credit no, breadth -` for a risk-score fact.
pub(crate) fn score_detail(x: &Inputs, n: usize) -> String {
    score_parts(x, n)
        .iter()
        .map(|(name, on)| {
            format!(
                "{name} {}",
                match on {
                    Some(true) => "yes",
                    Some(false) => "no",
                    None => "-",
                }
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Day number of a unix time.
fn day(t: i64) -> i64 {
    t.div_euclid(86_400)
}

/// Days of the bars an allocating blend or a live trace reads (positive OHLC and adjusted
/// close, sorted, one per timestamp): the same filter as their adjusted series.
pub fn bar_days(bars: &[Bar]) -> Vec<i64> {
    let mut v: Vec<&Bar> = bars
        .iter()
        .filter(|b| {
            [b.high, b.low, b.close, b.adj_close]
                .iter()
                .all(|x| x.is_finite() && *x > 0.0)
        })
        .collect();
    v.sort_by_key(|b| b.t);
    v.dedup_by_key(|b| b.t);
    v.iter().map(|b| day(b.t)).collect()
}

/// Closes of `bars` (adjusted where given) by day, sorted.
pub(crate) fn closes(bars: &[Bar]) -> Vec<(i64, f64)> {
    let mut v: Vec<(i64, f64)> = bars
        .iter()
        .filter_map(|b| {
            let c = if b.adj_close.is_finite() && b.adj_close > 0.0 {
                b.adj_close
            } else {
                b.close
            };
            (c.is_finite() && c > 0.0).then(|| (day(b.t), c))
        })
        .collect();
    v.sort_by_key(|x| x.0);
    v.dedup_by_key(|x| x.0);
    v
}

/// `bars`' closes aligned to `days`: the last close on or before each day, NaN before the first.
pub fn align(days: &[i64], bars: &[Bar]) -> Vec<f64> {
    let v = closes(bars);
    let (mut p, mut last) = (0, f64::NAN);
    days.iter()
        .map(|d| {
            while p < v.len() && v[p].0 <= *d {
                last = v[p].1;
                p += 1;
            }
            last
        })
        .collect()
}

/// Each of `syms` found in `data`, aligned to `days`.
pub fn aux_for_days<S: AsRef<str>>(
    days: &[i64],
    syms: &[S],
    data: &HashMap<String, Vec<Bar>>,
) -> Aux {
    syms.iter()
        .filter_map(|s| {
            let s = s.as_ref();
            data.get(s).map(|b| (s.to_string(), align(days, b)))
        })
        .collect()
}

/// Each of `syms` found in `data`, aligned to the adjusted bars of `bars` (see [`bar_days`]):
/// what a live trace passes as [`Inputs::aux`].
pub fn aux_for<S: AsRef<str>>(bars: &[Bar], syms: &[S], data: &HashMap<String, Vec<Bar>>) -> Aux {
    aux_for_days(&bar_days(bars), syms, data)
}

#[cfg(test)]
#[path = "signals_tests.rs"]
mod tests;
