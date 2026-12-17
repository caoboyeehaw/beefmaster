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
    // Symbols of the S69-S78 additions, then of the S89-S98 ones, then of the S99-S105 ones,
    // (then of round 28's leverage, allocation, volcarry and momentum rules) get seeds after the
    // rest, so the older symbols keep the exact paths the pinned baseline was recorded on.
    let group = |id: &str| {
        if ROUND28_LEVERAGE.contains(&id)
            || ROUND28_ALLOCATION.contains(&id)
            || VOLCARRY.contains(&id)
            || ROUND28_MOMENTUM.contains(&id)
        {
            5
        } else if ROUND16.contains(&id)
            || ROUND17.contains(&id)
            || ROUND21.contains(&id)
            || ROUND28_ENSEMBLE.contains(&id)
        {
            4
        } else if ROUND11.contains(&id) {
            3
        } else if ROUND6.contains(&id) {
            2
        } else if AGGRESSIVE_NEW.contains(&id) {
            1
        } else {
            0
        }
    };
    let syms = |g: u8| {
        let mut v: Vec<String> = catalog()
            .iter()
            .filter(|i| group(i.id.as_str()) == g)
            .flat_map(|i| i.required_symbols.clone())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let mut all = syms(0);
    for g in [1, 2, 3, 4, 5] {
        let extra: Vec<String> = syms(g).into_iter().filter(|s| !all.contains(s)).collect();
        all.extend(extra);
    }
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
    m.insert("^TNX".into(), index_series(10, n, 3.0, 0.03));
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
fn hold_line_is_the_traded_symbols_bought_at_the_start() {
    let data = market(800);
    // SPY is the benchmark: holding it again adds no line.
    let res = run(&req("buy_hold"), &data).unwrap();
    assert!(res.hold.is_empty());
    // Two other symbols: equal-weight buy-and-hold, same length and start as the benchmark.
    let mut r = req("golden_cross");
    r.symbols = vec!["QQQ".into(), "TLT".into()];
    let res = run(&r, &data).unwrap();
    assert_eq!(res.hold.len(), res.benchmark.len());
    assert!((res.hold[0] - r.initial_cash).abs() < 1e-6);
    assert!(res.hold.iter().all(|v| v.is_finite() && *v > 0.0));
    assert!(res.hold != res.benchmark);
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
    assert_eq!(m.sharpe_se, None, "no spread, no standard error");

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
    // Returns 10%, -10%, 21.21%: the standard error of their Sharpe, annualised.
    let r = [0.1, -0.1, 120.0 / 99.0 - 1.0];
    let (mu, sd, sk, ku) = crate::stats::moments(&r);
    let want = crate::stats::sharpe_se(mu / sd, sk, ku, 3) * 252f64.sqrt();
    assert!((m.sharpe_se.unwrap() - want).abs() < 1e-12);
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

// ------------------------------------------------------------ regression baseline

/// Default-request results pinned as `(strategy, equity checksum, final equity, trades)`.
/// Recorded before risk controls and analytics existed: defaults must keep reproducing them.
const BASELINE: [(&str, f64, f64, usize); 6] = [
    ("golden_cross", 420_493_837.807_359, 292_704.941_916, 6),
    ("rsi2", 294_562_281.055_868, 141_462.114_461, 36),
    ("sector_rotation", 465_527_821.249_569, 359_407.063_348, 88),
    ("vol_target", 345_753_487.798_110, 193_007.353_767, 1),
    ("covered_call", 227_994_097.125_139, 96_431.848_537, 101),
    ("iron_condor", 215_305_579.092_636, 74_050.023_205, 216),
];

fn fingerprint(r: &BacktestResult) -> (f64, f64, usize) {
    (
        r.equity.iter().sum(),
        *r.equity.last().unwrap(),
        r.trades.len(),
    )
}

#[test]
fn default_risk_controls_reproduce_the_baseline_exactly() {
    let data = market(2500);
    for (id, sum, last, n) in BASELINE {
        let r = run(&req(id), &data).unwrap();
        let (s, l, k) = fingerprint(&r);
        assert!((s - sum).abs() < 1e-3, "{id}: equity checksum {s} vs {sum}");
        assert!((l - last).abs() < 1e-5, "{id}: final equity {l} vs {last}");
        assert_eq!(k, n, "{id}: trades");
    }
}

// ------------------------------------------------------------ risk controls

/// One symbol following `closes` exactly (open = close), plus a flat cash yield.
fn path_data(closes: &[f64]) -> HashMap<String, Vec<Bar>> {
    let bars = weekday_stamps(closes.len())
        .into_iter()
        .zip(closes)
        .map(|(t, &c)| Bar {
            t,
            open: c,
            high: c,
            low: c,
            close: c,
            adj_close: c,
            volume: 1e6,
        })
        .collect();
    HashMap::from([("SPY".to_string(), bars)])
}

fn steps(parts: &[(usize, f64)]) -> Vec<f64> {
    let mut v = vec![100.0];
    for &(n, g) in parts {
        for _ in 0..n {
            v.push(v[v.len() - 1] * (1.0 + g));
        }
    }
    v
}

fn bh(risk: RiskControls) -> BacktestRequest {
    BacktestRequest {
        symbols: vec!["SPY".into()],
        slippage_bps: 0.0,
        risk,
        ..req("buy_hold")
    }
}

#[test]
fn stop_loss_exits_at_the_next_open_and_is_not_undone() {
    // +1%/day for 30 days, then -2%/day for 40 days.
    let data = path_data(&steps(&[(30, 0.01), (40, -0.02)]));
    let plain = run(&bh(RiskControls::default()), &data).unwrap();
    let stopped = run(
        &bh(RiskControls {
            stop_loss_pct: Some(10.0),
            ..RiskControls::default()
        }),
        &data,
    )
    .unwrap();
    assert_eq!(stopped.trades.len(), 1);
    let tr = &stopped.trades[0];
    assert!(!tr.open, "the stop closed the position");
    // Bought at 101; the stop is 10% below that, so it sells near 90, not at the 60 the slide ends on.
    assert!((-0.15..-0.09).contains(&tr.ret), "ret {}", tr.ret);
    assert!(stopped.metrics.total_return > plain.metrics.total_return + 0.25);
    assert!(stopped.metrics.exposure < 0.9);
    assert!(stopped
        .notes
        .iter()
        .any(|n| n.contains("stop-loss 10% (1 exits)")));
}

#[test]
fn trailing_stop_and_take_profit_trigger_where_they_should() {
    let data = path_data(&steps(&[(30, 0.01), (40, -0.02)]));
    let trail = run(
        &bh(RiskControls {
            trailing_stop_pct: Some(8.0),
            ..RiskControls::default()
        }),
        &data,
    )
    .unwrap();
    // Peak is 100 * 1.01^30 = 134.8; the 8% trail sits at 124 and fills a gap below it.
    let t = &trail.trades[0];
    assert!(!t.open && t.ret > 0.15 && t.ret < 0.25, "ret {}", t.ret);
    assert!(trail
        .notes
        .iter()
        .any(|n| n.contains("trailing stop 8% (1 exits)")));

    let target = run(
        &bh(RiskControls {
            take_profit_pct: Some(20.0),
            ..RiskControls::default()
        }),
        &data,
    )
    .unwrap();
    let t = &target.trades[0];
    assert!(!t.open && t.ret >= 0.2 && t.ret < 0.23, "ret {}", t.ret);
    assert!(target
        .notes
        .iter()
        .any(|n| n.contains("take-profit 20% (1 exits)")));
}

#[test]
fn max_position_caps_the_stock_weight() {
    let data = path_data(&steps(&[(100, 0.002)]));
    let full = run(&bh(RiskControls::default()), &data).unwrap();
    let half = run(
        &bh(RiskControls {
            max_position_pct: 50.0,
            ..RiskControls::default()
        }),
        &data,
    )
    .unwrap();
    let ratio = half.metrics.total_return / full.metrics.total_return;
    assert!((0.45..0.55).contains(&ratio), "half the exposure: {ratio}");
}

#[test]
fn vol_target_scales_a_noisy_position_down() {
    // Alternating +3% / -2%: about 40% annualised vol.
    let mut closes = vec![100.0];
    for k in 0..200 {
        let g = if k % 2 == 0 { 0.03 } else { -0.02 };
        closes.push(closes[k] * (1.0 + g));
    }
    let data = path_data(&closes);
    let r = run(
        &bh(RiskControls {
            sizing: SizingMode::VolTarget,
            target_vol_pct: 10.0,
            ..RiskControls::default()
        }),
        &data,
    )
    .unwrap();
    // Buy-and-hold orders its weight on bar 0; vol needs a 20-bar window, which does not exist yet,
    // so the first order is unscaled. Use a later start to give the window history.
    let r2 = run(
        &BacktestRequest {
            start: Some(data["SPY"][40].t),
            ..bh(RiskControls {
                sizing: SizingMode::VolTarget,
                target_vol_pct: 10.0,
                ..RiskControls::default()
            })
        },
        &data,
    )
    .unwrap();
    let t = &r2.trades[0];
    let invested = t.pnl / t.ret / 100_000.0;
    assert!(
        (0.2..0.32).contains(&invested),
        "~25% sized, got {invested}"
    );
    assert!(r2.notes.iter().any(|n| n.contains("vol-target sizing 10%")));
    assert!(
        r.metrics.vol > r2.metrics.vol * 2.0,
        "less risk when scaled"
    );
}

#[test]
fn monthly_rebalance_only_trades_on_month_boundaries() {
    use crate::indicators::month_key;
    let data = market(2500);
    let daily = run(&req("rsi2"), &data).unwrap();
    let monthly = run(
        &BacktestRequest {
            risk: RiskControls {
                rebalance: Rebalance::Monthly,
                ..RiskControls::default()
            },
            ..req("rsi2")
        },
        &data,
    )
    .unwrap();
    assert!(!monthly.trades.is_empty() && monthly.trades.len() < daily.trades.len());
    for tr in &monthly.trades {
        for ts in [tr.entry_t, tr.exit_t].into_iter().filter(|_| !tr.open) {
            let i = monthly.t.iter().position(|x| *x == ts).unwrap();
            assert!(
                i <= 1 || month_key(monthly.t[i - 1]) != month_key(ts),
                "trade filled on {ts}, not the first bar of a month"
            );
        }
    }
}

#[test]
fn invalid_risk_controls_are_rejected() {
    let data = path_data(&steps(&[(30, 0.01)]));
    for risk in [
        RiskControls {
            max_position_pct: 0.0,
            ..RiskControls::default()
        },
        RiskControls {
            stop_loss_pct: Some(-5.0),
            ..RiskControls::default()
        },
        RiskControls {
            vol_window: 1,
            ..RiskControls::default()
        },
    ] {
        assert!(run(&bh(risk), &data).is_err());
    }
}

// ------------------------------------------------------------ analytics on real runs

#[test]
fn analytics_agree_with_the_headline_metrics() {
    let data = market(2500);
    let r = run(&req("golden_cross"), &data).unwrap();
    let a = &r.analytics;
    let from_months: f64 = a.monthly.iter().map(|m| 1.0 + m.ret).product::<f64>() - 1.0;
    assert!((from_months - r.metrics.total_return).abs() < 1e-9);
    let from_years: f64 = a.yearly.iter().map(|m| 1.0 + m.ret).product::<f64>() - 1.0;
    assert!((from_years - r.metrics.total_return).abs() < 1e-9);
    assert!((a.drawdowns[0].depth - r.metrics.max_drawdown).abs() < 1e-12);
    assert!(a.drawdowns.len() <= 5);
    assert_eq!(a.rolling_sharpe_6m.len(), r.equity.len());
    assert_eq!(a.rolling_sharpe_12m.len(), r.equity.len());
    assert_eq!(a.trade_stats.trades as usize, r.trades.len());
    assert!((0.0..=1.0).contains(&a.distribution.positive_months));
    assert!(a.distribution.cvar95 >= a.distribution.var95);
}

#[test]
fn buy_and_hold_is_the_benchmark_so_beta_is_one() {
    let data = market(1500);
    let r = run(
        &BacktestRequest {
            symbols: vec!["SPY".into()],
            ..req("buy_hold")
        },
        &data,
    )
    .unwrap();
    let b = &r.analytics.vs_benchmark;
    assert!((b.beta - 1.0).abs() < 1e-3, "beta {}", b.beta);
    assert!((b.correlation - 1.0).abs() < 1e-3);
    assert!(b.alpha.abs() < 1e-2 && b.tracking_error < 1e-3);
}

// ------------------------------------------------------------ robustness tools

#[test]
fn sweep_fills_a_grid_and_matches_single_runs() {
    use crate::{sweep, SweepAxis, SweepSpec};
    let data = market(2500);
    let spec = SweepSpec {
        request: req("golden_cross"),
        x: SweepAxis {
            key: "fast".into(),
            values: vec![10.0, 20.0, 50.0],
        },
        y: Some(SweepAxis {
            key: "risk.stop_loss_pct".into(),
            values: vec![5.0, 15.0],
        }),
        metric: "sharpe".into(),
    };
    let s = sweep(&spec, &data).unwrap();
    assert_eq!((s.cells.len(), s.cells[0].len()), (2, 3));
    assert_eq!((s.runs, s.failed), (6, 0));
    let mut direct = req("golden_cross");
    direct.params.insert("fast".into(), 20.0);
    direct.risk.stop_loss_pct = Some(15.0);
    let want = run(&direct, &data).unwrap().metrics.sharpe;
    assert!((s.cells[1][1].unwrap() - want).abs() < 1e-12);
    let best = s.best.unwrap();
    let max = s
        .cells
        .iter()
        .flatten()
        .flatten()
        .fold(f64::MIN, |a, b| a.max(*b));
    assert_eq!(best.value, max);
    assert!(best.y.is_some() && s.higher_is_better);

    // Luck accounting: 6 settings tried, so the best one is deflated below its plain PSR.
    assert_eq!(s.trials, 6);
    let mut top = req("golden_cross");
    top.params.insert("fast".into(), best.x);
    top.risk.stop_loss_pct = best.y;
    let top = run(&top, &data).unwrap();
    let rf = crate::stats::rf_series(&top.t, data.get("^IRX").map(Vec::as_slice));
    let ex: Vec<f64> = crate::stats::returns(&top.equity)
        .iter()
        .zip(&rf)
        .map(|(x, f)| x - f / 252.0)
        .collect();
    let d = s.deflated_sharpe.unwrap();
    assert!((0.0..=1.0).contains(&d));
    assert!(d <= crate::stats::psr(&ex, 0.0).unwrap() + 1e-12);
    assert!(s.pbo.is_some_and(|p| (0.0..=1.0).contains(&p)));
    // Daily Sharpe's standard error is near Lo's normal value sqrt((1 + SR^2/2) / (T - 1)).
    let sr = top.metrics.sharpe / 252f64.sqrt();
    let lo = ((1.0 + sr * sr / 2.0) / (ex.len() - 1) as f64).sqrt() * 252f64.sqrt();
    let se = top.metrics.sharpe_se.unwrap();
    assert!(se > 0.5 * lo && se < 2.0 * lo, "{se} vs {lo}");

    // One setting: nothing to deflate against and no split to overfit.
    let one = sweep(
        &SweepSpec {
            x: SweepAxis {
                key: "fast".into(),
                values: vec![20.0],
            },
            y: None,
            ..spec.clone()
        },
        &data,
    )
    .unwrap();
    assert_eq!((one.trials, one.pbo), (1, None));

    // Drawdown is minimised, not maximised.
    let dd = sweep(
        &SweepSpec {
            metric: "max_drawdown".into(),
            y: None,
            ..spec.clone()
        },
        &data,
    )
    .unwrap();
    assert!(!dd.higher_is_better && dd.cells.len() == 1);
    let min = dd.cells[0]
        .iter()
        .flatten()
        .fold(f64::MAX, |a, b| a.min(*b));
    assert_eq!(dd.best.unwrap().value, min);

    assert!(sweep(
        &SweepSpec {
            metric: "nonsense".into(),
            ..spec.clone()
        },
        &data
    )
    .is_err());
    let mut bad = spec;
    bad.x.key = "no_such_param".into();
    assert!(sweep(&bad, &data).is_err());
}

#[test]
fn walk_forward_stitches_only_out_of_sample_windows() {
    use crate::{walk_forward_run, WalkForwardSpec};
    let data = market(3000);
    let spec = WalkForwardSpec {
        request: req("golden_cross"),
        is_years: 3.0,
        oos_years: 1.0,
        ..WalkForwardSpec::default()
    };
    let w = walk_forward_run(&spec, &data).unwrap();
    assert!(w.folds.len() >= 4 && w.configs > 10);
    assert_eq!(w.t.len(), w.equity.len());
    assert_eq!(w.t.len(), w.benchmark.len());
    assert_eq!(w.t.len(), w.default_equity.len());
    assert_eq!(w.equity[0], spec.request.initial_cash);
    let year = 365.25 * 86_400.0;
    for f in &w.folds {
        assert!(
            (f.oos_start - f.is_start) as f64 >= 3.0 * year - 7.0 * 86_400.0,
            "out-of-sample starts after the in-sample window"
        );
        assert!(f.oos_end > f.oos_start);
    }
    assert!(
        w.t.windows(2).all(|p| p[1] > p[0]),
        "stitched time is increasing"
    );
    assert_eq!(w.t[0], w.folds[0].oos_start);
    assert!(w.oos.cagr.is_finite() && w.efficiency.is_some());
    assert!(w.deflated_sharpe.is_some_and(|d| (0.0..=1.0).contains(&d)));
    // The first fold's out-of-sample return is its own slice of the stitched curve.
    let i = w.t.iter().position(|t| *t == w.folds[0].oos_end).unwrap();
    assert!((w.equity[i] / w.equity[0] - 1.0 - w.folds[0].oos_ret).abs() < 1e-9);

    // Too little history for the windows asked.
    let short = WalkForwardSpec {
        is_years: 9.0,
        oos_years: 5.0,
        ..spec.clone()
    };
    assert!(walk_forward_run(&short, &data).is_err());
    let bad = WalkForwardSpec {
        score: "luck".into(),
        ..spec
    };
    assert!(walk_forward_run(&bad, &data).is_err());
}

#[test]
fn walk_forward_runs_a_rule_with_no_parameters_as_it_is() {
    use crate::{generated_spec, walk_forward_run, WalkForwardSpec};
    let data = market(3000);
    // A generated rule (the robustness example): nothing to refit, one configuration.
    let id = "gen_0346";
    let info = generated_spec(id).unwrap().info();
    assert!(info.params.is_empty());
    for s in &info.required_symbols {
        assert!(data.contains_key(s), "test market lacks {s}");
    }
    let spec = WalkForwardSpec {
        request: req(id),
        is_years: 3.0,
        oos_years: 1.0,
        ..WalkForwardSpec::default()
    };
    let w = walk_forward_run(&spec, &data).unwrap();
    assert_eq!(w.configs, 1);
    assert!(w.folds.len() >= 4);
    assert!(w.folds.iter().all(|f| f.chosen.is_empty()));
    // The stitched curve is the rule's own: the same as its default.
    assert_eq!(w.equity, w.default_equity);
    assert!(w.notes.iter().any(|n| n.contains("nothing is refitted")));
}

#[test]
fn old_requests_without_risk_fields_still_deserialize_to_defaults() {
    let r: BacktestRequest = serde_json::from_str(r#"{"strategy":"buy_hold"}"#).unwrap();
    assert!(r.risk.is_default());
    let r: BacktestRequest = serde_json::from_str(
        r#"{"strategy":"buy_hold","risk":{"stop_loss_pct":7.5,"rebalance":"monthly"}}"#,
    )
    .unwrap();
    assert_eq!(r.risk.stop_loss_pct, Some(7.5));
    assert_eq!(r.risk.rebalance, Rebalance::Monthly);
    assert_eq!(r.risk.max_position_pct, 100.0);
}

// ------------------------------------------------------------ aggressive additions (S69-S78)

const AGGRESSIVE_NEW: [&str; 10] = [
    "lev_rotation",
    "lev_dual_momentum",
    "high52_breakout_atr",
    "lev_dip_buyer",
    "sector_momentum_crash",
    "accel_momentum",
    "lev_seasonal",
    "iv_rank_covered_call",
    "momentum_overwrite",
    "trend_call_overlay",
];

/// What a strategy did that it must not do, plus every stock weight it asked for
/// (`(bar, symbol, weight)`) so tests can check position caps.
#[derive(Default)]
struct Breaches(Vec<String>, Vec<(usize, String, f64)>);

/// Short calls inside one combo are covered by its long calls: at least as many long calls,
/// none struck above the lowest short strike, none expiring before the shorts (a bull call
/// spread or a call diagonal, never a naked call).
fn calls_cover_shorts(legs: &[crate::engine::LegSpec]) -> bool {
    type Legs<'a> = Vec<&'a crate::engine::LegSpec>;
    let (long, short): (Legs, Legs) = legs.iter().partition(|l| l.qty > 0.0);
    let q = |v: &[&crate::engine::LegSpec]| v.iter().map(|l| l.qty.abs()).sum::<f64>();
    let lo_short = short.iter().map(|l| l.strike).fold(f64::INFINITY, f64::min);
    let short_days = short.iter().map(|l| l.extra_days).max().unwrap_or(0);
    !long.is_empty()
        && q(&long) >= q(&short) - 1e-9
        && long
            .iter()
            .all(|l| l.strike <= lo_short && l.extra_days >= short_days)
}

/// Runs a catalog strategy and checks, every bar: no negative cash (no margin), no short
/// stock, no put legs, every short call opened against shares, and a short call left
/// uncovered by the engine's cash cover is closed on that bar.
struct Watch {
    inner: Box<dyn Strategy>,
    short_tags: std::collections::BTreeSet<String>,
    out: std::rc::Rc<std::cell::RefCell<Breaches>>,
}

impl Strategy for Watch {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        use crate::engine::Order;
        let mut bad = Vec::new();
        let combos = ctx.combos();
        let stock: f64 = ctx
            .symbols()
            .iter()
            .map(|s| ctx.shares(s) * ctx.bars(s).last())
            .sum();
        let opts: f64 = combos.iter().map(|c| c.pnl - c.entry_cash).sum();
        let cash = ctx.equity() - stock - opts;
        if cash < -1e-6 * ctx.equity().abs().max(1.0) {
            bad.push(format!("bar {}: cash {cash:.2}", ctx.i));
        }
        if ctx.symbols().iter().any(|s| ctx.shares(s) < 0.0) {
            bad.push(format!("bar {}: short stock", ctx.i));
        }
        let uncovered: Vec<u64> = combos
            .iter()
            .filter(|c| self.short_tags.contains(&c.tag))
            .filter(|c| c.units * 100.0 > ctx.shares(&c.underlying) + 1e-6)
            .map(|c| c.id)
            .collect();
        self.inner.on_bar(ctx);
        for o in ctx.queued() {
            match o {
                Order::Open(c, _) => {
                    if c.legs.iter().any(|l| l.right != bm_core::OptionRight::Call) {
                        bad.push(format!("bar {}: put leg in {}", ctx.i, c.tag));
                    }
                    if c.legs.iter().any(|l| l.qty < 0.0) && !calls_cover_shorts(&c.legs) {
                        self.short_tags.insert(c.tag.clone());
                        if c.sizing != Sizing::CoveredShares {
                            bad.push(format!("bar {}: short call not covered", ctx.i));
                        }
                    }
                }
                Order::Weight(s, w) => {
                    if !(0.0..=1.0).contains(w) {
                        bad.push(format!("bar {}: weight {w}", ctx.i));
                    }
                    self.out.borrow_mut().1.push((ctx.i, s.clone(), *w));
                }
                _ => {}
            }
        }
        for id in uncovered {
            if !ctx
                .queued()
                .iter()
                .any(|o| matches!(o, Order::Close(x) if *x == id))
            {
                bad.push(format!(
                    "bar {}: uncovered short call {id} left open",
                    ctx.i
                ));
            }
        }
        self.out.borrow_mut().0.extend(bad);
    }
}

/// Run `r` under `Watch`; panics on any breach.
fn watched(r: &BacktestRequest, data: &HashMap<String, Vec<Bar>>) -> BacktestResult {
    watched_weights(r, data).0
}

/// `watched`, also returning every stock weight the strategy queued.
fn watched_weights(
    r: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
) -> (BacktestResult, Vec<(usize, String, f64)>) {
    let (info, inner) = strategy(&r.strategy, &r.params).unwrap();
    let out = std::rc::Rc::new(std::cell::RefCell::new(Breaches::default()));
    let mut w = Watch {
        inner,
        short_tags: Default::default(),
        out: out.clone(),
    };
    let universe = if r.symbols.is_empty() {
        info.required_symbols.clone()
    } else {
        r.symbols.clone()
    };
    let res = run_strategy(r, &mut w, &universe, data).unwrap();
    let b = out.borrow();
    assert!(
        b.0.is_empty(),
        "{}: {:?}",
        r.strategy,
        &b.0[..b.0.len().min(5)]
    );
    assert!(
        res.equity.iter().all(|e| e.is_finite() && *e > 0.0),
        "{}: equity not positive",
        r.strategy
    );
    (res, b.1.clone())
}

fn bars_of(px: &[f64]) -> Vec<Bar> {
    path_bars(px, 0.004)
}

/// A flat index level (VIX) for `n` weekdays.
fn level(n: usize, x: f64) -> Vec<Bar> {
    index_series(1, n, x, 0.0)
}

/// `n` closes rising `g` a day with a small two-day wobble (so RSI and ranges are defined).
fn trend_px(n: usize, start: f64, g: f64) -> Vec<f64> {
    (0..n)
        .map(|k| start * (1.0 + g).powi(k as i32) * if k % 2 == 0 { 1.0 } else { 0.995 })
        .collect()
}

fn with_syms(id: &str, syms: &[&str], params: &[(&str, f64)]) -> BacktestRequest {
    let mut r = req(id);
    r.symbols = syms.iter().map(|s| s.to_string()).collect();
    r.benchmark = Some(syms[0].to_string());
    r.params = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
    r
}

#[test]
fn aggressive_additions_are_cited_bounded_and_call_only() {
    let cat = catalog();
    for id in AGGRESSIVE_NEW {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("19") || i.citation.contains("20"),
            "{id}"
        );
        assert!(i.description.len() > 150, "{id}: describe it");
        // Params validate: defaults resolve, out-of-range values and unknown keys do not.
        assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
        for spec in &i.params {
            for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                let o = HashMap::from([(spec.key.clone(), bad)]);
                assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
            }
        }
        assert!(strategy(id, &HashMap::from([("nope".to_string(), 1.0)])).is_err());
        // Every grid value is inside the bounds (also covered by the grid test) and the
        // grid is small (`lev_rotation`'s 36 points times the guard's 5 levels is the largest).
        let ax = crate::grid::axes(
            id,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        let n = crate::grid::configs(id, &ax).len();
        assert!((2..=200).contains(&n), "{id}: {n} grid configs");
    }
    let opts: Vec<&str> = AGGRESSIVE_NEW
        .iter()
        .copied()
        .filter(|id| {
            cat.iter()
                .any(|i| i.id == *id && i.category == StrategyCategory::Options)
        })
        .collect();
    assert_eq!(
        opts,
        [
            "iv_rank_covered_call",
            "momentum_overwrite",
            "trend_call_overlay"
        ]
    );
    let rot = cat.iter().find(|i| i.id == "lev_rotation").unwrap();
    assert!(rot.optional_symbols.iter().any(|s| s == "^VIX"));
}

#[test]
fn aggressive_additions_trade_on_the_synthetic_market_within_the_rules() {
    let data = market(1500);
    for id in AGGRESSIVE_NEW {
        let res = watched(&req(id), &data);
        assert!(res.metrics.trades > 0, "{id} never traded");
        if res.synthetic_option_prices {
            assert!(
                res.trades.iter().any(|t| t.label != "long"),
                "{id}: no option trades"
            );
        }
    }
}

#[test]
fn covered_call_additions_stay_covered_through_a_rally_and_crash() {
    // 3x rally then an 80% collapse: short calls go deep in the money, cash settlement drives
    // cash negative and the engine sells shares; the strategies must buy those calls back.
    let px: Vec<f64> = (0..700)
        .map(|k| {
            if k < 350 {
                100.0 * 1.0032f64.powi(k)
            } else {
                100.0 * 1.0032f64.powi(350) * 0.995f64.powi(k - 350)
            }
        })
        .collect();
    let mut data = one_symbol("XYZ", bars_of(&px));
    data.insert("^VIX".into(), index_series(7, px.len(), 25.0, 0.5));
    for (id, params) in [
        (
            "iv_rank_covered_call",
            vec![("hi_delta", 0.7), ("lo_delta", 0.5)],
        ),
        (
            "momentum_overwrite",
            vec![("trend", 0.0), ("fade", 0.2), ("delta", 0.6)],
        ),
        ("trend_call_overlay", vec![("min_mom", 0.0), ("delta", 0.6)]),
    ] {
        let res = watched(&with_syms(id, &["XYZ"], &params), &data);
        assert!(res.trades.iter().any(|t| t.label != "long"), "{id}");
    }
}

#[test]
fn lev_rotation_holds_the_riser_and_respects_the_vix_cap() {
    let n = 300;
    let mut data = one_symbol("UPP", bars_of(&trend_px(n, 50.0, 0.004)));
    data.insert("DWN".into(), bars_of(&trend_px(n, 50.0, -0.004)));
    data.insert("^VIX".into(), level(n, 15.0));
    let r = with_syms("lev_rotation", &["UPP", "DWN"], &[("hold", 1.0)]);
    let res = watched(&r, &data);
    assert!(res.metrics.trades > 0);
    assert!(res.trades.iter().all(|t| t.symbol == "UPP"));
    // Fear above the cap: stays in cash.
    data.insert("^VIX".into(), level(n, 45.0));
    assert_eq!(watched(&r, &data).metrics.trades, 0);
    // A cap without a VIX series: cash too; with the cap off it trades.
    data.remove("^VIX");
    assert_eq!(watched(&r, &data).metrics.trades, 0);
    let off = with_syms("lev_rotation", &["UPP", "DWN"], &[("vix_max", 0.0)]);
    assert!(watched(&off, &data).metrics.trades > 0);
}

#[test]
fn lev_dual_momentum_picks_equity_then_bonds_then_cash() {
    let n = 400;
    let up = trend_px(n, 50.0, 0.003);
    let down = trend_px(n, 50.0, -0.003);
    let flat: Vec<f64> = vec![50.0; n];
    let p = [("lookback", 63.0), ("n_risk", 1.0)];
    // Equity rising: hold it, never the bonds.
    let mut data = one_symbol("EQ", bars_of(&up));
    data.insert("BND".into(), bars_of(&up));
    let res = watched(&with_syms("lev_dual_momentum", &["EQ", "BND"], &p), &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "EQ"));
    // Equity falling, bonds rising: the bonds.
    data.insert("EQ".into(), bars_of(&down));
    let res = watched(&with_syms("lev_dual_momentum", &["EQ", "BND"], &p), &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "BND"));
    // Both lose to cash: flat.
    data.insert("BND".into(), bars_of(&flat));
    let res = watched(&with_syms("lev_dual_momentum", &["EQ", "BND"], &p), &data);
    assert_eq!(res.metrics.trades, 0);
}

