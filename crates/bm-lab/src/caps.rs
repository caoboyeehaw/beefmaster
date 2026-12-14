//! Concentration caps (part of `bm-lab study`).
//!
//! The holdout's trailing-CAGR methods beat SPY after 2020 mostly through MU and NVDA, and the
//! family-balanced method mostly through semiconductors. This module asks whether limits on
//! concentration fix that:
//!
//! 1. **Capped variants.** Every ranked holdout method (zoo, family-balanced, fold-blend proof)
//!    at every grid setting, with at most N rows per underlying symbol (N = 1, 2), at most 25%
//!    of the money per symbol and at most 40% per sector (a small explicit symbol-to-sector
//!    map). The fixed 2020 rules choose among them, and among capped and uncapped together.
//! 2. **Leave-out.** No MU, no MU and NVDA, no top three, no semiconductors, capped next to
//!    uncapped, plus the capped variants' place among the random row sets of `robust`.
//! 3. **Sector exposure.** The share of money in each sector, year by year.
//!
//! How a cap works (fixed before the first run): the method walks its own ranked list as
//! usual and skips a row that would break a cap at its nominal weight (1 / rows held; a capped
//! method holds at least 4 rows, since one name may hold at most 25%). After the method's own
//! weighting, any symbol or sector still above its cap is scaled down to it and the money goes
//! to the rows with room, in proportion; money no row can take is held as cash (no yield).
//! A row counts against a symbol's row limit when that symbol is at least 20% of its names
//! (the leave-out rule of `robust`); money is split equally across a row's names.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;

use crate::foldblend::{self, Variant};
use crate::proof::{day_of, pct, PeriodStats};
use crate::robust::{self, Robust, SEMIS};
use crate::study::{
    self, beat_words, choose, num, picks_in, stats_of, Choice, Config, Holdout, Inputs, Kind,
    Scored, DEV_LAST, HOLD_FIRST,
};
use crate::zoo::{self, Method, ZPick, ZYear};

// ------------------------------------------------------------------ settings (fixed first)

/// Sectors, in report order. `other` holds every symbol the map below does not name.
pub const SECTORS: [&str; 10] = [
    "semis",
    "tech",
    "broad index",
    "bonds",
    "commodities",
    "financials",
    "energy",
    "health",
    "consumer",
    "other",
];

/// The explicit symbol-to-sector map (fixed before the first run). Communication names are
/// counted as tech (GOOGL, META, NFLX) or consumer (DIS, CMCSA); index and country ETFs as
/// broad index; sector ETFs by their sector. Industrials, utilities, telecom, real estate and
/// crypto names are not listed and count as `other`.
pub const MAP: [(&str, &[&str]); 9] = [
    ("semis", &SEMIS),
    (
        "tech",
        &[
            "AAPL", "MSFT", "GOOGL", "META", "NFLX", "ADBE", "CSCO", "IBM", "ORCL", "PLTR", "SMCI",
            "XLK",
        ],
    ),
    (
        "broad index",
        &[
            "SPY", "VOO", "VTI", "DIA", "IWM", "MDY", "QQQ", "EEM", "EFA", "EWA", "EWC",
        ],
    ),
    ("bonds", &["AGG", "IEF", "SHY", "TLT"]),
    ("commodities", &["GLD", "SLV", "DBC"]),
    (
        "financials",
        &[
            "JPM", "BAC", "C", "GS", "WFC", "AXP", "XLF", "SOFI", "UPST", "AFRM",
        ],
    ),
    ("energy", &["XOM", "CVX", "COP", "XLE"]),
    (
        "health",
        &[
            "ABT", "AMGN", "BIIB", "BNTX", "CRSP", "IBB", "JNJ", "LLY", "MRK", "MRNA", "NVAX",
            "PFE", "REGN", "SRPT", "UNH", "VRTX", "XBI", "XLV",
        ],
    ),
    (
        "consumer",
        &[
            "AMZN", "TSLA", "RIVN", "COST", "HD", "LOW", "MCD", "NKE", "TGT", "WMT", "KO", "PEP",
            "PG", "XLP", "XLY", "DIS", "CMCSA",
        ],
    ),
];

/// The sector of `sym` (`other` when the map does not name it).
pub fn sector(sym: &str) -> &'static str {
    MAP.iter()
        .find(|(_, v)| v.contains(&sym))
        .map_or("other", |(s, _)| s)
}

fn sector_ix(sec: &str) -> usize {
    SECTORS
        .iter()
        .position(|s| *s == sec)
        .unwrap_or(SECTORS.len() - 1)
}

/// One set of concentration limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caps {
    pub id: &'static str,
    /// Rows per underlying symbol (a row counts when the symbol is at least 20% of its names).
    pub rows_per_symbol: usize,
    /// Share of the money in one symbol.
    pub symbol_money: f64,
    /// Share of the money in one sector.
    pub sector_money: f64,
}

impl Caps {
    pub fn label(&self) -> String {
        format!(
            "at most {} row{} per symbol, {:.0}% per symbol, {:.0}% per sector",
            self.rows_per_symbol,
            if self.rows_per_symbol == 1 { "" } else { "s" },
            self.symbol_money * 100.0,
            self.sector_money * 100.0
        )
    }
    /// `1 row/symbol` or `2 rows/symbol`.
    pub fn short(&self) -> String {
        format!(
            "{} row{}/symbol",
            self.rows_per_symbol,
            if self.rows_per_symbol == 1 { "" } else { "s" }
        )
    }
    /// Rows a capped method holds at least: one name may hold no more than `symbol_money`.
    pub fn min_rows(&self) -> usize {
        ((1.0 / self.symbol_money) - 1e-9).ceil().max(1.0) as usize
    }
}

pub const CAP_SETS: [Caps; 2] = [
    Caps {
        id: "cap1",
        rows_per_symbol: 1,
        symbol_money: 0.25,
        sector_money: 0.40,
    },
    Caps {
        id: "cap2",
        rows_per_symbol: 2,
        symbol_money: 0.25,
        sector_money: 0.40,
    },
];

const EPS: f64 = 1e-9;

// ------------------------------------------------------------------ capped selection

fn names(symbols: &str) -> Vec<&str> {
    symbols.split('+').collect()
}

/// Names of a row that count against their row limit.
fn material(symbols: &str) -> Vec<&str> {
    names(symbols)
        .into_iter()
        .filter(|n| robust::dropped(symbols, &[*n].into_iter().collect()))
        .collect()
}

/// Money by symbol and by sector (index into [`SECTORS`]).
fn exposure(picks: &[ZPick]) -> (HashMap<String, f64>, [f64; 10]) {
    let (mut sym, mut sec) = (HashMap::new(), [0.0; 10]);
    for p in picks {
        let ns = names(&p.symbols);
        let w = p.weight / ns.len() as f64;
        for n in ns {
            *sym.entry(n.to_string()).or_insert(0.0) += w;
            sec[sector_ix(sector(n))] += w;
        }
    }
    (sym, sec)
}

