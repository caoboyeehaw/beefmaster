//! `bm-lab generate --walk-forward`: an honest walk-forward selection test of the generated
//! rules on **SYNTHETIC** prices (generated, not market data).
//!
//! The 50 survivors of `bm-lab generate` were picked with hindsight: by their out-of-sample
//! Sharpe on 120 synthetic paths, then judged on other synthetic paths. Here nothing is picked
//! with hindsight. On each 20-year chained-regime path (`generated_robust::chain`, seeds from
//! [`WF_SEED`], a range no earlier run used) each generated rule runs once
//! over the whole path;
//! the path is cut into years of [`YEAR`] bars from the first trading bar (the last year runs to
//! the end of the path). At the start of each year from the third, every rule is scored on the
//! trailing [`LOOKBACK_YEARS`] years only, and a selection method picks rules to hold at equal
//! weight for the next year:
//!
//! * scores: the Sharpe over the cash yield, or that Sharpe minus [`DD_PENALTY`] times the
//!   window's max drawdown;
//! * picks: the top 1, 5, 10 and 20; the best rule of each entry family (`bm_blend::family`),
//!   at most [`FAMILY_TOP`]; a decorrelated pick of [`DECOR`] (greedy, as `generated_blends`
//!   does it: the best rule, then the lowest mean trailing return correlation to those picked)
//!   from the top [`DECOR_POOL`];
//! * round 23: an equal-weight pool of the top [`POOL_TOP`] by two cost-aware scores
//!   (`net-sharpe`, `net-sharpe-5y-cap`), the survivor pool chosen without hindsight;
//! * round 24: five more no-hindsight pools ([`round24_pools`]): the most consistent rules
//!   (`persist`), a Sharpe shrunk by how often the rule traded (`shrunk`), the expanding-window
//!   net Sharpe, a pool of [`POOL_WIDE`], and the fastest growers under a drawdown cap
//!   (`growth`).
//! * round 25: two follow-up pools ([`round25_pools`]), chosen after seeing round 24: the mean
//!   rank under `shrunk` and the expanding-window net Sharpe (`combo`), and `shrunk` with
//!   [`SHRINK_DAYS_STRONG`] (`shrunk60`). They run here and on the fresh paths of `wf_fresh`
//!   (`--walk-forward --fresh`), where they are judged.
//!
//! References over the same years, on the same paths and the same yearly rebalance and costs:
//! buy-and-hold SPY and QQQ; the five consensus catalog rules ([`CONSENSUS`], rounds 16 and 17:
//! one rule each, QQQ exposure set by the vote of a fixed panel of generated rules); the static
//! survivor blends (the gen-top-10 members and all 50
//! survivors of `survivors.csv`, fixed, which were chosen with hindsight on other synthetic
//! paths); and an equal weight of every rule (the all-rules average).
//!
//! Between years the held set drifts with its members' returns; at a rebalance it trades back
//! to equal weights, paying [`COST`] per unit of turnover (the sum of absolute weight changes,
//! so buying in from cash is 1 and a full switch is 2). Rule returns already include the
//! backtest engine's own trading costs.
//!
//! Writes `walkforward.csv` and `walkforward.md` next to `survivors.csv`, and the chart
//! (`wf_charts`). Every setting below was fixed before the first run.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::{rf_series, stats};
use bm_backtest::{BacktestRequest, BarContext, Strategy, StrategyInfo};

use crate::cli::write;
use crate::generated::{cut, f4, md_label};
use crate::generated_blends::{correlations, decorrelated, read_survivors, Item, RowDef, Survivor};
use crate::generated_costs::universe;
use crate::generated_robust::{chain, quantile, CHAIN_SEED, CHAIN_SEEDS, CHAIN_YEARS};
use crate::stress::{generate, pct, World, BLOWUP_DD};

// ------------------------------------------------------------------ settings (fixed first)

/// First seed of the walk-forward paths: 7001 and up, a range no earlier run used.
pub const WF_SEED: u64 = 7001;
pub const WF_SEEDS: u64 = 50;
/// Bars in a year.
pub const YEAR: usize = 252;
/// Years of trailing history each pick is scored on.
pub const LOOKBACK_YEARS: usize = 2;
/// The first year held (0-based): the third year, after two years of history.
pub const FIRST_YEAR: usize = LOOKBACK_YEARS;
/// Cost per unit of turnover (10 bps).
pub const COST: f64 = 0.001;
/// The drawdown-penalised score: Sharpe minus this times the trailing max drawdown.
pub const DD_PENALTY: f64 = 2.0;
/// Top-k picks.
pub const TOPS: [usize; 4] = [1, 5, 10, 20];
/// Most rules of the family-balanced pick (one per entry family).
pub const FAMILY_TOP: usize = 5;
/// Rules in the decorrelated pick, and the top of the ranking it picks from.
pub const DECOR: usize = 8;
pub const DECOR_POOL: usize = 40;
/// Members of the static top survivor blend (`gen-top-10`).
pub const STATIC_TOP: usize = 10;
/// Catalog rules held as fixed references (rounds 16 and 17): each votes with a fixed panel of
/// the generated rules (`bm_backtest` `strategies/consensus.rs`) and trades one position.
pub const CONSENSUS: [&str; 5] = [
    "consensus_trend",
    "consensus_lev",
    "consensus_calls",
    "consensus_lev_braked",
    "consensus_slow",
];

// Round 18 (cost-aware walk-forward). Fixed from first principles before its first run, not
// tuned on these paths:
//
// * [`RULE_COST`] 10 bps per side: the same 10 bps the study already charges per unit of
//   switching between rules, and the middle of the cost grid of `costs.md` (+10 bps on top of
//   the engine's 2 bps slippage), a plausible all-in cost per side for liquid ETFs and options
//   overlays traded by a small account;
// * [`LONG_LOOKBACK_YEARS`] 5 years: about one business cycle, enough to see each of the
//   generator's regimes at least once on average, while still dropping very old history;
// * [`TURNOVER_CAP`] 300% a year: the whole account bought and sold 1.5 times a year. At
//   10 bps per side plus the engine's 2 bps that costs about 0.36% a year, under a tenth of a
//   stock premium of 4-5%, so a capped rule's edge cannot be eaten by its own trading.

/// Cost per side charged on a rule's own turnover (buys plus sells over equity) by the
/// cost-aware scores, and by the "+10 bps" evaluation of every method (10 bps).
pub const RULE_COST: f64 = 0.001;
/// Years of the long trailing window (round 18).
pub const LONG_LOOKBACK_YEARS: usize = 5;
/// Most trailing turnover per year (buys plus sells over equity; 3.0 = 300%) for a rule to be
/// eligible under a capped score.
pub const TURNOVER_CAP: f64 = 3.0;

// Round 23 (walk-forward pool). The holdout's answer was to hold the survivors as an
// equal-weight pool (`bm_blend::templates::survivor_pool`, top 30) instead of ranking within
// them, but the survivors were chosen with hindsight. The pool methods hold the top
// [`POOL_TOP`] rules by the trailing window's score at each refit, so the pool is chosen
// without hindsight. Two scores only, both cost-aware: `net-sharpe` (the round-18 net score
// on 2 years) and `net-sharpe-5y-cap` (round 18's most robust after costs). Fixed before the
// first run, not tuned.

/// Rules in the round-23 walk-forward pool: the survivor pool template's default size.
pub const POOL_TOP: usize = 30;

// Round 24 (better no-hindsight pools). Round 23's pool picked without hindsight
// (`wf-net-sharpe-5y-cap-pool-30`) kept little of the static survivor pool's Sharpe. Round 24
// asks whether a better selection closes the gap, with five pools declared before the first
// run, each held at equal weight, refit yearly, with the round-23 pools' costs and cap. Every
// constant below was fixed from first principles before the first run, not tuned on these paths.

/// Single years the `persist` score ranks rules on: the same five years as the round-18 long
/// window, so `persist` and `net-sharpe-5y-cap` read the same days and differ only in how they
/// sum them up (the median of five yearly ranks, against one five-year Sharpe).
pub const PERSIST_YEARS: usize = LONG_LOOKBACK_YEARS;
/// The `shrunk` score's constant `k`, in trading days: a rule's trailing net Sharpe keeps the
/// share `d / (d + k)` of its distance from the cross-sectional mean, where `d` is the number of
/// days in the window it traded on. A rule that traded on 20 days (about two round trips a year
/// over five years) keeps half; one that traded on 200 keeps 91%. Every rule's window has the
/// same length, so a shrink by window length alone is a monotone transform that cannot change
/// the ranking; shrinking by trading days does, and penalises a Sharpe earned on a few bets.
pub const SHRINK_DAYS: f64 = 20.0;
/// Most trailing max drawdown (net, over the window) for a rule to be eligible under the
/// `growth` score: 35%, a little above the static survivor pool's worst drawdown on the
/// holdouts (34% to 37%), so a growth pick may be more aggressive than the pool but not a
/// SPY-like crash (SPY's worst here is over 80%).
pub const GROWTH_MAX_DD: f64 = 0.35;
/// Rules in the wide round-24 pool: twice [`POOL_TOP`], to test pool size without hindsight.
pub const POOL_WIDE: usize = 60;

// Round 25 (follow-ups). Two pools chosen after seeing round 24's results on seeds 7001 and up,
// so their rows on those paths are flattered by that choice; they are judged on the fresh paths
// of `wf_fresh` (seeds no earlier run used). Both are pools of [`POOL_TOP`], net of
// [`RULE_COST`], with the turnover cap, refit yearly, like the round-24 pools. Fixed before
// their first run, not tuned:
//
// * `combo-5y-cap`: each rule's rank (0 = best) under `shrunk-5y-cap` and under
//   `net-sharpe-exp-cap` (round 24's two best no-hindsight pools), averaged; only rules ranked
//   by both, ties to the better `shrunk` rank, then the lower index;
// * `shrunk60-5y-cap`: `shrunk-5y-cap` with k = [`SHRINK_DAYS_STRONG`] instead of
//   [`SHRINK_DAYS`], to show how sensitive round 24's best pool is to the shrink strength.

/// The `shrunk60` score's constant `k`, in trading days: three times [`SHRINK_DAYS`], so a rule
/// that traded on 60 days keeps half of its distance from the mean, one that traded on 200
/// keeps 77% (91% at k = 20). Fixed before the first run, not tuned.
pub const SHRINK_DAYS_STRONG: f64 = 60.0;

// ------------------------------------------------------------------ methods

/// How the trailing window scores a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScoreKind {
    Sharpe,
    SharpeDd,
    /// Round 24: the median, over each single year of the window, of the rule's rank by that
    /// year's Sharpe (0 = best; lower is better); ties to the lower mean rank.
    Persist,
    /// Round 24: the Sharpe shrunk toward the cross-sectional mean by the days the rule traded
    /// on ([`SHRINK_DAYS`]).
    Shrunk,
    /// Round 24: the CAGR, among rules whose max drawdown over the window is under
    /// [`GROWTH_MAX_DD`].
    Growth,
    /// Round 25: the mean of a rule's ranks under the two parts of [`Score::combo_parts`]
    /// (0 = best; lower is better), among rules ranked by both.
    Combo,
    /// Round 25: [`ScoreKind::Shrunk`] with k = [`SHRINK_DAYS_STRONG`].
    Shrunk60,
}

impl ScoreKind {
    pub fn id(self) -> &'static str {
        match self {
            ScoreKind::Sharpe => "sharpe",
            ScoreKind::SharpeDd => "sharpe-dd",
            ScoreKind::Persist => "persist",
            ScoreKind::Shrunk => "shrunk",
            ScoreKind::Growth => "growth",
            ScoreKind::Combo => "combo",
            ScoreKind::Shrunk60 => "shrunk60",
        }
    }
    pub fn about(self) -> String {
        match self {
            ScoreKind::Sharpe => "trailing Sharpe".into(),
            ScoreKind::SharpeDd => format!("trailing Sharpe - {DD_PENALTY} x max DD"),
            ScoreKind::Persist => "median rank by each single year's Sharpe".into(),
            ScoreKind::Shrunk => "trailing Sharpe".into(),
            ScoreKind::Growth => "trailing CAGR".into(),
            ScoreKind::Combo => "the mean of its two ranks".into(),
            ScoreKind::Shrunk60 => "trailing Sharpe".into(),
        }
    }
    /// The round-24 and round-25 kinds are always scored net of costs and their ids leave out
    /// `net-`.
    fn implicit_net(self) -> bool {
        matches!(
            self,
            ScoreKind::Persist
                | ScoreKind::Shrunk
                | ScoreKind::Growth
                | ScoreKind::Combo
                | ScoreKind::Shrunk60
        )
    }
    /// The shrink constant `k` of the shrunk kinds.
    fn shrink_days(self) -> Option<f64> {
        match self {
            ScoreKind::Shrunk => Some(SHRINK_DAYS),
            ScoreKind::Shrunk60 => Some(SHRINK_DAYS_STRONG),
            _ => None,
        }
    }
}

/// Which past days a score reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Window {
    /// The trailing `n` years (fewer near the start of the path).
    Years(usize),
    /// Every day from the start of the path.
    Expanding,
}

/// A score: its kind, its window, whether it is net of the rule's own trading costs, and
/// whether only rules under [`TURNOVER_CAP`] are eligible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Score {
    pub kind: ScoreKind,
    pub window: Window,
    /// Score the daily returns minus [`RULE_COST`] times the rule's turnover that day.
    pub net: bool,
    /// Only rules whose turnover over the window is under [`TURNOVER_CAP`] a year.
    pub cap: bool,
}

impl From<ScoreKind> for Score {
    /// The round-17 scores: gross, the trailing [`LOOKBACK_YEARS`], no cap.
    fn from(kind: ScoreKind) -> Score {
        Score {
            kind,
            window: Window::Years(LOOKBACK_YEARS),
            net: false,
            cap: false,
        }
    }
}

impl Score {
    /// `sharpe` and `sharpe-dd` for the round-17 scores; round 18 adds `net-` in front and
    /// `-5y`, `-exp` and `-cap` behind. The round-24 kinds (`persist`, `shrunk`, `growth`) are
    /// net by definition, so their ids leave out `net-`.
    pub fn id(self) -> String {
        let mut s = String::new();
        if self.net && !self.kind.implicit_net() {
            s.push_str("net-");
        }
        s.push_str(self.kind.id());
        match self.window {
            Window::Years(LOOKBACK_YEARS) => {}
            Window::Years(y) => {
                let _ = write!(s, "-{y}y");
            }
            Window::Expanding => s.push_str("-exp"),
        }
        if self.cap {
            s.push_str("-cap");
        }
        s
    }
    pub fn about(self) -> String {
        if self.kind == ScoreKind::Combo {
            let [a, b] = Score::combo_parts();
            return format!(
                "the mean of its ranks by `{}` and `{}` (each net of {} bps per side on the rule's own turnover, rules under {:.0}% turnover a year over each window only; lower is better)",
                a.id(),
                b.id(),
                RULE_COST * 10_000.0,
                TURNOVER_CAP * 100.0
            );
        }
        let base = match (self.kind, self.net) {
            (ScoreKind::Sharpe, false) => "trailing Sharpe".to_string(),
            (ScoreKind::Sharpe, true) => format!(
                "trailing Sharpe net of {} bps per side on the rule's own turnover",
                RULE_COST * 10_000.0
            ),
            (k, false) => k.about(),
            (k, true) => format!(
                "{} net of {} bps per side on the rule's own turnover",
                k.about(),
                RULE_COST * 10_000.0
            ),
        };
        let mut s = base;
        match self.window {
            Window::Years(LOOKBACK_YEARS) => {}
            Window::Years(y) => {
                let _ = write!(s, " over {y} years");
            }
            Window::Expanding => s.push_str(" over all past years"),
        }
        if self.cap {
            let _ = write!(
                s,
                ", rules under {:.0}% turnover a year only",
                TURNOVER_CAP * 100.0
            );
        }
        match self.kind {
            ScoreKind::Growth => {
                let _ = write!(
                    s,
                    ", and a max drawdown under {:.0}% over the window",
                    GROWTH_MAX_DD * 100.0
                );
            }
            ScoreKind::Shrunk | ScoreKind::Shrunk60 => {
                let k = self.kind.shrink_days().unwrap_or(SHRINK_DAYS);
                let _ = write!(s, ", shrunk toward the eligible rules' mean by d / (d + {k}), d the days the rule traded on");
            }
            ScoreKind::Persist => {
                let _ = write!(s, " (lower is better)");
            }
            _ => {}
        }
        s
    }
    /// First day of the window that scores at day `b`.
    pub fn start(self, b: usize) -> usize {
        match self.window {
            Window::Years(y) => b.saturating_sub(y * YEAR),
            Window::Expanding => 0,
        }
    }
    /// The round-17 scores (both gross, two years, no cap).
    pub fn round17() -> [Score; 2] {
        [ScoreKind::Sharpe.into(), ScoreKind::SharpeDd.into()]
    }
    /// The round-23 pool scores: `net-sharpe` and `net-sharpe-5y-cap` (see [`POOL_TOP`]).
    pub fn round23() -> [Score; 2] {
        let [net, _, _, _, combo] = Score::round18();
        [net, combo]
    }
    /// The new round-24 pool scores, each net of costs with the turnover cap: `persist-5y-cap`,
    /// `shrunk-5y-cap`, `net-sharpe-exp-cap` and `growth-5y-cap` (see [`round24_pools`]).
    pub fn round24() -> [Score; 4] {
        let s = |kind, window| Score {
            kind,
            window,
            net: true,
            cap: true,
        };
        let five = Window::Years(LONG_LOOKBACK_YEARS);
        [
            s(ScoreKind::Persist, Window::Years(PERSIST_YEARS)),
            s(ScoreKind::Shrunk, five),
            s(ScoreKind::Sharpe, Window::Expanding),
            s(ScoreKind::Growth, five),
        ]
    }
    /// The round-25 pool scores, each net of costs with the turnover cap over five years:
    /// `combo-5y-cap` and `shrunk60-5y-cap` (see [`round25_pools`]).
    pub fn round25() -> [Score; 2] {
        let s = |kind| Score {
            kind,
            window: Window::Years(LONG_LOOKBACK_YEARS),
            net: true,
            cap: true,
        };
        [s(ScoreKind::Combo), s(ScoreKind::Shrunk60)]
    }
    /// The two scores `combo` averages the ranks of: round 24's `shrunk-5y-cap` and
    /// `net-sharpe-exp-cap`.
    pub fn combo_parts() -> [Score; 2] {
        let [_, shrunk, exp, _] = Score::round24();
        [shrunk, exp]
    }
    /// The single-year score `persist` ranks each year by (no cap: the cap applies to the
    /// whole window).
    pub fn single_year(net: bool) -> Score {
        Score {
            kind: ScoreKind::Sharpe,
            window: Window::Years(1),
            net,
            cap: false,
        }
    }
    /// The round-18 scores, all on the plain Sharpe so each changes one thing at a time: net
    /// of costs; five years; every past year; the turnover cap; and net, five years and the
    /// cap together.
    pub fn round18() -> [Score; 5] {
        let s = |window, net, cap| Score {
            kind: ScoreKind::Sharpe,
            window,
            net,
            cap,
        };
        let two = Window::Years(LOOKBACK_YEARS);
        let five = Window::Years(LONG_LOOKBACK_YEARS);
        [
            s(two, true, false),
            s(five, false, false),
            s(Window::Expanding, false, false),
            s(two, false, true),
            s(five, true, true),
        ]
    }
}

