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
    m.insert("^VIX3M".into(), index_series(9, n, 19.0, 0.6));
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

// ------------------------------------------------------------ catalog growth (S36 and later)

/// Flat-ish bars with an exact path: `px[k]` is the close, open = previous close.
fn path_bars(px: &[f64], range: f64) -> Vec<Bar> {
    weekday_stamps(px.len())
        .into_iter()
        .zip(px)
        .enumerate()
        .map(|(k, (t, &c))| {
            let open = if k == 0 { c } else { px[k - 1] };
            Bar {
                t,
                open,
                high: open.max(c) * (1.0 + range),
                low: open.min(c) * (1.0 - range),
                close: c,
                adj_close: c,
                volume: 1e6,
            }
        })
        .collect()
}

fn one_symbol(sym: &str, bars: Vec<Bar>) -> HashMap<String, Vec<Bar>> {
    HashMap::from([(sym.to_string(), bars)])
}

#[test]
fn new_strategies_are_cited_and_bounded() {
    let new = [
        "ibs_reversion",
        "double_sevens",
        "keltner_breakout",
        "kama_trend",
        "trend_ensemble",
        "vix_term_structure",
        "vix_spike_reversion",
        "vrp_timing",
        "xs_momentum",
        "high52_momentum",
        "low_vol_stocks",
        "st_reversal",
        "pairs_ratio_reversion",
        "wheel",
        "vrp_put_write",
    ];
    let cat = catalog();
    for id in new {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("19") || i.citation.contains("20"),
            "{id}: citation has no year: {}",
            i.citation
        );
    }
    for id in [
        "vix_term_structure",
        "vix_spike_reversion",
        "vrp_put_write",
        "vrp_timing",
    ] {
        let i = cat.iter().find(|i| i.id == id).unwrap();
        assert!(i.optional_symbols.iter().any(|s| s == "^VIX"), "{id}");
    }
    let t = cat.iter().find(|i| i.id == "vix_term_structure").unwrap();
    assert!(t.optional_symbols.iter().any(|s| s == "^VIX3M"));
}

#[test]
fn ibs_buys_a_weak_close_and_sells_a_strong_one() {
    // Rising market (above SMA200), then one day closing on its low, then recovery.
    let mut px: Vec<f64> = (0..260).map(|k| 100.0 + 0.2 * k as f64).collect();
    let mut bars = path_bars(&px, 0.002);
    let k = 230;
    // Close exactly on the day's low: IBS = 0.
    bars[k].low = bars[k].close;
    bars[k].high = bars[k].close + 1.0;
    px[k] = bars[k].close;
    let data = one_symbol("SPY", bars.clone());
    let mut r = req("ibs_reversion");
    r.slippage_bps = 0.0;
    let res = run(&r, &data).unwrap();
    let tr: Vec<_> = res.trades.iter().collect();
    assert!(!tr.is_empty(), "no trade after an IBS-0 close");
    let entry_bar = bars.iter().position(|b| b.t == tr[0].entry_t).unwrap();
    assert_eq!(
        entry_bar,
        k + 1,
        "fill is at the next open, not the signal close"
    );
    assert!(res.metrics.exposure < 0.5);
}

#[test]
fn trend_ensemble_scales_exposure_with_votes() {
    let mut r = req("trend_ensemble");
    r.slippage_bps = 0.0;
    r.params.insert("target_vol".into(), 0.0);
    // Long steady rise: all lookbacks vote long -> fully invested once warmed up.
    let up: Vec<f64> = (0..800).map(|k| 100.0 * 1.001f64.powi(k)).collect();
    let bars = path_bars(&up, 0.0);
    r.start = Some(bars[400].t);
    let res = run(&r, &one_symbol("SPY", bars)).unwrap();
    assert!(
        res.metrics.exposure > 0.99,
        "exposure {}",
        res.metrics.exposure
    );
    // Steady fall: no votes -> never invested.
    let down: Vec<f64> = (0..800).map(|k| 100.0 * 0.999f64.powi(k)).collect();
    let bars = path_bars(&down, 0.0);
    r.start = Some(bars[400].t);
    let res = run(&r, &one_symbol("SPY", bars)).unwrap();
    assert!(
        res.metrics.exposure < 0.01,
        "exposure {}",
        res.metrics.exposure
    );
    // The vol cap only ever scales down: a noisy uptrend holds less than the uncapped one.
    let mut rng = Lcg(3);
    let mut px = 100.0;
    let noisy: Vec<f64> = (0..800)
        .map(|_| {
            px *= 1.0 + 0.0015 + 0.02 * rng.gauss() * 0.3;
            px
        })
        .collect();
    let bars = path_bars(&noisy, 0.0);
    r.start = Some(bars[400].t);
    let free = run(&r, &one_symbol("SPY", bars.clone())).unwrap();
    r.params.insert("target_vol".into(), 0.05);
    let capped = run(&r, &one_symbol("SPY", bars)).unwrap();
    assert!(capped.metrics.vol < free.metrics.vol);
}