/// Money in each sector of [`SECTORS`], then cash, for one year's picks.
pub fn sector_shares(picks: &[ZPick]) -> [f64; 11] {
    let (_, sec) = exposure(picks);
    let mut out = [0.0; 11];
    out[..10].copy_from_slice(&sec);
    out[10] = (1.0 - picks.iter().map(|p| p.weight).sum::<f64>()).max(0.0);
    out
}

/// Scale every symbol and sector above its cap down to it and hand the money to rows with
/// room, in proportion; what no row can take stays as cash.
pub fn enforce(picks: &mut [ZPick], caps: &Caps) {
    let factor = |picks: &[ZPick]| -> Vec<f64> {
        let (sym, sec) = exposure(picks);
        picks
            .iter()
            .map(|p| {
                let mut f: f64 = 1.0;
                for n in names(&p.symbols) {
                    let e = sym[n];
                    if e > caps.symbol_money + EPS {
                        f = f.min(caps.symbol_money / e);
                    }
                    let s = sec[sector_ix(sector(n))];
                    if s > caps.sector_money + EPS {
                        f = f.min(caps.sector_money / s);
                    }
                }
                f
            })
            .collect()
    };
    for _ in 0..200 {
        let f = factor(picks);
        if f.iter().all(|x| *x >= 1.0) {
            return;
        }
        let mut freed = 0.0;
        for (p, x) in picks.iter_mut().zip(&f) {
            freed += p.weight * (1.0 - x);
            p.weight *= x;
        }
        let (sym, sec) = exposure(picks);
        let room = |p: &ZPick| {
            names(&p.symbols).iter().all(|n| {
                sym[*n] < caps.symbol_money - EPS
                    && sec[sector_ix(sector(n))] < caps.sector_money - EPS
            })
        };
        let free: f64 = picks.iter().filter(|p| room(p)).map(|p| p.weight).sum();
        if free <= EPS {
            return;
        }
        let open: Vec<bool> = picks.iter().map(room).collect();
        for (p, o) in picks.iter_mut().zip(open) {
            if o {
                p.weight += freed * p.weight / free;
            }
        }
    }
    // Did not settle: cut whatever is still over (to cash) so the caps hold.
    let f = factor(picks);
    for (p, x) in picks.iter_mut().zip(f) {
        p.weight *= x;
    }
}

/// Row-limit and money counts across the whole portfolio.
#[derive(Default)]
struct Book {
    rows: HashMap<String, usize>,
    sym: HashMap<String, f64>,
    sec: [f64; 10],
}

impl Book {
    fn fits(&self, c: &ZPick, w: f64, caps: &Caps) -> bool {
        if material(&c.symbols)
            .iter()
            .any(|n| self.rows.get(*n).copied().unwrap_or(0) >= caps.rows_per_symbol)
        {
            return false;
        }
        let ns = names(&c.symbols);
        let each = w / ns.len() as f64;
        let mut sec = self.sec;
        for n in &ns {
            if self.sym.get(*n).copied().unwrap_or(0.0) + each > caps.symbol_money + EPS {
                return false;
            }
            sec[sector_ix(sector(n))] += each;
        }
        sec.iter().all(|s| *s <= caps.sector_money + EPS)
    }
    fn add(&mut self, c: &ZPick, w: f64) {
        for n in material(&c.symbols) {
            *self.rows.entry(n.to_string()).or_default() += 1;
        }
        let ns = names(&c.symbols);
        let each = w / ns.len() as f64;
        for n in ns {
            *self.sym.entry(n.to_string()).or_insert(0.0) += each;
            self.sec[sector_ix(sector(n))] += each;
        }
    }
}

/// The method's own limits, inside one ranked list.
#[derive(Clone, Copy)]
struct Limits {
    top: usize,
    per_symbol: usize,
    per_strategy: usize,
    corr_cap: Option<f64>,
}

#[derive(Default)]
struct Local {
    sym: HashMap<String, usize>,
    strat: HashMap<String, usize>,
    picks: Vec<ZPick>,
}

impl Local {
    fn ok(&self, c: &ZPick, lim: &Limits) -> bool {
        self.sym.get(&c.symbols).copied().unwrap_or(0) < lim.per_symbol
            && self.strat.get(&c.strategy).copied().unwrap_or(0) < lim.per_strategy
            && !lim.corr_cap.is_some_and(|cap| {
                self.picks
                    .iter()
                    .any(|p| zoo::corr(&p.prior, &c.prior).is_some_and(|r| r > cap))
            })
    }
    fn push(&mut self, c: ZPick) {
        *self.sym.entry(c.symbols.clone()).or_default() += 1;
        *self.strat.entry(c.strategy.clone()).or_default() += 1;
        self.picks.push(c);
    }
}

/// Walk `cands` (ranked) from `*at`, take the next row that fits both the method's limits and
/// the caps; false when the list runs out.
fn take_next(
    cands: &[ZPick],
    at: &mut usize,
    lim: &Limits,
    caps: &Caps,
    w0: f64,
    book: &mut Book,
    local: &mut Local,
) -> bool {
    while *at < cands.len() {
        let c = &cands[*at];
        *at += 1;
        if local.ok(c, lim) && book.fits(c, w0, caps) {
            book.add(c, w0);
            local.push(c.clone());
            return true;
        }
    }
    false
}

/// Every eligible row for a zoo method in `year`, ranked by its score, without its row limits.
fn zoo_ranked(m: &Method, year: i64, ys: i64, rows: &study::Rows, pool: &zoo::Pool) -> Vec<ZPick> {
    let open = Method {
        top: usize::MAX,
        max_per_symbol: usize::MAX,
        max_per_strategy: usize::MAX,
        corr_cap: None,
        weighting: zoo::Weighting::Equal,
        ..m.clone()
    };
    zoo::select(&open, year, ys, rows, pool)
}

fn single(cands: &[ZPick], lim: &Limits, caps: &Caps) -> Vec<ZPick> {
    let top = lim.top.max(caps.min_rows());
    let w0 = 1.0 / top as f64;
    let (mut book, mut local, mut at) = (Book::default(), Local::default(), 0);
    let lim = Limits { top, ..*lim };
    while local.picks.len() < lim.top
        && take_next(cands, &mut at, &lim, caps, w0, &mut book, &mut local)
    {}
    local.picks
}