/// Which of the ranked rules are held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickKind {
    Top(usize),
    Family,
    Decor,
    /// Round 23: an equal-weight pool of the top k, as the survivor pool holds them. Picks the
    /// same rules as `Top(k)`; a separate kind so the pool methods form their own family.
    Pool(usize),
}

impl PickKind {
    pub fn id(self) -> String {
        match self {
            PickKind::Top(k) => format!("top-{k}"),
            PickKind::Family => format!("family-{FAMILY_TOP}"),
            PickKind::Decor => format!("decor-{DECOR}"),
            PickKind::Pool(k) => format!("pool-{k}"),
        }
    }
    pub fn about(self) -> String {
        match self {
            PickKind::Top(1) => "the best rule".into(),
            PickKind::Top(k) => format!("the top {k}"),
            PickKind::Family => format!("the best of each entry family (at most {FAMILY_TOP})"),
            PickKind::Decor => format!("decorrelated {DECOR} from the top {DECOR_POOL}"),
            PickKind::Pool(k) => format!("a pool of the top {k}"),
        }
    }
}

/// The round-24 pools, in method order: `persist`, `shrunk`, the expanding window, each a pool
/// of [`POOL_TOP`]; round 23's `net-sharpe-5y-cap` with a pool of [`POOL_WIDE`]; and `growth`
/// with a pool of [`POOL_TOP`].
pub fn round24_pools() -> [(Score, PickKind); 5] {
    let [persist, shrunk, exp, growth] = Score::round24();
    let [_, combo] = Score::round23();
    let p = PickKind::Pool(POOL_TOP);
    [
        (persist, p),
        (shrunk, p),
        (exp, p),
        (combo, PickKind::Pool(POOL_WIDE)),
        (growth, p),
    ]
}

/// The round-25 pools, in method order: `combo-5y-cap` and `shrunk60-5y-cap`, each a pool of
/// [`POOL_TOP`].
pub fn round25_pools() -> [(Score, PickKind); 2] {
    Score::round25().map(|s| (s, PickKind::Pool(POOL_TOP)))
}

/// The round a pool belongs to: 23 for the round-23 scores with a pool of [`POOL_TOP`], 25 for
/// the round-25 scores, 24 for the rest.
pub fn pool_round(score: &Score, n: usize) -> u32 {
    if Score::round25().contains(score) {
        25
    } else if n == POOL_TOP && Score::round23().contains(score) {
        23
    } else {
        24
    }
}

/// What a method holds each year.
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// Picked from the trailing window at each rebalance.
    Pick(Score, PickKind),
    /// The same assets every year (columns of [`PathRets::r`]).
    Fixed(Vec<usize>),
    /// Every rule that ran.
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub id: String,
    /// `walk-forward`, `reference`, `static` or `all-rules`.
    pub kind: &'static str,
    pub about: String,
    pub rule: Rule,
}

/// The methods, walk-forward first: the round-17 scores x every pick, then the round-18
/// scores x every pick, then the round-23, round-24 and round-25 pools, then SPY, QQQ, the consensus rules, the static survivor blends and the
/// all-rules average. `spy`, `qqq` and `consensus` (one per [`CONSENSUS`] id, or none) are
/// asset columns; `static_top` and `static_all` rule columns.
pub fn methods(
    spy: usize,
    qqq: usize,
    static_top: &[usize],
    static_all: &[usize],
    consensus: &[usize],
) -> Vec<Method> {
    let mut v = Vec::new();
    for s in Score::round17().into_iter().chain(Score::round18()) {
        let picks = TOPS
            .iter()
            .map(|k| PickKind::Top(*k))
            .chain([PickKind::Family, PickKind::Decor]);
        for p in picks {
            v.push(Method {
                id: format!("wf-{}-{}", s.id(), p.id()),
                kind: "walk-forward",
                about: format!("{} by {}, equal weight", p.about(), s.about()),
                rule: Rule::Pick(s, p),
            });
        }
    }
    let r23 = Score::round23().map(|s| (s, PickKind::Pool(POOL_TOP)));
    for (s, p) in r23
        .into_iter()
        .chain(round24_pools())
        .chain(round25_pools())
    {
        v.push(Method {
            id: format!("wf-{}-{}", s.id(), p.id()),
            kind: "walk-forward",
            about: format!("{} by {}, equal weight", p.about(), s.about()),
            rule: Rule::Pick(s, p),
        });
    }
    v.push(Method {
        id: "hold-spy".into(),
        kind: "reference",
        about: "buy and hold SPY".into(),
        rule: Rule::Fixed(vec![spy]),
    });
    v.push(Method {
        id: "hold-qqq".into(),
        kind: "reference",
        about: "buy and hold QQQ".into(),
        rule: Rule::Fixed(vec![qqq]),
    });
    for (id, col) in CONSENSUS.iter().zip(consensus) {
        v.push(Method {
            id: (*id).to_string(),
            kind: "consensus",
            about: format!(
                "the catalog rule `{id}` (panel vote of every QQQ entry x filter pair, no picking)"
            ),
            rule: Rule::Fixed(vec![*col]),
        });
    }
    v.push(Method {
        id: format!("static-top-{STATIC_TOP}"),
        kind: "static",
        about: format!(
            "the gen-top-{STATIC_TOP} survivors, fixed (picked with hindsight on other paths)"
        ),
        rule: Rule::Fixed(static_top.to_vec()),
    });
    v.push(Method {
        id: format!("static-{}", static_all.len()),
        kind: "static",
        about: format!(
            "all {} survivors, fixed (picked with hindsight on other paths)",
            static_all.len()
        ),
        rule: Rule::Fixed(static_all.to_vec()),
    });
    v.push(Method {
        id: "all-rules".into(),
        kind: "all-rules",
        about: "every rule, equal weight".into(),
        rule: Rule::All,
    });
    v
}

// ------------------------------------------------------------------ one path

/// Daily returns of every asset on one path over its trading window.
#[derive(Debug, Clone)]
pub struct PathRets {
    pub seed: u64,
    /// Asset x day: the rules first (`n_rules`), then any reference assets. Day `d` is the
    /// return from trading bar `d` to bar `d + 1`.
    pub r: Vec<Vec<f64>>,
    /// Cash yield (annual) for each day, as `stats` takes it.
    pub rf: Vec<f64>,
    /// Bar times, one more than days (`t[d]` is the bar day `d` starts from).
    pub t: Vec<i64>,
    pub n_rules: usize,
    /// The rule ran on this path (rules that failed are never picked or averaged).
    pub ok: Vec<bool>,
    /// The entry family of each rule.
    pub family: Vec<&'static str>,
    /// Asset x day like `r`: the asset's own turnover (buys plus sells over equity) traded at
    /// the open that day `d`'s return ends on. Empty when not recorded (read as 0).
    pub turn: Vec<Vec<f64>>,
}

impl PathRets {
    pub fn days(&self) -> usize {
        self.rf.len()
    }
    /// Day of each year's start, and the path's end: years of `YEAR` days, the last one to the
    /// end of the path.
    pub fn bounds(&self) -> Vec<usize> {
        let n = (self.days() / YEAR).max(1);
        let mut b: Vec<usize> = (0..n).map(|y| y * YEAR).collect();
        b.push(self.days());
        b
    }
    fn cal_days(&self, a: usize, b: usize) -> f64 {
        (self.t[b] - self.t[a]) as f64 / 86_400.0
    }
    /// The own turnover of asset `i` on day `d` (0 when not recorded).
    pub fn turn_at(&self, i: usize, d: usize) -> f64 {
        self.turn
            .get(i)
            .and_then(|v| v.get(d))
            .copied()
            .unwrap_or(0.0)
    }
    /// Turnover of asset `i` per year over days `[a, b)` (years of [`YEAR`] days).
    pub fn turnover_per_year(&self, i: usize, a: usize, b: usize) -> f64 {
        if b <= a {
            return 0.0;
        }
        let sum: f64 = (a..b).map(|d| self.turn_at(i, d)).sum();
        sum / ((b - a) as f64 / YEAR as f64)
    }
}

/// Daily returns of an equity curve from bar `start` (NaN where it has no bar: the next bar with
/// equity takes the whole move; a curve at or below zero stays flat).
pub fn returns(eq: &[f64], start: usize) -> Vec<f64> {
    let mut last = eq.get(start).copied().unwrap_or(f64::NAN);
    (start + 1..eq.len())
        .map(|i| {
            let x = eq[i];
            if !x.is_finite() {
                return 0.0;
            }
            let r = if last.is_finite() && last > 0.0 {
                x / last - 1.0
            } else {
                0.0
            };
            last = x;
            r
        })
        .collect()
}

/// The ranking at day `b` under `score`: every rule that ran (and, for a capped score, whose
/// turnover over the window is under [`TURNOVER_CAP`] a year), scored on days
/// `[score.start(b), b)` only, best first (ties to the lower index). Nothing at or after `b`
/// is read. A net score reads each day's return minus [`RULE_COST`] times that day's turnover.
pub fn ranking(p: &PathRets, b: usize, score: impl Into<Score>) -> Vec<usize> {
    let score: Score = score.into();
    let mut cache = Rankings::new();
    rank_into(p, b, score, &mut cache);
    cache.remove(&(score, b)).unwrap_or_default()
}

/// Puts [`ranking`] at day `b` under `score` into `cache` unless it is there already. The
/// `persist` score reads the single-year rankings ([`Score::single_year`]) at the ends of the
/// window's years, which are cached too, so each is made once per path and shared by every
/// refit (and method) that reads that year.
pub fn rank_into(p: &PathRets, b: usize, score: Score, cache: &mut Rankings) {
    if cache.contains_key(&(score, b)) {
        return;
    }
    let order = match score.kind {
        ScoreKind::Persist => persist_ranking(p, b, score, cache),
        ScoreKind::Combo => combo_ranking(p, b, cache),
        _ => scored_ranking(p, b, score),
    };
    cache.insert((score, b), order);
}

/// The rules eligible under `score` over days `[a, b)`: every rule that ran and, for a capped
/// score, whose turnover over the window is under [`TURNOVER_CAP`] a year.
fn eligible(p: &PathRets, score: Score, a: usize, b: usize) -> impl Iterator<Item = usize> + '_ {
    (0..p.n_rules)
        .filter(|&i| p.ok[i])
        .filter(move |&i| !score.cap || p.turnover_per_year(i, a, b) < TURNOVER_CAP)
}

/// Days in `[a, b)` on which asset `i` traded (recorded turnover above 0).
pub fn trading_days(p: &PathRets, i: usize, a: usize, b: usize) -> usize {
    (a..b).filter(|&d| p.turn_at(i, d) > 0.0).count()
}

/// `persist`: for each whole year of the window (the ends `b`, `b - YEAR`, ...), every rule
/// that ran is ranked by that year's Sharpe (net when the score is net; 0 = best, a rule with
/// no finite Sharpe that year ranks last); the eligible rules are ordered by their median rank,
/// then their mean rank, then index. No year of the window, no ranking.
fn persist_ranking(p: &PathRets, b: usize, score: Score, cache: &mut Rankings) -> Vec<usize> {
    let a = score.start(b);
    let single = Score::single_year(score.net);
    let ends: Vec<usize> = (0..(b - a) / YEAR).map(|j| b - j * YEAR).collect();
    let mut ranks: Vec<Vec<f64>> = vec![Vec::with_capacity(ends.len()); p.n_rules];
    for &e in &ends {
        rank_into(p, e, single, cache);
        let order = &cache[&(single, e)];
        let mut pos = vec![order.len(); p.n_rules];
        for (k, &i) in order.iter().enumerate() {
            pos[i] = k;
        }
        for (r, x) in ranks.iter_mut().zip(pos) {
            r.push(x as f64);
        }
    }
    if ends.is_empty() {
        return Vec::new();
    }
    let mut s: Vec<(usize, f64, f64)> = eligible(p, score, a, b)
        .map(|i| {
            let r = &ranks[i];
            (i, quantile(r, 0.5), r.iter().sum::<f64>() / r.len() as f64)
        })
        .collect();
    s.sort_by(|x, y| {
        x.1.total_cmp(&y.1)
            .then(x.2.total_cmp(&y.2))
            .then(x.0.cmp(&y.0))
    });
    s.into_iter().map(|x| x.0).collect()
}

/// `combo`: every rule ranked by both [`Score::combo_parts`] at day `b` (each with its own
/// window and cap), ordered by the sum of its two positions (0 = best; the same order as their
/// mean), then its `shrunk` position, then index. A rule missing from either ranking is left out.
/// The two rankings are cached, so the round-24 pools that hold them share them.
fn combo_ranking(p: &PathRets, b: usize, cache: &mut Rankings) -> Vec<usize> {
    let [first, second] = Score::combo_parts();
    let pos = |order: &[usize]| {
        let mut v = vec![None; p.n_rules];
        for (k, &i) in order.iter().enumerate() {
            v[i] = Some(k);
        }
        v
    };
    rank_into(p, b, first, cache);
    rank_into(p, b, second, cache);
    let (x, y) = (pos(&cache[&(first, b)]), pos(&cache[&(second, b)]));
    let mut s: Vec<(usize, usize, usize)> = (0..p.n_rules)
        .filter_map(|i| Some((i, x[i]?, y[i]?)))
        .collect();
    s.sort_by(|a, c| {
        (a.1 + a.2)
            .cmp(&(c.1 + c.2))
            .then(a.1.cmp(&c.1))
            .then(a.0.cmp(&c.0))
    });
    s.into_iter().map(|v| v.0).collect()
}

/// Every score but `persist` and `combo`: one value per eligible rule from the window's stats, best first.
/// `shrunk` moves each rule's Sharpe toward the mean of the eligible rules' Sharpes, keeping
/// `d / (d + SHRINK_DAYS)` of its distance (`d` its trading days in the window; `shrunk60` the
/// same with [`SHRINK_DAYS_STRONG`]); `growth` drops
/// rules whose max drawdown over the window is at or over [`GROWTH_MAX_DD`].
fn scored_ranking(p: &PathRets, b: usize, score: Score) -> Vec<usize> {
    let a = score.start(b);
    let rf = &p.rf[a..b];
    let days = p.cal_days(a, b);
    let mut net: Vec<f64> = Vec::new();
    let mut s: Vec<(usize, f64)> = Vec::new();
    let mut traded: Vec<f64> = Vec::new();
    for i in eligible(p, score, a, b) {
        let r: &[f64] = if score.net {
            net.clear();
            net.extend((a..b).map(|d| p.r[i][d] - RULE_COST * p.turn_at(i, d)));
            &net
        } else {
            &p.r[i][a..b]
        };
        let st = stats(r, rf, days);
        let v = match score.kind {
            ScoreKind::Sharpe
            | ScoreKind::Shrunk
            | ScoreKind::Shrunk60
            | ScoreKind::Persist
            | ScoreKind::Combo => st.sharpe,
            ScoreKind::SharpeDd => st.sharpe - DD_PENALTY * st.max_dd,
            ScoreKind::Growth if st.max_dd < GROWTH_MAX_DD => st.cagr,
            ScoreKind::Growth => continue,
        };
        if v.is_finite() {
            s.push((i, v));
            if score.kind.shrink_days().is_some() {
                traded.push(trading_days(p, i, a, b) as f64);
            }
        }
    }
    if let Some(k) = score.kind.shrink_days().filter(|_| !s.is_empty()) {
        let mean = s.iter().map(|x| x.1).sum::<f64>() / s.len() as f64;
        for (x, d) in s.iter_mut().zip(&traded) {
            x.1 = mean + (x.1 - mean) * d / (d + k);
        }
    }
    s.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
    s.into_iter().map(|x| x.0).collect()
}

/// The rules `pick` holds from `order` (a ranking at day `b` over a window from day `a`); the
/// decorrelated pick reads the window's returns, nothing at or after `b`. With fewer ranked
/// rules than the pick wants (a capped score), it holds what there is (cash when none).
pub fn choose(p: &PathRets, order: &[usize], pick: PickKind, a: usize, b: usize) -> Vec<usize> {
    match pick {
        PickKind::Top(k) | PickKind::Pool(k) => order.iter().take(k).copied().collect(),
        PickKind::Family => {
            let mut seen: Vec<&str> = Vec::new();
            let mut out = Vec::new();
            for &i in order {
                if out.len() >= FAMILY_TOP {
                    break;
                }
                if !seen.contains(&p.family[i]) {
                    seen.push(p.family[i]);
                    out.push(i);
                }
            }
            out
        }
        PickKind::Decor => {
            let pool: Vec<usize> = order.iter().take(DECOR_POOL).copied().collect();
            let series: Vec<Vec<f64>> = pool.iter().map(|&i| p.r[i][a..b].to_vec()).collect();
            decorrelated(&correlations(&series), DECOR)
                .into_iter()
                .map(|k| pool[k])
                .collect()
        }
    }
}