#[test]
fn high52_breakout_buys_new_highs_and_trails_an_atr_stop() {
    // 300 bars of rise, then a 15% gap down and drift: bought on the new highs, stopped out.
    let mut px = trend_px(300, 50.0, 0.003);
    let top = px[px.len() - 1];
    px.extend((0..60).map(|k| top * 0.85 * 0.999f64.powi(k)));
    let mut data = one_symbol("RUN", bars_of(&px));
    data.insert("SAG".into(), bars_of(&trend_px(px.len(), 50.0, -0.002)));
    let r = with_syms("high52_breakout_atr", &["RUN", "SAG"], &[("window", 100.0)]);
    let res = watched(&r, &data);
    let run: Vec<&TradeRecord> = res.trades.iter().collect();
    assert!(!run.is_empty() && run.iter().all(|t| t.symbol == "RUN"));
    assert!(
        run.iter().any(|t| !t.open),
        "the gap down must trip the trailing stop"
    );
    // A name that only falls never makes a new high.
    let r = with_syms("high52_breakout_atr", &["SAG"], &[("window", 100.0)]);
    assert_eq!(watched(&r, &data).metrics.trades, 0);
}

/// An uptrend with a sharp three-day dip every 40 bars.
fn dips(n: usize, g: f64) -> Vec<f64> {
    let mut v = vec![100.0];
    for k in 1..n {
        let step = if k % 40 < 3 && k > 220 { -0.03 } else { g };
        v.push(v[k - 1] * (1.0 + step));
    }
    v
}

#[test]
fn lev_dip_buyer_buys_dips_only_in_an_uptrend() {
    let n = 500;
    let mut data = one_symbol("IDX", bars_of(&dips(n, 0.003)));
    data.insert("LEV".into(), bars_of(&dips(n, 0.009)));
    let r = with_syms("lev_dip_buyer", &["IDX", "LEV"], &[]);
    let res = watched(&r, &data);
    assert!(res.metrics.trades >= 3, "{}", res.metrics.trades);
    assert!(res.trades.iter().all(|t| t.symbol == "LEV"));
    assert!(
        res.metrics.exposure < 0.5,
        "it should be out most of the time"
    );
    // Index in a downtrend (below its 200-day SMA): never buys.
    let down: Vec<f64> = dips(n, 0.003).iter().rev().copied().collect();
    data.insert("IDX".into(), bars_of(&down));
    assert_eq!(watched(&r, &data).metrics.trades, 0);
}

#[test]
fn sector_crash_filter_holds_the_best_sector_and_steps_aside() {
    let n = 400;
    let mut data = one_symbol("MKT", bars_of(&trend_px(n, 100.0, 0.001)));
    data.insert("AAA".into(), bars_of(&trend_px(n, 50.0, 0.003)));
    data.insert("BBB".into(), bars_of(&trend_px(n, 50.0, 0.0005)));
    let r = with_syms(
        "sector_momentum_crash",
        &["MKT", "AAA", "BBB"],
        &[("top_n", 1.0), ("crash_sma", 100.0)],
    );
    let res = watched(&r, &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "AAA"));
    // Market below its SMA: flat, however strong the sector.
    data.insert("MKT".into(), bars_of(&trend_px(n, 100.0, -0.001)));
    assert_eq!(watched(&r, &data).metrics.trades, 0);
}

#[test]
fn accel_momentum_prefers_the_accelerating_name() {
    // Both end ~2.1x over 300 bars; STEADY rises evenly, LATE is flat then rises fast.
    let n = 300;
    let steady = trend_px(n, 50.0, 0.0025);
    let late: Vec<f64> = (0..n)
        .map(|k| {
            let k0 = k.saturating_sub(200) as i32;
            50.0 * 1.0075f64.powi(k0) * if k % 2 == 0 { 1.0 } else { 0.995 }
        })
        .collect();
    let falling = trend_px(n, 50.0, -0.002);
    let mut data = one_symbol("STEADY", bars_of(&steady));
    data.insert("LATE".into(), bars_of(&late));
    data.insert("FALL".into(), bars_of(&falling));
    let p = [("top_n", 1.0), ("accel_w", 2.0), ("lookback_months", 6.0)];
    let res = watched(
        &with_syms("accel_momentum", &["STEADY", "LATE", "FALL"], &p),
        &data,
    );
    let last = res.trades.iter().max_by_key(|t| t.entry_t).unwrap();
    assert_eq!(last.symbol, "LATE");
    assert!(res.trades.iter().all(|t| t.symbol != "FALL"));
    // Only falling names: cash.
    data.insert("STEADY".into(), bars_of(&falling));
    data.insert("LATE".into(), bars_of(&falling));
    let res = watched(
        &with_syms("accel_momentum", &["STEADY", "LATE", "FALL"], &p),
        &data,
    );
    assert_eq!(res.metrics.trades, 0);
}

#[test]
fn lev_seasonal_trades_the_calendar_only() {
    let n = 600;
    let data = one_symbol("LEV", bars_of(&trend_px(n, 50.0, 0.001)));
    let ymd = |t: i64| crate::indicators::civil_from_days(t.div_euclid(86_400));
    // Pre-holiday only: each entry fills on a pre-holiday session. 2010-11-24 is the
    // Wednesday before Thanksgiving; 2011-05-27 the Friday before Memorial Day.
    let r = with_syms(
        "lev_seasonal",
        &["LEV"],
        &[("days_before", 0.0), ("days_after", 0.0)],
    );
    let res = watched(&r, &data);
    let entries: Vec<(i64, u32, u32)> = res.trades.iter().map(|t| ymd(t.entry_t)).collect();
    assert!(entries.contains(&(2010, 11, 24)), "{entries:?}");
    assert!(entries.contains(&(2011, 5, 27)), "{entries:?}");
    assert!(res.metrics.exposure < 0.1);
    // Turn of month only: entries fill in the last days of a month.
    let r = with_syms(
        "lev_seasonal",
        &["LEV"],
        &[
            ("days_before", 2.0),
            ("days_after", 0.0),
            ("pre_holiday", 0.0),
        ],
    );
    let res = watched(&r, &data);
    assert!(res.metrics.trades > 10);
    // (The last bar is a month end to the engine's calendar, so skip the trade still open.)
    let early: Vec<(i64, u32, u32)> = res
        .trades
        .iter()
        .filter(|t| !t.open)
        .map(|t| ymd(t.entry_t))
        .filter(|d| d.2 < 25)
        .collect();
    assert!(early.is_empty(), "late-month entries only: {early:?}");
    // Below its trend: flat.
    let down = one_symbol("LEV", bars_of(&trend_px(n, 50.0, -0.001)));
    let r = with_syms("lev_seasonal", &["LEV"], &[("trend", 100.0)]);
    let res = watched(&r, &down);
    assert!(res.trades.iter().all(|t| t.entry_t < res.t[100]));
}

#[test]
fn iv_rank_covered_call_writes_less_when_the_rank_floor_is_high() {
    let data = market(1200);
    let count = |min_rank: f64| {
        let r = with_syms("iv_rank_covered_call", &["SPY"], &[("min_rank", min_rank)]);
        let res = watched(&r, &data);
        res.trades.iter().filter(|t| t.label == "ivcc").count()
    };
    let (all, few) = (count(0.0), count(0.9));
    assert!(all > 0 && few < all, "{all} vs {few}");
}

#[test]
fn momentum_overwrite_writes_only_after_momentum_fades() {
    // A clean run: momentum never fades, so no call is written.
    let n = 400;
    let up: Vec<f64> = (0..n).map(|k| 50.0 * 1.003f64.powi(k)).collect();
    let data = one_symbol("RUN", bars_of(&up));
    let r = with_syms("momentum_overwrite", &["RUN"], &[("trend", 50.0)]);
    let res = watched(&r, &data);
    assert!(res.metrics.trades > 0);
    assert!(res.trades.iter().all(|t| t.label == "long"));
    // A threshold above every 20-bar return: calls are written.
    let r = with_syms(
        "momentum_overwrite",
        &["RUN"],
        &[("trend", 50.0), ("fade", 0.2)],
    );
    assert!(watched(&r, &data).trades.iter().any(|t| t.label == "mocc"));
    // Below the trend: no shares, no calls.
    let down: Vec<f64> = up.iter().rev().copied().collect();
    let r = with_syms(
        "momentum_overwrite",
        &["RUN"],
        &[("trend", 50.0), ("fade", 0.2)],
    );
    let res = watched(&r, &one_symbol("RUN", bars_of(&down)));
    assert!(res.trades.iter().all(|t| t.entry_t < res.t[50]));
    assert!(res.trades.iter().all(|t| t.label == "long"));
}

#[test]
fn trend_call_overlay_buys_calls_only_in_a_strong_trend() {
    let n = 400;
    let up = trend_px(n, 50.0, 0.004);
    let r = with_syms("trend_call_overlay", &["RUN"], &[]);
    let res = watched(&r, &one_symbol("RUN", bars_of(&up)));
    let calls: Vec<&TradeRecord> = res.trades.iter().filter(|t| t.label == "tco").collect();
    assert!(!calls.is_empty());
    // Long premium only: a call never loses more than its debit.
    assert!(
        calls.iter().all(|t| t.ret >= -1.0 - 1e-9),
        "lost more than the debit"
    );
    let down = trend_px(n, 50.0, -0.004);
    let res = watched(&r, &one_symbol("RUN", bars_of(&down)));
    assert!(res.trades.iter().all(|t| t.label == "long"));
}

// ------------------------------------------------------------ round five (S79-S88)

const ROUND5: [&str; 10] = [
    "lev_tsmom_vol",
    "drawdown_floor_trend",
    "atr_trail_reentry",
    "multi_tsmom_vol",
    "vol_scaled_momentum",
    "chandelier_breakout",
    "itm_call_replacement",
    "adaptive_overwrite",
    "call_spread_overlay",
    "vol_regime_leverage",
];

/// Closes of a random walk: `drift` and `vol` per bar.
fn walk(seed: u64, n: usize, start: f64, drift: f64, vol: f64) -> Vec<f64> {
    let mut rng = Lcg(seed);
    let mut x = start;
    (0..n)
        .map(|_| {
            x *= 1.0 + drift + vol * rng.gauss();
            x
        })
        .collect()
}

/// Largest weight queued for each symbol.
fn max_weight(ws: &[(usize, String, f64)]) -> HashMap<String, f64> {
    let mut m: HashMap<String, f64> = HashMap::new();
    for (_, s, w) in ws {
        let e = m.entry(s.clone()).or_insert(0.0);
        *e = e.max(*w);
    }
    m
}

#[test]
fn round5_additions_are_cited_bounded_and_call_only() {
    let cat = catalog();
    for id in ROUND5 {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("19") || i.citation.contains("20"),
            "{id}"
        );
        assert!(i.description.len() > 150, "{id}: describe it");
        assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
        for spec in &i.params {
            for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                let o = HashMap::from([(spec.key.clone(), bad)]);
                assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
            }
        }
        let ax = crate::grid::axes(
            id,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        assert!(!ax.is_empty(), "{id}: no grid");
        let n = crate::grid::configs(id, &ax).len();
        assert!((10..=120).contains(&n), "{id}: {n} grid configs");
        if i.category == StrategyCategory::Options {
            assert!(i.description.contains("Synthetic"), "{id} must say so");
        }
    }
    let opts: Vec<&str> = ROUND5
        .iter()
        .copied()
        .filter(|id| {
            cat.iter()
                .any(|i| i.id == *id && i.category == StrategyCategory::Options)
        })
        .collect();
    assert_eq!(
        opts,
        [
            "itm_call_replacement",
            "adaptive_overwrite",
            "call_spread_overlay"
        ]
    );
}

#[test]
fn round5_additions_trade_on_the_synthetic_market_within_the_rules() {
    // `watched` fails on margin, short stock, any put leg, a naked short call or a weight
    // outside [0, 1].
    let data = market(1500);
    for id in ROUND5 {
        let (res, ws) = watched_weights(&req(id), &data);
        assert!(res.metrics.trades > 0, "{id} never traded");
        assert!(!ws.is_empty() || res.synthetic_option_prices, "{id}");
        if res.synthetic_option_prices {
            assert!(
                res.trades.iter().any(|t| t.label != "long"),
                "{id}: no option trades"
            );
            // Long premium is capped at the debit, plus the exit half-spreads and commissions
            // of an early close (two legs for the spread).
            let worst = res
                .trades
                .iter()
                .filter(|t| t.label == "itmc" || t.label == "csov")
                .map(|t| t.ret)
                .fold(0.0, f64::min);
            assert!(worst > -1.25, "{id}: lost {worst:.3}x the debit");
        }
    }
}

#[test]
fn round5_additions_do_not_look_ahead() {
    // Trending data (so every rule is active), then the future is rewritten: a crash and a
    // spike in every series. Equity before the cut must not move.
    let data = market(1300);
    let cut = 1000;
    let mut poisoned = data.clone();
    for (sym, bars) in poisoned.iter_mut() {
        if sym.starts_with('^') {
            continue;
        }
        for (k, b) in bars[cut..].iter_mut().enumerate() {
            let f = if k % 7 < 3 { 0.4 } else { 2.5 };
            b.open *= f;
            b.high *= f * 1.1;
            b.low *= f * 0.9;
            b.close *= f;
            b.adj_close *= f;
        }
    }
    for id in ROUND5 {
        let a = run(&req(id), &data).unwrap();
        let b = run(&req(id), &poisoned).unwrap();
        for k in 0..cut {
            assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
        }
        // And cutting the data short changes nothing before the cut either.
        let short = truncate(&data, cut);
        let c = run(&req(id), &short).unwrap();
        assert_eq!(&a.equity[..cut - 1], &c.equity[..cut - 1], "{id}");
    }
}

#[test]
fn lev_tsmom_vol_scales_the_etf_by_its_volatility() {
    let n = 500;
    let idx = walk(3, n, 100.0, 0.0015, 0.005);
    let calm = walk(4, n, 50.0, 0.0045, 0.015);
    let wild = walk(4, n, 50.0, 0.0045, 0.06);
    let p = [("target_vol", 0.3), ("band", 0.02)];
    let mut data = one_symbol("IDX", bars_of(&idx));
    let mut cap = |lev: &[f64]| {
        data.insert("LEV".into(), bars_of(lev));
        let (res, ws) = watched_weights(&with_syms("lev_tsmom_vol", &["IDX", "LEV"], &p), &data);
        assert!(res.metrics.trades > 0);
        assert!(ws.iter().all(|(_, s, _)| s == "LEV"));
        max_weight(&ws)["LEV"]
    };
    let (w_calm, w_wild) = (cap(&calm), cap(&wild));
    assert!(
        w_calm <= 1.0 && w_wild < 0.5 * w_calm,
        "{w_calm} vs {w_wild}"
    );
    // Index falling on every lookback: never in.
    let mut data = one_symbol("IDX", bars_of(&trend_px(n, 100.0, -0.0015)));
    data.insert("LEV".into(), bars_of(&calm));
    let res = watched(&with_syms("lev_tsmom_vol", &["IDX", "LEV"], &p), &data);
    assert_eq!(res.metrics.trades, 0);
}

#[test]
fn drawdown_floor_limits_the_loss_in_a_long_slide() {
    // 300 bars up, then 250 bars down 0.8% a day (about -87%).
    let mut px = walk(5, 300, 100.0, 0.001, 0.008);
    let top = px[px.len() - 1];
    px.extend((1..=250).map(|k| top * 0.992f64.powi(k)));
    let data = one_symbol("XYZ", bars_of(&px));
    let r = with_syms(
        "drawdown_floor_trend",
        &["XYZ"],
        &[("trend", 0.0), ("floor", 0.8), ("peak_window", 1000.0)],
    );
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    assert!(ws.iter().all(|(_, _, w)| *w <= 1.0));
    assert!(
        res.metrics.max_drawdown < 0.25,
        "drawdown {}",
        res.metrics.max_drawdown
    );
    let hold = run(&with_syms("buy_hold", &["XYZ"], &[]), &data).unwrap();
    assert!(hold.metrics.max_drawdown > 0.8);
}

#[test]
fn atr_trail_stops_out_and_re_enters() {
    // Rise, a sharp 15% break, then a new rise: stopped out once, then back in.
    let mut px = trend_px(250, 50.0, 0.003);
    let top = px[px.len() - 1];
    px.extend((1..=10).map(|k| top * (1.0 - 0.015 * k as f64)));
    let low = px[px.len() - 1];
    px.extend(trend_px(200, low, 0.004).into_iter().skip(1));
    let data = one_symbol("XYZ", bars_of(&px));
    let r = with_syms("atr_trail_reentry", &["XYZ"], &[("trend", 50.0)]);
    let res = watched(&r, &data);
    assert!(res.trades.len() >= 2, "{} trades", res.trades.len());
    assert!(!res.trades[0].open, "the break must trip the stop");
    let exit = res.trades[0].exit_t;
    assert!(res.trades.iter().any(|t| t.entry_t > exit), "no re-entry");
    // A falling market never qualifies.
    let down: Vec<f64> = trend_px(400, 50.0, -0.002);
    let res = watched(&r, &one_symbol("XYZ", bars_of(&down)));
    assert_eq!(res.metrics.trades, 0);
}

#[test]
fn multi_tsmom_weights_trends_by_inverse_vol_and_skips_downtrends() {
    let n = 600;
    let mut data = one_symbol("CALM", bars_of(&walk(6, n, 50.0, 0.001, 0.004)));
    data.insert("WILD".into(), bars_of(&walk(7, n, 50.0, 0.003, 0.02)));
    data.insert("FALL".into(), bars_of(&trend_px(n, 50.0, -0.002)));
    let r = with_syms("multi_tsmom_vol", &["CALM", "WILD", "FALL"], &[]);
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    let mx = max_weight(&ws);
    assert!(mx.get("FALL").copied().unwrap_or(0.0) == 0.0, "{mx:?}");
    assert!(mx["CALM"] > mx["WILD"], "{mx:?}");
    // Never levered: the weights queued on one bar add up to at most 1.
    let mut per_bar: HashMap<usize, f64> = HashMap::new();
    for (i, _, w) in &ws {
        *per_bar.entry(*i).or_insert(0.0) += w;
    }
    assert!(per_bar.values().all(|t| *t <= 1.0 + 1e-9));
}

#[test]
fn vol_scaled_momentum_holds_winners_and_brakes_on_volatility() {
    let n = 600;
    let mut data = one_symbol("AAA", bars_of(&trend_px(n, 50.0, 0.002)));
    data.insert("BBB".into(), bars_of(&trend_px(n, 50.0, 0.0005)));
    data.insert("CCC".into(), bars_of(&trend_px(n, 50.0, -0.001)));
    let syms = ["AAA", "BBB", "CCC"];
    let r = with_syms("vol_scaled_momentum", &syms, &[("top_n", 1.0)]);
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    assert!(res.trades.iter().all(|t| t.symbol == "AAA"));
    assert!(ws.iter().all(|(_, _, w)| *w <= 1.0));
    // Two slots: each name at most half the book.
    let r2 = with_syms("vol_scaled_momentum", &syms, &[("top_n", 2.0)]);
    let (_, ws) = watched_weights(&r2, &data);
    assert!(ws.iter().all(|(_, _, w)| *w <= 0.5 + 1e-9));
    // A brake below the basket's own vol: never invested.
    let r = with_syms(
        "vol_scaled_momentum",
        &syms,
        &[("top_n", 1.0), ("crash_vol", 0.02)],
    );
    assert_eq!(watched(&r, &data).metrics.trades, 0);
}

#[test]
fn chandelier_breakout_sizes_by_atr_and_trails_the_high() {
    let mut px = trend_px(300, 50.0, 0.003);
    let top = px[px.len() - 1];
    px.extend((1..=60).map(|k| top * 0.85 * 0.999f64.powi(k)));
    let mut data = one_symbol("RUN", bars_of(&px));
    data.insert("SAG".into(), bars_of(&trend_px(px.len(), 50.0, -0.002)));
    let r = with_syms(
        "chandelier_breakout",
        &["RUN", "SAG"],
        &[("risk_pct", 0.05)],
    );
    let (res, ws) = watched_weights(&r, &data);
    assert!(!res.trades.is_empty() && res.trades.iter().all(|t| t.symbol == "RUN"));
    assert!(
        res.trades.iter().any(|t| !t.open),
        "the drop must hit the stop"
    );
    // Capped at one slot of two.
    assert!(ws.iter().all(|(_, _, w)| *w <= 0.5 + 1e-9));
    // A small risk budget buys a small position.
    let r = with_syms(
        "chandelier_breakout",
        &["RUN", "SAG"],
        &[("risk_pct", 0.0025)],
    );
    let (_, ws) = watched_weights(&r, &data);
    let big = ws.iter().map(|x| x.2).fold(0.0, f64::max);
    assert!(big > 0.0 && big < 0.5, "{big}");
}

#[test]
fn itm_call_replacement_tracks_the_shares_with_calls_only() {
    let px = walk(10, 900, 100.0, 0.0006, 0.01);
    let data = one_symbol("XYZ", bars_of(&px));
    let r = with_syms("itm_call_replacement", &["XYZ"], &[]);
    let res = watched(&r, &data);
    assert!(res.trades.len() >= 3, "it rolls");
    assert!(res.trades.iter().all(|t| t.label == "itmc"));
    // About 1x exposure: the equity moves close to one for one with the shares.
    assert_eq!(res.equity.len(), px.len());
    let rets = |v: &[f64]| -> Vec<f64> { v.windows(2).map(|w| w[1] / w[0] - 1.0).collect() };
    let (ra, rb) = (rets(&res.equity), rets(&px));
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (ma, mb) = (mean(&ra), mean(&rb));
    let cov: f64 = ra.iter().zip(&rb).map(|(a, b)| (a - ma) * (b - mb)).sum();
    let var: f64 = rb.iter().map(|b| (b - mb).powi(2)).sum();
    let beta = cov / var;
    assert!((0.5..1.3).contains(&beta), "beta {beta}");
    // Trend-gated: nothing below the SMA.
    let r = with_syms("itm_call_replacement", &["XYZ"], &[("trend", 200.0)]);
    let down = one_symbol("XYZ", bars_of(&trend_px(600, 100.0, -0.002)));
    assert_eq!(watched(&r, &down).metrics.trades, 0);
}

#[test]
fn adaptive_overwrite_skips_strong_trends_and_writes_in_weak_ones() {
    // A clean run: the trend score is always 3, so no call is written.
    let up: Vec<f64> = (0..500).map(|k| 50.0 * 1.003f64.powi(k)).collect();
    let r = with_syms("adaptive_overwrite", &["RUN"], &[]);
    let res = watched(&r, &one_symbol("RUN", bars_of(&up)));
    assert!(res.metrics.trades > 0);
    assert!(res.trades.iter().all(|t| t.label == "long"));
    // Sideways chop: calls are written, always covered.
    let chop = walk(11, 600, 50.0, 0.0, 0.01);
    let res = watched(&r, &one_symbol("RUN", bars_of(&chop)));
    assert!(res.trades.iter().any(|t| t.label == "aow"));
    // Rally then crash: deep in-the-money calls stay covered.
    let px: Vec<f64> = (0..700)
        .map(|k| {
            if k < 350 {
                100.0 * 1.0032f64.powi(k)
            } else {
                100.0 * 1.0032f64.powi(350) * 0.995f64.powi(k - 350)
            }
        })
        .collect();
    let r = with_syms(
        "adaptive_overwrite",
        &["RUN"],
        &[("max_score", 2.0), ("delta", 0.6), ("buyback", 0.0)],
    );
    watched(&r, &one_symbol("RUN", bars_of(&px)));
}

#[test]
fn call_spread_overlay_buys_covered_spreads_only_in_uptrends() {
    let up = trend_px(500, 50.0, 0.003);
    let r = with_syms("call_spread_overlay", &["RUN"], &[]);
    let res = watched(&r, &one_symbol("RUN", bars_of(&up)));
    let spreads: Vec<&TradeRecord> = res.trades.iter().filter(|t| t.label == "csov").collect();
    assert!(!spreads.is_empty());
    assert!(spreads.iter().all(|t| t.ret >= -1.0 - 1e-9));
    let down = trend_px(500, 50.0, -0.003);
    let res = watched(&r, &one_symbol("RUN", bars_of(&down)));
    assert!(res.trades.iter().all(|t| t.label == "long"));
}

#[test]
fn vol_regime_leverage_levers_only_when_calm() {
    let n = 500;
    let run_with = |vol: f64| {
        let idx = walk(12, n, 100.0, 0.001, vol);
        let mut data = one_symbol("IDX", bars_of(&idx));
        data.insert("LEV".into(), bars_of(&walk(12, n, 100.0, 0.003, 3.0 * vol)));
        let r = with_syms("vol_regime_leverage", &["IDX", "LEV"], &[("trend", 100.0)]);
        watched(&r, &data)
    };
    // ~5% annual vol: the leveraged ETF.
    let calm = run_with(0.003);
    assert!(calm.metrics.trades > 0 && calm.trades.iter().all(|t| t.symbol == "LEV"));
    // ~17%: the index itself.
    let mid = run_with(0.011);
    assert!(mid.metrics.trades > 0 && mid.trades.iter().any(|t| t.symbol == "IDX"));
    // ~50%: cash.
    let wild = run_with(0.032);
    assert_eq!(wild.metrics.trades, 0);
}

