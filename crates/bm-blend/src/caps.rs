//! Concentration caps for allocating blends.
//!
//! An ALLOCATE may carry [`Caps`]: at most `max_per_symbol` of the blend's money in sleeves
//! trading one underlying (leveraged ETFs count as their index: TQQQ is QQQ) and at most
//! `max_per_sector` in one sector of a small explicit map ([`sector`]: semis, tech, broad
//! index, bonds, commodities; anything else is `other`, which is not a sector and has no
//! sector cap). A sleeve on several symbols counts an equal part on each; a sleeve whose
//! symbols are not known counts as `broad`. After the node's weighting, shares over a cap are
//! trimmed and the excess goes pro rata to sleeves with room under every cap, repeated until
//! stable; what no sleeve can take stays in cash ([`apply`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::SleeveSpec;

/// Concentration caps of an ALLOCATE, as shares of the blend's money (0 = no cap).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(default)]
pub struct Caps {
    /// Most money in sleeves trading one underlying symbol, 0..1 (0 = no cap).
    pub max_per_symbol: f64,
    /// Most money in one sector ([`sector`]), 0..1 (0 = no cap).
    pub max_per_sector: f64,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            max_per_symbol: 0.25,
            max_per_sector: 0.40,
        }
    }
}

impl Caps {
    pub fn check(&self) -> Result<(), String> {
        for (x, what) in [
            (self.max_per_symbol, "per-symbol"),
            (self.max_per_sector, "per-sector"),
        ] {
            if !x.is_finite() || !(x == 0.0 || (0.01..=1.0).contains(&x)) {
                return Err(format!(
                    "a {what} cap is 1% to 100% of the blend (0 = no cap)"
                ));
            }
        }
        Ok(())
    }

    /// True when either cap is on.
    pub fn is_on(&self) -> bool {
        self.max_per_symbol > 0.0 || self.max_per_sector > 0.0
    }

    /// `caps: 25% per symbol, 40% per sector`.
    pub fn text(&self) -> String {
        let mut v = Vec::new();
        if self.max_per_symbol > 0.0 {
            v.push(format!("{:.0}% per symbol", self.max_per_symbol * 100.0));
        }
        if self.max_per_sector > 0.0 {
            v.push(format!("{:.0}% per sector", self.max_per_sector * 100.0));
        }
        if v.is_empty() {
            "no caps".into()
        } else {
            format!("caps: {}", v.join(", "))
        }
    }
}

/// The underlying a symbol trades: leveraged index ETFs count as their index ETF.
pub fn underlying(symbol: &str) -> String {
    let s = symbol.trim().to_uppercase();
    match s.as_str() {
        "TQQQ" | "QLD" => "QQQ".into(),
        "UPRO" | "SSO" | "SPXL" => "SPY".into(),
        "SOXL" => "SOXX".into(),
        "TNA" => "IWM".into(),
        "TECL" => "XLK".into(),
        "TMF" | "UBT" => "TLT".into(),
        "UGL" => "GLD".into(),
        _ => s,
    }
}

/// Sector of a symbol: `semis`, `tech`, `broad` (broad index), `bonds`, `commodities`, or
/// `other` (not in the map; no sector cap).
pub fn sector(symbol: &str) -> &'static str {
    match symbol.trim().to_uppercase().as_str() {
        "NVDA" | "AMD" | "MU" | "AVGO" | "TSM" | "SMH" | "SOXL" | "SOXX" | "INTC" | "QCOM" => {
            "semis"
        }
        "AAPL" | "MSFT" | "GOOGL" | "GOOG" | "META" | "AMZN" | "NFLX" | "ORCL" | "CRM" | "ADBE"
        | "XLK" | "VGT" | "TECL" => "tech",
        "SPY" | "QQQ" | "IWM" | "DIA" | "VOO" | "VTI" | "RSP" | "MDY" | "EFA" | "EEM" | "VEA"
        | "VWO" | "ACWI" | "TQQQ" | "QLD" | "UPRO" | "SSO" | "SPXL" | "TNA" => "broad",
        "TLT" | "IEF" | "SHY" | "BND" | "AGG" | "LQD" | "HYG" | "TIP" | "BIL" | "SHV" | "GOVT"
        | "EDV" | "ZROZ" | "VGLT" | "TMF" | "UBT" => "bonds",
        "GLD" | "IAU" | "SLV" | "DBC" | "PDBC" | "GSG" | "USO" | "UNG" | "DBA" | "UGL" => {
            "commodities"
        }
        _ => "other",
    }
}

/// Where one sleeve's money sits: shares (summing to 1) by underlying and by sector.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Exposure {
    pub symbols: Vec<(String, f64)>,
    pub sectors: Vec<(&'static str, f64)>,
}

