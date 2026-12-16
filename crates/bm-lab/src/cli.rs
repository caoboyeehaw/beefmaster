//! Command line: load data, build jobs, run them on a thread pool, write `docs/lab/*`.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use bm_backtest::{catalog, StrategyCategory, StrategyInfo};
use bm_core::Bar;
use bm_data::Yahoo;

use crate::check::index_checks;
use crate::lab::{evaluate, FoldRow, Job, Output, Row, Settings};
use crate::report::{
    basket_table, breadth_table, folds_csv, robust_pairs, rows_csv, strategy_table, top_pairs, ymd,
};
use crate::stats::Score;
use crate::universe::{
    ADV_DAYS, ASSETS, BIOTECH, HIGHRISK, HIGHVOL_N, HIGHVOL_POOL, INDEX, LARGECAP, PAIRS, TECH,
    VIX_SYMBOLS,
};

pub(crate) const UNIVERSES: [&str; 8] = [
    "index", "tech", "highrisk", "biotech", "highvol", "assets", "largecap", "pairs",
];
/// `--universe custom` tests exactly the `--symbols` list as single symbols; not part of `all`.
const CUSTOM: &str = "custom";
/// `--universe sp500pit`: the factor baskets on the S&P 500 members as of `--from`
/// (point-in-time, see `survivorship`), not today's list. Not part of `all` (about 500 names).
pub(crate) const SP500_PIT: &str = "sp500pit";
/// Basket members with bars from before this date form the "core" basket (full history).
const CORE_CUTOFF: i64 = 1_451_606_400; // 2016-01-01
pub(crate) const EQUITY_SINGLE: [&str; 16] = [
    "golden_cross",
    "macd",
    "donchian",
    "rsi2",
    "bollinger",
    "vol_target",
    "turn_of_month",
    "sell_in_may",
    "ibs_reversion",
    "double_sevens",
    "keltner_breakout",
    "kama_trend",
    "trend_ensemble",
    "vix_term_structure",
    "vix_spike_reversion",
    "vrp_timing",
];
/// Strategies whose signal or gate is the S&P 500 volatility index: tested on the index ETFs only.
pub(crate) const VIX_STRATEGIES: [&str; 4] = [
    "vix_term_structure",
    "vix_spike_reversion",
    "vrp_timing",
    "vrp_put_write",
];
pub(crate) const BASKET: [&str; 9] = [
    "equal_weight",
    "tsmom",
    "faber_gtaa",
    "risk_parity",
    "sector_rotation",
    "xs_momentum",
    "high52_momentum",
    "low_vol_stocks",
    "st_reversal",
];
pub(crate) const ASSET_STRATEGIES: [&str; 8] = [
    "equal_weight",
    "faber_gtaa",
    "dual_momentum",
    "risk_parity",
    "tsmom",
    "sector_rotation",
    "sixty_forty",
    "permanent_portfolio",
];

struct Opts {
    universes: Vec<String>,
    out: PathBuf,
    from: i64,
    strategies: Option<Vec<String>>,
    symbols: Option<Vec<String>>,
    threads: usize,
    settings: Settings,
}

