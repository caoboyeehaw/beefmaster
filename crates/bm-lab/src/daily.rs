//! `bm-lab blend`: proof-of-profit evidence for blend mode from daily bars.
//!
//! Runs the blend search ([`bm_blend::search::run`], aggressive pool, no puts) over the lab's
//! data loading path, backtests the top candidates as allocating blends, and writes the same
//! proof files as `fold-blend`: the equity curve against buy-and-hold of the regime symbol,
//! in-sample and out-of-sample metrics, each strategy's standalone numbers and contribution.
//!
//! It can also replay the best blend through the real paper broker: day by day, the stock
//! strategies' holdings, scaled by the blend's split, become target weights, and the
//! differences go through [`PaperBroker::submit`] (and so `bm_risk::check`) against quotes
//! made from that day's closes in a throwaway SQLite file. Paper money only: the replay has
//! no network and no route to any real broker.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bm_backtest::{BacktestRequest, BacktestResult, BarContext, Metrics, Strategy, StrategyInfo};
use bm_blend::alloc::{decision, Frame};
use bm_blend::search::{self, Candidate, Score, SearchResult, SearchSpec};
use bm_blend::{Blend, SleeveSpec};
use bm_broker::{MarkSource, PaperBroker};
use bm_core::{Bar, Instrument, OrderLeg, OrderRequest, OrderStatus, Quote, Side};
use bm_risk::{RiskLimits, CEILING};

use crate::proof::{pct, svg_chart, thin, ymd, Line};

/// Records a catalog strategy's holdings (share of its equity per symbol) at every close.
struct Recorder {
    inner: Box<dyn Strategy>,
    universe: Vec<String>,
    rows: Vec<(i64, Vec<f64>)>,
}

impl Strategy for Recorder {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        // Holdings as of this close: decided at the previous close, filled at today's open.
        let w: Vec<f64> = self
            .universe
            .iter()
            .map(|s| {
                let x = ctx.weight(s);
                if x.is_finite() {
                    x.max(0.0)
                } else {
                    0.0
                }
            })
            .collect();
        self.rows.push((ctx.t.div_euclid(86_400), w));
        self.inner.on_bar(ctx);
    }
}

/// A stock strategy's symbols and its holdings by day (days since 1970).
type Book = (Vec<String>, HashMap<i64, Vec<f64>>);

/// What the paper replay did.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Replay {
    pub t: Vec<i64>,
    pub equity: Vec<f64>,
    pub orders: usize,
    pub filled: usize,
    pub rejected: usize,
    /// Rejection reasons (first reason of each rejected order), with counts.
    pub reasons: BTreeMap<String, usize>,
    /// Days on which at least one target was cut to the position limit.
    pub clamped_days: usize,
    /// Option strategies, whose share stayed in cash.
    pub option_sleeves: Vec<String>,
    pub limits: String,
}

fn is_option(info: &StrategyInfo) -> bool {
    info.category == bm_backtest::StrategyCategory::Options || info.synthetic_options
}

fn quote(sym: &str, price: f64, slip_bps: f64, t: i64) -> Quote {
    let h = price * slip_bps / 10_000.0;
    Quote {
        symbol: sym.into(),
        name: sym.into(),
        price,
        bid: Some(price - h),
        ask: Some(price + h),
        prev_close: price,
        change_pct: 0.0,
        volume: 0.0,
        t,
        market_state: "CLOSED".into(),
        market_cap: None,
    }
}

/// Day -> dividend/split-adjusted close.
fn closes(bars: &[Bar]) -> HashMap<i64, f64> {
    bars.iter()
        .filter(|b| b.adj_close.is_finite() && b.adj_close > 0.0)
        .map(|b| (b.t.div_euclid(86_400), b.adj_close))
        .collect()
}

