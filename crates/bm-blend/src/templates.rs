//! The app's allocator templates: aggressive allocating blends to start from (no puts), each a
//! regime switch on SPY. One source for the app's Blend tab (`bm-app` `blend_templates`) and
//! the lab's crash test (`bm-lab stress`), so the two cannot drift.

use crate::alloc::{RegimeFilter, RegimeSpec, ThreeState};
use crate::{Blend, Cadence, Caps, Guard, Members, SleeveSpec, WeightMode, Weighting};

/// The templates as blends, in order: every spec of [`allocator_specs`] that builds (`id`
/// empty; the app assigns one on save).
pub fn allocator_templates() -> Vec<Blend> {
    allocator_specs()
        .iter()
        .filter_map(|r| r.blend().ok())
        .collect()
}

/// The template specs, in the order the app lists them.
pub fn allocator_specs() -> Vec<RegimeSpec> {
    let s = SleeveSpec::new;
    vec![
        RegimeSpec {
            name: "Levered trend rider".into(),
            description: "While SPY is above its 200-day average and the VIX is under 30, ride leveraged-ETF trend and momentum; otherwise fall back to dual momentum. Aggressive: expect deep drawdowns.".into(),
            regime: "SPY".into(),
            sma: 200,
            vix_max: 30.0,
            risk_on: vec![
                s("levered_trend", &[], &[], 0.4),
                s("daily_momentum", &[], &[], 0.3),
                s("trend_ensemble", &["TQQQ"], &[("target_vol", 0.0)], 0.3),
            ],
            risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
            ..Default::default()
        },
        RegimeSpec {
            name: "Call overwriter".into(),
            description: "In an uptrend (SPY above its 200-day average), write 0.3-delta covered calls on QQQ, hold a trend-following LEAPS call and cross-sectional momentum; cash otherwise. Calls only, no puts.".into(),
            regime: "SPY".into(),
            sma: 200,
            vix_max: 0.0,
            risk_on: vec![
                s("covered_call", &["QQQ"], &[("delta", 0.3)], 0.4),
                s("leaps_trend_call", &["QQQ"], &[], 0.3),
                s("xs_momentum", &[], &[], 0.3),
            ],
            risk_off: vec![],
            ..Default::default()
        },
        RegimeSpec {
            name: "Momentum basket".into(),
            description: "While SPY is above its 200-day average and the VIX is under 30, split between cross-sectional, 52-week-high and breakout momentum; otherwise dual momentum.".into(),
            regime: "SPY".into(),
            sma: 200,
            vix_max: 30.0,
            risk_on: vec![
                s("xs_momentum", &[], &[], 0.34),
                s("high52_momentum", &[], &[], 0.33),
                s("breakout_runner", &[], &[], 0.33),
            ],
            risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
            ..Default::default()
        },
        RegimeSpec {
            name: "Risk-balanced momentum".into(),
            description: "While SPY is above its 200-day average, hold three momentum strategies weighted by inverse volatility of their own last 63 days, rebalanced monthly; otherwise dual momentum. If the blend falls 20% below its peak it moves to dual momentum until those three are back up 8% from their low or 30 trading days pass.".into(),
            regime: "SPY".into(),
            sma: 200,
            vix_max: 0.0,
            risk_on: vec![
                s("xs_momentum", &[], &[], 0.34),
                s("high52_momentum", &[], &[], 0.33),
                s("levered_trend", &[], &[], 0.33),
            ],
            risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
            weighting: Some(Weighting {
                mode: WeightMode::InverseVol,
                lookback: 63,
                rebalance: Cadence::Monthly,
                ..Default::default()
            }),
            guard: Some(Guard {
                max_drawdown: 0.20,
                recover: 0.08,
                cooldown_days: 30,
                fallback: "off".into(),
            }),
            ..Default::default()
        },
        RegimeSpec {
            name: "Three-state market regime".into(),
            description: "Counts four risk-on signals on SPY: above its 200-day average, VIX below VIX3M, credit (HYG/IEF) and breadth (RSP/SPY) above their 50-day averages. All four (bull): leveraged trend and momentum. Two or three (neutral): QQQ covered calls and cross-sectional momentum. One or none (bear): dual momentum. Missing signal data counts as bear. No puts; aggressive.".into(),
            regime: "SPY".into(),
            sma: 200,
            risk_on: vec![
                s("levered_trend", &[], &[], 0.4),
                s("daily_momentum", &[], &[], 0.3),
                s("trend_ensemble", &["TQQQ"], &[("target_vol", 0.0)], 0.3),
            ],
            risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
            three_state: Some(ThreeState {
                bull_at: 4,
                bear_at: 1,
                neutral: vec![
                    s("covered_call", &["QQQ"], &[("delta", 0.3)], 0.5),
                    s("xs_momentum", &[], &[], 0.5),
                ],
            }),
            ..Default::default()
        },
        RegimeSpec {
            name: "Credit-confirmed trend".into(),
            description: "Risk on only while SPY is above its 200-day average, credit investors are taking risk (HYG/IEF above its 50-day average) and the VIX is below VIX3M: then leveraged trend, 52-week-high momentum and a trend-following LEAPS call on QQQ. Otherwise dual momentum. A 20% drawdown moves it to dual momentum until it recovers. No puts.".into(),
            regime: "SPY".into(),
            sma: 200,
            filters: vec![RegimeFilter::Credit, RegimeFilter::VixTerm],
            risk_on: vec![
                s("levered_trend", &[], &[], 0.4),
                s("high52_momentum", &[], &[], 0.3),
                s("leaps_trend_call", &["QQQ"], &[], 0.3),
            ],
            risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
            guard: Some(Guard {
                max_drawdown: 0.20,
                recover: 0.08,
                cooldown_days: 30,
                fallback: "off".into(),
            }),
            ..Default::default()
        },
        family_balanced(),
        capped_family_balanced(),
        core_and_satellite(),
        diversified_risk_off(),
        guarded_aggressive(),
        guarded_core_and_satellite(),
        crash_aware_leverage(),
        crash_aware_core_and_satellite(),
        crash_aware_capped(),
        generated_core_and_satellite(),
        slow_levered_trend_rider(),
        slow_family_balanced(),
        slow_generated_core_and_satellite(),
        survivor_pool_default(),
        or_unavailable("Survivor pool with SPY core", pool_with_core(false)),
        or_unavailable("Survivor pool with idle cash in SPY trend", pool_with_idle_trend()),
        or_unavailable("Levered survivor pool", levered_pool()),
        or_unavailable("Survivor pool with covered-call core", pool_with_core(true)),
        or_unavailable("Survivor pool, concentrated", pool_concentrated()),
        or_unavailable("Survivor breadth-timed SPY", breadth_timed_index()),
    ]
}