#[test]
fn vix_term_structure_needs_vix3m_and_follows_the_ratio() {
    let n = 300;
    let up: Vec<f64> = (0..n).map(|k| 100.0 + k as f64 * 0.1).collect();
    let mut data = one_symbol("SPY", path_bars(&up, 0.0));
    let flat = |v: f64| {
        weekday_stamps(n)
            .into_iter()
            .map(|t| Bar {
                t,
                open: v,
                high: v,
                low: v,
                close: v,
                adj_close: v,
                volume: 0.0,
            })
            .collect::<Vec<_>>()
    };
    // Without VIX3M: signal undefined, stays in cash and says so.
    data.insert("^VIX".into(), flat(15.0));
    let res = run(&req("vix_term_structure"), &data).unwrap();
    assert_eq!(res.metrics.exposure, 0.0);
    assert!(
        res.notes.iter().any(|n| n.contains("^VIX3M")),
        "{:?}",
        res.notes
    );
    // Contango (15 / 20): invested. Backwardation (25 / 20): cash.
    data.insert("^VIX3M".into(), flat(20.0));
    let calm = run(&req("vix_term_structure"), &data).unwrap();
    assert!(calm.metrics.exposure > 0.95);
    data.insert("^VIX".into(), flat(25.0));
    let stress = run(&req("vix_term_structure"), &data).unwrap();
    assert_eq!(stress.metrics.exposure, 0.0);
}

#[test]
fn vix_spike_buys_after_a_spike_only() {
    let n = 400;
    let up: Vec<f64> = (0..n).map(|k| 100.0 + k as f64 * 0.1).collect();
    let mut data = one_symbol("SPY", path_bars(&up, 0.0));
    let vix: Vec<f64> = (0..n).map(|k| if k == 300 { 30.0 } else { 15.0 }).collect();
    data.insert("^VIX".into(), path_bars(&vix, 0.0));
    let mut r = req("vix_spike_reversion");
    r.slippage_bps = 0.0;
    let res = run(&r, &data).unwrap();
    assert_eq!(res.trades.len(), 1, "{:?}", res.trades);
    let entry = data["SPY"]
        .iter()
        .position(|b| b.t == res.trades[0].entry_t)
        .unwrap();
    assert_eq!(entry, 301, "fills at the open after the spike close");
}

#[test]
fn cross_sectional_ranks_pick_the_right_names() {
    // Five stocks growing at different, steady rates; momentum must hold the fastest,
    // low-vol the quietest, 52-week-high everything at a high (ties broken by name).
    let n = 600;
    let rates = [0.0002, 0.0004, 0.0006, 0.0008, 0.0010];
    let names = ["AAA", "BBB", "CCC", "DDD", "EEE"];
    let mut data = HashMap::new();
    for (name, g) in names.iter().zip(rates) {
        let mut rng = Lcg(name.bytes().map(u64::from).sum());
        // The slowest stock is also the quietest.
        let vol = 0.002 + g * 10.0;
        let mut px = 100.0;
        let px: Vec<f64> = (0..n)
            .map(|_| {
                px *= 1.0 + g + vol * rng.gauss() * 0.3;
                px
            })
            .collect();
        data.insert(name.to_string(), path_bars(&px, 0.0));
    }
    let syms: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    let mut r = req("xs_momentum");
    r.symbols = syms.clone();
    r.params.insert("top_frac".into(), 0.2);
    r.benchmark = Some("AAA".into());
    let res = run(&r, &data).unwrap();
    let held: std::collections::BTreeSet<&str> =
        res.trades.iter().map(|t| t.symbol.as_str()).collect();
    assert!(
        held.contains("EEE"),
        "momentum never held the fastest stock: {held:?}"
    );
    assert!(
        !held.contains("AAA"),
        "momentum held the slowest stock: {held:?}"
    );

    let mut r = req("low_vol_stocks");
    r.symbols = syms;
    r.params.insert("top_frac".into(), 0.2);
    r.benchmark = Some("AAA".into());
    let res = run(&r, &data).unwrap();
    let held: std::collections::BTreeSet<&str> =
        res.trades.iter().map(|t| t.symbol.as_str()).collect();
    assert_eq!(
        held.iter().copied().collect::<Vec<_>>(),
        vec!["AAA"],
        "{held:?}"
    );
}