// ------------------------------------------------------------ round six (S89-S98)

const ROUND6: [&str; 10] = [
    "bond_trend_rotation",
    "gold_commodity_trend",
    "diversified_dual_momentum",
    "defensive_sector_rotation",
    "intl_em_momentum",
    "managed_futures_trend",
    "credit_curve_switch",
    "value_dividend_trend",
    "nontech_covered_calls",
    "vaa_breadth",
];

/// Funds that are mostly technology or semiconductors (or leveraged versions of them).
const TECH_HEAVY: [&str; 9] = [
    "QQQ", "XLK", "VGT", "SMH", "SOXX", "SOXL", "TQQQ", "TECL", "NVDA",
];

/// `n` closes compounding at `g` a bar, with no noise.
fn smooth(n: usize, start: f64, g: f64) -> Vec<f64> {
    (0..n).map(|k| start * (1.0 + g).powi(k as i32)).collect()
}

/// `trend_px` with a wobble of `amp` on odd bars: realised vol set by `amp`, returns over an
/// even span set by `g` alone.
fn wobble_px(n: usize, start: f64, g: f64, amp: f64) -> Vec<f64> {
    (0..n)
        .map(|k| start * (1.0 + g).powi(k as i32) * if k % 2 == 0 { 1.0 } else { 1.0 - amp })
        .collect()
}

/// Sum of the weights queued on each bar.
fn per_bar(ws: &[(usize, String, f64)]) -> HashMap<usize, f64> {
    let mut m: HashMap<usize, f64> = HashMap::new();
    for (i, _, w) in ws {
        *m.entry(*i).or_insert(0.0) += w;
    }
    m
}

fn data_of(series: &[(&str, Vec<f64>)]) -> HashMap<String, Vec<Bar>> {
    series
        .iter()
        .map(|(s, px)| (s.to_string(), bars_of(px)))
        .collect()
}

#[test]
fn round6_additions_are_cited_bounded_diversified_and_call_only() {
    let cat = catalog();
    assert_eq!(
        cat.len(),
        124,
        "77 strategies before round six, plus ten, plus seven in round eleven, plus three consensus rules in round sixteen, two in round seventeen, one in round twenty-one and 24 in round twenty-eight (3 leverage, 3 allocation, 3 volcarry, 4 momentum, 3 ensemble, 5 reversion, 3 optaggr)"
    );
    for id in ROUND6 {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("19") || i.citation.contains("20"),
            "{id}"
        );
        assert!(i.description.len() > 150, "{id}: describe it");
        assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
        assert!(
            i.required_symbols
                .iter()
                .all(|s| !TECH_HEAVY.contains(&s.as_str())),
            "{id}: tech-heavy default symbol"
        );
        for spec in &i.params {
            for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                let o = HashMap::from([(spec.key.clone(), bad)]);
                assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
            }
        }
        let ax = crate::grid::axes(
            id,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        assert!(!ax.is_empty(), "{id}: no grid");
        let n = crate::grid::configs(id, &ax).len();
        assert!((10..=120).contains(&n), "{id}: {n} grid configs");
        if i.category == StrategyCategory::Options {
            assert!(i.description.contains("Synthetic"), "{id} must say so");
        }
    }
    let opts: Vec<&str> = ROUND6
        .iter()
        .copied()
        .filter(|id| {
            cat.iter()
                .any(|i| i.id == *id && i.category == StrategyCategory::Options)
        })
        .collect();
    assert_eq!(opts, ["nontech_covered_calls"]);
    let curve = cat.iter().find(|i| i.id == "credit_curve_switch").unwrap();
    assert!(curve.optional_symbols.iter().any(|s| s == "^TNX"));
}

#[test]
fn round6_additions_trade_on_the_synthetic_market_within_the_rules() {
    // `watched` fails on margin, short stock, any put leg, a naked short call or a weight
    // outside [0, 1].
    let data = market(1500);
    for id in ROUND6 {
        let (res, ws) = watched_weights(&req(id), &data);
        assert!(res.metrics.trades > 0, "{id} never traded");
        assert!(
            per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9),
            "{id}: more than 100% queued on one bar"
        );
        if res.synthetic_option_prices {
            assert!(
                res.trades.iter().any(|t| t.label == "ncc"),
                "{id}: no option trades"
            );
        }
    }
}

#[test]
fn round6_additions_do_not_look_ahead() {
    let data = market(1300);
    let cut = 1000;
    let mut poisoned = data.clone();
    for (sym, bars) in poisoned.iter_mut() {
        for (k, b) in bars[cut..].iter_mut().enumerate() {
            let f = if k % 7 < 3 { 0.4 } else { 2.5 };
            if sym.starts_with('^') {
                b.close *= f;
                b.adj_close *= f;
                continue;
            }
            b.open *= f;
            b.high *= f * 1.1;
            b.low *= f * 0.9;
            b.close *= f;
            b.adj_close *= f;
        }
    }
    for id in ROUND6 {
        let a = run(&req(id), &data).unwrap();
        let b = run(&req(id), &poisoned).unwrap();
        for k in 0..cut {
            assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
        }
        let short = truncate(&data, cut);
        let c = run(&req(id), &short).unwrap();
        assert_eq!(&a.equity[..cut - 1], &c.equity[..cut - 1], "{id}");
    }
}

#[test]
fn bond_trend_rotation_holds_the_best_duration_and_falls_back_short() {
    let n = 600;
    let syms = ["LONG", "MID", "SHORT"];
    let r = with_syms("bond_trend_rotation", &syms, &[]);
    let up = data_of(&[
        ("LONG", smooth(n, 100.0, 0.0008)),
        ("MID", smooth(n, 100.0, 0.0004)),
        ("SHORT", smooth(n, 100.0, 0.00015)),
    ]);
    let (res, ws) = watched_weights(&r, &up);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "LONG"));
    assert!(ws.iter().all(|(_, _, w)| *w <= 1.0));
    // Rates rising: long and medium funds fall, the short one still beats cash.
    let rising = data_of(&[
        ("LONG", smooth(n, 100.0, -0.0005)),
        ("MID", smooth(n, 100.0, -0.0002)),
        ("SHORT", smooth(n, 100.0, 0.00015)),
    ]);
    let res = watched(&r, &rising);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "SHORT"));
    // Two slots, one winner: half in the winner, half in the short fund.
    let mixed = data_of(&[
        ("LONG", smooth(n, 100.0, 0.0008)),
        ("MID", smooth(n, 100.0, -0.0002)),
        ("SHORT", smooth(n, 100.0, 0.00015)),
    ]);
    let r2 = with_syms("bond_trend_rotation", &syms, &[("top_n", 2.0)]);
    let (_, ws) = watched_weights(&r2, &mixed);
    let mx = max_weight(&ws);
    assert!((mx["LONG"] - 0.5).abs() < 1e-9 && (mx["SHORT"] - 0.5).abs() < 1e-9);
    assert!(!mx.contains_key("MID"));
    // Everything below cash: cash.
    let down = data_of(&[
        ("LONG", smooth(n, 100.0, -0.0005)),
        ("MID", smooth(n, 100.0, -0.0002)),
        ("SHORT", smooth(n, 100.0, -0.0001)),
    ]);
    assert_eq!(watched(&r, &down).metrics.trades, 0);
}

#[test]
fn gold_commodity_trend_skips_downtrends_and_sizes_by_vol() {
    let n = 600;
    let data = data_of(&[
        ("GLD", walk(21, n, 100.0, 0.001, 0.008)),
        ("DBC", smooth(n, 100.0, -0.0006)),
    ]);
    let r = with_syms(
        "gold_commodity_trend",
        &["GLD", "DBC"],
        &[("target_vol", 0.0)],
    );
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "GLD"));
    let full = max_weight(&ws)["GLD"];
    assert!((full - 0.5).abs() < 1e-9, "{full}");
    let r = with_syms(
        "gold_commodity_trend",
        &["GLD", "DBC"],
        &[("target_vol", 0.05)],
    );
    let (_, ws) = watched_weights(&r, &data);
    let small = max_weight(&ws)["GLD"];
    assert!(small > 0.0 && small < 0.3, "{small}");
    // A break below the SMA is sold before the month ends.
    let mut px = smooth(400, 50.0, 0.002);
    let top = px[px.len() - 1];
    px.extend((1..=40).map(|k| top * 0.98f64.powi(k)));
    let r = with_syms("gold_commodity_trend", &["GLD"], &[("trend", 100.0)]);
    let res = watched(&r, &one_symbol("GLD", bars_of(&px)));
    assert!(res.trades.iter().any(|t| !t.open));
}

#[test]
fn diversified_dual_momentum_needs_absolute_momentum_and_falls_back_to_bonds() {
    let n = 600;
    let syms = ["AAA", "BBB", "CCC", "SAFE"];
    let r = with_syms("diversified_dual_momentum", &syms, &[]);
    let bear = data_of(&[
        ("AAA", smooth(n, 100.0, -0.0004)),
        ("BBB", smooth(n, 100.0, -0.0008)),
        ("CCC", smooth(n, 100.0, -0.0002)),
        ("SAFE", smooth(n, 100.0, 0.0002)),
    ]);
    let res = watched(&r, &bear);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "SAFE"));
    let one = data_of(&[
        ("AAA", smooth(n, 100.0, 0.001)),
        ("BBB", smooth(n, 100.0, -0.0008)),
        ("CCC", smooth(n, 100.0, -0.0002)),
        ("SAFE", smooth(n, 100.0, 0.0002)),
    ]);
    let (_, ws) = watched_weights(&r, &one);
    let mx = max_weight(&ws);
    assert!((mx["AAA"] - 0.5).abs() < 1e-9 && (mx["SAFE"] - 0.5).abs() < 1e-9);
    assert!(!mx.contains_key("BBB") && !mx.contains_key("CCC"));
}

#[test]
fn defensive_sector_rotation_prefers_steady_gainers() {
    // WILD earns more but swings far more: the Sharpe-style score picks CALM.
    let n = 600;
    let data = data_of(&[
        ("CALM", wobble_px(n, 50.0, 0.001, 0.005)),
        ("WILD", wobble_px(n, 50.0, 0.0015, 0.03)),
        ("FALL", smooth(n, 50.0, -0.001)),
    ]);
    let r = with_syms(
        "defensive_sector_rotation",
        &["CALM", "WILD", "FALL"],
        &[("top_n", 1.0)],
    );
    let res = watched(&r, &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "CALM"));
    let r = with_syms(
        "defensive_sector_rotation",
        &["CALM", "WILD", "FALL"],
        &[("top_n", 3.0)],
    );
    let (_, ws) = watched_weights(&r, &data);
    let mx = max_weight(&ws);
    assert!(!mx.contains_key("FALL"));
    assert!(mx.values().all(|w| *w <= 1.0 / 3.0 + 1e-9), "{mx:?}");
}

#[test]
fn intl_em_momentum_scales_a_volatile_basket_down() {
    let n = 700;
    let data = data_of(&[
        ("EM", wobble_px(n, 50.0, 0.0015, 0.03)),
        ("BOND", smooth(n, 100.0, -0.0003)),
    ]);
    let full = with_syms(
        "intl_em_momentum",
        &["EM", "BOND"],
        &[("top_n", 1.0), ("target_vol", 0.0)],
    );
    let (res, ws) = watched_weights(&full, &data);
    assert!(res.trades.iter().all(|t| t.symbol == "EM"));
    assert!((max_weight(&ws)["EM"] - 1.0).abs() < 1e-9);
    let capped = with_syms(
        "intl_em_momentum",
        &["EM", "BOND"],
        &[("top_n", 1.0), ("target_vol", 0.1)],
    );
    let (res, ws) = watched_weights(&capped, &data);
    assert!(res.metrics.trades > 0);
    let w = max_weight(&ws)["EM"];
    assert!(w > 0.0 && w < 0.4, "{w}");
    // Every fund falling while the bond rises: the bond only.
    let data = data_of(&[
        ("EM", smooth(n, 50.0, -0.001)),
        ("BOND", smooth(n, 100.0, 0.0003)),
    ]);
    let res = watched(&full, &data);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "BOND"));
}

#[test]
fn managed_futures_trend_risk_weights_and_never_levers() {
    let n = 600;
    let data = data_of(&[
        ("CALM", wobble_px(n, 50.0, 0.001, 0.005)),
        ("WILD", wobble_px(n, 50.0, 0.001, 0.03)),
        ("FALL", smooth(n, 50.0, -0.001)),
    ]);
    let syms = ["CALM", "WILD", "FALL"];
    let r = with_syms("managed_futures_trend", &syms, &[("target_vol", 0.4)]);
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    let mx = max_weight(&ws);
    assert!(!mx.contains_key("FALL"), "{mx:?}");
    assert!(mx["CALM"] > mx["WILD"], "{mx:?}");
    assert!(per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9));
    let r = with_syms(
        "managed_futures_trend",
        &syms,
        &[("target_vol", 0.4), ("max_gross", 0.5)],
    );
    let (_, ws) = watched_weights(&r, &data);
    assert!(per_bar(&ws).values().all(|t| *t <= 0.5 + 1e-9));
}

#[test]
fn credit_curve_switch_follows_credit_trend_and_curve_votes() {
    let n = 500;
    let syms = ["RISK", "SAFE", "CRED"];
    let mut on = data_of(&[
        ("RISK", trend_px(n, 50.0, 0.001)),
        ("SAFE", smooth(n, 100.0, 0.0001)),
        ("CRED", smooth(n, 80.0, 0.0004)),
    ]);
    on.insert("^TNX".into(), level(n, 4.0));
    on.insert("^IRX".into(), level(n, 2.0));
    let r = with_syms("credit_curve_switch", &syms, &[("trend", 100.0)]);
    let res = watched(&r, &on);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "RISK"));
    // Credit falling behind Treasuries and the curve inverted: one vote of three, so bonds.
    let mut off = data_of(&[
        ("RISK", trend_px(n, 50.0, 0.001)),
        ("SAFE", smooth(n, 100.0, 0.0001)),
        ("CRED", smooth(n, 80.0, -0.0004)),
    ]);
    off.insert("^TNX".into(), level(n, 1.0));
    off.insert("^IRX".into(), level(n, 3.0));
    let res = watched(&r, &off);
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "SAFE"));
    // Without ^TNX the curve vote counts as on: two of three again.
    off.remove("^TNX");
    let res = watched(&r, &off);
    assert!(res.trades.iter().any(|t| t.symbol == "RISK"));
    assert!(res.trades.iter().all(|t| t.symbol != "CRED"));
}

#[test]
fn value_dividend_trend_enters_exits_and_caps_each_fund() {
    let mut px = smooth(300, 50.0, 0.002);
    let top = px[px.len() - 1];
    px.extend((1..=80).map(|k| top * 0.996f64.powi(k)));
    let low = px[px.len() - 1];
    px.extend(smooth(200, low, 0.003).into_iter().skip(1));
    let n = px.len();
    let data = data_of(&[("VAL", px), ("DIV", smooth(n, 50.0, -0.001))]);
    let r = with_syms("value_dividend_trend", &["VAL", "DIV"], &[("trend", 100.0)]);
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.trades.len() >= 2, "{} trades", res.trades.len());
    assert!(res.trades.iter().all(|t| t.symbol == "VAL"));
    assert!(!res.trades[0].open, "the fall must trip the exit");
    assert!(ws.iter().all(|(_, _, w)| *w <= 0.5 + 1e-9));
}

#[test]
fn nontech_covered_calls_stay_covered_on_every_fund() {
    let n = 600;
    let data = data_of(&[
        ("XLE", walk(31, n, 60.0, 0.0, 0.012)),
        ("XLF", walk(32, n, 40.0, 0.0002, 0.01)),
        ("IWM", walk(33, n, 150.0, 0.0003, 0.012)),
    ]);
    let r = with_syms("nontech_covered_calls", &["XLE", "XLF", "IWM"], &[]);
    let (res, ws) = watched_weights(&r, &data);
    for s in ["XLE", "XLF", "IWM"] {
        assert!(
            res.trades.iter().any(|t| t.symbol == s && t.label == "ncc"),
            "no call on {s}"
        );
    }
    assert!(ws.iter().all(|(_, _, w)| *w <= 1.0 / 3.0 + 1e-9));
    // A rally then a slide: deep in-the-money calls and month-end trims stay covered.
    let rally: Vec<f64> = (0..500)
        .map(|k| {
            if k < 250 {
                50.0 * 1.004f64.powi(k)
            } else {
                50.0 * 1.004f64.powi(250) * 0.996f64.powi(k - 250)
            }
        })
        .collect();
    let data = data_of(&[
        ("XLE", rally),
        ("XLF", smooth(500, 40.0, 0.0)),
        ("IWM", smooth(500, 150.0, -0.001)),
    ]);
    let r = with_syms(
        "nontech_covered_calls",
        &["XLE", "XLF", "IWM"],
        &[("delta", 0.6), ("band", 0.02)],
    );
    watched(&r, &data);
}

#[test]
fn vaa_breadth_moves_to_defence_as_markets_weaken() {
    let n = 600;
    let syms = ["R1", "R2", "R3", "R4", "C1", "C2"];
    let set = |g: [f64; 4]| {
        let mut v: Vec<(&str, Vec<f64>)> = syms[..4]
            .iter()
            .zip(g)
            .map(|(s, g)| (*s, smooth(n, 100.0, g)))
            .collect();
        v.push(("C1", smooth(n, 100.0, 0.0001)));
        v.push(("C2", smooth(n, 100.0, 0.0002)));
        data_of(&v)
    };
    let r = |b: f64| with_syms("vaa_breadth", &syms, &[("top_n", 2.0), ("breadth", b)]);
    // All risk assets rising: the two best, half each, no defence.
    let (_, ws) = watched_weights(&r(2.0), &set([0.0012, 0.001, 0.0006, 0.0004]));
    let mx = max_weight(&ws);
    assert!((mx["R1"] - 0.5).abs() < 1e-9 && (mx["R2"] - 0.5).abs() < 1e-9);
    assert!(mx.keys().all(|k| k == "R1" || k == "R2"), "{mx:?}");
    // Two of four falling with B = 2: all in the best defensive fund.
    let res = watched(&r(2.0), &set([0.0012, 0.001, -0.0006, -0.0004]));
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "C2"));
    // One falling with B = 4: a quarter to defence, the rest split over two winners.
    let (_, ws) = watched_weights(&r(4.0), &set([0.0012, 0.001, 0.0006, -0.0004]));
    let mx = max_weight(&ws);
    assert!((mx["C2"] - 0.25).abs() < 1e-9, "{mx:?}");
    assert!((mx["R1"] - 0.375).abs() < 1e-9, "{mx:?}");
    assert!(!mx.contains_key("R4") && !mx.contains_key("C1"));
}

// ------------------------------------------------------------ crash guard (round 8)

mod crash_guard {
    use super::*;
    use crate::engine::{Order, Params};
    use crate::strategies::guard::{guarded, CrashGuard, GuardConfig, IndexSyms};

    const GUARDED: [&str; 9] = [
        "daily_momentum",
        "daily_reversal",
        "breakout_runner",
        "gap_go",
        "momentum_calls",
        "iv_rank_covered_call",
        "high52_momentum",
        "lev_rotation",
        "lev_dual_momentum",
    ];

    /// Default-request results on `market(2500)` recorded before the guard existed, as
    /// `(strategy, equity checksum, final equity, trades)`.
    const PRE_GUARD: [(&str, f64, f64, usize); 9] = [
        ("daily_momentum", 294_235_697.259_459, 167_132.486_979, 2068),
        ("daily_reversal", 276_382_726.576_375, 121_840.156_699, 0),
        ("breakout_runner", 378_927_327.007_276, 214_589.155_215, 254),
        ("gap_go", 276_382_726.576_375, 121_840.156_699, 0),
        ("momentum_calls", 383_154_219.911_114, 89_020.428_652, 701),
        (
            "iv_rank_covered_call",
            459_472_080.577_154,
            353_424.178_226,
            101,
        ),
        ("high52_momentum", 515_550_329.763_905, 350_156.210_167, 413),
        ("lev_rotation", 581_398_882.194_857, 418_490.760_204, 139),
        (
            "lev_dual_momentum",
            345_319_322.150_144,
            263_982.966_552,
            30,
        ),
    ];

    fn with(id: &str, params: &[(&str, f64)]) -> BacktestRequest {
        let mut r = req(id);
        r.params = params.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        r
    }

    /// Six names on one market factor: a calm rise for 600 bars, a 150-bar crash of about
    /// 60% at three times the vol, then a slow recovery. No VIX series.
    fn crash_data() -> HashMap<String, Vec<Bar>> {
        let n = 900;
        let mut rng = Lcg(42);
        let mut f = vec![100.0];
        for k in 1..n {
            let (mu, sd) = match k {
                0..600 => (0.0006, 0.012),
                600..750 => (-0.006, 0.035),
                _ => (0.001, 0.02),
            };
            f.push(f[k - 1] * (1.0 + mu + sd * rng.gauss()));
        }
        let mut m = HashMap::new();
        for (j, s) in ["TQQQ", "S1", "S2", "S3", "S4", "S5"].iter().enumerate() {
            let mut x = 1.0;
            let px: Vec<f64> = f
                .iter()
                .map(|v| {
                    x *= 1.0 + 0.004 * rng.gauss() + 0.0001 * j as f64;
                    v * x
                })
                .collect();
            m.insert(s.to_string(), path_bars(&px, 0.005));
        }
        m
    }

    #[test]
    fn guard_off_reproduces_the_pre_guard_results_exactly() {
        let data = market(2500);
        // The guard's thresholds do nothing while `guard` is 0.
        let off = [
            ("guard", 0.0),
            ("guard_sma", 20.0),
            ("guard_vol", 0.5),
            ("guard_vix", 10.0),
            ("guard_dd", 0.05),
            ("guard_cool", 5.0),
        ];
        for (id, sum, last, n) in PRE_GUARD {
            for r in [req(id), with(id, &off)] {
                let res = run(&r, &data).unwrap();
                let (s, l, k) = fingerprint(&res);
                assert!((s - sum).abs() < 1e-3, "{id}: equity checksum {s} vs {sum}");
                assert!((l - last).abs() < 1e-5, "{id}: final equity {l} vs {last}");
                assert_eq!(k, n, "{id}: trades");
            }
        }
    }

    #[test]
    fn guarded_strategies_declare_the_params_and_a_grid() {
        let cat = catalog();
        for id in GUARDED {
            let i = cat.iter().find(|i| i.id == id).unwrap();
            let g = i.params.iter().find(|p| p.key == "guard").unwrap();
            assert_eq!(g.default, 0.0, "{id}: guard must default to off");
            for k in [
                "guard_sma",
                "guard_vol",
                "guard_vix",
                "guard_dd",
                "guard_cool",
                "guard_tvol",
                "guard_floor",
                "guard_band",
                "guard_fast",
            ] {
                assert!(i.params.iter().any(|p| p.key == k), "{id}: {k}");
            }
            // No new data needs: the VIX tests run only when the caller supplies the series.
            assert!(!i.optional_symbols.iter().any(|s| s == "^VIX3M"), "{id}");
            let ax = crate::grid::axes(
                id,
                crate::grid::GridCtx {
                    median_price: 100.0,
                    n_symbols: i.required_symbols.len(),
                },
            );
            assert_eq!(ax[0], ("guard", vec![0.0, 1.0, 2.0, 3.0, 4.0]), "{id}");
            let n = crate::grid::configs(id, &ax).len();
            assert!((6..=200).contains(&n), "{id}: {n} grid configs");
        }
        // Strategies outside the list are untouched.
        for i in &cat {
            if !GUARDED.contains(&i.id.as_str()) {
                assert!(!i.params.iter().any(|p| p.key == "guard"), "{}", i.id);
            }
        }
    }

    #[test]
    fn guard_cuts_exposure_in_a_synthetic_crash() {
        let data = crash_data();
        let cases: [(&str, &[&str]); 3] = [
            ("iv_rank_covered_call", &["TQQQ"]),
            ("high52_momentum", &["TQQQ", "S1", "S2", "S3", "S4", "S5"]),
            ("lev_dual_momentum", &["TQQQ", "S1", "S2", "S3"]),
        ];
        for (id, syms) in cases {
            for level in [1.0, 2.0] {
                let mut base = with_syms(id, syms, &[]);
                base.start = Some(data["TQQQ"][300].t);
                let mut guard = base.clone();
                guard.params.insert("guard".into(), level);
                let (a, _) = watched_weights(&base, &data);
                let (b, ws) = watched_weights(&guard, &data);
                assert!(
                    b.metrics.max_drawdown < 0.75 * a.metrics.max_drawdown,
                    "{id} guard {level}: drawdown {} vs {} unguarded",
                    b.metrics.max_drawdown,
                    a.metrics.max_drawdown
                );
                // Deep in the crash (bars 680..750; `ctx.i` counts from the first bar of the data,
                // warm-up included) nothing is bought.
                let late: Vec<_> = ws
                    .iter()
                    .filter(|(i, _, w)| (680..750).contains(i) && *w > 0.0)
                    .collect();
                assert!(late.is_empty(), "{id} guard {level}: bought {late:?}");
            }
        }
    }