/// Replay `blend` through a fresh paper broker at `db` (created, then deleted).
pub fn replay(
    blend: &Blend,
    req: &BacktestRequest,
    data: &HashMap<String, Vec<Bar>>,
    limits: &RiskLimits,
    db: &Path,
) -> Result<Replay, String> {
    limits.validate()?;
    let f = Frame::new(blend, req, data)?;
    let n = f.len();
    if n < 2 {
        return Err("no bars to replay".into());
    }
    let sleeves = blend.sleeves();
    let mut out = Replay {
        limits: format!(
            "max position {:.0}%, max order {:.0}%, daily loss halt {:.0}%, max {} positions",
            limits.max_position_pct * 100.0,
            limits.max_order_notional_pct * 100.0,
            limits.max_daily_loss_pct * 100.0,
            limits.max_open_positions
        ),
        ..Default::default()
    };
    // Per sleeve: its growth on the blend's calendar (to follow its share of the blend as
    // it drifts between regime switches, as the backtest does) and, for stock sleeves, its
    // symbols and day -> holdings.
    let mut books: Vec<Option<Book>> = Vec::new();
    let mut ratios: Vec<Vec<f64>> = Vec::new();
    for s in &sleeves {
        let params = s.params.iter().map(|(k, v)| (k.clone(), *v)).collect();
        let (info, inner) =
            bm_backtest::strategy(&s.strategy, &params).map_err(|e| e.to_string())?;
        if is_option(&info) {
            let run = bm_backtest::run(&s.request(req), data)
                .map_err(|e| format!("{}: {e}", s.label()))?;
            ratios.push(f.ratios(&run));
            out.option_sleeves.push(s.label());
            books.push(None);
            continue;
        }
        let mut universe = if s.symbols.is_empty() {
            info.required_symbols.clone()
        } else {
            s.symbols.clone()
        };
        universe.truncate(info.max_symbols as usize);
        let mut rec = Recorder {
            inner,
            universe: universe.clone(),
            rows: Vec::new(),
        };
        let run = bm_backtest::run_strategy(&s.request(req), &mut rec, &universe, data)
            .map_err(|e| format!("{}: {e}", s.label()))?;
        ratios.push(f.ratios(&run));
        books.push(Some((universe, rec.rows.into_iter().collect())));
    }
    let px: HashMap<&str, HashMap<i64, f64>> = books
        .iter()
        .flatten()
        .flat_map(|(u, _)| u.iter())
        .filter_map(|s| data.get(s).map(|b| (s.as_str(), closes(b))))
        .collect();

    for ext in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{}{ext}", db.display()));
    }
    let res = (|| -> Result<(), String> {
        let mut broker = PaperBroker::open(db).map_err(|e| e.to_string())?;
        broker.set_clock(Some(f.t(0)));
        let acct = broker
            .create_pool(
                "Blend replay",
                req.initial_cash.clamp(1_000.0, 10_000_000.0),
            )?
            .id;
        // Each sleeve's value and the cash, as fractions of the blend (starts all cash).
        let mut val: Vec<f64> = vec![0.0; sleeves.len()];
        let mut cash = 1.0;
        let mut split: Vec<f64> = vec![0.0; sleeves.len()];
        let base = &f.base.equity;
        let band = 0.01;
        let cap = limits.max_position_pct * 0.98;
        for k in 0..n {
            let t = f.t(k);
            let d = t.div_euclid(86_400);
            broker.set_clock(Some(t));
            broker.roll_day(t);
            let mut quotes = MarkSource::default();
            for (s, m) in &px {
                if let Some(p) = m.get(&d) {
                    quotes
                        .stock
                        .insert(s.to_string(), quote(s, *p, req.slippage_bps, t));
                }
            }
            broker.mark(&quotes);
            if k > 0 {
                for (v, r) in val.iter_mut().zip(&ratios) {
                    *v *= r[k];
                }
                if base[k - 1] > 0.0 {
                    cash *= base[k] / base[k - 1];
                }
            }
            let total = cash + val.iter().sum::<f64>();
            // Targets from the split decided at the previous close (drifted since) and each
            // sleeve's holdings as of this close: both known before today's close trades.
            let mut target: BTreeMap<String, f64> = BTreeMap::new();
            for (s, book) in books.iter().enumerate() {
                let Some((u, rows)) = book else { continue };
                if let Some(w) = rows.get(&d) {
                    for (sym, x) in u.iter().zip(w) {
                        *target.entry(sym.clone()).or_default() += val[s] / total * x;
                    }
                }
            }
            let mut clamped = false;
            for v in target.values_mut() {
                if *v > cap {
                    *v = cap;
                    clamped = true;
                }
            }
            out.clamped_days += usize::from(clamped);
            let a = broker.account(&acct).ok_or("replay pool vanished")?;
            let held: HashMap<String, f64> = a
                .positions
                .iter()
                .filter_map(|p| match &p.instrument {
                    Instrument::Stock { symbol } => Some((symbol.clone(), p.qty)),
                    Instrument::Option { .. } => None,
                })
                .collect();
            let eq = a.equity;
            // (symbol, side, shares): sells first so their cash funds the buys.
            let mut todo: Vec<(String, Side, f64)> = Vec::new();
            let mut syms: Vec<&String> = held.keys().chain(target.keys()).collect();
            syms.sort();
            syms.dedup();
            for sym in syms {
                let Some(p) = quotes.stock.get(sym.as_str()).map(|q| q.price) else {
                    continue;
                };
                let have = held.get(sym).copied().unwrap_or(0.0);
                let want_w = target.get(sym).copied().unwrap_or(0.0);
                let diff = want_w * eq / p - have;
                let flat = want_w <= 1e-9 && have > 0.0;
                if diff.abs() * p < band * eq && !flat {
                    continue;
                }
                if diff < 0.0 {
                    todo.push((sym.clone(), Side::Sell, if flat { have } else { -diff }));
                } else if diff > 0.0 {
                    todo.push((sym.clone(), Side::Buy, diff));
                }
            }
            todo.sort_by_key(|x| x.1 == Side::Buy);
            for (sym, side, qty) in todo {
                let p = quotes.stock[sym.as_str()].price;
                let mut left = qty;
                while left > 1e-6 {
                    let a = broker.account(&acct).ok_or("replay pool vanished")?;
                    let max_notional = limits.max_order_notional_pct * a.equity * 0.98;
                    let mut q = left.min(max_notional / p);
                    if side == Side::Buy {
                        q = q.min(a.cash * 0.998 / (p * (1.0 + req.slippage_bps / 1e4)));
                    }
                    if !(q.is_finite() && q * p >= 1.0) {
                        break;
                    }
                    let o = broker.submit(
                        OrderRequest {
                            account: acct.clone(),
                            legs: vec![OrderLeg {
                                instrument: Instrument::Stock {
                                    symbol: sym.clone(),
                                },
                                side,
                                qty: q,
                            }],
                            source: "replay".into(),
                            rationale: format!("blend replay: rebalance {sym} to target"),
                        },
                        &quotes,
                        limits,
                    );
                    out.orders += 1;
                    if o.status == OrderStatus::Filled {
                        out.filled += 1;
                        left -= q;
                    } else {
                        out.rejected += 1;
                        let r = o.reject_reasons.first().cloned().unwrap_or_default();
                        // Numbers differ per order; count by the reason's words.
                        let key: String = r
                            .split(|c: char| c.is_ascii_digit())
                            .next()
                            .unwrap_or("")
                            .trim()
                            .to_string();
                        *out.reasons.entry(key).or_default() += 1;
                        break;
                    }
                }
            }
            let a = broker.account(&acct).ok_or("replay pool vanished")?;
            out.t.push(t);
            out.equity.push(a.equity);
            // As in the backtest, capital only moves when the split changes.
            if let Some(w) = decision(&f.trace(&blend.nodes, k), &sleeves) {
                if w.len() == val.len() && w.iter().zip(&split).any(|(a, b)| (a - b).abs() > 1e-9) {
                    let total = cash + val.iter().sum::<f64>();
                    val = w.iter().map(|x| x * total).collect();
                    cash = total - val.iter().sum::<f64>();
                    split = w;
                }
            }
        }
        Ok(())
    })();
    for ext in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{}{ext}", db.display()));
    }
    res?;
    Ok(out)
}