#[test]
fn basket_strategies_reject_too_few_symbols() {
    let data = market(400);
    for id in [
        "xs_momentum",
        "high52_momentum",
        "low_vol_stocks",
        "st_reversal",
    ] {
        let mut r = req(id);
        r.symbols = vec!["SPY".into(), "EFA".into()];
        assert!(run(&r, &data).is_err(), "{id} accepted two symbols");
    }
}

#[test]
fn pairs_buys_the_cheap_leg_and_leaves_at_the_mean() {
    let n = 400;
    // B is flat; A is flat except for a dip (A cheap vs B) that then mean-reverts.
    let b = vec![100.0; n];
    let a: Vec<f64> = (0..n)
        .map(|k| match k {
            300..=319 => 80.0,
            320.. => 100.0,
            _ => 100.0 + if k % 2 == 0 { 0.5 } else { -0.5 },
        })
        .collect();
    let mut data = one_symbol("AAA", path_bars(&a, 0.0));
    data.insert("BBB".into(), path_bars(&b, 0.0));
    let mut r = req("pairs_ratio_reversion");
    r.symbols = vec!["AAA".into(), "BBB".into()];
    r.slippage_bps = 0.0;
    r.benchmark = Some("BBB".into());
    let res = run(&r, &data).unwrap();
    assert_eq!(res.trades.len(), 1, "{:?}", res.trades);
    assert_eq!(res.trades[0].symbol, "AAA");
    assert!(
        res.trades[0].pnl > 0.0,
        "the cheap leg reverted: {:?}",
        res.trades[0]
    );
}

#[test]
fn wheel_is_assigned_then_called_away_with_real_delivery() {
    // 100 for a while (puts expire worthless), a drop through the strike (assignment),
    // a stay below (calls expire worthless, stock held), then a rally past the call
    // strike (shares called away at the strike).
    let mut rng = Lcg(5);
    let mut px = Vec::new();
    for k in 0..520 {
        let base = match k {
            0..=99 => 100.0,
            100..=129 => 100.0 - (k - 99) as f64 * 0.8,
            130..=249 => 76.0,
            250..=299 => 76.0 + (k - 249) as f64 * 0.9,
            _ => 121.0,
        };
        px.push(base * (1.0 + 0.004 * rng.gauss()));
    }
    let data = one_symbol("SPY", path_bars(&px, 0.003));
    let mut r = req("wheel");
    r.initial_cash = 1_000_000.0;
    let res = run(&r, &data).unwrap();
    let count = |l: &str| res.trades.iter().filter(|t| t.label == l).count();
    assert!(count("wheel_put") >= 3, "puts: {:?}", res.trades);
    assert!(count("wheel_call") >= 1, "calls: {:?}", res.trades);
    let stock: Vec<_> = res.trades.iter().filter(|t| t.label == "long").collect();
    assert!(!stock.is_empty(), "no shares were ever delivered");
    // Delivery is at a strike, in whole lots of 100.
    assert!(
        res.equity.iter().all(|e| e.is_finite() && *e > 0.0),
        "equity left the positive range"
    );
    // The put strike is above the assigned price: shares were bought above where they were
    // marked, which the stock trade shows as a loss before any call premium.
    assert!(stock[0].exit_t > stock[0].entry_t);
}

