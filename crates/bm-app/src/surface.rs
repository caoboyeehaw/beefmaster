//! `option_surface`: a grid of a strategy's value (or one Greek) over underlying price x days
//! to expiry, priced with `bm-options` (European BSM). Feeds the Education 3D visualizer; the
//! UI never prices anything itself.

use bm_options::{price, Greeks, OptionRight, PricingInput, Style, DAYS_PER_YEAR};
use serde::{Deserialize, Serialize};

const MAX_LEGS: usize = 8;
const MAX_AXIS: usize = 121;

/// One leg. `right = null` is the underlying itself (`qty` shares, strike ignored); otherwise an
/// option. `qty` is signed units per share of the strategy (+1 long, -1 short).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SurfaceLeg {
    pub right: Option<OptionRight>,
    #[serde(default)]
    pub strike: f64,
    pub qty: f64,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Metric {
    /// Net strategy value per share.
    Value,
    /// Value minus the net cost of opening at `spot` with `days_max` days left.
    Pnl,
    Delta,
    Gamma,
    /// Per calendar day.
    Theta,
    /// Per 1 vol point.
    Vega,
    /// Per 1% rate.
    Rho,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SurfaceRequest {
    pub legs: Vec<SurfaceLeg>,
    pub spot: f64,
    pub vol: f64,
    #[serde(default = "default_rate")]
    pub rate: f64,
    #[serde(default)]
    pub div: f64,
    pub metric: Metric,
    /// Spot axis spans `spot * (1 - spot_span)` to `spot * (1 + spot_span)`.
    #[serde(default = "default_span")]
    pub spot_span: f64,
    /// Days axis spans `days_min` to `days_max`.
    pub days_max: f64,
    #[serde(default)]
    pub days_min: f64,
    #[serde(default = "default_n")]
    pub nx: usize,
    #[serde(default = "default_n")]
    pub nt: usize,
}

fn default_rate() -> f64 {
    0.04
}
fn default_span() -> f64 {
    0.3
}
fn default_n() -> usize {
    41
}

#[derive(Debug, Serialize)]
pub struct Surface {
    pub metric: Metric,
    pub spots: Vec<f64>,
    pub days: Vec<f64>,
    /// `z[t][x]`: value at `days[t]` days left and `spots[x]`.
    pub z: Vec<Vec<f64>>,
    pub min: f64,
    pub max: f64,
    /// Net cost to open at `spot` with `days_max` days left (negative = net credit).
    pub entry: f64,
}

impl Serialize for Metric {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(match self {
            Metric::Value => "value",
            Metric::Pnl => "pnl",
            Metric::Delta => "delta",
            Metric::Gamma => "gamma",
            Metric::Theta => "theta",
            Metric::Vega => "vega",
            Metric::Rho => "rho",
        })
    }
}

fn net(legs: &[SurfaceLeg], spot: f64, days: f64, r: &SurfaceRequest) -> Greeks {
    let mut g = Greeks::default();
    for l in legs {
        let x = match l.right {
            Some(right) => price(&PricingInput {
                spot,
                strike: l.strike,
                t_years: days / DAYS_PER_YEAR,
                rate: r.rate,
                div_yield: r.div,
                vol: r.vol,
                right,
                style: Style::European,
            }),
            None => Greeks {
                price: spot,
                delta: 1.0,
                ..Greeks::default()
            },
        };
        g.price += l.qty * x.price;
        g.delta += l.qty * x.delta;
        g.gamma += l.qty * x.gamma;
        g.theta += l.qty * x.theta;
        g.vega += l.qty * x.vega;
        g.rho += l.qty * x.rho;
    }
    g
}

fn linspace(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64)
        .collect()
}