    #[test]
    fn guard_never_looks_ahead() {
        let data = market(1200);
        let cut = 900;
        let mut poisoned = data.clone();
        for (sym, bars) in poisoned.iter_mut() {
            for b in &mut bars[cut..] {
                // The VIX series too: the guard reads them.
                let f = if sym.starts_with('^') { 4.0 } else { 0.2 };
                b.open *= f;
                b.high *= f;
                b.low *= f;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        for id in GUARDED {
            for level in [1.0, 2.0, 3.0, 4.0] {
                let r = with(id, &[("guard", level), ("guard_vix", 19.0)]);
                let a = run(&r, &data).unwrap();
                let b = run(&r, &poisoned).unwrap();
                for k in 0..cut {
                    assert_eq!(a.equity[k], b.equity[k], "{id} guard {level}: bar {k}");
                }
            }
        }
        // The signal itself: the multipliers up to `cut` ignore every later close.
        let px: Vec<f64> = (0..600)
            .map(|k| 100.0 * (1.0 + 0.3 * ((k as f64) / 40.0).sin()) * (1.0 + 0.001 * k as f64))
            .collect();
        let mut alt = px.clone();
        for v in &mut alt[400..] {
            *v *= 0.3;
        }
        let cfg = GuardConfig {
            level: 2,
            sma: 50,
            vol_pct: 0.8,
            vix: 30.0,
            dd: 0.2,
            cool: 10,
            ..GuardConfig::defaults(0)
        };
        let path = |c: &[f64]| {
            let mut g = CrashGuard::new(cfg);
            (1..=c.len())
                .map(|k| g.step(&[&c[..k]], None, None, c[k - 1] * 1000.0))
                .collect::<Vec<f64>>()
        };
        let (pa, pb) = (path(&px), path(&alt));
        assert_eq!(pa[..400], pb[..400]);
        assert!(
            pa[400..] != pb[400..],
            "the alteration must matter after the cut"
        );
        for level in [3, 4] {
            let cfg = GuardConfig {
                sma: 50,
                fast: 10,
                ..GuardConfig::defaults(level)
            };
            let path = |c: &[f64]| {
                let mut g = CrashGuard::new(cfg);
                (1..=c.len())
                    .map(|k| g.step(&[&c[..k]], None, None, c[k - 1] * 1000.0))
                    .collect::<Vec<f64>>()
            };
            let (pa, pb) = (path(&px), path(&alt));
            assert_eq!(pa[..400], pb[..400], "guard {level}");
            assert!(pa[400..] != pb[400..], "guard {level}: the cut must matter");
        }
    }

    #[test]
    fn guard_signals_and_cooldown() {
        let calm: Vec<f64> = (0..300).map(|k| 100.0 * 1.001f64.powi(k)).collect();
        let cfg = GuardConfig {
            level: 1,
            sma: 200,
            vol_pct: 0.9,
            vix: 30.0,
            dd: 0.2,
            cool: 5,
            ..GuardConfig::defaults(0)
        };
        let mut g = CrashGuard::new(cfg);
        assert_eq!(g.step(&[&calm], Some(15.0), Some(17.0), 1.0), 1.0);
        let mut g = CrashGuard::new(cfg);
        assert_eq!(g.step(&[&calm], Some(31.0), None, 1.0), 0.0, "VIX level");
        let mut g = CrashGuard::new(cfg);
        assert_eq!(
            g.step(&[&calm], Some(20.0), Some(19.0), 1.0),
            0.0,
            "inversion"
        );
        // Below the SMA: out.
        let mut fall = calm.clone();
        fall.extend((1..60).map(|k| calm[299] * 0.995f64.powi(k)));
        let mut g = CrashGuard::new(cfg);
        assert_eq!(g.step(&[&fall], None, None, 1.0), 0.0, "trend");
        // A vol burst on a rising index scales down without going to zero.
        let mut wild: Vec<f64> = calm
            .iter()
            .enumerate()
            .map(|(k, v)| v * if k % 2 == 0 { 1.0 } else { 0.995 })
            .collect();
        for k in 0..20 {
            let last = wild[wild.len() - 1];
            wild.push(last * if k % 2 == 0 { 1.04 } else { 0.97 });
        }
        let cfg_vol = GuardConfig { sma: 0, ..cfg };
        let mut g = CrashGuard::new(cfg_vol);
        let m = g.step(&[&wild], None, None, 1.0);
        assert!(m > 0.0 && m < 1.0, "vol scale {m}");
        // Drawdown stop: out for the cooldown, then back with the peak reset.
        let cfg_dd = GuardConfig {
            level: 2,
            sma: 0,
            vol_pct: 0.0,
            vix: 0.0,
            ..cfg
        };
        let mut g = CrashGuard::new(cfg_dd);
        let eq = [100.0, 110.0, 85.0, 80.0, 80.0, 80.0, 80.0, 80.0, 81.0];
        let ms: Vec<f64> = eq
            .iter()
            .enumerate()
            .map(|(k, e)| g.step(&[&calm[..k + 1]], None, None, *e))
            .collect();
        assert_eq!(ms, [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    }

    /// Asks for fixed weights (0.7 and 0.3) and a debit-sized call every bar.
    struct Fixed;
    impl Strategy for Fixed {
        fn info(&self) -> StrategyInfo {
            catalog().into_iter().find(|i| i.id == "buy_hold").unwrap()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            ctx.set_weight("TQQQ", 0.7);
            ctx.set_weight("S1", 0.3);
            if ctx.combos().is_empty() {
                let k = ctx.strike_for_delta("TQQQ", bm_core::OptionRight::Call, 0.5, 30);
                ctx.open_combo(OpenCombo {
                    tag: "probe".into(),
                    underlying: "TQQQ".into(),
                    legs: vec![LegSpec {
                        right: bm_core::OptionRight::Call,
                        strike: k,
                        qty: 1.0,
                        extra_days: 0,
                    }],
                    dte: 30,
                    sizing: Sizing::MaxLossPct(0.1),
                });
            }
        }
    }

    /// Checks every order the guarded `Fixed` queues against what `Fixed` asked for.
    struct Audit {
        g: Box<dyn Strategy>,
        scaled: usize,
    }
    impl Strategy for Audit {
        fn info(&self) -> StrategyInfo {
            self.g.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            self.g.on_bar(ctx);
            let mut total = 0.0;
            for o in ctx.queued() {
                match o {
                    Order::Weight(s, w) => {
                        let cap = if s == "TQQQ" { 0.7 } else { 0.3 };
                        assert!(*w >= 0.0 && *w <= cap + 1e-12, "bar {}: {s} {w}", ctx.i);
                        if *w < cap - 1e-12 {
                            self.scaled += 1;
                        }
                        total += w;
                    }
                    Order::Open(c, _) => match c.sizing {
                        Sizing::MaxLossPct(x) => assert!((0.0..=0.1 + 1e-12).contains(&x)),
                        Sizing::CoveredShares => panic!("not asked for"),
                    },
                    Order::Close(_) => {}
                }
            }
            assert!(total <= 1.0 + 1e-12, "bar {}: total weight {total}", ctx.i);
        }
    }

    #[test]
    fn guarded_exposure_stays_within_the_strategy_caps() {
        let data = crash_data();
        for level in [1.0, 2.0, 3.0, 4.0] {
            let p = Params(HashMap::from([
                ("guard".to_string(), level),
                ("guard_sma".to_string(), 200.0),
                ("guard_vol".to_string(), 0.9),
                ("guard_vix".to_string(), 35.0),
                ("guard_dd".to_string(), 0.25),
                ("guard_cool".to_string(), 21.0),
                ("guard_tvol".to_string(), 1.5),
                ("guard_floor".to_string(), 0.25),
                ("guard_band".to_string(), 0.1),
                ("guard_fast".to_string(), 20.0),
            ]));
            let mut a = Audit {
                g: guarded(Fixed, &p, IndexSyms::All),
                scaled: 0,
            };
            let syms = ["TQQQ".to_string(), "S1".to_string()];
            let res = run_strategy(&req("buy_hold"), &mut a, &syms, &data).unwrap();
            assert!(a.scaled > 0, "guard {level} never engaged");
            assert!(res.equity.iter().all(|e| e.is_finite() && *e > 0.0));
        }
    }

    /// Default-request results on `market(2500)` at guard 1 and 2, recorded before the
    /// round-10 modes were added, as `(strategy, guard, equity checksum, final equity, trades)`.
    const GUARD_1_2: [(&str, f64, f64, f64, usize); 18] = [
        (
            "daily_momentum",
            1.0,
            260_380_531.314_775,
            142_751.876_028,
            1186,
        ),
        (
            "daily_momentum",
            2.0,
            282_767_698.758_098,
            156_262.031_523,
            1168,
        ),
        (
            "daily_reversal",
            1.0,
            276_382_726.576_375,
            121_840.156_699,
            0,
        ),
        (
            "daily_reversal",
            2.0,
            276_382_726.576_375,
            121_840.156_699,
            0,
        ),
        (
            "breakout_runner",
            1.0,
            275_685_004.988_280,
            145_540.492_266,
            217,
        ),
        (
            "breakout_runner",
            2.0,
            278_931_529.520_203,
            148_009.578_300,
            214,
        ),
        ("gap_go", 1.0, 276_382_726.576_375, 121_840.156_699, 0),
        ("gap_go", 2.0, 276_382_726.576_375, 121_840.156_699, 0),
        (
            "momentum_calls",
            1.0,
            125_885_847.629_525,
            22_817.175_606,
            465,
        ),
        (
            "momentum_calls",
            2.0,
            154_073_694.020_796,
            26_258.255_254,
            381,
        ),
        (
            "iv_rank_covered_call",
            1.0,
            327_694_779.577_448,
            217_326.826_751,
            206,
        ),
        (
            "iv_rank_covered_call",
            2.0,
            327_694_779.577_448,
            217_326.826_751,
            206,
        ),
        (
            "high52_momentum",
            1.0,
            327_452_558.690_682,
            153_566.787_081,
            472,
        ),
        (
            "high52_momentum",
            2.0,
            327_452_558.690_682,
            153_566.787_081,
            472,
        ),
        (
            "lev_rotation",
            1.0,
            275_141_650.955_117,
            110_886.893_411,
            144,
        ),
        (
            "lev_rotation",
            2.0,
            275_248_611.987_253,
            111_150.776_322,
            141,
        ),
        (
            "lev_dual_momentum",
            1.0,
            305_462_440.666_686,
            156_947.676_342,
            45,
        ),
        (
            "lev_dual_momentum",
            2.0,
            305_462_440.666_686,
            156_947.676_342,
            45,
        ),
    ];

    #[test]
    fn guard_1_and_2_reproduce_their_round_8_results_exactly() {
        let data = market(2500);
        for (id, level, sum, last, n) in GUARD_1_2 {
            // The round-10 parameters do nothing at guard 1 and 2.
            let odd = [
                ("guard", level),
                ("guard_tvol", 0.3),
                ("guard_floor", 0.0),
                ("guard_band", 0.01),
                ("guard_fast", 5.0),
            ];
            for r in [with(id, &[("guard", level)]), with(id, &odd)] {
                let res = run(&r, &data).unwrap();
                let (s, l, k) = fingerprint(&res);
                assert!(
                    (s - sum).abs() < 1e-3,
                    "{id} guard {level}: checksum {s} vs {sum}"
                );
                assert!(
                    (l - last).abs() < 1e-5,
                    "{id} guard {level}: final {l} vs {last}"
                );
                assert_eq!(k, n, "{id} guard {level}: trades");
            }
        }
    }

    /// One index path: `calm` bars of a quiet rise, then each `(bars, drift, sd)` leg.
    fn index_path(seed: u64, calm: usize, legs: &[(usize, f64, f64)]) -> Vec<f64> {
        let mut rng = Lcg(seed);
        let mut px = vec![100.0];
        let mut add = |n: usize, mu: f64, sd: f64, px: &mut Vec<f64>| {
            for _ in 0..n {
                let last = px[px.len() - 1];
                px.push(last * (1.0 + mu + sd * rng.gauss()));
            }
        };
        add(calm, 0.0006, 0.01, &mut px);
        for &(n, mu, sd) in legs {
            add(n, mu, sd, &mut px);
        }
        px
    }

    /// Multipliers of the guard at `level` (catalog defaults otherwise) along `px`.
    fn multipliers(level: u8, px: &[f64]) -> Vec<f64> {
        let mut g = CrashGuard::new(GuardConfig::defaults(level));
        (1..=px.len())
            .map(|k| g.step(&[&px[..k]], None, None, 1.0))
            .collect()
    }

    /// A V: 400 calm bars, a 30-bar crash of about 44% at three times the vol, a 40-bar
    /// rebound to about the old high, then a calm rise.
    fn v_crash() -> (Vec<f64>, usize) {
        let px = index_path(
            7,
            400,
            &[(30, -0.016, 0.03), (40, 0.013, 0.025), (200, 0.0006, 0.01)],
        );
        let trough = (400..440).min_by(|a, b| px[*a].total_cmp(&px[*b])).unwrap();
        (px, trough)
    }

    #[test]
    fn fast_reentry_is_back_invested_sooner_after_a_v_crash() {
        let (px, trough) = v_crash();
        let drop = px[trough] / px[400] - 1.0;
        assert!(drop < -0.3, "crash depth {drop}");
        let first_in = |ms: &[f64]| (trough..ms.len()).find(|k| ms[*k] > 0.0);
        let (m1, m4) = (multipliers(1, &px), multipliers(4, &px));
        // Both are out at the trough.
        assert_eq!((m1[trough], m4[trough]), (0.0, 0.0));
        let (b1, b4) = (first_in(&m1), first_in(&m4));
        let b4 = b4.expect("guard 4 never re-entered");
        let b1 = b1.unwrap_or(px.len());
        println!(
            "V crash: depth {drop:.3}, trough {trough}, back in at guard 1 {b1}, guard 4 {b4}"
        );
        assert!(b4 + 10 <= b1, "guard 4 back at {b4}, guard 1 at {b1}");
        // And never later than guard 1 anywhere on the path.
        for k in 0..px.len() {
            assert!(
                m1[k] == 0.0 || m4[k] > 0.0,
                "bar {k}: guard 4 out, guard 1 in"
            );
        }

        // The same through a strategy: the bar from which `Fixed` under guard 4 holds shares.
        let mut rng = Lcg(3);
        let mut data = HashMap::new();
        for s in ["TQQQ", "S1"] {
            let p: Vec<f64> = px.iter().map(|v| v * (1.0 + 0.002 * rng.gauss())).collect();
            data.insert(s.to_string(), path_bars(&p, 0.005));
        }
        let syms = ["TQQQ".to_string(), "S1".to_string()];
        let back = |level: f64| {
            let mut p: HashMap<String, f64> = crate::strategies::guard::guard_params()
                .into_iter()
                .map(|s| (s.key, s.default))
                .collect();
            p.insert("guard".into(), level);
            let p = Params(p);
            let mut probe = Held {
                g: guarded(Fixed, &p, IndexSyms::All),
                held: Vec::new(),
            };
            run_strategy(&req("buy_hold"), &mut probe, &syms, &data).unwrap();
            probe
                .held
                .iter()
                .find(|(i, h)| *i > trough && *h)
                .map(|(i, _)| *i)
                .unwrap_or(usize::MAX)
        };
        let (s1, s4) = (back(1.0), back(4.0));
        println!("V crash, Fixed holds shares again at guard 1 {s1}, guard 4 {s4}");
        assert!(s4 < s1, "strategy back at guard 4 {s4}, guard 1 {s1}");
    }

    /// Records, at each bar, whether TQQQ shares are held going in.
    struct Held {
        g: Box<dyn Strategy>,
        held: Vec<(usize, bool)>,
    }
    impl Strategy for Held {
        fn info(&self) -> StrategyInfo {
            self.g.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            self.held.push((ctx.i, ctx.shares("TQQQ") > 0.0));
            self.g.on_bar(ctx);
        }
    }

    #[test]
    fn cheaper_modes_hold_more_in_a_steady_uptrend() {
        // A steady rise: about 15% a year at 16% vol, 1500 bars.
        let px = index_path(11, 1500, &[]);
        let mean = |ms: &[f64]| ms[300..].iter().sum::<f64>() / (ms.len() - 300) as f64;
        let (e1, e3, e4) = (
            mean(&multipliers(1, &px)),
            mean(&multipliers(3, &px)),
            mean(&multipliers(4, &px)),
        );
        println!("uptrend mean exposure: guard 1 {e1:.3}, guard 3 {e3:.3}, guard 4 {e4:.3}");
        assert!(e3 > e1 + 0.02, "guard 3 {e3} vs guard 1 {e1}");
        assert!(e4 > e1 + 0.02, "guard 4 {e4} vs guard 1 {e1}");
        assert!(e3 > 0.9, "guard 3 {e3}");
    }

    #[test]
    fn scaled_guard_factors() {
        let calm: Vec<f64> = (0..300).map(|k| 100.0 * 1.001f64.powi(k)).collect();
        let cfg = GuardConfig::defaults(3);
        let at = |c: &[f64], vix: Option<f64>, v3: Option<f64>| {
            CrashGuard::new(cfg).step(&[c], vix, v3, 1.0)
        };
        assert_eq!(at(&calm, Some(20.0), Some(21.0)), 1.0);
        // VIX signals halve rather than exit, and stack.
        assert_eq!(at(&calm, Some(20.0), Some(19.0)), 0.5, "inversion");
        assert_eq!(at(&calm, Some(40.0), None), 0.5, "VIX level");
        assert_eq!(
            at(&calm, Some(40.0), Some(30.0)),
            0.2,
            "both: 0.25, floored"
        );
        // Below the SMA: a ramp from 1 down to the floor, never to zero.
        let mut fall = calm.clone();
        let mut ms = Vec::new();
        let mut g = CrashGuard::new(GuardConfig { tvol: 0.0, ..cfg });
        for k in 1..120 {
            fall.push(calm[299] * 0.995f64.powi(k));
            ms.push(g.step(&[&fall], None, None, 1.0));
        }
        assert!(ms.iter().all(|m| *m >= 0.2), "{ms:?}");
        assert!(ms.contains(&1.0) && ms.iter().any(|m| *m < 1.0 && *m > 0.25));
        assert_eq!(*ms.last().unwrap(), 0.2, "floor 0.25, floored to 0.2");
        // A vol burst three times the usual level: about tvol / 3 = 0.5.
        let mut rng = Lcg(5);
        let mut px = vec![100.0];
        for k in 1..400 {
            let sd = if k < 380 { 0.01 } else { 0.03 };
            let last = px[k - 1];
            px.push(last * (1.0 + 0.002 + sd * rng.gauss()));
        }
        let m = CrashGuard::new(GuardConfig { sma: 0, ..cfg }).step(&[&px], None, None, 1.0);
        assert!(m > 0.0 && m < 1.0, "vol factor {m}");
    }

    #[test]
    fn fast_reentry_cuts_the_synthetic_crash_too() {
        let data = crash_data();
        for (id, syms) in [
            (
                "high52_momentum",
                &["TQQQ", "S1", "S2", "S3", "S4", "S5"][..],
            ),
            ("lev_dual_momentum", &["TQQQ", "S1", "S2", "S3"][..]),
        ] {
            let mut base = with_syms(id, syms, &[]);
            base.start = Some(data["TQQQ"][300].t);
            let mut g4 = base.clone();
            g4.params.insert("guard".into(), 4.0);
            let a = run(&base, &data).unwrap();
            let b = run(&g4, &data).unwrap();
            println!(
                "{id}: drawdown {:.3} unguarded, {:.3} guard 4",
                a.metrics.max_drawdown, b.metrics.max_drawdown
            );
            assert!(
                b.metrics.max_drawdown < 0.75 * a.metrics.max_drawdown,
                "{id} guard 4: drawdown {} vs {}",
                b.metrics.max_drawdown,
                a.metrics.max_drawdown
            );
        }
    }
}

// ------------------------------------------------------------ round eleven (S99-S105)

const ROUND11: [&str; 7] = [
    "lev_sector_momentum",
    "lev_trend_atr",
    "lev_dip_contango",
    "lev_dual_speed",
    "lev_risk_parity",
    "beta_momentum_brake",
    "itm_leaps_trend",
];

mod round11 {
    use super::*;

    const N: usize = 1000;
    const CALM: usize = 600;
    const CRASH: usize = 150;

    /// Market-factor daily returns: a calm rise, a crash of about 60% over 150 bars at three
    /// times the vol, then a slow recovery.
    fn factor(rng: &mut Lcg) -> Vec<f64> {
        (0..N)
            .map(|k| {
                let (mu, sd) = if k < CALM {
                    (0.0006, 0.012)
                } else if k < CALM + CRASH {
                    (-0.006, 0.035)
                } else {
                    (0.001, 0.02)
                };
                if k == 0 {
                    0.0
                } else {
                    mu + sd * rng.gauss()
                }
            })
            .collect()
    }

    fn compound(rets: &[f64]) -> Vec<f64> {
        let mut x = 100.0;
        rets.iter()
            .map(|r| {
                x *= (1.0 + r).max(0.01);
                x
            })
            .collect()
    }

    /// Annualised vol (in VIX points) of the `n` returns ending at each bar.
    fn trailing_vol(rets: &[f64], n: usize) -> Vec<f64> {
        (0..rets.len())
            .map(|k| {
                let w = &rets[k.saturating_sub(n - 1)..=k];
                100.0 * crate::indicators::stdev_sample(w) * 252f64.sqrt()
            })
            .collect()
    }

    fn level_bars(x: &[f64]) -> Vec<Bar> {
        weekday_stamps(x.len())
            .into_iter()
            .zip(x)
            .map(|(t, &v)| Bar {
                t,
                open: v,
                high: v,
                low: v,
                close: v,
                adj_close: v,
                volume: 0.0,
            })
            .collect()
    }

    /// Every default symbol of the round-11 rules on one crashing market factor: 1x indices,
    /// 3x funds as daily-reset multiples (sector funds with their own noise), beta-1.5 single
    /// names, 3x Treasuries that fall with stocks in the crash (2022-like) and rise against
    /// them before it, 2x gold, and a VIX / VIX3M pair from the S&P's trailing 21- and 63-bar
    /// vol (so the term structure inverts as the crash starts).
    fn crash_market(seed: u64) -> HashMap<String, Vec<Bar>> {
        let mut rng = Lcg(seed);
        let f = factor(&mut rng);
        let mut m = HashMap::new();
        let put = |m: &mut HashMap<String, Vec<Bar>>, s: &str, r: &[f64]| {
            m.insert(s.to_string(), path_bars(&compound(r), 0.004));
        };
        let qqq: Vec<f64> = f.iter().map(|r| 1.2 * r + 0.004 * rng.gauss()).collect();
        let x3 = |r: &[f64]| r.iter().map(|x| 3.0 * x).collect::<Vec<f64>>();
        put(&mut m, "SPY", &f);
        put(&mut m, "QQQ", &qqq);
        put(&mut m, "UPRO", &x3(&f));
        put(&mut m, "TQQQ", &x3(&qqq));
        for s in ["TECL", "SOXL", "FAS", "CURE", "DRN", "UTSL", "LABU"] {
            let r: Vec<f64> = f.iter().map(|x| 3.0 * (x + 0.005 * rng.gauss())).collect();
            put(&mut m, s, &r);
        }
        for s in ["NVDA", "AMD", "TSLA", "META", "AVGO", "NFLX", "MU", "AMZN"] {
            let r: Vec<f64> = f.iter().map(|x| 1.5 * x + 0.015 * rng.gauss()).collect();
            put(&mut m, s, &r);
        }
        let bond: Vec<f64> = f
            .iter()
            .enumerate()
            .map(|(k, x)| {
                let crash = (CALM..CALM + CRASH).contains(&k);
                let (beta, mu) = if crash {
                    (0.15, -0.0005)
                } else {
                    (-0.3, 0.0002)
                };
                3.0 * (beta * x + mu + 0.004 * rng.gauss())
            })
            .collect();
        put(&mut m, "TMF", &bond);
        let gold: Vec<f64> = (0..N)
            .map(|_| 2.0 * (0.0002 + 0.008 * rng.gauss()))
            .collect();
        put(&mut m, "UGL", &gold);
        let v21 = trailing_vol(&f, 21);
        let v63: Vec<f64> = trailing_vol(&f, 63).iter().map(|v| v + 2.0).collect();
        m.insert("^VIX".into(), level_bars(&v21));
        m.insert("^VIX3M".into(), level_bars(&v63));
        m
    }

    /// Default request for `id` on its default symbols, trading from bar 300 (the earlier
    /// bars warm up the indicators), benchmarked on its first symbol.
    fn crash_req(id: &str) -> BacktestRequest {
        let info = catalog().into_iter().find(|i| i.id == id).unwrap();
        let syms: Vec<&str> = info.required_symbols.iter().map(|s| s.as_str()).collect();
        let mut r = with_syms(id, &syms, &[]);
        r.start = Some(weekday_stamps(301)[300]);
        r
    }

    #[test]
    fn additions_are_cited_bounded_and_call_only() {
        let cat = catalog();
        for id in ROUND11 {
            let i = cat
                .iter()
                .find(|i| i.id == id)
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(
                i.citation.contains("19") || i.citation.contains("20"),
                "{id}"
            );
            assert!(i.description.len() > 150, "{id}: describe it");
            assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
            assert!(crate::strategy_span(id).is_some(), "{id}: no source span");
            for spec in &i.params {
                for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                    let o = HashMap::from([(spec.key.clone(), bad)]);
                    assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
                }
            }
            assert!(!i.params.iter().any(|p| p.key == "guard"), "{id}");
            let ax = crate::grid::axes(
                id,
                crate::grid::GridCtx {
                    median_price: 100.0,
                    n_symbols: i.required_symbols.len(),
                },
            );
            let n = crate::grid::configs(id, &ax).len();
            assert!((10..=120).contains(&n), "{id}: {n} grid configs");
            if i.category == StrategyCategory::Options {
                assert!(i.description.contains("Synthetic"), "{id} must say so");
            }
        }
        let opts: Vec<&str> = ROUND11
            .iter()
            .copied()
            .filter(|id| {
                cat.iter()
                    .any(|i| i.id == *id && i.category == StrategyCategory::Options)
            })
            .collect();
        assert_eq!(opts, ["itm_leaps_trend"]);
        for id in ["lev_sector_momentum", "lev_dip_contango"] {
            let i = cat.iter().find(|i| i.id == id).unwrap();
            assert!(i.optional_symbols.iter().any(|s| s == "^VIX3M"), "{id}");
        }
    }

    #[test]
    fn additions_trade_on_the_synthetic_market_within_the_rules() {
        // `watched` fails on margin, short stock, any put leg, a naked short call or a weight
        // outside [0, 1].
        let data = market(1500);
        for id in ROUND11 {
            let (res, ws) = watched_weights(&req(id), &data);
            assert!(res.metrics.trades > 0, "{id} never traded");
            assert!(
                per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9),
                "{id}: more than 100% queued on one bar"
            );
            if res.synthetic_option_prices {
                assert!(
                    res.trades.iter().any(|t| t.label == "leapt"),
                    "{id}: no option trades"
                );
            }
        }
    }

    #[test]
    fn additions_respect_their_position_caps() {
        let data = market(1500);
        for (id, cap) in [
            ("lev_sector_momentum", 1.0 / 2.0),
            ("beta_momentum_brake", 1.0 / 3.0),
            ("lev_risk_parity", 0.6),
            ("lev_dual_speed", 1.0 / 2.0),
        ] {
            let (_, ws) = watched_weights(&req(id), &data);
            assert!(!ws.is_empty(), "{id}");
            assert!(
                ws.iter().all(|(_, _, w)| *w <= cap + 1e-9),
                "{id}: a weight above {cap}"
            );
        }
        // The signal index is never traded.
        for id in ["lev_sector_momentum", "lev_trend_atr", "lev_dip_contango"] {
            let (res, ws) = watched_weights(&req(id), &data);
            let info = catalog().into_iter().find(|i| i.id == id).unwrap();
            let sig = &info.required_symbols[0];
            assert!(ws.iter().all(|(_, s, _)| s != sig), "{id} traded {sig}");
            assert!(res.trades.iter().all(|t| &t.symbol != sig), "{id}");
        }
    }

    /// Records the largest premium of open calls as a share of equity.
    struct PremiumProbe {
        inner: Box<dyn Strategy>,
        worst: std::rc::Rc<std::cell::Cell<f64>>,
    }
    impl Strategy for PremiumProbe {
        fn info(&self) -> StrategyInfo {
            self.inner.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            let paid: f64 = ctx.combos().iter().map(|c| (-c.entry_cash).max(0.0)).sum();
            let share = paid / ctx.equity();
            self.worst.set(self.worst.get().max(share));
            self.inner.on_bar(ctx);
        }
    }

    #[test]
    fn leaps_premium_stays_under_its_cap() {
        let data = market(1500);
        let mut r = req("itm_leaps_trend");
        r.params = HashMap::from([
            ("exposure".to_string(), 2.0),
            ("delta".to_string(), 0.95),
            ("max_premium".to_string(), 0.2),
        ]);
        let (_, inner) = strategy(&r.strategy, &r.params).unwrap();
        let worst = std::rc::Rc::new(std::cell::Cell::new(0.0));
        let mut probe = PremiumProbe {
            inner,
            worst: worst.clone(),
        };
        let res = run_strategy(&r, &mut probe, &["QQQ".to_string()], &data).unwrap();
        assert!(res.trades.iter().any(|t| t.label == "leapt"));
        // The cap binds (the uncapped debit would be far above it) and holds, with a margin
        // for the day between sizing and fill.
        assert!(
            worst.get() > 0.1 && worst.get() <= 0.2 * 1.15,
            "premium share {}",
            worst.get()
        );
    }

    #[test]
    fn additions_do_not_look_ahead() {
        let data = market(1300);
        let cut = 1000;
        let mut poisoned = data.clone();
        for (sym, bars) in poisoned.iter_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 7 < 3 { 0.4 } else { 2.5 };
                if sym.starts_with('^') {
                    b.close *= f;
                    b.adj_close *= f;
                    continue;
                }
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        for id in ROUND11 {
            let a = run(&req(id), &data).unwrap();
            let b = run(&req(id), &poisoned).unwrap();
            for k in 0..cut {
                assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
            }
            let short = truncate(&data, cut);
            let c = run(&req(id), &short).unwrap();
            assert_eq!(&a.equity[..cut - 1], &c.equity[..cut - 1], "{id}");
        }
    }

    #[test]
    fn additions_keep_a_synthetic_crash_under_60_percent() {
        let fall = |px: &[Bar]| {
            let s = &px[CALM - 1..CALM + CRASH];
            1.0 - s.iter().map(|b| b.close).fold(f64::MAX, f64::min) / s[0].close
        };
        for seed in [2024, 7, 99, 1, 2] {
            let data = crash_market(seed);
            // The 3x funds themselves lose nearly everything in this world.
            for s in ["UPRO", "TQQQ"] {
                assert!(fall(&data[s]) > 0.85, "{seed} {s}: {}", fall(&data[s]));
            }
            for id in ROUND11 {
                let res = watched(&crash_req(id), &data);
                println!(
                    "seed {seed} {id}: max drawdown {:.3}, return {:.3}, {} trades",
                    res.metrics.max_drawdown, res.metrics.total_return, res.metrics.trades
                );
                assert!(res.metrics.trades > 0, "{seed} {id} never traded");
                assert!(
                    res.metrics.max_drawdown < 0.6,
                    "{seed} {id}: drawdown {}",
                    res.metrics.max_drawdown
                );
            }
        }
    }

    #[test]
    fn dip_contango_buys_only_in_contango() {
        let mut data = market(1500);
        let flat = |x: f64| level(1500, x);
        data.insert("^VIX".into(), flat(30.0));
        data.insert("^VIX3M".into(), flat(20.0));
        let inverted = run(&req("lev_dip_contango"), &data).unwrap();
        assert_eq!(inverted.metrics.trades, 0, "bought in backwardation");
        data.insert("^VIX".into(), flat(15.0));
        let calm = run(&req("lev_dip_contango"), &data).unwrap();
        assert!(calm.metrics.trades > 0);
        // Without the VIX series the contango test fails, so it stays in cash, as the
        // engine's note says; with the test off it trades.
        data.remove("^VIX");
        data.remove("^VIX3M");
        assert_eq!(
            run(&req("lev_dip_contango"), &data).unwrap().metrics.trades,
            0
        );
        let mut off = req("lev_dip_contango");
        off.params.insert("term".into(), 0.0);
        assert!(run(&off, &data).unwrap().metrics.trades > 0);
    }

    #[test]
    fn risk_parity_drops_bonds_that_fall_with_stocks() {
        let n = 900;
        let mut rng = Lcg(5);
        let eq: Vec<f64> = (0..n)
            .map(|k| {
                if k == 0 {
                    0.0
                } else {
                    0.0009 + 0.02 * rng.gauss()
                }
            })
            .collect();
        let gold: Vec<f64> = (0..n).map(|_| 0.0003 + 0.01 * rng.gauss()).collect();
        let held_bonds = |beta: f64, rng: &mut Lcg| {
            let bond: Vec<f64> = eq
                .iter()
                .map(|x| beta * x + 0.0006 + 0.004 * rng.gauss())
                .collect();
            let data = HashMap::from([
                ("UPRO".to_string(), path_bars(&compound(&eq), 0.004)),
                ("TMF".to_string(), path_bars(&compound(&bond), 0.004)),
                ("UGL".to_string(), path_bars(&compound(&gold), 0.004)),
            ]);
            let r = with_syms("lev_risk_parity", &["UPRO", "TMF", "UGL"], &[]);
            let (_, ws) = watched_weights(&r, &data);
            assert!(per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9));
            ws.iter().any(|(_, s, w)| s == "TMF" && *w > 0.0)
        };
        assert!(held_bonds(-0.4, &mut rng), "a hedging bond is held");
        assert!(
            !held_bonds(0.8, &mut rng),
            "a bond falling with stocks is not"
        );
    }

    #[test]
    fn dual_speed_exits_on_the_fast_average_and_waits_for_the_slow_one() {
        // A 400-bar rise, a 4% dip over 10 bars (below the 20-bar SMA, well above the
        // 200-bar one), then the rise resumes.
        let mut px = trend_px(400, 100.0, 0.0015);
        let top = px[px.len() - 1];
        px.extend((1..=10).map(|k| top * (1.0 - 0.004 * k as f64)));
        let low = px[px.len() - 1];
        px.extend((1..=100).map(|k| low * 1.0015f64.powi(k)));
        let lev: Vec<f64> = {
            let r: Vec<f64> = std::iter::once(0.0)
                .chain(px.windows(2).map(|w| 3.0 * (w[1] / w[0] - 1.0)))
                .collect();
            compound(&r)
        };
        let data = HashMap::from([
            ("IDX".to_string(), bars_of(&px)),
            ("LEV".to_string(), bars_of(&lev)),
        ]);
        let r = with_syms("lev_dual_speed", &["IDX", "LEV"], &[]);
        let (res, ws) = watched_weights(&r, &data);
        let exits: Vec<usize> = ws
            .iter()
            .filter(|(_, s, w)| s == "LEV" && *w == 0.0)
            .map(|x| x.0)
            .collect();
        assert!(
            exits.iter().any(|i| (400..412).contains(i)),
            "no exit in the dip: {exits:?}"
        );
        // Back in after the dip, once three closes sit above the fast SMA.
        assert!(
            ws.iter()
                .any(|(i, s, w)| s == "LEV" && *w > 0.0 && *i > 410 && *i < 450),
            "no re-entry"
        );
        assert!(res.trades.iter().all(|t| t.symbol == "LEV"));
    }
}

// ------------------------------------------------------------ round sixteen (S106-S108)

const ROUND16: [&str; 3] = ["consensus_trend", "consensus_lev", "consensus_calls"];

mod round16 {
    use super::*;