/// The capped picks of `inner` in `year` (weights sum to at most 1; the rest is cash).
pub fn capped_picks(inner: &Kind, caps: &Caps, year: i64, inp: &Inputs) -> Vec<ZPick> {
    let Some(s) = inp.spy.get(&year) else {
        return Vec::new();
    };
    let ys = day_of(&s.1).unwrap_or(i64::MIN);
    let mut picks = match inner {
        Kind::Zoo(m) => {
            let cands = zoo_ranked(m, year, ys, &inp.zrows, &inp.pool);
            let lim = Limits {
                top: m.top,
                per_symbol: m.max_per_symbol,
                per_strategy: m.max_per_strategy,
                corr_cap: m.corr_cap,
            };
            let mut p = single(&cands, &lim, caps);
            zoo::weigh(m.weighting, &mut p);
            p
        }
        Kind::Proof(v) => {
            let open = Variant {
                top: usize::MAX,
                max_per_symbol: usize::MAX,
                max_per_strategy: usize::MAX,
                ..v.clone()
            };
            let cands: Vec<ZPick> = foldblend::select(&open, year, &inp.prows, &inp.options)
                .iter()
                .map(study::proof_pick)
                .collect();
            let lim = Limits {
                top: v.top,
                per_symbol: v.max_per_symbol,
                per_strategy: v.max_per_strategy,
                corr_cap: None,
            };
            let mut p = single(&cands, &lim, caps);
            zoo::weigh(zoo::Weighting::Equal, &mut p);
            p
        }
        Kind::Family(m) => family(m, caps, year, ys, inp),
        Kind::Capped { inner, caps: c } => capped_picks(inner, c, year, inp),
    };
    enforce(&mut picks, caps);
    picks
}

