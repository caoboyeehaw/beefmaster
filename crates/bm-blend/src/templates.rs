//! The app's allocator templates: aggressive allocating blends to start from (no puts), each a
//! regime switch on SPY. One source for the app's Blend tab (`bm-app` `blend_templates`) and
//! the lab's crash test (`bm-lab stress`), so the two cannot drift.

use crate::alloc::{RegimeFilter, RegimeSpec, ThreeState};
use crate::{Blend, Cadence, Caps, Guard, SleeveSpec, WeightMode, Weighting};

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
    ]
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
        assert_eq!(
            t.last().map(|b| b.sleeves().len()),
            Some(POOL_DEFAULT),
            "the pool is listed last at its default size"
        );
    }

    #[test]
    fn only_generated_rules_may_exceed_the_strategy_cap() {
        let gens: Vec<SleeveSpec> = (1..=MAX_POOL_SLEEVES + 1)
            .map(|k| SleeveSpec::new(&format!("gen_{k:04}"), &[], &[], 0.01))
            .collect();
        assert_eq!(max_sleeves(&gens), MAX_POOL_SLEEVES);
        let mut mixed = gens[..MAX_SLEEVES].to_vec();
        mixed.push(SleeveSpec::new("golden_cross", &[], &[], 0.01));
        assert_eq!(max_sleeves(&mixed), MAX_SLEEVES);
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
            build(&mixed[1..]).is_ok(),
            "12 strategies with a catalog one"
        );
    }
}