/// One chosen blend with its full backtest and each strategy's contribution.
pub struct Picked {
    pub cand: Candidate,
    pub bt: BacktestResult,
    /// (strategy label, P&L over starting cash).
    pub contrib: Vec<(String, f64)>,
}

pub struct DailyProof {
    pub search: SearchResult,
    pub picks: Vec<Picked>,
    pub replay: Option<Result<Replay, String>>,
}

/// Search, backtest the top `top` candidates, and replay the first one when `limits` is set.
pub fn build(
    spec: &SearchSpec,
    data: &HashMap<String, Vec<Bar>>,
    top: usize,
    limits: Option<&RiskLimits>,
    db: &Path,
) -> Result<DailyProof, String> {
    let search = search::run(spec, data)?;
    let mut picks = Vec::new();
    for c in search.candidates.iter().take(top.max(1)) {
        let bt = bm_blend::backtest(&c.blend, &spec.request, data)?;
        let mut by: BTreeMap<String, f64> = BTreeMap::new();
        for t in &bt.trades {
            *by.entry(t.symbol.clone()).or_default() += t.pnl / spec.request.initial_cash;
        }
        let mut contrib: Vec<(String, f64)> = c
            .blend
            .sleeves()
            .iter()
            .map(|s| {
                let l = s.label();
                let v = by.get(&l).copied().unwrap_or(0.0);
                (l, v)
            })
            .collect();
        let total = bt
            .equity
            .last()
            .copied()
            .unwrap_or(spec.request.initial_cash)
            / spec.request.initial_cash
            - 1.0;
        let sum: f64 = contrib.iter().map(|x| x.1).sum();
        contrib.push(("cash yield, switching costs".into(), total - sum));
        picks.push(Picked {
            cand: c.clone(),
            bt,
            contrib,
        });
    }
    let replay = match (limits, picks.first()) {
        (Some(l), Some(p)) => Some(replay(&p.cand.blend, &spec.request, data, l, db)),
        _ => None,
    };
    Ok(DailyProof {
        search,
        picks,
        replay,
    })
}