/// Rebalance days and what is held from each.
pub type Schedule = Vec<(usize, Vec<usize>)>;

/// Rankings already made on one path, by score and day.
pub type Rankings = HashMap<(Score, usize), Vec<usize>>;

/// What `m` holds from each rebalance day (the start of every year from `FIRST_YEAR`).
pub fn schedule(m: &Method, p: &PathRets) -> Schedule {
    schedule_with(m, p, &mut Rankings::new())
}

/// [`schedule`], reusing the rankings in `cache` (and adding the ones it makes): methods with
/// the same score share them. The rankings are deterministic, so the cache changes nothing.
pub fn schedule_with(m: &Method, p: &PathRets, cache: &mut Rankings) -> Schedule {
    let bounds = p.bounds();
    let years = bounds.len() - 1;
    let all: Vec<usize> = (0..p.n_rules).filter(|&i| p.ok[i]).collect();
    (FIRST_YEAR.min(years.saturating_sub(1))..years)
        .map(|y| {
            let b = bounds[y];
            let held = match &m.rule {
                Rule::Pick(s, k) => {
                    rank_into(p, b, *s, cache);
                    choose(p, &cache[&(*s, b)], *k, s.start(b), b)
                }
                Rule::Fixed(v) => v.clone(),
                Rule::All => all.clone(),
            };
            (b, held)
        })
        .collect()
}

/// A schedule run over the path.
#[derive(Debug, Clone, Default)]
pub struct Sim {
    /// Net daily returns from the first rebalance to the end of the path.
    pub daily: Vec<f64>,
    /// Turnover at each rebalance (1 for the first buy from cash).
    pub turnover: Vec<f64>,
    /// Net return of each held year.
    pub years: Vec<f64>,
    /// The held assets' own turnover in each held year, weighted by the value each held.
    pub rule_turnover: Vec<f64>,
}

/// Run `sched` on the path: at each rebalance day trade to equal weights of the held assets
/// (cash at the cash yield when none), paying `cost` per unit of turnover; between rebalances
/// each holding drifts with its own returns.
pub fn simulate(p: &PathRets, sched: &[(usize, Vec<usize>)], cost: f64) -> Sim {
    simulate_costed(p, sched, cost, 0.0)
}

/// [`simulate`], with each held asset also paying `rule_cost` per side on its own turnover
/// ([`PathRets::turn`]) each day. `rule_cost` 0 is [`simulate`] exactly.
pub fn simulate_costed(
    p: &PathRets,
    sched: &[(usize, Vec<usize>)],
    cost: f64,
    rule_cost: f64,
) -> Sim {
    let mut sim = Sim::default();
    if sched.is_empty() {
        return sim;
    }
    let end = p.days();
    // (asset or None for cash, value); total value starts at 1, all in cash.
    let mut hold: Vec<(Option<usize>, f64)> = vec![(None, 1.0)];
    for (k, (b, held)) in sched.iter().enumerate() {
        let next = sched.get(k + 1).map_or(end, |x| x.0);
        let before: f64 = hold.iter().map(|h| h.1).sum();
        let target: Vec<(Option<usize>, f64)> = if held.is_empty() {
            vec![(None, 1.0)]
        } else {
            let w = 1.0 / held.len() as f64;
            let mut t: Vec<(Option<usize>, f64)> = Vec::new();
            for a in held {
                match t.iter_mut().find(|x| x.0 == Some(*a)) {
                    Some(x) => x.1 += w,
                    None => t.push((Some(*a), w)),
                }
            }
            t
        };
        // Turnover over assets (cash is what is left over, not traded itself).
        let mut keys: Vec<Option<usize>> = hold.iter().map(|h| h.0).collect();
        keys.extend(target.iter().map(|x| x.0));
        keys.sort();
        keys.dedup();
        let w_of = |v: &[(Option<usize>, f64)], tot: f64, key: Option<usize>| {
            v.iter().filter(|x| x.0 == key).map(|x| x.1).sum::<f64>() / tot
        };
        let turnover: f64 = keys
            .iter()
            .filter(|key| key.is_some())
            .map(|key| (w_of(&target, 1.0, *key) - w_of(&hold, before, *key)).abs())
            .sum();
        let after = before * (1.0 - cost * turnover);
        hold = target.iter().map(|(a, w)| (*a, after * w)).collect();
        sim.turnover.push(turnover);
        let start_value = before;
        let mut prev = before;
        let mut own = 0.0;
        for d in *b..next {
            let total: f64 = hold.iter().map(|h| h.1).sum();
            for h in hold.iter_mut() {
                let r = match h.0 {
                    Some(a) => {
                        let tau = p.turn_at(a, d);
                        if total > 0.0 {
                            own += h.1 / total * tau;
                        }
                        if rule_cost > 0.0 {
                            p.r[a][d] - rule_cost * tau
                        } else {
                            p.r[a][d]
                        }
                    }
                    None => p.rf[d] / 252.0,
                };
                h.1 *= 1.0 + r;
            }
            let now: f64 = hold.iter().map(|h| h.1).sum();
            // The rebalance cost lands on the year's first day.
            sim.daily
                .push(if prev > 0.0 { now / prev - 1.0 } else { 0.0 });
            prev = now;
        }
        sim.years.push(if start_value > 0.0 {
            prev / start_value - 1.0
        } else {
            0.0
        });
        sim.rule_turnover.push(own);
    }
    sim
}

/// One method on one path.
#[derive(Debug, Clone, Copy, Default)]
pub struct PathResult {
    pub cagr: f64,
    pub sharpe: f64,
    pub max_dd: f64,
    /// Turnover per held year (the first buy included).
    pub turnover: f64,
    /// Held years whose net return beat the all-rules average's, and held years.
    pub wins: usize,
    pub years: usize,
    /// Sum over held years of (the year's net return - the all-rules average's).
    pub excess: f64,
    /// The held assets' own turnover per held year, weighted by the value each held.
    pub rule_turnover: f64,
}

/// Every method on one path at the engine's costs, how often each rule was held by each
/// method (rule index -> years held), for the pick tables, and every method again with each
/// held asset paying [`RULE_COST`] per side on its own turnover (the "+10 bps" results).
pub type PathOut = (Vec<PathResult>, Vec<HashMap<usize, usize>>, Vec<PathResult>);

/// Every method on one path: see [`PathOut`]. Results are in `ms` order.
pub fn run_path(p: &PathRets, ms: &[Method], cost: f64) -> PathOut {
    let mut cache = Rankings::new();
    let scheds: Vec<Schedule> = ms.iter().map(|m| schedule_with(m, p, &mut cache)).collect();
    let gross: Vec<Sim> = scheds.iter().map(|s| simulate(p, s, cost)).collect();
    let net: Vec<Sim> = scheds
        .iter()
        .map(|s| simulate_costed(p, s, cost, RULE_COST))
        .collect();
    let held = scheds
        .iter()
        .map(|sched| {
            let mut h: HashMap<usize, usize> = HashMap::new();
            for (_, v) in sched {
                for &i in v {
                    *h.entry(i).or_default() += 1;
                }
            }
            h
        })
        .collect();
    (results(p, ms, &gross), held, results(p, ms, &net))
}

/// The per-path results of `sims` (in `ms` order), with skill and excess against the
/// all-rules method's own sim.
fn results(p: &PathRets, ms: &[Method], sims: &[Sim]) -> Vec<PathResult> {
    let base = ms
        .iter()
        .position(|m| m.rule == Rule::All)
        .map(|k| sims[k].years.clone());
    let from = schedule_start(p);
    let days = p.cal_days(from, p.days());
    let rf = &p.rf[from..];
    let mut out = Vec::new();
    for sim in sims {
        let st = stats(&sim.daily, rf, days);
        let excess = base.as_ref().map_or(0.0, |b| {
            sim.years.iter().zip(b).map(|(x, y)| x - y).sum::<f64>()
        });
        let wins = base.as_ref().map_or(0, |b| {
            sim.years
                .iter()
                .zip(b)
                .filter(|(x, y)| **x > **y + 1e-12)
                .count()
        });
        let n = sim.years.len().max(1) as f64;
        out.push(PathResult {
            cagr: st.cagr,
            sharpe: st.sharpe,
            max_dd: st.max_dd,
            turnover: sim.turnover.iter().sum::<f64>() / n,
            wins,
            years: sim.years.len(),
            excess,
            rule_turnover: sim.rule_turnover.iter().sum::<f64>() / n,
        });
    }
    out
}

/// The first held day.
pub fn schedule_start(p: &PathRets) -> usize {
    let b = p.bounds();
    b[FIRST_YEAR.min(b.len() - 2)]
}

// ------------------------------------------------------------------ the run

/// One rule of the test (a generated rule as the lab runs it).
#[derive(Debug, Clone)]
pub struct WfRule {
    pub id: String,
    pub label: String,
    pub family: &'static str,
}

/// Every rule of `bm_backtest::generated_specs` (the rules `bm-lab generate` screened), in id
/// order.
pub fn rules() -> Vec<WfRule> {
    bm_backtest::generated_specs()
        .into_iter()
        .map(|s| {
            let id = s.id();
            WfRule {
                family: bm_blend::family(&id),
                label: s.label(),
                id,
            }
        })
        .collect()
}

/// Indices of the survivors in `rules`: by id when the label still matches, else by label (in
/// case the generator renumbered its rules since `survivors.csv` was written).
pub fn survivor_columns(surv: &[Survivor], rules: &[WfRule]) -> Result<Vec<usize>, String> {
    surv.iter()
        .map(|s| {
            rules
                .iter()
                .position(|r| r.id == s.id && r.label == s.label)
                .or_else(|| rules.iter().position(|r| r.label == s.label))
                .ok_or_else(|| {
                    format!(
                        "survivor {} ({}) is not among the generated rules",
                        s.id, s.label
                    )
                })
        })
        .collect()
}

/// `f(0..n)` on `threads` threads, results in index order.
fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= n {
                    break;
                }
                let r = f(k);
                out.lock().unwrap_or_else(|e| e.into_inner()).push((k, r));
            });
        }
    });
    let mut v = out.into_inner().unwrap_or_else(|e| e.into_inner());
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Runs a strategy unchanged and records the turnover it trades at each bar's open: shares
/// bought plus sold, at that open, over the equity there (`generated_costs::Tape::turnover`,
/// computed as it goes with no per-bar copies).
pub struct TurnRecorder<'a> {
    inner: Box<dyn Strategy + 'a>,
    symbols: Vec<String>,
    shares: Vec<f64>,
    close: Vec<f64>,
    equity: f64,
    rate: f64,
    /// One entry per bar the strategy saw (0 for the first).
    pub turnover: Vec<f64>,
}

impl<'a> TurnRecorder<'a> {
    pub fn new(inner: Box<dyn Strategy + 'a>, universe: &[String]) -> Self {
        Self {
            inner,
            symbols: universe.to_vec(),
            shares: vec![0.0; universe.len()],
            close: vec![f64::NAN; universe.len()],
            equity: f64::NAN,
            rate: 0.0,
            turnover: Vec::new(),
        }
    }
}

impl Strategy for TurnRecorder<'_> {
    fn info(&self) -> StrategyInfo {
        self.inner.info()
    }
    fn on_bar(&mut self, ctx: &mut BarContext) {
        let first = self.turnover.is_empty();
        // Equity at this open before its fills (as `Tape::open_equity`).
        let mut cash = self.equity;
        let mut stock = 0.0;
        let mut traded = 0.0;
        for (k, sym) in self.symbols.iter().enumerate() {
            let b = ctx.bars(sym);
            let open = b.open.last().copied().unwrap_or(f64::NAN);
            let close = b.close.last().copied().unwrap_or(f64::NAN);
            let (q0, q1) = (self.shares[k], ctx.shares(sym));
            if q0 != 0.0 {
                cash -= q0 * self.close[k];
                stock += q0 * open;
            }
            let d = (q1 - q0).abs();
            if d > 0.0 && open.is_finite() {
                traded += d * open;
            }
            self.shares[k] = q1;
            self.close[k] = close;
        }
        if cash > 0.0 {
            cash *= 1.0 + self.rate / 252.0;
        }
        let eq = cash + stock;
        let x = if first || !(eq.is_finite() && eq > 0.0) {
            0.0
        } else {
            traded / eq
        };
        self.turnover.push(if x.is_finite() { x } else { 0.0 });
        self.equity = ctx.equity();
        self.rate = ctx.rate();
        self.inner.on_bar(ctx);
    }
}

/// A reference or rule row on world `w`: its equity on the world calendar (NaN where it has
/// no bar; the same engine call as `generated_blends::equity`) and the turnover it traded at
/// each bar's open (0 where it has no bar).
pub fn equity_and_turnover(
    d: &RowDef,
    w: &World,
    index: &HashMap<i64, usize>,
) -> Result<(Vec<f64>, Vec<f64>), String> {
    let (strategy, symbols) = match &d.item {
        Item::Hold(s) => ("buy_hold".to_string(), vec![s.clone()]),
        Item::Rule(id) => (id.clone(), Vec::new()),
        Item::Blend(_) => return Err(format!("{}: a blend is not a walk-forward asset", d.id)),
    };
    let req = BacktestRequest {
        strategy,
        symbols,
        start: Some(w.t[w.start]),
        ..BacktestRequest::default()
    };
    let (info, strat) =
        bm_backtest::strategy(&req.strategy, &req.params).map_err(|e| e.to_string())?;
    let uni = universe(&req, &info)?;
    let mut rec = TurnRecorder::new(strat, &uni);
    let res =
        bm_backtest::run_strategy(&req, &mut rec, &uni, &w.bars).map_err(|e| e.to_string())?;
    let mut eq = vec![f64::NAN; w.t.len()];
    let mut tv = vec![0.0; w.t.len()];
    for ((t, e), x) in res.t.iter().zip(&res.equity).zip(&rec.turnover) {
        if let Some(&i) = index.get(t) {
            eq[i] = *e;
            tv[i] = *x;
        }
    }
    Ok((eq, tv))
}

/// Every rule, then SPY, QQQ and the [`CONSENSUS`] rules, on the chained path of `seed`.
pub fn path_returns(
    seed: u64,
    rules: &[WfRule],
    threads: usize,
) -> (PathRets, Vec<Option<String>>) {
    let defs: Vec<RowDef> = rules
        .iter()
        .map(|r| RowDef {
            id: r.id.clone(),
            name: r.label.clone(),
            kind: "rule",
            item: Item::Rule(r.id.clone()),
            app: true,
            how: r.label.clone(),
        })
        .chain(["SPY", "QQQ"].iter().map(|s| RowDef {
            id: format!("hold-{}", s.to_lowercase()),
            name: format!("hold {s}"),
            kind: "reference",
            item: Item::Hold(s.to_string()),
            app: true,
            how: format!("buy and hold {s}"),
        }))
        .chain(CONSENSUS.iter().map(|id| RowDef {
            id: (*id).to_string(),
            name: (*id).to_string(),
            kind: "reference",
            item: Item::Rule((*id).to_string()),
            app: true,
            how: format!("the catalog rule {id}"),
        }))
        .collect();
    let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
    for d in &defs {
        for s in d.symbols() {
            if !need.contains(&s) {
                need.push(s);
            }
        }
    }
    let c = chain(seed);
    let w: World = generate(&c.scenario, seed, &need);
    let rf_all = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
    let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
    let n_days = w.t.len() - 1 - w.start;
    let res = parallel(defs.len(), threads, |k| {
        // Day `d`'s return runs from bar `start + d` to `start + d + 1`: the turnover traded
        // at the later bar's open belongs to it.
        equity_and_turnover(&defs[k], &w, &index)
            .map(|(eq, tv)| (returns(&eq, w.start), tv[w.start + 1..].to_vec()))
    });
    let mut r = Vec::with_capacity(defs.len());
    let mut turn = Vec::with_capacity(defs.len());
    let mut ok = Vec::with_capacity(defs.len());
    let mut errors = Vec::with_capacity(defs.len());
    for x in res {
        match x {
            Ok((v, tv)) if v.len() == n_days && tv.len() == n_days => {
                r.push(v);
                turn.push(tv);
                ok.push(true);
                errors.push(None);
            }
            Ok((v, _)) => {
                r.push(vec![0.0; n_days]);
                turn.push(vec![0.0; n_days]);
                ok.push(false);
                errors.push(Some(format!("{} days, want {n_days}", v.len())));
            }
            Err(e) => {
                r.push(vec![0.0; n_days]);
                turn.push(vec![0.0; n_days]);
                ok.push(false);
                errors.push(Some(e));
            }
        }
    }
    (
        PathRets {
            seed,
            r,
            rf: rf_all[w.start..w.t.len() - 1].to_vec(),
            t: w.t[w.start..].to_vec(),
            n_rules: rules.len(),
            ok,
            family: rules.iter().map(|r| r.family).collect(),
            turn,
        },
        errors,
    )
}

/// One method over every path.
#[derive(Debug, Clone, Default)]
pub struct MethodAgg {
    pub runs: Vec<(u64, PathResult)>,
}

