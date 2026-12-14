//! Indicator series for the Charts tab. Every series has one slot per input bar
//! (`None` while the indicator warms up) so the UI can index it like the bars.
//! `shift` displaces a series on the time axis (Ichimoku spans and lagging line).

use bm_core::Bar;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

type S = Vec<Option<f64>>;

/// One indicator the user added: `kind` from [`catalog`], numeric `params` (defaults fill gaps).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndicatorSpec {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub params: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ParamInfo {
    pub name: String,
    pub default: f64,
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndicatorInfo {
    pub kind: String,
    pub name: String,
    /// Menu group: Trend, Momentum, Volatility, Volume.
    pub group: String,
    /// Drawn on the price pane (otherwise in its own pane below).
    pub overlay: bool,
    pub about: String,
    pub params: Vec<ParamInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndSeries {
    pub name: String,
    /// "line", "hist" (bars from zero), "dots" or "volume" (bars colored by candle direction).
    pub style: String,
    /// Bars to displace to the right (negative = left). Values stay aligned to the input bars.
    pub shift: i32,
    /// Index of another series in the same result: the area between the two is shaded.
    pub fill_to: Option<u32>,
    pub values: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct IndicatorResult {
    pub id: String,
    pub kind: String,
    /// Name with parameters, e.g. "RSI (14)".
    pub label: String,
    pub overlay: bool,
    pub series: Vec<IndSeries>,
    /// Horizontal reference lines (RSI 30/70 ...).
    pub levels: Vec<f64>,
    /// Fixed vertical range for bounded oscillators.
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    pub error: Option<String>,
}

struct Def {
    kind: &'static str,
    name: &'static str,
    group: &'static str,
    overlay: bool,
    about: &'static str,
    params: &'static [(&'static str, f64, f64, f64)],
}

const DEFS: &[Def] = &[
    Def { kind: "sma", name: "SMA", group: "Trend", overlay: true, about: "Simple moving average of the close.", params: &[("Period", 20.0, 1.0, 500.0)] },
    Def { kind: "ema", name: "EMA", group: "Trend", overlay: true, about: "Exponential moving average: recent bars weigh more.", params: &[("Period", 20.0, 1.0, 500.0)] },
    Def { kind: "wma", name: "WMA", group: "Trend", overlay: true, about: "Linearly weighted moving average: the newest bar weighs most.", params: &[("Period", 20.0, 1.0, 500.0)] },
    Def { kind: "vwap", name: "VWAP", group: "Trend", overlay: true, about: "Volume-weighted average price. Period 0: resets each session on intraday charts, rolling 20 bars on daily and longer.", params: &[("Period", 0.0, 0.0, 500.0)] },
    Def { kind: "ichimoku", name: "Ichimoku", group: "Trend", overlay: true, about: "Tenkan and Kijun lines, the shifted Senkou cloud and the lagging Chikou line.", params: &[("Tenkan", 9.0, 1.0, 100.0), ("Kijun", 26.0, 1.0, 200.0), ("Senkou B", 52.0, 1.0, 300.0)] },
    Def { kind: "psar", name: "Parabolic SAR", group: "Trend", overlay: true, about: "Stop-and-reverse dots that trail the trend and flip when price crosses them.", params: &[("Step", 0.02, 0.001, 1.0), ("Max", 0.2, 0.01, 1.0)] },
    Def { kind: "supertrend", name: "SuperTrend", group: "Trend", overlay: true, about: "ATR band that flips side with the trend: green below price in an uptrend, red above in a downtrend.", params: &[("Period", 10.0, 1.0, 200.0), ("Multiplier", 3.0, 0.1, 20.0)] },
    Def { kind: "bb", name: "Bollinger Bands", group: "Volatility", overlay: true, about: "Moving average with bands at N standard deviations: they widen when volatility rises.", params: &[("Period", 20.0, 2.0, 500.0), ("Std dev", 2.0, 0.1, 10.0)] },
    Def { kind: "keltner", name: "Keltner Channel", group: "Volatility", overlay: true, about: "EMA with bands at a multiple of ATR.", params: &[("EMA", 20.0, 1.0, 500.0), ("ATR", 10.0, 1.0, 200.0), ("Multiplier", 2.0, 0.1, 20.0)] },
    Def { kind: "donchian", name: "Donchian Channel", group: "Volatility", overlay: true, about: "Highest high and lowest low of the last N bars.", params: &[("Period", 20.0, 1.0, 500.0)] },
    Def { kind: "rsi", name: "RSI", group: "Momentum", overlay: false, about: "Relative strength index (Wilder): above 70 is stretched up, below 30 stretched down.", params: &[("Period", 14.0, 2.0, 200.0)] },
    Def { kind: "macd", name: "MACD", group: "Momentum", overlay: false, about: "Fast EMA minus slow EMA, its signal line and the histogram between them.", params: &[("Fast", 12.0, 1.0, 200.0), ("Slow", 26.0, 2.0, 400.0), ("Signal", 9.0, 1.0, 100.0)] },
    Def { kind: "stoch", name: "Stochastic", group: "Momentum", overlay: false, about: "Where the close sits inside the last N bars' range (%K) and its average (%D).", params: &[("%K", 14.0, 1.0, 200.0), ("Smooth", 3.0, 1.0, 50.0), ("%D", 3.0, 1.0, 50.0)] },
    Def { kind: "stochrsi", name: "Stoch RSI", group: "Momentum", overlay: false, about: "Stochastic of the RSI: reacts faster than RSI itself.", params: &[("RSI", 14.0, 2.0, 200.0), ("Stoch", 14.0, 2.0, 200.0), ("%K", 3.0, 1.0, 50.0), ("%D", 3.0, 1.0, 50.0)] },
    Def { kind: "cci", name: "CCI", group: "Momentum", overlay: false, about: "Commodity channel index: typical price vs its average, in mean deviations. Beyond +-100 is strong.", params: &[("Period", 20.0, 2.0, 300.0)] },
    Def { kind: "willr", name: "Williams %R", group: "Momentum", overlay: false, about: "Close vs the N-bar high, from 0 (at the high) to -100 (at the low).", params: &[("Period", 14.0, 1.0, 200.0)] },
    Def { kind: "adx", name: "ADX / DMI", group: "Momentum", overlay: false, about: "ADX measures trend strength (above 25 is a trend); +DI and -DI show its direction.", params: &[("Period", 14.0, 2.0, 100.0)] },
    Def { kind: "roc", name: "Rate of change", group: "Momentum", overlay: false, about: "Percent change over the last N bars.", params: &[("Period", 12.0, 1.0, 300.0)] },
    Def { kind: "mom", name: "Momentum", group: "Momentum", overlay: false, about: "Price change over the last N bars, in dollars.", params: &[("Period", 10.0, 1.0, 300.0)] },
    Def { kind: "atr", name: "ATR", group: "Volatility", overlay: false, about: "Average true range (Wilder): the typical bar's full range in dollars.", params: &[("Period", 14.0, 1.0, 200.0)] },
    Def { kind: "hvol", name: "Historical volatility", group: "Volatility", overlay: false, about: "Annualized standard deviation of log returns, in percent.", params: &[("Period", 20.0, 2.0, 300.0)] },
    Def { kind: "volume", name: "Volume", group: "Volume", overlay: false, about: "Shares traded per bar with a moving average.", params: &[("MA", 20.0, 1.0, 300.0)] },
    Def { kind: "obv", name: "OBV", group: "Volume", overlay: false, about: "On-balance volume: running total, adding volume on up closes and subtracting it on down closes.", params: &[] },
    Def { kind: "mfi", name: "MFI", group: "Volume", overlay: false, about: "Money flow index: a volume-weighted RSI. Above 80 overbought, below 20 oversold.", params: &[("Period", 14.0, 2.0, 200.0)] },
    Def { kind: "cmf", name: "Chaikin Money Flow", group: "Volume", overlay: false, about: "Buying vs selling pressure over N bars: above 0 means closes near the highs on volume.", params: &[("Period", 20.0, 2.0, 200.0)] },
];