/// Round 23: most times its equal share a survivor of the concentrated pool may hold (2 = at
/// most 2/N of the blend): enough to put all the money to work while half the pool is in, the
/// round number asked for, fixed before any run.
pub const CONCENTRATE_CAP: f64 = 2.0;
/// Round 23's breadth-timed index: SPY shares (not QQQ: the pool's capture and beta are measured
/// against SPY, and SPY had the smaller worst drawdown and the better Sharpe of the two on the
/// round-22 holdout), held in full while at least [`BREADTH_FULL`] of the top
/// [`POOL_DEFAULT`] survivors hold a position, at half from [`BREADTH_HALF`], else cash; a
/// level is left only [`BREADTH_BAND`] under its threshold, read at every close. All fixed
/// before any run.
pub const BREADTH_INDEX: &str = "SPY";
pub const BREADTH_FULL: f64 = 0.6;
pub const BREADTH_HALF: f64 = 0.3;
pub const BREADTH_BAND: f64 = 0.1;

/// Round 23: the survivor pool at [`POOL_DEFAULT`] with the money of members that hold nothing
/// shared, pro rata, among those that hold a position, each at most [`CONCENTRATE_CAP`] times
/// its equal share; cash while none is in.
pub fn pool_concentrated() -> Result<RegimeSpec, String> {
    let x = survivor_pool(POOL_DEFAULT)?;
    let cap = CONCENTRATE_CAP;
    Ok(RegimeSpec {
        name: format!("Survivor pool, concentrated (top {POOL_DEFAULT}, cap {cap}x)"),
        description: format!("The first {POOL_DEFAULT} screen survivors, equal shares traded back monthly, as the survivor pool; at each close the money of survivors holding nothing goes pro rata to those holding a position, each at most {cap}x its share; cash while none is in. At most 100% invested. Picked on SYNTHETIC scenarios only; untested on real bars. No puts, no margin."),
        members: Some(Members::Concentrate { cap }),
        ..x
    })
}

/// Round 23: [`BREADTH_INDEX`] shares at 0%, 50% or 100% by the share of the top
/// [`POOL_DEFAULT`] survivors holding a position (breadth). The survivors only signal.
pub fn breadth_timed_index() -> Result<RegimeSpec, String> {
    let surv = screen_survivors();
    if surv.len() < POOL_DEFAULT {
        return Err(format!(
            "the lab lists {} screen survivors, fewer than {POOL_DEFAULT}",
            surv.len()
        ));
    }
    let (full, half, band) = (
        BREADTH_FULL * 100.0,
        BREADTH_HALF * 100.0,
        BREADTH_BAND * 100.0,
    );
    Ok(RegimeSpec {
        name: format!("Survivor breadth-timed {BREADTH_INDEX} (top {POOL_DEFAULT})"),
        description: format!("{BREADTH_INDEX} shares: all in while {full:.0}% or more of the first {POOL_DEFAULT} screen survivors hold a position, half in from {half:.0}%, else cash; a level is left only {band:.0} points under its threshold, read at every close. The survivors only signal and hold no money. Picked on SYNTHETIC scenarios only; untested on real bars. No puts, no margin."),
        regime: "SPY".into(),
        risk_on: vec![SleeveSpec::new("buy_hold", &[BREADTH_INDEX], &[], 1.0)],
        members: Some(Members::Breadth {
            signals: surv
                .iter()
                .take(POOL_DEFAULT)
                .map(|id| SleeveSpec::new(id, &[], &[], 0.0))
                .collect(),
            full_at: BREADTH_FULL,
            half_at: BREADTH_HALF,
            band: BREADTH_BAND,
        }),
        ..Default::default()
    })
}

/// `spec`, or a template named "`name` (unavailable: why)" with no strategies: never a silent
/// gap in the list (`allocator_templates` drops a spec that fails to build; a test checks every
/// template builds).
fn or_unavailable(name: &str, spec: Result<RegimeSpec, String>) -> RegimeSpec {
    spec.unwrap_or_else(|e| RegimeSpec {
        name: format!("{name} (unavailable: {e})"),
        ..Default::default()
    })
}

/// Share of the round-22 core templates held in the core (SPY shares, or SPY with covered
/// calls): the middle of the 30% to 50% asked for, fixed before any run.
pub const CORE_SHARE: f64 = 0.4;
/// Call delta of the covered-call core: further out of the money than the app's 0.3-delta
/// overwriter, to keep more of a rally (round 22's goal), fixed before any run.
pub const CORE_CALL_DELTA: f64 = 0.2;
/// Months of the slow SPY trend rule that holds the pool's idle money (`faber_gtaa`: SPY held
/// while its month-end close is above its 10-month average, about 200 days; checked monthly).
pub const IDLE_TREND_MONTHS: f64 = 10.0;
/// The levered pool's drawdown brake: below 25% from the peak it holds cash until its
/// strategies, followed on paper, are up 10% from their low or 63 trading days pass. Round
/// numbers fixed before any run (round 19's brakes were 20% and 63 days).
pub const LEVERED_BRAKE: (f64, f64, u32) = (0.25, 0.10, 63);

/// The slow SPY trend rule holding [`pool_with_idle_trend`]'s idle money.
pub fn idle_trend() -> SleeveSpec {
    SleeveSpec::new(
        "faber_gtaa",
        &["SPY"],
        &[("lookback_months", IDLE_TREND_MONTHS)],
        0.0,
    )
}