impl MethodAgg {
    fn col(&self, f: impl Fn(&PathResult) -> f64) -> Vec<f64> {
        self.runs.iter().map(|r| f(&r.1)).collect()
    }
    pub fn cagr_median(&self) -> f64 {
        quantile(&self.col(|r| r.cagr), 0.5)
    }
    pub fn cagr_p10(&self) -> f64 {
        quantile(&self.col(|r| r.cagr), 0.10)
    }
    pub fn sharpe_median(&self) -> f64 {
        quantile(&self.col(|r| r.sharpe), 0.5)
    }
    pub fn worst_dd(&self) -> f64 {
        self.runs
            .iter()
            .map(|r| r.1.max_dd)
            .fold(f64::NAN, f64::max)
    }
    pub fn dd_median(&self) -> f64 {
        quantile(&self.col(|r| r.max_dd), 0.5)
    }
    pub fn blowups(&self) -> usize {
        self.runs.iter().filter(|r| r.1.max_dd >= BLOWUP_DD).count()
    }
    pub fn turnover(&self) -> f64 {
        quantile(&self.col(|r| r.turnover), 0.5)
    }
    /// The held assets' own turnover per held year, median over paths.
    pub fn rule_turnover(&self) -> f64 {
        quantile(&self.col(|r| r.rule_turnover), 0.5)
    }
    pub fn wins(&self) -> usize {
        self.runs.iter().map(|r| r.1.wins).sum()
    }
    pub fn years(&self) -> usize {
        self.runs.iter().map(|r| r.1.years).sum()
    }
    /// Mean over held path-years of the year's net return minus the all-rules average's.
    pub fn excess(&self) -> f64 {
        let y = self.years();
        if y == 0 {
            f64::NAN
        } else {
            self.runs.iter().map(|r| r.1.excess).sum::<f64>() / y as f64
        }
    }
    /// Share of held years that beat the all-rules average.
    pub fn skill(&self) -> f64 {
        let y = self.years();
        if y == 0 {
            f64::NAN
        } else {
            self.wins() as f64 / y as f64
        }
    }
}

/// The whole study.
pub struct WfStudy {
    pub rules: Vec<WfRule>,
    pub methods: Vec<Method>,
    pub aggs: Vec<MethodAgg>,
    /// The same methods with every held asset paying [`RULE_COST`] per side on its own
    /// turnover.
    pub net: Vec<MethodAgg>,
    /// Per method: rule index -> years held over every path.
    pub held: Vec<HashMap<usize, usize>>,
    /// Survivor columns (the static-50 members), in `survivors.csv` order.
    pub survivors: Vec<usize>,
    pub first: u64,
    pub seeds: u64,
    /// Held years per path (the same on every path).
    pub years_held: usize,
    /// Rule runs that failed, and the first failure.
    pub errors: usize,
    pub first_error: Option<String>,
    pub secs: f64,
}

pub fn study(
    rules: Vec<WfRule>,
    survivors: Vec<usize>,
    first: u64,
    seeds: u64,
    threads: usize,
) -> Result<WfStudy, String> {
    study_with(
        rules,
        survivors,
        first,
        seeds,
        threads,
        methods,
        "generate --walk-forward",
    )
}

/// The columns [`methods`] takes: SPY, QQQ, the static top and all survivors, the consensus
/// rules.
pub type MethodsFn = fn(usize, usize, &[usize], &[usize], &[usize]) -> Vec<Method>;

/// [`study`] with the methods `make` builds from the asset columns (the fresh run's subset,
/// `wf_fresh`); `label` prefixes the progress lines.
pub fn study_with(
    rules: Vec<WfRule>,
    survivors: Vec<usize>,
    first: u64,
    seeds: u64,
    threads: usize,
    make: MethodsFn,
    label: &str,
) -> Result<WfStudy, String> {
    let clock = Instant::now();
    let n = rules.len();
    if n == 0 {
        return Err("no generated rules".into());
    }
    let top: Vec<usize> = survivors.iter().take(STATIC_TOP).copied().collect();
    let cons: Vec<usize> = (0..CONSENSUS.len()).map(|k| n + 2 + k).collect();
    let ms = make(n, n + 1, &top, &survivors, &cons);
    let mut aggs = vec![MethodAgg::default(); ms.len()];
    let mut net = vec![MethodAgg::default(); ms.len()];
    let mut held: Vec<HashMap<usize, usize>> = vec![HashMap::new(); ms.len()];
    let (mut errors, mut first_error, mut years_held) = (0, None, 0);
    for seed in first..first + seeds {
        let t0 = Instant::now();
        let (p, errs) = path_returns(seed, &rules, threads);
        for (k, e) in errs.into_iter().enumerate() {
            if let Some(e) = e {
                errors += 1;
                let name = if k < n {
                    rules[k].id.clone()
                } else {
                    ["SPY", "QQQ"]
                        .iter()
                        .chain(&CONSENSUS)
                        .nth(k - n)
                        .map_or_else(String::new, |s| s.to_string())
                };
                first_error.get_or_insert(format!("{name} on seed {seed}: {e}"));
            }
        }
        if !p.ok[n] || !p.ok[n + 1] {
            return Err(format!("buy-and-hold SPY or QQQ failed on seed {seed}"));
        }
        if let Some(k) = cons.iter().position(|&c| !p.ok[c]) {
            return Err(format!("{} failed on seed {seed}", CONSENSUS[k]));
        }
        let ran = (0..n).filter(|&i| p.ok[i]).count();
        let (res, h, res_net) = run_path(&p, &ms, COST);
        years_held = res.first().map_or(0, |r| r.years);
        for (k, r) in res.into_iter().enumerate() {
            aggs[k].runs.push((seed, r));
        }
        for (k, r) in res_net.into_iter().enumerate() {
            net[k].runs.push((seed, r));
        }
        for (k, m) in h.into_iter().enumerate() {
            for (i, c) in m {
                *held[k].entry(i).or_default() += c;
            }
        }
        eprintln!(
            "{label}: seed {seed} done ({ran} of {n} rules ran, {:.0} s, {:.0} s in all)",
            t0.elapsed().as_secs_f64(),
            clock.elapsed().as_secs_f64()
        );
    }
    Ok(WfStudy {
        rules,
        methods: ms,
        aggs,
        net,
        held,
        survivors,
        first,
        seeds,
        years_held,
        errors,
        first_error,
        secs: clock.elapsed().as_secs_f64(),
    })
}

// ------------------------------------------------------------------ outputs

pub const CSV_COLUMNS: [&str; 24] = [
    "scope",
    "method",
    "kind",
    "paths",
    "years",
    "cagr_median",
    "cagr_p10",
    "sharpe_median",
    "worst_dd",
    "dd_median",
    "blowups",
    "turnover_per_year",
    "skill_wins",
    "skill",
    "excess_vs_all",
    "survivor_share",
    "rule_turnover_per_year",
    "cagr_median_plus10bps",
    "cagr_p10_plus10bps",
    "sharpe_median_plus10bps",
    "worst_dd_plus10bps",
    "skill_plus10bps",
    "excess_vs_all_plus10bps",
    "about",
];

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// Share of the years-held of a method that went to survivors.
pub(crate) fn survivor_share(st: &WfStudy, k: usize) -> f64 {
    let h = &st.held[k];
    let tot: usize = h
        .iter()
        .filter(|(i, _)| **i < st.rules.len())
        .map(|x| x.1)
        .sum();
    if tot == 0 {
        return f64::NAN;
    }
    let s: usize = h
        .iter()
        .filter(|(i, _)| st.survivors.contains(i))
        .map(|x| x.1)
        .sum();
    s as f64 / tot as f64
}

/// `walkforward.csv`: one `all` row per method (over every path), then one row per method and
/// path (`scope` = the seed; one path, so median and p10 are that path's value). The
/// `_plus10bps` columns are the same method with every held asset paying [`RULE_COST`] per
/// side on its own turnover (skill and excess against the all-rules average at that cost).
pub fn csv(st: &WfStudy) -> String {
    let mut s = format!(
        "# SYNTHETIC scenarios: walk-forward selection of the generated rules (bm-lab generate --walk-forward). SYNTHETIC: generated prices, not market data. {} chained 20-year paths, seeds {}-{}; each year from the third, rules scored on a trailing window only ({LOOKBACK_YEARS} years unless the method says {LONG_LOOKBACK_YEARS} years or all past years) and held at equal weight for the next year; {} bps per unit of turnover. skill = share of held years beating the all-rules average. _plus10bps: every held rule also pays {} bps per side on its own turnover.\n",
        st.seeds,
        st.first,
        st.first + st.seeds - 1,
        COST * 10_000.0,
        RULE_COST * 10_000.0
    );
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let row =
        |s: &mut String, scope: String, k: usize, a: &MethodAgg, n: &MethodAgg, share: f64| {
            let m = &st.methods[k];
            let all = m.rule == Rule::All;
            let rel = |x: f64| if all { String::new() } else { f4(x) };
            let cells = [
                scope,
                m.id.clone(),
                m.kind.to_string(),
                a.runs.len().to_string(),
                a.years().to_string(),
                f4(a.cagr_median()),
                f4(a.cagr_p10()),
                f4(a.sharpe_median()),
                f4(a.worst_dd()),
                f4(a.dd_median()),
                a.blowups().to_string(),
                f4(a.turnover()),
                a.wins().to_string(),
                rel(a.skill()),
                rel(a.excess()),
                f4(share),
                f4(a.rule_turnover()),
                f4(n.cagr_median()),
                f4(n.cagr_p10()),
                f4(n.sharpe_median()),
                f4(n.worst_dd()),
                rel(n.skill()),
                rel(n.excess()),
                csv_field(&m.about),
            ];
            s.push_str(&cells.join(","));
            s.push('\n');
        };
    for (k, (a, n)) in st.aggs.iter().zip(&st.net).enumerate() {
        row(&mut s, "all".into(), k, a, n, survivor_share(st, k));
    }
    for (k, (a, n)) in st.aggs.iter().zip(&st.net).enumerate() {
        for (run, run_n) in a.runs.iter().zip(&n.runs) {
            let one = MethodAgg { runs: vec![*run] };
            let one_n = MethodAgg { runs: vec![*run_n] };
            row(&mut s, run.0.to_string(), k, &one, &one_n, f64::NAN);
        }
    }
    s
}

fn sh(x: f64) -> String {
    if x.is_finite() {
        format!("{x:.2}")
    } else {
        "n/a".into()
    }
}