pub fn catalog() -> Vec<IndicatorInfo> {
    DEFS.iter()
        .map(|d| IndicatorInfo {
            kind: d.kind.into(),
            name: d.name.into(),
            group: d.group.into(),
            overlay: d.overlay,
            about: d.about.into(),
            params: d
                .params
                .iter()
                .map(|&(name, default, min, max)| ParamInfo {
                    name: name.into(),
                    default,
                    min,
                    max,
                })
                .collect(),
        })
        .collect()
}

pub fn compute_all(bars: &[Bar], specs: &[IndicatorSpec]) -> Vec<IndicatorResult> {
    specs.iter().map(|s| compute(bars, s)).collect()
}

/// One indicator over `bars`. Unknown kinds and bad parameters return an `error` result.
pub fn compute(bars: &[Bar], spec: &IndicatorSpec) -> IndicatorResult {
    let mut out = IndicatorResult {
        id: spec.id.clone(),
        kind: spec.kind.clone(),
        label: spec.kind.clone(),
        overlay: false,
        series: vec![],
        levels: vec![],
        y_min: None,
        y_max: None,
        error: None,
    };
    let Some(def) = DEFS.iter().find(|d| d.kind == spec.kind) else {
        out.error = Some(format!("unknown indicator {}", spec.kind));
        return out;
    };
    out.overlay = def.overlay;
    let mut p = Vec::with_capacity(def.params.len());
    for (i, &(name, default, min, max)) in def.params.iter().enumerate() {
        let v = spec.params.get(i).copied().unwrap_or(default);
        if !v.is_finite() || v < min || v > max {
            out.error = Some(format!("{name} must be between {min} and {max}"));
            out.label = def.name.into();
            return out;
        }
        p.push(v);
    }
    out.label = if p.is_empty() {
        def.name.into()
    } else {
        let args: Vec<String> = p.iter().map(|v| v.to_string()).collect();
        format!("{} ({})", def.name, args.join(", "))
    };
    let k = Cols::new(bars);
    let n = |i: usize| p[i].round() as usize;
    let line = |name: &str, values: S| IndSeries {
        name: name.into(),
        style: "line".into(),
        shift: 0,
        fill_to: None,
        values,
    };
    let kind = def.kind;
    match kind {
        "sma" => out.series.push(line("SMA", sma(&k.c, n(0)))),
        "ema" => out.series.push(line("EMA", ema(&some(&k.c), n(0)))),
        "wma" => out.series.push(line("WMA", wma(&k.c, n(0)))),
        "vwap" => out.series.push(line("VWAP", vwap(bars, n(0)))),
        "bb" => {
            let (m, sd) = (sma(&k.c, n(0)), stdev(&k.c, n(0)));
            let band = |sign: f64| -> S {
                m.iter()
                    .zip(&sd)
                    .map(|(m, s)| Some((*m)? + sign * p[1] * (*s)?))
                    .collect()
            };
            let mut lo = line("Lower", band(-1.0));
            lo.fill_to = Some(0);
            out.series = vec![line("Upper", band(1.0)), line("Middle", m), lo];
        }
        "keltner" => {
            let m = ema(&some(&k.c), n(0));
            let a = atr(&k, n(1));
            let band = |sign: f64| -> S {
                m.iter()
                    .zip(&a)
                    .map(|(m, a)| Some((*m)? + sign * p[2] * (*a)?))
                    .collect()
            };
            let mut lo = line("Lower", band(-1.0));
            lo.fill_to = Some(0);
            out.series = vec![line("Upper", band(1.0)), line("Middle", m), lo];
        }
        "donchian" => {
            let (hh, ll) = (highest(&k.h, n(0)), lowest(&k.l, n(0)));
            let mid = hh
                .iter()
                .zip(&ll)
                .map(|(a, b)| Some((*a)? + (*b)?).map(|x| x / 2.0))
                .collect();
            let mut lo = line("Lower", ll);
            lo.fill_to = Some(0);
            out.series = vec![line("Upper", hh), line("Middle", mid), lo];
        }
        "ichimoku" => {
            let mid = |len: usize| -> S {
                highest(&k.h, len)
                    .iter()
                    .zip(lowest(&k.l, len).iter())
                    .map(|(a, b)| Some(((*a)? + (*b)?) / 2.0))
                    .collect()
            };
            let (tenkan, kijun, sb) = (mid(n(0)), mid(n(1)), mid(n(2)));
            let sa: S = tenkan
                .iter()
                .zip(&kijun)
                .map(|(a, b)| Some(((*a)? + (*b)?) / 2.0))
                .collect();
            let shift = n(1) as i32;
            let mut span_a = line("Senkou A", sa);
            span_a.shift = shift;
            let mut span_b = line("Senkou B", sb);
            span_b.shift = shift;
            span_b.fill_to = Some(2);
            let mut chikou = line("Chikou", some(&k.c));
            chikou.shift = -shift;
            out.series = vec![
                line("Tenkan", tenkan),
                line("Kijun", kijun),
                span_a,
                span_b,
                chikou,
            ];
        }
        "psar" => out.series.push(IndSeries {
            style: "dots".into(),
            ..line("SAR", psar(&k, p[0], p[1]))
        }),
        "supertrend" => {
            let (up, down) = supertrend(&k, n(0), p[1]);
            out.series = vec![line("Up", up), line("Down", down)];
        }
        "rsi" => {
            out.series.push(line("RSI", rsi(&k.c, n(0))));
            (out.levels, out.y_min, out.y_max) = (vec![30.0, 70.0], Some(0.0), Some(100.0));
        }
        "macd" => {
            let (f, s) = (ema(&some(&k.c), n(0)), ema(&some(&k.c), n(1)));
            let m: S = f.iter().zip(&s).map(|(a, b)| Some((*a)? - (*b)?)).collect();
            let sig = ema(&m, n(2));
            let hist: S = m
                .iter()
                .zip(&sig)
                .map(|(a, b)| Some((*a)? - (*b)?))
                .collect();
            out.series = vec![
                IndSeries {
                    style: "hist".into(),
                    ..line("Histogram", hist)
                },
                line("MACD", m),
                line("Signal", sig),
            ];
            out.levels = vec![0.0];
        }
        "stoch" => {
            let raw = stoch_raw(&k.c, &k.h, &k.l, n(0));
            let kk = sma_opt(&raw, n(1));
            let d = sma_opt(&kk, n(2));
            out.series = vec![line("%K", kk), line("%D", d)];
            (out.levels, out.y_min, out.y_max) = (vec![20.0, 80.0], Some(0.0), Some(100.0));
        }
        "stochrsi" => {
            let r = rsi(&k.c, n(0));
            let raw = stoch_raw_opt(&r, n(1));
            let kk = sma_opt(&raw, n(2));
            let d = sma_opt(&kk, n(3));
            out.series = vec![line("%K", kk), line("%D", d)];
            (out.levels, out.y_min, out.y_max) = (vec![20.0, 80.0], Some(0.0), Some(100.0));
        }
        "cci" => {
            out.series.push(line("CCI", cci(&k, n(0))));
            out.levels = vec![-100.0, 100.0];
        }
        "willr" => {
            let (hh, ll) = (highest(&k.h, n(0)), lowest(&k.l, n(0)));
            let v = (0..k.len())
                .map(|i| {
                    let (h, l) = (hh[i]?, ll[i]?);
                    Some(if h > l {
                        (h - k.c[i]) / (h - l) * -100.0
                    } else {
                        -50.0
                    })
                })
                .collect();
            out.series.push(line("%R", v));
            (out.levels, out.y_min, out.y_max) = (vec![-20.0, -80.0], Some(-100.0), Some(0.0));
        }
        "adx" => {
            let (adx, pdi, mdi) = adx(&k, n(0));
            out.series = vec![line("ADX", adx), line("+DI", pdi), line("-DI", mdi)];
            out.levels = vec![25.0];
        }
        "roc" => {
            let l = n(0);
            let v = (0..k.len())
                .map(|i| (i >= l && k.c[i - l] != 0.0).then(|| (k.c[i] / k.c[i - l] - 1.0) * 100.0))
                .collect();
            out.series.push(line("ROC %", v));
            out.levels = vec![0.0];
        }
        "mom" => {
            let l = n(0);
            let v = (0..k.len())
                .map(|i| (i >= l).then(|| k.c[i] - k.c[i - l]))
                .collect();
            out.series.push(line("Momentum", v));
            out.levels = vec![0.0];
        }
        "atr" => out.series.push(line("ATR", atr(&k, n(0)))),
        "hvol" => out
            .series
            .push(line("HV %", hvol(&k.c, n(0), bars_per_year(bars)))),
        "volume" => {
            out.series = vec![
                IndSeries {
                    style: "volume".into(),
                    ..line("Volume", some(&k.v))
                },
                line("MA", sma(&k.v, n(0))),
            ];
        }
        "obv" => {
            let mut acc = 0.0;
            let v = (0..k.len())
                .map(|i| {
                    if i > 0 {
                        acc += match k.c[i].partial_cmp(&k.c[i - 1]) {
                            Some(std::cmp::Ordering::Greater) => k.v[i],
                            Some(std::cmp::Ordering::Less) => -k.v[i],
                            _ => 0.0,
                        };
                    }
                    Some(acc)
                })
                .collect();
            out.series.push(line("OBV", v));
        }
        "mfi" => {
            out.series.push(line("MFI", mfi(&k, n(0))));
            (out.levels, out.y_min, out.y_max) = (vec![20.0, 80.0], Some(0.0), Some(100.0));
        }
        "cmf" => {
            out.series.push(IndSeries {
                style: "hist".into(),
                ..line("CMF", cmf(&k, n(0)))
            });
            (out.levels, out.y_min, out.y_max) = (vec![0.0], Some(-1.0), Some(1.0));
        }
        _ => unreachable!("every DEFS kind is handled"),
    }
    out
}

