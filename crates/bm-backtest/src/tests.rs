use super::*;
use std::collections::HashMap;

// ------------------------------------------------------------ synthetic data

struct Lcg(u64);
impl Lcg {
    fn uniform(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Approximately N(0,1).
    fn gauss(&mut self) -> f64 {
        (0..12).map(|_| self.uniform()).sum::<f64>() - 6.0
    }
}

/// 2010-01-04 (a Monday) as days since the epoch.
const START_DAY: i64 = 14_613;

fn weekday_stamps(n: usize) -> Vec<i64> {
    let mut out = Vec::new();
    let mut day = START_DAY;
    while out.len() < n {
        if (day + 4).rem_euclid(7) % 6 != 0 {
            out.push(day * 86_400 + 14 * 3600 + 1800);
        }
        day += 1;
    }
    out
}

/// Deterministic random-walk bars; `adj_close` differs from `close` (dividend-style drift).
fn synth(seed: u64, n: usize, drift: f64, vol: f64, start: f64) -> Vec<Bar> {
    let mut rng = Lcg(seed.wrapping_mul(2_654_435_761) + 17);
    let mut prev = start;
    weekday_stamps(n)
        .into_iter()
        .enumerate()
        .map(|(k, t)| {
            let open = prev * (1.0 + 0.002 * rng.gauss());
            let close = open * (1.0 + drift + vol * rng.gauss());
            let high = open.max(close) * (1.0 + 0.003 * rng.uniform());
            let low = open.min(close) * (1.0 - 0.003 * rng.uniform());
            prev = close;
            Bar {
                t,
                open,
                high,
                low,
                close,
                adj_close: close * (0.7 + 0.3 * k as f64 / n as f64),
                volume: 1e6,
            }
        })
        .collect()
}

fn index_series(seed: u64, n: usize, level: f64, spread: f64) -> Vec<Bar> {
    let mut rng = Lcg(seed);
    let mut x = level;
    weekday_stamps(n)
        .into_iter()
        .map(|t| {
            x = (x + 0.05 * (level - x) + spread * rng.gauss()).max(level * 0.3);
            Bar {
                t,
                open: x,
                high: x,
                low: x,
                close: x,
                adj_close: x,
                volume: 0.0,
            }
        })
        .collect()
}

fn market(n: usize) -> HashMap<String, Vec<Bar>> {
    let mut m = HashMap::new();
    let mut seed = 1;
    let mut all: Vec<String> = catalog()
        .iter()
        .flat_map(|i| i.required_symbols.clone())
        .collect();
    all.sort();
    all.dedup();
    for s in all {
        seed += 1;
        let (drift, vol) = match s.as_str() {
            "TLT" | "IEF" | "AGG" | "SHY" => (0.0001, 0.005),
            "GLD" | "DBC" => (0.0002, 0.011),
            _ => (0.0004, 0.011),
        };
        m.insert(s, synth(seed, n, drift, vol, 100.0 + seed as f64));
    }
    m.insert("^VIX".into(), index_series(7, n, 18.0, 1.0));
    m.insert("^IRX".into(), index_series(8, n, 2.0, 0.02));
    m
}

fn truncate(data: &HashMap<String, Vec<Bar>>, n: usize) -> HashMap<String, Vec<Bar>> {
    data.iter()
        .map(|(k, v)| (k.clone(), v[..n].to_vec()))
        .collect()
}

fn req(id: &str) -> BacktestRequest {
    BacktestRequest {
        strategy: id.into(),
        ..BacktestRequest::default()
    }
}

fn assert_finite(m: &Metrics, who: &str) {
    for (name, v) in [
        ("total_return", m.total_return),
        ("cagr", m.cagr),
        ("vol", m.vol),
        ("sharpe", m.sharpe),
        ("sortino", m.sortino),
        ("max_drawdown", m.max_drawdown),
        ("calmar", m.calmar),
        ("exposure", m.exposure),
    ] {
        assert!(v.is_finite(), "{who}: {name} = {v}");
    }
    for v in [m.win_rate, m.profit_factor].into_iter().flatten() {
        assert!(v.is_finite(), "{who}: ratio = {v}");
    }
    assert!(
        (0.0..=1.0).contains(&m.exposure),
        "{who}: exposure {}",
        m.exposure
    );
}

// ------------------------------------------------------------ catalog

#[test]
fn catalog_entries_are_well_formed() {
    let cat = catalog();
    assert!(cat.len() >= 20, "catalog has {} strategies", cat.len());
    let mut ids: Vec<_> = cat.iter().map(|i| i.id.clone()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), cat.len(), "duplicate ids");
    for i in &cat {
        assert!(
            !i.name.is_empty() && !i.citation.is_empty() && !i.description.is_empty(),
            "{}",
            i.id
        );
        assert!(!i.required_symbols.is_empty(), "{}", i.id);
        assert!(
            i.min_symbols as usize <= i.required_symbols.len(),
            "{}",
            i.id
        );
        assert!(
            i.required_symbols.len() <= i.max_symbols as usize,
            "{}",
            i.id
        );
        assert_eq!(
            i.synthetic_options,
            i.category == StrategyCategory::Options,
            "{}",
            i.id
        );
        for p in &i.params {
            assert!(
                p.min <= p.default && p.default <= p.max,
                "{}.{}",
                i.id,
                p.key
            );
        }
    }
    let options = cat
        .iter()
        .filter(|i| i.category == StrategyCategory::Options)
        .count();
    assert!(options >= 5 && cat.len() - options >= 10);
}