    #[test]
    fn consensus_rules_are_cited_bounded_and_call_only() {
        let cat = catalog();
        for id in ROUND16 {
            let i = cat
                .iter()
                .find(|i| i.id == id)
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(i.citation.contains("20"), "{id}");
            assert!(i.description.len() > 150, "{id}: describe it");
            assert!(crate::strategy_span(id).is_some(), "{id}: no source span");
            assert!(i.params.len() <= 3, "{id}: keep the parameters few");
            assert!(i.params.iter().any(|p| p.key == "panel"), "{id}");
            for spec in &i.params {
                for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                    let o = HashMap::from([(spec.key.clone(), bad)]);
                    assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
                }
            }
            let ax = crate::grid::axes(
                id,
                crate::grid::GridCtx {
                    median_price: 100.0,
                    n_symbols: i.required_symbols.len(),
                },
            );
            let n = crate::grid::configs(id, &ax).len();
            assert!((10..=120).contains(&n), "{id}: {n} grid configs");
            if i.category == StrategyCategory::Options {
                assert!(i.description.contains("Synthetic"), "{id} must say so");
            }
        }
        let opts: Vec<&str> = ROUND16
            .iter()
            .copied()
            .filter(|id| {
                cat.iter()
                    .any(|i| i.id == *id && i.category == StrategyCategory::Options)
            })
            .collect();
        assert_eq!(opts, ["consensus_calls"]);
    }

    #[test]
    fn consensus_rules_are_deterministic_and_trade_within_the_rules() {
        // `watched` fails on margin, short stock, any put leg, a naked short call or a weight
        // outside [0, 1].
        let data = market(1500);
        for id in ROUND16 {
            let (a, ws) = watched_weights(&req(id), &data);
            let b = run(&req(id), &data).unwrap();
            assert_eq!(a.equity, b.equity, "{id}: not deterministic");
            assert!(a.metrics.trades > 0, "{id} never traded");
            assert!(
                per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9),
                "{id}: more than 100% queued on one bar"
            );
            for p in [0.0, 1.0] {
                let mut r = req(id);
                r.params.insert("panel".into(), p);
                assert!(run(&r, &data).is_ok(), "{id} panel {p}");
            }
        }
        // The covered calls are written (and only calls: `watched` checks every leg).
        let (res, _) = watched_weights(&req("consensus_calls"), &data);
        assert!(res.trades.iter().any(|t| t.label == "cons_cc"));
    }

    #[test]
    fn consensus_rules_do_not_look_ahead() {
        let data = market(1300);
        let cut = 1000;
        let mut poisoned = data.clone();
        for (sym, bars) in poisoned.iter_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 7 < 3 { 0.4 } else { 2.5 };
                if sym.starts_with('^') {
                    b.close *= f;
                    b.adj_close *= f;
                    continue;
                }
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        for id in ROUND16 {
            let a = run(&req(id), &data).unwrap();
            let b = run(&req(id), &poisoned).unwrap();
            for k in 0..cut {
                assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
            }
            let short = truncate(&data, cut);
            let c = run(&req(id), &short).unwrap();
            assert_eq!(&a.equity[..cut - 1], &c.equity[..cut - 1], "{id}");
        }
    }

    /// Every panel symbol on one path: `up` bars rising, then falling, so trend votes turn.
    fn turning(n: usize, up: usize) -> HashMap<String, Vec<Bar>> {
        let info = catalog()
            .into_iter()
            .find(|i| i.id == "consensus_lev")
            .unwrap();
        let mut m = HashMap::new();
        for (k, s) in info.required_symbols.iter().enumerate() {
            let lev = match s.as_str() {
                "QLD" => 2.0,
                "TQQQ" => 3.0,
                _ => 1.0,
            };
            // (growth in the rise, in the fall); bonds keep rising, credit falls with stocks.
            let (g_up, g_down) = match s.as_str() {
                "IEF" => (0.0002, 0.0002),
                "HYG" => (0.0006, -0.002),
                _ => (0.0015, -0.003),
            };
            let px: Vec<f64> = (0..n)
                .scan(100.0 + k as f64, |x, i| {
                    let g = if i < up { g_up } else { g_down };
                    // A wobble that shrinks slowly: realised vol falls through the rise.
                    let a = 0.006 * (1.0 - 0.5 * i as f64 / n as f64);
                    let wob = if i % 2 == 0 { a } else { -a };
                    *x *= 1.0 + lev * (g + wob);
                    Some(*x)
                })
                .collect();
            m.insert(s.clone(), bars_of(&px));
        }
        m.insert("^IRX".into(), level(n, 1.0));
        m.insert("^VIX".into(), level(n, 14.0));
        m.insert("^VIX3M".into(), level(n, 17.0));
        m
    }

    #[test]
    fn exposure_follows_the_vote_and_its_tiers() {
        let (n, up) = (1200, 800);
        let data = turning(n, up);
        // consensus_trend: long in the rise at no more than full weight, out after the fall.
        let (_, ws) = watched_weights(&req("consensus_trend"), &data);
        let held = |ws: &[(usize, String, f64)], sym: &str, upto: usize| {
            ws.iter()
                .rfind(|(i, s, _)| s == sym && *i <= upto)
                .map_or(0.0, |x| x.2)
        };
        let w_up = held(&ws, "QQQ", up - 1);
        assert!(w_up > 0.5 && w_up <= 1.0, "weight in the rise {w_up}");
        assert_eq!(held(&ws, "QQQ", n - 1), 0.0, "still long after the fall");
        // consensus_lev: one holding at a time, all of it; in a calm rise the vote reaches 3x.
        let (_, ws) = watched_weights(&req("consensus_lev"), &data);
        assert!(ws.iter().all(|(_, _, w)| *w == 0.0 || *w == 1.0));
        for (i, _, _) in ws.iter().filter(|x| x.2 > 0.0) {
            let n_long = ws.iter().filter(|(j, _, w)| j == i && *w > 0.0).count();
            assert_eq!(n_long, 1, "bar {i}");
        }
        let lev_up = held(&ws, "QLD", up - 1) + held(&ws, "TQQQ", up - 1);
        assert_eq!(
            lev_up, 1.0,
            "no leverage in a calm rise with most rules long"
        );
        // Smoothed votes and the hysteresis keep tier changes rare.
        let changes = ws.iter().filter(|x| x.2 > 0.0).count();
        assert!(changes < 30, "{changes} tier changes");
        for s in ["QQQ", "QLD", "TQQQ"] {
            assert_eq!(held(&ws, s, n - 1), 0.0, "{s} held after the fall");
        }
        // A vol cap under the path's vol: never above 1x.
        let mut capped = req("consensus_lev");
        capped.params.insert("vol_cap".into(), 0.05);
        let (_, ws) = watched_weights(&capped, &data);
        assert!(ws.iter().all(|(_, s, w)| *w == 0.0 || s.as_str() == "QQQ"));
        assert!(ws.iter().any(|(_, s, w)| *w > 0.0 && s.as_str() == "QQQ"));
    }
}

// ------------------------------------------------------------ round seventeen (S109-S110)

const ROUND17: [&str; 2] = ["consensus_lev_braked", "consensus_slow"];

mod round17 {
    use super::*;

    #[test]
    fn braked_and_slow_consensus_rules_are_cited_bounded_and_share_only() {
        let cat = catalog();
        for id in ROUND17 {
            let i = cat
                .iter()
                .find(|i| i.id == id)
                .unwrap_or_else(|| panic!("{id} missing"));
            assert!(i.citation.contains("20"), "{id}");
            assert!(i.description.len() > 150, "{id}: describe it");
            assert!(crate::strategy_span(id).is_some(), "{id}: no source span");
            assert_eq!(i.category, StrategyCategory::Equity, "{id}");
            assert!(i.params.len() <= 3, "{id}: keep the parameters few");
            assert!(i.params.iter().any(|p| p.key == "panel"), "{id}");
            for spec in &i.params {
                for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                    let o = HashMap::from([(spec.key.clone(), bad)]);
                    assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
                }
            }
            let ax = crate::grid::axes(
                id,
                crate::grid::GridCtx {
                    median_price: 100.0,
                    n_symbols: i.required_symbols.len(),
                },
            );
            let n = crate::grid::configs(id, &ax).len();
            assert!((10..=120).contains(&n), "{id}: {n} grid configs");
        }
    }

    #[test]
    fn braked_and_slow_rules_are_deterministic_and_do_not_look_ahead() {
        let data = market(1300);
        let cut = 1000;
        let mut poisoned = data.clone();
        for (sym, bars) in poisoned.iter_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 7 < 3 { 0.4 } else { 2.5 };
                if sym.starts_with('^') {
                    b.close *= f;
                    b.adj_close *= f;
                    continue;
                }
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        for id in ROUND17 {
            // `watched` fails on margin, short stock, any option leg or a weight outside [0, 1].
            let (a, ws) = watched_weights(&req(id), &data);
            assert!(a.metrics.trades > 0, "{id} never traded");
            assert!(
                per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9),
                "{id}: more than 100% queued on one bar"
            );
            assert_eq!(run(&req(id), &data).unwrap().equity, a.equity, "{id}");
            let b = run(&req(id), &poisoned).unwrap();
            for k in 0..cut {
                assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
            }
            let c = run(&req(id), &truncate(&data, cut)).unwrap();
            assert_eq!(&a.equity[..cut - 1], &c.equity[..cut - 1], "{id}");
            for p in [0.0, 1.0] {
                let mut r = req(id);
                r.params.insert("panel".into(), p);
                assert!(run(&r, &data).is_ok(), "{id} panel {p}");
            }
        }
    }

    /// Every panel symbol on a calm rise (realised vol under 10%) with a 2-day dip of 1.5% a
    /// day at `dip` (twice that on the 2x fund, three times on the 3x), and, from `crash` on,
    /// a fall of 6% a day for 2 days before the rise resumes.
    fn rise_with_dip(n: usize, dip: usize, crash: usize) -> HashMap<String, Vec<Bar>> {
        let info = catalog()
            .into_iter()
            .find(|i| i.id == "consensus_lev_braked")
            .unwrap();
        let mut m = HashMap::new();
        for (k, s) in info.required_symbols.iter().enumerate() {
            let lev = match s.as_str() {
                "QLD" => 2.0,
                "TQQQ" => 3.0,
                _ => 1.0,
            };
            let bond = s == "IEF";
            let px: Vec<f64> = (0..n)
                .scan(100.0 + k as f64, |x, i| {
                    let g = if bond {
                        0.0002
                    } else if (dip..dip + 2).contains(&i) {
                        -0.015
                    } else if (crash..crash + 2).contains(&i) {
                        -0.06
                    } else {
                        0.0012
                    };
                    let wob = if bond { 0.0 } else { 0.003 };
                    let wob = if i % 2 == 0 { wob } else { -wob };
                    *x *= 1.0 + lev * (g + wob);
                    Some(*x)
                })
                .collect();
            m.insert(s.clone(), bars_of(&px));
        }
        m.insert("^IRX".into(), level(n, 1.0));
        m.insert("^VIX".into(), level(n, 14.0));
        m.insert("^VIX3M".into(), level(n, 17.0));
        m
    }

    fn held(ws: &[(usize, String, f64)], sym: &str, upto: usize) -> f64 {
        ws.iter()
            .rfind(|(i, s, _)| s == sym && *i <= upto)
            .map_or(0.0, |x| x.2)
    }

    fn levered(ws: &[(usize, String, f64)], upto: usize) -> bool {
        held(ws, "QLD", upto) + held(ws, "TQQQ", upto) > 0.0
    }

    #[test]
    fn the_brake_cuts_leverage_for_a_quarter_after_a_drawdown_then_rearms() {
        let (n, dip) = (1100, 700);
        let data = rise_with_dip(n, dip, n);
        // Brake off (a 50% drawdown never comes): a 3% dip in a calm rise keeps the leverage.
        let mut off = req("consensus_lev_braked");
        off.params.insert("dd_brake".into(), 0.5);
        let (_, ws) = watched_weights(&off, &data);
        assert!(levered(&ws, dip - 1), "no leverage in a calm rise");
        // The vote steps down on the dip and back up within a few weeks.
        assert!(
            levered(&ws, dip + 30),
            "the vote alone kept the leverage off"
        );
        // A 5% brake trips on the dip (6% to 9% on the fund held): at most 1x for 63 bars.
        let mut on = req("consensus_lev_braked");
        on.params.insert("dd_brake".into(), 0.05);
        let (_, ws) = watched_weights(&on, &data);
        assert!(levered(&ws, dip - 1));
        for i in dip + 3..dip + 60 {
            assert!(!levered(&ws, i), "levered at bar {i}, inside the cooldown");
            assert_eq!(held(&ws, "QQQ", i), 1.0, "bar {i}: the vote is long");
        }
        // Re-armed from the post-dip equity: leverage comes back in the calm rise.
        assert!(levered(&ws, dip + 120), "the brake never let go");
        assert!(ws.iter().all(|(_, _, w)| *w == 0.0 || *w == 1.0));
    }

    #[test]
    fn on_a_crash_the_braked_tiers_lose_less_than_the_unbraked() {
        // The dip lifts the vote to 3x (the dip entries buy it); two 6% days follow.
        let (n, dip, crash) = (1100, 700, 760);
        let data = rise_with_dip(n, dip, crash);
        let (lev, ws0) = watched_weights(&req("consensus_lev"), &data);
        let (braked, ws) = watched_weights(&req("consensus_lev_braked"), &data);
        assert_eq!(
            held(&ws0, "TQQQ", crash - 1),
            1.0,
            "not at 3x before the crash"
        );
        assert_eq!(held(&ws, "TQQQ", crash - 1), 1.0);
        // The braked rule is out of 2x and 3x at the first crash close, the unbraked a day later.
        assert!(!levered(&ws, crash));
        assert!(levered(&ws0, crash));
        assert!(
            braked.metrics.max_drawdown < lev.metrics.max_drawdown,
            "braked {} vs {}",
            braked.metrics.max_drawdown,
            lev.metrics.max_drawdown
        );
    }

    #[test]
    fn the_slow_consensus_checks_weekly_and_trades_rarely() {
        let data = market(1500);
        let (res, ws) = watched_weights(&req("consensus_slow"), &data);
        // All in or all out, only on the first bar of a week (or the first bar).
        let t = &data["QQQ"];
        let week = |i: usize| (t[i].t.div_euclid(86_400) + 3).div_euclid(7);
        for (i, _, w) in &ws {
            assert!(*w == 0.0 || *w == 1.0, "weight {w}");
            assert!(*i == 0 || week(*i) != week(i - 1), "bar {i} is mid-week");
        }
        let (_, fast_ws) = watched_weights(&req("consensus_trend"), &data);
        assert!(
            ws.len() * 3 < fast_ws.len(),
            "{} orders against {}",
            ws.len(),
            fast_ws.len()
        );
        // Wide bands: no buy before the vote is above `enter`, and enter = exit = 0.5 trades
        // at least as often as the default 0.6 / 0.4.
        let mut narrow = req("consensus_slow");
        narrow.params.insert("enter".into(), 0.5);
        narrow.params.insert("exit".into(), 0.5);
        let (n, _) = watched_weights(&narrow, &data);
        assert!(n.metrics.trades >= res.metrics.trades);
        let mut never = req("consensus_slow");
        never.params.insert("enter".into(), 1.0);
        let (z, _) = watched_weights(&never, &data);
        assert_eq!(z.metrics.trades, 0, "a vote is never above 1");
    }
}

// ------------------------------------------------------------ round twenty-one (S111)

const ROUND21: [&str; 1] = ["consensus_itm_calls"];

mod round21 {
    use super::*;
    use crate::engine::Order;
    use crate::strategies::consensus::{itm_premium_share, Panel, ITM_MAX_PREMIUM};

    const ID: &str = "consensus_itm_calls";
    const TAG: &str = "cons_itm";

    #[test]
    fn itm_calls_are_cited_bounded_call_only_and_trend_family() {
        let i = catalog().into_iter().find(|i| i.id == ID).unwrap();
        assert_eq!(i.category, StrategyCategory::Options);
        assert!(i.citation.contains("20") && i.description.len() > 150);
        assert!(crate::strategy_span(ID).is_some(), "no source span");
        assert!(i.required_symbols.iter().any(|s| s == "SPY"));
        let get = |k: &str| i.params.iter().find(|p| p.key == k).unwrap();
        for (k, d, lo, hi) in [
            ("delta", 0.8, 0.6, 0.95),
            ("dte", 90.0, 60.0, 120.0),
            ("roll_dte", 21.0, 7.0, 45.0),
            ("exposure", 1.5, 1.0, 2.0),
        ] {
            let p = get(k);
            assert_eq!((p.default, p.min, p.max), (d, lo, hi), "{k}");
        }
        for spec in &i.params {
            for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                let o = HashMap::from([(spec.key.clone(), bad)]);
                assert!(strategy(ID, &o).is_err(), "{}.{bad}", spec.key);
            }
        }
        let ax = crate::grid::axes(
            ID,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        let n = crate::grid::configs(ID, &ax).len();
        assert!((10..=120).contains(&n), "{n} grid configs");
    }

    #[test]
    fn sizing_sets_the_delta_adjusted_notional_and_caps_the_premium() {
        // 100 spot, a 0.8-delta call at 12: 1.5x equity of delta notional is 1.5 / 0.8 of
        // equity in underlying, so 1.875 x 12% = 22.5% of equity in premium (+3% room).
        let f = itm_premium_share(1.5, 12.0, 100.0, 0.8).unwrap();
        assert!((f - 1.5 * 12.0 * 1.03 / 80.0).abs() < 1e-12, "{f}");
        let contracts = f / 1.03 / (12.0 * 100.0);
        assert!((contracts * 100.0 * 100.0 * 0.8 - 1.5).abs() < 1e-9);
        // Never more than the cap, whatever the inputs.
        assert_eq!(
            itm_premium_share(2.0, 60.0, 100.0, 0.6),
            Some(ITM_MAX_PREMIUM)
        );
        const { assert!(ITM_MAX_PREMIUM < 1.0) };
        for bad in [
            (1.5, 0.0, 100.0, 0.8),
            (1.5, 10.0, 0.0, 0.8),
            (1.5, f64::NAN, 100.0, 0.8),
        ] {
            assert_eq!(itm_premium_share(bad.0, bad.1, bad.2, bad.3), None);
        }
    }

    /// Records the premium of each purchase as a share of equity, the opens and every vote-off
    /// bar's orders.
    struct Probe {
        inner: Box<dyn Strategy>,
        panel: Panel,
        threshold: f64,
        seen: std::collections::BTreeSet<u64>,
        out: std::rc::Rc<std::cell::RefCell<ProbeOut>>,
    }
    #[derive(Default)]
    struct ProbeOut {
        worst_share: f64,
        opened: usize,
        /// Bars with calls open that start with the vote off.
        off_with_calls: usize,
        bad: Vec<String>,
    }
    impl Strategy for Probe {
        fn info(&self) -> StrategyInfo {
            self.inner.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            let v = self.panel.vote(ctx);
            let combos: Vec<ComboView> =
                ctx.combos().into_iter().filter(|c| c.tag == TAG).collect();
            // Premium of calls bought at this bar's open, over equity at its close.
            let fresh: f64 = combos
                .iter()
                .filter(|c| !self.seen.contains(&c.id))
                .map(|c| (-c.entry_cash).max(0.0))
                .sum();
            self.seen.extend(combos.iter().map(|c| c.id));
            self.inner.on_bar(ctx);
            let mut o = self.out.borrow_mut();
            o.worst_share = o.worst_share.max(fresh / ctx.equity());
            let off = !(v >= self.threshold && v > 0.0);
            for q in ctx.queued() {
                if let Order::Open(c, _) = q {
                    o.opened += 1;
                    if off {
                        o.bad
                            .push(format!("bar {}: opened with the vote off", ctx.i));
                    }
                    if c.legs
                        .iter()
                        .any(|l| l.qty <= 0.0 || l.right != bm_core::OptionRight::Call)
                    {
                        o.bad.push(format!("bar {}: not a long call", ctx.i));
                    }
                }
            }
            if off && !combos.is_empty() {
                o.off_with_calls += 1;
                for c in &combos {
                    let closed = ctx
                        .queued()
                        .iter()
                        .any(|q| matches!(q, Order::Close(x) if *x == c.id));
                    if !closed {
                        o.bad.push(format!(
                            "bar {}: call {} kept with the vote off",
                            ctx.i, c.id
                        ));
                    }
                }
            }
        }
    }

    fn probe(r: &BacktestRequest, data: &HashMap<String, Vec<Bar>>) -> (BacktestResult, ProbeOut) {
        let (info, inner) = strategy(&r.strategy, &r.params).unwrap();
        let get = |k: &str| {
            r.params
                .get(k)
                .copied()
                .unwrap_or_else(|| info.params.iter().find(|p| p.key == k).unwrap().default)
        };
        let out = std::rc::Rc::new(std::cell::RefCell::new(ProbeOut::default()));
        let mut p = Probe {
            inner,
            panel: Panel::new(get("panel") as usize),
            threshold: get("threshold"),
            seen: Default::default(),
            out: out.clone(),
        };
        let res = run_strategy(r, &mut p, &info.required_symbols, data).unwrap();
        drop(p);
        let o = std::rc::Rc::try_unwrap(out).ok().unwrap().into_inner();
        (res, o)
    }

    /// A high-fear copy of `market`: the VIX near 45, so deep in-the-money calls cost more.
    fn fearful(n: usize) -> HashMap<String, Vec<Bar>> {
        let mut m = market(n);
        m.insert("^VIX".into(), index_series(7, n, 45.0, 2.0));
        m
    }

    #[test]
    fn calls_are_paid_from_cash_never_margin_and_close_when_the_vote_turns_off() {
        for (data, params) in [
            (market(1500), HashMap::new()),
            (
                fearful(1500),
                HashMap::from([("exposure".to_string(), 2.0), ("delta".to_string(), 0.95)]),
            ),
            (
                market(1500),
                HashMap::from([("exposure".to_string(), 2.0), ("delta".to_string(), 0.6)]),
            ),
        ] {
            let mut r = req(ID);
            r.params = params.clone();
            // `watched` fails on negative cash (margin), short stock, a put leg or an
            // uncovered short call.
            let w = watched(&r, &data);
            assert!(
                w.trades.iter().any(|t| t.label == TAG),
                "{params:?}: never bought calls"
            );
            let (res, o) = probe(&r, &data);
            assert_eq!(res.equity, w.equity, "deterministic");
            assert!(
                o.bad.is_empty(),
                "{params:?}: {:?}",
                &o.bad[..o.bad.len().min(5)]
            );
            assert!(o.opened > 3, "{params:?}: {} opens", o.opened);
            assert!(
                o.off_with_calls > 0,
                "{params:?}: the vote never turned off while long"
            );
            // The premium stays under the cap (with room for the night between sizing and
            // fill), so the cash it came from was always there.
            assert!(
                o.worst_share > 0.05 && o.worst_share <= ITM_MAX_PREMIUM * 1.15,
                "{params:?}: premium share {}",
                o.worst_share
            );
            assert!(res.equity.iter().all(|e| e.is_finite() && *e > 0.0));
            // No stock, ever: the rule holds calls or cash.
            assert!(res.trades.iter().all(|t| t.label == TAG), "{params:?}");
            assert!(res.trades.iter().all(|t| t.symbol == "SPY"));
        }
    }