/// Bars per year, from the median bar spacing (daily 252, weekly 52, monthly 12, intraday by
/// the 6.5 hour US session). Used to annualize volatility, Sharpe and Sortino.
pub fn bars_per_year(bars: &[Bar]) -> f64 {
    let mut dt: Vec<i64> = bars
        .windows(2)
        .map(|w| w[1].t - w[0].t)
        .filter(|d| *d > 0)
        .collect();
    if dt.is_empty() {
        return 252.0;
    }
    dt.sort_unstable();
    let m = dt[dt.len() / 2] as f64;
    if m >= 25.0 * 86_400.0 {
        12.0
    } else if m >= 5.0 * 86_400.0 {
        52.0
    } else if m >= 20.0 * 3600.0 {
        252.0
    } else {
        252.0 * (23_400.0 / m).max(1.0)
    }
}

// ------------------------------------------------------------------ columns and helpers

struct Cols {
    h: Vec<f64>,
    l: Vec<f64>,
    c: Vec<f64>,
    v: Vec<f64>,
}

impl Cols {
    fn new(bars: &[Bar]) -> Self {
        Cols {
            h: bars.iter().map(|b| b.high).collect(),
            l: bars.iter().map(|b| b.low).collect(),
            c: bars.iter().map(|b| b.close).collect(),
            v: bars.iter().map(|b| b.volume).collect(),
        }
    }
    fn len(&self) -> usize {
        self.c.len()
    }
    fn tp(&self, i: usize) -> f64 {
        (self.h[i] + self.l[i] + self.c[i]) / 3.0
    }
    fn tr(&self, i: usize) -> f64 {
        let r = self.h[i] - self.l[i];
        if i == 0 {
            r
        } else {
            r.max((self.h[i] - self.c[i - 1]).abs())
                .max((self.l[i] - self.c[i - 1]).abs())
        }
    }
}