fn mrow(name: &str, m: &Metrics) -> String {
    format!(
        "| {name} | {} | {} | {:.2} | {} |\n",
        pct(m.total_return),
        pct(m.cagr),
        m.sharpe,
        pct(m.max_drawdown)
    )
}

fn sleeve_of<'a>(r: &'a SearchResult, s: &SleeveSpec) -> Option<&'a search::SleeveStat> {
    r.sleeves.iter().find(|x| x.sleeve.key() == s.key())
}

/// Write `proof.md`, `equity.csv`, `equity.svg` and `picks.csv` to `out`.
pub fn write(p: &DailyProof, spec: &SearchSpec, out: &Path, command: &str) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let first = p.picks.first().ok_or("the search returned no candidate")?;
    let t = &first.bt.t;
    let init = spec.request.initial_cash;
    let bench_name = format!("{} buy-and-hold", first.bt.benchmark_symbol);
    let replay = p.replay.as_ref().and_then(|r| r.as_ref().ok());

    // equity.csv
    let mut csv = String::from("date");
    for k in &p.picks {
        let _ = write!(csv, ",blend_{}", k.cand.rank);
    }
    csv.push_str(",paper_replay,benchmark\n");
    let b0 = first.bt.benchmark.first().copied().unwrap_or(1.0);
    let rp: HashMap<i64, f64> = replay
        .map(|r| {
            r.t.iter()
                .copied()
                .zip(r.equity.iter().map(|e| e / init))
                .collect()
        })
        .unwrap_or_default();
    for (i, ti) in t.iter().enumerate() {
        let _ = write!(csv, "{}", ymd(*ti));
        for k in &p.picks {
            let _ = write!(
                csv,
                ",{}",
                k.bt.equity
                    .get(i)
                    .map_or(String::new(), |e| format!("{:.5}", e / init))
            );
        }
        let _ = writeln!(
            csv,
            ",{},{:.5}",
            rp.get(ti).map_or(String::new(), |e| format!("{e:.5}")),
            first.bt.benchmark.get(i).copied().unwrap_or(f64::NAN) / b0
        );
    }
    crate::cli::write(&out.join("equity.csv"), &csv)?;

    // equity.svg
    let idx = thin(t.len(), 600);
    let labels: Vec<String> = idx.iter().map(|&i| ymd(t[i])[..7].to_string()).collect();
    let mut lines: Vec<Line> = p
        .picks
        .iter()
        .map(|k| Line {
            name: format!("blend #{}", k.cand.rank),
            values: idx.iter().map(|&i| k.bt.equity[i] / init).collect(),
        })
        .collect();
    if replay.is_some() {
        lines.push(Line {
            name: "paper replay #1".into(),
            values: idx
                .iter()
                .map(|&i| rp.get(&t[i]).copied().unwrap_or(f64::NAN))
                .collect(),
        });
    }
    lines.push(Line {
        name: bench_name.clone(),
        values: idx.iter().map(|&i| first.bt.benchmark[i] / b0).collect(),
    });
    let split = p
        .search
        .split_date
        .parse::<i64>()
        .map(ymd)
        .unwrap_or_default();
    crate::cli::write(
        &out.join("equity.svg"),
        &svg_chart(
            &format!(
                "Blend search top picks vs {bench_name}, {} to {} (in-sample to {split})",
                ymd(t[0]),
                ymd(t[t.len() - 1])
            ),
            &labels,
            &lines,
        ),
    )?;

    // picks.csv
    let mut pc = String::from("rank,blend,strategy,weight_risk_on,options_synthetic,alone_cagr,alone_sharpe,alone_maxdd,alone_is_sharpe,alone_oos_sharpe,alone_oos_cagr,contribution\n");
    for k in &p.picks {
        for (s, (label, c)) in k.cand.blend.sleeves().iter().zip(&k.contrib) {
            let st = sleeve_of(&p.search, s);
            let m = |f: &dyn Fn(&search::SleeveStat) -> f64| {
                st.map_or(String::new(), |x| format!("{:.4}", f(x)))
            };
            let _ = writeln!(
                pc,
                "{},{},{},{:.4},{},{},{},{},{},{},{},{:.4}",
                k.cand.rank,
                k.cand.blend.name.replace(',', ";"),
                label.replace(',', ";"),
                s.weight,
                st.is_some_and(|x| x.synthetic_options),
                m(&|x| x.full.cagr),
                m(&|x| x.full.sharpe),
                m(&|x| x.full.max_drawdown),
                m(&|x| x.is.sharpe),
                m(&|x| x.oos.sharpe),
                m(&|x| x.oos.cagr),
                c
            );
        }
    }
    crate::cli::write(&out.join("picks.csv"), &pc)?;

    // proof.md
    let mut md = String::from("# Blend mode: proof-of-profit evidence from daily bars\n\n");
    let _ = write!(
        md,
        "Generated by `{command}`. Do not edit by hand; rerun the command.\n\n\
         **Backtests and paper results do not guarantee live returns.**\n\n\
         Window {} to {}; candidates were ranked on {} to {split} (in-sample, {:?} score) and the \
         out-of-sample rows are {split} to {}, which the ranking never saw. {} blends tried.\n\n",
        ymd(t[0]),
        ymd(t[t.len() - 1]),
        ymd(t[0]),
        spec.score,
        ymd(t[t.len() - 1]),
        p.search.tried
    );
    md.push_str("| | Total return | CAGR | Sharpe (daily, excess of cash) | Max drawdown |\n|---|---|---|---|---|\n");
    for k in &p.picks {
        md.push_str(&mrow(
            &format!("Blend #{} in-sample", k.cand.rank),
            &k.cand.is,
        ));
        md.push_str(&mrow(
            &format!("Blend #{} out-of-sample", k.cand.rank),
            &k.cand.oos,
        ));
        md.push_str(&mrow(
            &format!("Blend #{} whole window", k.cand.rank),
            &k.bt.metrics,
        ));
    }
    md.push_str(&mrow(
        &format!("{bench_name} in-sample"),
        &p.search.benchmark_is,
    ));
    md.push_str(&mrow(
        &format!("{bench_name} out-of-sample"),
        &p.search.benchmark_oos,
    ));
    md.push_str(&mrow(
        &format!("{bench_name} whole window"),
        &first.bt.benchmark_metrics,
    ));
    md.push_str("\n![equity](equity.svg)\n\n");
    for k in &p.picks {
        let _ = write!(
            md,
            "## Blend #{}: {}\n\n{}\n\nHeld up out of sample (kept half its in-sample score and beat buy-and-hold's Sharpe): {}. Regime switches: {}.\n\n```\n{}```\n\n| Strategy | Share while risk on | Alone: CAGR | Alone: Sharpe | Alone: max DD | Alone: OOS Sharpe | Contribution to total return |\n|---|---|---|---|---|---|---|\n",
            k.cand.rank,
            k.cand.blend.name,
            k.cand.blend.description,
            if k.cand.held_up { "yes" } else { "no" },
            k.cand.switches,
            bm_blend::render(&k.cand.blend)
        );
        for (s, (label, c)) in k.cand.blend.sleeves().iter().zip(&k.contrib) {
            let st = sleeve_of(&p.search, s);
            let f = |g: &dyn Fn(&search::SleeveStat) -> String| st.map_or("n/a".into(), g);
            let _ = writeln!(
                md,
                "| {label} | {} | {} | {} | {} | {} | {} |",
                pct(s.weight),
                f(&|x| pct(x.full.cagr)),
                f(&|x| format!("{:.2}", x.full.sharpe)),
                f(&|x| pct(x.full.max_drawdown)),
                f(&|x| format!("{:.2}", x.oos.sharpe)),
                pct(*c)
            );
        }
        if let Some((l, c)) = k.contrib.last() {
            let _ = writeln!(md, "| {l} | | | | | | {} |", pct(*c));
        }
        md.push('\n');
    }
    md.push_str("## Paper replay of blend #1\n\n");
    match &p.replay {
        None => md.push_str("Not run (`--no-replay`).\n\n"),
        Some(Err(e)) => {
            let _ = writeln!(md, "Failed: {e}\n");
        }
        Some(Ok(r)) => {
            let last = r.equity.last().copied().unwrap_or(init) / init - 1.0;
            let bt_last = first.bt.equity.last().copied().unwrap_or(init) / init - 1.0;
            let _ = write!(
                md,
                "Each close, the stock strategies' holdings (as of that close, decided the day before) times that strategy's share of the blend (the split set at the last regime switch, drifted with each strategy's returns since, as in the backtest) became target weights, and the differences went through `PaperBroker::submit` and the risk engine ({}) as market orders filled at that close plus {:.1} bps, in a throwaway paper database. Rebalances smaller than 1% of equity were skipped.\n\n\
                 - Replay total return {} vs the blend backtest {}.\n\
                 - Orders {}: {} filled, {} rejected.\n\
                 - Days a target was cut to the position limit: {}.\n",
                r.limits,
                spec.request.slippage_bps,
                pct(last),
                pct(bt_last),
                r.orders,
                r.filled,
                r.rejected,
                r.clamped_days
            );
            for (k, v) in &r.reasons {
                let _ = writeln!(md, "- Rejected {v} times: {k}");
            }
            if !r.option_sleeves.is_empty() {
                let _ = writeln!(
                    md,
                    "- Option strategies not replayed (their share stayed in cash; the broker has no historical option quotes): {}.",
                    r.option_sleeves.join("; ")
                );
            }
            md.push_str("\nThe replay differs from the backtest by design: it trades at the close instead of the next open, skips rebalances under 1% of equity, caps positions at the risk limit, leaves option strategies in cash, and the paper broker pays no interest on cash (the backtest's idle cash earns the T-bill yield). Dividends come in through adjusted closes.\n\n");
        }
    }
    let _ = write!(
        md,
        "## Assumptions and caveats\n\n\
         - **Backtests and paper results do not guarantee live returns.**\n\
         - Costs: {:.1} bps commission and {:.1} bps slippage per side on stock, ${:.2} per option contract and a {:.1}% option half-spread; idle cash earns the 13-week T-bill yield when `^IRX` loads.\n\
         - Strategies that trade puts are excluded. Option strategies use synthetic Black-Scholes prices.\n\
         - Today's tickers are survivors (NVDA, TSLA, the 3x ETFs), and the search tries many blends on one history, so the in-sample numbers are optimistic; read the out-of-sample rows.\n\
         - Leveraged ETFs decay in sideways markets and can lose most of their value in a crash; the max drawdown column is the one to size by.\n",
        spec.request.commission_bps,
        spec.request.slippage_bps,
        spec.request.option_commission,
        spec.request.option_half_spread_pct * 100.0
    );
    for note in &p.search.notes {
        let _ = writeln!(md, "- {note}");
    }
    if !p.search.skipped.is_empty() {
        let _ = writeln!(
            md,
            "- Strategies that could not run (missing data): {}.",
            p.search.skipped.join("; ")
        );
    }
    crate::cli::write(&out.join("proof.md"), &md)?;
    Ok(())
}