#[test]
fn physical_settlement_never_leaves_negative_cash() {
    let n = 700;
    let mut px = 100.0;
    let path: Vec<f64> = (0..n)
        .map(|k| {
            px *= if k % 120 < 60 { 0.992 } else { 1.010 };
            px
        })
        .collect();
    let data = one_symbol("SPY", path_bars(&path, 0.004));
    let mut r = req("wheel");
    r.slippage_bps = 2.0;
    let res = run(&r, &data).unwrap();
    assert!(res.equity.iter().all(|e| *e > 0.0));
    assert!(res.metrics.max_drawdown < 1.0);
}

#[test]
fn vrp_gate_skips_cheap_premium() {
    let n = 600;
    let up: Vec<f64> = (0..n).map(|k| 100.0 + k as f64 * 0.05).collect();
    let mut data = one_symbol("SPY", path_bars(&up, 0.003));
    // Realised vol of a smooth uptrend is near zero, so VIX 20 clears any sane gate...
    data.insert("^VIX".into(), path_bars(&vec![20.0; n], 0.0));
    let open = run(&req("vrp_put_write"), &data).unwrap();
    assert!(open.metrics.trades > 10);
    // ...and a gate above the whole VIX level blocks every trade.
    let mut r = req("vrp_put_write");
    r.params.insert("min_vrp".into(), 15.0);
    data.insert("^VIX".into(), path_bars(&vec![8.0; n], 0.0));
    let blocked = run(&r, &data).unwrap();
    assert_eq!(blocked.metrics.trades, 0);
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

const SPREADS: [&str; 11] = [
    "trend_put_spread",
    "call_debit_spread",
    "filtered_iron_condor",
    "iron_fly",
    "call_butterfly",
    "broken_wing_butterfly",
    "jade_lizard",
    "pmcc",
    "calendar_spread",
    "vol_regime_spreads",
    "leaps_trend_call",
];

#[test]
fn spread_catalog_entries_are_cited_synthetic_and_bounded() {
    let cat = catalog();
    for id in SPREADS {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert_eq!(i.category, StrategyCategory::Options, "{id}");
        assert!(i.synthetic_options, "{id}");
        assert!(i.citation.len() > 20, "{id} citation");
        assert!(i.description.contains("synthetic"), "{id} must say so");
        for pr in &i.params {
            assert!(
                pr.min <= pr.default && pr.default <= pr.max,
                "{id}.{} default outside its range",
                pr.key
            );
        }
        assert!(i.params.iter().any(|p| p.key == "dte"), "{id}");
    }
}

#[test]
fn spreads_trade_and_never_lose_more_than_the_risk_they_were_sized_to() {
    // Volatile uptrend with a drawdown in the middle, so stops and wing losses occur.
    let mut rng = Lcg(21);
    let px: Vec<f64> = (0..1800)
        .scan(100.0, |p, k| {
            let drift = if (700..800).contains(&k) {
                -0.012
            } else {
                0.0006
            };
            *p *= 1.0 + drift + 0.011 * rng.gauss();
            Some(*p)
        })
        .collect();
    let data = one_symbol("SPY", path_bars(&px, 0.004));
    for id in SPREADS {
        let res = run(&req(id), &data).unwrap_or_else(|e| panic!("{id}: {e}"));
        assert!(
            res.trades.len() >= 5,
            "{id} made {} trades",
            res.trades.len()
        );
        assert!(
            res.equity.iter().all(|e| e.is_finite() && *e > 0.0),
            "{id}: bad equity"
        );
        // Without option costs the structure bounds the loss near the sized risk. Not exactly:
        // the smile in `optmodel` is arbitrage-free for vertical spreads (tested) but not for
        // butterflies, so a 3-sigma gap can mark a fly slightly below zero, and with costs a
        // stop-out pays a proportional half-spread on deep in-the-money legs. Both are model
        // limits (STRATEGY-LAB.md); a bound of 3x the sized risk still catches an unbounded leg.
        let mut free = req(id);
        free.option_half_spread_pct = 0.0;
        free.option_commission = 0.0;
        free.slippage_bps = 0.0;
        let res = run(&free, &data).unwrap();
        let worst = res
            .trades
            .iter()
            .min_by(|a, b| a.ret.total_cmp(&b.ret))
            .unwrap();
        assert!(
            worst.ret > -3.0,
            "{id}: a trade lost {:.2}x the risk it was sized to: {worst:?}",
            -worst.ret
        );
    }
}

#[test]
fn ladder_stacks_staggered_positions() {
    let px: Vec<f64> = (0..900).map(|k| 100.0 * 1.0004f64.powi(k)).collect();
    let data = one_symbol("SPY", path_bars(&px, 0.004));
    let overlap = |ladder: f64| {
        let mut r = req("trend_put_spread");
        r.params.insert("ladder".into(), ladder);
        r.params.insert("profit_take".into(), 2.0);
        r.params.insert("stop_mult".into(), 0.0);
        let res = run(&r, &data).unwrap();
        res.trades
            .iter()
            .map(|a| {
                res.trades
                    .iter()
                    .filter(|b| b.entry_t <= a.entry_t && a.entry_t < b.exit_t)
                    .count()
            })
            .max()
            .unwrap_or(0)
    };
    assert_eq!(overlap(1.0), 1);
    assert!(overlap(3.0) >= 2, "ladder of 3 never held two at once");
    assert!(overlap(3.0) <= 3);
}

#[test]
fn diagonal_back_leg_is_sold_at_model_value_not_intrinsic() {
    // Flat market, no option costs: equity may not jump when the front call expires and the
    // back call (months of time value left) is sold. Settling it at intrinsic would drop it.
    let mut rng = Lcg(3);
    let px: Vec<f64> = (0..600)
        .map(|_| 100.0 * (1.0 + 0.0005 * rng.gauss()))
        .collect();
    let bars = path_bars(&px, 0.001);
    let mut r = req("pmcc");
    // Start after the 20-day vol warm-up, where the model's vol steps from its 20% default.
    r.start = Some(bars[40].t);
    let data = one_symbol("SPY", bars);
    r.option_half_spread_pct = 0.0;
    r.option_commission = 0.0;
    r.slippage_bps = 0.0;
    r.params.insert("trend".into(), 0.0);
    let res = run(&r, &data).unwrap();
    assert!(res.trades.len() >= 10, "{} trades", res.trades.len());
    let worst = res
        .equity
        .windows(2)
        .map(|w| ((w[1] - w[0]) / w[0]).abs())
        .fold(0.0, f64::max);
    assert!(
        worst < 0.006,
        "equity jumped {:.2}% in a day",
        100.0 * worst
    );
}

// ------------------------------------------------------------ aggressive (S62-S68)

#[test]
fn daily_momentum_holds_the_riser_not_the_faller() {
    let up: Vec<f64> = (0..60).map(|k| 50.0 * 1.01f64.powi(k)).collect();
    let down: Vec<f64> = (0..60).map(|k| 50.0 * 0.99f64.powi(k)).collect();
    let mut data = one_symbol("UPP", path_bars(&up, 0.005));
    data.insert("DWN".into(), path_bars(&down, 0.005));
    let mut r = req("daily_momentum");
    r.symbols = vec!["UPP".into(), "DWN".into()];
    let res = run(&r, &data).unwrap();
    assert!(res.trades.iter().all(|t| t.symbol == "UPP"));
    assert!(
        res.metrics.total_return > 0.3,
        "{}",
        res.metrics.total_return
    );
}

#[test]
fn all_in_far_otm_calls_never_drive_equity_negative() {
    // Up-days to trigger entries, then a slow bleed that leaves every call worthless: closing
    // thousands of near-zero contracts must not cost more in commission than they are worth.
    let px: Vec<f64> = (0..200)
        .map(|k| {
            let k = k as f64;
            if k < 40.0 {
                40.0 + k * 0.2
            } else {
                48.0 - (k - 40.0) * 0.01 + if (k as i64) % 2 == 0 { 0.05 } else { 0.0 }
            }
        })
        .collect();
    let data = one_symbol("AAA", path_bars(&px, 0.002));
    let mut r = req("momentum_calls");
    r.symbols = vec!["AAA".into()];
    r.benchmark = Some("AAA".into());
    r.params = HashMap::from([
        ("lookback".into(), 1.0),
        ("sma".into(), 0.0),
        ("delta".into(), 0.05),
        ("dte".into(), 7.0),
        ("risk_pct".into(), 1.0),
        ("stop".into(), 1.0),
        ("hold".into(), 3.0),
    ]);
    let res = run(&r, &data).unwrap();
    assert!(res.metrics.trades > 0);
    assert!(res.equity.iter().all(|e| *e >= 0.0), "equity went negative");
}