/// Round 22: the first [`POOL_DEFAULT`] survivors at `1 - CORE_SHARE` in equal parts, and a
/// [`CORE_SHARE`] core held in every state: SPY shares, or (`calls`) SPY shares writing
/// one-month [`CORE_CALL_DELTA`]-delta covered calls. Fixed shares, traded back monthly.
pub fn pool_with_core(calls: bool) -> Result<RegimeSpec, String> {
    let mut x = survivor_pool(POOL_DEFAULT)?;
    let each = ((1.0 - CORE_SHARE) / POOL_DEFAULT as f64 * 10_000.0).floor() / 10_000.0;
    for sl in x.risk_on.iter_mut() {
        sl.weight = each;
    }
    let pct = (CORE_SHARE * 100.0).round();
    let (core, name, what) = if calls {
        (
            SleeveSpec::new("covered_call", &["SPY"], &[("delta", CORE_CALL_DELTA)], CORE_SHARE),
            format!("Survivor pool with covered-call core ({pct:.0}/{:.0})", 100.0 - pct),
            format!("SPY shares writing one-month {CORE_CALL_DELTA}-delta covered calls (calls only, covered by the shares)"),
        )
    } else {
        (
            SleeveSpec::new("buy_hold", &["SPY"], &[], CORE_SHARE),
            format!("Survivor pool with SPY core ({pct:.0}/{:.0})", 100.0 - pct),
            "SPY shares".to_string(),
        )
    };
    x.risk_on.insert(0, core);
    Ok(RegimeSpec {
        name,
        description: format!("{pct:.0}% in {what} in every state, to keep more of a rising market; {:.0}% in equal parts across the first {POOL_DEFAULT} screen survivors (survivors.csv order). Fixed shares, traded back monthly. Picked on SYNTHETIC scenarios only; untested on real bars. No puts, no margin.", 100.0 - pct),
        weighting: Some(Weighting {
            mode: WeightMode::Fixed,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        ..x
    })
}

/// Round 22: the survivor pool at [`POOL_DEFAULT`] with its idle money (the share of each
/// survivor while it holds nothing) in [`idle_trend`] instead of cash.
pub fn pool_with_idle_trend() -> Result<RegimeSpec, String> {
    let x = survivor_pool(POOL_DEFAULT)?;
    Ok(RegimeSpec {
        name: format!("Survivor pool, idle cash in SPY trend (top {POOL_DEFAULT})"),
        description: format!("Equal money in the first {POOL_DEFAULT} screen survivors, traded back monthly, as the survivor pool; while a survivor holds nothing, its money is held in a slow SPY trend rule (SPY while its month-end close is above its 10-month average, checked monthly) instead of cash. Picked on SYNTHETIC scenarios only; untested on real bars. No puts, no margin."),
        idle: Some(idle_trend()),
        ..x
    })
}

/// The screen survivors whose vehicle is a 2x or 3x fund (QLD, SSO, TQQQ, UPRO, QLD with
/// covered calls), in survivors.csv order: unlevered positions in levered funds.
pub fn levered_survivors() -> Vec<String> {
    screen_survivors()
        .into_iter()
        .filter(|id| bm_backtest::generated_spec(id).is_some_and(|g| g.vehicle.leverage() >= 2))
        .collect()
}

/// Fewest [`levered_survivors`] the levered pool runs on: round 20's holdout found pools of
/// 10 or more about as good as 50.
pub const LEVERED_MIN: usize = 10;

/// Round 22: equal money in every [`levered_survivors`] ([`LEVERED_MIN`] or more), traded back
/// monthly, with the [`LEVERED_BRAKE`] drawdown guard.
pub fn levered_pool() -> Result<RegimeSpec, String> {
    let ids = levered_survivors();
    let n = ids.len();
    if !(LEVERED_MIN..=POOL_MAX).contains(&n) {
        return Err(format!(
            "the lab lists {n} levered-fund survivors, not {LEVERED_MIN} to {POOL_MAX}"
        ));
    }
    let w = (1.0 / n as f64 * 10_000.0).floor() / 10_000.0;
    let (dd, up, days) = LEVERED_BRAKE;
    Ok(RegimeSpec {
        name: "Levered survivor pool (braked)".into(),
        description: format!("Equal money in the {n} screen survivors that trade 2x or 3x funds (QLD, SSO, TQQQ, UPRO), traded back monthly. Each holds the fund as plain shares with its own sizing, so no margin. If the blend falls {:.0}% below its peak it holds cash until those survivors, followed on paper, are up {:.0}% from their low or {days} trading days pass. Picked on SYNTHETIC scenarios only; untested on real bars. No puts. Aggressive.", dd * 100.0, up * 100.0),
        regime: "SPY".into(),
        risk_on: ids.iter().map(|id| SleeveSpec::new(id, &[], &[], w)).collect(),
        weighting: Some(Weighting {
            mode: WeightMode::Equal,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        guard: Some(Guard {
            max_drawdown: dd,
            recover: up,
            cooldown_days: days,
            fallback: String::new(),
        }),
        ..Default::default()
    })
}

/// `docs/lab/generated/survivors.csv`, written by `bm-lab generate`: the generated rules that
/// survived the SYNTHETIC screen, best full-seed out-of-sample Sharpe first. Read at compile
/// time, so a lab rerun that rewrites it changes the survivor pool template on the next build.
const SURVIVORS_CSV: &str = include_str!("../../../docs/lab/generated/survivors.csv");
/// Pool sizes the survivor pool template takes: round 20's holdout found Sharpe flat from 10
/// to 50 survivors and the worst drawdown still falling to 50, so 20 to 50 is the range.
pub const POOL_MIN: usize = 20;
pub const POOL_MAX: usize = crate::MAX_POOL_SLEEVES;
/// Default pool size: the middle of the range.
pub const POOL_DEFAULT: usize = 30;

/// The screen survivors in `survivors.csv` order (the screen's ranking): ids of generated
/// rules (`gen_NNNN`) on rows whose `survivor` column is true, each once. Rows naming no
/// generated rule of this build are skipped.
pub fn screen_survivors() -> Vec<String> {
    parse_survivors(SURVIVORS_CSV)
}

fn parse_survivors(text: &str) -> Vec<String> {
    let mut lines = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'));
    let header: Vec<&str> = lines
        .next()
        .map(|h| h.split(',').map(str::trim).collect())
        .unwrap_or_default();
    let col = |name: &str| header.iter().position(|c| *c == name);
    let Some(id_col) = col("id") else {
        return Vec::new();
    };
    let flag = col("survivor");
    let mut out: Vec<String> = Vec::new();
    for l in lines {
        let cells: Vec<&str> = l.split(',').map(str::trim).collect();
        let Some(id) = cells.get(id_col) else {
            continue;
        };
        let kept = flag.is_none_or(|f| cells.get(f).is_some_and(|v| *v == "true"));
        if kept && bm_backtest::generated_spec(id).is_some() && !out.iter().any(|x| x == id) {
            out.push((*id).to_string());
        }
    }
    out
}

/// The survivor pool at [`POOL_DEFAULT`] (the template the app lists).
fn survivor_pool_default() -> RegimeSpec {
    survivor_pool(POOL_DEFAULT).unwrap_or_else(|e| RegimeSpec {
        // Never a silent empty template: `allocator_templates` drops a spec that fails to
        // build, and a test checks the pool is listed.
        name: format!("Survivor pool (unavailable: {e})"),
        ..Default::default()
    })
}

/// Equal money in the first `n` screen survivors ([`screen_survivors`], `n` from [`POOL_MIN`]
/// to [`POOL_MAX`]), always on, traded back to equal shares monthly: round 20's recommended
/// pool (SYNTHETIC holdout: no ranking within the survivors, 20 to 50 of them).
pub fn survivor_pool(n: usize) -> Result<RegimeSpec, String> {
    if !(POOL_MIN..=POOL_MAX).contains(&n) {
        return Err(format!(
            "a survivor pool holds {POOL_MIN} to {POOL_MAX} survivors"
        ));
    }
    let surv = screen_survivors();
    if surv.len() < n {
        return Err(format!(
            "the lab lists {} screen survivors, fewer than {n}",
            surv.len()
        ));
    }
    let w = (1.0 / n as f64 * 10_000.0).floor() / 10_000.0;
    Ok(RegimeSpec {
        name: format!("Survivor pool (top {n}, equal weight)"),
        description: format!("Equal money in the first {n} generated rules that survived the lab's screen (bm-lab generate; survivors.csv order), always on, traded back to equal shares monthly. Round 20 found ranking within the survivors adds nothing and pools of 20 to 50 the best trade-off. Every number behind it is from SYNTHETIC scenarios, not market data; untested on real bars. No puts, no margin."),
        regime: "SPY".into(),
        sma: 0,
        vix_max: 0.0,
        risk_on: surv
            .iter()
            .take(n)
            .map(|id| SleeveSpec::new(id, &[], &[], w))
            .collect(),
        weighting: Some(Weighting {
            mode: WeightMode::Equal,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        ..Default::default()
    })
}

/// Closes the tree must pick risk on in a row before a slow template leaves risk off (exits
/// stay at the first close): round 17 measured 5 and 10 on SYNTHETIC paths.
pub const SLOW_REENTRY_DAYS: u32 = 5;
/// No-trade band of the slow templates' monthly rebalances: 5 points of the blend.
pub const SLOW_BAND: f64 = 0.05;

/// Levered trend rider with its turnover cut (round 17, `docs/lab/generated/costs.md`): the
/// same three strategies on slower settings (leveraged trend on a 50-day average and 21-day
/// return instead of 20 and 5, daily momentum re-ranked every 20 days on 20-day returns instead
/// of daily, the TQQQ trend ensemble on 63/126/252-day instead of 21/63/252-day trends), and
/// risk back on only after [`SLOW_REENTRY_DAYS`] closes in a row above the average.
fn slow_levered_trend_rider() -> RegimeSpec {
    let s = SleeveSpec::new;
    RegimeSpec {
        name: "Slow levered trend rider".into(),
        description: "Levered trend rider on slower settings to cut trading costs: while SPY is above its 200-day average and the VIX is under 30, ride leveraged trend (50-day average, 21-day return), momentum re-ranked every 20 days on 20-day returns, and a TQQQ trend ensemble on 63, 126 and 252-day trends; otherwise dual momentum. It leaves risk on at the first close the switch says so, but goes back only after 5 closes in a row say risk on. Settings picked on SYNTHETIC scenarios; untested on real data. Aggressive: expect deep drawdowns. No puts.".into(),
        regime: "SPY".into(),
        sma: 200,
        vix_max: 30.0,
        risk_on: vec![
            s("levered_trend", &[], &[("sma", 50.0), ("lookback", 21.0)], 0.4),
            s("daily_momentum", &[], &[("lookback", 20.0), ("hold", 20.0)], 0.3),
            s(
                "trend_ensemble",
                &["TQQQ"],
                &[("target_vol", 0.0), ("l1", 63.0), ("l2", 126.0)],
                0.3,
            ),
        ],
        risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
        reentry_days: SLOW_REENTRY_DAYS,
        ..Default::default()
    }
}

/// [`family_balanced`] with its turnover cut: leveraged trend on a 50-day average and 21-day
/// return, QQQ volatility risk premium timing on its default 21-day window with 5-day smoothing
/// (instead of 10 and 1), risk back on only after 10 closes in a row above the average, and the
/// monthly rebalance skipped while every share is within [`SLOW_BAND`] of its target.
fn slow_family_balanced() -> RegimeSpec {
    let mut x = family_balanced();
    for sl in x.risk_on.iter_mut() {
        match sl.strategy.as_str() {
            "levered_trend" => {
                sl.params.insert("sma".into(), 50.0);
                sl.params.insert("lookback".into(), 21.0);
            }
            "vrp_timing" => sl.params.clear(),
            _ => {}
        }
    }
    RegimeSpec {
        name: "Slow family-balanced aggressive".into(),
        description: "Family-balanced aggressive on slower settings to cut trading costs: the same six no-put families get the same money while SPY is above its 200-day average, with leveraged trend on a 50-day average and 21-day return and QQQ volatility risk premium timing on a 21-day window smoothed over 5 days. It leaves risk on at the first close below the average but goes back only after 10 closes in a row above it, and skips a monthly rebalance while every share is within 5 points of its target. Otherwise dual momentum. Settings picked on SYNTHETIC scenarios; untested on real data. Aggressive: leveraged ETFs and synthetic option prices.".into(),
        reentry_days: 10,
        rebalance_band: SLOW_BAND,
        ..x
    }
}

/// [`generated_core_and_satellite`] with a slower allocator only: the same strategies, the 40%
/// satellite back on only after [`SLOW_REENTRY_DAYS`] closes in a row above the average, and
/// monthly rebalances skipped while every share is within [`SLOW_BAND`] of its target.
fn slow_generated_core_and_satellite() -> RegimeSpec {
    RegimeSpec {
        name: "Slow generated survivors core and satellite".into(),
        description: "Generated survivors core and satellite with a slower allocator to cut trading costs: the same 60% diversifying core and 40% satellite of four generated rules, but the satellite goes back on only after 5 closes in a row with SPY above its 200-day average (it still leaves at the first close below), and a monthly rebalance is skipped while every share is within 5 points of its target. Picked on SYNTHETIC scenarios only; untested on real data. No puts.".into(),
        reentry_days: SLOW_REENTRY_DAYS,
        rebalance_band: SLOW_BAND,
        ..generated_core_and_satellite()
    }
}

/// `id` on its defaults with the crash guard on (`guard` = 1: market signals, no drawdown stop).
fn guarded(id: &str, weight: f64) -> SleeveSpec {
    SleeveSpec::new(id, &[], &[("guard", 1.0)], weight)
}

/// Leveraged rotation, daily momentum, breakouts and 52-week-high momentum, each with its own
/// crash guard on (the round-8 synthetic crash test found them losing 75% or more unguarded),
/// behind the SPY trend and VIX switch, with [`diversified_risk_off`]'s risk-off side.
fn guarded_aggressive() -> RegimeSpec {
    RegimeSpec {
        name: "Guarded aggressive".into(),
        description: "While SPY is above its 200-day average and the VIX is under 30, split between leveraged rotation, daily leveraged momentum, breakout runners and 52-week-high momentum, each with its crash guard on: it scales down or moves to cash when its own symbols fall below their 200-day average, their volatility spikes into the top decile of the past year or the VIX tops 35 or VIX3M. Otherwise managed futures, bond trend rotation and gold/commodity trend by inverse volatility, rebalanced monthly. The guards are round numbers, untested on real data. No puts.".into(),
        risk_on: vec![
            guarded("lev_rotation", 0.25),
            guarded("daily_momentum", 0.25),
            guarded("breakout_runner", 0.25),
            guarded("high52_momentum", 0.25),
        ],
        ..diversified_risk_off()
    }
}

/// [`core_and_satellite`] with a guarded satellite: leveraged rotation, daily momentum and
/// leveraged dual momentum, each with its crash guard on, instead of the unguardable trend
/// riders.
fn guarded_core_and_satellite() -> RegimeSpec {
    let pool = crate::search::defensive_pool();
    let mut risk_on = vec![
        guarded("lev_rotation", 0.1333),
        guarded("daily_momentum", 0.1333),
        guarded("lev_dual_momentum", 0.1334),
    ];
    risk_on.extend(crate::search::core_sleeves(&pool, 0.6));
    RegimeSpec {
        name: "Guarded core and satellite (60/40)".into(),
        description: "60% sits in the same diversifying core as Core and satellite in every state (eight defensive strategies, equal money per family). 40% rides leveraged rotation, daily leveraged momentum and leveraged dual momentum while SPY is above its 200-day average, each with its crash guard on (scaled down or in cash on its own trend, volatility and VIX signals); below the average that 40% moves into the core. Traded back monthly. The guards are untested on real data. No puts.".into(),
        risk_on,
        ..core_and_satellite()
    }
}

/// The round-11 crash-aware strategies (S99 to S105), each on its defaults: leveraged rules
/// with their own trend gates, vol sizing and exits built in, and the call-only deep ITM LEAPS.
fn crash_aware_sleeves() -> Vec<SleeveSpec> {
    let s = SleeveSpec::new;
    vec![
        s("lev_trend_atr", &[], &[], 1.0),
        s("lev_dual_speed", &[], &[], 1.0),
        s("lev_sector_momentum", &[], &[], 1.0),
        s("beta_momentum_brake", &[], &[], 1.0),
        s("lev_dip_contango", &[], &[], 1.0),
        s("lev_risk_parity", &[], &[], 1.0),
        s("itm_leaps_trend", &[], &[], 1.0),
    ]
}

/// The seven [`crash_aware_sleeves`], equal money per family (five: trend, momentum, mean
/// reversion, allocation, calls) behind the SPY trend and VIX switch, with
/// [`diversified_risk_off`]'s risk-off side.
fn crash_aware_leverage() -> RegimeSpec {
    let mut risk_on = crash_aware_sleeves();
    let ids: Vec<&str> = risk_on.iter().map(|x| x.strategy.as_str()).collect();
    let shares = crate::family_shares(&ids);
    for (x, w) in risk_on.iter_mut().zip(shares) {
        x.weight = (w * 10_000.0).round() / 10_000.0;
    }
    RegimeSpec {
        name: "Crash-aware leverage".into(),
        description: "While SPY is above its 200-day average and the VIX is under 30, give each of five families the same money, split evenly inside it, across the crash-aware leveraged strategies: trend (leveraged trend with an ATR stop, dual-speed leveraged trend), momentum (leveraged sector momentum, high-beta momentum with a drawdown brake), mean reversion (leveraged dip buyer in VIX contango), allocation (leveraged risk parity) and calls (deep in-the-money QQQ LEAPS calls); rebalanced monthly. Each sizes by its own volatility and has its own exits (trend gates, VIX term structure, stops or a drawdown governor). Otherwise managed futures, bond trend rotation and gold/commodity trend by inverse volatility. Untested on real data; synthetic option prices. No puts.".into(),
        risk_on,
        weighting: Some(Weighting {
            mode: WeightMode::Family,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        ..diversified_risk_off()
    }
}

/// [`core_and_satellite`] with a crash-aware satellite: leveraged trend with an ATR stop,
/// dual-speed leveraged trend, leveraged sector momentum and high-beta momentum with a brake,
/// 10% each.
fn crash_aware_core_and_satellite() -> RegimeSpec {
    let s = SleeveSpec::new;
    let pool = crate::search::defensive_pool();
    let mut risk_on = vec![
        s("lev_trend_atr", &[], &[], 0.1),
        s("lev_dual_speed", &[], &[], 0.1),
        s("lev_sector_momentum", &[], &[], 0.1),
        s("beta_momentum_brake", &[], &[], 0.1),
    ];
    risk_on.extend(crate::search::core_sleeves(&pool, 0.6));
    RegimeSpec {
        name: "Crash-aware core and satellite (60/40)".into(),
        description: "60% sits in the same diversifying core as Core and satellite in every state (eight defensive strategies, equal money per family). 40% goes 10% each to leveraged trend with an ATR stop, dual-speed leveraged trend, leveraged sector momentum and high-beta momentum with a drawdown brake while SPY is above its 200-day average; each sizes by its own volatility and has its own exits. Below the average that 40% moves into the core. Traded back monthly. Untested on real data. No puts.".into(),
        risk_on,
        ..core_and_satellite()
    }
}

/// The satellite of [`generated_core_and_satellite`]: four generated rules (`gen_NNNN`, built by
/// `bm_backtest::generated_specs`) that survived the round-13 SYNTHETIC screen (`bm-lab
/// generate`: no blow-up, out-of-sample Sharpe above SPY's) and that `bm-lab generate --blend`
/// picked greedily for low out-of-sample return correlation: SMA 20/100 cross on QQQ with a VIX
/// term-structure filter and ATR sizing, 63-day time-series momentum on QQQ with a credit filter,
/// 126-day dual momentum against bonds on 2x QQQ with a VIX filter and 10% vol sizing, and SMA
/// 20/100 cross on QQQ with an SPY trend filter and 20% vol sizing.
pub const GENERATED_SATELLITE: [&str; 4] = ["gen_0346", "gen_0029", "gen_0935", "gen_0341"];

/// [`crash_aware_core_and_satellite`] with `satellite` (up to four strategies, 10% each) in
/// place of its crash-aware satellite: the same 60% core, switch and monthly trading. The
/// template uses [`GENERATED_SATELLITE`]; `bm-lab generate --blend` builds its candidate here.
pub fn generated_core_and_satellite_with(satellite: &[&str]) -> RegimeSpec {
    let pool = crate::search::defensive_pool();
    let mut risk_on: Vec<SleeveSpec> = satellite
        .iter()
        .take(4)
        .map(|id| SleeveSpec::new(id, &[], &[], 0.1))
        .collect();
    risk_on.extend(crate::search::core_sleeves(&pool, 0.6));
    RegimeSpec {
        name: "Generated survivors core and satellite (60/40)".into(),
        description: "60% sits in the same diversifying core as Core and satellite in every state. 40% goes 10% each to four generated rules that survived the synthetic crash screen (bm-lab generate) while SPY is above its 200-day average: QQQ trend, momentum and dual momentum rules, each with its own VIX, credit or trend filter and sizing. Below the average that 40% moves into the core. Traded back monthly. Picked on SYNTHETIC scenarios only; untested on real data. No puts.".into(),
        risk_on,
        ..crash_aware_core_and_satellite()
    }
}

/// [`generated_core_and_satellite_with`] the [`GENERATED_SATELLITE`]: in the round-13 SYNTHETIC
/// test it had a shallower worst-scenario median drawdown than
/// [`crash_aware_core_and_satellite`] with no blow-up (`docs/lab/generated/blends.md`).
fn generated_core_and_satellite() -> RegimeSpec {
    generated_core_and_satellite_with(&GENERATED_SATELLITE)
}

/// [`crash_aware_leverage`] with [`capped_family_balanced`]'s caps: at most 25% in one
/// underlying (leveraged ETFs count as their index) and 40% in one sector.
fn crash_aware_capped() -> RegimeSpec {
    RegimeSpec {
        name: "Crash-aware capped".into(),
        description: "Crash-aware leverage with concentration caps: the five families of crash-aware leveraged strategies get the same money while SPY is above its 200-day average and the VIX is under 30, but no underlying (QQQ and TQQQ count as one, SPY and UPRO as one) may hold more than 25% of the blend and no sector (semis, tech, broad index, bonds, commodities) more than 40%. Excess goes pro rata to strategies with room, else cash; rebalanced monthly. Otherwise managed futures, bond trend rotation and gold/commodity trend by inverse volatility. Untested on real data; synthetic option prices. No puts.".into(),
        caps: Some(Caps {
            max_per_symbol: 0.25,
            max_per_sector: 0.40,
        }),
        ..crash_aware_leverage()
    }
}

/// One or two strategies from each of six no-put families (trend, momentum, mean reversion,
/// seasonal, risk-managed, calls), each family the same money (`family` weighting, plain equal
/// inside a family, rebalanced monthly). The lab found plain equal weight across no-put
/// families had the best risk-adjusted holdout result.
fn family_balanced() -> RegimeSpec {
    let s = SleeveSpec::new;
    let mut risk_on = vec![
        s("levered_trend", &[], &[], 1.0),
        s("lev_dual_momentum", &[], &[], 1.0),
        s("xs_momentum", &[], &[], 1.0),
        s("accel_momentum", &[], &[], 1.0),
        s("rsi2", &["QQQ"], &[], 1.0),
        s("lev_dip_buyer", &[], &[], 1.0),
        s("lev_seasonal", &[], &[], 1.0),
        s(
            "vrp_timing",
            &["QQQ"],
            &[("rv_window", 10.0), ("smooth", 1.0)],
            1.0,
        ),
        s("covered_call", &["QQQ"], &[("delta", 0.3)], 1.0),
        s("trend_call_overlay", &[], &[], 1.0),
    ];
    let ids: Vec<&str> = risk_on.iter().map(|x| x.strategy.as_str()).collect();
    let shares = crate::family_shares(&ids);
    for (x, w) in risk_on.iter_mut().zip(shares) {
        x.weight = (w * 10_000.0).round() / 10_000.0;
    }
    RegimeSpec {
        name: "Family-balanced aggressive".into(),
        description: "While SPY is above its 200-day average, give each of six no-put strategy families the same money: trend (leveraged trend, leveraged dual momentum), momentum (cross-sectional, accelerating), mean reversion (QQQ RSI(2), leveraged dip buyer), seasonal (leveraged turn of month), risk-managed (QQQ volatility risk premium timing) and calls (QQQ covered calls, trend call overlay), split evenly inside each family and rebalanced monthly; otherwise dual momentum. Aggressive: leveraged ETFs and synthetic option prices.".into(),
        regime: "SPY".into(),
        sma: 200,
        vix_max: 0.0,
        risk_on,
        risk_off: vec![s("dual_momentum", &[], &[], 1.0)],
        weighting: Some(Weighting {
            mode: WeightMode::Family,
            lookback: 63,
            rebalance: Cadence::Monthly,
            tilt: 0.0,
            band: None,
        }),
        ..Default::default()
    }
}

/// [`family_balanced`] with concentration caps: at most 25% of the money in one underlying
/// (QQQ and its leveraged ETFs count as one) and 40% in one sector, trimmed after the family
/// weighting at each monthly rebalance; what no strategy can take stays in cash.
fn capped_family_balanced() -> RegimeSpec {
    RegimeSpec {
        name: "Capped family-balanced".into(),
        description: "Family-balanced aggressive with concentration caps: each no-put strategy family gets the same money while SPY is above its 200-day average, but no underlying (QQQ and TQQQ count as one) may hold more than 25% of the blend and no sector (semis, tech, broad index, bonds, commodities) more than 40%. Excess goes pro rata to strategies with room, else cash; rebalanced monthly. Otherwise dual momentum.".into(),
        caps: Some(Caps {
            max_per_symbol: 0.25,
            max_per_sector: 0.40,
        }),
        ..family_balanced()
    }
}

/// 60% in a diversifying core held in every state (eight defensive strategies from four
/// families, equal money per family), 40% in leveraged trend and momentum while SPY is above its
/// 200-day average; below it the 40% moves into the core too. Traded back monthly.
fn core_and_satellite() -> RegimeSpec {
    let s = SleeveSpec::new;
    let pool = crate::search::defensive_pool();
    let mut risk_on = vec![
        s("levered_trend", &[], &[], 0.1333),
        s("daily_momentum", &[], &[], 0.1333),
        s("trend_ensemble", &["TQQQ"], &[("target_vol", 0.0)], 0.1334),
    ];
    risk_on.extend(crate::search::core_sleeves(&pool, 0.6));
    let monthly = Weighting {
        mode: WeightMode::Fixed,
        lookback: 63,
        rebalance: Cadence::Monthly,
        tilt: 0.0,
        band: None,
    };
    RegimeSpec {
        name: "Core and satellite (60/40)".into(),
        description: "60% sits in a diversifying core in every state: dual momentum, bond trend rotation, credit/curve switch, VAA breadth, gold and commodity trend, diversified dual momentum, risk parity and managed futures, equal money per family (trend, momentum, risk-managed, allocation). 40% rides leveraged trend and momentum while SPY is above its 200-day average; below it that 40% moves into the core. Traded back to these shares monthly. No puts.".into(),
        regime: "SPY".into(),
        sma: 200,
        vix_max: 0.0,
        risk_on,
        risk_off: crate::search::core_sleeves(&pool, 1.0),
        weighting: Some(monthly.clone()),
        risk_off_weighting: Some(monthly),
        ..Default::default()
    }
}

/// The levered trend rider with a diversified risk-off side: managed futures, bond trend
/// rotation and gold/commodity trend weighted by inverse volatility instead of dual momentum.
fn diversified_risk_off() -> RegimeSpec {
    let s = SleeveSpec::new;
    RegimeSpec {
        name: "Aggressive with diversified risk-off".into(),
        description: "While SPY is above its 200-day average and the VIX is under 30, ride leveraged-ETF trend and momentum. Otherwise hold three diversifiers instead of cash: managed futures trend, bond trend rotation and gold/commodity trend, weighted by inverse volatility of their own last 63 days and rebalanced monthly. Aggressive: expect deep drawdowns while risk is on. No puts.".into(),
        regime: "SPY".into(),
        sma: 200,
        vix_max: 30.0,
        risk_on: vec![
            s("levered_trend", &[], &[], 0.4),
            s("daily_momentum", &[], &[], 0.3),
            s("trend_ensemble", &["TQQQ"], &[("target_vol", 0.0)], 0.3),
        ],
        risk_off: vec![
            s("managed_futures_trend", &[], &[], 0.34),
            s("bond_trend_rotation", &[], &[], 0.33),
            s("gold_commodity_trend", &[], &[], 0.33),
        ],
        risk_off_weighting: Some(Weighting {
            mode: WeightMode::InverseVol,
            lookback: 63,
            rebalance: Cadence::Monthly,
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{max_sleeves, MAX_POOL_SLEEVES, MAX_SLEEVES};

    #[test]
    fn survivors_parse_in_file_order_keeping_only_flagged_generated_rules() {
        let text = "# comment\nsource,id,label,survivor\nSYNTHETIC,gen_0003,a,true\nSYNTHETIC,gen_0001,b,false\nSYNTHETIC,golden_cross,c,true\nSYNTHETIC,gen_0002,d,true\nSYNTHETIC,gen_0003,e,true\n";
        assert_eq!(parse_survivors(text), ["gen_0003", "gen_0002"]);
        // No survivor column: every generated rule listed.
        assert_eq!(
            parse_survivors("id\ngen_0005\ngen_0004\n"),
            ["gen_0005", "gen_0004"]
        );
        assert!(parse_survivors("label\nx\n").is_empty());
        // The committed file: the lab's 50 survivors.
        let s = screen_survivors();
        assert!(s.len() >= POOL_MAX, "{}", s.len());
    }

    #[test]
    fn the_survivor_pool_is_the_top_n_at_equal_money_and_validates() {
        let surv = screen_survivors();
        for n in [POOL_MIN, POOL_DEFAULT, POOL_MAX] {
            let spec = survivor_pool(n).unwrap();
            let ids: Vec<&str> = spec.risk_on.iter().map(|x| x.strategy.as_str()).collect();
            assert_eq!(
                ids,
                surv[..n].iter().map(String::as_str).collect::<Vec<_>>()
            );
            assert!(spec.risk_off.is_empty() && spec.sma == 0 && spec.vix_max == 0.0);
            let total: f64 = spec.risk_on.iter().map(|x| x.weight).sum();
            assert!(total <= 1.0 + 1e-9 && total > 0.99, "{total}");
            let w = spec.weighting.clone().unwrap();
            assert_eq!((w.mode, w.rebalance), (WeightMode::Equal, Cadence::Monthly));
            let b = spec.blend().unwrap();
            assert!(b.is_allocator() && !b.uses_puts() && b.sleeves().len() == n);
            assert_eq!(b.symbols, ["SPY"]);
            assert!(b.description.contains("SYNTHETIC"));
        }
        for bad in [0, POOL_MIN - 1, POOL_MAX + 1] {
            assert!(survivor_pool(bad).is_err(), "{bad}");
        }
        let t = allocator_templates();
        assert_eq!(t.len(), allocator_specs().len(), "every template builds");
        let pool = t
            .iter()
            .find(|b| b.name.starts_with("Survivor pool (top"))
            .expect("the pool is listed");
        assert_eq!(pool.sleeves().len(), POOL_DEFAULT, "at its default size");
    }

    #[test]
    fn the_round_22_templates_keep_the_pool_and_add_a_core_idle_money_or_levered_funds() {
        let specs = allocator_specs();
        let t = allocator_templates();
        let names: Vec<&str> = t.iter().map(|b| b.name.as_str()).collect();
        // Round 23 appended two templates after these five.
        let n = names.len() - 2;
        let lev = levered_survivors();
        assert_eq!(
            names[n - 5..n],
            [
                "Survivor pool (top 30, equal weight)".to_string(),
                "Survivor pool with SPY core (40/60)".into(),
                "Survivor pool, idle cash in SPY trend (top 30)".into(),
                "Levered survivor pool (braked)".into(),
                "Survivor pool with covered-call core (40/60)".into(),
            ]
        );
        let surv = screen_survivors();
        for (spec, b) in specs[n - 4..n].iter().zip(&t[n - 4..n]) {
            assert!(
                spec.description.chars().count() <= 500 && b.description == spec.description,
                "{}: description cut",
                b.name
            );
            assert!(b.description.contains("SYNTHETIC") && b.description.contains("No puts"));
            assert!(b.is_allocator() && !b.uses_puts(), "{}", b.name);
            let mut v = b.clone();
            v.validate().unwrap();
            let total: f64 = spec.risk_on.iter().map(|x| x.weight).sum();
            assert!(total <= 1.0 + 1e-9 && total > 0.99, "{}: {total}", b.name);
            assert!(spec.risk_off.is_empty() && spec.sma == 0 && spec.vix_max == 0.0);
        }
        // The cores: 40% SPY (shares, or shares writing 0.2-delta calls) and 2% in each of
        // the top 30 survivors, fixed shares traded back monthly.
        for (i, (strategy, params)) in [
            ("buy_hold", vec![]),
            ("covered_call", vec![("delta".to_string(), CORE_CALL_DELTA)]),
        ]
        .into_iter()
        .enumerate()
        {
            let spec = &specs[n - 4 + 3 * i];
            let core = &spec.risk_on[0];
            assert_eq!(
                (core.strategy.as_str(), core.symbols.clone(), core.weight),
                (strategy, vec!["SPY".to_string()], CORE_SHARE)
            );
            assert_eq!(core.params.clone().into_iter().collect::<Vec<_>>(), params);
            let ids: Vec<&str> = spec.risk_on[1..]
                .iter()
                .map(|x| x.strategy.as_str())
                .collect();
            assert_eq!(ids, surv[..POOL_DEFAULT]);
            assert!(spec.risk_on[1..].iter().all(|x| x.weight == 0.02));
            let w = spec.weighting.clone().unwrap();
            assert_eq!((w.mode, w.rebalance), (WeightMode::Fixed, Cadence::Monthly));
            assert_eq!(t[n - 4 + 3 * i].sleeves().len(), POOL_DEFAULT + 1);
        }
        // Idle money: the pool as it is, its idle money in SPY's 10-month trend.
        let idle = &specs[n - 3];
        let base = survivor_pool(POOL_DEFAULT).unwrap();
        assert_eq!(idle.risk_on, base.risk_on);
        assert_eq!(idle.weighting, base.weighting);
        assert_eq!(idle.idle, Some(idle_trend()));
        assert_eq!(
            t[n - 3].sleeves().last().map(SleeveSpec::label),
            Some(idle_trend().label())
        );
        // Levered funds only, every one of the screen's, equal money, braked at 25%.
        let levered = &specs[n - 2];
        assert!(lev.len() >= LEVERED_MIN && lev.iter().all(|id| surv.contains(id)));
        for id in &lev {
            let g = bm_backtest::generated_spec(id).unwrap();
            assert!(g.vehicle.leverage() >= 2, "{id}");
        }
        let ids: Vec<&str> = levered
            .risk_on
            .iter()
            .map(|x| x.strategy.as_str())
            .collect();
        assert_eq!(ids, lev);
        let g = levered.guard.clone().unwrap();
        assert_eq!(
            (
                g.max_drawdown,
                g.recover,
                g.cooldown_days,
                g.fallback.as_str()
            ),
            (0.25, 0.10, 63, "")
        );
    }

    #[test]
    fn the_round_23_templates_concentrate_the_pool_or_time_spy_by_its_breadth() {
        let specs = allocator_specs();
        let t = allocator_templates();
        assert_eq!(t.len(), 26);
        let n = t.len();
        let names: Vec<&str> = t[n - 2..].iter().map(|b| b.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Survivor pool, concentrated (top 30, cap 2x)",
                "Survivor breadth-timed SPY (top 30)"
            ]
        );
        let surv = screen_survivors();
        for (spec, b) in specs[n - 2..].iter().zip(&t[n - 2..]) {
            assert!(spec.description.chars().count() <= 500 && b.description == spec.description);
            assert!(b.description.contains("SYNTHETIC") && b.description.contains("No puts"));
            assert!(
                b.is_allocator() && b.is_dynamic() && !b.uses_puts(),
                "{}",
                b.name
            );
            let mut v = b.clone();
            v.validate().unwrap();
            assert!(spec.risk_off.is_empty() && spec.sma == 0 && spec.vix_max == 0.0);
            assert!(spec.idle.is_none());
        }
        // Concentrated: the pool as it is, with a 2x cap.
        let conc = &specs[n - 2];
        let base = survivor_pool(POOL_DEFAULT).unwrap();
        assert_eq!(conc.risk_on, base.risk_on);
        assert_eq!(conc.weighting, base.weighting);
        assert_eq!(conc.members, Some(Members::Concentrate { cap: 2.0 }));
        assert_eq!(t[n - 2].sleeves().len(), POOL_DEFAULT);
        // Breadth: SPY shares only, the top 30 survivors as signals with no money.
        let br = &specs[n - 1];
        assert_eq!(
            br.risk_on,
            [SleeveSpec::new("buy_hold", &["SPY"], &[], 1.0)]
        );
        assert!(br.weighting.is_none());
        let Some(Members::Breadth {
            signals,
            full_at,
            half_at,
            band,
        }) = &br.members
        else {
            panic!("breadth rule");
        };
        assert_eq!((*full_at, *half_at, *band), (0.6, 0.3, 0.1));
        let ids: Vec<&str> = signals.iter().map(|x| x.strategy.as_str()).collect();
        assert_eq!(ids, surv[..POOL_DEFAULT]);
        assert!(signals.iter().all(|x| x.weight == 0.0));
        let b = &t[n - 1];
        assert_eq!(b.sleeves().len(), POOL_DEFAULT + 1);
        assert!(crate::render(b).contains("held in full while 60% or more of 30 strategies"));
    }

    #[test]
    fn only_generated_rules_may_exceed_the_strategy_cap() {
        let gens: Vec<SleeveSpec> = (1..=MAX_POOL_SLEEVES + 1)
            .map(|k| SleeveSpec::new(&format!("gen_{k:04}"), &[], &[], 0.01))
            .collect();
        assert_eq!(max_sleeves(&gens), MAX_POOL_SLEEVES);
        // Round 22: a pool may hold up to two catalog strategies (a core, an idle-money rule)
        // and keep the pool cap; three or more, or none generated, keep the old cap.
        let mut mixed = gens[..MAX_SLEEVES].to_vec();
        mixed.push(SleeveSpec::new("golden_cross", &[], &[], 0.01));
        assert_eq!(max_sleeves(&mixed), MAX_POOL_SLEEVES);
        mixed.push(SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.01));
        assert_eq!(max_sleeves(&mixed), MAX_POOL_SLEEVES);
        mixed.push(SleeveSpec::new("buy_hold", &["SPY"], &[], 0.01));
        assert_eq!(max_sleeves(&mixed), MAX_SLEEVES);
        let catalog: Vec<SleeveSpec> = mixed[MAX_SLEEVES..].to_vec();
        assert_eq!(max_sleeves(&catalog), MAX_SLEEVES);
        assert_eq!(max_sleeves(&[]), MAX_SLEEVES);
        let build = |on: &[SleeveSpec]| {
            RegimeSpec {
                name: "cap".into(),
                regime: "SPY".into(),
                risk_on: on.to_vec(),
                ..Default::default()
            }
            .blend()
        };
        assert!(build(&gens[..MAX_POOL_SLEEVES]).is_ok());
        assert!(build(&gens).unwrap_err().contains("at most"));
        assert!(build(&mixed).unwrap_err().contains("at most"));
        assert!(
            build(&mixed[..MAX_SLEEVES + 2]).is_ok(),
            "12 generated, 2 catalog"
        );
        assert!(
            build(&mixed[3..]).is_ok(),
            "12 strategies with three catalog ones"
        );
        let mut big = gens[..MAX_POOL_SLEEVES - 1].to_vec();
        big.push(SleeveSpec::new("buy_hold", &["SPY"], &[], 0.01));
        assert!(build(&big).is_ok(), "49 generated and a core");
        big.push(SleeveSpec::new("buy_hold", &["QQQ"], &[], 0.01));
        assert!(build(&big).unwrap_err().contains("at most"), "51 in all");
    }
}