const USAGE: &str =
    "usage: bm-lab blend [--from 2012-01-01] [--to YYYY-MM-DD] [--out docs/lab/blend-proof/daily] \
[--top 3] [--score aggressive|sharpe|cagr] [--max-sleeves 3] [--is-frac 0.7] [--regime SPY] \
[--limits ceiling|default] [--no-replay]";

struct Opts {
    from: i64,
    to: Option<i64>,
    out: PathBuf,
    top: usize,
    score: Score,
    max_sleeves: u32,
    is_frac: f64,
    regime: String,
    limits: Option<RiskLimits>,
}

fn parse(args: &[String]) -> Result<Option<Opts>, String> {
    let date = |s: &str| {
        crate::proof::day_of(s)
            .map(|d| d * 86_400)
            .ok_or_else(|| format!("bad date '{s}', want YYYY-MM-DD"))
    };
    let mut o = Opts {
        from: date("2012-01-01")?,
        to: None,
        out: PathBuf::from("docs/lab/blend-proof/daily"),
        top: 3,
        score: Score::Aggressive,
        max_sleeves: 3,
        is_frac: 0.7,
        regime: "SPY".into(),
        limits: Some(CEILING),
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--from" => o.from = date(val()?)?,
            "--to" => o.to = Some(date(val()?)?),
            "--out" => o.out = PathBuf::from(val()?),
            "--top" => o.top = val()?.parse().map_err(|_| "bad --top")?,
            "--score" => o.score = Score::parse(val()?).ok_or("bad --score")?,
            "--max-sleeves" => o.max_sleeves = val()?.parse().map_err(|_| "bad --max-sleeves")?,
            "--is-frac" => o.is_frac = val()?.parse().map_err(|_| "bad --is-frac")?,
            "--regime" => o.regime = val()?.trim().to_uppercase(),
            "--limits" => {
                o.limits = Some(match val()?.as_str() {
                    "ceiling" => CEILING,
                    "default" => RiskLimits::default(),
                    x => return Err(format!("bad --limits '{x}'")),
                })
            }
            "--no-replay" => o.limits = None,
            "-h" | "--help" => return Ok(None),
            x => return Err(format!("unknown argument '{x}'")),
        }
    }
    Ok(Some(o))
}