    #[test]
    fn itm_calls_are_deterministic_and_do_not_look_ahead() {
        let data = market(1300);
        let cut = 1000;
        let mut poisoned = data.clone();
        for bars in poisoned.values_mut() {
            for (k, b) in bars[cut..].iter_mut().enumerate() {
                let f = if k % 7 < 3 { 0.6 } else { 1.8 };
                b.open *= f;
                b.high *= f * 1.1;
                b.low *= f * 0.9;
                b.close *= f;
                b.adj_close *= f;
            }
        }
        let a = run(&req(ID), &data).unwrap();
        assert_eq!(run(&req(ID), &data).unwrap().equity, a.equity);
        let b = run(&req(ID), &poisoned).unwrap();
        for k in 0..cut {
            assert_eq!(a.equity[k], b.equity[k], "bar {k}");
        }
        assert!(
            a.notes.iter().any(|n| n.contains("synthetic")),
            "{:?}",
            a.notes
        );
        assert!(a.metrics.trades > 0);
    }

    #[test]
    fn rolls_happen_before_expiry() {
        let data = market(1500);
        let res = run(&req(ID), &data).unwrap();
        let day = 86_400;
        let calls: Vec<&TradeRecord> = res.trades.iter().filter(|t| t.label == TAG).collect();
        assert!(calls.len() > 3);
        // Held at most about dte - roll_dte (90 - 21) calendar days plus the Friday snap.
        assert!(
            calls
                .iter()
                .all(|t| (t.exit_t - t.entry_t) <= (90 - 21 + 8) * day),
            "{:?}",
            calls.iter().map(|t| (t.exit_t - t.entry_t) / day).max()
        );
    }
}

// ------------------------------------------------------------ realistic option costs

mod realistic_option_costs {
    use super::*;

    fn on(mut r: BacktestRequest) -> BacktestRequest {
        r.realistic_option_costs = true;
        r
    }

    fn last(r: &BacktestResult) -> f64 {
        *r.equity.last().unwrap()
    }

    /// The full VIX term structure on top of `market`: backwardated at the front (VIX9D above
    /// VIX), in contango behind it.
    fn with_term(mut data: HashMap<String, Vec<Bar>>) -> HashMap<String, Vec<Bar>> {
        let vix: Vec<f64> = data["^VIX"].iter().map(|b| b.close).collect();
        let scaled = |f: f64| {
            let px: Vec<f64> = vix.iter().map(|v| v * f).collect();
            weekday_stamps(px.len())
                .into_iter()
                .zip(px)
                .map(|(t, x)| Bar {
                    t,
                    open: x,
                    high: x,
                    low: x,
                    close: x,
                    adj_close: x,
                    volume: 0.0,
                })
                .collect::<Vec<Bar>>()
        };
        data.insert("^VIX9D".into(), scaled(1.4));
        data.insert("^VIX3M".into(), scaled(1.1));
        data.insert("^VIX6M".into(), scaled(1.15));
        data
    }

    #[test]
    fn off_by_default_and_off_changes_nothing() {
        let d = BacktestRequest::default();
        assert!(!d.realistic_option_costs);
        assert_eq!(d.option_fill_fraction, None);
        // Extra term-structure series and a fill fraction are ignored while the option is off.
        let data = market(1500);
        let more = with_term(data.clone());
        for id in ["covered_call", "iron_condor", "golden_cross", "rsi2"] {
            let base = run(&req(id), &data).unwrap();
            let mut r = req(id);
            r.option_fill_fraction = Some(0.9);
            let same = run(&r, &more).unwrap();
            assert_eq!(base.equity, same.equity, "{id}");
            assert_eq!(base.trades, same.trades, "{id}");
            assert!(!same.notes.iter().any(|n| n.contains("Realistic")), "{id}");
        }
    }

    #[test]
    fn on_reprices_option_fills_and_says_so() {
        let data = market(1500);
        for id in ["covered_call", "iron_condor"] {
            let off = run(&req(id), &data).unwrap();
            let real = run(&on(req(id)), &data).unwrap();
            assert_ne!(last(&off), last(&real), "{id}");
            assert!(
                real.notes
                    .iter()
                    .any(|n| n.starts_with("Realistic option costs")),
                "{id}: {:?}",
                real.notes
            );
        }
        // Paying the far side of every quote costs more than filling at mid.
        let at = |k: f64| {
            let mut r = on(req("iron_condor"));
            r.option_fill_fraction = Some(k);
            last(&run(&r, &data).unwrap())
        };
        assert!(at(1.0) < at(0.5), "far {} mid {}", at(1.0), at(0.5));
        let mut bad = on(req("iron_condor"));
        bad.option_fill_fraction = Some(0.3);
        assert!(run(&bad, &data).is_err());
    }

    /// On a single name the model vol comes from realised vol, so the VIX level changes only
    /// the spread: with the option off it changes nothing, on a high VIX costs more.
    #[test]
    fn spreads_widen_when_vix_is_high() {
        let base = market(1500);
        let n = base["SPY"].len();
        let run_at = |vix: f64, realistic: bool| {
            let mut data = HashMap::from([("XYZ".to_string(), base["SPY"].clone())]);
            data.insert("^VIX".into(), level(n, vix));
            let mut r = req("covered_call");
            r.symbols = vec!["XYZ".into()];
            r.benchmark = Some("XYZ".into());
            r.realistic_option_costs = realistic;
            last(&run(&r, &data).unwrap())
        };
        assert_eq!(run_at(14.0, false), run_at(40.0, false));
        let (calm, stress) = (run_at(14.0, true), run_at(40.0, true));
        assert!(stress < calm, "VIX 40 {stress} vs VIX 14 {calm}");
    }

    #[test]
    fn spy_vol_follows_the_term_structure_when_loaded() {
        let mut data = market(1500);
        let term = with_term(data.clone());
        data.remove("^VIX3M");
        let flat = run(&on(req("covered_call")), &data).unwrap();
        let curve = run(&on(req("covered_call")), &term).unwrap();
        assert_ne!(last(&flat), last(&curve));
        assert!(curve
            .notes
            .iter()
            .any(|n| n.contains("term structure") && n.contains("^VIX9D")));
        assert!(flat.notes.iter().any(|n| n.contains("flat across tenors")));
    }

    #[test]
    fn cash_earns_the_bond_equivalent_yield_and_a_missing_irx_is_noted() {
        let data = market(1500);
        // rsi2 sits mostly in cash, so the yield conversion shows in its result.
        let off = run(&req("rsi2"), &data).unwrap();
        let real = run(&on(req("rsi2")), &data).unwrap();
        assert!(
            last(&real) > last(&off),
            "{} vs {}",
            last(&real),
            last(&off)
        );
        assert!(real.notes.iter().any(|n| n.contains("bond-equivalent")));
        assert!(!off.notes.iter().any(|n| n.contains("bond-equivalent")));

        let mut no_irx = data.clone();
        no_irx.remove("^IRX");
        let r = run(&req("rsi2"), &no_irx).unwrap();
        assert!(
            r.notes.iter().any(|n| n.contains("assumed 2%")),
            "{:?}",
            r.notes
        );

        // ^IRX that starts late: the bars before its first print are noted too.
        let mut late = data.clone();
        let irx = late.remove("^IRX").unwrap();
        late.insert("^IRX".into(), irx[300..].to_vec());
        let r = run(&req("rsi2"), &late).unwrap();
        assert!(
            r.notes
                .iter()
                .any(|n| n.contains("no value for the first") && n.contains("assumed 2%")),
            "{:?}",
            r.notes
        );
        assert!(!off.notes.iter().any(|n| n.contains("assumed 2%")));
    }
}

// ------------------------------------------------------------ volume-aware fills

/// Buys `w` of equity in SPY on bar 29's close (filled at bar 30's open).
struct BuyOnBar29(f64);
impl Strategy for BuyOnBar29 {
    fn info(&self) -> StrategyInfo {
        Probe { seen: vec![] }.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        if ctx.i == 29 {
            ctx.set_weight("SPY", self.0);
        }
    }
}

fn with_volume(data: &HashMap<String, Vec<Bar>>, volume: f64) -> HashMap<String, Vec<Bar>> {
    let mut d = data.clone();
    for b in d.get_mut("SPY").unwrap() {
        b.volume = volume;
    }
    d
}

#[test]
fn impact_off_changes_nothing_and_charges_by_size_when_on() {
    let data = market(60);
    let spy = ["SPY".to_string()];
    let mut r = req("probe");
    r.slippage_bps = 0.0;
    let flat = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    // Explicit 0 = the default.
    r.impact = 0.0;
    let off = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    assert_eq!(flat.equity, off.equity);

    // On: the fill pays sigma x sqrt(order / ADV) from bars 10..30 (raw close x volume).
    r.impact = 1.0;
    let thin = with_volume(&data, 50.0);
    let on = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &thin).unwrap();
    let bars = &thin["SPY"];
    let adv = bars[10..30].iter().map(|b| b.close * b.volume).sum::<f64>() / 20.0;
    let rets: Vec<f64> = (10..30)
        .map(|k| bars[k].adj_close / bars[k - 1].adj_close - 1.0)
        .collect();
    let mean = rets.iter().sum::<f64>() / 20.0;
    let sigma = (rets.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 19.0).sqrt();
    let f = bars[30].adj_close / bars[30].close;
    let open = bars[30].open * f;
    // Cash at the fill, read off the free fill (it bought eq / open shares).
    let eq = flat.equity[30] / bars[30].adj_close * open;
    let cost = (sigma * (eq / adv).sqrt()).min(crate::engine::IMPACT_CAP);
    assert!(cost > 0.0005, "thin volume must cost something: {cost}");
    let expect = eq / (open * (1.0 + cost)) * bars[30].adj_close;
    assert!(
        (on.equity[30] - expect).abs() < 1e-6 * expect,
        "{} vs {expect}",
        on.equity[30]
    );
    assert!(on.equity[30] < flat.equity[30]);

    // Deep volume: the same order costs almost nothing extra.
    let deep = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &with_volume(&data, 1e12)).unwrap();
    assert!((deep.equity[30] - flat.equity[30]).abs() < 1e-4 * flat.equity[30]);

    // A smaller order pays a smaller fraction (square root of size).
    let small = run_strategy(&r, &mut BuyOnBar29(0.1), &spy, &thin).unwrap();
    let mut rf = r.clone();
    rf.impact = 0.0;
    let small_flat = run_strategy(&rf, &mut BuyOnBar29(0.1), &spy, &thin).unwrap();
    let frac = |a: f64, b: f64, base: f64| (b - a) / base;
    let big_loss = frac(on.equity[30], flat.equity[30], 1.0 * flat.equity[30]);
    let small_loss = frac(
        small.equity[30],
        small_flat.equity[30],
        0.1 * small_flat.equity[30],
    );
    assert!(small_loss < big_loss * 0.5, "{small_loss} vs {big_loss}");
}

#[test]
fn impact_skips_series_without_volume() {
    // No volume history: flat slippage only, whatever the coefficient.
    let data = with_volume(&market(60), 0.0);
    let spy = ["SPY".to_string()];
    let mut r = req("probe");
    let flat = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    r.impact = 5.0;
    let on = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    assert_eq!(flat.equity, on.equity);
}

#[test]
fn impact_is_capped() {
    let data = with_volume(&market(60), 1e-6);
    let spy = ["SPY".to_string()];
    let mut r = req("probe");
    r.slippage_bps = 0.0;
    r.impact = 1e6;
    let on = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    r.impact = 0.0;
    let flat = run_strategy(&r, &mut BuyOnBar29(1.0), &spy, &data).unwrap();
    let expect = flat.equity[30] / (1.0 + crate::engine::IMPACT_CAP);
    assert!((on.equity[30] - expect).abs() < 1e-6 * expect);
}

#[test]
fn luck_tests_measure_cash_at_the_rate_the_engine_pays() {
    use crate::stats::{returns, rf_series, rf_series_for};
    // A falling fund the golden cross never buys: the run sits in cash the whole time.
    let n = 400;
    let mut data = data_of(&[("DOWN", smooth(n, 100.0, -0.002))]);
    data.insert("^IRX".into(), level(n, 5.0));
    let mut r = with_syms("golden_cross", &["DOWN"], &[]);
    for realistic in [false, true] {
        r.realistic_option_costs = realistic;
        let res = run(&r, &data).unwrap();
        assert_eq!(res.metrics.trades, 0);
        let irx = data.get("^IRX").map(Vec::as_slice);
        let rf = rf_series_for(&r, &res.t, irx);
        let raw = rf_series(&res.t, irx);
        let want = if realistic {
            365.0 * 0.05 / (360.0 - 91.0 * 0.05)
        } else {
            0.05
        };
        assert!(rf.iter().all(|f| (f - want).abs() < 1e-12), "{realistic}");
        assert!(raw.iter().all(|f| (f - 0.05).abs() < 1e-12));
        // Cash earns what the rate series says, so its excess return is about nil.
        let ex: Vec<f64> = returns(&res.equity)
            .iter()
            .zip(&rf)
            .map(|(x, f)| x - f / 252.0)
            .collect();
        let mean = ex.iter().sum::<f64>() / ex.len() as f64;
        assert!(mean.abs() < 0.005 * want / 252.0, "{realistic}: {mean}");
        if realistic {
            // The discount rate understates that cash by about 0.13% a year at 5%.
            let gap = want - 0.05;
            assert!(gap > 0.001 && mean.abs() < 0.1 * gap / 252.0);
        }
    }
}

// --- round 28: leverage ---

const ROUND28_LEVERAGE: [&str; 3] = [
    "lrr_sma_leverage",
    "kelly_vol_leverage",
    "lev_balanced_vol_target",
];

mod round28_leverage {
    use super::*;
    use crate::strategies::leverage::blend;

    /// The last weight queued for each symbol up to and including bar `upto`.
    fn last_weights(ws: &[(usize, String, f64)], upto: usize) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for (i, s, w) in ws.iter().filter(|x| x.0 <= upto) {
            let _ = i;
            m.insert(s.clone(), *w);
        }
        m
    }

    fn w(m: &HashMap<String, f64>, s: &str) -> f64 {
        m.get(s).copied().unwrap_or(0.0)
    }

    #[test]
    fn leverage_rules_are_cited_bounded_and_have_a_source_span() {
        let cat = catalog();
        for id in ROUND28_LEVERAGE {
            let i = cat.iter().find(|i| i.id == id).unwrap();
            assert_eq!(i.category, StrategyCategory::Equity, "{id}");
            assert!(
                i.citation.contains("20") && i.description.len() > 300,
                "{id}"
            );
            assert!(crate::strategy_span(id).is_some(), "{id}: no source span");
            assert!(i.optional_symbols.iter().any(|s| s == "^IRX"), "{id}");
            assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
            for spec in &i.params {
                for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                    let o = HashMap::from([(spec.key.clone(), bad)]);
                    assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
                }
            }
            // Runs on the shared synthetic market without a breach (no weight above 1).
            let data = market(1500);
            let (_, ws) = watched_weights(&req(id), &data);
            for (bar, total) in per_bar(&ws) {
                assert!(total <= 1.0 + 1e-9, "{id}: bar {bar} asks {total}");
            }
        }
    }

    #[test]
    fn blend_builds_the_asked_leverage_from_the_index_and_the_fund() {
        let lev = |(a, b): (f64, f64), m: f64| a + m * b;
        for (l, m) in [
            (0.0, 3.0),
            (0.6, 3.0),
            (1.0, 3.0),
            (2.0, 3.0),
            (3.0, 3.0),
            (1.5, 2.0),
        ] {
            let x = blend(l, m, 1.0);
            assert!((lev(x, m) - l).abs() < 1e-12, "{l} on {m}x");
            assert!(x.0 + x.1 <= 1.0 + 1e-12 && x.0 >= 0.0 && x.1 >= 0.0);
        }
        assert_eq!(blend(2.0, 3.0, 1.0), (0.5, 0.5));
        assert_eq!(blend(0.6, 3.0, 1.0), (0.6, 0.0));
        // Below 1x the rest is cash; above the fund's multiple it is clamped; capital scales.
        assert_eq!(blend(9.0, 3.0, 1.0), (0.0, 1.0));
        assert_eq!(blend(f64::NAN, 3.0, 1.0), (0.0, 0.0));
        let (a, b) = blend(2.0, 3.0, 0.4);
        assert!((a - 0.2).abs() < 1e-12 && (b - 0.2).abs() < 1e-12);
    }

    #[test]
    fn lrr_holds_the_blend_above_the_sma_and_bills_or_the_defensive_fund_below() {
        let n = 520;
        // Up for 320 bars, then down hard: below the 200-bar SMA well before the end.
        let mut px = trend_px(320, 100.0, 0.002);
        let top = px[319];
        px.extend((1..=200).map(|k| top * (1.0 - 0.004 * k as f64)));
        let data = data_of(&[
            ("SPY", px.clone()),
            ("UPRO", trend_px(n, 50.0, 0.003)),
            ("SHY", trend_px(n, 80.0, 0.0001)),
        ]);
        let r = with_syms("lrr_sma_leverage", &["SPY", "UPRO"], &[]);
        let (_, ws) = watched_weights(&r, &data);
        let on = last_weights(&ws, 300);
        assert!((w(&on, "SPY") - 0.5).abs() < 1e-9 && (w(&on, "UPRO") - 0.5).abs() < 1e-9);
        let off = last_weights(&ws, n - 1);
        assert_eq!((w(&off, "SPY"), w(&off, "UPRO")), (0.0, 0.0));
        // Nothing before the SMA is warm.
        assert!(ws.iter().all(|x| x.0 >= 199));

        let r = with_syms("lrr_sma_leverage", &["SPY", "UPRO", "SHY"], &[("lev", 3.0)]);
        let (_, ws) = watched_weights(&r, &data);
        let on = last_weights(&ws, 300);
        assert_eq!(
            (w(&on, "SPY"), w(&on, "UPRO"), w(&on, "SHY")),
            (0.0, 1.0, 0.0)
        );
        let off = last_weights(&ws, n - 1);
        assert_eq!((w(&off, "UPRO"), w(&off, "SHY")), (0.0, 1.0));
    }

    #[test]
    fn kelly_levers_up_in_calm_markets_down_in_wild_ones_and_brakes_on_drawdown() {
        let n = 600;
        let calm = wobble_px(n, 100.0, 0.001, 0.002);
        let wild = wobble_px(n, 100.0, 0.001, 0.03);
        let fund = trend_px(n, 50.0, 0.002);
        let params = [("trend", 0.0), ("dd_brake", 0.0)];
        // Calm: half Kelly at a 0.4 Sharpe is far above the cap, so all in the 3x fund.
        let data = data_of(&[("SPY", calm.clone()), ("UPRO", fund.clone())]);
        let (_, ws) = watched_weights(
            &with_syms("kelly_vol_leverage", &["SPY", "UPRO"], &params),
            &data,
        );
        let m = last_weights(&ws, n - 1);
        assert!(
            (w(&m, "UPRO") - 1.0).abs() < 1e-9 && w(&m, "SPY") == 0.0,
            "{m:?}"
        );
        // Wild (about 48% vol): 0.5 x 0.4 x vol / vol^2 is under 1x, so no fund at all.
        let data = data_of(&[("SPY", wild), ("UPRO", fund.clone())]);
        let (_, ws) = watched_weights(
            &with_syms("kelly_vol_leverage", &["SPY", "UPRO"], &params),
            &data,
        );
        let m = last_weights(&ws, n - 1);
        assert!(
            w(&m, "UPRO") == 0.0 && w(&m, "SPY") > 0.2 && w(&m, "SPY") < 0.7,
            "{m:?}"
        );
        assert!(
            ws.iter().all(|x| x.0 >= 252),
            "needs the long vol window first"
        );

        // Brake: the fund collapses 40% while the calm index climbs; once the strategy's
        // own drawdown tops 20%, leverage is capped at 1x (the index only).
        let mut crash = fund.clone();
        for (k, x) in crash.iter_mut().enumerate().skip(400) {
            *x *= (1.0 - 0.02f64).powi((k - 399).min(25) as i32);
        }
        let data = data_of(&[("SPY", calm), ("UPRO", crash)]);
        let r = with_syms(
            "kelly_vol_leverage",
            &["SPY", "UPRO"],
            &[("trend", 0.0), ("dd_brake", 0.2)],
        );
        let (res, ws) = watched_weights(&r, &data);
        let before = last_weights(&ws, 399);
        assert!((w(&before, "UPRO") - 1.0).abs() < 1e-9);
        let after = last_weights(&ws, n - 1);
        assert!(w(&after, "UPRO") == 0.0 && (w(&after, "SPY") - 1.0).abs() < 1e-9);
        let peak = res.equity[..=420].iter().copied().fold(0.0, f64::max);
        let low = res.equity[400..].iter().copied().fold(f64::MAX, f64::min);
        assert!(low < 0.8 * peak, "the setup must breach the brake");
        // Braked to 1x on the calm index, the loss stops near the brake level.
        assert!(low > 0.6 * peak, "{low} vs {peak}");
    }

    #[test]
    fn kelly_trend_gate_holds_cash_below_the_sma() {
        let n = 520;
        let mut px = wobble_px(320, 100.0, 0.001, 0.002);
        let top = px[318];
        px.extend((1..=200).map(|k| top * (1.0 - 0.003 * k as f64)));
        let data = data_of(&[("SPY", px), ("UPRO", trend_px(n, 50.0, 0.002))]);
        let (_, ws) = watched_weights(
            &with_syms("kelly_vol_leverage", &["SPY", "UPRO"], &[]),
            &data,
        );
        let m = last_weights(&ws, n - 1);
        assert_eq!((w(&m, "SPY"), w(&m, "UPRO")), (0.0, 0.0));
        assert!(w(&last_weights(&ws, 315), "UPRO") > 0.0);
    }

    #[test]
    fn balanced_book_splits_capital_levers_each_sleeve_and_gates_bonds() {
        let n = 500;
        let spy = wobble_px(n, 100.0, 0.0008, 0.006);
        let tlt_up = wobble_px(n, 100.0, 0.0003, 0.004);
        let mut tlt_down = tlt_up[..300].to_vec();
        let top = tlt_down[298];
        tlt_down.extend((1..=200).map(|k| top * (1.0 - 0.002 * k as f64)));
        let data = |tlt: &[f64]| {
            data_of(&[
                ("SPY", spy.clone()),
                ("UPRO", trend_px(n, 50.0, 0.002)),
                ("TLT", tlt.to_vec()),
                ("TMF", trend_px(n, 20.0, 0.001)),
            ])
        };
        let r = with_syms(
            "lev_balanced_vol_target",
            &["SPY", "UPRO", "TLT", "TMF"],
            &[("target_vol", 0.15)],
        );
        let (_, ws) = watched_weights(&r, &data(&tlt_up));
        for (bar, total) in per_bar(&ws) {
            assert!(total <= 1.0 + 1e-9, "bar {bar}: {total}");
        }
        let m = last_weights(&ws, n - 1);
        // A low-vol mix is levered above 1x: every leg is held, and the split is 55/45.
        for s in ["SPY", "UPRO", "TLT", "TMF"] {
            assert!(w(&m, s) > 0.0, "{s}: {m:?}");
        }
        let eq = w(&m, "SPY") + w(&m, "UPRO");
        let bd = w(&m, "TLT") + w(&m, "TMF");
        assert!(
            (eq - 0.55).abs() < 1e-9 && (bd - 0.45).abs() < 1e-9,
            "{eq} {bd}"
        );
        // Same leverage on both sleeves: fund share of each sleeve is equal.
        assert!((w(&m, "UPRO") / eq - w(&m, "TMF") / bd).abs() < 1e-9);

        // Bonds below their 200-bar SMA: the bond sleeve goes to cash, stocks keep 55%.
        let (_, ws) = watched_weights(&r, &data(&tlt_down));
        let m = last_weights(&ws, n - 1);
        assert_eq!((w(&m, "TLT"), w(&m, "TMF")), (0.0, 0.0));
        assert!(w(&m, "SPY") + w(&m, "UPRO") <= 0.55 + 1e-9);
    }
}

// --- round 28: allocation ---

const ROUND28_ALLOCATION: [&str; 3] = [
    "adaptive_asset_allocation",
    "treasury_carry",
    "lev_century_trend",
];

#[test]
fn round28_allocation_additions_are_cited_bounded_and_registered() {
    let cat = catalog();
    for id in ROUND28_ALLOCATION {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(i.citation.contains("20"), "{id}");
        assert!(i.description.len() > 300, "{id}: describe it and its risk");
        assert!(!i.synthetic_options && i.optional_symbols.iter().any(|s| s == "^IRX"));
        assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
        for spec in &i.params {
            for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                let o = HashMap::from([(spec.key.clone(), bad)]);
                assert!(strategy(id, &o).is_err(), "{id}.{} = {bad}", spec.key);
            }
        }
        let ax = crate::grid::axes(
            id,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        assert!(!ax.is_empty(), "{id}: no grid");
    }
    let carry = cat.iter().find(|i| i.id == "treasury_carry").unwrap();
    for s in ["^TNX", "^FVX", "^TYX"] {
        assert!(carry.optional_symbols.iter().any(|x| x == s), "{s}");
    }
}

#[test]
fn min_var_matches_the_closed_form_and_stays_on_the_simplex() {
    use crate::strategies::allocation::min_var;
    // Uncorrelated: weights in proportion to 1 / variance.
    let w = min_var(&[vec![1.0, 0.0], vec![0.0, 4.0]]);
    assert!(
        (w[0] - 0.8).abs() < 1e-6 && (w[1] - 0.2).abs() < 1e-6,
        "{w:?}"
    );
    // A riskier asset strongly correlated with a calmer one gets nothing (long only).
    let w = min_var(&[
        vec![1.0, 1.8, 0.0],
        vec![1.8, 4.0, 0.0],
        vec![0.0, 0.0, 2.0],
    ]);
    assert!(w.iter().all(|x| *x >= 0.0) && (w.iter().sum::<f64>() - 1.0).abs() < 1e-9);
    assert!(w[1] < 1e-6, "{w:?}");
    assert!(w[0] > w[2] && w[2] > 0.2, "{w:?}");
}

#[test]
fn adaptive_asset_allocation_picks_momentum_and_leans_on_the_calm_asset() {
    let n = 500;
    let data = data_of(&[
        ("CALM", wobble_px(n, 50.0, 0.0008, 0.004)),
        ("WILD", wobble_px(n, 50.0, 0.0012, 0.03)),
        ("FALL", smooth(n, 50.0, -0.001)),
    ]);
    let syms = ["CALM", "WILD", "FALL"];
    let r = with_syms(
        "adaptive_asset_allocation",
        &syms,
        &[("top_k", 2.0), ("lookback", 63.0)],
    );
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    let mx = max_weight(&ws);
    assert!(!mx.contains_key("FALL"), "{mx:?}");
    let get = |k: &str| mx.get(k).copied().unwrap_or(0.0);
    assert!(get("CALM") > get("WILD"), "{mx:?}");
    assert!(per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9));
    // Three slots, the falling asset filtered out: a third of the book stays in cash.
    let r = with_syms("adaptive_asset_allocation", &syms, &[("top_k", 3.0)]);
    let (_, ws) = watched_weights(&r, &data);
    assert!(
        per_bar(&ws).values().all(|t| *t <= 2.0 / 3.0 + 1e-6),
        "{ws:?}"
    );
    // Without the filter the slot is filled.
    let r = with_syms(
        "adaptive_asset_allocation",
        &syms,
        &[("top_k", 3.0), ("abs_filter", 0.0)],
    );
    let (_, ws) = watched_weights(&r, &data);
    assert!(max_weight(&ws).contains_key("FALL"));
    // A vol target scales a calm basket up, never past 100% of equity.
    let calm = |tv: f64| {
        let r = with_syms(
            "adaptive_asset_allocation",
            &["CALM", "FALL"],
            &[("top_k", 1.0), ("target_vol", tv)],
        );
        let (_, ws) = watched_weights(&r, &data);
        max_weight(&ws).get("CALM").copied().unwrap_or(0.0)
    };
    let (lo, hi) = (calm(0.02), calm(0.5));
    assert!(
        lo > 0.0 && lo < 0.5 && hi > 0.99 && hi <= 1.0 + 1e-9,
        "{lo} {hi}"
    );
}