fn some(x: &[f64]) -> S {
    x.iter().map(|v| Some(*v)).collect()
}

fn sma(x: &[f64], n: usize) -> S {
    sma_opt(&some(x), n)
}

/// Rolling mean; a slot is `None` while the window holds a gap.
fn sma_opt(x: &[Option<f64>], n: usize) -> S {
    (0..x.len())
        .map(|i| {
            if i + 1 < n {
                return None;
            }
            let w = &x[i + 1 - n..=i];
            w.iter()
                .try_fold(0.0, |a, v| v.map(|v| a + v))
                .map(|s| s / n as f64)
        })
        .collect()
}

fn wma(x: &[f64], n: usize) -> S {
    let den = (n * (n + 1)) as f64 / 2.0;
    (0..x.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                x[i + 1 - n..=i]
                    .iter()
                    .enumerate()
                    .map(|(k, v)| v * (k + 1) as f64)
                    .sum::<f64>()
                    / den
            })
        })
        .collect()
}

/// EMA seeded with the SMA of the first `n` defined values (as TradingView and most
/// platforms do); gaps before the first value are skipped.
fn ema(x: &[Option<f64>], n: usize) -> S {
    recursive(x, n, 2.0 / (n as f64 + 1.0))
}

/// Wilder smoothing (alpha 1/n), same seeding as [`ema`].
fn wilder(x: &[Option<f64>], n: usize) -> S {
    recursive(x, n, 1.0 / n as f64)
}

fn recursive(x: &[Option<f64>], n: usize, alpha: f64) -> S {
    let mut out: S = vec![None; x.len()];
    let Some(first) = x.iter().position(|v| v.is_some()) else {
        return out;
    };
    let seed_end = first + n;
    if seed_end > x.len() || x[first..seed_end].iter().any(|v| v.is_none()) {
        return out;
    }
    let mut prev = x[first..seed_end].iter().flatten().sum::<f64>() / n as f64;
    out[seed_end - 1] = Some(prev);
    for i in seed_end..x.len() {
        if let Some(v) = x[i] {
            prev = prev + alpha * (v - prev);
            out[i] = Some(prev);
        }
    }
    out
}

fn stdev(x: &[f64], n: usize) -> S {
    (0..x.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                let w = &x[i + 1 - n..=i];
                let m = w.iter().sum::<f64>() / n as f64;
                (w.iter().map(|v| (v - m).powi(2)).sum::<f64>() / n as f64).sqrt()
            })
        })
        .collect()
}

fn highest(x: &[f64], n: usize) -> S {
    (0..x.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                x[i + 1 - n..=i]
                    .iter()
                    .cloned()
                    .fold(f64::NEG_INFINITY, f64::max)
            })
        })
        .collect()
}

fn lowest(x: &[f64], n: usize) -> S {
    (0..x.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                x[i + 1 - n..=i]
                    .iter()
                    .cloned()
                    .fold(f64::INFINITY, f64::min)
            })
        })
        .collect()
}

fn atr(k: &Cols, n: usize) -> S {
    // The first bar has no previous close; Wilder starts the true range at bar 1.
    let tr: S = (0..k.len()).map(|i| (i > 0).then(|| k.tr(i))).collect();
    wilder(&tr, n)
}

fn rsi(c: &[f64], n: usize) -> S {
    let gain: S = (0..c.len())
        .map(|i| (i > 0).then(|| (c[i] - c[i - 1]).max(0.0)))
        .collect();
    let loss: S = (0..c.len())
        .map(|i| (i > 0).then(|| (c[i - 1] - c[i]).max(0.0)))
        .collect();
    let (g, l) = (wilder(&gain, n), wilder(&loss, n));
    g.iter()
        .zip(&l)
        .map(|(g, l)| {
            let (g, l) = ((*g)?, (*l)?);
            Some(if l == 0.0 {
                if g == 0.0 {
                    50.0
                } else {
                    100.0
                }
            } else {
                100.0 - 100.0 / (1.0 + g / l)
            })
        })
        .collect()
}

fn stoch_raw(c: &[f64], h: &[f64], l: &[f64], n: usize) -> S {
    let (hh, ll) = (highest(h, n), lowest(l, n));
    (0..c.len())
        .map(|i| {
            let (a, b) = (hh[i]?, ll[i]?);
            Some(if a > b {
                (c[i] - b) / (a - b) * 100.0
            } else {
                50.0
            })
        })
        .collect()
}