#[test]
fn every_catalog_strategy_runs_with_finite_metrics() {
    let data = market(2500);
    for info in catalog() {
        let r = run(&req(&info.id), &data).unwrap_or_else(|e| panic!("{}: {e}", info.id));
        assert_finite(&r.metrics, &info.id);
        assert_finite(&r.benchmark_metrics, &format!("{} benchmark", info.id));
        assert_eq!(r.t.len(), r.equity.len(), "{}", info.id);
        assert_eq!(r.t.len(), r.benchmark.len(), "{}", info.id);
        assert_eq!(r.t.len(), r.drawdown.len(), "{}", info.id);
        assert!(
            r.equity.iter().all(|e| e.is_finite() && *e > 0.0),
            "{}: bad equity",
            info.id
        );
        assert_eq!(r.equity[0], 100_000.0, "{}", info.id);
        assert_eq!(r.benchmark[0], 100_000.0, "{}", info.id);
        assert_eq!(r.benchmark_symbol, "SPY");
        assert_eq!(
            r.synthetic_option_prices,
            info.category == StrategyCategory::Options,
            "{}",
            info.id
        );
        assert_eq!(r.metrics.trades as usize, r.trades.len());
        assert!(
            r.trades
                .iter()
                .all(|t| t.pnl.is_finite() && t.ret.is_finite()),
            "{}",
            info.id
        );
        if info.category == StrategyCategory::Options {
            assert!(!r.notes.is_empty());
            assert!(r.metrics.trades > 0, "{} made no option trades", info.id);
        }
    }
}

#[test]
fn custom_symbols_and_date_range() {
    let data = market(1500);
    let mut r = req("golden_cross");
    r.symbols = vec!["TLT".into()];
    let res = run(&r, &data).unwrap();
    assert_eq!(res.symbols, vec!["TLT".to_string()]);

    let cut = data["SPY"][600].t;
    let mut r = req("buy_hold");
    r.start = Some(cut);
    let res = run(&r, &data).unwrap();
    assert_eq!(res.t[0], cut);
    assert_eq!(res.t.len(), 900);
}

#[test]
fn bad_requests_are_rejected() {
    let data = market(300);
    assert!(matches!(
        run(&req("nope"), &data),
        Err(BacktestError::UnknownStrategy(_))
    ));
    let mut r = req("golden_cross");
    r.params.insert("fast".into(), 1.0);
    assert!(matches!(
        run(&r, &data),
        Err(BacktestError::InvalidParam { .. })
    ));
    r.params.clear();
    r.params.insert("bogus".into(), 1.0);
    assert!(matches!(
        run(&r, &data),
        Err(BacktestError::InvalidParam { .. })
    ));
    let mut r = req("buy_hold");
    r.symbols = vec!["ZZZZ".into()];
    assert!(matches!(run(&r, &data), Err(BacktestError::MissingData(_))));
    let mut r = req("sixty_forty");
    r.symbols = vec!["SPY".into()];
    assert!(run(&r, &data).is_err());
}