#[test]
fn treasury_carry_curve_math() {
    use crate::strategies::allocation::{carry_per_duration, par_duration, yield_at};
    let curve = [(0.25, 0.01), (5.0, 0.03), (10.0, 0.04), (30.0, 0.045)];
    assert!((yield_at(&curve, 0.1) - 0.01).abs() < 1e-12);
    assert!((yield_at(&curve, 7.5) - 0.035).abs() < 1e-12);
    assert!((yield_at(&curve, 40.0) - 0.045).abs() < 1e-12);
    // A 10-year par bond at 4%: modified duration 8.18 years.
    assert!((par_duration(10.0, 0.04) - 8.18).abs() < 0.01);
    assert!((par_duration(5.0, 0.0) - 5.0).abs() < 1e-9);
    // Steep front end: the 2-year earns the most per unit of duration.
    let c2 = carry_per_duration(&curve, 2.0);
    let c8 = carry_per_duration(&curve, 8.0);
    let c25 = carry_per_duration(&curve, 25.0);
    assert!(c2 > c8 && c8 > c25 && c25 > 0.0, "{c2} {c8} {c25}");
    // Inverted: every fund has negative carry.
    let inv = [(0.25, 0.05), (5.0, 0.04), (10.0, 0.038), (30.0, 0.04)];
    assert!(carry_per_duration(&inv, 2.0) < 0.0 && carry_per_duration(&inv, 8.0) < 0.0);
}

fn carry_data(n: usize, irx: f64, fvx: f64, tnx: f64, tyx: f64) -> HashMap<String, Vec<Bar>> {
    let mut d = data_of(&[
        ("SHY", smooth(n, 80.0, 0.0001)),
        ("IEF", smooth(n, 100.0, 0.0002)),
        ("TLT", smooth(n, 120.0, -0.0003)),
    ]);
    for (s, y) in [("^IRX", irx), ("^FVX", fvx), ("^TNX", tnx), ("^TYX", tyx)] {
        if y.is_finite() {
            d.insert(s.into(), level(n, y));
        }
    }
    d
}

#[test]
fn treasury_carry_holds_the_best_carry_and_goes_to_bills_when_inverted() {
    let n = 300;
    let syms = ["SHY", "IEF", "TLT"];
    let r = with_syms("treasury_carry", &syms, &[]);
    // Steep front end: all in the short fund.
    let res = watched(&r, &carry_data(n, 1.0, 3.0, 4.0, 4.5));
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "SHY"));
    // Front flat, back steep: the long fund earns the most per unit of duration.
    let res = watched(&r, &carry_data(n, 2.0, 2.05, 2.1, 6.0));
    assert!(res.metrics.trades > 0 && res.trades.iter().all(|t| t.symbol == "TLT"));
    // ...unless it has been falling and the momentum gate is on.
    let gated = with_syms("treasury_carry", &syms, &[("mom", 63.0)]);
    let res = watched(&gated, &carry_data(n, 2.0, 2.05, 2.1, 6.0));
    assert!(res.trades.iter().all(|t| t.symbol != "TLT"));
    // Inverted curve, or no 10-year print: cash.
    let res = watched(&r, &carry_data(n, 5.0, 4.0, 3.9, 4.0));
    assert_eq!(res.metrics.trades, 0);
    let res = watched(&r, &carry_data(n, 1.0, 3.0, f64::NAN, 4.5));
    assert_eq!(res.metrics.trades, 0);
    // Two funds held at half each.
    let two = with_syms("treasury_carry", &syms, &[("top_n", 2.0)]);
    let (_, ws) = watched_weights(&two, &carry_data(n, 1.0, 3.0, 4.0, 4.5));
    let mx = max_weight(&ws);
    assert!(
        mx.len() == 2 && mx.values().all(|w| (*w - 0.5).abs() < 1e-9),
        "{mx:?}"
    );
}

#[test]
fn lev_century_trend_reads_the_index_trades_the_fund_and_caps_risk() {
    let n = 600;
    let data = data_of(&[
        ("UP", wobble_px(n, 50.0, 0.0008, 0.008)),
        ("DOWN", wobble_px(n, 50.0, -0.0008, 0.008)),
        ("UP3", wobble_px(n, 20.0, 0.0024, 0.024)),
        ("DOWN3", wobble_px(n, 20.0, -0.0024, 0.024)),
    ]);
    let syms = ["UP", "DOWN", "UP3", "DOWN3"];
    let weights = |params: &[(&str, f64)]| {
        let r = with_syms("lev_century_trend", &syms, params);
        let (res, ws) = watched_weights(&r, &data);
        assert!(per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9));
        (res, max_weight(&ws))
    };
    let (res, mx) = weights(&[]);
    assert!(res.metrics.trades > 0);
    // Only the leveraged fund of the rising index is bought; signal symbols never are.
    assert!(mx.keys().all(|s| s == "UP3"), "{mx:?}");
    assert!(mx["UP3"] <= 0.6 + 1e-9);
    // A lower target holds less; the per-fund cap binds a high one.
    let (_, lo) = weights(&[("target_vol", 0.1)]);
    let (_, hi) = weights(&[("target_vol", 0.6), ("max_w", 1.0)]);
    assert!(
        lo["UP3"] < mx["UP3"] && hi["UP3"] > mx["UP3"],
        "{lo:?} {hi:?}"
    );
    // A sleeve without a trend leaves its risk in cash: the rising fund is not levered up to
    // the whole book's target, so it holds less than it would on its own.
    let r = with_syms(
        "lev_century_trend",
        &["UP", "UP3"],
        &[("target_vol", 0.3), ("max_w", 1.0)],
    );
    let (_, alone) = watched_weights(&r, &data);
    let (_, both) = weights(&[("target_vol", 0.3), ("max_w", 1.0)]);
    assert!(
        both["UP3"] < 0.9 * max_weight(&alone)["UP3"],
        "{both:?} {alone:?}"
    );
    // Unpaired: every symbol is its own signal, so the rising index is held too.
    let (_, un) = weights(&[("paired", 0.0)]);
    assert!(un.contains_key("UP") && un.contains_key("UP3") && !un.contains_key("DOWN"));
}

// --- round 28: volcarry ---

const VOLCARRY: [&str; 3] = ["short_vol_carry", "vol_curve_switch", "vrp_etp_switch"];

/// `n` weekdays of a VIX-futures market: the inverse fund (SVXY) drifts up `g` a day in
/// contango and loses `crash` in one session at bar `at` (VIX doubles that day); VIXY mirrors
/// it; SPY rises quietly. VIX / VIX3M at 15 / 18 (contango) unless `inverted`.
fn vol_market(
    n: usize,
    g: f64,
    at: usize,
    crash: f64,
    inverted: bool,
) -> HashMap<String, Vec<Bar>> {
    let mut sv = vec![100.0];
    let mut lv = vec![100.0];
    for k in 1..n {
        let r = if k == at {
            -crash
        } else {
            g * if k % 2 == 0 { 1.0 } else { 0.6 }
        };
        sv.push(sv[k - 1] * (1.0 + r));
        lv.push(lv[k - 1] * (1.0 - r).max(0.05));
    }
    let vix: Vec<f64> = (0..n)
        .map(|k| match (inverted, k >= at && k < at + 5) {
            (true, _) => 30.0,
            (false, true) => 35.0,
            (false, false) => 15.0,
        })
        .collect();
    let v3: Vec<f64> = (0..n)
        .map(|k| {
            if inverted {
                25.0
            } else {
                18.0 + 0.0 * k as f64
            }
        })
        .collect();
    let spy = trend_px(n, 100.0, 0.0004);
    let idx = |v: &[f64]| path_bars(v, 0.0);
    HashMap::from([
        ("SVXY".to_string(), bars_of(&sv)),
        ("VIXY".to_string(), bars_of(&lv)),
        ("SPY".to_string(), bars_of(&spy)),
        ("^VIX".to_string(), idx(&vix)),
        ("^VIX3M".to_string(), idx(&v3)),
    ])
}

#[test]
fn volcarry_rules_are_cited_capped_and_state_the_blowup_risk() {
    let cat = catalog();
    for id in VOLCARRY {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(i.citation.contains("20"), "{id}: citation year");
        assert!(
            i.description.contains("80-100%"),
            "{id}: say the one-day loss"
        );
        assert!(
            i.description.contains("5 Feb 2018"),
            "{id}: name the blow-up"
        );
        assert_eq!(i.required_symbols[0], "SVXY", "{id}");
        assert!(i.optional_symbols.iter().any(|s| s == "^VIX"), "{id}");
        let cap = i.params.iter().find(|p| p.key == "cap").unwrap();
        assert!(
            cap.max <= crate::strategies::volcarry_hard_cap() + 1e-12,
            "{id}"
        );
        for k in ["crash_stop", "vix_jump", "cool_off"] {
            assert!(i.params.iter().any(|p| p.key == k), "{id}: {k}");
        }
        // The cap cannot be raised past its bound.
        let mut r = req(id);
        r.params.insert("cap".into(), 0.9);
        assert!(
            run(&r, &vol_market(300, 0.002, 400, 0.0, false)).is_err(),
            "{id}"
        );
    }
}

#[test]
fn volcarry_a_one_day_wipeout_costs_at_most_the_cap() {
    // A 96% one-session loss of the inverse fund (5 Feb 2018) after a long calm run that
    // lets the position drift up: the trim keeps it near the cap, so the account loses at
    // most about half, and the breaker keeps the short side out for `cool_off` bars.
    let (n, at) = (400, 300);
    let data = vol_market(n, 0.004, at, 0.96, false);
    for id in VOLCARRY {
        let r = with_syms(
            id,
            &match id {
                "short_vol_carry" => vec!["SVXY"],
                "vol_curve_switch" => vec!["SVXY", "VIXY"],
                _ => vec!["SVXY", "VIXY", "SPY"],
            },
            &[("cap", 0.5)],
        );
        // vrp_etp_switch needs VIX above the S&P's realised vol: quiet SPY, VIX 15: rich.
        let (res, w) = watched_weights(&r, &data);
        let svxy: Vec<f64> = w.iter().filter(|x| x.1 == "SVXY").map(|x| x.2).collect();
        assert!(!svxy.is_empty(), "{id}: never short vol in contango");
        assert!(svxy.iter().all(|x| *x <= 0.5 + 1e-12), "{id}: {svxy:?}");
        let day = res
            .equity
            .windows(2)
            .map(|e| e[1] / e[0] - 1.0)
            .fold(0.0, f64::min);
        assert!(day > -0.56, "{id}: one-day loss {day}");
        assert!(
            day < -0.3,
            "{id}: the crash should have hit the capped position ({day})"
        );
        // No new SVXY order within `cool_off` (10) bars after the crash, other than the exit.
        let reentry = w
            .iter()
            .filter(|x| x.1 == "SVXY" && x.2 > 0.0 && x.0 > at)
            .map(|x| x.0)
            .min()
            .unwrap_or(n);
        assert!(reentry > at + 10, "{id}: back in at bar {reentry}");
    }
}

#[test]
fn volcarry_inverted_curve_or_missing_vix_keeps_the_short_side_out() {
    let n = 300;
    let inv = vol_market(n, 0.002, n + 1, 0.0, true);
    for id in ["short_vol_carry", "vol_curve_switch"] {
        let r = with_syms(
            id,
            if id == "short_vol_carry" {
                &["SVXY"]
            } else {
                &["SVXY", "VIXY"]
            },
            &[],
        );
        let (_, w) = watched_weights(&r, &inv);
        assert!(
            w.iter().all(|x| x.1 != "SVXY" || x.2 == 0.0),
            "{id}: short vol in backwardation"
        );
    }
    let mut none = vol_market(n, 0.002, n + 1, 0.0, false);
    none.remove("^VIX");
    for id in VOLCARRY {
        let syms: &[&str] = match id {
            "short_vol_carry" => &["SVXY"],
            "vol_curve_switch" => &["SVXY", "VIXY"],
            _ => &["SVXY", "VIXY", "SPY"],
        };
        let res = run(&with_syms(id, syms, &[]), &none).unwrap();
        assert_eq!(res.metrics.trades, 0, "{id}: traded without ^VIX");
    }
}

#[test]
fn vol_curve_switch_goes_long_vol_only_while_the_front_is_inverted_and_on_time() {
    let n = 300;
    let mut data = vol_market(n, 0.002, n + 1, 0.0, true);
    // VIX9D above VIX: the front still rising.
    data.insert("^VIX9D".into(), path_bars(&vec![34.0; n], 0.0));
    let r = with_syms("vol_curve_switch", &["SVXY", "VIXY"], &[("max_days", 5.0)]);
    let (_, w) = watched_weights(&r, &data);
    let longs: Vec<&(usize, String, f64)> = w.iter().filter(|x| x.1 == "VIXY").collect();
    assert!(longs.iter().any(|x| x.2 > 0.0), "never long vol");
    assert!(longs.iter().all(|x| x.2 <= 0.3 + 1e-12));
    // Opened once, closed after max_days, and not re-armed while the curve stays inverted.
    let opens = longs.iter().filter(|x| x.2 > 0.0).count();
    let first = longs.iter().find(|x| x.2 > 0.0).unwrap().0;
    let close = longs.iter().find(|x| x.2 == 0.0).map(|x| x.0).unwrap();
    assert_eq!(close - first, 5);
    assert!(opens <= 2, "{opens}");
    // VIX9D below VIX (the spike is already fading): no long trade.
    data.insert("^VIX9D".into(), path_bars(&vec![20.0; n], 0.0));
    let (_, w) = watched_weights(&r, &data);
    assert!(w.iter().all(|x| x.1 != "VIXY" || x.2 == 0.0));
}

#[test]
fn vrp_etp_switch_follows_the_sign_of_implied_minus_realised() {
    let n = 300;
    // SPY swinging 3% a day (realised vol near 48) under a VIX of 15: VRP negative.
    let px: Vec<f64> = (0..n)
        .map(|k| 100.0 * if k % 2 == 0 { 1.0 } else { 1.03 })
        .collect();
    let mut data = vol_market(n, 0.002, n + 1, 0.0, false);
    data.insert("SPY".into(), bars_of(&px));
    let r = with_syms("vrp_etp_switch", &["SVXY", "VIXY", "SPY"], &[]);
    let (_, w) = watched_weights(&r, &data);
    assert!(
        w.iter().all(|x| x.2 == 0.0),
        "cash when VRP < 0: {:?}",
        &w[..w.len().min(3)]
    );
    let r = with_syms(
        "vrp_etp_switch",
        &["SVXY", "VIXY", "SPY"],
        &[("long_w", 0.2)],
    );
    let (_, w) = watched_weights(&r, &data);
    assert!(w.iter().any(|x| x.1 == "VIXY" && (x.2 - 0.2).abs() < 1e-12));
    assert!(w.iter().all(|x| x.1 != "SVXY" || x.2 == 0.0));
}

// --- round 28: momentum ---

const ROUND28_MOMENTUM: [&str; 4] = [
    "residual_momentum",
    "risk_managed_momentum",
    "dynamic_momentum",
    "frog_momentum",
];

/// A market path and two names: `HB` is 2x the market with tiny noise (no stock-specific
/// return); `IDIO` is 0.5x the market whose own return turns from -0.1% to +0.2% a day for
/// the last 300 bars. HB has the bigger 12-1 total return, IDIO the bigger residual return.
fn beta_vs_idio(n: usize) -> HashMap<String, Vec<Bar>> {
    let mut rng = Lcg(28);
    let (mut m, mut hb, mut id) = (100.0, 100.0, 100.0);
    let (mut pm, mut ph, mut pi) = (vec![], vec![], vec![]);
    for k in 0..n {
        let rm = 0.002 + 0.012 * rng.gauss();
        let own = if k + 300 >= n { 0.002 } else { -0.001 };
        m *= 1.0 + rm;
        hb *= 1.0 + 2.0 * rm + 0.002 * rng.gauss();
        id *= 1.0 + 0.5 * rm + own + 0.006 * rng.gauss();
        pm.push(m);
        ph.push(hb);
        pi.push(id);
    }
    data_of(&[("SPY", pm), ("HB", ph), ("IDIO", pi)])
}

#[test]
fn round28_momentum_entries_are_cited_bounded_and_never_buy_spy() {
    let cat = catalog();
    for id in ROUND28_MOMENTUM {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("20") || i.citation.contains("19"),
            "{id}"
        );
        assert!(i.description.len() > 300, "{id}: describe it");
        assert!(i.description.contains("SPY"), "{id}: say what SPY does");
        assert_eq!(i.required_symbols[0], "SPY", "{id}");
        assert_eq!(i.required_symbols.len(), 51, "{id}: SPY + bm-lab LARGECAP");
        assert!(strategy(id, &HashMap::new()).is_ok(), "{id}");
    }
    let data = beta_vs_idio(900);
    for id in ROUND28_MOMENTUM {
        let r = with_syms(id, &["SPY", "HB", "IDIO"], &[("top_n", 1.0)]);
        let (res, ws) = watched_weights(&r, &data);
        assert!(res.metrics.trades > 0, "{id} never traded");
        assert!(
            ws.iter().all(|(_, s, w)| s != "SPY" || *w == 0.0),
            "{id} bought the market factor"
        );
        assert!(ws.iter().all(|(_, _, w)| *w <= 1.0 + 1e-12), "{id}");
    }
}

#[test]
fn residual_momentum_prefers_stock_specific_return_over_beta() {
    let data = beta_vs_idio(900);
    let syms = ["SPY", "HB", "IDIO"];
    // Plain 12-1 momentum (risk-managed, a high vol target = full exposure) holds the
    // high-beta name; residual momentum holds the one with stock-specific return.
    let plain = with_syms(
        "risk_managed_momentum",
        &syms,
        &[("top_n", 1.0), ("target_vol", 0.8)],
    );
    let (_, wp) = watched_weights(&plain, &data);
    let last_p = wp.iter().rev().find(|x| x.2 > 0.0).unwrap();
    assert_eq!(last_p.1, "HB");
    let resid = with_syms("residual_momentum", &syms, &[("top_n", 1.0)]);
    let (_, wr) = watched_weights(&resid, &data);
    let last_r = wr.iter().rev().find(|x| x.2 > 0.0).unwrap();
    assert_eq!(last_r.1, "IDIO");
    assert!(
        (last_r.2 - 1.0).abs() < 1e-12,
        "full weight with no vol target"
    );
    // Without SPY the equal-weight basket is the market: still runs, still never shorts.
    let r = with_syms("residual_momentum", &["HB", "IDIO"], &[("top_n", 1.0)]);
    let (res, _) = watched_weights(&r, &data);
    assert!(res.equity.iter().all(|e| e.is_finite() && *e > 0.0));
}

#[test]
fn risk_managed_momentum_scales_by_its_own_volatility() {
    let n = 700;
    let calm = walk(5, n, 100.0, 0.0015, 0.005);
    // Up 4.4% and down 3.6% on alternate days: ~63% vol, rising steadily.
    let mut x = 100.0;
    let wild: Vec<f64> = (0..n)
        .map(|k| {
            x *= if k % 2 == 0 { 1.044 } else { 0.964 };
            x
        })
        .collect();
    let mkt = walk(7, n, 100.0, 0.0005, 0.01);
    let run_one = |px: &Vec<f64>| {
        let data = data_of(&[
            ("SPY", mkt.clone()),
            ("AAA", px.clone()),
            ("ZZZ", trend_px(n, 50.0, -0.001)),
        ]);
        let r = with_syms(
            "risk_managed_momentum",
            &["SPY", "AAA", "ZZZ"],
            &[("top_n", 1.0), ("target_vol", 0.2)],
        );
        let (_, ws) = watched_weights(&r, &data);
        // Weights asked for AAA after the first year of its own history.
        ws.into_iter()
            .filter(|(i, s, w)| *i > 500 && s == "AAA" && *w > 0.0)
            .map(|x| x.2)
            .collect::<Vec<f64>>()
    };
    let (c, w) = (run_one(&calm), run_one(&wild));
    assert!(!c.is_empty() && !w.is_empty(), "{c:?} {w:?}");
    // Calm (8% vol): capped at full exposure. Wild (~63% vol): about 0.2 / 0.63.
    assert!(c.iter().all(|x| (*x - 1.0).abs() < 1e-9), "{c:?}");
    assert!(w.iter().all(|x| *x > 0.15 && *x < 0.5), "{w:?}");
}

#[test]
fn dynamic_momentum_goes_to_cash_in_a_volatile_bear_market() {
    // Market falls for two years and its vol doubles in the last six months; one stock rises.
    let n = 800;
    let mut rng = Lcg(11);
    let mut x = 100.0;
    let mkt: Vec<f64> = (0..n)
        .map(|k| {
            let v = if k + 150 >= n { 0.03 } else { 0.01 };
            x *= 1.0 - 0.0015 + v * rng.gauss();
            x
        })
        .collect();
    let data = data_of(&[
        ("SPY", mkt),
        ("UP", walk(3, n, 50.0, 0.002, 0.004)),
        ("DOWN", trend_px(n, 50.0, -0.001)),
    ]);
    let syms = ["SPY", "UP", "DOWN"];
    let late = |panic: f64| {
        let r = with_syms(
            "dynamic_momentum",
            &syms,
            &[("top_n", 1.0), ("panic", panic), ("target_vol", 0.8)],
        );
        let (_, ws) = watched_weights(&r, &data);
        ws.into_iter()
            .filter(|(i, s, _)| *i + 40 >= n && s == "UP")
            .map(|x| x.2)
            .collect::<Vec<f64>>()
    };
    let calm = late(0.0);
    assert!(
        !calm.is_empty() && calm.iter().all(|w| *w > 0.9),
        "{calm:?}"
    );
    let braked = late(2.0);
    assert!(
        !braked.is_empty() && braked.iter().all(|w| *w == 0.0),
        "{braked:?}"
    );
}

#[test]
fn frog_momentum_prefers_the_smooth_winner() {
    // Both double over the year. SMOOTH rises a little every day; JUMPY drifts down on most
    // days and jumps up every tenth day.
    let n = 400;
    let smooth: Vec<f64> = (0..n).map(|k| 50.0 * 1.0018f64.powi(k as i32)).collect();
    let mut x = 50.0;
    let jumpy: Vec<f64> = (0..n)
        .map(|k| {
            x *= if k % 10 == 9 { 1.035 } else { 0.9982 };
            x
        })
        .collect();
    assert!((smooth[n - 1] / jumpy[n - 1] - 1.0).abs() < 0.25);
    let data = data_of(&[
        ("SPY", trend_px(n, 100.0, 0.0005)),
        ("SMOOTH", smooth),
        ("JUMPY", jumpy),
    ]);
    let r = with_syms(
        "frog_momentum",
        &["SPY", "SMOOTH", "JUMPY"],
        &[("top_n", 1.0), ("pre_frac", 1.0)],
    );
    let (res, ws) = watched_weights(&r, &data);
    assert!(res.metrics.trades > 0);
    assert!(
        ws.iter().filter(|x| x.2 > 0.0).all(|x| x.1 == "SMOOTH"),
        "{ws:?}"
    );
}

// --- round 28: ensemble ---

const ROUND28_ENSEMBLE: [&str; 3] = ["turbo_ensemble", "kelly_ensemble", "turbo_dip_ensemble"];

mod round28_ensemble {
    use super::*;

    const UNDER: [&str; 4] = ["SPY", "QQQ", "TLT", "GLD"];
    const TWINS: [(&str, usize, f64); 4] = [
        ("UPRO", 0, 3.0),
        ("TQQQ", 1, 3.0),
        ("TMF", 2, 3.0),
        ("UGL", 3, 2.0),
    ];

    fn closes(rets: &[f64]) -> Vec<f64> {
        let mut x = 100.0;
        rets.iter()
            .map(|r| {
                x *= (1.0 + r).max(0.01);
                x
            })
            .collect()
    }

    /// The four underlyings from daily returns (`mu`, `sd` per symbol; QQQ shares most of
    /// SPY's shock), their exact k-times twins and a flat 2% bill rate.
    fn ens_market(seed: u64, n: usize, spec: [(f64, f64); 4]) -> HashMap<String, Vec<Bar>> {
        let mut rng = Lcg(seed);
        let mut rets: Vec<Vec<f64>> = vec![Vec::new(); 4];
        for k in 0..n {
            let z = rng.gauss();
            for (j, (mu, sd)) in spec.iter().enumerate() {
                let shock = if j == 1 {
                    0.8 * z + 0.6 * rng.gauss()
                } else if j == 0 {
                    z
                } else {
                    rng.gauss()
                };
                rets[j].push(if k == 0 { 0.0 } else { mu + sd * shock });
            }
        }
        series_from(&rets)
    }

    fn series_from(rets: &[Vec<f64>]) -> HashMap<String, Vec<Bar>> {
        let n = rets[0].len();
        let mut m = HashMap::new();
        for (j, s) in UNDER.iter().enumerate() {
            m.insert(s.to_string(), path_bars(&closes(&rets[j]), 0.004));
        }
        for (s, j, k) in TWINS {
            let r: Vec<f64> = rets[j].iter().map(|x| k * x).collect();
            m.insert(s.to_string(), path_bars(&closes(&r), 0.004));
        }
        m.insert("^IRX".into(), level(n, 2.0));
        m
    }

    fn calm() -> HashMap<String, Vec<Bar>> {
        ens_market(
            281,
            1400,
            [
                (0.0006, 0.006),
                (0.0007, 0.007),
                (0.0002, 0.004),
                (0.0002, 0.005),
            ],
        )
    }

    fn run_with(
        id: &str,
        data: &HashMap<String, Vec<Bar>>,
        params: &[(&str, f64)],
        syms: &[&str],
    ) -> (BacktestResult, Vec<(usize, String, f64)>) {
        let r = with_syms(id, syms, params);
        watched_weights(&r, data)
    }

    const ALL: [&str; 8] = ["SPY", "QQQ", "TLT", "GLD", "UPRO", "TQQQ", "TMF", "UGL"];

    #[test]
    fn ensembles_are_cited_bounded_and_list_their_twins() {
        let cat = catalog();
        for id in ROUND28_ENSEMBLE {
            let info = cat
                .iter()
                .find(|i| i.id == id)
                .unwrap_or_else(|| panic!("{id}"));
            assert_eq!(
                info.required_symbols,
                ALL.map(String::from).to_vec(),
                "{id}"
            );
            assert_eq!((info.min_symbols, info.max_symbols), (4, 8), "{id}");
            assert!(info.description.contains("Risk, plainly"), "{id}");
            assert!(info.citation.contains("Grossman & Zhou"), "{id}");
        }
    }

    #[test]
    fn leverage_comes_only_from_twins_and_only_while_calm() {
        let data = calm();
        let hot = [("target_vol", 0.35), ("max_lev", 3.0)];
        for id in ROUND28_ENSEMBLE {
            let (_, ws) = run_with(id, &data, &hot, &ALL);
            assert!(
                per_bar(&ws).values().all(|t| *t <= 1.0 + 1e-9),
                "{id}: over 100%"
            );
            let twin = ws
                .iter()
                .any(|(_, s, w)| TWINS.iter().any(|t| t.0 == s) && *w > 0.0);
            assert!(
                twin,
                "{id}: a calm market at a 35% target should use the twins"
            );
            // Only the four plain funds: never above 1x, never a twin.
            let (_, plain) = run_with(id, &data, &hot, &UNDER);
            assert!(per_bar(&plain).values().all(|t| *t <= 1.0 + 1e-9), "{id}");
            assert!(
                plain.iter().all(|(_, s, _)| UNDER.contains(&s.as_str())),
                "{id}"
            );
        }
        // A wild index (about 48% vol): above `calm_vol`, so the twins are never bought.
        let wild = ens_market(
            282,
            1400,
            [
                (0.0008, 0.03),
                (0.0008, 0.03),
                (0.0002, 0.004),
                (0.0002, 0.005),
            ],
        );
        for id in ROUND28_ENSEMBLE {
            let (_, ws) = run_with(id, &wild, &hot, &ALL);
            assert!(
                ws.iter()
                    .all(|(_, s, w)| !TWINS.iter().any(|t| t.0 == s) || *w == 0.0),
                "{id}: levered while the index was wild"
            );
        }
    }