const USAGE: &str =
    "usage: bm-lab [--universe index|tech|highrisk|biotech|highvol|assets|largecap|pairs|custom|sp500pit|all[,..]] \
[--out docs/lab] [--from 2000-01-01] [--strategies a,b] [--symbols A,B] [--threads N] \
[--score sharpe|calmar|both] [--is-years 3] [--oos-years 1]
       bm-lab target --help  (the 5%-a-day search)
       bm-lab fold-blend --help  (blend proof from docs/lab/*_folds.csv, no download)
       bm-lab blend --help  (blend search, proof and paper replay on daily bars)
       bm-lab zoo --help  (every lab strategy x symbol ranked and blended walk-forward; --daily for bars)
       bm-lab study --help  (holdout, persistence, regime and interval studies on docs/lab folds)
       bm-lab stress --help  (every no-put strategy through synthetic crash scenarios, no download)
       bm-lab generate --help  (about 7,200 generated rules screened on SYNTHETIC scenarios, no download;
                               --blend blends the survivors, --robust tests their robustness,
                               --walk-forward picks rules from the past only,
                               --walk-forward --fresh replays its pools on fresh paths,
                               --costs adds trading costs and late fills,
                               --holdout scores them on new holdout shapes against a random draw,
                               --intraday day-trades the survivor blends on SYNTHETIC minute bars)
       bm-lab report --help  (draft research-report issue body from the lab CSVs, no network)
       bm-lab fetch --help  (fill the daily cache from Yahoo, Cboe, FRED, Tiingo and Stooq; writes which source served each symbol)
       bm-lab dump add --help  (file a research report in the Research dump; `dump check` checks it)
       bm-lab survivorship --help  (S&P 500 members on a start date vs today: what a today's-list backtest flatters)
  --universe sp500pit runs the factor baskets on the S&P 500 members as of --from (point-in-time),
  using only members with full price history; sp500pit_members.csv counts the rest.";

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn parse_date(s: &str) -> Result<i64, String> {
    let p: Vec<i64> = s.split('-').filter_map(|x| x.parse().ok()).collect();
    match p[..] {
        [y, m, d] if (1..=12).contains(&m) && (1..=31).contains(&d) => {
            Ok(days_from_civil(y, m, d) * 86_400)
        }
        _ => Err(format!("bad date '{s}', want YYYY-MM-DD")),
    }
}

fn parse(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        universes: Vec::new(),
        out: PathBuf::from("docs/lab"),
        from: parse_date("2000-01-01")?,
        strategies: None,
        symbols: None,
        threads: std::thread::available_parallelism().map_or(4, |n| n.get()),
        settings: Settings::default(),
    };
    let list = |v: &str| -> Vec<String> {
        v.split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--universe" => o.universes = list(val()?),
            "--out" => o.out = PathBuf::from(val()?),
            "--from" => o.from = parse_date(val()?)?,
            "--strategies" => o.strategies = Some(list(val()?)),
            "--symbols" => o.symbols = Some(list(val()?)),
            "--threads" => o.threads = val()?.parse().map_err(|_| "bad --threads")?,
            "--is-years" => o.settings.is_years = val()?.parse().map_err(|_| "bad --is-years")?,
            "--oos-years" => {
                o.settings.oos_years = val()?.parse().map_err(|_| "bad --oos-years")?
            }
            "--score" => {
                o.settings.scores = match val()?.as_str() {
                    "sharpe" => vec![Score::Sharpe],
                    "calmar" => vec![Score::Calmar],
                    "both" => vec![Score::Sharpe, Score::Calmar],
                    x => return Err(format!("bad --score '{x}'")),
                }
            }
            "-h" | "--help" => return Err(String::new()),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    if o.universes.iter().any(|u| u == "all") {
        o.universes = UNIVERSES.iter().map(|s| s.to_string()).collect();
    }
    if o.universes.is_empty() {
        return Err("--universe is required".into());
    }
    if let Some(u) = o.universes.iter().find(|u| {
        !UNIVERSES.contains(&u.as_str()) && u.as_str() != CUSTOM && u.as_str() != SP500_PIT
    }) {
        return Err(format!("unknown universe '{u}'"));
    }
    if o.universes.iter().any(|u| u == CUSTOM) && o.symbols.is_none() {
        return Err("--universe custom needs --symbols".into());
    }
    Ok(o)
}

/// Universes that only run multi-symbol strategies.
fn basket_only(u: &str) -> bool {
    matches!(u, "assets" | "pairs" | "largecap" | SP500_PIT)
}

pub(crate) fn cache_dir() -> PathBuf {
    match std::env::var("BEEFMASTER_HOME") {
        Ok(h) => Path::new(&h).join("cache"),
        Err(_) => PathBuf::from(".beefmaster/cache"),
    }
}

/// Mean close x volume over the last `ADV_DAYS` sessions.
pub(crate) fn adv(bars: &[Bar]) -> f64 {
    let tail = &bars[bars.len().saturating_sub(ADV_DAYS)..];
    if tail.is_empty() {
        return 0.0;
    }
    tail.iter().map(|b| b.close * b.volume).sum::<f64>() / tail.len() as f64
}

pub(crate) fn fetch(y: &Yahoo, sym: &str, from: i64, to: i64) -> Result<Vec<Bar>, String> {
    let mut last = String::new();
    for attempt in 0..3 {
        match y.history(sym, from, to, "1d") {
            Ok(b) if b.len() >= 2 => return Ok(b),
            Ok(_) => return Err("no bars".into()),
            // Every source said "not found" (a delisted ticker): retrying will not change it.
            Err(bm_data::Error::Api(e)) => return Err(format!("yahoo: {e}")),
            Err(e) => {
                last = e.to_string();
                std::thread::sleep(Duration::from_millis(800 * (attempt + 1)));
            }
        }
    }
    Err(last)
}

pub(crate) fn universe_symbols(
    name: &str,
    highvol: &[String],
    custom: Option<&[String]>,
) -> Vec<String> {
    let s = |l: &[&str]| l.iter().map(|x| x.to_string()).collect();
    match name {
        CUSTOM => custom.map(<[String]>::to_vec).unwrap_or_default(),
        "index" => s(INDEX),
        "tech" => s(TECH),
        "highrisk" => s(HIGHRISK),
        "biotech" => s(BIOTECH),
        "highvol" => highvol.to_vec(),
        "assets" => s(ASSETS),
        "largecap" => s(LARGECAP),
        "pairs" => PAIRS
            .iter()
            .flat_map(|(a, b)| [a, b])
            .map(|x| x.to_string())
            .collect(),
        _ => Vec::new(),
    }
}

fn pick<'a>(infos: &'a [StrategyInfo], id: &str) -> Option<&'a StrategyInfo> {
    infos.iter().find(|i| i.id == id)
}

fn basket_jobs(
    group: &str,
    syms: &[String],
    all: &HashMap<String, Vec<Bar>>,
    infos: &[StrategyInfo],
) -> Vec<Job> {
    let core: Vec<String> = syms
        .iter()
        .filter(|s| {
            all.get(*s)
                .and_then(|b| b.first())
                .is_some_and(|b| b.t <= CORE_CUTOFF)
        })
        .cloned()
        .collect();
    let mut sets = vec![("core", core.clone())];
    if syms.len() > core.len() {
        sets.push(("all", syms.to_vec()));
    }
    let mut jobs = Vec::new();
    for (label, set) in sets {
        if set.len() < 2 {
            continue;
        }
        for id in BASKET {
            if let Some(info) = pick(infos, id).filter(|i| set.len() >= i.min_symbols as usize) {
                jobs.push(Job {
                    group: group.into(),
                    basket: label.into(),
                    strategy: info.clone(),
                    symbols: set.clone(),
                });
            }
        }
        // Dual momentum needs (stock A, stock B, bonds): the basket's two most-traded names.
        let mut by_adv = set.clone();
        by_adv.sort_by(|a, b| adv(&all[b]).total_cmp(&adv(&all[a])));
        if let (Some(info), true) = (pick(infos, "dual_momentum"), all.contains_key("AGG")) {
            let mut sy: Vec<String> = by_adv.into_iter().take(2).collect();
            sy.push("AGG".into());
            jobs.push(Job {
                group: group.into(),
                basket: label.into(),
                strategy: info.clone(),
                symbols: sy,
            });
        }
    }
    jobs
}

fn run_jobs(
    jobs: Vec<Job>,
    all: &HashMap<String, Vec<Bar>>,
    o: &Opts,
) -> Vec<(Job, Result<Output, String>)> {
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(jobs.len()));
    let total = jobs.len();
    std::thread::scope(|sc| {
        for _ in 0..o.threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(i) else { break };
                let res = evaluate(job, all, &o.settings);
                out.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push((job.clone(), res));
                let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                if d.is_multiple_of(25) || d == total {
                    eprintln!("  {d}/{total} jobs");
                }
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by(|a, b| {
        (&a.0.group, &a.0.basket, &a.0.strategy.id, &a.0.symbols).cmp(&(
            &b.0.group,
            &b.0.basket,
            &b.0.strategy.id,
            &b.0.symbols,
        ))
    });
    v
}

pub(crate) fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))
}

pub fn main(args: Vec<String>) -> i32 {
    let res = match args.first().map(String::as_str) {
        Some("target") => crate::target::main(&args[1..]),
        Some("fold-blend") => crate::foldblend::main(&args[1..]),
        Some("blend") => crate::daily::main(&args[1..]),
        Some("zoo") => crate::zoo::main(&args[1..]),
        Some("study") => crate::study::main(&args[1..]),
        Some("stress") => crate::stress::main(&args[1..]),
        Some("generate") => crate::generated::main(&args[1..]),
        Some("report") => crate::research_report::main(&args[1..]),
        Some("fetch") => crate::fetch::main(&args[1..]),
        Some("dump") => crate::dump::main(&args[1..]),
        Some("survivorship") => crate::survivorship::main(&args[1..]),
        _ => real_main(&args),
    };
    match res {
        Ok(()) => 0,
        Err(e) => {
            if e.is_empty() {
                println!("{USAGE}");
                return 0;
            }
            eprintln!("bm-lab: {e}\n{USAGE}");
            1
        }
    }
}

fn real_main(args: &[String]) -> Result<(), String> {
    let o = parse(args)?;
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    let yahoo = Yahoo::new(cache_dir());
    let now = bm_data::now();
    let infos = catalog();

    // ---- symbols to fetch
    let want_hv = o.universes.iter().any(|u| u == "highvol");
    let mut need: BTreeSet<String> = ["^VIX", "^VIX3M", "^IRX", "^TNX", "^PUT", "SPY", "AGG"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    for u in &o.universes {
        if u != "highvol" {
            need.extend(universe_symbols(u, &[], o.symbols.as_deref()));
        }
    }
    // Point-in-time S&P 500: the members on the window's first day, in Yahoo's ticker form.
    let pit = if o.universes.iter().any(|u| u == SP500_PIT) {
        let (m, origin) = yahoo.sp500_membership().map_err(|e| e.to_string())?;
        let r = crate::survivorship::build(&m, o.from, |_| None)?;
        eprintln!(
            "sp500pit: {} members on {} ({origin:?}); {} have left the index since",
            r.start_members.len(),
            ymd(o.from),
            r.left_since.len()
        );
        need.extend(r.start_members.iter().cloned());
        Some(r)
    } else {
        None
    };
    if want_hv {
        need.extend(HIGHVOL_POOL.iter().map(|s| s.to_string()));
    }
    if let Some(f) = &o.symbols {
        need.retain(|s| s.starts_with('^') || s == "AGG" || s == "SPY" || f.contains(s));
    }

    // ---- load
    let mut all: HashMap<String, Vec<Bar>> = HashMap::new();
    let mut gaps = String::from("symbol,reason\n");
    eprintln!(
        "loading {} symbols from {} (cache: {})",
        need.len(),
        yahoo.source_ids().join(", "),
        cache_dir().display()
    );
    for s in &need {
        match fetch(&yahoo, s, o.from, now) {
            Ok(b) => {
                all.insert(s.clone(), b);
            }
            Err(e) => {
                eprintln!("  {s}: {e}");
                let _ = writeln!(gaps, "{s},{}", e.replace(',', ";"));
            }
        }
    }

    // ---- data summary
    let mut summary = String::from("symbol,first_bar,last_bar,bars,avg_dollar_volume_60d,source\n");
    let mut syms: Vec<&String> = all.keys().collect();
    syms.sort();
    for s in syms {
        let b = &all[s];
        let _ = writeln!(
            summary,
            "{s},{},{},{},{:.0},{}",
            ymd(b[0].t),
            ymd(b[b.len() - 1].t),
            b.len(),
            adv(b),
            yahoo.source_of(s).unwrap_or("unknown")
        );
    }
    write(&o.out.join("data_summary.csv"), &summary)?;
    write(&o.out.join("data_gaps.csv"), &gaps)?;

    // ---- point-in-time members: only those with full history can sit in a basket (the
    // engine intersects calendars); the rest are counted, never dropped silently.
    let mut pit_usable: Vec<String> = Vec::new();
    if let Some(mut r) = pit {
        for (s, p) in r.prices.iter_mut() {
            *p = match all.get(s) {
                Some(b) => crate::survivorship::classify(b, o.from, now),
                None => crate::survivorship::PriceStatus::NoData("no source served it".into()),
            };
        }
        pit_usable = r.usable();
        write(
            &o.out.join("sp500pit_members.csv"),
            &crate::survivorship::members_csv(&r),
        )?;
        write(
            &o.out.join("sp500pit_survivorship.md"),
            &crate::survivorship::render_md(&r),
        )?;
        eprintln!(
            "sp500pit: {} of {} members have full history and are used; {} partial and {} with no \
             data are left out (see sp500pit_members.csv). Results are still an upper bound.",
            pit_usable.len(),
            r.prices.len(),
            r.count("partial"),
            r.count("no_data")
        );
    }

    // ---- high-volume selection
    let mut highvol: Vec<String> = Vec::new();
    if want_hv {
        let mut ranked: Vec<(String, f64)> = HIGHVOL_POOL
            .iter()
            .filter_map(|s| all.get(*s).map(|b| (s.to_string(), adv(b))))
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut csv = String::from("rank,symbol,avg_dollar_volume_60d,selected\n");
        for (i, (s, v)) in ranked.iter().enumerate() {
            let _ = writeln!(csv, "{},{s},{v:.0},{}", i + 1, i < HIGHVOL_N);
        }
        write(&o.out.join("highvol_selection.csv"), &csv)?;
        highvol = ranked.iter().take(HIGHVOL_N).map(|x| x.0.clone()).collect();
        eprintln!("highvol top {HIGHVOL_N}: {}", highvol.join(" "));
    }

    // ---- jobs
    let ok_strategy = |id: &str| {
        o.strategies
            .as_ref()
            .is_none_or(|l| l.iter().any(|x| x == id))
    };
    let mut uni: Vec<(String, Vec<String>)> = Vec::new();
    for u in &o.universes {
        let mut s = if u == SP500_PIT {
            pit_usable.clone()
        } else {
            universe_symbols(u, &highvol, o.symbols.as_deref())
        };
        s.retain(|x| all.contains_key(x));
        if let Some(f) = &o.symbols {
            s.retain(|x| f.contains(x));
        }
        uni.push((u.clone(), s));
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut jobs: Vec<Job> = Vec::new();
    for (u, syms) in &uni {
        if u == "pairs" {
            let info = pick(&infos, "pairs_ratio_reversion");
            for (a, b) in PAIRS {
                let sy = vec![a.to_string(), b.to_string()];
                if let Some(info) = info.filter(|i| ok_strategy(&i.id)) {
                    if sy.iter().all(|x| all.contains_key(x)) {
                        jobs.push(Job {
                            group: "pairs".into(),
                            basket: "pair".into(),
                            strategy: info.clone(),
                            symbols: sy,
                        });
                    }
                }
            }
        } else if u != "assets" {
            // The large-cap and point-in-time lists exist for the factor baskets only: no
            // single-symbol jobs.
            for s in syms.iter().filter(|_| !basket_only(u)) {
                if !seen.insert(s.clone()) {
                    continue;
                }
                for info in &infos {
                    let single = EQUITY_SINGLE.contains(&info.id.as_str())
                        || info.category == StrategyCategory::Options;
                    let vix_only = VIX_STRATEGIES.contains(&info.id.as_str())
                        && !VIX_SYMBOLS.contains(&s.as_str());
                    if single && !vix_only && ok_strategy(&info.id) {
                        jobs.push(Job {
                            group: String::new(),
                            basket: "single".into(),
                            strategy: info.clone(),
                            symbols: vec![s.clone()],
                        });
                    }
                }
            }
            jobs.extend(
                basket_jobs(u, syms, &all, &infos)
                    .into_iter()
                    .filter(|j| ok_strategy(&j.strategy.id)),
            );
        } else if u == "assets" {
            for id in ASSET_STRATEGIES {
                let Some(info) = pick(&infos, id) else {
                    continue;
                };
                let sy = info.required_symbols.clone();
                if ok_strategy(id) && sy.iter().all(|s| all.contains_key(s)) {
                    jobs.push(Job {
                        group: "assets".into(),
                        basket: "default".into(),
                        strategy: info.clone(),
                        symbols: sy,
                    });
                }
            }
        }
    }
    eprintln!("{} jobs on {} threads", jobs.len(), o.threads);
    let results = run_jobs(jobs, &all, &o);

    let mut rows: Vec<Row> = Vec::new();
    let mut folds: Vec<FoldRow> = Vec::new();
    let mut skipped = String::from("group,basket,strategy,symbols,reason\n");
    for (job, res) in results {
        match res {
            Ok(out) => {
                rows.extend(out.rows);
                folds.extend(out.folds);
            }
            Err(e) => {
                let _ = writeln!(
                    skipped,
                    "{},{},{},{},{}",
                    job.group,
                    job.basket,
                    job.strategy.id,
                    job.symbols.join("+"),
                    e.replace(',', ";")
                );
            }
        }
    }
    write(&o.out.join("skipped.csv"), &skipped)?;

    // ---- per-universe outputs
    for (u, syms) in &uni {
        let mine = |r: &Row| {
            if r.basket == "single" {
                !basket_only(u) && syms.contains(&r.symbols)
            } else {
                r.group == *u
            }
        };
        let rs: Vec<&Row> = rows.iter().filter(|r| mine(r)).collect();
        let fs: Vec<&FoldRow> = folds
            .iter()
            .filter(|f| {
                f.score == "sharpe"
                    && if f.group.is_empty() {
                        !basket_only(u) && syms.contains(&f.symbols)
                    } else {
                        f.group == *u
                    }
            })
            .collect();
        write(&o.out.join(format!("{u}.csv")), &rows_csv(&rs))?;
        write(&o.out.join(format!("{u}_folds.csv")), &folds_csv(&fs))?;
        let mut md = format!("### {u}\n\nSymbols: {}\n\n", syms.join(", "));
        if u == SP500_PIT {
            md.push_str(
                "S&P 500 members on the window's first day with full price history only \
                 (sp500pit_members.csv lists the rest). Survivor-free in its picks, not in its \
                 data: members that delisted are missing, so this is still an upper bound.\n\n",
            );
        }
        for sc in ["sharpe", "calmar"] {
            if !rs.iter().any(|r| r.score == sc) {
                continue;
            }
            if rs.iter().any(|r| r.basket == "single") {
                let _ = write!(
                    md,
                    "#### Strategies by median out-of-sample result (selected on {sc})\n\n{}\n\
                     #### Best strategy/symbol pairs (selected on {sc}, at least 5 folds)\n\n{}\n",
                    strategy_table(&rs, sc),
                    top_pairs(&rs, sc, 5, 10),
                );
            }
            let _ = write!(
                md,
                "#### Multi-asset baskets (selected on {sc})\n\n{}\n",
                basket_table(&rs, sc)
            );
        }
        write(&o.out.join(format!("tables_{u}.md")), &md)?;
        eprintln!(
            "{u}: {} rows -> {}",
            rs.len(),
            o.out.join(format!("{u}.csv")).display()
        );
    }
    let everyone: Vec<&Row> = rows.iter().collect();
    let summary = format!(
        "#### Every strategy across every symbol tested\n\n{}\n#### Pairs that pass every robustness gate (selected on sharpe)\n\n{}",
        breadth_table(&everyone),
        robust_pairs(&everyone, "sharpe", 40)
    );
    write(&o.out.join("summary.md"), &summary)?;
    if let Some(md) = index_checks(&all) {
        write(&o.out.join("index_check.md"), &md)?;
    }
    Ok(())
}