#[test]
fn request_and_result_serialize() {
    let data = market(400);
    let mut r = req("rsi2");
    r.params.insert("rsi_entry".into(), 15.0);
    let back: BacktestRequest = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
    assert_eq!(back, r);
    let partial: BacktestRequest = serde_json::from_str(r#"{"strategy":"buy_hold"}"#).unwrap();
    assert_eq!(partial.initial_cash, 100_000.0);
    let res = run(&r, &data).unwrap();
    let json = serde_json::to_string(&res).unwrap();
    let back: BacktestResult = serde_json::from_str(&json).unwrap();
    assert_eq!(back.equity.len(), res.equity.len());
}

// ------------------------------------------------------------ no look-ahead

/// Reads everything `BarContext` offers and records what it saw.
struct Probe {
    seen: Vec<(usize, usize, f64)>,
}
impl Strategy for Probe {
    fn info(&self) -> StrategyInfo {
        StrategyInfo {
            id: "probe".into(),
            name: "probe".into(),
            category: StrategyCategory::Equity,
            citation: "-".into(),
            description: "-".into(),
            params: vec![],
            required_symbols: vec!["SPY".into()],
            optional_symbols: vec![],
            min_symbols: 1,
            max_symbols: 1,
            synthetic_options: false,
        }
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let b = ctx.bars("SPY");
        self.seen.push((ctx.i, b.len(), b.last()));
        assert_eq!(b.t.last().copied(), Some(ctx.t));
        // Asking for an unknown or future-looking series must not leak anything.
        assert!(ctx.bars("NOPE").is_empty());
    }
}

#[test]
fn strategy_only_sees_bars_up_to_now() {
    let data = market(400);
    let mut probe = Probe { seen: vec![] };
    run_strategy(&req("probe"), &mut probe, &["SPY".to_string()], &data).unwrap();
    assert_eq!(probe.seen.len(), 400);
    for (i, len, last) in &probe.seen {
        assert_eq!(*len, i + 1, "bar {i} exposed {len} bars");
        let b = &data["SPY"][*i];
        assert!(
            (last - b.adj_close).abs() < 1e-9,
            "bar {i} last close is not that bar's adj close"
        );
    }
}

/// Changing every bar after `n` must not change anything computed up to `n`.
#[test]
fn future_bars_cannot_change_past_results() {
    let data = market(1200);
    let cut = 900;
    let mut poisoned = data.clone();
    for (sym, bars) in poisoned.iter_mut() {
        if sym.starts_with('^') {
            continue;
        }
        for b in &mut bars[cut..] {
            b.open *= 3.0;
            b.high *= 5.0;
            b.low *= 0.1;
            b.close *= 0.2;
            b.adj_close *= 0.2;
        }
    }
    for info in catalog() {
        let a = run(&req(&info.id), &data).unwrap();
        let b = run(&req(&info.id), &poisoned).unwrap();
        // Equity at bar k depends on fills up to k, which depend on signals up to k-1.
        for k in 0..cut {
            assert_eq!(
                a.equity[k], b.equity[k],
                "{}: equity differs at bar {k} after poisoning bars >= {cut}",
                info.id
            );
        }
    }
}

#[test]
fn truncating_the_data_does_not_change_the_past() {
    let data = market(1200);
    // Cut on a month boundary: the trading calendar (days left in the month) is
    // knowable in advance, but a month sliced in half by the cut is not.
    let t = &data["SPY"];
    let cut = (800..t.len())
        .find(|&k| crate::indicators::month_key(t[k].t) != crate::indicators::month_key(t[k - 1].t))
        .unwrap();
    let short = truncate(&data, cut);
    for info in catalog() {
        let a = run(&req(&info.id), &data).unwrap();
        let b = run(&req(&info.id), &short).unwrap();
        assert_eq!(b.equity.len(), cut);
        for k in 0..cut {
            assert_eq!(a.equity[k], b.equity[k], "{}: bar {k}", info.id);
        }
    }
}

#[test]
fn signal_at_close_fills_at_next_open() {
    struct BuyOnBarFive;
    impl Strategy for BuyOnBarFive {
        fn info(&self) -> StrategyInfo {
            Probe { seen: vec![] }.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            if ctx.i == 5 {
                ctx.set_weight("SPY", 1.0);
            }
        }
    }
    let data = market(50);
    let mut r = req("probe");
    r.slippage_bps = 0.0;
    let res = run_strategy(&r, &mut BuyOnBarFive, &["SPY".to_string()], &data).unwrap();
    // Flat in cash (2% default yield) through the signal bar's close.
    for (k, e) in res.equity[..=5].iter().enumerate() {
        assert!((e - 100_000.0).abs() < 100.0, "bar {k}: {e}");
    }
    let f = |b: &Bar| b.adj_close / b.close;
    let bars = &data["SPY"];
    let fill = bars[6].open * f(&bars[6]);
    let cash_before = res.equity[5] * (1.0 + 0.02 / 252.0);
    let shares = cash_before / fill;
    let expect = shares * bars[6].adj_close;
    assert!(
        (res.equity[6] - expect).abs() < 1e-6 * expect,
        "equity[6] {} vs {}",
        res.equity[6],
        expect
    );
}

// ------------------------------------------------------------ costs and metrics

#[test]
fn costs_reduce_returns() {
    let data = market(800);
    let base = run(&req("tsmom"), &data).unwrap();
    let mut r = req("tsmom");
    r.slippage_bps = 25.0;
    r.commission_bps = 10.0;
    let costly = run(&r, &data).unwrap();
    assert!(costly.metrics.total_return < base.metrics.total_return);
}

#[test]
fn buy_hold_tracks_benchmark() {
    let data = market(800);
    let mut r = req("buy_hold");
    r.slippage_bps = 0.0;
    let res = run(&r, &data).unwrap();
    let (a, b) = (res.equity[799], res.benchmark[799]);
    // One day of cash interest before the fill is the only difference.
    assert!((a - b).abs() < 1e-3 * b, "{a} vs {b}");
    assert_eq!(res.metrics.trades, 1);
    assert!(res.trades[0].open);
}

#[test]
fn metrics_on_known_curves() {
    let t: Vec<i64> = (0..253).map(|k| k * 86_400).collect();
    let rf = vec![0.0; 253];
    // Exactly +1%/day: no drawdown, no downside.
    let up: Vec<f64> = (0..253).map(|k| 100.0 * 1.01f64.powi(k)).collect();
    let m = metrics::compute(&up, &rf, &t, &[], 1.0);
    assert!((m.total_return - (1.01f64.powi(252) - 1.0)).abs() < 1e-9);
    assert_eq!(m.max_drawdown, 0.0);
    assert_eq!(m.calmar, 0.0);
    assert_eq!(m.sortino, 0.0);
    assert!(m.win_rate.is_none() && m.profit_factor.is_none());

    // 100 -> 110 -> 99 -> 120: max drawdown 10%.
    let e = [100.0, 110.0, 99.0, 120.0];
    let t4: Vec<i64> = (0..4).map(|k| k * 86_400).collect();
    let trades = [
        TradeRecord {
            symbol: "X".into(),
            label: "long".into(),
            entry_t: 0,
            exit_t: 1,
            pnl: 30.0,
            ret: 0.3,
            open: false,
        },
        TradeRecord {
            symbol: "X".into(),
            label: "long".into(),
            entry_t: 1,
            exit_t: 2,
            pnl: -10.0,
            ret: -0.1,
            open: false,
        },
    ];
    let m = metrics::compute(&e, &[0.0; 4], &t4, &trades, 0.5);
    assert!((m.max_drawdown - 0.1).abs() < 1e-12);
    assert_eq!(m.win_rate, Some(0.5));
    assert_eq!(m.profit_factor, Some(3.0));
    assert_eq!(m.trades, 2);
    assert!(m.sortino > 0.0 && m.sharpe > 0.0);
}

// ------------------------------------------------------------ options

#[test]
fn covered_call_and_spreads_book_premium() {
    let data = market(1500);
    let cc = run(&req("covered_call"), &data).unwrap();
    assert!(cc.trades.iter().any(|t| t.label == "cc"));
    let ic = run(&req("iron_condor"), &data).unwrap();
    let closed: Vec<_> = ic
        .trades
        .iter()
        .filter(|t| t.label == "ic" && !t.open)
        .collect();
    assert!(closed.len() > 5);
    // Risk is capped at 2% of equity per trade plus costs, so no single trade loses more than ~3%.
    for t in &closed {
        assert!(t.ret > -1.5 && t.ret < 1.0, "iron condor return {}", t.ret);
    }
    assert!(ic.equity.iter().cloned().fold(f64::MAX, f64::min) > 60_000.0);
}

#[test]
fn vix_series_changes_option_pricing() {
    let data = market(800);
    let with = run(&req("covered_call"), &data).unwrap();
    let mut no_vix = data.clone();
    no_vix.remove("^VIX");
    let without = run(&req("covered_call"), &no_vix).unwrap();
    assert_ne!(with.equity.last(), without.equity.last());
}

/// A stock that triples then collapses: the cash-settled short calls lose all the way up. The
/// account has no margin, so cash may never stay negative and equity must stay positive.
#[test]
fn covered_call_and_collar_never_run_negative_cash_or_equity() {
    let n = 700;
    let mut px = 100.0;
    let bars: Vec<Bar> = weekday_stamps(n)
        .into_iter()
        .enumerate()
        .map(|(k, t)| {
            px *= if k < 350 { 1.0032 } else { 0.984 };
            Bar {
                t,
                open: px,
                high: px,
                low: px,
                close: px,
                adj_close: px,
                volume: 1e6,
            }
        })
        .collect();
    let mut data = HashMap::from([("XYZ".to_string(), bars)]);
    data.insert("^VIX".into(), index_series(7, n, 25.0, 0.5));
    for id in ["covered_call", "collar", "protective_put"] {
        let mut r = req(id);
        r.symbols = vec!["XYZ".into()];
        let res = run(&r, &data).unwrap();
        let low = res.equity.iter().cloned().fold(f64::MAX, f64::min);
        assert!(low > 0.0, "{id}: equity fell to {low}");
        assert!(
            res.metrics.max_drawdown < 1.0,
            "{id}: drawdown {}",
            res.metrics.max_drawdown
        );
        for t in res.trades.iter().filter(|t| t.label != "long") {
            assert!(t.ret.abs() < 1e3, "{id}: trade return {} (risk ~ 0)", t.ret);
        }
    }
}

mod source_tests {
    use crate::{catalog, source_files, strategy_span};

    #[test]
    fn every_source_file_is_compiled_in() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut on_disk = Vec::new();
        let mut stack = vec![std::path::PathBuf::from(dir)];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let rel = p
                        .strip_prefix(dir)
                        .unwrap()
                        .to_string_lossy()
                        .replace(std::path::MAIN_SEPARATOR, "/");
                    on_disk.push(format!("crates/bm-backtest/src/{rel}"));
                }
            }
        }
        let listed: Vec<String> = source_files().into_iter().map(|f| f.path).collect();
        for f in &on_disk {
            assert!(listed.contains(f), "{f} is not in source::FILES");
        }
    }

    #[test]
    fn every_strategy_has_a_code_span() {
        let files = source_files();
        for s in catalog() {
            let span = strategy_span(&s.id).unwrap_or_else(|| panic!("no span for {}", s.id));
            assert!(span.start_line < span.end_line, "{}", s.id);
            let text = &files.iter().find(|f| f.path == span.path).unwrap().text;
            let body: Vec<&str> = text.lines().collect();
            let section = body[span.start_line as usize - 1..span.end_line as usize].join("\n");
            assert!(section.contains(&format!("id: \"{}\"", s.id)), "{}", s.id);
            // The section must not swallow a neighbouring strategy.
            assert_eq!(
                section.matches("id: \"").count(),
                1,
                "{} span covers several strategies",
                s.id
            );
        }
        assert!(strategy_span("no_such_strategy").is_none());
    }
}