fn share(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn share1(x: f64) -> String {
    if x.is_finite() {
        format!("{:.1}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn pp(x: f64) -> String {
    if x.is_finite() {
        format!("{:+.1} pt", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn find(st: &WfStudy, id: &str) -> Option<usize> {
    st.methods.iter().position(|m| m.id == id)
}

/// The walk-forward methods grouped by score, in method order.
pub struct Family {
    /// The score id (`sharpe`, `net-sharpe-5y-cap`, ...).
    pub id: String,
    pub about: String,
    /// 17 for the round-17 scores, 18 for the round-18 ones, 23 for the round-23 pools, 24 for
    /// the round-24 pools ([`pool_round`]).
    pub round: u32,
    /// Method indices.
    pub methods: Vec<usize>,
}

pub fn families(st: &WfStudy) -> Vec<Family> {
    let r17 = Score::round17();
    let mut out: Vec<Family> = Vec::new();
    for (k, m) in st.methods.iter().enumerate() {
        let Rule::Pick(score, pick) = &m.rule else {
            continue;
        };
        // A pool (rounds 23 and 24) is its own family: one method, apart from its score's six
        // picks.
        let (id, about, round) = match pick {
            PickKind::Pool(n) => (
                format!("{}-pool-{n}", score.id()),
                format!("{}, a pool of the top {n}", score.about()),
                pool_round(score, *n),
            ),
            _ => (
                score.id(),
                score.about(),
                if r17.contains(score) { 17 } else { 18 },
            ),
        };
        match out.iter_mut().find(|f| f.id == id) {
            Some(f) => f.methods.push(k),
            None => out.push(Family {
                id,
                about,
                round,
                methods: vec![k],
            }),
        }
    }
    out
}

/// Round 23: the walk-forward pools against the static survivors (hindsight), all rules and
/// SPY, at the engine's costs and at +[`RULE_COST`] per side on the rules' own trading.
pub fn pool_section(st: &WfStudy) -> String {
    let mut md = String::new();
    let pools = pools_of_round(st, 23);
    if pools.is_empty() {
        return md;
    }
    let _ = writeln!(
        md,
        "## Round 23: the pool without hindsight (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "Does the survivor pool idea survive when the pool is picked from the past only? Each year from the third, the top {POOL_TOP} rules by a cost-aware trailing score are held at equal weight for the year, against the static survivors (picked with hindsight on other synthetic paths), every rule, and SPY. \"+{} bps\" charges every held rule {} bps per side on its own trading.\n", RULE_COST * 10_000.0, RULE_COST * 10_000.0);
    let _ = writeln!(md, "| method | Sharpe | CAGR median / p10 | worst DD | skill | excess / yr | rule turnover / yr | survivors held | Sharpe +{0} bps | CAGR +{0} bps | skill +{0} bps |", RULE_COST * 10_000.0);
    let _ = writeln!(
        md,
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    let refs = [
        format!("static-{}", st.survivors.len()),
        format!("static-top-{STATIC_TOP}"),
        "all-rules".to_string(),
        "hold-spy".to_string(),
    ];
    let rows = pools
        .iter()
        .copied()
        .chain(refs.iter().filter_map(|id| find(st, id)));
    for k in rows {
        let (a, n) = (&st.aggs[k], &st.net[k]);
        let rel = st.methods[k].rule != Rule::All;
        let r = |v: String| if rel { v } else { "-".into() };
        let _ = writeln!(
            md,
            "| `{}` | {} | {} / {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            st.methods[k].id,
            sh(a.sharpe_median()),
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            pct(-a.worst_dd()),
            r(share1(a.skill())),
            r(pp(a.excess())),
            share(a.rule_turnover()),
            share(survivor_share(st, k)),
            sh(n.sharpe_median()),
            pct(n.cagr_median()),
            r(share1(n.skill())),
        );
    }
    let _ = writeln!(md, "\nSkill and excess are against the all-rules average at the same cost. \"Survivors held\" is the share of held rule-years in the {} survivors. The static rows hold rules picked with hindsight; the pools do not.\n", st.survivors.len());
    md
}

pub fn markdown(st: &WfStudy, command: &str) -> String {
    let mut md = String::new();
    let n = st.rules.len();
    let last = st.first + st.seeds - 1;
    let _ = writeln!(
        md,
        "# Walk-forward selection of the generated rules on SYNTHETIC scenarios (not market data)\n"
    );
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths; none has been checked on real bars. Unlike `survivors.csv`, `blends.md` and `robust.md`, no pick here uses hindsight: each year's picks read only the years before it on the same path (the two years before it for the round-17 methods; five years or every past year for some round-18 methods). The static survivor rows are the exception, kept as a yardstick: their members were chosen with hindsight on other synthetic paths (`bm-lab generate`).\n");
    let _ = writeln!(md, "Command: `{command}` ({:.0} s)\n", st.secs);

    let _ = writeln!(
        md,
        "## Setup (SYNTHETIC scenarios, fixed before the first run)\n"
    );
    let _ = writeln!(md, "- **Paths**: {} chained-regime paths, seeds {}-{last} (`chained_regimes`, the generator of `robust.md`; {} years of regimes after the warm-up). No earlier run used these seeds (`generate` uses 1 and up and 1001 and up, `--robust` {}-{}).", st.seeds, st.first, CHAIN_YEARS, CHAIN_SEED, CHAIN_SEED + CHAIN_SEEDS - 1);
    let _ = writeln!(md, "- **Rules**: all {n} rules of the first generator (`gen_0001` to `gen_{n:04}`, the first {n} of `bm_backtest::generated_specs`, the rules `bm-lab generate` screened), no reduction; each runs once over each whole path (from the first trading bar, as in `robust.md`) and its daily returns are kept in memory. A rule whose run fails on a path is never picked or averaged there ({} failed runs{}).", st.errors, st.first_error.as_ref().map_or(String::new(), |e| format!("; first: {e}")));
    let _ = writeln!(md, "- **Years**: {YEAR}-bar years from the first trading bar, the last one running to the end of the path. The first {LOOKBACK_YEARS} years are history only; years {} to the end are held ({} held years per path, {} path-years in all).", FIRST_YEAR + 1, st.years_held, st.years_held as u64 * st.seeds);
    let _ = writeln!(md, "- **Scores** at each year's start, from the trailing {LOOKBACK_YEARS} years only: `sharpe` is the Sharpe over the cash yield; `sharpe-dd` is that Sharpe minus {DD_PENALTY} x the window's max drawdown. A rule with a flat window scores 0 (cash). Ties go to the lower rule id.");
    let _ = writeln!(md, "- **Round-18 scores** (cost-aware walk-forward), all on the plain Sharpe so each changes one thing: `net-sharpe` scores each day's return minus {} bps per side times the rule's own turnover that day (buys plus sells over equity, the engine's 2 bps slippage already paid); `sharpe-{LONG_LOOKBACK_YEARS}y` reads the trailing {LONG_LOOKBACK_YEARS} years (fewer in the first held years, which have only 2 to 4 years behind them); `sharpe-exp` every past year of the path; `sharpe-cap` only rules whose turnover over the trailing {LOOKBACK_YEARS} years is under {:.0}% a year are eligible (a pick holds what is eligible, cash if nothing is); `net-sharpe-{LONG_LOOKBACK_YEARS}y-cap` all three. The decorrelated pick reads its correlations over the score's window. The constants were fixed from first principles before the round-18 run, not tuned on these paths: {} bps per side is the switching cost this study already charges and the middle of the `costs.md` grid; {LONG_LOOKBACK_YEARS} years is about one business cycle; {:.0}% a year at 10 + 2 bps per side costs about 0.36% a year, under a tenth of a stock premium. These are the same 50 paths round 17 reported on, so the new rows are a fresh test of the new scores, not of fresh paths.", RULE_COST * 10_000.0, TURNOVER_CAP * 100.0, RULE_COST * 10_000.0, TURNOVER_CAP * 100.0);
    let _ = writeln!(md, "- **Picks**: the top 1, 5, 10 and 20; `family-{FAMILY_TOP}` the best rule of each entry family (momentum, trend, breakout, mean reversion, rotation); `decor-{DECOR}` greedy from the top {DECOR_POOL}: the best rule, then repeatedly the one with the lowest mean trailing daily-return correlation to those picked (`generated_blends::decorrelated`). Picks are held at equal weight for the year.");
    let _ = writeln!(md, "- **References**, on the same held years, paths, yearly rebalance and costs: buy-and-hold SPY and QQQ; the consensus catalog rules {} (each one rule: QQQ exposure set by the share of a fixed panel, every distinct entry x filter pair of the generated rules on QQQ shares, that is long; chosen by rule, not by results); `static-top-{STATIC_TOP}` (the gen-top-{STATIC_TOP} members, the first {STATIC_TOP} rows of `survivors.csv`) and `static-{}` (all survivors), fixed: chosen with hindsight on the paths of `bm-lab generate`, so not a fair walk-forward rival but the yardstick the walk-forward picks have to beat; `all-rules`, every rule that ran at equal weight.", CONSENSUS.map(|c| format!("`{c}`")).join(", "), st.survivors.len());
    let _ = writeln!(md, "- **Costs**: between rebalances each holding drifts with its own returns; at each rebalance the set trades back to equal weights at {} bps per unit of turnover (sum of absolute weight changes: the first buy from cash is 1, a full switch 2). Rule returns already carry the backtest engine's own costs; the {} bps charge the switching between rules. The **+{} bps** results (own table below and the `_plus10bps` CSV columns) also charge every held asset {} bps per side on its own trading each day, the all-rules average included, so a method that picks busy rules pays for them.", COST * 10_000.0, COST * 10_000.0, RULE_COST * 10_000.0, RULE_COST * 10_000.0);
    let _ = writeln!(md, "- **Columns**: over the held years of each path; **CAGR** median and 10th percentile over paths; **Sharpe** over the cash yield, median; **worst DD** the deepest drawdown of any path; a **blow-up** a path with a drawdown of 75% or more; **turnover** per held year (median over paths, the first buy included); **skill** the share of held path-years whose net return beat the all-rules average's that year (50% is a coin flip); **excess** the mean over held path-years of the year's net return minus the all-rules average's, in percentage points; **survivor share** the share of held rule-years that went to one of the {} survivors; **rule turnover** the held rules' own trading per held year, weighted by what each held (median over paths).\n", st.survivors.len());

    // ---- summary
    let _ = writeln!(md, "## Summary (SYNTHETIC scenarios)\n");
    let line = |k: usize| {
        let a = &st.aggs[k];
        format!(
            "`{}` CAGR median {} / p10 {}, Sharpe {}, worst DD {}, {} blow-ups",
            st.methods[k].id,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            a.blowups()
        )
    };
    let wf: Vec<usize> = (0..st.methods.len())
        .filter(|&k| st.methods[k].kind == "walk-forward")
        .collect();
    let all = find(st, "all-rules");
    let spy = find(st, "hold-spy");
    let stat = find(st, &format!("static-top-{STATIC_TOP}"));
    for k in [
        spy,
        find(st, "hold-qqq"),
        all,
        stat,
        find(st, &format!("static-{}", st.survivors.len())),
    ]
    .into_iter()
    .flatten()
    {
        let _ = writeln!(md, "- Reference: {}.", line(k));
    }
    for k in CONSENSUS.iter().filter_map(|c| find(st, c)) {
        let a = &st.aggs[k];
        let _ = writeln!(md, "- Consensus rule: {}; beat the all-rules average in {} of held path-years ({} a year).", line(k), share1(a.skill()), pp(a.excess()));
    }
    if let Some(best) = wf.iter().copied().max_by(|a, b| {
        st.aggs[*a]
            .cagr_p10()
            .total_cmp(&st.aggs[*b].cagr_p10())
            .then(b.cmp(a))
    }) {
        let _ = writeln!(
            md,
            "- Best walk-forward method by CAGR p10: {}.",
            line(best)
        );
    }
    if let Some(best) = wf.iter().copied().max_by(|a, b| {
        st.aggs[*a]
            .sharpe_median()
            .total_cmp(&st.aggs[*b].sharpe_median())
            .then(b.cmp(a))
    }) {
        let _ = writeln!(
            md,
            "- Best walk-forward method by median Sharpe: {}.",
            line(best)
        );
    }
    let skills: Vec<f64> = wf.iter().map(|&k| st.aggs[k].skill()).collect();
    let above = skills.iter().filter(|s| **s > 0.5).count();
    let py = st.years_held as f64 * st.seeds as f64;
    let band = if py > 0.0 {
        1.96 * (0.25 / py).sqrt()
    } else {
        f64::NAN
    };
    let _ = writeln!(md, "- Selection skill: {above} of {} walk-forward methods beat the all-rules average in more than half of the held path-years; their skill runs from {} to {} (median {}). A coin flip over {py:.0} path-years lands within 50% +/- {:.1} points 95% of the time (path-years taken as independent; years on one path are not, so the true band is wider).", wf.len(), share1(quantile(&skills, 0.0)), share1(quantile(&skills, 1.0)), share1(quantile(&skills, 0.5)), band * 100.0);
    let ex: Vec<f64> = wf.iter().map(|&k| st.aggs[k].excess()).collect();
    let static_ex = stat.map_or("n/a".to_string(), |k| pp(st.aggs[k].excess()));
    let _ = writeln!(md, "- Mean yearly return over the all-rules average, walk-forward methods: {} to {} (median {}); the static gen-top-{STATIC_TOP}, picked with hindsight: {static_ex}. A skill above 50% with an excess near zero means the picks win slightly more years than they lose but lose more in the years they lose.", pp(quantile(&ex, 0.0)), pp(quantile(&ex, 1.0)), pp(quantile(&ex, 0.5)));
    let shares: Vec<f64> = wf.iter().map(|&k| survivor_share(st, k)).collect();
    let _ = writeln!(md, "- Survivors among the picks: the walk-forward methods put {} to {} of their rule-years in the {} survivors, against {} if rules were drawn at random.", share(quantile(&shares, 0.0)), share(quantile(&shares, 1.0)), st.survivors.len(), share1(st.survivors.len() as f64 / n.max(1) as f64));
    let cmp = |r: Option<usize>, name: &str| -> String {
        let Some(r) = r else { return String::new() };
        let ra = &st.aggs[r];
        let p10 = wf
            .iter()
            .filter(|&&k| st.aggs[k].cagr_p10() > ra.cagr_p10())
            .count();
        let medc = wf
            .iter()
            .filter(|&&k| st.aggs[k].cagr_median() > ra.cagr_median())
            .count();
        let shp = wf
            .iter()
            .filter(|&&k| st.aggs[k].sharpe_median() > ra.sharpe_median())
            .count();
        let dd = wf
            .iter()
            .filter(|&&k| st.aggs[k].worst_dd() < ra.worst_dd())
            .count();
        format!("- Against {name}, of {} walk-forward methods: {p10} have a higher CAGR p10, {medc} a higher median CAGR, {shp} a higher median Sharpe, {dd} a shallower worst drawdown.", wf.len())
    };
    for (r, name) in [
        (spy, "hold SPY"),
        (find(st, "hold-qqq"), "hold QQQ"),
        (stat, "the static gen-top-10 (hindsight)"),
        (all, "the all-rules average"),
    ] {
        let l = cmp(r, name);
        if !l.is_empty() {
            let _ = writeln!(md, "{l}");
        }
    }
    // Round 18: the same comparisons at +10 bps per side on the rules' own trading.
    let fams = families(st);
    let r18: Vec<usize> = fams
        .iter()
        .filter(|f| f.round == 18)
        .flat_map(|f| f.methods.clone())
        .collect();
    if let Some(all) = all {
        let (ag, an) = (&st.aggs[all], &st.net[all]);
        let beat = |set: &[usize], v: &[MethodAgg], base: f64| {
            set.iter().filter(|&&k| v[k].sharpe_median() > base).count()
        };
        let _ = writeln!(md, "- Round 18 (cost-aware scores, longer windows, the turnover cap): {} of {} round-18 methods have a higher median Sharpe than the all-rules average at the engine's costs ({}), {} of {} at +{} bps per side on the rules' own trading (all rules {}); their skill at +{} bps runs from {} to {} (median {}).", beat(&r18, &st.aggs, ag.sharpe_median()), r18.len(), sh(ag.sharpe_median()), beat(&r18, &st.net, an.sharpe_median()), r18.len(), RULE_COST * 10_000.0, sh(an.sharpe_median()), RULE_COST * 10_000.0, share1(quantile(&r18.iter().map(|&k| st.net[k].skill()).collect::<Vec<_>>(), 0.0)), share1(quantile(&r18.iter().map(|&k| st.net[k].skill()).collect::<Vec<_>>(), 1.0)), share1(quantile(&r18.iter().map(|&k| st.net[k].skill()).collect::<Vec<_>>(), 0.5)));
        if let Some(sk) = stat {
            let _ = writeln!(md, "- At +{} bps per side on the rules' own trading: all rules Sharpe {}, CAGR median {}; the static gen-top-{STATIC_TOP} (hindsight) Sharpe {}, CAGR median {}; the walk-forward methods' Sharpe runs from {} to {} (median {}).", RULE_COST * 10_000.0, sh(an.sharpe_median()), pct(an.cagr_median()), sh(st.net[sk].sharpe_median()), pct(st.net[sk].cagr_median()), sh(quantile(&wf.iter().map(|&k| st.net[k].sharpe_median()).collect::<Vec<_>>(), 0.0)), sh(quantile(&wf.iter().map(|&k| st.net[k].sharpe_median()).collect::<Vec<_>>(), 1.0)), sh(quantile(&wf.iter().map(|&k| st.net[k].sharpe_median()).collect::<Vec<_>>(), 0.5)));
        }
    }
    let _ = writeln!(md);

    // ---- score families
    let _ = writeln!(
        md,
        "## Score families (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "Each walk-forward family is one score with its six picks (top 1, 5, 10, 20, `family-{FAMILY_TOP}`, `decor-{DECOR}`); the columns give the median over the six picks and, in brackets, the lowest and highest. The round-23, round-24 and round-25 pools and the reference rows are single methods. \"+{} bps\" charges every held rule {} bps per side on its own trading.\n", RULE_COST * 10_000.0, RULE_COST * 10_000.0);
    let _ = writeln!(md, "| family | round | score | Sharpe | skill | excess | rule turnover / yr | Sharpe +{0} bps | skill +{0} bps | excess +{0} bps |", RULE_COST * 10_000.0);
    let _ = writeln!(md, "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    let spread = |ks: &[usize], f: &dyn Fn(usize) -> f64, fmt: &dyn Fn(f64) -> String| {
        let v: Vec<f64> = ks.iter().map(|&k| f(k)).collect();
        if v.len() == 1 {
            fmt(v[0])
        } else {
            format!(
                "{} ({} to {})",
                fmt(quantile(&v, 0.5)),
                fmt(quantile(&v, 0.0)),
                fmt(quantile(&v, 1.0))
            )
        }
    };
    let mut rows: Vec<(String, String, String, Vec<usize>)> = fams
        .iter()
        .map(|f| {
            (
                if f.methods.len() == 1 {
                    format!("`{}`", st.methods[f.methods[0]].id)
                } else {
                    format!("`wf-{}-*`", f.id)
                },
                f.round.to_string(),
                f.about.clone(),
                f.methods.clone(),
            )
        })
        .collect();
    for (k, m) in st.methods.iter().enumerate() {
        if m.kind == "static" || m.rule == Rule::All {
            rows.push((format!("`{}`", m.id), "-".into(), m.about.clone(), vec![k]));
        }
    }
    for (name, round, about, ks) in &rows {
        let is_all = ks.len() == 1 && st.methods[ks[0]].rule == Rule::All;
        let rel = |f: &dyn Fn(usize) -> f64, fmt: &dyn Fn(f64) -> String| {
            if is_all {
                "-".to_string()
            } else {
                spread(ks, f, fmt)
            }
        };
        let _ = writeln!(
            md,
            "| {name} | {round} | {about} | {} | {} | {} | {} | {} | {} | {} |",
            spread(ks, &|k| st.aggs[k].sharpe_median(), &sh),
            rel(&|k| st.aggs[k].skill(), &share1),
            rel(&|k| st.aggs[k].excess(), &pp),
            spread(ks, &|k| st.aggs[k].rule_turnover(), &share),
            spread(ks, &|k| st.net[k].sharpe_median(), &sh),
            rel(&|k| st.net[k].skill(), &share1),
            rel(&|k| st.net[k].excess(), &pp),
        );
    }
    let _ = writeln!(md);

    // ---- round 23: the pool without hindsight
    md.push_str(&pool_section(st));

    // ---- round 24: better pools without hindsight
    md.push_str(&round24_section(st));

    // ---- round 25: the follow-up pools (judged on the fresh paths)
    md.push_str(&round25_section(st));

    // ---- table
    let _ = writeln!(
        md,
        "## Methods (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "| method | kind | what it holds | CAGR median | CAGR p10 | Sharpe | worst DD | median DD | blow-ups | turnover / yr | skill | excess | survivor share |");
    let _ = writeln!(
        md,
        "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    );
    for (k, m) in st.methods.iter().enumerate() {
        let a = &st.aggs[k];
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} | {:.2} | {} | {} | {} |",
            m.id,
            m.kind,
            m.about,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            pct(-a.dd_median()),
            a.blowups(),
            a.turnover(),
            if m.rule == Rule::All {
                "-".into()
            } else {
                share1(a.skill())
            },
            if m.rule == Rule::All {
                "-".into()
            } else {
                pp(a.excess())
            },
            share(survivor_share(st, k)),
        );
    }
    let _ = writeln!(md);

    // ---- +10 bps on the rules' own trading
    let _ = writeln!(
        md,
        "## At +{} bps per side on the rules' own trading (SYNTHETIC scenarios, {} paths, held years only)\n",
        RULE_COST * 10_000.0,
        st.seeds
    );
    let _ = writeln!(md, "The same methods and held years; every held asset (rules, SPY, QQQ and the consensus rules alike) also pays {} bps per side on its own turnover each day, and skill and excess compare with the all-rules average at that cost. Rule turnover is the held rules' own trading per held year, weighted by what each held (median over paths).\n", RULE_COST * 10_000.0);
    let _ = writeln!(md, "| method | rule turnover / yr | CAGR median | CAGR p10 | Sharpe | worst DD | blow-ups | skill | excess |");
    let _ = writeln!(md, "|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    for (k, m) in st.methods.iter().enumerate() {
        let (a, n) = (&st.aggs[k], &st.net[k]);
        let all = m.rule == Rule::All;
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} | {} | {} | {} | {} | {} |",
            m.id,
            share(a.rule_turnover()),
            pct(n.cagr_median()),
            pct(n.cagr_p10()),
            sh(n.sharpe_median()),
            pct(-n.worst_dd()),
            n.blowups(),
            if all { "-".into() } else { share1(n.skill()) },
            if all { "-".into() } else { pp(n.excess()) },
        );
    }
    let _ = writeln!(md);

    // ---- what the walk-forward picks held
    for id in [
        "wf-sharpe-top-10",
        "wf-sharpe-dd-top-10",
        "wf-net-sharpe-5y-cap-top-10",
    ] {
        let Some(k) = find(st, id) else { continue };
        let mut v: Vec<(usize, usize)> = st.held[k]
            .iter()
            .filter(|(i, _)| **i < st.rules.len())
            .map(|(i, c)| (*i, *c))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let total: usize = v.iter().map(|x| x.1).sum();
        let _ = writeln!(md, "## Most held by `{id}` (SYNTHETIC scenarios)\n");
        let _ = writeln!(md, "{} distinct rules held over {} rule-years; the 10 held most often (years held over all paths; survivor: its rank in `survivors.csv`).\n", v.len(), total);
        let _ = writeln!(md, "| id | rule | family | years held | share | survivor |");
        let _ = writeln!(md, "|---|---|---|---:|---:|---:|");
        for (i, c) in v.iter().take(10) {
            let r = &st.rules[*i];
            let surv = st
                .survivors
                .iter()
                .position(|s| s == i)
                .map_or("-".to_string(), |p| format!("#{}", p + 1));
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} | {} | {} |",
                r.id,
                cut(&md_label(&r.label), 80),
                r.family,
                c,
                share1(*c as f64 / total.max(1) as f64),
                surv
            );
        }
        let _ = writeln!(md);
    }

    let _ = writeln!(md, "## Notes\n");
    let _ = writeln!(md, "- These are SYNTHETIC paths drawn from six regimes in random order; four of the six are crashes or shocks, so SPY's numbers here are harsher than history. Compare rows with each other on the same paths, not with real markets.");
    let _ = writeln!(md, "- The all-rules average is the honest no-skill baseline: a method with skill near 50% picked no better than holding everything, whatever its CAGR.");
    let _ = writeln!(md, "- Every round-17 setting (seeds, two-year lookback, scores, picks, {} bps) was fixed before the first run; nothing was tuned on these paths. The round-18 constants ({} bps per side on the rules' own trading, {LONG_LOOKBACK_YEARS}-year window, {:.0}% turnover cap) were fixed from first principles before the round-18 run; the paths are round 17's, already seen. The round-24 constants ({PERSIST_YEARS} single years for `persist`, k = {SHRINK_DAYS} trading days for `shrunk`, a {:.0}% drawdown cap for `growth`, a pool of {POOL_WIDE}) were fixed the same way before the round-24 run, and the round-25 ones (the `combo` rank average, k = {SHRINK_DAYS_STRONG} for `shrunk60`) before the round-25 run, though both round-25 pools were chosen after seeing round 24 on these paths (`walkforward_fresh.md` judges them on fresh ones). Per-path rows are in `walkforward.csv` (`scope` = seed).", COST * 10_000.0, RULE_COST * 10_000.0, TURNOVER_CAP * 100.0, GROWTH_MAX_DD * 100.0);
    let _ = writeln!(md, "- {} walk-forward methods were tried on the same paths, so the best of them is flattered by the choice; judge the families (six picks each), not the best row.", wf.len());
    md
}

/// The pool methods of `round` ([`pool_round`]), in method order.
fn pools_of_round(st: &WfStudy, round: u32) -> Vec<usize> {
    (0..st.methods.len())
        .filter(|&k| match &st.methods[k].rule {
            Rule::Pick(s, PickKind::Pool(n)) => pool_round(s, *n) == round,
            _ => false,
        })
        .collect()
}

/// Round 24: the new no-hindsight pools against the round-23 pools, the static survivors
/// (hindsight), all rules and SPY, at the engine's costs and at +[`RULE_COST`] per side on the
/// rules' own trading. "Gap closed" is how much of the Sharpe gap between the round-23 pool
/// (`wf-net-sharpe-5y-cap-pool-30`) and the static survivor pool (`static-<n>`) a pool closes.
pub fn round24_section(st: &WfStudy) -> String {
    let mut md = String::new();
    let new = pools_of_round(st, 24);
    if new.is_empty() {
        return md;
    }
    let bps = RULE_COST * 10_000.0;
    let _ = writeln!(
        md,
        "## Round 24: better pools without hindsight (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "Round 23's pool picked from the past (`wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`) kept little of the static survivor pool's Sharpe. Does a better no-hindsight selection close the gap? Five pools, declared before the first run (the constants were fixed from first principles, not tuned), each held at equal weight, refit at the start of every held year, at the same costs as the round-23 pools, and each only from rules under {:.0}% turnover a year over its window:\n", TURNOVER_CAP * 100.0);
    let _ = writeln!(md, "- `persist`: each of the trailing {PERSIST_YEARS} single years, every rule is ranked by that year's Sharpe net of {bps} bps per side; the score is a rule's median rank (lower is better; ties to the lower mean rank). It favours rules that were good every year over one great year. Top {POOL_TOP}.");
    let _ = writeln!(md, "- `shrunk`: the trailing {LONG_LOOKBACK_YEARS}-year net Sharpe s, moved toward the mean m of the eligible rules: m + (s - m) x d / (d + {SHRINK_DAYS}), d the days in the window the rule traded on. Every window has the same length, so a shrink by window length alone could not change the ranking; by trading days it discounts a Sharpe earned on a few bets. Top {POOL_TOP}. (A rule whose trades the engine does not record as share turnover, such as the option-leg rules, has d = 0 and scores the mean.)");
    let _ = writeln!(
        md,
        "- `net-sharpe-exp-cap`: the net Sharpe over every past year of the path. Top {POOL_TOP}."
    );
    let _ = writeln!(md, "- `net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_WIDE}`: round 23's score with a pool of {POOL_WIDE}, to test pool size without hindsight.");
    let _ = writeln!(md, "- `growth`: the trailing {LONG_LOOKBACK_YEARS}-year net CAGR, among rules whose net max drawdown over the window is under {:.0}%. Top {POOL_TOP}, for growth.\n", GROWTH_MAX_DD * 100.0);
    let _ = writeln!(md, "| method | Sharpe | Sharpe +{bps} bps | gap closed | CAGR median / p10 | CAGR +{bps} bps | worst DD | worst DD +{bps} bps | rule turnover / yr | survivors held |");
    let _ = writeln!(md, "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let static_id = format!("static-{}", st.survivors.len());
    let base = find(
        st,
        &format!("wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}"),
    );
    let target = find(st, &static_id);
    let gap = |k: usize| -> String {
        let (Some(lo), Some(hi)) = (base, target) else {
            return "-".into();
        };
        let (lo, hi) = (st.aggs[lo].sharpe_median(), st.aggs[hi].sharpe_median());
        let x = (st.aggs[k].sharpe_median() - lo) / (hi - lo);
        if x.is_finite() && (hi - lo).abs() > 1e-9 {
            share(x)
        } else {
            "n/a".into()
        }
    };
    let refs = [
        static_id.clone(),
        format!("static-top-{STATIC_TOP}"),
        "all-rules".to_string(),
        "hold-spy".to_string(),
    ];
    let rows = new
        .iter()
        .copied()
        .chain(pools_of_round(st, 23))
        .chain(refs.iter().filter_map(|id| find(st, id)));
    for k in rows {
        let (a, n) = (&st.aggs[k], &st.net[k]);
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} | {} / {} | {} | {} | {} | {} | {} |",
            st.methods[k].id,
            sh(a.sharpe_median()),
            sh(n.sharpe_median()),
            if new.contains(&k) { gap(k) } else { "-".into() },
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            pct(n.cagr_median()),
            pct(-a.worst_dd()),
            pct(-n.worst_dd()),
            share(a.rule_turnover()),
            share(survivor_share(st, k)),
        );
    }
    let _ = writeln!(md, "\nSharpe is the median over paths of the held years' Sharpe over cash; \"+{bps} bps\" charges every held rule {bps} bps per side on its own trading. \"Gap closed\" is (pool - `wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`) / (`{static_id}` - `wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}`) in median Sharpe at the engine's costs: 0% is no better than round 23, 100% matches the static survivors picked with hindsight. \"Survivors held\" is the share of held rule-years in the {} survivors. Five pools were tried on the same paths, so the best of them is flattered by the choice.\n", st.survivors.len());
    md
}

/// Round 25: the two follow-up pools against the round-24 pools they come from, the round-23
/// pool, the static survivors (hindsight), all rules and SPY. Both were chosen after seeing
/// round 24 on these paths, so their rows here are flattered; `wf_fresh` judges them.
pub fn round25_section(st: &WfStudy) -> String {
    let mut md = String::new();
    let new = pools_of_round(st, 25);
    if new.is_empty() {
        return md;
    }
    let bps = RULE_COST * 10_000.0;
    let [first, second] = Score::combo_parts();
    let _ = writeln!(
        md,
        "## Round 25: follow-up pools (SYNTHETIC scenarios, {} paths, held years only)\n",
        st.seeds
    );
    let _ = writeln!(md, "Two pools chosen **after** seeing round 24 on these same paths, so their rows here are flattered by that choice; the honest test is the fresh run (`bm-lab generate --walk-forward --fresh`, `walkforward_fresh.md`). Both are pools of the top {POOL_TOP}, net of {bps} bps per side, under {:.0}% turnover a year, refit yearly; the constants were fixed before the first run:\n", TURNOVER_CAP * 100.0);
    let _ = writeln!(md, "- `combo-{LONG_LOOKBACK_YEARS}y-cap`: each rule's rank (0 = best) under `{}` and under `{}`, averaged; only rules ranked by both; ties to the better `{}` rank.", first.id(), second.id(), first.id());
    let _ = writeln!(md, "- `shrunk60-{LONG_LOOKBACK_YEARS}y-cap`: `shrunk` with d / (d + {SHRINK_DAYS_STRONG}) instead of d / (d + {SHRINK_DAYS}), to show how sensitive round 24's best pool is to the shrink strength.\n");
    let _ = writeln!(md, "| method | Sharpe | Sharpe +{bps} bps | CAGR median / p10 | CAGR +{bps} bps | worst DD | worst DD +{bps} bps | rule turnover / yr | survivors held |");
    let _ = writeln!(md, "|---|---:|---:|---:|---:|---:|---:|---:|---:|");
    let parts = [first, second].map(|s| format!("wf-{}-{}", s.id(), PickKind::Pool(POOL_TOP).id()));
    let refs = [
        format!("wf-net-sharpe-{LONG_LOOKBACK_YEARS}y-cap-pool-{POOL_TOP}"),
        format!("static-{}", st.survivors.len()),
        "all-rules".to_string(),
        "hold-spy".to_string(),
    ];
    let rows = new
        .iter()
        .copied()
        .chain(parts.iter().chain(&refs).filter_map(|id| find(st, id)));
    for k in rows {
        let (a, n) = (&st.aggs[k], &st.net[k]);
        let _ = writeln!(
            md,
            "| `{}` | {} | {} | {} / {} | {} | {} | {} | {} | {} |",
            st.methods[k].id,
            sh(a.sharpe_median()),
            sh(n.sharpe_median()),
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            pct(n.cagr_median()),
            pct(-a.worst_dd()),
            pct(-n.worst_dd()),
            share(a.rule_turnover()),
            share(survivor_share(st, k)),
        );
    }
    let _ = writeln!(md, "\nSharpe is the median over paths of the held years' Sharpe over cash; \"+{bps} bps\" charges every held rule {bps} bps per side on its own trading.\n");
    md
}

// ------------------------------------------------------------------ main

pub fn main(
    out: &Path,
    chart: &Path,
    first: u64,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    let path = out.join("survivors.csv");
    let text =
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let surv = read_survivors(&text)?;
    let rules = rules();
    let cols = survivor_columns(&surv, &rules)?;
    eprintln!(
        "generate --walk-forward: {} rules x {seeds} chained paths from seed {first}, {threads} threads",
        rules.len()
    );
    let mut st = study(rules, cols, first, seeds, threads)?;
    st.secs = clock.elapsed().as_secs_f64();
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&st);
    write(&out.join("walkforward.csv"), &text)?;
    write(&out.join("walkforward.md"), &markdown(&st, command))?;
    let src = out.join("walkforward.csv").display().to_string();
    let svg = crate::wf_charts::walkforward_chart(&text, &src)?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    for (k, m) in st.methods.iter().enumerate() {
        let a = &st.aggs[k];
        println!(
            "{:<32} CAGR median {:>6} p10 {:>6} Sharpe {:>5} worst DD {:>5} blow-ups {:>2} turnover {:.2} skill {} | +10 bps Sharpe {:>5} skill {} (SYNTHETIC)",
            m.id,
            pct(a.cagr_median()),
            pct(a.cagr_p10()),
            sh(a.sharpe_median()),
            pct(-a.worst_dd()),
            a.blowups(),
            a.turnover(),
            if m.rule == Rule::All {
                "-".into()
            } else {
                share(a.skill())
            },
            sh(st.net[k].sharpe_median()),
            if m.rule == Rule::All {
                "-".into()
            } else {
                share(st.net[k].skill())
            }
        );
    }
    eprintln!(
        "wrote {}/{{walkforward.csv,walkforward.md}} and {} in {:.0} s",
        out.display(),
        chart.display(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A deterministic pseudo-random path: `n` rules plus seven reference assets (SPY, QQQ and
    /// the five consensus rules), `years` years.
    fn fake(n: usize, years: usize, seed: u64) -> PathRets {
        let days = years * YEAR + 30;
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64 - 0.5
        };
        let fams = [
            "momentum",
            "trend",
            "breakout",
            "mean reversion",
            "rotation",
        ];
        let r: Vec<Vec<f64>> = (0..n + 7)
            .map(|i| {
                // Each rule has its own drift that changes every year, so picks move.
                let drifts: Vec<f64> = (0..=years).map(|_| next() * 0.002).collect();
                (0..days)
                    .map(|d| drifts[d / YEAR] + next() * 0.02 * (1.0 + (i % 3) as f64 * 0.5))
                    .collect()
            })
            .collect();
        // Own turnover per day by asset: about 0%, 50%, 250% and 1,260% a year.
        let levels = [0.0, 0.002, 0.01, 0.05];
        let turn: Vec<Vec<f64>> = (0..n + 7)
            .map(|i| (0..days).map(|_| levels[i % 4] * (1.0 + next())).collect())
            .collect();
        PathRets {
            seed,
            r,
            rf: vec![0.02; days],
            t: (0..=days as i64).map(|d| d * 86_400 * 365 / 252).collect(),
            n_rules: n,
            ok: vec![true; n + 7],
            family: (0..n).map(|i| fams[i % 5]).collect(),
            turn,
        }
    }

    fn all_methods(n: usize) -> Vec<Method> {
        methods(
            n,
            n + 1,
            &[0, 1, 2],
            &[0, 1, 2, 3, 4, 5],
            &[n + 2, n + 3, n + 4, n + 5, n + 6],
        )
    }

    #[test]
    fn settings_are_fresh_seeds_and_the_pre_registered_methods() {
        // No overlap with generate's seeds (1.., 1001..) or --robust's chained seeds.
        const { assert!(WF_SEED >= CHAIN_SEED + CHAIN_SEEDS) };
        const { assert!(WF_SEED > 1000 + 100) };
        let ids: Vec<String> = all_methods(30).iter().map(|m| m.id.clone()).collect();
        for id in [
            "wf-sharpe-top-1",
            "wf-sharpe-top-5",
            "wf-sharpe-top-10",
            "wf-sharpe-top-20",
            "wf-sharpe-family-5",
            "wf-sharpe-decor-8",
            "wf-sharpe-dd-top-1",
            "wf-sharpe-dd-decor-8",
            "hold-spy",
            "hold-qqq",
            "static-top-10",
            "static-6",
            "all-rules",
            "consensus_trend",
            "consensus_lev",
            "consensus_calls",
            "consensus_lev_braked",
            "consensus_slow",
        ] {
            assert!(ids.iter().any(|x| x == id), "{id}");
        }
        // Round 18 adds five scores x six picks after the 12 round-17 methods.
        for id in [
            "wf-net-sharpe-top-10",
            "wf-sharpe-5y-top-10",
            "wf-sharpe-exp-decor-8",
            "wf-sharpe-cap-family-5",
            "wf-net-sharpe-5y-cap-top-1",
            "wf-net-sharpe-5y-cap-decor-8",
        ] {
            assert!(ids.iter().any(|x| x == id), "{id}");
        }
        // Round 23 adds two pools (net-sharpe and net-sharpe-5y-cap, top 30) after them.
        for id in ["wf-net-sharpe-pool-30", "wf-net-sharpe-5y-cap-pool-30"] {
            assert!(ids.iter().any(|x| x == id), "{id}");
        }
        assert_eq!(ids[42], "wf-net-sharpe-pool-30");
        // Round 24 adds five pools after round 23's, before the references.
        let r24 = [
            "wf-persist-5y-cap-pool-30",
            "wf-shrunk-5y-cap-pool-30",
            "wf-net-sharpe-exp-cap-pool-30",
            "wf-net-sharpe-5y-cap-pool-60",
            "wf-growth-5y-cap-pool-30",
        ];
        assert_eq!(ids[44..49], r24);
        // Round 25 adds two pools after round 24's, before the references.
        assert_eq!(
            ids[49..51],
            ["wf-combo-5y-cap-pool-30", "wf-shrunk60-5y-cap-pool-30"]
        );
        assert_eq!(ids[51], "hold-spy");
        assert_eq!(ids.len(), 22 + 30 + 2 + 5 + 2);
        // Without consensus columns the pre-registered 17 (and the 30 + 2 + 5 + 2 new) are
        // unchanged.
        assert_eq!(
            methods(30, 31, &[0], &[0, 1], &[]).len(),
            17 + 30 + 2 + 5 + 2
        );
        // Round-25 constants, fixed before the run.
        assert_eq!(SHRINK_DAYS_STRONG, 60.0);
        for (s, p) in round25_pools() {
            assert!(s.net && s.cap, "{}", s.id());
            assert_eq!(s.window, Window::Years(LONG_LOOKBACK_YEARS));
            assert_eq!(p, PickKind::Pool(POOL_TOP));
            assert_eq!(pool_round(&s, POOL_TOP), 25);
        }
        assert_eq!(
            Score::combo_parts().map(|s| s.id()),
            ["shrunk-5y-cap", "net-sharpe-exp-cap"]
        );
        assert_eq!(POOL_TOP, 30);
        // Round-24 constants, fixed before the run.
        assert_eq!(PERSIST_YEARS, 5);
        assert_eq!(SHRINK_DAYS, 20.0);
        assert_eq!(GROWTH_MAX_DD, 0.35);
        assert_eq!(POOL_WIDE, 60);
        for (s, _) in round24_pools() {
            assert!(s.net && s.cap, "{}", s.id());
        }
        // The round-17 methods keep their ids, descriptions and order.
        let ms = all_methods(30);
        assert_eq!(ids[11], "wf-sharpe-dd-decor-8");
        assert_eq!(
            ms[0].about,
            "the best rule by trailing Sharpe, equal weight".to_string()
        );
        assert_eq!(Score::from(ScoreKind::SharpeDd).id(), "sharpe-dd");
        // Round-18 constants, fixed before the run.
        assert_eq!(RULE_COST, 0.001);
        assert_eq!(LONG_LOOKBACK_YEARS, 5);
        assert_eq!(TURNOVER_CAP, 3.0);
    }

    /// The round-17 methods only (and the references): what round 17 ran.
    fn round17_methods(n: usize) -> Vec<Method> {
        all_methods(n)
            .into_iter()
            .filter(|m| match &m.rule {
                Rule::Pick(s, _) => Score::round17().contains(s),
                _ => true,
            })
            .collect()
    }

    #[test]
    fn round_18_leaves_the_round_17_rows_unchanged() {
        // Every round-17 method gives bit-identical results with or without the round-18
        // methods beside it (shared rankings change nothing), and the +10 bps simulation at
        // zero rule cost is the plain one.
        let p = fake(40, 7, 17);
        let old = round17_methods(40);
        assert_eq!(old.len(), 22);
        let all = all_methods(40);
        let (a, ha, _) = run_path(&p, &old, COST);
        let (b, hb, _) = run_path(&p, &all, COST);
        for (k, m) in old.iter().enumerate() {
            let j = all.iter().position(|x| x.id == m.id).unwrap();
            let (x, y) = (&a[k], &b[j]);
            assert_eq!(x.cagr.to_bits(), y.cagr.to_bits(), "{}", m.id);
            assert_eq!(x.sharpe.to_bits(), y.sharpe.to_bits(), "{}", m.id);
            assert_eq!(x.max_dd.to_bits(), y.max_dd.to_bits(), "{}", m.id);
            assert_eq!(x.turnover.to_bits(), y.turnover.to_bits(), "{}", m.id);
            assert_eq!(x.excess.to_bits(), y.excess.to_bits(), "{}", m.id);
            assert_eq!(x.wins, y.wins, "{}", m.id);
            assert_eq!(ha[k], hb[j], "{}", m.id);
        }
        // The round-17 rankings and picks ignore turnover entirely.
        let mut q = p.clone();
        q.turn.clear();
        for m in &old {
            assert_eq!(schedule(m, &p), schedule(m, &q), "{}", m.id);
        }
        for m in &all {
            let s = schedule(m, &p);
            let (x, y) = (simulate(&p, &s, COST), simulate_costed(&p, &s, COST, 0.0));
            assert_eq!(x.daily, y.daily);
            assert_eq!(x.years, y.years);
        }
    }

    #[test]
    fn round_18_scores_read_costs_windows_and_the_cap() {
        let mut p = fake(8, 7, 23);
        // Rules 0 and 1 have the same returns; rule 0 trades 20% of its equity a day.
        p.r[1] = p.r[0].clone();
        p.turn[0] = vec![0.2; p.days()];
        p.turn[1] = vec![0.0; p.days()];
        let b = p.bounds()[FIRST_YEAR];
        let [net, five, exp, cap, combo] = Score::round18();
        let gross = ranking(&p, b, ScoreKind::Sharpe);
        let pos = |v: &[usize], i: usize| v.iter().position(|&x| x == i).unwrap();
        // Gross: a tie, broken by index. Net: the busy twin falls behind the quiet one.
        assert_eq!(pos(&gross, 0) + 1, pos(&gross, 1));
        let n = ranking(&p, b, net);
        assert!(pos(&n, 1) < pos(&n, 0));
        // The cap drops every rule over 300% a year (rule 0, and the 1,260% rules 3 and 7).
        let c = ranking(&p, b, cap);
        assert!(!c.contains(&0) && !c.contains(&3) && !c.contains(&7));
        assert!(c.contains(&1) && c.contains(&2));
        for &i in &c {
            assert!(p.turnover_per_year(i, cap.start(b), b) < TURNOVER_CAP);
        }
        assert_eq!(ranking(&p, b, combo).len(), c.len());
        // Windows: two years back, five (fewer near the start), or everything.
        let late = p.bounds()[6];
        assert_eq!(Score::from(ScoreKind::Sharpe).start(late), late - 2 * YEAR);
        assert_eq!(five.start(late), late - 5 * YEAR);
        assert_eq!(five.start(b), 0);
        assert_eq!(exp.start(late), 0);
        assert_eq!(five.id(), "sharpe-5y");
        assert_eq!(exp.id(), "sharpe-exp");
        assert_eq!(combo.id(), "net-sharpe-5y-cap");
        // Nobody eligible: a capped method holds cash.
        let mut q = p.clone();
        q.turn = vec![vec![1.0; q.days()]; q.r.len()];
        assert!(ranking(&q, b, cap).is_empty());
        let m = Method {
            id: "x".into(),
            kind: "walk-forward",
            about: String::new(),
            rule: Rule::Pick(cap, PickKind::Decor),
        };
        assert!(schedule(&m, &q).iter().all(|(_, h)| h.is_empty()));
        let s = simulate(&q, &schedule(&m, &q), COST);
        assert!(s.turnover.iter().all(|t| *t == 0.0));
    }

    #[test]
    fn the_plus_10_bps_results_charge_the_held_rules_own_trading() {
        let p = fake(40, 6, 29);
        let ms = all_methods(40);
        let (g, _, n) = run_path(&p, &ms, COST);
        for (k, m) in ms.iter().enumerate() {
            // The charge costs whatever trades (a quarter of the fake assets never trade).
            if g[k].rule_turnover > 0.0 {
                assert!(n[k].cagr < g[k].cagr, "{}", m.id);
            } else {
                assert_eq!(n[k].cagr.to_bits(), g[k].cagr.to_bits(), "{}", m.id);
            }
            if matches!(m.rule, Rule::Pick(..) | Rule::All) {
                assert!(g[k].rule_turnover > 0.0, "{}", m.id);
            }
        }
        // One asset held all along, flat returns: the value is exactly the charges.
        let mut q = fake(2, 4, 3);
        for col in q.r.iter_mut() {
            col.iter_mut().for_each(|x| *x = 0.0);
        }
        q.turn[0] = vec![0.5; q.days()];
        let b = q.bounds();
        let sched = vec![(b[2], vec![0]), (b[3], vec![0])];
        let s = simulate_costed(&q, &sched, 0.0, RULE_COST);
        let days = q.days() - b[2];
        let value: f64 = s.daily.iter().map(|r| 1.0 + r).product();
        let want = (1.0 - RULE_COST * 0.5).powi(days as i32);
        assert!((value - want).abs() < 1e-12, "{value} vs {want}");
        assert!((s.rule_turnover[0] - 0.5 * YEAR as f64).abs() < 1e-9);
    }

    #[test]
    fn the_turnover_recorder_matches_the_cost_study() {
        // The walk-forward's engine call gives the same equity as `generated_blends::equity`
        // (so the round-17 rows reproduce) and the same turnover as `generated_costs`' tape.
        use crate::generated_costs::{run_unit, Unit};
        let defs: Vec<RowDef> = [
            "gen_0001",
            "gen_0346",
            "gen_2700",
            "gen_3000",
            "consensus_trend",
        ]
        .iter()
        .map(|id| RowDef {
            id: id.to_string(),
            name: id.to_string(),
            kind: "rule",
            item: Item::Rule(id.to_string()),
            app: true,
            how: String::new(),
        })
        .chain(std::iter::once(RowDef {
            id: "hold-spy".into(),
            name: "hold SPY".into(),
            kind: "reference",
            item: Item::Hold("SPY".into()),
            app: true,
            how: String::new(),
        }))
        .collect();
        let mut need: Vec<String> = vec!["SPY".into(), "QQQ".into(), "^IRX".into()];
        for d in &defs {
            for s in d.symbols() {
                if !need.contains(&s) {
                    need.push(s);
                }
            }
        }
        let sc = crate::stress::scenarios()
            .into_iter()
            .find(|s| s.id == "v_crash_2020")
            .unwrap();
        let w = generate(&sc, 1, &need);
        let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
        let base = BacktestRequest {
            start: Some(w.t[w.start]),
            ..BacktestRequest::default()
        };
        let mut traded = 0;
        for d in &defs {
            let (eq, tv) = equity_and_turnover(d, &w, &index).unwrap();
            let (want, _) = crate::generated_blends::equity(d, &w, &index).unwrap();
            assert_eq!(eq.len(), want.len());
            assert!(
                eq.iter()
                    .zip(&want)
                    .all(|(x, y)| x.to_bits() == y.to_bits()),
                "{}",
                d.id
            );
            let unit = match &d.item {
                Item::Hold(s) => Unit {
                    strategy: "buy_hold".into(),
                    symbols: vec![s.clone()],
                    params: HashMap::new(),
                },
                Item::Rule(id) => Unit {
                    strategy: id.clone(),
                    symbols: Vec::new(),
                    params: HashMap::new(),
                },
                Item::Blend(_) => unreachable!(),
            };
            let (runs, _) = run_unit(&unit, &base, &w.bars, &[0]).unwrap();
            let run = runs[0].as_ref().unwrap();
            let mut tape = vec![0.0; w.t.len()];
            for (t, x) in run.res.t.iter().zip(&run.turnover) {
                if let Some(&i) = index.get(t) {
                    tape[i] = *x;
                }
            }
            assert_eq!(tv, tape, "{}", d.id);
            if tv.iter().sum::<f64>() > 0.0 {
                traded += 1;
            } else {
                // Option legs are not share turnover (the engine charges them per contract
                // and half the spread itself): the deep ITM call rule records none.
                assert_eq!(d.id, "gen_3000");
            }
        }
        assert_eq!(traded, defs.len() - 1);
    }

    #[test]
    fn the_pool_holds_the_top_30_by_its_cost_aware_score_from_the_past_only() {
        let p = fake(40, 6, 11);
        let ms = all_methods(40);
        let by_id = |id: &str| ms.iter().find(|m| m.id == id).unwrap();
        let [net, combo] = Score::round23();
        assert!(net.net && !net.cap && net.window == Window::Years(LOOKBACK_YEARS));
        assert!(combo.net && combo.cap && combo.window == Window::Years(LONG_LOOKBACK_YEARS));
        for (id, score) in [
            ("wf-net-sharpe-pool-30", net),
            ("wf-net-sharpe-5y-cap-pool-30", combo),
        ] {
            let m = by_id(id);
            assert_eq!(m.rule, Rule::Pick(score, PickKind::Pool(POOL_TOP)));
            for (b, held) in schedule(m, &p) {
                let top: Vec<usize> = ranking(&p, b, score).into_iter().take(POOL_TOP).collect();
                assert_eq!(held, top, "{id} at day {b}");
                // Scrambling every day from the refit on changes nothing it holds.
                let mut q = p.clone();
                for r in q.r.iter_mut() {
                    for x in r[b..].iter_mut() {
                        *x = -*x * 3.0;
                    }
                }
                let top_q: Vec<usize> = ranking(&q, b, score).into_iter().take(POOL_TOP).collect();
                assert_eq!(held, top_q, "{id} read past day {b}");
            }
        }
        // The pools leave the round-18 families' six picks alone.
        let st_methods = ms.clone();
        let fams = {
            let st = WfStudy {
                rules: Vec::new(),
                methods: st_methods,
                aggs: Vec::new(),
                net: Vec::new(),
                held: Vec::new(),
                survivors: Vec::new(),
                first: 7001,
                seeds: 0,
                years_held: 0,
                errors: 0,
                first_error: None,
                secs: 0.0,
            };
            families(&st)
        };
        assert_eq!(fams.iter().filter(|f| f.round == 18).count(), 5);
        assert!(fams
            .iter()
            .filter(|f| f.round < 23)
            .all(|f| f.methods.len() == 6));
        let pools: Vec<&Family> = fams.iter().filter(|f| f.round == 23).collect();
        assert_eq!(pools.len(), 2);
        assert!(pools.iter().all(|f| f.methods.len() == 1));
        // Round 24: five one-method families, the wide pool apart from round 23's pool-30.
        let r24: Vec<&Family> = fams.iter().filter(|f| f.round == 24).collect();
        assert_eq!(r24.len(), 5);
        assert!(r24.iter().all(|f| f.methods.len() == 1));
        assert!(r24.iter().any(|f| f.id == "net-sharpe-5y-cap-pool-60"));
        // Round 25: two one-method families.
        let r25: Vec<&str> = fams
            .iter()
            .filter(|f| f.round == 25)
            .map(|f| f.id.as_str())
            .collect();
        assert_eq!(r25, ["combo-5y-cap-pool-30", "shrunk60-5y-cap-pool-30"]);
    }

    /// A path whose rules 0 and 1 are set by hand from day 0: rule 0 earns a steady 0.08% a
    /// day every year, rule 1 earns 1% a day in year 6 only and loses 0.03% a day in every
    /// other year; both trade a little (25% a year), with the same deterministic noise.
    fn steady_and_one_great_year() -> PathRets {
        let mut p = fake(40, 8, 41);
        let noise = |d: usize| 0.01 * (((d * 7919 + 13) % 101) as f64 / 50.0 - 1.0);
        p.r[0] = (0..p.days()).map(|d| 0.0008 + noise(d)).collect();
        p.r[1] = (0..p.days())
            .map(|d| noise(d) + if d / YEAR == 6 { 0.01 } else { -0.0003 })
            .collect();
        for i in [0, 1] {
            p.turn[i] = vec![0.001; p.days()];
        }
        p
    }

    #[test]
    fn persist_ranks_a_steady_rule_above_one_great_year() {
        let p = steady_and_one_great_year();
        let b = p.bounds()[7];
        let [persist, ..] = Score::round24();
        let [_, combo] = Score::round23();
        let pos = |v: &[usize], i: usize| v.iter().position(|&x| x == i).unwrap();
        // The five-year Sharpe puts the one great year first; persist the steady rule.
        let five = ranking(&p, b, combo);
        assert!(pos(&five, 1) < pos(&five, 0), "{five:?}");
        let order = ranking(&p, b, persist);
        assert!(pos(&order, 0) < pos(&order, 1), "{order:?}");
        assert_eq!(order[0], 0);
        // The score is the median of the five single-year ranks (here rule 0's is 0).
        let ranks: Vec<usize> = (0..PERSIST_YEARS)
            .map(|j| pos(&ranking(&p, b - j * YEAR, Score::single_year(true)), 1))
            .collect();
        assert_eq!(ranks.iter().filter(|&&r| r == 0).count(), 1, "{ranks:?}");
        // The cap still applies over the whole window: the busiest quarter is never ranked.
        assert!(order.iter().all(|&i| i % 4 != 3 || i < 2));
        assert_eq!(persist.id(), "persist-5y-cap");
        // Cached and uncached rankings agree, and the cache holds the single years.
        let mut cache = Rankings::new();
        rank_into(&p, b, persist, &mut cache);
        assert_eq!(cache[&(persist, b)], order);
        assert!(cache.contains_key(&(Score::single_year(true), b - 4 * YEAR)));
    }

    #[test]
    fn shrunk_discounts_a_sharpe_earned_on_few_trading_days() {
        let mut p = steady_and_one_great_year();
        // Rules 8 and 9 have rule 0's returns; 8 never trades, 9 trades a sliver every day.
        p.r[8] = p.r[0].clone();
        p.r[9] = p.r[0].clone();
        p.turn[8] = vec![0.0; p.days()];
        p.turn[9] = vec![1e-7; p.days()];
        let b = p.bounds()[7];
        let [_, shrunk, ..] = Score::round24();
        let [_, combo] = Score::round23();
        let pos = |v: &[usize], i: usize| v.iter().position(|&x| x == i).unwrap();
        // Unshrunk, the costless twin is ahead; shrunk, the one with the trading days.
        let plain = ranking(&p, b, combo);
        assert!(pos(&plain, 8) < pos(&plain, 9));
        let s = ranking(&p, b, shrunk);
        assert!(pos(&s, 9) < pos(&s, 8));
        assert_eq!(s.len(), plain.len());
        assert_eq!(trading_days(&p, 8, shrunk.start(b), b), 0);
        assert_eq!(trading_days(&p, 9, shrunk.start(b), b), 5 * YEAR);
        assert_eq!(shrunk.id(), "shrunk-5y-cap");
    }

    #[test]
    fn shrunk60_shrinks_harder_by_trading_days() {
        let mut p = steady_and_one_great_year();
        let b = p.bounds()[7];
        let [_, shrunk, ..] = Score::round24();
        let [_, strong] = Score::round25();
        assert_eq!(strong.id(), "shrunk60-5y-cap");
        assert!(strong.about().contains("d / (d + 60)"));
        // Each score's value by hand: m + (s - m) d / (d + k) over the eligible rules, k = 20
        // and k = 60; the rankings are those values sorted, best first, ties to the index.
        let by_hand = |k: f64| -> Vec<usize> {
            let a = strong.start(b);
            let days = p.cal_days(a, b);
            let mut v: Vec<(usize, f64, f64)> = Vec::new();
            for i in eligible(&p, strong, a, b) {
                let net: Vec<f64> = (a..b)
                    .map(|d| p.r[i][d] - RULE_COST * p.turn_at(i, d))
                    .collect();
                let x = stats(&net, &p.rf[a..b], days).sharpe;
                if x.is_finite() {
                    v.push((i, x, trading_days(&p, i, a, b) as f64));
                }
            }
            let m = v.iter().map(|x| x.1).sum::<f64>() / v.len() as f64;
            let mut s: Vec<(usize, f64)> = v
                .iter()
                .map(|(i, x, d)| (*i, m + (x - m) * d / (d + k)))
                .collect();
            s.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
            s.into_iter().map(|x| x.0).collect()
        };
        assert_eq!(ranking(&p, b, shrunk), by_hand(SHRINK_DAYS));
        assert_eq!(ranking(&p, b, strong), by_hand(SHRINK_DAYS_STRONG));
        // A strong rule that trades on few days: rule 0's returns, trading on 30 days of the
        // window only. k = 20 keeps 60% of its lead, k = 60 a third, so it ranks lower.
        p.r[5] = p.r[0].iter().map(|x| x + 0.0003).collect();
        p.turn[5] = vec![0.0; p.days()];
        let a = strong.start(b);
        for d in (a..b).step_by((b - a) / 30).take(30) {
            p.turn[5][d] = 0.01;
        }
        assert_eq!(trading_days(&p, 5, a, b), 30);
        let pos = |v: &[usize], i: usize| v.iter().position(|&x| x == i).unwrap();
        let (weak, hard) = (ranking(&p, b, shrunk), ranking(&p, b, strong));
        assert!(pos(&weak, 5) < pos(&hard, 5), "{weak:?} {hard:?}");
        assert_eq!(weak.len(), hard.len());
    }

    #[test]
    fn combo_averages_the_shrunk_and_expanding_ranks() {
        let p = fake(40, 8, 19);
        let [combo, _] = Score::round25();
        let [shrunk, exp] = Score::combo_parts();
        assert_eq!(combo.id(), "combo-5y-cap");
        assert!(combo
            .about()
            .contains("`shrunk-5y-cap` and `net-sharpe-exp-cap`"));
        for &b in &p.bounds()[FIRST_YEAR..8] {
            let (x, y) = (ranking(&p, b, shrunk), ranking(&p, b, exp));
            let pos = |v: &[usize], i: usize| v.iter().position(|&r| r == i);
            // By hand: the sum of the two positions (the same order as their mean), then the
            // shrunk position, then the index; rules ranked by both only.
            let mut want: Vec<(usize, usize, usize)> = (0..p.n_rules)
                .filter_map(|i| Some((i, pos(&x, i)?, pos(&y, i)?)))
                .collect();
            want.sort_by_key(|v| (v.1 + v.2, v.1, v.0));
            let want: Vec<usize> = want.into_iter().map(|v| v.0).collect();
            let got = ranking(&p, b, combo);
            assert_eq!(got, want, "day {b}");
            assert!(got.iter().all(|i| x.contains(i) && y.contains(i)));
            // A rule first under both is first.
            if x[0] == y[0] {
                assert_eq!(got[0], x[0]);
            }
            // Shared cache: the same answer when the parts were ranked first.
            let mut cache = Rankings::new();
            rank_into(&p, b, shrunk, &mut cache);
            rank_into(&p, b, combo, &mut cache);
            assert_eq!(cache[&(combo, b)], got);
            assert!(cache.contains_key(&(exp, b)));
        }
        // A hand-made case: rules 4 and 0 both sum to 2 (1 + 1, 2 + 0), rules 3 and 1 to 5
        // (0 + 5, 3 + 2), rule 2 to 8; ties go to the better shrunk rank. Rule 6, which only
        // the expanding window ranks, is left out.
        let mut cache = Rankings::new();
        let b = 10 * YEAR;
        let q = fake(8, 11, 1);
        cache.insert((shrunk, b), vec![3, 4, 0, 1, 2]);
        cache.insert((exp, b), vec![0, 4, 1, 6, 2, 3]);
        rank_into(&q, b, combo, &mut cache);
        assert_eq!(cache[&(combo, b)], vec![4, 0, 3, 1, 2]);
    }

    #[test]
    fn growth_excludes_rules_over_the_drawdown_cap() {
        let mut p = steady_and_one_great_year();
        let b = p.bounds()[7];
        let [.., growth] = Score::round24();
        // Rule 4 is rule 0 plus a 50% one-day loss inside the window: the best CAGR but one,
        // and a drawdown over the cap.
        p.r[4] = p.r[0].clone();
        p.r[4][b - 2 * YEAR] = -0.5;
        p.turn[4] = vec![0.001; p.days()];
        let [_, combo] = Score::round23();
        assert!(ranking(&p, b, combo).contains(&4));
        let order = ranking(&p, b, growth);
        assert!(!order.contains(&4));
        assert!(order.contains(&0));
        let a = growth.start(b);
        let days = p.cal_days(a, b);
        let net = |i: usize| -> Vec<f64> {
            (a..b)
                .map(|d| p.r[i][d] - RULE_COST * p.turn_at(i, d))
                .collect()
        };
        let st: Vec<_> = order
            .iter()
            .map(|&i| stats(&net(i), &p.rf[a..b], days))
            .collect();
        assert!(st.iter().all(|s| s.max_dd < GROWTH_MAX_DD));
        // Best first by net CAGR.
        assert!(st.windows(2).all(|w| w[0].cagr >= w[1].cagr));
        assert_eq!(growth.id(), "growth-5y-cap");
    }

    #[test]
    fn round_24_pools_pick_from_the_past_only() {
        let p = fake(40, 8, 13);
        let ms = all_methods(40);
        // The round-25 pools too.
        let pools = round24_pools().into_iter().chain(round25_pools());
        for (score, pick) in pools {
            let id = format!("wf-{}-{}", score.id(), pick.id());
            let m = ms.iter().find(|m| m.id == id).unwrap();
            assert_eq!(m.rule, Rule::Pick(score, pick));
            let PickKind::Pool(k) = pick else {
                panic!("{id} is not a pool")
            };
            for (b, held) in schedule(m, &p) {
                let top: Vec<usize> = ranking(&p, b, score).into_iter().take(k).collect();
                assert_eq!(held, top, "{id} at day {b}");
                assert!(!held.is_empty(), "{id} at day {b}");
                // Scrambling returns, cash yield and turnover from the refit on changes nothing
                // it holds.
                let mut q = p.clone();
                for r in q.r.iter_mut() {
                    for x in r[b..].iter_mut() {
                        *x = -*x * 3.0 - 0.2;
                    }
                }
                for x in q.rf[b..].iter_mut() {
                    *x = 0.5;
                }
                for t in q.turn.iter_mut() {
                    for x in t[b..].iter_mut() {
                        *x = 9.0 - *x;
                    }
                }
                let top_q: Vec<usize> = ranking(&q, b, score).into_iter().take(k).collect();
                assert_eq!(held, top_q, "{id} read past day {b}");
                // And the pick changes when the past changes (the test can see a leak).
                let mut z = p.clone();
                for r in z.r.iter_mut().step_by(2) {
                    for x in r[..b].iter_mut() {
                        *x = -*x;
                    }
                }
                let top_z: Vec<usize> = ranking(&z, b, score).into_iter().take(k).collect();
                assert_ne!(held, top_z, "{id} at day {b} ignores the past");
            }
        }
    }

    #[test]
    fn picks_are_deterministic_and_well_formed() {
        let p = fake(40, 6, 7);
        let ms = all_methods(40);
        let a = run_path(&p, &ms, COST);
        let b = run_path(&p, &ms, COST);
        for (x, y) in a.0.iter().zip(&b.0) {
            assert_eq!(x.cagr.to_bits(), y.cagr.to_bits());
            assert_eq!(x.sharpe.to_bits(), y.sharpe.to_bits());
            assert_eq!(x.wins, y.wins);
        }
        assert_eq!(a.1, b.1);
        let bounds = p.bounds();
        assert_eq!(bounds.len(), 7);
        assert_eq!(*bounds.last().unwrap(), p.days());
        for m in &ms {
            let s = schedule(m, &p);
            // Rebalance at the start of years 3..6.
            assert_eq!(
                s.iter().map(|x| x.0).collect::<Vec<_>>(),
                bounds[FIRST_YEAR..6]
            );
            for (_, held) in &s {
                match &m.rule {
                    Rule::Pick(_, PickKind::Top(k)) => assert_eq!(held.len(), *k),
                    Rule::Pick(_, PickKind::Pool(k)) => {
                        assert!(!held.is_empty() && held.len() <= *k, "{}", m.id)
                    }
                    Rule::Pick(_, PickKind::Family) => {
                        assert_eq!(held.len(), FAMILY_TOP);
                        let mut f: Vec<&str> = held.iter().map(|&i| p.family[i]).collect();
                        f.sort();
                        f.dedup();
                        assert_eq!(f.len(), FAMILY_TOP);
                    }
                    Rule::Pick(_, PickKind::Decor) => {
                        assert_eq!(held.len(), DECOR);
                        let mut h = held.clone();
                        h.sort();
                        h.dedup();
                        assert_eq!(h.len(), DECOR);
                    }
                    Rule::All => assert_eq!(held.len(), 40),
                    Rule::Fixed(v) => assert_eq!(held, v),
                }
                // Picks are rules, never the reference assets.
                if matches!(m.rule, Rule::Pick(..)) {
                    assert!(held.iter().all(|&i| i < 40));
                }
                // A capped score holds only rules under the cap (here the busiest quarter is
                // over it).
                if let Rule::Pick(s, _) = &m.rule {
                    if s.cap {
                        assert!(held.iter().all(|&i| i % 4 != 3), "{}", m.id);
                    }
                }
            }
        }
        // A rule that failed is never picked or averaged.
        let mut q = p.clone();
        let best = ranking(&q, bounds[FIRST_YEAR], ScoreKind::Sharpe)[0];
        q.ok[best] = false;
        for m in &ms {
            if matches!(m.rule, Rule::Pick(..) | Rule::All) {
                assert!(schedule(m, &q).iter().all(|(_, h)| !h.contains(&best)));
            }
        }
    }

    #[test]
    fn picks_never_look_ahead() {
        let p = fake(40, 6, 11);
        let ms = all_methods(40);
        let bounds = p.bounds();
        let mut changed_later = false;
        for (k, &b) in bounds.iter().enumerate().take(6).skip(FIRST_YEAR) {
            // Scramble every return from day b on (the future of the pick at b).
            let mut q = p.clone();
            for (i, col) in q.r.iter_mut().enumerate() {
                for (d, x) in col.iter_mut().enumerate().skip(b) {
                    *x = -3.0 * *x + 0.01 * (((i * 31 + d * 7) % 13) as f64 - 6.0) / 6.0;
                }
            }
            for rf in q.rf.iter_mut().skip(b) {
                *rf = 0.5;
            }
            for col in q.turn.iter_mut() {
                for x in col.iter_mut().skip(b) {
                    *x = 7.0 - *x;
                }
            }
            for m in &ms {
                let (a, c) = (schedule(m, &p), schedule(m, &q));
                let upto = k - FIRST_YEAR;
                assert_eq!(a[..=upto], c[..=upto], "{} at year {k}", m.id);
                if a[upto + 1..] != c[upto + 1..] {
                    changed_later = true;
                }
            }
        }
        // The test can see a change: scrambling the past does move later picks.
        assert!(changed_later);
    }

    #[test]
    fn costs_are_charged_on_turnover() {
        // Flat assets: only costs move the value.
        let mut p = fake(4, 6, 3);
        for col in p.r.iter_mut() {
            col.iter_mut().for_each(|x| *x = 0.0);
        }
        let b = p.bounds();
        // Hold asset 0, then switch fully to 1 each year: turnover 1 then 2, 2, 2.
        let sched: Vec<(usize, Vec<usize>)> = (FIRST_YEAR..6)
            .map(|y| (b[y], vec![if y % 2 == 0 { 0 } else { 1 }]))
            .collect();
        let s = simulate(&p, &sched, COST);
        assert_eq!(s.turnover, [1.0, 2.0, 2.0, 2.0]);
        let value: f64 = s.daily.iter().map(|r| 1.0 + r).product();
        let want = (1.0 - COST) * (1.0 - 2.0 * COST).powi(3);
        assert!((value - want).abs() < 1e-12, "{value} vs {want}");
        assert_eq!(s.daily.len(), p.days() - b[FIRST_YEAR]);
        // A fixed set pays once (drift back to equal weight costs nothing when flat).
        let fixed: Vec<(usize, Vec<usize>)> =
            (FIRST_YEAR..6).map(|y| (b[y], vec![0, 1, 2])).collect();
        let f = simulate(&p, &fixed, COST);
        assert_eq!(f.turnover[0], 1.0);
        assert!(f.turnover[1..].iter().all(|t| t.abs() < 1e-12));
        // Without costs the switching set keeps its value; with them it loses exactly the charge.
        let free = simulate(&p, &sched, 0.0);
        assert!(free.daily.iter().all(|r| r.abs() < 1e-15));
        // On a real path, a costed method never beats its cost-free twin.
        let q = fake(40, 6, 5);
        for m in all_methods(40) {
            let s = schedule(&m, &q);
            let net: f64 = simulate(&q, &s, COST)
                .daily
                .iter()
                .map(|r| 1.0 + r)
                .product();
            let gross: f64 = simulate(&q, &s, 0.0)
                .daily
                .iter()
                .map(|r| 1.0 + r)
                .product();
            assert!(net < gross, "{}", m.id);
        }
    }

    #[test]
    fn drift_and_turnover_follow_weights() {
        // Asset 0 doubles over the first held year, asset 1 is flat: weights drift to 2/3, 1/3,
        // so trading back to 1/2, 1/2 is 1/6 + 1/6 = 1/3 of turnover.
        let mut p = fake(2, 4, 1);
        for col in p.r.iter_mut() {
            col.iter_mut().for_each(|x| *x = 0.0);
        }
        let b = p.bounds();
        p.r[0][b[FIRST_YEAR]] = 1.0;
        let sched = vec![(b[2], vec![0, 1]), (b[3], vec![0, 1])];
        let s = simulate(&p, &sched, COST);
        assert!((s.turnover[1] - 1.0 / 3.0).abs() < 1e-12);
        assert!((s.years[0] - (1.5 * (1.0 - COST) - 1.0)).abs() < 1e-12);
    }

    #[test]
    fn returns_handle_gaps_and_ruin() {
        let eq = [1.0, 1.1, f64::NAN, 1.21, 0.0, 0.5];
        let r = returns(&eq, 0);
        assert_eq!(r.len(), 5);
        assert!((r[0] - 0.1).abs() < 1e-12);
        assert_eq!(r[1], 0.0);
        assert!((r[2] - 0.1).abs() < 1e-12);
        assert_eq!(r[3], -1.0);
        assert_eq!(r[4], 0.0);
    }

    #[test]
    fn csv_and_markdown_are_labelled() {
        let rules: Vec<WfRule> = (0..40)
            .map(|i| WfRule {
                id: format!("gen_{:04}", i + 1),
                label: format!("rule {i} | a | b | c | d"),
                family: [
                    "momentum",
                    "trend",
                    "breakout",
                    "mean reversion",
                    "rotation",
                ][i % 5],
            })
            .collect();
        let survivors = vec![0, 1, 2, 3, 4, 5];
        let ms = methods(40, 41, &survivors[..3], &survivors, &[42, 43, 44]);
        let mut aggs = vec![MethodAgg::default(); ms.len()];
        let mut net = vec![MethodAgg::default(); ms.len()];
        let mut held = vec![HashMap::new(); ms.len()];
        for seed in 0..3 {
            let p = fake(40, 6, seed + 20);
            let (res, h, res_net) = run_path(&p, &ms, COST);
            for (k, r) in res.into_iter().enumerate() {
                aggs[k].runs.push((7001 + seed, r));
            }
            for (k, r) in res_net.into_iter().enumerate() {
                net[k].runs.push((7001 + seed, r));
            }
            for (k, m) in h.into_iter().enumerate() {
                for (i, c) in m {
                    *held[k].entry(i).or_default() += c;
                }
            }
        }
        let st = WfStudy {
            rules,
            methods: ms,
            aggs,
            net,
            held,
            survivors,
            first: 7001,
            seeds: 3,
            years_held: 4,
            errors: 0,
            first_error: None,
            secs: 1.0,
        };
        let c = csv(&st);
        assert!(c.starts_with("# SYNTHETIC"));
        assert_eq!(c.lines().nth(1).unwrap(), CSV_COLUMNS.join(","));
        assert_eq!(c.lines().count(), 2 + 59 + 59 * 3);
        assert!(c.lines().all(|l| !l.contains("NaN")));
        let md = markdown(&st, "bm-lab generate --walk-forward");
        assert!(md.contains("SYNTHETIC scenarios, not market data"));
        assert!(md.contains("`wf-sharpe-top-10`"));
        assert!(md.contains("seeds 7001-7003"));
        assert!(md.contains("Consensus rule: `consensus_lev`"));
        assert!(md.contains("## Score families"));
        assert!(md.contains("| `wf-net-sharpe-5y-cap-*` | 18 |"));
        assert!(md.contains("## At +10 bps per side on the rules' own trading"));
        assert!(md.contains("`wf-sharpe-exp-top-20`"));
        assert!(md.contains("## Most held by `wf-net-sharpe-5y-cap-top-10`"));
        // Round 23: the pools are their own one-method families and have their own section.
        assert!(md.contains("| `wf-net-sharpe-pool-30` | 23 |"));
        assert!(md.contains("| `wf-net-sharpe-5y-cap-pool-30` | 23 |"));
        let pools = &md[md.find("## Round 23: the pool without hindsight").unwrap()..];
        let pools = &pools[..pools.find("\n## ").unwrap()];
        for id in [
            "`wf-net-sharpe-pool-30`",
            "`wf-net-sharpe-5y-cap-pool-30`",
            "`static-6`",
            "`static-top-10`",
            "`all-rules`",
            "`hold-spy`",
        ] {
            assert!(pools.contains(&format!("| {id} |")), "{id}");
        }
        // Round 24: one-method families and their own section, with the round-23 pools and the
        // references beside them.
        for id in [
            "wf-persist-5y-cap-pool-30",
            "wf-shrunk-5y-cap-pool-30",
            "wf-net-sharpe-exp-cap-pool-30",
            "wf-net-sharpe-5y-cap-pool-60",
            "wf-growth-5y-cap-pool-30",
        ] {
            assert!(md.contains(&format!("| `{id}` | 24 |")), "{id}");
            assert!(!pools.contains(&format!("| `{id}` |")), "{id} in round 23");
        }
        let r24 = &md[md
            .find("## Round 24: better pools without hindsight")
            .unwrap()..];
        let r24 = &r24[..r24.find("\n## ").unwrap()];
        for id in [
            "`wf-persist-5y-cap-pool-30`",
            "`wf-shrunk-5y-cap-pool-30`",
            "`wf-net-sharpe-exp-cap-pool-30`",
            "`wf-net-sharpe-5y-cap-pool-60`",
            "`wf-growth-5y-cap-pool-30`",
            "`wf-net-sharpe-pool-30`",
            "`wf-net-sharpe-5y-cap-pool-30`",
            "`static-6`",
            "`static-top-10`",
            "`all-rules`",
            "`hold-spy`",
        ] {
            assert!(r24.contains(&format!("| {id} |")), "{id}");
        }
        assert!(r24.contains("| gap closed |"));
        assert!(!r24.contains("`wf-combo-5y-cap-pool-30`"), "round 25 apart");
        // Round 25: two one-method families and their own section, said to be chosen after
        // round 24 and judged on the fresh paths.
        for id in ["wf-combo-5y-cap-pool-30", "wf-shrunk60-5y-cap-pool-30"] {
            assert!(md.contains(&format!("| `{id}` | 25 |")), "{id}");
        }
        let r25 = &md[md.find("## Round 25: follow-up pools").unwrap()..];
        let r25 = &r25[..r25.find("\n## ").unwrap()];
        for id in [
            "`wf-combo-5y-cap-pool-30`",
            "`wf-shrunk60-5y-cap-pool-30`",
            "`wf-shrunk-5y-cap-pool-30`",
            "`wf-net-sharpe-exp-cap-pool-30`",
            "`wf-net-sharpe-5y-cap-pool-30`",
            "`static-6`",
            "`all-rules`",
            "`hold-spy`",
        ] {
            assert!(r25.contains(&format!("| {id} |")), "{id}");
        }
        assert!(r25.contains("chosen **after** seeing round 24"));
        assert!(r25.contains("walkforward_fresh.md"));
        assert!(md.find("## Round 24:").unwrap() < md.find("## Round 25:").unwrap());
        assert!(md.find("## Round 23: the pool").unwrap() < md.find("## Round 24:").unwrap());
        assert!(!md.contains("NaN"));
        let svg = crate::wf_charts::walkforward_chart(&c, "walkforward.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
    }

    #[test]
    fn every_generated_rule_resolves_with_a_family() {
        let r = rules();
        let n = bm_backtest::generated_specs().len();
        assert_eq!(r.len(), n);
        assert_eq!(r[n - 1].id, format!("gen_{n:04}"));
        assert!(r.iter().all(|x| x.family != "other"));
        // The survivors in survivors.csv map onto the rules.
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/lab/generated/survivors.csv"),
        );
        if let Ok(text) = text {
            let surv = read_survivors(&text).unwrap();
            let cols = survivor_columns(&surv, &r).unwrap();
            assert_eq!(cols.len(), surv.len());
        }
    }
}