/// Family-balanced under the caps: each family walks its own ranked list with its own limits,
/// one row per family per round (families in a fixed order), the caps counted over the whole
/// portfolio; then equal money per family that picked something.
fn family(m: &Method, caps: &Caps, year: i64, ys: i64, inp: &Inputs) -> Vec<ZPick> {
    let lists: Vec<Vec<ZPick>> = inp
        .fam_rows
        .values()
        .map(|rows| zoo_ranked(m, year, ys, rows, &inp.pool))
        .collect();
    let f = lists.iter().filter(|l| !l.is_empty()).count();
    if f == 0 {
        return Vec::new();
    }
    let w0 = 1.0 / (f * m.top) as f64;
    let lim = Limits {
        top: m.top,
        per_symbol: m.max_per_symbol,
        per_strategy: m.max_per_strategy,
        corr_cap: m.corr_cap,
    };
    let mut book = Book::default();
    let mut locals: Vec<Local> = lists.iter().map(|_| Local::default()).collect();
    let mut at = vec![0usize; lists.len()];
    loop {
        let mut moved = false;
        for i in 0..lists.len() {
            if locals[i].picks.len() < lim.top
                && take_next(
                    &lists[i],
                    &mut at[i],
                    &lim,
                    caps,
                    w0,
                    &mut book,
                    &mut locals[i],
                )
            {
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    let per: Vec<Vec<ZPick>> = locals
        .into_iter()
        .map(|mut l| {
            zoo::weigh(m.weighting, &mut l.picks);
            l.picks
        })
        .filter(|p| !p.is_empty())
        .collect();
    let n = per.len() as f64;
    per.into_iter()
        .flatten()
        .map(|mut p| {
            p.weight /= n;
            p
        })
        .collect()
}

/// Every ranked holdout config (no baselines) under each cap set.
pub fn capped_grid() -> Vec<Config> {
    let mut out = Vec::new();
    for caps in CAP_SETS {
        for c in study::grid().into_iter().filter(|c| !c.baseline) {
            out.push(Config {
                id: format!("{}:{}", caps.id, c.id),
                base: format!("{}:{}", caps.id, c.base),
                name: format!("{}, capped ({})", c.name, caps.short()),
                kind: Kind::Capped {
                    inner: Box::new(c.kind.clone()),
                    caps,
                },
                ..c
            });
        }
    }
    out
}

/// The uncapped config's id for a capped one.
pub fn inner_id(id: &str) -> &str {
    CAP_SETS
        .iter()
        .find_map(|c| id.strip_prefix(c.id).and_then(|r| r.strip_prefix(':')))
        .unwrap_or(id)
}

fn caps_of(cfg: &Config) -> Option<Caps> {
    match &cfg.kind {
        Kind::Capped { caps, .. } => Some(*caps),
        _ => None,
    }
}

// ------------------------------------------------------------------ study

/// One leave-out row: a config (uncapped or capped) as run and under each cut.
#[derive(Debug, Clone, PartialEq)]
pub struct CutRow {
    /// Index into the uncapped holdout (`None`) or the capped one (`Some`).
    pub capped: Option<usize>,
    pub uncapped: usize,
    pub hold: PeriodStats,
    pub cuts: Vec<PeriodStats>,
}

/// An uncapped config and its capped twins under the same cuts.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub role: String,
    pub uncapped: usize,
    /// Cut labels and the names each removes.
    pub cuts: Vec<(String, Vec<String>)>,
    pub rows: Vec<CutRow>,
}

pub struct CapStudy {
    /// The capped grid, scored on the holdout's years, with the 2020 rules applied to it.
    pub h: Holdout,
    /// The 2020 rules on the capped family-balanced variants alone (indices into `h.scored`).
    pub fam: Vec<Choice>,
    /// The 2020 rules on uncapped and capped together (index into the uncapped `scored`, then
    /// the capped one).
    pub combined: Vec<Choice>,
    pub groups: Vec<Group>,
    /// Distinct symbols in the data, and those the map does not name.
    pub symbols: usize,
    pub unknown: Vec<String>,
}

impl CapStudy {
    /// A config of the combined set.
    pub fn combined_cfg<'a>(&'a self, h: &'a Holdout, i: usize) -> &'a Scored {
        if i < h.scored.len() {
            &h.scored[i]
        } else {
            &self.h.scored[i - h.scored.len()]
        }
    }
    /// The capped twins of an uncapped config.
    pub fn twins(&self, id: &str) -> Vec<usize> {
        (0..self.h.scored.len())
            .filter(|i| inner_id(&self.h.scored[*i].cfg.id) == id)
            .collect()
    }
}

fn hold_cut(cfg: &Config, inp: &Inputs, out: &[String], cost: f64) -> PeriodStats {
    let set: HashSet<&str> = out.iter().map(String::as_str).collect();
    let sub = robust::without(inp, &set);
    let ys = robust::hold_run(cfg, &sub, cost);
    stats_of(&ys.iter().collect::<Vec<_>>(), false)
}

pub fn run(inp: &Inputs, h: &Holdout, r: &Robust, cost: f64) -> CapStudy {
    let ys: Vec<i64> = inp.spy.keys().copied().filter(|y| *y >= h.first).collect();
    let scored: Vec<Scored> = capped_grid()
        .into_iter()
        .map(|cfg| {
            let picks = ys.iter().map(|y| picks_in(&cfg, inp, *y)).collect();
            study::score_picks(cfg, picks, &ys, inp, cost)
        })
        .collect();
    let choices = choose(&scored, &h.spy_dev);
    let ch = Holdout {
        first: h.first,
        last: h.last,
        scored,
        spy_dev: h.spy_dev,
        spy_hold: h.spy_hold,
        choices,
        frozen: Vec::new(),
        dsr_rows: h.dsr_rows,
        dsr_pass: h.dsr_pass,
    };
    let fidx: Vec<usize> = (0..ch.scored.len())
        .filter(|i| inner_id(&ch.scored[*i].cfg.base) == robust::FAMILY_BASE)
        .collect();
    let fsub: Vec<Scored> = fidx.iter().map(|i| ch.scored[*i].clone()).collect();
    let fam: Vec<Choice> = choose(&fsub, &h.spy_dev)
        .into_iter()
        .map(|c| Choice {
            rule: c.rule,
            idx: fidx[c.idx],
        })
        .collect();
    let all: Vec<Scored> = h.scored.iter().chain(&ch.scored).cloned().collect();
    let combined = choose(&all, &h.spy_dev);

    // Groups: the robustness set (no baseline), then the uncapped twins of the capped choices.
    let mut bases: Vec<(usize, String)> = robust::robust_set(h, &r.fam)
        .into_iter()
        .filter(|(i, _)| !h.scored[*i].cfg.baseline)
        .collect();
    for (c, role) in ch
        .choices
        .iter()
        .map(|c| (c, "twin of a capped 2020 choice"))
        .chain(fam.iter().map(|c| (c, "twin of a capped family choice")))
    {
        let id = inner_id(&ch.scored[c.idx].cfg.id);
        if let Some(i) = h.scored.iter().position(|s| s.cfg.id == id) {
            if !bases.iter().any(|b| b.0 == i) {
                bases.push((i, role.to_string()));
            }
        }
    }
    let mut groups = Vec::new();
    for (i, role) in bases {
        let s = &h.scored[i];
        let top: Vec<String> = robust::profit_by_symbol(&s.hold_years())
            .into_iter()
            .take(robust::TOP_OUT)
            .map(|x| x.0)
            .collect();
        let cuts: Vec<(String, Vec<String>)> = vec![
            ("no MU".into(), vec!["MU".into()]),
            ("no MU, NVDA".into(), vec!["MU".into(), "NVDA".into()]),
            (format!("no top 3 ({})", top.join(", ")), top.clone()),
            (
                "no semiconductors".into(),
                SEMIS.iter().map(|x| (*x).to_string()).collect(),
            ),
        ];
        let mut rows = Vec::new();
        let mut add = |capped: Option<usize>, sc: &Scored| {
            rows.push(CutRow {
                capped,
                uncapped: i,
                hold: sc.hold,
                cuts: cuts
                    .iter()
                    .map(|(_, out)| hold_cut(&sc.cfg, inp, out, cost))
                    .collect(),
            });
        };
        add(None, s);
        for t in (0..ch.scored.len()).filter(|t| inner_id(&ch.scored[*t].cfg.id) == s.cfg.id) {
            add(Some(t), &ch.scored[t]);
        }
        groups.push(Group {
            role,
            uncapped: i,
            cuts,
            rows,
        });
    }

    let mut syms: BTreeSet<String> = BTreeSet::new();
    for v in inp.zrows.values().chain(inp.prows.values()) {
        if let Some(r0) = v.first() {
            syms.extend(r0.symbols.split('+').map(str::to_string));
        }
    }
    let unknown: Vec<String> = syms
        .iter()
        .filter(|s| !MAP.iter().any(|(_, v)| v.contains(&s.as_str())))
        .cloned()
        .collect();
    CapStudy {
        h: ch,
        fam,
        combined,
        groups,
        symbols: syms.len(),
        unknown,
    }
}

// ------------------------------------------------------------------ report

fn p0(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn cs(p: &PeriodStats) -> String {
    format!("{} / {}", pct(p.cagr), num(p.sharpe))
}

fn label(s: &Scored) -> String {
    format!("{} ({})", s.cfg.name, s.cfg.settings())
}

/// Mean cash share over the holdout years.
fn mean_cash(s: &Scored) -> f64 {
    let hy = s.hold_years();
    if hy.is_empty() {
        return 0.0;
    }
    hy.iter().map(|y| sector_shares(&y.picks)[10]).sum::<f64>() / hy.len() as f64
}

/// Mean share of `sec` over `years`.
fn mean_share(years: &[&ZYear], sec: usize) -> f64 {
    if years.is_empty() {
        return f64::NAN;
    }
    years
        .iter()
        .map(|y| sector_shares(&y.picks)[sec])
        .sum::<f64>()
        / years.len() as f64
}

/// The configs whose sector exposure the report and the CSV show: the published methods, the
/// 2020 choices, then their capped twins and the capped choices.
fn exposure_set<'a>(h: &'a Holdout, c: &'a CapStudy) -> Vec<&'a Scored> {
    let mut v: Vec<&Scored> = Vec::new();
    let mut push = |s: &'a Scored| {
        if !v.iter().any(|x| std::ptr::eq(*x, s)) {
            v.push(s);
        }
    };
    for s in h.scored.iter().filter(|s| s.cfg.published) {
        push(s);
    }
    for ch in &h.choices {
        push(&h.scored[ch.idx]);
    }
    for s in c.h.scored.iter().filter(|s| s.cfg.published) {
        push(s);
    }
    for ch in c.h.choices.iter().chain(&c.fam) {
        push(&c.h.scored[ch.idx]);
    }
    v
}

fn semis_by_year(s: &Scored) -> String {
    s.hold_years()
        .iter()
        .map(|y| p0(sector_shares(&y.picks)[0]))
        .collect::<Vec<_>>()
        .join(", ")
}

fn ahead_words(p: &PeriodStats, spy: &PeriodStats) -> &'static str {
    match (p.cagr > spy.cagr, p.sharpe > spy.sharpe) {
        (true, true) => "ahead of SPY on return and Sharpe",
        (true, false) => "ahead of SPY on return only",
        (false, true) => "ahead of SPY on Sharpe only",
        (false, false) => "behind SPY on both",
    }
}

/// Pooled numbers the conclusions and the trust bullet read.
struct Summary {
    /// Configs in the leave-out set.
    n: usize,
    /// Beat SPY's return as run and under each cut: uncapped, then each cap set.
    beat: Vec<[usize; 5]>,
    /// Beat SPY's Sharpe as run: uncapped, then each cap set.
    beat_sharpe: Vec<usize>,
    /// Mean, lowest and highest change in holdout CAGR, capped minus uncapped (both sets).
    dmean: f64,
    dmin: f64,
    dmax: f64,
}

fn summary(c: &CapStudy, h: &Holdout) -> Summary {
    let spy = &h.spy_hold;
    let mut beat = vec![[0usize; 5]; 1 + CAP_SETS.len()];
    let mut beat_sharpe = vec![0usize; 1 + CAP_SETS.len()];
    let mut diffs = Vec::new();
    for g in &c.groups {
        for x in &g.rows {
            let slot = match x.capped {
                None => 0,
                Some(i) => {
                    diffs.push(x.hold.cagr - g.rows[0].hold.cagr);
                    1 + caps_of(&c.h.scored[i].cfg)
                        .and_then(|k| CAP_SETS.iter().position(|z| z.id == k.id))
                        .unwrap_or(0)
                }
            };
            let st: Vec<&PeriodStats> = std::iter::once(&x.hold).chain(&x.cuts).collect();
            for (k, p) in st.iter().enumerate().take(5) {
                if p.cagr > spy.cagr {
                    beat[slot][k] += 1;
                }
            }
            if x.hold.sharpe > spy.sharpe {
                beat_sharpe[slot] += 1;
            }
        }
    }
    let n = diffs.len().max(1) as f64;
    Summary {
        n: c.groups.len(),
        beat,
        beat_sharpe,
        dmean: diffs.iter().sum::<f64>() / n,
        dmin: diffs.iter().copied().fold(f64::INFINITY, f64::min),
        dmax: diffs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

impl Summary {
    /// Whether every cap set beat SPY under cut `k` more often than uncapped did.
    fn helps(&self, k: usize) -> bool {
        self.beat[1..].iter().all(|b| b[k] > self.beat[0][k])
    }
    fn counts(&self, k: usize) -> String {
        Self::line(&self.beat.iter().map(|b| b[k]).collect::<Vec<_>>(), self.n)
    }
    fn sharpe_counts(&self) -> String {
        Self::line(&self.beat_sharpe, self.n)
    }
    fn line(v: &[usize], n: usize) -> String {
        let mut out = vec![format!("uncapped {} of {n}", v[0])];
        for (i, z) in CAP_SETS.iter().enumerate() {
            out.push(format!(
                "{} {} of {n}",
                rows_words(z.rows_per_symbol),
                v[1 + i]
            ));
        }
        out.join(", ")
    }
}

fn rows_words(n: usize) -> String {
    format!("{n} row{} per symbol", if n == 1 { "" } else { "s" })
}

/// A group's capped rows, merged when both cap sets give the same numbers.
fn twin_rows<'a>(c: &CapStudy, g: &'a Group) -> Vec<(String, &'a CutRow)> {
    let tw: Vec<&CutRow> = g.rows.iter().filter(|x| x.capped.is_some()).collect();
    let same = tw
        .windows(2)
        .all(|w| w[0].hold == w[1].hold && w[0].cuts == w[1].cuts);
    if same && !tw.is_empty() {
        return vec![("either cap set".into(), tw[0])];
    }
    tw.into_iter()
        .map(|x| {
            let n = x
                .capped
                .and_then(|i| caps_of(&c.h.scored[i].cfg))
                .map_or(0, |k| k.rows_per_symbol);
            (rows_words(n), x)
        })
        .collect()
}

/// The family-balanced 2020 CAGR choice under caps and its cut row.
fn fam_choice(c: &CapStudy) -> Option<(&Scored, Option<&CutRow>)> {
    let f = c.fam.get(1).map(|ch| &c.h.scored[ch.idx])?;
    let row = c
        .groups
        .iter()
        .flat_map(|g| &g.rows)
        .find(|x| x.capped.is_some_and(|i| std::ptr::eq(&c.h.scored[i], f)));
    Some((f, row))
}

fn verdict(sm: &Summary) -> String {
    let cost = if sm.dmean < 0.0 {
        "cost some return on average"
    } else {
        "did not cost return on average"
    };
    let mu = if sm.helps(2) {
        "softened the dependence on MU and NVDA (with either cap set, more variants still beat SPY without those two)"
    } else {
        "did not soften the dependence on MU and NVDA"
    };
    let semis = if sm.helps(4) {
        "and with either cap set more variants beat SPY without semiconductors as a group, though the gain is a few configs on one holdout path"
    } else {
        "but did not fix the dependence on semiconductors as a group: without the chip stocks the capped variants beat SPY no more reliably than the uncapped ones. A cap limits how much money sits in the winners, but the rule still has to find winners, and among today's tickers those are mostly chip stocks"
    };
    let sharpe = if sm.beat_sharpe[1..].iter().all(|b| *b <= sm.beat_sharpe[0]) {
        format!(
            " Nor did the caps lift risk-adjusted returns: as run, {} beat SPY's Sharpe.",
            sm.sharpe_counts()
        )
    } else {
        String::new()
    };
    format!("the caps {cost}, {mu}, {semis}.{sharpe}")
}

/// The plain-words bullet for the report's "What to trust" list.
pub fn trust_bullet(c: &CapStudy, h: &Holdout) -> String {
    let spy = &h.spy_hold;
    let Some(g) = c.groups.first() else {
        return String::new();
    };
    let sm = summary(c, h);
    let u = &g.rows[0];
    let tw: Vec<String> = twin_rows(c, g)
        .iter()
        .map(|(w, x)| {
            format!(
                "{} with {w} ({} without MU and NVDA, {} without semiconductors)",
                pct(x.hold.cagr),
                pct(x.cuts[1].cagr),
                pct(x.cuts[3].cagr)
            )
        })
        .collect();
    let fam = fam_choice(c).map_or(String::new(), |(f, x)| {
        format!(
            " The capped family-balanced 2020 choice made {}{}.",
            pct(f.hold.cagr),
            x.map_or(String::new(), |x| format!(
                ", {} without semiconductors",
                pct(x.cuts[3].cagr)
            ))
        )
    });
    format!(
        "- **Concentration caps.** At most 1 or 2 rows per symbol, 25% of the money per symbol and 40% per sector changed the holdout return by {} a year on average against the same methods uncapped. In plain words, {} The return choice ({} without MU and NVDA, {} without semiconductors, uncapped) became {}.{} Configs beating SPY's {} a year without semiconductors: {}.",
        signed(sm.dmean),
        verdict(&sm),
        pct(u.cuts[1].cagr),
        pct(u.cuts[3].cagr),
        tw.join("; "),
        fam,
        pct(spy.cagr),
        sm.counts(4)
    )
}

#[allow(clippy::too_many_lines)]
pub fn caps_md(c: &CapStudy, h: &Holdout, r: &Robust) -> String {
    let spy = &h.spy_hold;
    let sm = summary(c, h);
    let mut md = String::from(
        "## Concentration caps: do limits on names and sectors fix the dependence?\n\n",
    );
    md.push_str("In plain words:\n\n");
    let _ = writeln!(md, "- **Verdict.** {}{}", {
        let v = verdict(&sm);
        let mut x = v[..1].to_uppercase();
        x.push_str(&v[1..]);
        x
    }, format_args!(
        " Against the same method uncapped, the caps changed the holdout return by {} a year on average, from {} to {}: which row comes next in line when one is skipped is close to a coin toss, so single comparisons swing widely.",
        signed(sm.dmean),
        signed(sm.dmin),
        signed(sm.dmax)
    ));
    let _ = writeln!(
        md,
        "- **The caps.** Two cap sets, fixed before the first run: {} ({}) and {} ({}). A method walks its own ranked list and skips any row that would break a cap; it holds at least {} rows, since one name may hold at most 25%. Money is split equally across a row's names; sectors come from a small explicit map (semis: {}). Of the {} symbols in the pools, {} are not in the map and count as other: {}.",
        CAP_SETS[0].id,
        CAP_SETS[0].label(),
        CAP_SETS[1].id,
        CAP_SETS[1].label(),
        CAP_SETS[0].min_rows(),
        SEMIS.join(", "),
        c.symbols,
        c.unknown.len(),
        c.unknown.join(", ")
    );
    if let Some(g) = c.groups.first() {
        let u = &g.rows[0];
        let mut t = format!(
            "- **The return choice, capped.** {} made {} a year after 2020 uncapped (Sharpe {}, SPY {}), {} without MU and NVDA and {} without semiconductors.",
            label(&h.scored[g.uncapped]),
            pct(u.hold.cagr),
            num(u.hold.sharpe),
            num(spy.sharpe),
            pct(u.cuts[1].cagr),
            pct(u.cuts[3].cagr)
        );
        for (w, x) in twin_rows(c, g) {
            let _ = write!(
                t,
                " With {w}: {} (Sharpe {}, {}), {} without MU and NVDA (Sharpe {}), {} without semiconductors.",
                pct(x.hold.cagr),
                num(x.hold.sharpe),
                ahead_words(&x.hold, spy),
                pct(x.cuts[1].cagr),
                num(x.cuts[1].sharpe),
                pct(x.cuts[3].cagr)
            );
        }
        md.push_str(&t);
        md.push('\n');
    }
    if let Some((f, x)) = fam_choice(c) {
        let un = h.scored.iter().find(|u| u.cfg.id == inner_id(&f.cfg.id));
        let unc = un.and_then(|u| {
            c.groups
                .iter()
                .find(|g| std::ptr::eq(&h.scored[g.uncapped], u))
                .map(|g| &g.rows[0])
        });
        let _ = writeln!(
            md,
            "- **Capped family-balanced.** The 2020 CAGR rule among the capped family-balanced variants chose {}: {} a year after 2020, Sharpe {} ({}){}{}.",
            label(f),
            pct(f.hold.cagr),
            num(f.hold.sharpe),
            ahead_words(&f.hold, spy),
            x.map_or(String::new(), |x| format!(
                "; {} without MU and NVDA, {} without semiconductors (Sharpe {})",
                pct(x.cuts[1].cagr),
                pct(x.cuts[3].cagr),
                num(x.cuts[3].sharpe)
            )),
            match (un, unc) {
                (Some(u), Some(ux)) => format!(
                    ". The same settings uncapped: {}, {} without semiconductors",
                    pct(u.hold.cagr),
                    pct(ux.cuts[3].cagr)
                ),
                (Some(u), None) => format!(". The same settings uncapped: {}", pct(u.hold.cagr)),
                _ => String::new(),
            }
        );
    }
    let _ = writeln!(
        md,
        "- **Across the leave-out set** ({} configs: the robustness set and the uncapped twins of the capped 2020 choices, each also run under both cap sets). Beat SPY's {} a year as run: {}. Without MU: {}. Without MU and NVDA: {}. Without each config's own top three names: {}. Without semiconductors: {}. Beat SPY's Sharpe ({}) as run: {}.",
        sm.n,
        pct(spy.cagr),
        sm.counts(0),
        sm.counts(1),
        sm.counts(2),
        sm.counts(3),
        sm.counts(4),
        num(spy.sharpe),
        {
            sm.sharpe_counts()
        }
    );
    let rules: Vec<String> =
        c.h.choices
            .iter()
            .map(|ch| {
                let s = &c.h.scored[ch.idx];
                format!(
                    "{} chose {}: {} a year after 2020, Sharpe {} ({})",
                    ch.rule,
                    label(s),
                    pct(s.hold.cagr),
                    num(s.hold.sharpe),
                    ahead_words(&s.hold, spy)
                )
            })
            .collect();
    let ncap = c
        .combined
        .iter()
        .filter(|ch| ch.idx >= h.scored.len())
        .count();
    let _ = writeln!(
        md,
        "- **The 2020 rules among capped variants.** {}. Given capped and uncapped variants together, {} (table below).",
        rules.join("; "),
        if ncap == 0 {
            "every rule still picks an uncapped variant".to_string()
        } else {
            format!("{ncap} of the {} rules pick a capped variant", c.combined.len())
        }
    );
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let lk: Vec<String> =
        c.h.choices
            .iter()
            .chain(c.fam.get(1))
            .map(|ch| &c.h.scored[ch.idx])
            .filter(|s| seen.insert(s.cfg.id.clone()))
            .filter_map(|s| {
                let n = s.cfg.top.max(CAP_SETS[0].min_rows());
                let d = r.luck.iter().min_by_key(|d| d.k.abs_diff(n))?;
                Some(format!(
                "{} at the {} percentile on CAGR and the {} on Sharpe against random {}-row sets",
                label(s),
                nth(robust::percentile(&d.cagr, s.hold.cagr)),
                nth(robust::percentile(&d.sharpe, s.hold.sharpe)),
                d.k
            ))
            })
            .collect();
    let _ = writeln!(
        md,
        "- **Luck baseline.** Against the random row sets of the robustness section: {}.",
        lk.join("; ")
    );
    md.push_str("- **Sector exposure** of the published methods and the 2020 choices (share of money at each January rebalance, a row's money split across its names; capped versions in the table below and in `caps_sectors.csv`):\n");
    for s in exposure_set(h, c)
        .into_iter()
        .filter(|s| caps_of(&s.cfg).is_none())
    {
        let dev: Vec<&ZYear> = s.years.iter().filter(|y| y.year <= DEV_LAST).collect();
        let hy = s.hold_years();
        let _ = writeln!(
            md,
            "  - {}: semis {} of the money in {}-{} by year ({} on average in {}-{}); tech {} on average after 2020.",
            label(s),
            semis_by_year(s),
            HOLD_FIRST,
            h.last,
            p0(mean_share(&dev, 0)),
            h.first,
            DEV_LAST,
            p0(mean_share(&hy, 1)),
        );
    }
    let pool_semis = h
        .scored
        .iter()
        .find(|s| s.cfg.id == "zoo:all_eligible")
        .map(|s| mean_share(&s.hold_years(), 0));
    let _ = writeln!(
        md,
        "- **Read with care.** The caps were fixed before this run, but the question (does capping semiconductors help?) was asked after seeing the holdout, so any capped variant that does well here is partly a hindsight result. The two cap sets give the same picks for a method holding 5 rows or fewer: at 20% a row the 25% money cap already allows one single-name row per symbol. The leave-out cuts use hindsight on purpose. The random sets are not sector-capped{}. Every row is one of today's tickers.\n",
        pool_semis.map_or(String::new(), |x| format!(
            "; semiconductors are about {} of the eligible pool's money (the unranked baseline), so a cap at 40% is not far from the pool's own weight",
            p0(x)
        ))
    );

    // ---------- tables
    let _ = writeln!(
        md,
        "### The 2020 rules with caps\n\nSame rules, same 2008-2020 numbers only, applied to the {} capped variants ({} ranked configs times {} cap sets), to the capped family-balanced variants alone, and to capped and uncapped together. SPY 2021-{}: {} / {}.\n",
        c.h.scored.len(),
        c.h.scored.len() / CAP_SETS.len(),
        CAP_SETS.len(),
        h.last,
        pct(spy.cagr),
        num(spy.sharpe)
    );
    md.push_str("| Set | Rule fixed before the run | Chose (in 2020) | 2008-2020 CAGR / Sharpe | 2021-2026 CAGR / Sharpe / max DD | Uncapped twin 2021-2026 | Beat SPY after? |\n|---|---|---|---|---|---|---|\n");
    let twin_cell = |s: &Scored| -> String {
        h.scored
            .iter()
            .find(|u| u.cfg.id == inner_id(&s.cfg.id))
            .filter(|_| caps_of(&s.cfg).is_some())
            .map_or("(uncapped itself)".into(), |u| cs(&u.hold))
    };
    let mut rule_row = |set: &str, ch: &Choice, s: &Scored| {
        let _ = writeln!(
            md,
            "| {set} | {} | {} | {} | {} / {} | {} | {} |",
            ch.rule,
            label(s),
            cs(&s.dev),
            cs(&s.hold),
            pct(s.hold.max_dd),
            twin_cell(s),
            beat_words(&s.hold, spy)
        );
    };
    for ch in &c.h.choices {
        rule_row("capped variants", ch, &c.h.scored[ch.idx]);
    }
    for ch in &c.fam {
        rule_row("capped family-balanced", ch, &c.h.scored[ch.idx]);
    }
    for ch in &c.combined {
        rule_row("capped and uncapped", ch, c.combined_cfg(h, ch.idx));
    }

    let _ = writeln!(
        md,
        "\n### Leave-out, capped next to uncapped\n\nEach cell: 2021-{} CAGR / Sharpe. Names leave the pool as in the robustness section (a row goes when the names are at least 20% of its symbols) and the rule picks again with its caps. \"Top 3\" are the uncapped config's own three largest profit names in the holdout, used for its capped twins too. Semiconductors: {}. SPY: {} / {}.\n",
        h.last,
        SEMIS.join(", "),
        pct(spy.cagr),
        num(spy.sharpe)
    );
    md.push_str("| Config | Role | Caps | As run | No MU | No MU, NVDA | No top 3 | No semiconductors |\n|---|---|---|---|---|---|---|---|\n");
    for g in &c.groups {
        for x in &g.rows {
            let (s, caps) = match x.capped {
                Some(i) => (&c.h.scored[i], caps_of(&c.h.scored[i].cfg)),
                None => (&h.scored[x.uncapped], None),
            };
            let _ = writeln!(
                md,
                "| {} ({}) | {} | {} | {} | {} | {} | {} ({}) | {} |",
                h.scored[x.uncapped].cfg.name,
                s.cfg.settings(),
                g.role,
                caps.map_or("none".into(), |k| format!("{}, 25%/40%", k.short())),
                cs(&x.hold),
                cs(&x.cuts[0]),
                cs(&x.cuts[1]),
                cs(&x.cuts[2]),
                g.cuts[2].1.join(", "),
                cs(&x.cuts[3])
            );
        }
    }
    md.push_str("\nEvery rerun: `caps_leaveout.csv`.\n\n");

    md.push_str("### Capped published methods and luck percentiles\n\nThe published settings of each ranked method under each cap set, next to the uncapped method; percentiles among the random row sets of the robustness section (50 = a typical random set).\n\n");
    let ks: Vec<usize> = r.luck.iter().map(|d| d.k).collect();
    let _ = write!(
        md,
        "| Method | Caps | 2008-2020 CAGR / Sharpe | 2021-2026 CAGR / Sharpe / max DD | Uncapped 2021-2026 | Mean cash | Semis 2021-2026 by year |"
    );
    for k in &ks {
        let _ = write!(md, " CAGR / Sharpe pctile vs {k} random |");
    }
    md.push('\n');
    md.push_str(&"|---".repeat(7 + ks.len()));
    md.push_str("|\n");
    let mut capped_list: Vec<&Scored> = c.h.scored.iter().filter(|s| s.cfg.published).collect();
    for ch in c.h.choices.iter().chain(&c.fam) {
        let s = &c.h.scored[ch.idx];
        if !capped_list.iter().any(|x| std::ptr::eq(*x, s)) {
            capped_list.push(s);
        }
    }
    for s in capped_list {
        let _ = write!(
            md,
            "| {} ({}) | {} | {} | {} / {} | {} | {} | {} |",
            h.scored
                .iter()
                .find(|u| u.cfg.id == inner_id(&s.cfg.id))
                .map_or(s.cfg.name.as_str(), |u| u.cfg.name.as_str()),
            s.cfg.settings(),
            caps_of(&s.cfg).map_or("none".into(), |k| k.short()),
            cs(&s.dev),
            cs(&s.hold),
            pct(s.hold.max_dd),
            twin_cell(s),
            p0(mean_cash(s)),
            semis_by_year(s)
        );
        for d in &r.luck {
            let _ = write!(
                md,
                " {} / {} |",
                pctl(robust::percentile(&d.cagr, s.hold.cagr)),
                pctl(robust::percentile(&d.sharpe, s.hold.sharpe))
            );
        }
        md.push('\n');
    }
    md.push_str("\nEvery capped config: `caps_configs.csv`; sector shares by year for the published methods, the 2020 choices and their capped versions: `caps_sectors.csv`.\n\n");
    md
}

fn signed(x: f64) -> String {
    if x >= 0.0 {
        format!("+{}", pct(x))
    } else {
        format!("-{}", pct(-x))
    }
}

fn pctl(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.0}")
    } else {
        "n/a".into()
    }
}