/// Stochastic of an already-gappy series (Stoch RSI).
fn stoch_raw_opt(x: &[Option<f64>], n: usize) -> S {
    (0..x.len())
        .map(|i| {
            if i + 1 < n {
                return None;
            }
            let w: Option<Vec<f64>> = x[i + 1 - n..=i].iter().cloned().collect();
            let w = w?;
            let (hi, lo) = (
                w.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
                w.iter().cloned().fold(f64::INFINITY, f64::min),
            );
            Some(if hi > lo {
                (w[n - 1] - lo) / (hi - lo) * 100.0
            } else {
                50.0
            })
        })
        .collect()
}

fn cci(k: &Cols, n: usize) -> S {
    let tp: Vec<f64> = (0..k.len()).map(|i| k.tp(i)).collect();
    (0..k.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                let w = &tp[i + 1 - n..=i];
                let m = w.iter().sum::<f64>() / n as f64;
                let md = w.iter().map(|v| (v - m).abs()).sum::<f64>() / n as f64;
                if md == 0.0 {
                    0.0
                } else {
                    (tp[i] - m) / (0.015 * md)
                }
            })
        })
        .collect()
}

fn adx(k: &Cols, n: usize) -> (S, S, S) {
    let len = k.len();
    let first = len.min(1);
    let (mut pdm, mut mdm, mut tr): (S, S, S) =
        (vec![None; first], vec![None; first], vec![None; first]);
    for i in 1..len {
        let (up, down) = (k.h[i] - k.h[i - 1], k.l[i - 1] - k.l[i]);
        pdm.push(Some(if up > down && up > 0.0 { up } else { 0.0 }));
        mdm.push(Some(if down > up && down > 0.0 { down } else { 0.0 }));
        tr.push(Some(k.tr(i)));
    }
    let (spdm, smdm, str_) = (wilder(&pdm, n), wilder(&mdm, n), wilder(&tr, n));
    let di = |s: &S| -> S {
        s.iter()
            .zip(&str_)
            .map(|(a, t)| match ((*a)?, (*t)?) {
                (_, 0.0) => Some(0.0),
                (a, t) => Some(100.0 * a / t),
            })
            .collect()
    };
    let (pdi, mdi) = (di(&spdm), di(&smdm));
    let dx: S = pdi
        .iter()
        .zip(&mdi)
        .map(|(a, b)| {
            let (a, b) = ((*a)?, (*b)?);
            Some(if a + b == 0.0 {
                0.0
            } else {
                100.0 * (a - b).abs() / (a + b)
            })
        })
        .collect();
    (wilder(&dx, n), pdi, mdi)
}

fn mfi(k: &Cols, n: usize) -> S {
    let len = k.len();
    (0..len)
        .map(|i| {
            if i < n {
                return None;
            }
            let (mut pos, mut neg) = (0.0, 0.0);
            for j in i + 1 - n..=i {
                let flow = k.tp(j) * k.v[j];
                if k.tp(j) > k.tp(j - 1) {
                    pos += flow;
                } else if k.tp(j) < k.tp(j - 1) {
                    neg += flow;
                }
            }
            Some(if neg == 0.0 {
                if pos == 0.0 {
                    50.0
                } else {
                    100.0
                }
            } else {
                100.0 - 100.0 / (1.0 + pos / neg)
            })
        })
        .collect()
}

fn cmf(k: &Cols, n: usize) -> S {
    let mfv: Vec<f64> = (0..k.len())
        .map(|i| {
            let r = k.h[i] - k.l[i];
            if r == 0.0 {
                0.0
            } else {
                ((k.c[i] - k.l[i]) - (k.h[i] - k.c[i])) / r * k.v[i]
            }
        })
        .collect();
    (0..k.len())
        .map(|i| {
            (i + 1 >= n).then(|| {
                let vol: f64 = k.v[i + 1 - n..=i].iter().sum();
                if vol == 0.0 {
                    0.0
                } else {
                    mfv[i + 1 - n..=i].iter().sum::<f64>() / vol
                }
            })
        })
        .collect()
}

fn hvol(c: &[f64], n: usize, ppy: f64) -> S {
    let r: Vec<f64> = (0..c.len())
        .map(|i| {
            if i > 0 && c[i] > 0.0 && c[i - 1] > 0.0 {
                (c[i] / c[i - 1]).ln()
            } else {
                0.0
            }
        })
        .collect();
    (0..c.len())
        .map(|i| {
            (i >= n).then(|| {
                let w = &r[i + 1 - n..=i];
                let m = w.iter().sum::<f64>() / n as f64;
                let var = w.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n as f64 - 1.0);
                var.sqrt() * ppy.sqrt() * 100.0
            })
        })
        .collect()
}

fn vwap(bars: &[Bar], period: usize) -> S {
    let intraday = bars_per_year(bars) > 300.0;
    let roll = if period > 0 {
        period
    } else if intraday {
        0
    } else {
        20
    };
    let tpv: Vec<f64> = bars
        .iter()
        .map(|b| (b.high + b.low + b.close) / 3.0 * b.volume)
        .collect();
    let mut out = Vec::with_capacity(bars.len());
    let (mut cum_pv, mut cum_v) = (0.0, 0.0);
    for i in 0..bars.len() {
        if roll > 0 {
            if i + 1 < roll {
                out.push(None);
                continue;
            }
            let (pv, v) = (
                tpv[i + 1 - roll..=i].iter().sum::<f64>(),
                bars[i + 1 - roll..=i].iter().map(|b| b.volume).sum::<f64>(),
            );
            out.push((v > 0.0).then(|| pv / v));
        } else {
            if i > 0 && bars[i].t.div_euclid(86_400) != bars[i - 1].t.div_euclid(86_400) {
                (cum_pv, cum_v) = (0.0, 0.0);
            }
            cum_pv += tpv[i];
            cum_v += bars[i].volume;
            out.push((cum_v > 0.0).then(|| cum_pv / cum_v));
        }
    }
    out
}