/// The search spec the command runs: aggressive pool, no puts, lab cost assumptions.
pub fn spec_for(
    from: i64,
    to: Option<i64>,
    regime: &str,
    score: Score,
    max_sleeves: u32,
    is_frac: f64,
) -> SearchSpec {
    SearchSpec {
        request: BacktestRequest {
            start: Some(from),
            end: to,
            initial_cash: 100_000.0,
            commission_bps: crate::universe::COMMISSION_BPS,
            // Large-cap tier: the pool is mostly index, 3x index ETFs and mega caps.
            slippage_bps: 3.0,
            option_commission: crate::universe::OPTION_COMMISSION,
            option_half_spread_pct: 0.04,
            benchmark: Some(regime.to_string()),
            ..BacktestRequest::default()
        },
        regime: regime.to_string(),
        score,
        max_sleeves,
        is_frac,
        allow_puts: false,
        ..SearchSpec::default()
    }
}

/// `bm-lab blend`.
pub fn main(args: &[String]) -> Result<(), String> {
    let Some(o) = parse(args)? else {
        println!("{USAGE}");
        return Ok(());
    };
    let spec = spec_for(o.from, o.to, &o.regime, o.score, o.max_sleeves, o.is_frac);
    let (req, opt) = search::data_symbols(&spec);
    let mut need: Vec<String> = req;
    need.extend(opt);
    for s in [o.regime.as_str(), "SPY", "^IRX", "^VIX"] {
        if !need.iter().any(|x| x == s) {
            need.push(s.into());
        }
    }
    let yahoo = bm_data::Yahoo::new(crate::cli::cache_dir());
    // Two years of indicator warm-up before the first traded day.
    let load_from = o.from - 2 * 365 * 86_400;
    let to = o.to.unwrap_or_else(bm_data::now);
    let mut data = HashMap::new();
    eprintln!(
        "loading {} symbols (cache: {})",
        need.len(),
        crate::cli::cache_dir().display()
    );
    for s in &need {
        match crate::cli::fetch(&yahoo, s, load_from, to) {
            Ok(b) => {
                data.insert(s.clone(), b);
            }
            Err(e) => eprintln!("  {s}: {e}"),
        }
    }
    if !data.contains_key(&o.regime) {
        return Err(format!(
            "no data for the regime symbol {}: this command needs daily bars (run it where Yahoo is reachable, or with a filled cache)",
            o.regime
        ));
    }
    let db = std::env::temp_dir().join(format!("bm-lab-blend-replay-{}.db", std::process::id()));
    let proof = build(&spec, &data, o.top, o.limits.as_ref(), &db)?;
    let mut command = String::from("bm-lab blend");
    for a in args {
        command.push(' ');
        command.push_str(a);
    }
    write(&proof, &spec, &o.out, &command)?;
    for k in &proof.picks {
        println!(
            "#{} {}: OOS CAGR {} Sharpe {:.2} max DD {} (benchmark OOS CAGR {} Sharpe {:.2})",
            k.cand.rank,
            k.cand.blend.name,
            pct(k.cand.oos.cagr),
            k.cand.oos.sharpe,
            pct(k.cand.oos.max_drawdown),
            pct(proof.search.benchmark_oos.cagr),
            proof.search.benchmark_oos.sharpe
        );
    }
    eprintln!(
        "wrote {}/{{proof.md,equity.csv,equity.svg,picks.csv}}",
        o.out.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);

    fn tmp(name: &str) -> PathBuf {
        let n = N.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("bm-lab-daily-{}-{n}-{name}", std::process::id()))
    }

    /// A drifting random walk on weekdays from 2010.
    fn walk(n: usize, seed: u64, drift: f64, vol: f64) -> Vec<Bar> {
        let (mut x, mut px) = (seed, 100.0f64);
        let mut out = Vec::new();
        let mut day = crate::proof::day_of("2010-01-04").unwrap();
        while out.len() < n {
            if (day + 3).rem_euclid(7) < 5 {
                x = x
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let u = (x >> 33) as f64 / (1u64 << 31) as f64 - 0.5;
                px *= 1.0 + drift + vol * u;
                out.push(Bar {
                    t: day * 86_400 + 75_600,
                    open: px,
                    high: px * 1.01,
                    low: px * 0.99,
                    close: px,
                    adj_close: px,
                    volume: 1e6,
                });
            }
            day += 1;
        }
        out
    }

    fn data() -> HashMap<String, Vec<Bar>> {
        // A near-zero T-bill yield: the paper broker pays no interest on cash, so the
        // tracking test compares like with like (the engine's default is 2%).
        let irx: Vec<Bar> = walk(1_600, 9, 0.0, 0.0)
            .into_iter()
            .map(|b| Bar {
                open: 1e-4,
                high: 1e-4,
                low: 1e-4,
                close: 1e-4,
                adj_close: 1e-4,
                ..b
            })
            .collect();
        HashMap::from([
            ("SPY".to_string(), walk(1_600, 1, 0.0004, 0.025)),
            ("QQQ".to_string(), walk(1_600, 2, 0.0006, 0.03)),
            ("AAA".to_string(), walk(1_600, 3, 0.0012, 0.05)),
            ("^IRX".to_string(), irx),
        ])
    }

    fn spec() -> SearchSpec {
        let start = data()["SPY"][400].t;
        let mut s = spec_for(start, None, "SPY", Score::Aggressive, 2, 0.7);
        s.candidates = vec![
            SleeveSpec::new("trend_ensemble", &["AAA"], &[("target_vol", 0.0)], 1.0),
            SleeveSpec::new("rsi2", &["QQQ"], &[], 1.0),
            SleeveSpec::new("covered_call", &["QQQ"], &[("delta", 0.3)], 1.0),
            // A put strategy in the pool must be dropped.
            SleeveSpec::new("cash_secured_put", &["QQQ"], &[], 1.0),
        ];
        s.smas = vec![0, 50];
        s.vix_max = vec![0.0];
        s.top = 10;
        s
    }

    #[test]
    fn daily_proof_on_synthetic_bars() {
        let d = data();
        let db = tmp("replay.db");
        let p = build(&spec(), &d, 2, Some(&CEILING), &db).unwrap();
        assert!(!db.exists(), "the replay database is thrown away");
        assert_eq!(p.picks.len(), 2);
        for k in &p.picks {
            assert!(!k.cand.blend.uses_puts());
            assert_eq!(k.bt.equity.len(), k.bt.t.len());
            // Contributions (strategies + cash/costs) add up to the total return.
            let total = k.bt.equity.last().unwrap() / 100_000.0 - 1.0;
            let sum: f64 = k.contrib.iter().map(|x| x.1).sum();
            assert!((total - sum).abs() < 1e-9);
        }
        let r = p.replay.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(r.equity.len(), p.picks[0].bt.t.len());
        assert!(r.equity.iter().all(|e| e.is_finite() && *e > 0.0));
        let out = tmp("out");
        write(&p, &spec(), &out, "bm-lab blend (test)").unwrap();
        for f in ["proof.md", "equity.csv", "equity.svg", "picks.csv"] {
            assert!(out.join(f).exists(), "{f}");
        }
        let md = std::fs::read_to_string(out.join("proof.md")).unwrap();
        assert!(md.contains("do not guarantee live returns"));
        let _ = std::fs::remove_dir_all(&out);
    }

    fn one_sleeve(strategy: &str, sym: &str, params: &[(&str, f64)], w: f64) -> Blend {
        bm_blend::alloc::RegimeSpec {
            name: "test".into(),
            regime: "SPY".into(),
            risk_on: vec![SleeveSpec::new(strategy, &[sym], params, w)],
            ..Default::default()
        }
        .blend()
        .unwrap()
    }

    #[test]
    fn replay_tracks_a_stock_blend_through_the_risk_engine() {
        let d = data();
        let s = spec();
        // 30% in one trend follower: its share stays inside the 50% position ceiling.
        for sym in ["SPY", "QQQ"] {
            let b = one_sleeve("trend_ensemble", sym, &[("target_vol", 0.0)], 0.3);
            let bt = bm_blend::backtest(&b, &s.request, &d).unwrap();
            let r = replay(&b, &s.request, &d, &CEILING, &tmp("a.db")).unwrap();
            assert!(r.filled > 0 && r.rejected == 0 && r.clamped_days == 0);
            assert!(r.option_sleeves.is_empty());
            let (x, y) = (
                bt.equity.last().unwrap() / 1e5,
                r.equity.last().unwrap() / 1e5,
            );
            assert!(
                (x.ln() - y.ln()).abs() < 0.01,
                "{sym}: replay {y:.4} vs backtest {x:.4}"
            );
        }
        // A strong winner drifts past the ceiling: the replay caps it and says so.
        let b = one_sleeve("trend_ensemble", "AAA", &[("target_vol", 0.0)], 0.45);
        let r = replay(&b, &s.request, &d, &CEILING, &tmp("b.db")).unwrap();
        assert!(r.clamped_days > 0);
        // Default limits (5% per position) cut every target.
        let r2 = replay(&b, &s.request, &d, &RiskLimits::default(), &tmp("c.db")).unwrap();
        assert!(r2.clamped_days > r.clamped_days);
        // An option strategy is left in cash, not turned into stock orders.
        let c = one_sleeve("covered_call", "QQQ", &[("delta", 0.3)], 1.0);
        let r3 = replay(&c, &s.request, &d, &CEILING, &tmp("d.db")).unwrap();
        assert_eq!(r3.orders, 0);
        assert_eq!(r3.option_sleeves.len(), 1);
    }
}