    #[test]
    fn ensembles_ignore_future_bars() {
        let data = calm();
        let t = &data["SPY"];
        let cut = (1000..t.len())
            .find(|&k| {
                crate::indicators::month_key(t[k].t) != crate::indicators::month_key(t[k - 1].t)
            })
            .unwrap();
        let short = truncate(&data, cut);
        for id in ROUND28_ENSEMBLE {
            let r = with_syms(id, &ALL, &[("target_vol", 0.35), ("max_lev", 3.0)]);
            let a = run(&r, &data).unwrap();
            let b = run(&r, &short).unwrap();
            for k in 0..cut {
                assert_eq!(a.equity[k], b.equity[k], "{id}: bar {k}");
            }
        }
    }

    #[test]
    fn kelly_drops_a_sleeve_that_loses_and_equal_risk_keeps_it() {
        // SPY slides at low vol: its vol-target sleeve loses steadily; QQQ, TLT, GLD rise.
        let data = ens_market(
            283,
            1400,
            [
                (-0.0004, 0.006),
                (0.0008, 0.007),
                (0.0003, 0.004),
                (0.0003, 0.005),
            ],
        );
        let spy_after = |ws: &[(usize, String, f64)]| {
            ws.iter()
                .filter(|(i, s, _)| *i > 700 && (s == "SPY" || s == "UPRO"))
                .map(|x| x.2)
                .fold(0.0f64, f64::max)
        };
        let (_, k) = run_with("kelly_ensemble", &data, &[], &ALL);
        let (_, t) = run_with("turbo_ensemble", &data, &[], &ALL);
        assert_eq!(spy_after(&k), 0.0, "kelly held the losing sleeve");
        assert!(spy_after(&t) > 0.05, "equal risk keeps every sleeve");
        assert!(
            k.iter().any(|(i, s, w)| *i > 700 && s == "QQQ" && *w > 0.0)
                || k.iter()
                    .any(|(i, s, w)| *i > 700 && s == "TQQQ" && *w > 0.0)
        );
    }

    #[test]
    fn drawdown_brake_cuts_the_loss_in_a_crash() {
        // A calm rise, then SPY and QQQ fall about 45% over 80 bars, then drift sideways.
        let mut rng = Lcg(284);
        let n = 1300;
        let mut rets: Vec<Vec<f64>> = vec![Vec::new(); 4];
        for k in 0..n {
            let (mu, sd) = if (900..980).contains(&k) {
                (-0.0075, 0.012)
            } else if k < 900 {
                (0.0006, 0.007)
            } else {
                (0.0, 0.01)
            };
            let z = rng.gauss();
            rets[0].push(if k == 0 { 0.0 } else { mu + sd * z });
            rets[1].push(if k == 0 {
                0.0
            } else {
                mu * 1.2 + sd * (0.8 * z + 0.6 * rng.gauss())
            });
            rets[2].push(if k == 0 {
                0.0
            } else {
                0.0001 + 0.004 * rng.gauss()
            });
            rets[3].push(if k == 0 {
                0.0
            } else {
                0.0001 + 0.005 * rng.gauss()
            });
        }
        let data = series_from(&rets);
        let base = [("target_vol", 0.35), ("max_lev", 3.0)];
        let dd = |extra: f64| {
            let mut p = base.to_vec();
            p.push(("dd_max", extra));
            run_with("turbo_ensemble", &data, &p, &ALL)
                .0
                .metrics
                .max_drawdown
        };
        let (braked, free) = (dd(0.25), dd(0.0));
        assert!(braked < free - 0.01, "brake {braked} vs none {free}");
    }

    #[test]
    fn dip_sleeve_adds_index_exposure_after_a_sharp_dip() {
        // SPY rises quietly, then falls 1.5% three days running at bar 700.
        let mut rng = Lcg(285);
        let n = 760;
        let mut rets: Vec<Vec<f64>> = vec![Vec::new(); 4];
        for k in 0..n {
            let z = rng.gauss();
            let spy = if (700..703).contains(&k) {
                -0.015
            } else {
                0.0008 + 0.004 * z
            };
            rets[0].push(if k == 0 { 0.0 } else { spy });
            rets[1].push(if k == 0 {
                0.0
            } else {
                0.0006 + 0.006 * rng.gauss()
            });
            rets[2].push(if k == 0 {
                0.0
            } else {
                0.0002 + 0.004 * rng.gauss()
            });
            rets[3].push(if k == 0 {
                0.0
            } else {
                0.0002 + 0.005 * rng.gauss()
            });
        }
        let data = series_from(&rets);
        // SPY-equivalent exposure queued at or before bar `i` (twin at 3x).
        let exposure = |ws: &[(usize, String, f64)], i: usize| {
            let mut cur: HashMap<&str, f64> = HashMap::new();
            for (b, s, w) in ws.iter().filter(|x| x.0 <= i) {
                let _ = b;
                cur.insert(s.as_str(), *w);
            }
            cur.get("SPY").copied().unwrap_or(0.0) + 3.0 * cur.get("UPRO").copied().unwrap_or(0.0)
        };
        let ratio = |id: &str| {
            let (_, ws) = run_with(id, &data, &[], &ALL);
            let before = exposure(&ws, 699);
            assert!(before > 0.0, "{id}: no SPY before the dip");
            exposure(&ws, 702) / before
        };
        let (dip, plain) = (ratio("turbo_dip_ensemble"), ratio("turbo_ensemble"));
        assert!(dip > 1.2 * plain, "dip sleeve {dip} vs plain {plain}");
    }
}

// --- round 28: reversion ---

const ROUND28_REVERSION: [&str; 5] = [
    "residual_reversal",
    "lev_ibs_dip",
    "three_day_hl",
    "connors_rsi",
    "ibs_rotation",
];

#[test]
fn round28_reversion_rules_are_cited_bounded_and_gridded() {
    let cat = catalog();
    for id in ROUND28_REVERSION {
        let i = cat
            .iter()
            .find(|i| i.id == id)
            .unwrap_or_else(|| panic!("{id} missing"));
        assert!(
            i.citation.contains("19") || i.citation.contains("20"),
            "{id}"
        );
        assert_eq!(i.category, StrategyCategory::Equity, "{id}");
        assert!(!i.synthetic_options, "{id}");
        let ax = crate::grid::axes(
            id,
            crate::grid::GridCtx {
                median_price: 100.0,
                n_symbols: i.required_symbols.len(),
            },
        );
        assert!(!ax.is_empty(), "{id} has no grid");
    }
    let lev = cat.iter().find(|i| i.id == "lev_ibs_dip").unwrap();
    assert!(lev.optional_symbols.iter().any(|s| s == "^VIX"));
    let rr = cat.iter().find(|i| i.id == "residual_reversal").unwrap();
    assert_eq!(rr.required_symbols[0], "SPY", "market proxy first");
}

#[test]
fn round28_reversion_rules_trade_the_synthetic_market_within_the_rules() {
    let data = market(1500);
    for id in ROUND28_REVERSION {
        let (res, ws) = watched_weights(&req(id), &data);
        assert!(res.metrics.trades > 0, "{id}: no trades");
        for (bar, w) in per_bar(&ws) {
            assert!(w <= 1.0 + 1e-9, "{id}: bar {bar} asks for {w}");
        }
    }
}

#[test]
fn residual_score_strips_beta_and_scales_by_residual_vol() {
    use crate::strategies::reversion::residual_score;
    // Market with a deterministic wobble; a 2x-beta stock has no residual, a stock that
    // drops 5% on its own in the formation window has a negative one.
    let n = 400;
    let mkt: Vec<f64> = wobble_px(n, 100.0, 0.0005, 0.01);
    let mr: Vec<f64> = mkt.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let mut beta2 = vec![50.0];
    let mut idio = vec![50.0];
    for (k, r) in mr.iter().enumerate() {
        beta2.push(beta2[k] * (1.0 + 2.0 * r));
        // A small own wobble before the formation window, a 5% own drop inside it.
        let own = if k == n - 15 {
            -0.05
        } else if k % 3 == 0 {
            0.002
        } else {
            -0.001
        };
        idio.push(idio[k] * (1.0 + r + own));
    }
    let raw = residual_score(&beta2, &mkt, 21, 1, 252, false).unwrap();
    assert!(raw.abs() < 1e-9, "pure beta leaves no residual: {raw}");
    let r = residual_score(&idio, &mkt, 21, 1, 252, false).unwrap();
    assert!((r + 0.05).abs() < 0.01, "residual {r}");
    let z = residual_score(&idio, &mkt, 21, 1, 252, true).unwrap();
    assert!(z < -3.0, "a 5% own drop is many residual sigmas: {z}");
    // The drop sits inside the skipped bars when skip is large enough: no longer counted.
    let skipped = residual_score(&idio, &mkt, 5, 15, 252, false).unwrap();
    assert!(skipped > -0.01, "{skipped}");
    assert!(residual_score(&idio[..200], &mkt[..200], 21, 1, 252, false).is_none());
}

#[test]
fn residual_reversal_buys_the_residual_loser_not_the_high_beta_faller() {
    let n = 400;
    // The market falls 10% over the last month; HIB (beta 2) falls 20% with it, IDIO falls
    // 8% on its own while the rest track the market.
    let mut mkt = wobble_px(n - 22, 100.0, 0.0008, 0.01);
    for _ in 0..22 {
        let last = *mkt.last().unwrap();
        mkt.push(last * (1.0 - 0.0048));
    }
    let mr: Vec<f64> = mkt.windows(2).map(|w| w[1] / w[0] - 1.0).collect();
    let follow = |beta: f64, own_drop_at: Option<usize>, wobble: f64| -> Vec<f64> {
        let mut v = vec![50.0];
        for (k, r) in mr.iter().enumerate() {
            let own = if Some(k) == own_drop_at {
                -0.08
            } else if k % 2 == 0 {
                wobble
            } else {
                -wobble
            };
            v.push(v[k] * (1.0 + beta * r + own));
        }
        v
    };
    let data = data_of(&[
        ("MKT", mkt.clone()),
        ("HIB", follow(2.0, None, 0.003)),
        ("IDIO", follow(1.0, Some(n - 12), 0.003)),
        ("A", follow(1.0, None, 0.004)),
        ("B", follow(0.8, None, 0.005)),
        ("C", follow(1.2, None, 0.002)),
    ]);
    let mut r = with_syms(
        "residual_reversal",
        &["MKT", "HIB", "IDIO", "A", "B", "C"],
        &[
            ("top_frac", 0.2),
            ("exit_frac", 0.2),
            ("rebalance", 1.0),
            ("scale", 0.0),
        ],
    );
    r.end = Some(data["MKT"][n - 2].t);
    let (_, ws) = watched_weights(&r, &data);
    let last_buy = ws.iter().rev().find(|w| w.2 > 0.0).expect("no buy");
    assert_eq!(last_buy.1, "IDIO", "{ws:?}");
    assert!(
        ws.iter().all(|w| w.1 != "MKT"),
        "the market proxy is never held"
    );
}

#[test]
fn residual_reversal_rank_bands_cut_turnover() {
    let data = market(1500);
    let trades = |exit_frac: f64| {
        let mut r = req("residual_reversal");
        r.params = HashMap::from([
            ("exit_frac".to_string(), exit_frac),
            ("rebalance".to_string(), 1.0),
        ]);
        run(&r, &data).unwrap().metrics.trades
    };
    let (narrow, wide) = (trades(0.1), trades(0.5));
    assert!(
        wide * 2 < narrow,
        "wide band {wide} trades vs narrow {narrow}"
    );
}

/// Uptrend closes with a weak close (IBS 0 on a down day) at bar `k`.
fn weak_close_at(n: usize, k: usize, g: f64) -> Vec<Bar> {
    let px: Vec<f64> = (0..n)
        .map(|j| {
            let base = 100.0 * (1.0 + g).powi(j as i32);
            if j == k {
                base * 0.98
            } else {
                base
            }
        })
        .collect();
    let mut bars = path_bars(&px, 0.002);
    bars[k].low = bars[k].close;
    bars
}

#[test]
fn lev_ibs_dip_buys_a_weak_close_in_an_uptrend_and_exits_on_strength() {
    let n = 320;
    let k = 280;
    let idx = weak_close_at(n, k, 0.002);
    let mut data = one_symbol("IDX", idx.clone());
    data.insert("LEV".into(), bars_of(&smooth(n, 50.0, 0.006)));
    let r = with_syms("lev_ibs_dip", &["IDX", "LEV"], &[]);
    let res = watched(&r, &data);
    assert!(!res.trades.is_empty(), "no trade after a weak close");
    assert!(res.trades.iter().all(|t| t.symbol == "LEV"));
    let entry = idx
        .iter()
        .position(|b| b.t == res.trades[0].entry_t)
        .unwrap();
    assert_eq!(entry, k + 1, "fills at the next open");
    let exit = idx
        .iter()
        .position(|b| b.t == res.trades[0].exit_t)
        .unwrap();
    assert!(
        exit <= k + 3,
        "the bounce above the prior high exits quickly: {exit}"
    );
    // A VIX above the cap blocks the entry.
    data.insert("^VIX".into(), level(n, 40.0));
    let capped = with_syms("lev_ibs_dip", &["IDX", "LEV"], &[("vix_max", 30.0)]);
    assert_eq!(watched(&capped, &data).metrics.trades, 0);
    // In a downtrend (below the 200-day SMA) it never buys.
    let down = weak_close_at(n, k, -0.002);
    data.insert("IDX".into(), down);
    data.remove("^VIX");
    assert_eq!(watched(&r, &data).metrics.trades, 0);
}

#[test]
fn three_day_hl_buys_three_lower_highs_and_lows_and_sells_above_the_sma() {
    let n = 300;
    let mut px = smooth(n, 100.0, 0.002);
    // Three lower closes in a row inside an uptrend, then recovery.
    let k = 260;
    for (j, f) in [(k - 2, 0.99), (k - 1, 0.98), (k, 0.97)] {
        px[j] = px[k - 3] * f;
    }
    let mut bars = path_bars(&px, 0.001);
    // Each of the three sessions has a lower high and a lower low than the one before.
    for j in k - 2..=k {
        bars[j].high = bars[j - 1].high * 0.995;
        bars[j].low = (bars[j - 1].low * 0.995).min(bars[j].close * 0.999);
    }
    let data = one_symbol("SPY", bars.clone());
    let res = watched(&with_syms("three_day_hl", &["SPY"], &[]), &data);
    assert_eq!(res.trades.len(), 1, "{:?}", res.trades);
    let entry = bars
        .iter()
        .position(|b| b.t == res.trades[0].entry_t)
        .unwrap();
    assert_eq!(entry, k + 1);
    assert!(res.trades[0].exit_t > res.trades[0].entry_t);
    // Two-symbol form: the signal is read from the first symbol, the second is traded.
    let mut two = data.clone();
    two.insert("LEV".into(), bars_of(&smooth(n, 30.0, 0.006)));
    let res = watched(&with_syms("three_day_hl", &["SPY", "LEV"], &[]), &two);
    assert_eq!(res.trades.len(), 1);
    assert_eq!(res.trades[0].symbol, "LEV");
    // Requiring four sessions: three are not enough.
    let res = watched(
        &with_syms("three_day_hl", &["SPY"], &[("days", 4.0)]),
        &data,
    );
    assert!(res.trades.is_empty());
}

#[test]
fn connors_rsi_is_bounded_low_after_drops_and_high_after_rises() {
    use crate::strategies::reversion::connors_rsi;
    let mut px = wobble_px(200, 100.0, 0.001, 0.004);
    assert!(connors_rsi(&px[..100]).is_none(), "needs 102 closes");
    let mid = connors_rsi(&px).unwrap();
    assert!((0.0..=100.0).contains(&mid));
    for j in 0..3 {
        let last = *px.last().unwrap();
        px.push(last * (0.985 - 0.005 * j as f64));
    }
    let low = connors_rsi(&px).unwrap();
    assert!(
        low < 15.0,
        "three falling closes, the last the worst: {low}"
    );
    for _ in 0..4 {
        let last = *px.last().unwrap();
        px.push(last * 1.02);
    }
    let high = connors_rsi(&px).unwrap();
    assert!(high > 80.0, "{high}");
}

#[test]
fn connors_rsi_rule_buys_dips_only_above_the_trend() {
    let n = 500;
    let data = one_symbol("IDX", bars_of(&dips(n, 0.003)));
    let res = watched(&with_syms("connors_rsi", &["IDX"], &[]), &data);
    assert!(res.metrics.trades >= 3, "{}", res.metrics.trades);
    assert!(res.metrics.exposure < 0.5);
    let down: Vec<f64> = dips(n, 0.003).iter().rev().copied().collect();
    let data = one_symbol("IDX", bars_of(&down));
    assert_eq!(
        watched(&with_syms("connors_rsi", &["IDX"], &[]), &data)
            .metrics
            .trades,
        0
    );
}

#[test]
fn ibs_rotation_fills_slots_with_the_weakest_closes() {
    let n = 300;
    let k = 260;
    // Three ETFs in an uptrend; on bar k, A closes on its low, B near its low, C on its high.
    let mut a = path_bars(&smooth(n, 100.0, 0.001), 0.003);
    let mut b = path_bars(&smooth(n, 80.0, 0.001), 0.003);
    let mut c = path_bars(&smooth(n, 60.0, 0.001), 0.003);
    a[k].low = a[k].close;
    b[k].low = b[k].close * 0.9995;
    c[k].high = c[k].close;
    let data = HashMap::from([
        ("A".to_string(), a.clone()),
        ("B".to_string(), b),
        ("C".to_string(), c),
    ]);
    let r = with_syms("ibs_rotation", &["A", "B", "C"], &[("slots", 1.0)]);
    let (res, ws) = watched_weights(&r, &data);
    let at_k: Vec<&(usize, String, f64)> = ws.iter().filter(|w| w.0 == k && w.2 > 0.0).collect();
    assert_eq!(at_k.len(), 1, "{ws:?}");
    assert_eq!(at_k[0].1, "A", "the weakest close takes the one slot");
    for (bar, w) in per_bar(&ws) {
        assert!(w <= 1.0 + 1e-9, "bar {bar}: {w}");
    }
    assert!(ws.iter().all(|w| w.2 <= 1.0 + 1e-12));
    assert!(res.metrics.trades >= 1);
    let r = with_syms("ibs_rotation", &["A", "B", "C"], &[("slots", 2.0)]);
    let (_, ws) = watched_weights(&r, &data);
    let mut at_k: Vec<String> = ws
        .iter()
        .filter(|w| w.0 == k && w.2 > 0.0)
        .map(|w| w.1.clone())
        .collect();
    at_k.sort();
    assert_eq!(at_k, vec!["A".to_string(), "B".to_string()]);
    assert!(ws
        .iter()
        .filter(|w| w.2 > 0.0)
        .all(|w| (w.2 - 0.5).abs() < 1e-12));
}

// --- round 28: optaggr ---

const ROUND28: [&str; 3] = ["levered_put_write", "vix_risk_reversal", "vix_collar"];

mod round28 {
    use super::*;
    use crate::engine::Order;
    use crate::strategies::optaggr::tranches;

    #[test]
    fn optaggr_entries_are_cited_bounded_synthetic_and_gridded() {
        let cat = catalog();
        for id in ROUND28 {
            let i = cat.iter().find(|i| i.id == id).unwrap();
            assert_eq!(i.category, StrategyCategory::Options, "{id}");
            assert!(i.synthetic_options, "{id}");
            assert!(
                i.citation.contains("20") && i.description.len() > 150,
                "{id}"
            );
            assert!(i.description.contains("Synthetic"), "{id}");
            assert!(i.description.contains("RISK") || id == "vix_collar", "{id}");
            assert!(crate::strategy_span(id).is_some(), "{id}: no source span");
            assert_eq!(i.required_symbols, vec!["SPY".to_string()], "{id}");
            assert!(i.optional_symbols.iter().any(|s| s == "^VIX"), "{id}");
            for spec in &i.params {
                assert!(spec.min <= spec.default && spec.default <= spec.max, "{id}");
                for bad in [spec.min - 1.0, spec.max + 1.0, f64::NAN] {
                    let o = HashMap::from([(spec.key.clone(), bad)]);
                    assert!(strategy(id, &o).is_err(), "{id}.{}={bad}", spec.key);
                }
            }
            let ax = crate::grid::axes(
                id,
                crate::grid::GridCtx {
                    median_price: 100.0,
                    n_symbols: 1,
                },
            );
            let n = crate::grid::configs(id, &ax).len();
            assert!((10..=120).contains(&n), "{id}: {n} grid configs");
        }
        let lpw = cat.iter().find(|i| i.id == "levered_put_write").unwrap();
        assert!(lpw.optional_symbols.iter().any(|s| s == "^VIX3M"));
    }

    #[test]
    fn tranches_split_evenly_and_never_exceed_the_cap() {
        assert_eq!(tranches(10, 3), vec![3, 3, 2, 2]);
        assert_eq!(tranches(6, 6), vec![6]);
        assert_eq!(tranches(7, 100), vec![7]);
        assert!(tranches(0, 5).is_empty() && tranches(5, 0).is_empty());
        for units in 1..60u64 {
            for cap in 1..15u64 {
                let t = tranches(units, cap);
                assert_eq!(t.iter().sum::<u64>(), units);
                assert!(t.iter().all(|&u| u >= 1 && u <= cap));
                assert_eq!(t.len() as u64, units.div_ceil(cap));
                let (lo, hi) = (t.iter().min().unwrap(), t.iter().max().unwrap());
                assert!(hi - lo <= 1, "{units}/{cap}: {t:?}");
            }
        }
    }

    /// Records, for each put-write opened, its strike notional over the equity it was
    /// written against (strike x 100 x contracts / equity at the close it was queued on).
    struct Notional {
        inner: Box<dyn Strategy>,
        seen: std::collections::BTreeSet<u64>,
        pending: Option<(f64, f64)>,
        out: std::rc::Rc<std::cell::RefCell<Vec<f64>>>,
    }
    impl Strategy for Notional {
        fn info(&self) -> StrategyInfo {
            self.inner.info()
        }
        fn on_bar(&mut self, ctx: &mut BarContext) {
            let fresh: Vec<_> = ctx
                .combos()
                .into_iter()
                .filter(|c| c.tag == "lpw" && !self.seen.contains(&c.id))
                .collect();
            if let Some((k, eq)) = self.pending.take() {
                let units: f64 = fresh.iter().map(|c| c.units).sum();
                if units > 0.0 {
                    self.out.borrow_mut().push(units * 100.0 * k / eq);
                }
            }
            self.seen.extend(fresh.iter().map(|c| c.id));
            self.inner.on_bar(ctx);
            let ks: Vec<f64> = ctx
                .queued()
                .iter()
                .filter_map(|q| match q {
                    Order::Open(c, _) if c.tag == "lpw" => Some(c.legs[0].strike),
                    _ => None,
                })
                .collect();
            if let Some(&k) = ks.first() {
                assert!(ks.iter().all(|&x| x == k), "tranches share one strike");
                self.pending = Some((k, ctx.equity()));
            }
        }
    }

    fn notionals(params: &[(&str, f64)], data: &HashMap<String, Vec<Bar>>) -> Vec<f64> {
        let r = with_syms("levered_put_write", &["SPY"], params);
        let (info, inner) = strategy(&r.strategy, &r.params).unwrap();
        let out = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut p = Notional {
            inner,
            seen: Default::default(),
            pending: None,
            out: out.clone(),
        };
        run_strategy(&r, &mut p, &info.required_symbols, data).unwrap();
        drop(p);
        std::rc::Rc::try_unwrap(out).ok().unwrap().into_inner()
    }

    fn rising(n: usize, vix: f64) -> HashMap<String, Vec<Bar>> {
        let mut d = data_of(&[("SPY", trend_px(n, 40.0, 0.0005))]);
        d.insert("^VIX".into(), level(n, vix));
        d.insert("^VIX3M".into(), level(n, vix + 1.0));
        d
    }

    #[test]
    fn put_write_notional_is_leverage_times_equity_across_tranches() {
        // If the engine ever reserved collateral across combos, the later tranches would be
        // sized to nothing and the notional would fall back to about 1x.
        for lev in [1.0, 2.0, 3.0] {
            let params = [("leverage", lev), ("trend", 0.0), ("vix_ref", 0.0)];
            let got = notionals(&params, &market(800));
            assert!(got.len() >= 10, "{lev}x: {} writes", got.len());
            for x in &got {
                assert!((x / lev - 1.0).abs() < 0.08, "{lev}x: notional {x}");
            }
        }
    }

    #[test]
    fn put_write_scales_down_with_the_vix_and_sits_out_a_downtrend() {
        // vix_ref 20 at a VIX of 40 halves the notional.
        let params = [("leverage", 2.0), ("trend", 0.0), ("vix_ref", 20.0)];
        let got = notionals(&params, &rising(500, 40.0));
        assert!(
            !got.is_empty() && got.iter().all(|x| (x - 1.0).abs() < 0.08),
            "{got:?}"
        );
        // Below the SMA with bear_lev 0 it writes nothing.
        let mut down = data_of(&[("SPY", trend_px(500, 60.0, -0.0005))]);
        down.insert("^VIX".into(), level(500, 20.0));
        let params = [("trend", 50.0), ("bear_lev", 0.0)];
        assert!(notionals(&params, &down).is_empty());
        // Backwardation blocks new writes when `contango` is on, and only then.
        let mut back = rising(500, 25.0);
        back.insert("^VIX3M".into(), level(500, 20.0));
        let on = [("trend", 0.0), ("contango", 1.0)];
        assert!(notionals(&on, &back).is_empty());
        assert!(!notionals(&[("trend", 0.0)], &back).is_empty());
    }

    fn option_trades(id: &str, tag: &str, params: &[(&str, f64)], vix: f64) -> usize {
        let r = with_syms(id, &["SPY"], params);
        let res = run(&r, &rising(600, vix)).unwrap();
        assert!(res.equity.iter().all(|e| e.is_finite() && *e > 0.0), "{id}");
        res.trades.iter().filter(|t| t.label == tag).count()
    }

    #[test]
    fn risk_reversal_respects_its_vix_band() {
        let id = "vix_risk_reversal";
        let base = [("trend", 0.0), ("vix_max", 35.0)];
        assert!(option_trades(id, "vrr", &base, 20.0) > 0);
        assert_eq!(option_trades(id, "vrr", &base, 40.0), 0);
        let rich = [("trend", 0.0), ("vix_min", 25.0)];
        assert_eq!(option_trades(id, "vrr", &rich, 20.0), 0);
        assert!(option_trades(id, "vrr", &rich, 30.0) > 0);
    }

    #[test]
    fn collar_is_bought_only_when_the_vix_is_cheap() {
        let id = "vix_collar";
        let p = [("vix_cheap", 16.0), ("vix_rich", 30.0)];
        assert!(option_trades(id, "vcol", &p, 12.0) > 0);
        assert_eq!(option_trades(id, "vcol", &p, 20.0), 0);
        // Cheap but past the rich bar is impossible by construction; at 12 with rich at 10
        // every collar is closed the bar after it opens.
        let r = with_syms(id, &["SPY"], &[("vix_cheap", 12.0), ("vix_rich", 10.0)]);
        let res = run(&r, &rising(300, 12.0)).unwrap();
        assert!(res
            .trades
            .iter()
            .filter(|t| t.label == "vcol")
            .all(|t| t.exit_t - t.entry_t <= 7 * 86_400 || t.open));
    }
}