fn psar(k: &Cols, step: f64, max: f64) -> S {
    let n = k.len();
    let mut out: S = vec![None; n];
    if n < 2 {
        return out;
    }
    let mut up = k.c[1] >= k.c[0];
    let mut sar = if up { k.l[0] } else { k.h[0] };
    let mut ep = if up { k.h[0] } else { k.l[0] };
    let mut af = step;
    out[0] = Some(sar);
    #[allow(clippy::needless_range_loop)] // reads i-1 and i-2 alongside out[i]
    for i in 1..n {
        let mut s = sar + af * (ep - sar);
        if up {
            s = s.min(k.l[i - 1]);
            if i >= 2 {
                s = s.min(k.l[i - 2]);
            }
            if k.l[i] < s {
                (up, s, ep, af) = (false, ep, k.l[i], step);
            } else if k.h[i] > ep {
                (ep, af) = (k.h[i], (af + step).min(max));
            }
        } else {
            s = s.max(k.h[i - 1]);
            if i >= 2 {
                s = s.max(k.h[i - 2]);
            }
            if k.h[i] > s {
                (up, s, ep, af) = (true, ep, k.h[i], step);
            } else if k.l[i] < ep {
                (ep, af) = (k.l[i], (af + step).min(max));
            }
        }
        sar = s;
        out[i] = Some(s);
    }
    out
}