fn nth(x: f64) -> String {
    if !x.is_finite() {
        return "n/a".into();
    }
    let n = x.round() as i64;
    let suf = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suf}")
}

// ------------------------------------------------------------------ files

pub fn configs_csv(c: &CapStudy, h: &Holdout) -> String {
    let mut s = String::from("id,uncapped_id,rows_per_symbol,symbol_cap,sector_cap,published,top,lookback,dev_cagr,dev_sharpe,dev_max_dd,hold_cagr,hold_sharpe,hold_max_dd,uncapped_hold_cagr,uncapped_hold_sharpe,mean_cash,beat_spy_cagr,beat_spy_sharpe,chosen_by\n");
    let nh = h.scored.len();
    for (i, x) in c.h.scored.iter().enumerate() {
        let k = caps_of(&x.cfg).unwrap_or(CAP_SETS[0]);
        let u = h.scored.iter().find(|u| u.cfg.id == inner_id(&x.cfg.id));
        let mut by: Vec<String> =
            c.h.choices
                .iter()
                .filter(|ch| ch.idx == i)
                .map(|ch| format!("capped: {}", ch.rule))
                .collect();
        by.extend(
            c.fam
                .iter()
                .filter(|ch| ch.idx == i)
                .map(|ch| format!("capped family: {}", ch.rule)),
        );
        by.extend(
            c.combined
                .iter()
                .filter(|ch| ch.idx == nh + i)
                .map(|ch| format!("all: {}", ch.rule)),
        );
        let _ = writeln!(
            s,
            "{},{},{},{:.2},{:.2},{},{},{},{:.4},{:.3},{:.4},{:.4},{:.3},{:.4},{},{},{:.4},{},{},{}",
            x.cfg.id,
            inner_id(&x.cfg.id),
            k.rows_per_symbol,
            k.symbol_money,
            k.sector_money,
            x.cfg.published,
            x.cfg.top,
            x.cfg.lookback,
            x.dev.cagr,
            x.dev.sharpe,
            x.dev.max_dd,
            x.hold.cagr,
            x.hold.sharpe,
            x.hold.max_dd,
            u.map_or(String::new(), |u| format!("{:.4}", u.hold.cagr)),
            u.map_or(String::new(), |u| format!("{:.3}", u.hold.sharpe)),
            mean_cash(x),
            x.hold.cagr > h.spy_hold.cagr,
            x.hold.sharpe > h.spy_hold.sharpe,
            by.join(" / ").replace(',', ";")
        );
    }
    s
}