pub fn surface(r: &SurfaceRequest) -> Result<Surface, String> {
    if r.legs.is_empty() || r.legs.len() > MAX_LEGS {
        return Err(format!("legs: need 1..={MAX_LEGS}"));
    }
    if r.legs.iter().any(|l| {
        !(l.qty.is_finite() && (l.right.is_none() || (l.strike.is_finite() && l.strike > 0.0)))
    }) {
        return Err("legs: option strike must be > 0 and qty finite".into());
    }
    if !(r.spot.is_finite() && r.spot > 0.0) {
        return Err("spot must be > 0".into());
    }
    if !(r.vol.is_finite() && r.vol > 0.0 && r.vol <= 5.0) {
        return Err("vol must be in (0, 5]".into());
    }
    if !(r.rate.is_finite() && r.div.is_finite()) {
        return Err("rate and div must be finite".into());
    }
    if !(r.spot_span > 0.0 && r.spot_span < 1.0) {
        return Err("spot_span must be in (0, 1)".into());
    }
    if !(r.days_min >= 0.0 && r.days_max > r.days_min && r.days_max <= 3650.0) {
        return Err("days: need 0 <= days_min < days_max <= 3650".into());
    }
    if !(2..=MAX_AXIS).contains(&r.nx) || !(2..=MAX_AXIS).contains(&r.nt) {
        return Err(format!("nx and nt must be in 2..={MAX_AXIS}"));
    }
    let spots = linspace(
        r.spot * (1.0 - r.spot_span),
        r.spot * (1.0 + r.spot_span),
        r.nx,
    );
    let days = linspace(r.days_min, r.days_max, r.nt);
    let entry = net(&r.legs, r.spot, r.days_max, r).price;
    let z: Vec<Vec<f64>> = days
        .iter()
        .map(|&d| {
            spots
                .iter()
                .map(|&s| {
                    let g = net(&r.legs, s, d, r);
                    match r.metric {
                        Metric::Value => g.price,
                        Metric::Pnl => g.price - entry,
                        Metric::Delta => g.delta,
                        Metric::Gamma => g.gamma,
                        Metric::Theta => g.theta,
                        Metric::Vega => g.vega,
                        Metric::Rho => g.rho,
                    }
                })
                .collect()
        })
        .collect();
    let flat = z.iter().flatten().copied();
    let min = flat.clone().fold(f64::INFINITY, f64::min);
    let max = flat.fold(f64::NEG_INFINITY, f64::max);
    Ok(Surface {
        metric: r.metric,
        spots,
        days,
        z,
        min,
        max,
        entry,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn req(metric: &str, legs: serde_json::Value) -> SurfaceRequest {
        serde_json::from_value(json!({
            "legs": legs, "spot": 100.0, "vol": 0.25, "rate": 0.04, "metric": metric,
            "days_max": 60.0, "nx": 21, "nt": 13
        }))
        .unwrap()
    }

    fn one(right: OptionRight, strike: f64, spot: f64, days: f64) -> Greeks {
        price(&PricingInput {
            spot,
            strike,
            t_years: days / DAYS_PER_YEAR,
            rate: 0.04,
            div_yield: 0.0,
            vol: 0.25,
            right,
            style: Style::European,
        })
    }

    #[test]
    fn grid_matches_price_option_pointwise() {
        let legs = json!([
            {"right": "put", "strike": 90.0, "qty": 1.0},
            {"right": "put", "strike": 95.0, "qty": -1.0},
            {"right": "call", "strike": 105.0, "qty": -1.0},
            {"right": "call", "strike": 110.0, "qty": 1.0}
        ]);
        let s = surface(&req("value", legs.clone())).unwrap();
        assert_eq!((s.z.len(), s.z[0].len()), (13, 21));
        for (ti, xi) in [(0, 0), (4, 7), (7, 10), (12, 20), (12, 3)] {
            let (sp, d) = (s.spots[xi], s.days[ti]);
            let want = one(OptionRight::Put, 90.0, sp, d).price
                - one(OptionRight::Put, 95.0, sp, d).price
                - one(OptionRight::Call, 105.0, sp, d).price
                + one(OptionRight::Call, 110.0, sp, d).price;
            assert!((s.z[ti][xi] - want).abs() < 1e-12, "({ti},{xi})");
        }
        // A short iron condor owes 0 between the short strikes and a full wing outside.
        assert!(s.z[0].iter().all(|v| *v <= 1e-12 && *v >= -5.0 - 1e-12));
        let mid = s.z[0][s.spots.iter().position(|&x| x >= 100.0).unwrap()];
        assert!(mid.abs() < 1e-12);
        // pnl = value - entry; credit trade has negative entry.
        let p = surface(&req("pnl", legs)).unwrap();
        assert!(p.entry < 0.0);
        assert!((p.z[3][5] - (s.z[3][5] - p.entry)).abs() < 1e-12);
        assert!((p.max - (-p.entry)).abs() < 1e-9, "max profit = credit");
    }

    #[test]
    fn greeks_units_and_signs() {
        let long_call = json!([{"right": "call", "strike": 100.0, "qty": 1.0}]);
        let at = |m: &str| {
            let mut r = req(m, long_call.clone());
            r.days_min = 30.0;
            r.days_max = 60.0;
            r.nx = 21;
            r.nt = 2;
            let s = surface(&r).unwrap();
            (s.z[0][10], s.spots[10]) // spot = 100, 30 days
        };
        let g = one(OptionRight::Call, 100.0, 100.0, 30.0);
        assert!((at("delta").0 - g.delta).abs() < 1e-12);
        assert!((at("gamma").0 - g.gamma).abs() < 1e-12);
        assert!(
            (at("theta").0 - g.theta).abs() < 1e-12 && at("theta").0 < 0.0,
            "long theta < 0"
        );
        assert!((at("vega").0 - g.vega).abs() < 1e-12 && at("vega").0 > 0.0);
        assert!((at("rho").0 - g.rho).abs() < 1e-12 && at("rho").0 > 0.0);
        // Short straddle: theta positive, vega negative.
        let short = json!([
            {"right": "call", "strike": 100.0, "qty": -1.0},
            {"right": "put", "strike": 100.0, "qty": -1.0}
        ]);
        let mut r = req("theta", short.clone());
        r.days_min = 30.0;
        r.nt = 2;
        assert!(surface(&r).unwrap().z[0][10] > 0.0);
        let mut r = req("vega", short);
        r.days_min = 30.0;
        r.nt = 2;
        assert!(surface(&r).unwrap().z[0][10] < 0.0);
    }

    #[test]
    fn stock_leg_covered_call() {
        let legs = json!([
            {"right": null, "qty": 1.0},
            {"right": "call", "strike": 105.0, "qty": -1.0}
        ]);
        let s = surface(&req("pnl", legs)).unwrap();
        let c0 = one(OptionRight::Call, 105.0, 100.0, 60.0).price;
        assert!((s.entry - (100.0 - c0)).abs() < 1e-12);
        // At expiry: capped at K - entry; delta of stock + short call is < 1 before expiry.
        let top = s.z[0][20];
        assert!((top - (105.0 - s.entry)).abs() < 1e-9);
        let d = surface(&req(
            "delta",
            json!([{"right": null, "qty": 1.0}, {"right": "call", "strike": 105.0, "qty": -1.0}]),
        ))
        .unwrap();
        assert!(d.z[12][10] > 0.0 && d.z[12][10] < 1.0);
    }

    #[test]
    fn rejects_bad_input() {
        let ok = json!([{"right": "call", "strike": 100.0, "qty": 1.0}]);
        let mut r = req("value", ok.clone());
        r.vol = 0.0;
        assert!(surface(&r).is_err());
        let mut r = req("value", ok.clone());
        r.nx = 100_000;
        assert!(surface(&r).is_err());
        assert!(surface(&req("value", json!([]))).is_err());
        let mut r = req("value", ok);
        r.days_min = 70.0;
        assert!(surface(&r).is_err());
    }

    #[test]
    fn dispatch_serves_the_grid() {
        let dir = std::env::temp_dir().join(format!("bm-surface-{}", std::process::id()));
        let app = crate::AppService::open(&dir).unwrap();
        let out = app
            .dispatch(
                "option_surface",
                json!({"legs": [{"right": "call", "strike": 100.0, "qty": 1.0}], "spot": 100.0,
                       "vol": 0.2, "metric": "value", "days_max": 30.0, "nx": 5, "nt": 4}),
            )
            .unwrap();
        assert_eq!(out["metric"], "value");
        assert_eq!(out["z"].as_array().unwrap().len(), 4);
        assert!(app.dispatch("option_surface", json!({})).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