/// (uptrend line, downtrend line); each is `None` while the other trend is active.
fn supertrend(k: &Cols, n: usize, mult: f64) -> (S, S) {
    let a = atr(k, n);
    let len = k.len();
    let (mut up, mut down): (S, S) = (vec![None; len], vec![None; len]);
    let (mut fub, mut flb, mut trend_up) = (0.0, 0.0, true);
    let mut started = false;
    for i in 0..len {
        let Some(a) = a[i] else { continue };
        let hl2 = (k.h[i] + k.l[i]) / 2.0;
        let (ub, lb) = (hl2 + mult * a, hl2 - mult * a);
        if !started {
            (fub, flb, trend_up, started) = (ub, lb, k.c[i] >= hl2, true);
        } else {
            let (pu, pl) = (fub, flb);
            fub = if ub < pu || k.c[i - 1] > pu { ub } else { pu };
            flb = if lb > pl || k.c[i - 1] < pl { lb } else { pl };
            if !trend_up && k.c[i] > pu {
                trend_up = true;
            } else if trend_up && k.c[i] < pl {
                trend_up = false;
            }
        }
        if trend_up {
            up[i] = Some(flb);
        } else {
            down[i] = Some(fub);
        }
    }
    (up, down)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(t: i64, o: f64, h: f64, l: f64, c: f64, v: f64) -> Bar {
        Bar {
            t,
            open: o,
            high: h,
            low: l,
            close: c,
            adj_close: c,
            volume: v,
        }
    }
    fn closes(c: &[f64]) -> Vec<Bar> {
        c.iter()
            .enumerate()
            .map(|(i, &c)| bar(i as i64 * 86_400, c, c, c, c, 100.0))
            .collect()
    }
    fn spec(kind: &str, params: &[f64]) -> IndicatorSpec {
        IndicatorSpec {
            id: "x".into(),
            kind: kind.into(),
            params: params.to_vec(),
        }
    }
    fn run(bars: &[Bar], kind: &str, params: &[f64]) -> IndicatorResult {
        let r = compute(bars, &spec(kind, params));
        assert!(r.error.is_none(), "{:?}", r.error);
        r
    }
    fn near(a: Option<f64>, b: f64, tol: f64) {
        let a = a.expect("value");
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    /// Wilder's worked RSI example (StockCharts "RSI" chart school data).
    const WILDER: [f64; 33] = [
        44.34, 44.09, 44.15, 43.61, 44.33, 44.83, 45.10, 45.42, 45.84, 46.08, 45.89, 46.03, 45.61,
        46.28, 46.28, 46.00, 46.03, 46.41, 46.22, 45.64, 46.21, 46.25, 45.71, 46.45, 45.78, 45.35,
        44.03, 44.18, 44.22, 44.57, 43.42, 42.66, 43.13,
    ];

    #[test]
    fn rsi_matches_wilder_example() {
        let r = run(&closes(&WILDER), "rsi", &[14.0]);
        let v = &r.series[0].values;
        assert!(v[13].is_none());
        // Independent Wilder recursion over the same closes (StockCharts rounds the seed averages).
        near(v[14], 70.464, 0.001);
        near(v[15], 66.25, 0.001);
        near(v[16], 66.481, 0.001);
        near(v[32], 37.789, 0.001);
    }

    #[test]
    fn sma_ema_wma_known_values() {
        let b = closes(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
        let s = run(&b, "sma", &[3.0]).series.remove(0).values;
        assert_eq!(
            s,
            vec![None, None, Some(2.0), Some(3.0), Some(4.0), Some(5.0)]
        );
        // EMA(3): seed = mean(1,2,3) = 2, alpha 0.5.
        let e = run(&b, "ema", &[3.0]).series.remove(0).values;
        assert_eq!(e[1], None);
        assert_eq!(e[2], Some(2.0));
        assert_eq!(e[3], Some(3.0));
        assert_eq!(e[5], Some(5.0));
        // WMA(3) at bar 2: (1*1 + 2*2 + 3*3)/6.
        let w = run(&b, "wma", &[3.0]).series.remove(0).values;
        near(w[2], 14.0 / 6.0, 1e-12);
        near(w[5], (4.0 + 10.0 + 18.0) / 6.0, 1e-12);
    }

    #[test]
    fn bollinger_bands_on_a_ramp() {
        let b = closes(&[1.0, 2.0, 3.0, 4.0, 5.0]);
        let r = run(&b, "bb", &[5.0, 2.0]);
        // Population stdev of 1..5 is sqrt(2).
        near(r.series[1].values[4], 3.0, 1e-12);
        near(r.series[0].values[4], 3.0 + 2.0 * 2f64.sqrt(), 1e-12);
        near(r.series[2].values[4], 3.0 - 2.0 * 2f64.sqrt(), 1e-12);
        assert_eq!(r.series[2].fill_to, Some(0));
        assert!(r.series[0].values[3].is_none());
    }

    #[test]
    fn macd_is_fast_minus_slow_with_signal_and_histogram() {
        let c: Vec<f64> = (0..60)
            .map(|i| 100.0 + (i as f64 * 0.4).sin() * 5.0 + i as f64 * 0.1)
            .collect();
        let b = closes(&c);
        let r = run(&b, "macd", &[12.0, 26.0, 9.0]);
        let (hist, macd, sig) = (
            &r.series[0].values,
            &r.series[1].values,
            &r.series[2].values,
        );
        let (f, s) = (ema(&some(&c), 12), ema(&some(&c), 26));
        assert!(macd[24].is_none());
        near(macd[25], f[25].unwrap() - s[25].unwrap(), 1e-12);
        // Signal starts after 9 defined MACD values: 25 + 8.
        assert!(sig[32].is_none());
        let seed = (25..=33).map(|i| macd[i].unwrap()).sum::<f64>() / 9.0;
        near(sig[33], seed, 1e-9);
        near(hist[40], macd[40].unwrap() - sig[40].unwrap(), 1e-12);
    }

    #[test]
    fn stochastic_hand_computed() {
        let hs = [10.0, 11.0, 12.0, 13.0];
        let ls = [8.0, 9.0, 10.0, 11.0];
        let cs = [9.0, 10.0, 12.0, 12.0];
        let b: Vec<Bar> = (0..4)
            .map(|i| bar(i as i64 * 86_400, cs[i], hs[i], ls[i], cs[i], 1.0))
            .collect();
        let r = run(&b, "stoch", &[3.0, 1.0, 1.0]);
        // Bar 2: hh 12, ll 8, close 12 -> 100. Bar 3: hh 13, ll 9, close 12 -> 75.
        near(r.series[0].values[2], 100.0, 1e-12);
        near(r.series[0].values[3], 75.0, 1e-12);
        assert!(r.series[0].values[1].is_none());
    }

    #[test]
    fn williams_r_and_roc_and_momentum() {
        let b = closes(&[10.0, 12.0, 11.0, 15.0]);
        near(run(&b, "willr", &[3.0]).series[0].values[3], 0.0, 1e-12); // close at the high
        near(run(&b, "roc", &[3.0]).series[0].values[3], 50.0, 1e-12);
        near(run(&b, "mom", &[2.0]).series[0].values[3], 3.0, 1e-12);
    }

    #[test]
    fn obv_adds_and_subtracts_volume() {
        let b = vec![
            bar(0, 1.0, 1.0, 1.0, 10.0, 100.0),
            bar(1, 1.0, 1.0, 1.0, 11.0, 50.0),
            bar(2, 1.0, 1.0, 1.0, 10.5, 30.0),
            bar(3, 1.0, 1.0, 1.0, 10.5, 70.0),
        ];
        let v = run(&b, "obv", &[]).series.remove(0).values;
        assert_eq!(v, vec![Some(0.0), Some(50.0), Some(20.0), Some(20.0)]);
    }

    #[test]
    fn cci_hand_computed() {
        // tp = close here; window (1,2,3): mean 2, mean deviation 2/3, CCI = 1 / (0.015 * 2/3) = 100.
        let b = closes(&[1.0, 2.0, 3.0]);
        near(run(&b, "cci", &[3.0]).series[0].values[2], 100.0, 1e-9);
    }

    #[test]
    fn atr_wilder_hand_computed() {
        let b = vec![
            bar(0, 10.0, 11.0, 9.0, 10.0, 1.0),
            bar(1, 10.0, 12.0, 10.0, 11.0, 1.0), // TR 2
            bar(2, 11.0, 13.0, 11.0, 12.0, 1.0), // TR 2
            bar(3, 12.0, 12.5, 10.5, 11.0, 1.0), // TR 2
            bar(4, 11.0, 14.0, 11.0, 13.0, 1.0), // TR 3 (14 - 11)
        ];
        let v = run(&b, "atr", &[3.0]).series.remove(0).values;
        assert!(v[2].is_none());
        near(v[3], 2.0, 1e-12);
        near(v[4], (2.0 * 2.0 + 3.0) / 3.0, 1e-12);
    }

    #[test]
    fn adx_strong_uptrend_has_high_adx_and_plus_di_dominates() {
        let b: Vec<Bar> = (0..60)
            .map(|i| {
                let p = 100.0 + i as f64;
                bar(i * 86_400, p, p + 1.0, p - 0.5, p + 0.5, 1.0)
            })
            .collect();
        let r = run(&b, "adx", &[14.0]);
        let (adx, pdi, mdi) = (
            &r.series[0].values,
            &r.series[1].values,
            &r.series[2].values,
        );
        assert!(pdi[40].unwrap() > 50.0 && mdi[40].unwrap() < 1.0);
        assert!(adx[55].unwrap() > 90.0, "{:?}", adx[55]);
        assert!(adx[20].is_none() || adx[26].is_none());
    }

    #[test]
    fn psar_first_values_and_flip() {
        // Rising bars: SAR starts at the first low, then moves toward the extreme by 0.02.
        let hs = [10.0, 11.0, 12.0, 13.0, 8.0];
        let ls = [9.0, 10.0, 11.0, 12.0, 7.0];
        let b: Vec<Bar> = (0..5)
            .map(|i| bar(i as i64 * 86_400, ls[i], hs[i], ls[i], hs[i], 1.0))
            .collect();
        let v = run(&b, "psar", &[0.02, 0.2]).series.remove(0).values;
        near(v[0], 9.0, 1e-12);
        // 9 + 0.02 * (10 - 9) = 9.02 is capped by the prior low (9).
        near(v[1], 9.0, 1e-12);
        // Bar 3: af has grown to 0.06 and ep is 12: 9 + 0.06 * 3.
        near(v[3], 9.18, 1e-12);
        // Bar 4 gaps below the SAR: the trend flips and SAR jumps to the prior extreme point (13).
        near(v[4], 13.0, 1e-12);
    }

    #[test]
    fn supertrend_flags_trend_side() {
        let up: Vec<Bar> = (0..40)
            .map(|i| {
                let p = 100.0 + i as f64 * 2.0;
                bar(i * 86_400, p, p + 1.0, p - 1.0, p + 0.8, 1.0)
            })
            .collect();
        let r = run(&up, "supertrend", &[10.0, 3.0]);
        assert!(r.series[0].values[39].is_some() && r.series[1].values[39].is_none());
        assert!(r.series[0].values[39].unwrap() < up[39].close);
        let dn: Vec<Bar> = (0..40)
            .map(|i| {
                let p = 200.0 - i as f64 * 2.0;
                bar(i * 86_400, p, p + 1.0, p - 1.0, p - 0.8, 1.0)
            })
            .collect();
        let r = run(&dn, "supertrend", &[10.0, 3.0]);
        assert!(r.series[1].values[39].is_some() && r.series[0].values[39].is_none());
        assert!(r.series[1].values[39].unwrap() > dn[39].close);
    }

    #[test]
    fn ichimoku_midpoints_and_shifts() {
        let b: Vec<Bar> = (0..60)
            .map(|i| {
                bar(
                    i * 86_400,
                    1.0,
                    10.0 + i as f64,
                    5.0 + i as f64,
                    7.0 + i as f64,
                    1.0,
                )
            })
            .collect();
        let r = run(&b, "ichimoku", &[9.0, 26.0, 52.0]);
        // Tenkan at bar 8 = (max high bars 0..8 + min low bars 0..8)/2 = (18 + 5)/2.
        near(r.series[0].values[8], 11.5, 1e-12);
        assert_eq!(r.series[2].shift, 26);
        assert_eq!(r.series[4].shift, -26);
        assert_eq!(r.series[3].fill_to, Some(2));
        near(r.series[4].values[10], 17.0, 1e-12);
    }

    #[test]
    fn mfi_cmf_volume_and_vwap() {
        // Every bar up: all flow positive, MFI 100. Every close at the high: CMF +1.
        let b: Vec<Bar> = (0..30)
            .map(|i| {
                bar(
                    i * 86_400,
                    1.0,
                    11.0 + i as f64,
                    9.0 + i as f64,
                    11.0 + i as f64,
                    10.0,
                )
            })
            .collect();
        near(run(&b, "mfi", &[14.0]).series[0].values[20], 100.0, 1e-9);
        near(run(&b, "cmf", &[10.0]).series[0].values[20], 1.0, 1e-9);
        let v = run(&b, "volume", &[5.0]);
        assert_eq!(v.series[0].style, "volume");
        near(v.series[1].values[10], 10.0, 1e-12);
        // Rolling 2-bar VWAP of bars with volume 1 and 3 at typical prices 10 and 20: (10 + 60) / 4.
        let w = vec![
            bar(0, 10.0, 10.0, 10.0, 10.0, 1.0),
            bar(86_400, 20.0, 20.0, 20.0, 20.0, 3.0),
        ];
        near(run(&w, "vwap", &[2.0]).series[0].values[1], 17.5, 1e-12);
    }

    #[test]
    fn vwap_resets_each_session_on_intraday_bars() {
        let day = 86_400;
        let t0 = day + 14 * 3600;
        let b = vec![
            bar(t0, 10.0, 10.0, 10.0, 10.0, 1.0),
            bar(t0 + 300, 20.0, 20.0, 20.0, 20.0, 1.0),
            bar(t0 + 600, 30.0, 30.0, 30.0, 30.0, 1.0),
            bar(t0 + day, 40.0, 40.0, 40.0, 40.0, 1.0),
        ];
        let v = run(&b, "vwap", &[0.0]).series.remove(0).values;
        near(v[2], 20.0, 1e-12);
        near(v[3], 40.0, 1e-12);
    }

    #[test]
    fn hvol_of_constant_growth_is_zero_and_keltner_donchian_shape() {
        let c: Vec<f64> = (0..30).map(|i| 100.0 * 1.01f64.powi(i)).collect();
        let b = closes(&c);
        near(run(&b, "hvol", &[20.0]).series[0].values[25], 0.0, 1e-9);
        let d = run(&b, "donchian", &[5.0]);
        near(d.series[0].values[10], c[10], 1e-12);
        near(d.series[2].values[10], c[6], 1e-12);
        let k = run(&b, "keltner", &[10.0, 5.0, 2.0]);
        assert!(k.series[0].values[20].unwrap() > k.series[2].values[20].unwrap());
    }

    #[test]
    fn stochrsi_stays_in_range() {
        let r = run(&closes(&WILDER), "stochrsi", &[5.0, 5.0, 3.0, 3.0]);
        let vals: Vec<f64> = r.series[0].values.iter().flatten().cloned().collect();
        assert!(!vals.is_empty() && vals.iter().all(|v| (0.0..=100.0).contains(v)));
    }

    #[test]
    fn bad_input_gives_error_results_not_panics() {
        let b = closes(&[1.0, 2.0]);
        assert!(compute(&b, &spec("nope", &[])).error.is_some());
        assert!(compute(&b, &spec("sma", &[0.0])).error.is_some());
        assert!(compute(&b, &spec("sma", &[f64::NAN])).error.is_some());
        for d in catalog() {
            let r = compute(&b, &spec(&d.kind, &[]));
            assert!(r.error.is_none(), "{}", d.kind);
            assert!(
                r.series.iter().all(|s| s.values.len() == b.len()),
                "{}",
                d.kind
            );
            assert_eq!(
                compute(&[], &spec(&d.kind, &[]))
                    .series
                    .iter()
                    .map(|s| s.values.len())
                    .sum::<usize>(),
                0
            );
        }
    }

    #[test]
    fn bars_per_year_from_spacing() {
        assert_eq!(bars_per_year(&closes(&[1.0, 2.0, 3.0])), 252.0);
        let five: Vec<Bar> = (0..5)
            .map(|i| bar(i * 300, 1.0, 1.0, 1.0, 1.0, 1.0))
            .collect();
        assert_eq!(bars_per_year(&five), 252.0 * 78.0);
    }
}