pub fn leaveout_csv(c: &CapStudy, h: &Holdout) -> String {
    let mut s = String::from("config,uncapped_id,role,rows_per_symbol,cut,removed,hold_cagr,hold_sharpe,hold_max_dd,beat_spy_cagr,beat_spy_sharpe\n");
    let spy = &h.spy_hold;
    for g in &c.groups {
        for x in &g.rows {
            let (id, n) = match x.capped {
                Some(i) => (
                    c.h.scored[i].cfg.id.as_str(),
                    caps_of(&c.h.scored[i].cfg)
                        .map_or(String::new(), |k| k.rows_per_symbol.to_string()),
                ),
                None => (h.scored[x.uncapped].cfg.id.as_str(), String::new()),
            };
            let mut row = |cut: &str, removed: &str, p: &PeriodStats| {
                let _ = writeln!(
                    s,
                    "{id},{},{},{n},{},{removed},{:.4},{:.3},{:.4},{},{}",
                    h.scored[x.uncapped].cfg.id,
                    g.role.replace(',', ";"),
                    cut.replace(',', ";"),
                    p.cagr,
                    p.sharpe,
                    p.max_dd,
                    p.cagr > spy.cagr,
                    p.sharpe > spy.sharpe
                );
            };
            row("as run", "", &x.hold);
            for ((lab, out), p) in g.cuts.iter().zip(&x.cuts) {
                row(lab, &out.join("+"), p);
            }
        }
    }
    s
}