impl Exposure {
    /// An equal part on each traded symbol (`^` series are signals, not holdings); none known
    /// = all `broad`, with no symbol.
    pub fn of_symbols(symbols: &[String]) -> Self {
        let held: Vec<&String> = symbols.iter().filter(|s| !s.starts_with('^')).collect();
        if held.is_empty() {
            return Self {
                symbols: Vec::new(),
                sectors: vec![("broad", 1.0)],
            };
        }
        let part = 1.0 / held.len() as f64;
        let mut e = Self::default();
        for s in held {
            let u = underlying(s);
            match e.symbols.iter_mut().find(|x| x.0 == u) {
                Some(x) => x.1 += part,
                None => e.symbols.push((u, part)),
            }
            let sec = sector(s);
            match e.sectors.iter_mut().find(|x| x.0 == sec) {
                Some(x) => x.1 += part,
                None => e.sectors.push((sec, part)),
            }
        }
        e
    }

    /// A sleeve's exposure: its own symbols, or its strategy's default symbols from the
    /// catalog (unknown strategy = `broad`).
    pub fn of(s: &SleeveSpec) -> Self {
        if !s.symbols.is_empty() {
            return Self::of_symbols(&s.symbols);
        }
        let params: std::collections::HashMap<String, f64> =
            s.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        match bm_backtest::strategy(&s.strategy, &params) {
            Ok((info, _)) => Self::of_symbols(&info.required_symbols),
            Err(_) => Self::of_symbols(&[]),
        }
    }
}

/// Exposure of each sleeve, by [`Exposure::of`].
pub fn exposures(sleeves: &[SleeveSpec]) -> Vec<Exposure> {
    sleeves.iter().map(Exposure::of).collect()
}

/// Shares of `w` (one per sleeve) with `caps` applied: a group (underlying or sector) over its
/// cap has its sleeves trimmed in proportion, and the trimmed money goes pro rata to sleeves
/// held with room under every cap they touch, repeated until stable. Money no sleeve can take
/// stays in cash, so the sum never grows. A sleeve without an exposure counts as `broad`.
pub fn apply(w: &[f64], exposure: &[Exposure], caps: &Caps) -> Vec<f64> {
    let broad = Exposure::of_symbols(&[]);
    // Groups: (cap, members as (sleeve, share of the sleeve)).
    let mut groups: Vec<(f64, Vec<(usize, f64)>)> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let mut add = |key: String, cap: f64, i: usize, part: f64| {
        let g = match keys.iter().position(|k| *k == key) {
            Some(g) => g,
            None => {
                keys.push(key);
                groups.push((cap, Vec::new()));
                groups.len() - 1
            }
        };
        groups[g].1.push((i, part));
    };
    for (i, wi) in w.iter().enumerate() {
        if *wi <= 0.0 {
            continue;
        }
        let e = exposure.get(i).unwrap_or(&broad);
        if caps.max_per_symbol > 0.0 {
            for (s, p) in &e.symbols {
                add(format!("symbol:{s}"), caps.max_per_symbol, i, *p);
            }
        }
        if caps.max_per_sector > 0.0 {
            for (s, p) in e.sectors.iter().filter(|x| x.0 != "other") {
                add(format!("sector:{s}"), caps.max_per_sector, i, *p);
            }
        }
    }
    let mut w = w.to_vec();
    if groups.is_empty() {
        return w;
    }
    const EPS: f64 = 1e-12;
    let load = |w: &[f64]| -> Vec<f64> {
        groups
            .iter()
            .map(|(_, m)| m.iter().map(|(i, p)| w[*i] * p).sum())
            .collect()
    };
    // Trim every group over its cap; returns the money taken out.
    let trim = |w: &mut Vec<f64>| -> f64 {
        let e = load(w);
        let mut scale = vec![1.0f64; w.len()];
        for ((cap, m), x) in groups.iter().zip(&e) {
            if *x > cap + EPS {
                for (i, _) in m {
                    scale[*i] = scale[*i].min(cap / x);
                }
            }
        }
        let mut cut = 0.0;
        for (wi, s) in w.iter_mut().zip(&scale) {
            cut += *wi * (1.0 - s);
            *wi *= s;
        }
        cut
    };
    for _ in 0..200 {
        let excess = trim(&mut w);
        if excess <= EPS {
            break;
        }
        let e = load(&w);
        let mut full = vec![false; w.len()];
        for ((cap, m), x) in groups.iter().zip(&e) {
            if *x >= cap - 1e-9 {
                for (i, _) in m {
                    full[*i] = true;
                }
            }
        }
        let room: f64 = (0..w.len()).filter(|&i| !full[i]).map(|i| w[i]).sum();
        if room <= EPS {
            break;
        }
        for i in 0..w.len() {
            if !full[i] {
                w[i] += excess * w[i] / room;
            }
        }
    }
    // Whatever the loop left, the caps hold.
    trim(&mut w);
    w
}

#[cfg(test)]
#[path = "caps_tests.rs"]
mod tests;
