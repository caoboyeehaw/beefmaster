//! The strategy catalog. Each entry is a `Def`: a `StrategyInfo` plus a builder.

mod aggressive;
pub(crate) mod allocation;
pub(crate) mod consensus;
mod crashaware;
mod diversifiers;
mod ensemble;
mod equity;
/// Generated rules (`gen_0001`...): built by `resolve`, not listed in `catalog()`.
pub(crate) mod generated;
pub(crate) mod guard;
pub(crate) mod leverage;
/// Round 28: residual, risk-managed, dynamic and frog-in-the-pan stock momentum.
mod momentum;
pub(crate) mod optaggr;
mod options;
pub(crate) mod reversion;
mod riskmanaged;
mod rotation;
mod spreads;
mod timing;
mod volcarry;

use crate::engine::{Params, Strategy};
use crate::types::{BacktestError, ParamSpec, Result, StrategyCategory, StrategyInfo};
use std::collections::HashMap;

pub(crate) struct Def {
    pub info: fn() -> StrategyInfo,
    pub build: fn(Params) -> Box<dyn Strategy>,
}

pub(crate) fn defs() -> Vec<Def> {
    let mut d = equity::defs();
    d.extend(timing::defs());
    d.extend(rotation::defs());
    d.extend(options::defs());
    d.extend(spreads::defs());
    d.extend(aggressive::defs());
    d.extend(riskmanaged::defs());
    d.extend(diversifiers::defs());
    d.extend(crashaware::defs());
    d.extend(consensus::defs());
    d.extend(leverage::defs());
    d.extend(allocation::defs());
    d.extend(volcarry::defs());
    d.extend(momentum::defs());
    d.extend(ensemble::defs());
    d.extend(reversion::defs());
    d.extend(optaggr::defs());
    d
}

pub(crate) fn p(key: &str, label: &str, default: f64, min: f64, max: f64) -> ParamSpec {
    ParamSpec {
        key: key.into(),
        label: label.into(),
        default,
        min,
        max,
    }
}

/// Builder for catalog entries: `(id, name, citation, description)`.
pub(crate) struct Meta {
    pub id: &'static str,
    pub name: &'static str,
    pub citation: &'static str,
    pub description: &'static str,
}

pub(crate) fn equity_info(
    m: Meta,
    params: Vec<ParamSpec>,
    symbols: &[&str],
    min_max: (u32, u32),
) -> StrategyInfo {
    make_info(m, StrategyCategory::Equity, params, symbols, min_max)
}

/// Declare extra index series (`^VIX`, `^VIX3M`) the strategy reads when they are supplied.
pub(crate) fn with_aux(mut info: StrategyInfo, extra: &[&str]) -> StrategyInfo {
    for e in extra {
        if !info.optional_symbols.iter().any(|s| s == e) {
            info.optional_symbols.push((*e).to_string());
        }
    }
    info
}

pub(crate) fn options_info(m: Meta, params: Vec<ParamSpec>) -> StrategyInfo {
    make_info(m, StrategyCategory::Options, params, &["SPY"], (1, 1))
}

pub(crate) fn make_info(
    m: Meta,
    category: StrategyCategory,
    params: Vec<ParamSpec>,
    symbols: &[&str],
    (min_symbols, max_symbols): (u32, u32),
) -> StrategyInfo {
    let options = category == StrategyCategory::Options;
    StrategyInfo {
        id: m.id.into(),
        name: m.name.into(),
        category,
        citation: m.citation.into(),
        description: m.description.into(),
        params,
        required_symbols: symbols.iter().map(|s| s.to_string()).collect(),
        optional_symbols: if options {
            vec!["^VIX".into(), "^IRX".into()]
        } else {
            vec!["^IRX".into()]
        },
        min_symbols,
        max_symbols,
        synthetic_options: options,
    }
}

/// The ceiling on a short-vol fund's share of equity in the round-28 rules.
#[cfg(test)]
pub(crate) fn volcarry_hard_cap() -> f64 {
    volcarry::SHORT_VOL_HARD_CAP
}

pub fn catalog() -> Vec<StrategyInfo> {
    defs().iter().map(|d| (d.info)()).collect()
}

/// Validate `overrides` against the strategy's parameter specs and merge with defaults.
pub(crate) fn resolve(
    id: &str,
    overrides: &HashMap<String, f64>,
) -> Result<(StrategyInfo, Box<dyn Strategy>)> {
    // The catalog first, then the generated rules (by id or label): a catalog id always wins.
    let Some(def) = defs().into_iter().find(|d| (d.info)().id == id) else {
        let spec = generated::spec_by_id(id)
            .ok_or_else(|| BacktestError::UnknownStrategy(id.to_string()))?;
        if let Some(k) = overrides.keys().next() {
            return Err(BacktestError::InvalidParam {
                key: k.clone(),
                reason: "unknown parameter".into(),
            });
        }
        return Ok((spec.info(), Box::new(spec.build())));
    };
    let info = (def.info)();
    if let Some(k) = overrides
        .keys()
        .find(|k| !info.params.iter().any(|p| &p.key == *k))
    {
        return Err(BacktestError::InvalidParam {
            key: k.clone(),
            reason: "unknown parameter".into(),
        });
    }
    let mut values = HashMap::new();
    for spec in &info.params {
        let v = overrides.get(&spec.key).copied().unwrap_or(spec.default);
        if !v.is_finite() || v < spec.min || v > spec.max {
            return Err(BacktestError::InvalidParam {
                key: spec.key.clone(),
                reason: format!("{v} is outside [{}, {}]", spec.min, spec.max),
            });
        }
        values.insert(spec.key.clone(), v);
    }
    Ok((info, (def.build)(Params(values))))
}