pub fn sectors_csv(c: &CapStudy, h: &Holdout) -> String {
    let mut s = String::from("config,name,settings,capped,year,partial");
    for sec in SECTORS {
        let _ = write!(s, ",{}", sec.replace(' ', "_"));
    }
    s.push_str(",cash\n");
    for x in exposure_set(h, c) {
        for y in &x.years {
            let _ = write!(
                s,
                "{},{},{},{},{},{}",
                x.cfg.id,
                x.cfg.name.replace(',', ";"),
                x.cfg.settings().replace(',', ";"),
                caps_of(&x.cfg).is_some(),
                y.year,
                y.partial
            );
            for v in sector_shares(&y.picks) {
                let _ = write!(s, ",{v:.4}");
            }
            s.push('\n');
        }
    }
    s
}

/// Sector map coverage for the console: (symbols, unknown).
pub fn coverage_line(c: &CapStudy) -> String {
    format!(
        "sector map: {} of {} symbols not in the map (counted as other): {}",
        c.unknown.len(),
        c.symbols,
        c.unknown.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn pick(symbols: &str, w: f64) -> ZPick {
        ZPick {
            key: format!("s on {symbols}"),
            strategy: "s".into(),
            symbols: symbols.into(),
            source: String::new(),
            weight: w,
            score: 0.0,
            history: 0,
            ret: 0.0,
            cfg: String::new(),
            options: false,
            high_beta: false,
            puts: false,
            prior: BTreeMap::new(),
        }
    }

    #[test]
    fn sector_map_and_caps() {
        assert_eq!(sector("NVDA"), "semis");
        assert_eq!(sector("MSFT"), "tech");
        assert_eq!(sector("SPY"), "broad index");
        assert_eq!(sector("MSTR"), "other");
        assert_eq!(CAP_SETS[0].min_rows(), 4);
        // Three semis rows of four: 75% in one sector, capped to 40%; the rest has room.
        let mut p = vec![
            pick("NVDA", 0.25),
            pick("MU", 0.25),
            pick("AMD", 0.25),
            pick("AAPL", 0.25),
        ];
        enforce(&mut p, &CAP_SETS[0]);
        let sh = sector_shares(&p);
        assert!(sh[0] <= 0.40 + 1e-6, "semis {}", sh[0]);
        assert!(p[3].weight <= 0.25 + 1e-6);
        // AAPL can take only up to 25%: the rest is cash.
        assert!(
            (sh[10] - (1.0 - 0.40 - 0.25)).abs() < 1e-6,
            "cash {}",
            sh[10]
        );
        // A broad basket spreads across sectors and names.
        let mut b = vec![
            pick("SPY+QQQ+AGG+GLD+XLE", 0.5),
            pick("JPM", 0.25),
            pick("LLY", 0.25),
        ];
        enforce(&mut b, &CAP_SETS[0]);
        assert!((b.iter().map(|x| x.weight).sum::<f64>() - 1.0).abs() < 1e-9);
        // Row limits count names that are at least 20% of a row.
        let mut book = Book::default();
        book.add(&pick("NVDA", 0.2), 0.2);
        assert!(!book.fits(&pick("NVDA", 0.0), 0.0, &CAP_SETS[0]));
        assert!(book.fits(&pick("NVDA", 0.0), 0.0, &CAP_SETS[1]));
        assert!(book.fits(
            &pick("AAPL+MSFT+NVDA+GOOGL+AMZN+META", 0.0),
            0.1,
            &CAP_SETS[0]
        ));
        assert_eq!(
            inner_id("cap1:zoo:top_cagr:top5:lb3"),
            "zoo:top_cagr:top5:lb3"
        );
    }
}
