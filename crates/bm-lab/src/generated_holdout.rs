//! `bm-lab generate --holdout`: are the 50 survivors of `bm-lab generate` and their blends
//! genuinely good, or the lucky best of 5,243 tries? An honest holdout on **SYNTHETIC** prices
//! (generated, not market data).
//!
//! # The holdout rule
//!
//! **Nothing may select on these paths.** The seven market shapes of [`shapes`] and the seeds
//! from [`HOLDOUT_SEED`] were written down from first principles (stylised market histories:
//! a sideways decade, 1970s stagflation, a 1929/2000 melt-up and collapse, a whipsaw bull, a
//! slow-bleed bear, a Japan-style decline, a trend that flips every year) before the first run,
//! without looking at any survivor's result on them, and every constant below was fixed before
//! that run. No earlier step touched them: the screen used the six `stress` shapes (seed 1 up)
//! and the six `stress_unseen` shapes (seed 1001 up); `--robust`, `--walk-forward` and
//! `--costs` used chained paths from seeds 5001, 7001 and 9001. No rule, blend, template or
//! setting may ever be picked, tuned or dropped by its numbers here; once a later round does
//! that, this test stops being a holdout and a new one is needed.
//!
//! Each holdout path is one shape on one seed. The seed also jitters the shape: every phase's
//! length and its factor moves (log) are scaled by factors in `[0.8, 1.2)`, so the seeds of one
//! shape are variants of it, not the same path with new noise.
//!
//! # What runs
//!
//! Buy-and-hold SPY and QQQ, the 50 survivors, the 7 survivor blends, the 19 allocator
//! templates, the 5 consensus catalog rules, and a fair control: [`RANDOM_N`] rules drawn at
//! random (fixed seed [`RANDOM_SEED`]) from all generated rules, and every generated rule. The
//! survivors, the random 50 and all rules also run as equal-weight portfolios (equal money,
//! traded back every [`REBALANCE`] bars, no cost beyond the rules' own). Every row is scored
//! over its whole trading window on each path (`generated_robust::chain_stats`).
//!
//! # Tests
//!
//! * Paired path bootstrap: on each path, the survivors' mean Sharpe minus the random 50's;
//!   paths resampled within each shape [`BOOT`] times (seed [`BOOT_SEED`]).
//! * Random-subset test: the survivors' mean holdout Sharpe (median over paths, per rule)
//!   against [`BOOT`] random 50-rule subsets of all rules.
//! * Spearman rank correlation of the screen's out-of-sample Sharpe with the holdout Sharpe.
//!
//! # Round 20: a balanced holdout and the pool size
//!
//! Six of the seven round-19 shapes are flat or falling, and every phase drifts at a constant
//! rate. Round 20 adds the five rising or mixed shapes of [`new_shapes`] (a 1990s-style long
//! bull with a sharp 20% correction, a low-vol grind up, a 2009-2021-style recovery bull with V
//! dips, a rising-rates bull, a rotation-led market where small caps and value lead and QQQ
//! lags), fixed from first principles before their first run, on the fresh seeds from
//! [`NEW_SEED`]. Their paths also get randomness inside each phase ([`roughen`]: the phase cut
//! into 1-4 month stretches whose drift wanders around the phase mean and whose vol switches
//! between a calm and a stormy regime, the phase's total move kept). The noise would change the
//! round-19 paths, so the seven round-19 shapes run exactly as before (seeds 13001 up, no noise)
//! and "all shapes" is those 84 paths plus the 60 new ones. As a check of the noise alone, the
//! seven round-19 shapes also run with it on the fresh seeds (`*_noisy`), reported apart and
//! left out of "all shapes". Every shape is in a group fixed by design ([`shape_group`]:
//! rising, flat or falling) so the results can be read by group.
//!
//! The pool-size study (`holdout_pools`) scores equal-weight pools of the top k survivors by
//! screen score, family-balanced pools, and k rules drawn at random from all rules or from the
//! survivors, for k in `holdout_pools::POOL_KS`.
//!
//! Writes `holdout.csv` and `holdout.md` next to `survivors.csv`, and the two charts (drawn by
//! `holdout_charts`).

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use bm_backtest::stats::rf_series;

use crate::cli::write;
use crate::generated::{cut, f4, md_label};
use crate::generated_blends::{equity_weighted, read_survivors, Item, RowDef, Survivor};
use crate::generated_robust::{
    chain_rows, chain_stats, decor_from_blends, quantile, ChainStats, CHAIN_SEED, CHAIN_SEEDS,
};
use crate::generated_wf::{rules, survivor_columns, WfRule, CONSENSUS, WF_SEED, WF_SEEDS};
use crate::holdout_capture::{capture, spy_curve, Capture};
use crate::holdout_pools::Pool;
use crate::research_report::Table;
use crate::stress::{generate, pct, ph, Phase, Scenario, World, BLOWUP_DD, LEAD, WARMUP};

// ------------------------------------------------------------------ settings (fixed first)

/// First holdout seed: 13001 and up, a range no earlier step used (stress 1 up, unseen 1001 up,
/// robust 5001 up, walk-forward 7001 up, costs 9001 up).
pub const HOLDOUT_SEED: u64 = 13001;
/// Seeds per shape.
pub const HOLDOUT_SEEDS: u64 = 12;
/// Rules in the random control.
pub const RANDOM_N: usize = 50;
/// Seed of the random control's draw.
pub const RANDOM_SEED: u64 = 0x4F1D_2026_0019_0050;
/// Bootstrap and random-subset draws.
pub const BOOT: usize = 10_000;
pub const BOOT_SEED: u64 = 0x4F1D_2026_0019_B007;
/// Bars between trades back to equal weight in the equal-weight rows (about a month).
pub const REBALANCE: usize = 21;
/// Each phase's length and factor moves are scaled by `LO + SPAN * u`, `u` uniform in [0, 1).
const JITTER_LO: f64 = 0.8;
const JITTER_SPAN: f64 = 0.4;
/// The equal-weight rows.
pub const EW_IDS: [&str; 3] = ["ew-survivors", "ew-random-50", "ew-all-rules"];

// The seed range must stay clear of every earlier run.
const _: () = assert!(HOLDOUT_SEED > CHAIN_SEED + CHAIN_SEEDS);
const _: () = assert!(HOLDOUT_SEED > WF_SEED + WF_SEEDS);
const _: () = assert!(HOLDOUT_SEED > crate::generated_costs::COST_SEED + 1000);

/// First seed of the round-20 paths (the new shapes and the noise check): 17001 and up, clear
/// of every earlier range (stress 1 up, unseen 1001 up, robust 5001 up, walk-forward 7001 up,
/// costs 9001 up, the round-19 holdout 13001 up).
pub const NEW_SEED: u64 = 17001;
/// `--holdout-seed` moves both ranges together: the new paths start this far above it.
pub const NEW_OFFSET: u64 = NEW_SEED - HOLDOUT_SEED;
const _: () = assert!(NEW_SEED > HOLDOUT_SEED + 1000);
const _: () = assert!(NEW_SEED > HOLDOUT_SEED + HOLDOUT_SEEDS);
const _: () = assert!(NEW_SEED > CHAIN_SEED + CHAIN_SEEDS);
const _: () = assert!(NEW_SEED > WF_SEED + WF_SEEDS);
const _: () = assert!(NEW_SEED > crate::generated_costs::COST_SEED + 1000);
const _: () = assert!(
    NEW_SEED > crate::stress_unseen::UNSEEN_SEED + crate::stress_unseen::UNSEEN_SEEDS + 1000
);

/// The three path sets: the round-19 shapes as round 19 ran them, the new shapes, and the
/// round-19 shapes with the in-phase noise (the noise check, reported apart).
pub const SET_R19: &str = "r19";
pub const SET_NEW: &str = "new";
pub const SET_NOISE: &str = "r19_noise";
/// Suffix of a noise-check shape's id.
pub const NOISY: &str = "_noisy";
/// Shape groups, fixed by design before the first run.
pub const GROUPS: [&str; 3] = ["rising", "flat", "falling"];

// The in-phase noise of `roughen`, fixed before the first run.
/// Stretch lengths, bars (about one to four months).
const CHUNK_MIN: usize = 21;
const CHUNK_MAX: usize = 84;
/// A stretch's drift moves `DRIFT_SD` x the phase vol (annualised) per unit of an AR(1)
/// with lag correlation `DRIFT_RHO` from stretch to stretch.
const DRIFT_SD: f64 = 1.0;
const DRIFT_RHO: f64 = 0.6;
/// Vol regimes: calm and stormy multipliers (before the phase's vol is restored), the chances
/// to switch per stretch, and the drift shift of a stormy stretch (in AR units: falls come
/// with high vol).
const CALM: f64 = 0.8;
const STORM: f64 = 1.7;
const TO_STORM: f64 = 0.2;
const TO_CALM: f64 = 0.4;
const STORM_DRIFT: f64 = -1.0;

// ------------------------------------------------------------------ shapes

/// The seven holdout shapes, before the per-seed jitter. Each follows `stress`'s calm warm-up.
/// Written from first principles before the first run; see the module docs.
pub fn shapes() -> Vec<Scenario> {
    // A sideways decade: slow fades and sharp rallies that undo them (+18% / -15.3%).
    let mut sideways = Vec::new();
    for _ in 0..5 {
        sideways.push(ph(
            "fade",
            400,
            1.0 / 1.18 - 1.0,
            -0.03,
            0.0,
            2.8,
            1.8,
            4.5,
            0.17,
            0.10,
        ));
        sideways.push(ph(
            "rally", 100, 0.18, 0.04, 0.02, 3.1, 2.1, 3.4, 0.20, 0.11,
        ));
    }
    // A high-vol bull: +28% legs at 24% vol, each followed by a -14% drop and a flat chop.
    let mut whipsaw = Vec::new();
    for _ in 0..7 {
        whipsaw.push(ph("rise", 140, 0.28, 0.06, 0.03, 3.1, 2.1, 3.3, 0.24, 0.14));
        whipsaw.push(ph(
            "drop", 30, -0.14, -0.06, -0.04, 2.9, 2.0, 4.3, 0.45, 0.25,
        ));
        whipsaw.push(ph("chop", 40, 0.0, 0.0, 0.0, 3.0, 2.0, 3.8, 0.30, 0.18));
    }
    // A slow bleed: -15% legs at modest vol, weak relief rallies, spreads widening.
    let mut bleed = Vec::new();
    for k in 0..5 {
        let k = k as f64;
        bleed.push(ph(
            "bleed",
            200,
            -0.15,
            -0.03,
            -0.03,
            3.5 - 0.3 * (k + 1.0),
            (2.5 - 0.4 * (k + 1.0)).max(0.3),
            3.5 + 0.7 * (k + 1.0),
            0.18,
            0.10,
        ));
        bleed.push(ph(
            "relief",
            60,
            0.06,
            0.02,
            0.01,
            3.6 - 0.3 * (k + 1.0),
            (2.6 - 0.4 * (k + 1.0)).max(0.3),
            3.2 + 0.7 * (k + 1.0),
            0.16,
            0.09,
        ));
    }
    bleed.push(ph("base", 200, 0.03, 0.0, 0.0, 2.0, 0.5, 6.5, 0.15, 0.09));
    // Japan-style: the bubble bursts, then bear rallies and new lows for a decade at zero rates.
    let mut japan = vec![ph(
        "bubble_bursts",
        250,
        -0.40,
        -0.15,
        -0.05,
        4.0,
        2.5,
        4.5,
        0.28,
        0.16,
    )];
    for k in 0..4 {
        let k = k as f64;
        japan.push(ph(
            "bear_rally",
            150,
            0.25,
            0.05,
            0.02,
            3.6 - 0.6 * k,
            if k == 0.0 { 0.5 } else { 0.05 },
            3.8,
            0.22,
            0.14,
        ));
        japan.push(ph(
            "decline",
            350,
            -0.28,
            -0.06,
            -0.05,
            3.3 - 0.6 * k,
            0.05,
            5.0,
            0.22,
            0.14,
        ));
    }
    japan.push(ph(
        "final_leg",
        300,
        -0.20,
        -0.05,
        -0.05,
        1.0,
        0.05,
        5.5,
        0.20,
        0.12,
    ));
    // A trend that flips every year: +25% up years, -20% down years, ending flat.
    let mut flip = Vec::new();
    for _ in 0..4 {
        flip.push(ph(
            "up_year", 252, 0.25, 0.06, 0.05, 3.3, 2.3, 3.3, 0.16, 0.10,
        ));
        flip.push(ph(
            "down_year",
            252,
            -0.20,
            -0.06,
            -0.05,
            2.7,
            1.7,
            5.5,
            0.22,
            0.13,
        ));
    }
    vec![
        Scenario {
            id: "sideways_decade",
            title: "Sideways decade with sharp rallies",
            about: "Ten years, five cycles of a 400-bar fade (market -15%, 17% vol, spread to 4.5%) and a 100-bar rally (+18%, 20% vol) that undoes it: the market ends where it started.",
            levels: (3.0, 2.0, 3.5),
            phases: sideways,
            crash: None,
        },
        Scenario {
            id: "stagflation_grind",
            title: "1970s-style stagflation grind",
            about: "Eight years of rising inflation: the 10-year yield 4% to 9%, bills 3% to 9.5%, commodities about +80% net, stocks -5%, -35%, +30%, +5%, -15% in five legs (about -28% nominal), tech lagging; long bonds lose.",
            levels: (4.0, 3.0, 3.5),
            phases: vec![
                ph("inflation_builds", 500, -0.05, -0.05, 0.40, 6.0, 5.0, 4.0, 0.17, 0.10),
                ph("bear", 400, -0.35, -0.10, 0.30, 7.5, 7.0, 7.0, 0.24, 0.12),
                ph("relief", 300, 0.30, 0.05, -0.10, 6.5, 5.0, 4.5, 0.18, 0.10),
                ph("second_wave", 600, 0.05, -0.05, 0.50, 8.5, 8.0, 5.0, 0.17, 0.10),
                ph("tightening", 250, -0.15, -0.08, -0.20, 9.0, 9.5, 6.5, 0.22, 0.12),
            ],
            crash: None,
        },
        Scenario {
            id: "meltup_collapse",
            title: "Melt-up, then a 1929/2000-style collapse",
            about: "A bull, a 500-bar melt-up (market +80%, tech +60%, spread to 2.5%), a -22% crack, a +25% sucker rally, a 500-bar collapse (market -65%, tech -50%, bills to 1%, spread to 10%), a dead-cat bounce, a final -25% leg and a slow base: SPY about -70% peak to trough.",
            levels: (4.5, 4.0, 3.0),
            phases: vec![
                ph("bull", 400, 0.20, 0.08, 0.03, 4.7, 4.2, 3.0, 0.13, 0.09),
                ph("melt_up", 500, 0.80, 0.60, 0.05, 5.2, 5.0, 2.5, 0.18, 0.20),
                ph("first_crack", 60, -0.22, -0.15, -0.05, 4.8, 4.5, 4.0, 0.45, 0.35),
                ph("sucker_rally", 120, 0.25, 0.15, 0.02, 4.6, 4.0, 3.5, 0.25, 0.25),
                ph("collapse", 500, -0.65, -0.50, -0.40, 3.0, 1.0, 10.0, 0.38, 0.30),
                ph("dead_cat", 80, 0.20, 0.10, 0.05, 3.2, 0.8, 8.0, 0.35, 0.25),
                ph("final_low", 200, -0.25, -0.15, -0.10, 2.8, 0.3, 11.0, 0.30, 0.22),
                ph("base", 400, 0.15, 0.05, 0.10, 3.0, 0.3, 6.0, 0.20, 0.14),
            ],
            crash: Some("SPY"),
        },
        Scenario {
            id: "whipsaw_bull",
            title: "Whipsaw high-vol bull",
            about: "About six years, seven cycles of a 140-bar +28% rise at 24% vol, a 30-bar -14% drop at 45% vol and a 40-bar flat chop at 30% vol: about +95% in all, with a sharp shakeout every ten months.",
            levels: (3.0, 2.0, 3.5),
            phases: whipsaw,
            crash: None,
        },
        Scenario {
            id: "slow_bleed_bear",
            title: "Slow-bleed bear",
            about: "Six years, five 200-bar -15% legs at 18% vol with 60-bar +6% relief rallies, then a flat base: the market about -40%, spread 3.5% to 7%, the 10-year yield 3.5% to 2%, bills to 0.5%. No panic for a crash guard to see.",
            levels: (3.5, 2.5, 3.5),
            phases: bleed,
            crash: None,
        },
        Scenario {
            id: "japan_decline",
            title: "Japan-style long decline",
            about: "About ten years: the bubble bursts (-40%), then four cycles of a 150-bar +25% bear rally and a 350-bar -28% decline, then a final -20% leg (about -68% in all); bills at zero, the 10-year yield 5% to 1%, bonds rally.",
            levels: (5.0, 4.0, 3.0),
            phases: japan,
            crash: None,
        },
        Scenario {
            id: "trend_flip_yearly",
            title: "Trend that flips every year",
            about: "Eight years alternating a +25% up year (16% vol) and a -20% down year (22% vol, spread to 5.5%): each year a clean trend, the market ends flat; a one-year lookback is always a year late.",
            levels: (3.0, 2.0, 3.5),
            phases: flip,
            crash: None,
        },
    ]
}

/// The five round-20 shapes (rising or mixed), before the per-seed jitter and the in-phase
/// noise. Each follows `stress`'s calm warm-up. Written from first principles before their
/// first run; see the module docs.
pub fn new_shapes() -> Vec<Scenario> {
    // A low-vol grind: +15% legs at 9% vol, each with a shallow -6% dip, rates drifting up.
    let mut grind = Vec::new();
    for k in 0..5 {
        let k = k as f64 + 1.0;
        grind.push(ph(
            "grind",
            260,
            0.15,
            0.03,
            0.02,
            2.5 + 0.1 * k,
            1.0 + 0.15 * k,
            3.2,
            0.09,
            0.07,
        ));
        grind.push(ph(
            "dip",
            25,
            -0.06,
            -0.03,
            -0.02,
            2.4 + 0.1 * k,
            1.0 + 0.15 * k,
            3.8,
            0.16,
            0.12,
        ));
    }
    grind.push(ph(
        "last_leg", 150, 0.10, 0.04, 0.02, 3.0, 1.75, 3.0, 0.09, 0.08,
    ));
    vec![
        Scenario {
            id: "nineties_bull",
            title: "1990s-style long bull with a sharp correction",
            about: "About 7.4 years: an early bull (+30%), a flat rate-scare year (the 10-year yield 6.5% to 7.8%, bonds lose), a long steady bull (+75% at 12% vol), a sharp 45-bar -20% correction (32% vol, spread to 5%), a V recovery (+25%) and a tech-led late bull (+30%, tech +40%): the market about +195%.",
            levels: (7.0, 5.0, 3.5),
            phases: vec![
                ph("early_bull", 500, 0.30, 0.05, 0.0, 6.5, 3.5, 3.5, 0.13, 0.09),
                ph("rate_scare", 250, 0.0, -0.03, 0.05, 7.8, 5.5, 3.8, 0.11, 0.08),
                ph("steady_bull", 600, 0.75, 0.25, -0.05, 6.3, 5.0, 3.0, 0.12, 0.10),
                ph("sharp_correction", 45, -0.20, -0.10, -0.10, 5.3, 4.8, 5.0, 0.32, 0.22),
                ph("v_recovery", 120, 0.25, 0.15, 0.0, 5.0, 4.5, 4.0, 0.20, 0.16),
                ph("late_bull", 350, 0.30, 0.40, 0.10, 6.0, 5.5, 3.5, 0.17, 0.18),
            ],
            crash: None,
        },
        Scenario {
            id: "low_vol_grind",
            title: "Low-vol grind up",
            about: "About 6.3 years: five 260-bar +15% legs at 9% vol, each followed by a 25-bar -6% dip at 16% vol, then a last +10% leg; the 10-year yield 2.5% to 3%, bills 1% to 1.75%: the market about +60%, its designed dips no deeper than about 6% (the noise and daily moves can deepen them).",
            levels: (2.5, 1.0, 3.5),
            phases: grind,
            crash: None,
        },
        Scenario {
            id: "recovery_bull",
            title: "2009-2021-style recovery bull with V dips",
            about: "About 8.1 years after a crash: a relief rally (+55% at 24% vol, spread 8% to 5%), three V dips of -17% to -19% each recovered within months, a QE bull (+45% at 12% vol), a 25-bar -33% crash at 75% vol and a stimulus bull (+75%); bills near zero, tech leading: the market about +235%.",
            levels: (3.0, 0.3, 8.0),
            phases: vec![
                ph("relief_rally", 250, 0.55, 0.10, 0.25, 3.5, 0.15, 5.0, 0.24, 0.16),
                ph("v_dip_1", 50, -0.17, -0.05, -0.10, 2.8, 0.1, 6.0, 0.30, 0.20),
                ph("recovery_1", 120, 0.20, 0.05, 0.05, 3.2, 0.1, 5.0, 0.18, 0.14),
                ph("grind_1", 350, 0.25, 0.08, -0.05, 2.0, 0.1, 4.5, 0.15, 0.12),
                ph("v_dip_2", 40, -0.18, -0.05, -0.08, 1.8, 0.1, 6.0, 0.28, 0.20),
                ph("recovery_2", 100, 0.18, 0.06, 0.03, 2.1, 0.1, 5.0, 0.18, 0.15),
                ph("qe_bull", 500, 0.45, 0.25, -0.10, 2.5, 1.0, 3.5, 0.12, 0.12),
                ph("v_dip_3", 60, -0.19, -0.08, -0.10, 2.8, 2.0, 4.8, 0.24, 0.22),
                ph("recovery_3", 250, 0.30, 0.20, 0.05, 1.8, 1.5, 3.8, 0.15, 0.15),
                ph("crash_v", 25, -0.33, -0.15, -0.30, 0.7, 0.1, 8.0, 0.75, 0.40),
                ph("stimulus_bull", 300, 0.75, 0.30, 0.40, 1.5, 0.05, 3.2, 0.22, 0.20),
            ],
            crash: None,
        },
        Scenario {
            id: "rising_rates_bull",
            title: "Bull market with rising rates",
            about: "About 5.4 years of hikes: the 10-year yield 3% to 6.2%, bills 1% to 5.8%; stocks rise in three legs (+18%, +22%, +25%) broken by two rate jumps (-10%, -12% at 22-24% vol) and end on a flat plateau (about +48% in all); rate-sensitive tech lags, commodities rise, long bonds lose.",
            levels: (3.0, 1.0, 4.0),
            phases: vec![
                ph("early_hikes", 300, 0.18, 0.02, 0.10, 3.8, 2.0, 3.6, 0.13, 0.10),
                ph("rate_jump", 60, -0.10, -0.08, 0.0, 4.6, 2.5, 4.3, 0.22, 0.18),
                ph("bull_2", 350, 0.22, -0.03, 0.12, 5.0, 3.8, 3.4, 0.13, 0.11),
                ph("rate_jump_2", 50, -0.12, -0.10, -0.03, 5.8, 4.3, 4.5, 0.24, 0.20),
                ph("bull_3", 400, 0.25, -0.02, 0.10, 6.0, 5.5, 3.5, 0.14, 0.12),
                ph("plateau", 200, 0.04, -0.03, 0.05, 6.2, 5.8, 3.8, 0.13, 0.11),
            ],
            crash: None,
        },
        Scenario {
            id: "rotation_led",
            title: "Rotation: small caps and value lead, QQQ lags",
            about: "About 5.8 years after a tech peak: a tech unwind (market -12%, tech -25%, spread to 7%), then a value rally, a small-cap run and broad value gains (market +30%, +25%, +22% with one -10% wobble) while the tech factor keeps falling (about -41% in all) and the spread narrows 7% to 3%: the market about +57%, QQQ only about +14%, credit-sensitive small caps, financials and REITs lead.",
            levels: (4.5, 3.0, 6.0),
            phases: vec![
                ph("tech_unwind", 250, -0.12, -0.25, 0.05, 4.0, 1.5, 7.0, 0.22, 0.25),
                ph("value_rally", 350, 0.30, -0.10, 0.20, 4.2, 1.2, 4.5, 0.17, 0.18),
                ph("small_cap_run", 400, 0.25, -0.08, 0.25, 4.5, 2.5, 3.5, 0.13, 0.14),
                ph("rotation_wobble", 60, -0.10, 0.05, -0.05, 4.2, 2.8, 4.2, 0.20, 0.16),
                ph("broad_value", 400, 0.22, -0.10, 0.20, 4.8, 4.5, 3.0, 0.11, 0.12),
            ],
            crash: None,
        },
    ]
}

/// The group of a shape (a noise-check copy takes its base's), fixed by design before the
/// first run: the market factor's net move over the shape.
pub fn shape_group(id: &str) -> &'static str {
    match id.strip_suffix(NOISY).unwrap_or(id) {
        "whipsaw_bull" | "nineties_bull" | "low_vol_grind" | "recovery_bull"
        | "rising_rates_bull" | "rotation_led" => "rising",
        "sideways_decade" | "trend_flip_yearly" => "flat",
        "stagflation_grind" | "meltup_collapse" | "slow_bleed_bear" | "japan_decline" => "falling",
        _ => "other",
    }
}

/// `sc` with randomness inside each phase: every phase is cut into stretches of
/// [`CHUNK_MIN`]-[`CHUNK_MAX`] bars; each stretch's market and tech drift wander around the
/// phase mean (an AR(1) across stretches, [`DRIFT_SD`] x the phase vol a year per unit), its
/// vol switches between a calm and a stormy regime (a two-state Markov chain; stormy
/// stretches drift lower), and the stretches of a phase sum to its total moves, keep its
/// average variance, and move yields and the spread in a straight line to its end levels.
/// A phase shorter than two stretches stays whole. Deterministic per (shape, seed).
pub fn roughen(sc: &Scenario, seed: u64) -> Scenario {
    let mut rng = Rng::new(seed ^ fnv(sc.id).rotate_left(41) ^ 0x4F1D_0000_2050_0020);
    let (mut tnx, mut irx, mut spread) = sc.levels;
    let (mut dm, mut dt, mut storm) = (0.0f64, 0.0f64, false);
    let keep = (1.0 - DRIFT_RHO * DRIFT_RHO).sqrt();
    let mut phases = Vec::new();
    for p in &sc.phases {
        let mut lens = Vec::new();
        let mut left = p.days;
        while left > 0 {
            let n = CHUNK_MIN + rng.below(CHUNK_MAX - CHUNK_MIN + 1);
            let n = if left < n + CHUNK_MIN { left } else { n };
            lens.push(n);
            left -= n;
        }
        let d = p.days as f64;
        let (mut raw, mut em, mut et) = (Vec::new(), Vec::new(), Vec::new());
        for n in &lens {
            storm = if storm {
                rng.uniform() >= TO_CALM
            } else {
                rng.uniform() < TO_STORM
            };
            dm = DRIFT_RHO * dm + keep * rng.normal();
            dt = DRIFT_RHO * dt + keep * rng.normal();
            let shift = if storm { STORM_DRIFT } else { 0.0 };
            raw.push(if storm { STORM } else { CALM });
            let yrs = *n as f64 / 252.0;
            em.push(DRIFT_SD * p.vol * (dm + shift) * yrs);
            et.push(DRIFT_SD * p.tech_vol * (dt + shift) * yrs);
        }
        let norm = (lens
            .iter()
            .zip(&raw)
            .map(|(n, m)| *n as f64 * m * m)
            .sum::<f64>()
            / d)
            .sqrt();
        for e in [&mut em, &mut et] {
            let tot: f64 = e.iter().sum();
            for (x, n) in e.iter_mut().zip(&lens) {
                *x -= tot * *n as f64 / d;
            }
        }
        let lg = |x: f64| (1.0 + x).ln();
        let (lm, lt, lc) = (lg(p.market), lg(p.tech), lg(p.commod));
        let mut cum = 0usize;
        for (c, n) in lens.iter().enumerate() {
            cum += n;
            let (f, g) = (*n as f64 / d, cum as f64 / d);
            let m = raw[c] / norm;
            phases.push(Phase {
                days: *n,
                market: (lm * f + em[c]).exp() - 1.0,
                tech: (lt * f + et[c]).exp() - 1.0,
                commod: (lc * f).exp() - 1.0,
                tnx: tnx + (p.tnx - tnx) * g,
                irx: irx + (p.irx - irx) * g,
                spread: spread + (p.spread - spread) * g,
                vol: p.vol * m,
                tech_vol: p.tech_vol * m,
                ..*p
            });
        }
        (tnx, irx, spread) = (p.tnx, p.irx, p.spread);
    }
    Scenario {
        id: sc.id,
        title: sc.title,
        about: sc.about,
        levels: sc.levels,
        phases,
        crash: sc.crash,
    }
}

/// A noise-check copy of a round-19 shape: the same design under the id `<id>_noisy`.
pub fn noisy(sc: Scenario) -> Scenario {
    Scenario {
        id: Box::leak(format!("{}{NOISY}", sc.id).into_boxed_str()),
        ..sc
    }
}

/// The path of `base` on `seed`: [`variant`], then [`roughen`] when `rough`.
pub fn path_scenario(base: &Scenario, seed: u64, rough: bool) -> Scenario {
    let v = variant(base, seed);
    if rough {
        roughen(&v, seed)
    } else {
        v
    }
}

/// SplitMix64 (its own copy: the others are private).
pub(crate) struct Rng(u64);

impl Rng {
    pub(crate) fn new(seed: u64) -> Rng {
        let mut r = Rng(seed);
        r.next_u64();
        r
    }
    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn uniform(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        ((self.uniform() * n as f64) as usize).min(n.saturating_sub(1))
    }
    fn normal(&mut self) -> f64 {
        let (a, b) = (self.uniform(), self.uniform());
        (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
    }
}

/// FNV-1a of a name (stable across releases).
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The holdout path of `base` on `seed`: every phase's length and factor moves (log) scaled by
/// factors in [0.8, 1.2) drawn from the seed and the shape. Levels and vols are kept.
/// Deterministic per (shape, seed).
pub fn variant(base: &Scenario, seed: u64) -> Scenario {
    let mut rng = Rng::new(seed ^ fnv(base.id).rotate_left(23) ^ 0x4F1D_0000_5EED_0019);
    let scale = |m: f64, j: f64| (1.0 + m).powf(j) - 1.0;
    let phases: Vec<Phase> = base
        .phases
        .iter()
        .map(|p| {
            let l = JITTER_LO + JITTER_SPAN * rng.uniform();
            let j = JITTER_LO + JITTER_SPAN * rng.uniform();
            Phase {
                days: ((p.days as f64 * l).round() as usize).max(5),
                market: scale(p.market, j),
                tech: scale(p.tech, j),
                commod: scale(p.commod, j),
                ..*p
            }
        })
        .collect();
    Scenario {
        id: base.id,
        title: base.title,
        about: base.about,
        levels: base.levels,
        phases,
        crash: base.crash,
    }
}

// ------------------------------------------------------------------ the random control

/// `n` distinct indices below `of`, drawn with `seed` (partial Fisher-Yates), sorted.
pub fn draw(of: usize, n: usize, seed: u64) -> Vec<usize> {
    let mut v: Vec<usize> = (0..of).collect();
    let mut rng = Rng::new(seed);
    let n = n.min(of);
    for i in 0..n {
        let j = i + rng.below(of - i);
        v.swap(i, j);
    }
    let mut out = v[..n].to_vec();
    out.sort_unstable();
    out
}

// ------------------------------------------------------------------ the run

/// One holdout path.
#[derive(Debug, Clone, Copy)]
pub struct PathInfo {
    /// Index into `shapes`.
    pub shape: usize,
    pub seed: u64,
    /// Trading bars (after the warm-up's last `LEAD`).
    pub bars: usize,
}

/// One shape of a run: its design, its first seed, whether its paths get the in-phase noise
/// of [`roughen`], and its set ([`SET_R19`], [`SET_NEW`] or [`SET_NOISE`]).
pub struct ShapeRun {
    pub sc: Scenario,
    pub first: u64,
    pub rough: bool,
    pub set: &'static str,
}

/// The shapes of the main run: the round-19 shapes as round 19 ran them (from `first`, no
/// noise), then the new shapes with the noise (from `first + NEW_OFFSET`).
pub fn main_shapes(first: u64) -> Vec<ShapeRun> {
    let old = shapes().into_iter().map(|sc| ShapeRun {
        sc,
        first,
        rough: false,
        set: SET_R19,
    });
    let new = new_shapes().into_iter().map(|sc| ShapeRun {
        sc,
        first: first + NEW_OFFSET,
        rough: true,
        set: SET_NEW,
    });
    old.chain(new).collect()
}

/// The noise check: the round-19 shapes with the in-phase noise on the fresh seeds.
pub fn noise_shapes(first: u64) -> Vec<ShapeRun> {
    shapes()
        .into_iter()
        .map(|sc| ShapeRun {
            sc: noisy(sc),
            first: first + NEW_OFFSET,
            rough: true,
            set: SET_NOISE,
        })
        .collect()
}

/// Everything the files need.
pub struct Study {
    pub shapes: Vec<Scenario>,
    /// Per shape: first seed, in-phase noise, set.
    pub firsts: Vec<u64>,
    pub rough: Vec<bool>,
    pub sets: Vec<&'static str>,
    pub paths: Vec<PathInfo>,
    /// SPY, QQQ, survivor blends, templates and consensus rules.
    pub rows: Vec<RowDef>,
    /// `[row][path]`.
    pub row_runs: Vec<Vec<Option<ChainStats>>>,
    pub row_errors: Vec<(usize, Option<String>)>,
    pub rules: Vec<WfRule>,
    /// `[rule][path]`.
    pub rule_runs: Vec<Vec<Option<ChainStats>>>,
    pub rule_errors: Vec<(usize, Option<String>)>,
    /// The equal-weight rows of [`EW_IDS`]: `[ew][path]`.
    pub ew: Vec<Vec<Option<ChainStats>>>,
    /// Round 22: each row's time in market and capture vs SPY, `[row][path]`
    /// (`holdout_capture`), and the same for the equal-weight rows of [`EW_IDS`].
    pub row_caps: Vec<Vec<Option<Capture>>>,
    pub ew_caps: Vec<Vec<Option<Capture>>>,
    /// The equal-weight pools of the pool-size study and their runs, `[pool][path]`.
    pub pools: Vec<Pool>,
    pub pool_runs: Vec<Vec<Option<ChainStats>>>,
    /// Indices into `rules`.
    pub surv: Vec<usize>,
    pub rand: Vec<usize>,
    pub survivors: Vec<Survivor>,
    /// Screen out-of-sample Sharpe per rule (`generated.csv` `oos_sharpe`; NaN if missing).
    pub screen: Vec<f64>,
    pub first: u64,
    pub seeds: u64,
    pub secs: f64,
}

impl Study {
    /// Does path `p` belong to the path set `set`: `all`, a set ([`SET_R19`], [`SET_NEW`],
    /// [`SET_NOISE`]), a group of [`GROUPS`], or a shape id?
    pub fn in_set(&self, p: &PathInfo, set: &str) -> bool {
        let sc = &self.shapes[p.shape];
        set == "all" || self.sets[p.shape] == set || shape_group(sc.id) == set || sc.id == set
    }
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

/// Growth since the last trade back to equal weight, from `start`: entry `k` is bar
/// `start + k` over the rebalance bar before it (entry 0 is 1). `None` when the curve has a
/// gap or a non-positive value.
pub fn relative(eq: &[f64], start: usize) -> Option<Vec<f64>> {
    let n = eq.len().checked_sub(start)?;
    let mut out = vec![1.0; n];
    for (k, o) in out.iter_mut().enumerate().skip(1) {
        let b = start + REBALANCE * ((k - 1) / REBALANCE);
        let (x, y) = (eq[start + k], eq[b]);
        if !(x.is_finite() && y.is_finite() && y > 0.0) {
            return None;
        }
        *o = x / y;
    }
    Some(out)
}

/// The equal-weight curve on the world calendar from summed relatives and their count.
pub fn ew_curve(sum: &[f64], count: usize, start: usize, len: usize) -> Vec<f64> {
    let mut eq = vec![f64::NAN; len];
    if count == 0 {
        return eq;
    }
    let mut v = vec![1.0; sum.len()];
    for k in 1..sum.len() {
        let b = REBALANCE * ((k - 1) / REBALANCE);
        v[k] = v[b] * sum[k] / count as f64;
    }
    for (k, x) in v.iter().enumerate() {
        eq[start + k] = *x;
    }
    eq
}

/// A rule as a row.
fn rule_row(r: &WfRule) -> RowDef {
    RowDef {
        id: r.id.clone(),
        name: r.label.clone(),
        kind: "rule",
        item: Item::Rule(r.id.clone()),
        app: true,
        how: r.label.clone(),
    }
}

/// Every row, every rule and every pool on `seeds` seeds of every shape (each from its own
/// first seed).
#[allow(clippy::too_many_arguments)]
pub fn run(
    specs: Vec<ShapeRun>,
    seeds: u64,
    rows: Vec<RowDef>,
    rules: Vec<WfRule>,
    surv: Vec<usize>,
    rand: Vec<usize>,
    pools: Vec<Pool>,
    threads: usize,
) -> Study {
    let rule_defs: Vec<RowDef> = rules.iter().map(rule_row).collect();
    let mut need: BTreeSet<String> = ["SPY", "QQQ", "^IRX"].map(String::from).into();
    for d in rows.iter().chain(&rule_defs) {
        need.extend(d.symbols());
    }
    let need: Vec<String> = need.into_iter().collect();
    let (nr, nu) = (rows.len(), rule_defs.len());
    let mut row_runs = vec![Vec::new(); nr];
    let mut rule_runs = vec![Vec::new(); nu];
    let mut row_errors: Vec<(usize, Option<String>)> = vec![(0, None); nr];
    let mut rule_errors: Vec<(usize, Option<String>)> = vec![(0, None); nu];
    let mut ew = vec![Vec::new(); EW_IDS.len()];
    let mut row_caps = vec![Vec::new(); nr];
    let mut ew_caps = vec![Vec::new(); EW_IDS.len()];
    let mut pool_runs = vec![Vec::new(); pools.len()];
    let mut paths = Vec::new();
    let in_surv: BTreeSet<usize> = surv.iter().copied().collect();
    let in_rand: BTreeSet<usize> = rand.iter().copied().collect();
    let (mut shapes, mut firsts, mut rough, mut sets) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (si, spec) in specs.into_iter().enumerate() {
        let base = &spec.sc;
        for k in 0..seeds {
            let seed = spec.first + k;
            let sc = path_scenario(base, seed, spec.rough);
            let w: World = generate(&sc, seed, &need);
            let rf = rf_series(&w.t, w.bars.get("^IRX").map(Vec::as_slice));
            let index: HashMap<i64, usize> = w.t.iter().enumerate().map(|(i, t)| (*t, i)).collect();
            let spy = spy_curve(&w, &index);
            let res = parallel(nr + nu, threads, |j| {
                let d = if j < nr { &rows[j] } else { &rule_defs[j - nr] };
                equity_weighted(d, &w, &index).map(|(eq, exposure)| {
                    let st = chain_stats(&eq, &rf, &w.t, w.start);
                    let (rel, cap) = if j >= nr {
                        (relative(&eq, w.start), None)
                    } else {
                        (None, Some(capture(&eq, &spy, w.start, exposure)))
                    };
                    (st, rel, cap, exposure)
                })
            });
            let len = w.t.len() - w.start;
            // Per equal-weight row: summed relatives, members, summed time in market.
            let mut sums = vec![(vec![0.0; len], 0usize, 0.0); EW_IDS.len()];
            let mut rels: Vec<Option<Vec<f64>>> = vec![None; nu];
            for (j, r) in res.into_iter().enumerate() {
                let (runs, errs) = if j < nr {
                    (&mut row_runs[j], &mut row_errors[j])
                } else {
                    (&mut rule_runs[j - nr], &mut rule_errors[j - nr])
                };
                match r {
                    Ok((st, rel, cap, exposure)) => {
                        runs.push(Some(st));
                        if j < nr {
                            row_caps[j].push(cap);
                        }
                        if let Some(rel) = rel {
                            let i = j - nr;
                            let sets = [in_surv.contains(&i), in_rand.contains(&i), true];
                            for (e, on) in sets.iter().enumerate() {
                                if *on {
                                    for (a, b) in sums[e].0.iter_mut().zip(&rel) {
                                        *a += b;
                                    }
                                    sums[e].1 += 1;
                                    sums[e].2 += exposure;
                                }
                            }
                            rels[i] = Some(rel);
                        }
                    }
                    Err(e) => {
                        runs.push(None);
                        if j < nr {
                            row_caps[j].push(None);
                        }
                        errs.0 += 1;
                        errs.1.get_or_insert(e);
                    }
                }
            }
            for (e, (s, c, x)) in sums.iter().enumerate() {
                let eq = ew_curve(s, *c, w.start, w.t.len());
                ew[e].push((*c > 0).then(|| chain_stats(&eq, &rf, &w.t, w.start)));
                ew_caps[e].push((*c > 0).then(|| capture(&eq, &spy, w.start, x / *c as f64)));
            }
            let pooled = parallel(pools.len(), threads, |q| {
                let mut sum = vec![0.0; len];
                let mut count = 0;
                for i in &pools[q].members {
                    if let Some(rel) = rels.get(*i).and_then(Option::as_ref) {
                        for (a, b) in sum.iter_mut().zip(rel) {
                            *a += b;
                        }
                        count += 1;
                    }
                }
                (count > 0).then(|| {
                    let eq = ew_curve(&sum, count, w.start, w.t.len());
                    chain_stats(&eq, &rf, &w.t, w.start)
                })
            });
            for (q, r) in pooled.into_iter().enumerate() {
                pool_runs[q].push(r);
            }
            paths.push(PathInfo {
                shape: si,
                seed,
                bars: w.t.len() - w.start,
            });
            eprintln!("generate --holdout: {} seed {seed} done", base.id);
        }
        firsts.push(spec.first);
        rough.push(spec.rough);
        sets.push(spec.set);
        shapes.push(spec.sc);
    }
    Study {
        first: firsts.first().copied().unwrap_or(0),
        shapes,
        firsts,
        rough,
        sets,
        paths,
        rows,
        row_runs,
        row_errors,
        rules,
        rule_runs,
        rule_errors,
        ew,
        row_caps,
        ew_caps,
        pools,
        pool_runs,
        surv,
        rand,
        survivors: Vec::new(),
        screen: Vec::new(),
        seeds,
        secs: 0.0,
    }
}

// ------------------------------------------------------------------ summaries

/// One row over a set of paths.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sum {
    pub paths: usize,
    pub sharpe_median: f64,
    pub sharpe_p10: f64,
    pub sharpe_p90: f64,
    pub cagr_median: f64,
    pub cagr_p10: f64,
    pub worst_dd: f64,
    pub dd_median: f64,
    pub blowups: usize,
}

impl Sum {
    pub fn of<'a>(runs: impl Iterator<Item = &'a ChainStats>) -> Sum {
        let v: Vec<ChainStats> = runs.copied().collect();
        let col = |f: fn(&ChainStats) -> f64| -> Vec<f64> { v.iter().map(f).collect() };
        let (sh, cg, dd) = (col(|s| s.sharpe), col(|s| s.cagr), col(|s| s.max_dd));
        Sum {
            paths: v.len(),
            sharpe_median: quantile(&sh, 0.5),
            sharpe_p10: quantile(&sh, 0.1),
            sharpe_p90: quantile(&sh, 0.9),
            cagr_median: quantile(&cg, 0.5),
            cagr_p10: quantile(&cg, 0.1),
            worst_dd: dd.iter().copied().fold(f64::NAN, f64::max),
            dd_median: quantile(&dd, 0.5),
            blowups: dd.iter().filter(|x| **x >= BLOWUP_DD).count(),
        }
    }
}

/// The runs of `runs` on the paths `keep` accepts.
pub(crate) fn sum_on(
    runs: &[Option<ChainStats>],
    paths: &[PathInfo],
    keep: impl Fn(&PathInfo) -> bool,
) -> Sum {
    Sum::of(
        runs.iter()
            .zip(paths)
            .filter(|(_, p)| keep(p))
            .filter_map(|(r, _)| r.as_ref()),
    )
}

/// Ranks (1-based, ties averaged).
fn ranks(v: &[f64]) -> Vec<f64> {
    let mut idx: Vec<usize> = (0..v.len()).collect();
    idx.sort_by(|a, b| v[*a].total_cmp(&v[*b]));
    let mut r = vec![0.0; v.len()];
    let mut i = 0;
    while i < idx.len() {
        let mut j = i;
        while j + 1 < idx.len() && v[idx[j + 1]] == v[idx[i]] {
            j += 1;
        }
        let avg = (i + j) as f64 / 2.0 + 1.0;
        for k in i..=j {
            r[idx[k]] = avg;
        }
        i = j + 1;
    }
    r
}

/// Spearman rank correlation of the finite pairs; NaN with fewer than three.
pub fn spearman(x: &[f64], y: &[f64]) -> f64 {
    let (a, b): (Vec<f64>, Vec<f64>) = x
        .iter()
        .zip(y)
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .map(|(a, b)| (*a, *b))
        .unzip();
    if a.len() < 3 {
        return f64::NAN;
    }
    let (ra, rb) = (ranks(&a), ranks(&b));
    let n = ra.len() as f64;
    let (ma, mb) = (ra.iter().sum::<f64>() / n, rb.iter().sum::<f64>() / n);
    let (mut c, mut va, mut vb) = (0.0, 0.0, 0.0);
    for (p, q) in ra.iter().zip(&rb) {
        c += (p - ma) * (q - mb);
        va += (p - ma).powi(2);
        vb += (q - mb).powi(2);
    }
    if va > 0.0 && vb > 0.0 {
        c / (va * vb).sqrt()
    } else {
        f64::NAN
    }
}

fn mean(v: &[f64]) -> f64 {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// A bootstrap result: the observed mean, a 95% interval and a one-sided p-value.
#[derive(Debug, Clone, Copy, Default)]
pub struct Boot {
    pub value: f64,
    pub lo: f64,
    pub hi: f64,
    /// Share of resampled means at or below zero (with the usual +1 correction).
    pub p: f64,
    pub n: usize,
}

/// Mean of `d` (one value per path, NaN dropped) with paths resampled within each shape.
pub fn paired_bootstrap(d: &[f64], shape: &[usize], b: usize, seed: u64) -> Boot {
    let mut groups: Vec<Vec<f64>> = Vec::new();
    for (x, s) in d.iter().zip(shape) {
        if x.is_finite() {
            if groups.len() <= *s {
                groups.resize(*s + 1, Vec::new());
            }
            groups[*s].push(*x);
        }
    }
    groups.retain(|g| !g.is_empty());
    let all: Vec<f64> = groups.iter().flatten().copied().collect();
    let n = all.len();
    if n == 0 {
        return Boot {
            value: f64::NAN,
            lo: f64::NAN,
            hi: f64::NAN,
            p: f64::NAN,
            n: 0,
        };
    }
    let mut rng = Rng::new(seed);
    let mut means = Vec::with_capacity(b);
    for _ in 0..b {
        let mut s = 0.0;
        for g in &groups {
            for _ in 0..g.len() {
                s += g[rng.below(g.len())];
            }
        }
        means.push(s / n as f64);
    }
    let below = means.iter().filter(|m| **m <= 0.0).count();
    Boot {
        value: mean(&all),
        lo: quantile(&means, 0.025),
        hi: quantile(&means, 0.975),
        p: (below + 1) as f64 / (b + 1) as f64,
        n,
    }
}

/// Where the mean of `h` over `pick` falls among `b` random subsets of the same size drawn
/// from every finite entry of `h`: (the pick's mean, the subsets' 2.5%, 50% and 97.5%
/// points, the one-sided p-value that a random subset does at least as well).
pub fn subset_test(h: &[f64], pick: &[usize], b: usize, seed: u64) -> (f64, f64, f64, f64, f64) {
    let pool: Vec<f64> = h.iter().copied().filter(|x| x.is_finite()).collect();
    let mine: Vec<f64> = pick
        .iter()
        .map(|i| h[*i])
        .filter(|x| x.is_finite())
        .collect();
    let (k, m) = (mine.len(), mean(&mine));
    if k == 0 || pool.len() < k {
        return (m, f64::NAN, f64::NAN, f64::NAN, f64::NAN);
    }
    let mut rng = Rng::new(seed);
    let mut v = pool.clone();
    let mut means = Vec::with_capacity(b);
    for _ in 0..b {
        let mut s = 0.0;
        for i in 0..k {
            let j = i + rng.below(v.len() - i);
            v.swap(i, j);
            s += v[i];
        }
        means.push(s / k as f64);
    }
    let at_least = means.iter().filter(|x| **x >= m).count();
    (
        m,
        quantile(&means, 0.025),
        quantile(&means, 0.5),
        quantile(&means, 0.975),
        (at_least + 1) as f64 / (b + 1) as f64,
    )
}

/// Percentile rank (0-100) of each finite entry among the finite entries; NaN elsewhere.
pub fn pct_ranks(v: &[f64]) -> Vec<f64> {
    let idx: Vec<usize> = (0..v.len()).filter(|i| v[*i].is_finite()).collect();
    let fin: Vec<f64> = idx.iter().map(|i| v[*i]).collect();
    let r = ranks(&fin);
    let n = fin.len() as f64;
    let mut out = vec![f64::NAN; v.len()];
    for (k, i) in idx.iter().enumerate() {
        out[*i] = if n > 1.0 {
            100.0 * (r[k] - 1.0) / (n - 1.0)
        } else {
            50.0
        };
    }
    out
}

/// The derived numbers of a study.
pub struct Derived {
    /// Per rule: median holdout Sharpe over every path.
    pub h: Vec<f64>,
    /// Per rule: percentile of `h` among all rules (100 = best).
    pub h_pct: Vec<f64>,
    /// Per rule: percentile of the screen Sharpe among all rules.
    pub screen_pct: Vec<f64>,
    /// The paths these numbers are over (indices into `Study::paths`).
    pub paths: Vec<usize>,
    /// Per path of `paths`: survivors' mean Sharpe minus the random 50's.
    pub diff: Vec<f64>,
    pub boot: Boot,
    /// Per path of `paths`: Sharpe of the survivors' equal weight minus the random 50's.
    pub ew_diff: Vec<f64>,
    pub ew_boot: Boot,
    /// (survivors' mean h, random subsets' 2.5%, 50%, 97.5%, p).
    pub subset: (f64, f64, f64, f64, f64),
    /// The random 50 through the same subset test.
    pub rand_subset: (f64, f64, f64, f64, f64),
    pub rho_100: f64,
    pub rho_all: f64,
    pub rho_surv: f64,
    pub rho_rand: f64,
    /// (rules, median holdout Sharpe) of the best `n` rules by screen Sharpe, for
    /// [`SCREEN_TOPS`], then the screen's bottom half (`n` = its size).
    pub screen_tops: Vec<(usize, f64)>,
}

/// The screen's top-n cuts reported next to the survivors.
pub const SCREEN_TOPS: [usize; 4] = [50, 100, 500, 1000];

/// Median holdout Sharpe `h` of the best `n` rules by `screen` for each of [`SCREEN_TOPS`],
/// then of the screen's bottom half: (rules, median).
pub fn screen_tops(screen: &[f64], h: &[f64]) -> Vec<(usize, f64)> {
    let mut idx: Vec<usize> = (0..h.len())
        .filter(|i| screen[*i].is_finite() && h[*i].is_finite())
        .collect();
    idx.sort_by(|a, b| screen[*b].total_cmp(&screen[*a]).then(a.cmp(b)));
    let med = |v: &[usize]| quantile(&v.iter().map(|i| h[*i]).collect::<Vec<f64>>(), 0.5);
    let mut out: Vec<(usize, f64)> = SCREEN_TOPS
        .iter()
        .filter(|n| **n <= idx.len())
        .map(|n| (*n, med(&idx[..*n])))
        .collect();
    let half = &idx[idx.len() / 2..];
    out.push((half.len(), med(half)));
    out
}

/// [`derive_on`] over every path.
pub fn derive(st: &Study) -> Derived {
    derive_on(st, "all")
}

/// The derived numbers over the paths of `set` (see [`Study::in_set`]).
pub fn derive_on(st: &Study, set: &str) -> Derived {
    let sel: Vec<usize> = (0..st.paths.len())
        .filter(|p| st.in_set(&st.paths[*p], set))
        .collect();
    let h: Vec<f64> = st
        .rule_runs
        .iter()
        .map(|r| {
            let v: Vec<f64> = sel
                .iter()
                .filter_map(|p| r.get(*p).copied().flatten())
                .map(|s| s.sharpe)
                .collect();
            quantile(&v, 0.5)
        })
        .collect();
    let path_mean = |set: &[usize], p: usize| -> f64 {
        let v: Vec<f64> = set
            .iter()
            .filter_map(|i| st.rule_runs[*i].get(p).copied().flatten())
            .map(|s| s.sharpe)
            .collect();
        mean(&v)
    };
    let shape: Vec<usize> = sel.iter().map(|p| st.paths[*p].shape).collect();
    let diff: Vec<f64> = sel
        .iter()
        .map(|p| path_mean(&st.surv, *p) - path_mean(&st.rand, *p))
        .collect();
    let ew_sh = |e: usize, p: usize| {
        st.ew[e]
            .get(p)
            .copied()
            .flatten()
            .map_or(f64::NAN, |s| s.sharpe)
    };
    let ew_diff: Vec<f64> = sel.iter().map(|p| ew_sh(0, *p) - ew_sh(1, *p)).collect();
    let screen: Vec<f64> = if st.screen.len() == h.len() {
        st.screen.clone()
    } else {
        vec![f64::NAN; h.len()]
    };
    let pair =
        |set: &[usize]| -> (Vec<f64>, Vec<f64>) { set.iter().map(|i| (screen[*i], h[*i])).unzip() };
    let both: Vec<usize> = st.surv.iter().chain(&st.rand).copied().collect();
    let (a, b) = pair(&both);
    let (sa, sb) = pair(&st.surv);
    let (ra, rb) = pair(&st.rand);
    Derived {
        h_pct: pct_ranks(&h),
        screen_pct: pct_ranks(&screen),
        boot: paired_bootstrap(&diff, &shape, BOOT, BOOT_SEED),
        ew_boot: paired_bootstrap(&ew_diff, &shape, BOOT, BOOT_SEED ^ 1),
        subset: subset_test(&h, &st.surv, BOOT, BOOT_SEED ^ 2),
        rand_subset: subset_test(&h, &st.rand, BOOT, BOOT_SEED ^ 3),
        rho_100: spearman(&a, &b),
        rho_all: spearman(&screen, &h),
        rho_surv: spearman(&sa, &sb),
        rho_rand: spearman(&ra, &rb),
        screen_tops: screen_tops(&screen, &h),
        paths: sel,
        diff,
        ew_diff,
        h,
    }
}

// ------------------------------------------------------------------ inputs

/// `oos_sharpe` (the screen's) per rule id from `generated.csv`.
pub fn screen_sharpe(text: &str) -> Result<HashMap<String, f64>, String> {
    let t = Table::parse(text);
    for c in ["id", "oos_sharpe"] {
        if t.col(c).is_none() {
            return Err(format!("generated.csv has no `{c}` column"));
        }
    }
    Ok(t.rows
        .iter()
        .map(|r| {
            (
                t.get(r, "id").to_string(),
                t.num(r, "oos_sharpe").unwrap_or(f64::NAN),
            )
        })
        .collect())
}

/// Consensus rules the holdout runs after [`CONSENSUS`] (the walk-forward's fixed references,
/// left as they are): round 21's deep in-the-money calls, the no-margin way to the leverage of
/// `gen-lev2-brake` (lab only: it needs margin), compared with it and `consensus_trend`.
pub const HOLDOUT_CONSENSUS_EXTRA: [&str; 1] = ["consensus_itm_calls"];

/// SPY, QQQ, the survivor blends and the templates (`generated_robust::chain_rows` without the
/// survivors, which run as rules), then the consensus rules.
pub fn base_rows(surv: &[Survivor], decor: &[usize]) -> Result<Vec<RowDef>, String> {
    let mut rows: Vec<RowDef> = chain_rows(surv, decor)?
        .into_iter()
        .filter(|r| r.kind != "survivor")
        .collect();
    rows.extend(
        CONSENSUS
            .iter()
            .chain(&HOLDOUT_CONSENSUS_EXTRA)
            .map(|id| RowDef {
                id: (*id).to_string(),
                name: (*id).to_string(),
                kind: "consensus",
                item: Item::Rule((*id).to_string()),
                app: true,
                how: format!("the catalog rule {id}"),
            }),
    );
    Ok(rows)
}

// ------------------------------------------------------------------ outputs

fn csv_field(s: &str) -> String {
    if s.contains(',') || s.contains('"') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub const CSV_COLUMNS: [&str; 33] = [
    "part",
    "row",
    "kind",
    "label",
    "shape",
    "paths",
    "errors",
    "sharpe_median",
    "sharpe_p10",
    "sharpe_p90",
    "cagr_median",
    "cagr_p10",
    "worst_dd",
    "dd_median",
    "blowups",
    "screen_sharpe",
    "screen_full_sharpe",
    "screen_rank_pct",
    "holdout_rank_pct",
    "stat",
    "value",
    "ci_lo",
    "ci_hi",
    "p_value",
    "k",
    "draws",
    "draw_p10",
    "draw_p90",
    "exposure",
    "up_capture",
    "down_capture",
    "beta",
    "note",
];

/// One CSV line from (column, value) pairs; columns not named are empty.
pub(crate) fn line(cells: &[(&str, String)]) -> String {
    let v: Vec<String> = CSV_COLUMNS
        .iter()
        .map(|c| {
            cells
                .iter()
                .find(|x| x.0 == *c)
                .map_or(String::new(), |x| csv_field(&x.1))
        })
        .collect();
    v.join(",") + "\n"
}

pub(crate) fn sum_cells(s: &Sum) -> Vec<(&'static str, String)> {
    vec![
        ("paths", s.paths.to_string()),
        ("sharpe_median", f4(s.sharpe_median)),
        ("sharpe_p10", f4(s.sharpe_p10)),
        ("sharpe_p90", f4(s.sharpe_p90)),
        ("cagr_median", f4(s.cagr_median)),
        ("cagr_p10", f4(s.cagr_p10)),
        ("worst_dd", f4(s.worst_dd)),
        ("dd_median", f4(s.dd_median)),
        ("blowups", s.blowups.to_string()),
    ]
}

/// A row of the report: id, kind, label, runs per path, errors.
pub struct ReportRow<'a> {
    pub id: String,
    pub kind: &'static str,
    pub label: String,
    pub runs: &'a [Option<ChainStats>],
    pub errors: usize,
    /// Index into `rules` for a survivor or random row.
    pub rule: Option<usize>,
}

/// Every row in report order: references, equal weights, blends, templates, consensus, then
/// the survivors and the random 50.
pub fn report_rows(st: &Study) -> Vec<ReportRow<'_>> {
    let mut v = Vec::new();
    let base = |k: &str| -> Vec<ReportRow<'_>> {
        st.rows
            .iter()
            .enumerate()
            .filter(|(_, d)| d.kind == k)
            .map(|(i, d)| ReportRow {
                id: d.id.clone(),
                kind: d.kind,
                label: d.name.clone(),
                runs: &st.row_runs[i],
                errors: st.row_errors[i].0,
                rule: None,
            })
            .collect()
    };
    v.extend(base("reference"));
    let ew_label = [
        format!("the {} survivors, equal weight", st.surv.len()),
        format!("the random {}, equal weight", st.rand.len()),
        format!("all {} rules, equal weight", st.rules.len()),
    ];
    for (e, id) in EW_IDS.iter().enumerate() {
        v.push(ReportRow {
            id: id.to_string(),
            kind: "ew",
            label: ew_label[e].clone(),
            runs: &st.ew[e],
            errors: 0,
            rule: None,
        });
    }
    v.extend(base("blend"));
    v.extend(base("template"));
    v.extend(base("consensus"));
    for (set, kind) in [(&st.surv, "survivor"), (&st.rand, "random")] {
        for &i in set.iter() {
            v.push(ReportRow {
                id: st.rules[i].id.clone(),
                kind,
                label: st.rules[i].label.clone(),
                runs: &st.rule_runs[i],
                errors: st.rule_errors[i].0,
                rule: Some(i),
            });
        }
    }
    v
}

/// The group rows: the median rule of each set (median over the set of each rule's numbers).
fn group_sum(st: &Study, set: &[usize], keep: impl Fn(&PathInfo) -> bool) -> (Sum, usize) {
    let sums: Vec<Sum> = set
        .iter()
        .map(|i| sum_on(&st.rule_runs[*i], &st.paths, &keep))
        .collect();
    let col = |f: fn(&Sum) -> f64| -> Vec<f64> { sums.iter().map(f).collect() };
    let with_blowup = sums.iter().filter(|s| s.blowups > 0).count();
    (
        Sum {
            paths: sums.first().map_or(0, |s| s.paths),
            sharpe_median: quantile(&col(|s| s.sharpe_median), 0.5),
            sharpe_p10: quantile(&col(|s| s.sharpe_p10), 0.5),
            sharpe_p90: quantile(&col(|s| s.sharpe_p90), 0.5),
            cagr_median: quantile(&col(|s| s.cagr_median), 0.5),
            cagr_p10: quantile(&col(|s| s.cagr_p10), 0.5),
            worst_dd: col(|s| s.worst_dd).iter().copied().fold(f64::NAN, f64::max),
            dd_median: quantile(&col(|s| s.dd_median), 0.5),
            blowups: sums.iter().map(|s| s.blowups).sum(),
        },
        with_blowup,
    )
}

/// The three groups: (id, label, rule indices).
fn groups(st: &Study) -> Vec<(&'static str, String, Vec<usize>)> {
    vec![
        (
            "group-survivors",
            format!("median survivor ({} rules)", st.surv.len()),
            st.surv.clone(),
        ),
        (
            "group-random-50",
            format!("median random rule ({} rules)", st.rand.len()),
            st.rand.clone(),
        ),
        (
            "group-all-rules",
            format!("median rule (all {})", st.rules.len()),
            (0..st.rules.len()).collect(),
        ),
    ]
}

/// `holdout.csv`: the main study `st` (with `d` over all its paths) and, if given, the noise
/// check `noise`.
pub fn csv(st: &Study, d: &Derived, noise: Option<&Study>) -> String {
    let mut s = format!("# SYNTHETIC scenarios, not market data: holdout of the generated survivors (bm-lab generate --holdout). {} shapes x {} seeds (the 7 round-19 shapes from seed {}, the round-20 shapes from seed {} with in-phase noise) that no earlier step used and nothing may select on; every row scored over its whole trading window per path. part=row: over all paths (sharpe = median over paths); part=shape: per shape; part=rule: every generated rule (screen_sharpe = generate's screen OOS Sharpe, sharpe_median = holdout); part=test: the survivors-vs-random tests (shape = the path set); part=set: rows and groups over a path set (r19 = the round-19 shapes as round 19 ran them, new = the round-20 shapes, rising/flat/falling = shape groups, r19_noise = the round-19 shapes with in-phase noise on fresh seeds, not in all); part=pool / pool_test: the pool-size study (k = pool size, draws = random pools, draw_p10/p90 = their median Sharpe percentiles); part=capture: round 22's time in market (exposure, capital-weighted, mean over paths), up/down capture vs SPY over 21-bar months (pooled over the set's paths) and beta (median) of every row over a path set.\n", st.shapes.len(), st.seeds, st.first, st.first + NEW_OFFSET);
    s.push_str(&CSV_COLUMNS.join(","));
    s.push('\n');
    let full: HashMap<&str, f64> = st
        .survivors
        .iter()
        .map(|x| (x.id.as_str(), x.oos_sharpe))
        .collect();
    let rows = report_rows(st);
    for r in &rows {
        let sum = sum_on(r.runs, &st.paths, |_| true);
        let mut cells = vec![
            ("part", "row".to_string()),
            ("row", r.id.clone()),
            ("kind", r.kind.to_string()),
            ("label", r.label.clone()),
            ("shape", "all".into()),
            ("errors", r.errors.to_string()),
        ];
        cells.extend(sum_cells(&sum));
        if let Some(i) = r.rule {
            cells.push((
                "screen_sharpe",
                f4(st.screen.get(i).copied().unwrap_or(f64::NAN)),
            ));
            cells.push(("screen_rank_pct", f4(d.screen_pct[i])));
            cells.push(("holdout_rank_pct", f4(d.h_pct[i])));
            if let Some(x) = full.get(r.id.as_str()) {
                cells.push(("screen_full_sharpe", f4(*x)));
            }
        }
        s.push_str(&line(&cells));
    }
    for (id, label, set) in groups(st) {
        let (sum, with) = group_sum(st, &set, |_| true);
        let mut cells = vec![
            ("part", "row".to_string()),
            ("row", id.to_string()),
            ("kind", "group".into()),
            ("label", label),
            ("shape", "all".into()),
            ("note", format!("{with} rules with a blow-up")),
        ];
        cells.extend(sum_cells(&sum));
        s.push_str(&line(&cells));
    }
    for (k, sc) in st.shapes.iter().enumerate() {
        for r in rows.iter().filter(|r| r.rule.is_none()) {
            let sum = sum_on(r.runs, &st.paths, |p| p.shape == k);
            let mut cells = vec![
                ("part", "shape".to_string()),
                ("row", r.id.clone()),
                ("kind", r.kind.to_string()),
                ("label", r.label.clone()),
                ("shape", sc.id.to_string()),
            ];
            cells.extend(sum_cells(&sum));
            s.push_str(&line(&cells));
        }
        for (id, label, set) in groups(st) {
            let (sum, with) = group_sum(st, &set, |p| p.shape == k);
            let mut cells = vec![
                ("part", "shape".to_string()),
                ("row", id.to_string()),
                ("kind", "group".into()),
                ("label", label),
                ("shape", sc.id.to_string()),
                ("note", format!("{with} rules with a blow-up")),
            ];
            cells.extend(sum_cells(&sum));
            s.push_str(&line(&cells));
        }
    }
    let in_surv: BTreeSet<usize> = st.surv.iter().copied().collect();
    let in_rand: BTreeSet<usize> = st.rand.iter().copied().collect();
    for (i, r) in st.rules.iter().enumerate() {
        let kind = match (in_surv.contains(&i), in_rand.contains(&i)) {
            (true, true) => "survivor+random",
            (true, false) => "survivor",
            (false, true) => "random",
            _ => "rule",
        };
        let sum = sum_on(&st.rule_runs[i], &st.paths, |_| true);
        s.push_str(&line(&[
            ("part", "rule".into()),
            ("row", r.id.clone()),
            ("kind", kind.into()),
            ("label", r.label.clone()),
            ("shape", "all".into()),
            ("paths", sum.paths.to_string()),
            ("errors", st.rule_errors[i].0.to_string()),
            ("sharpe_median", f4(d.h[i])),
            ("cagr_median", f4(sum.cagr_median)),
            ("worst_dd", f4(sum.worst_dd)),
            ("blowups", sum.blowups.to_string()),
            (
                "screen_sharpe",
                f4(st.screen.get(i).copied().unwrap_or(f64::NAN)),
            ),
            ("screen_rank_pct", f4(d.screen_pct[i])),
            ("holdout_rank_pct", f4(d.h_pct[i])),
        ]));
    }
    s.push_str(&test_lines(d, "all"));
    s.push_str(&crate::holdout_pools::csv_lines(st, "all", "all"));
    let mut sets: Vec<&str> = vec![SET_R19, SET_NEW];
    sets.extend(GROUPS);
    for set in sets {
        s.push_str(&set_lines(st, set, set));
    }
    if let Some(n) = noise {
        s.push_str(&set_lines(n, "all", SET_NOISE));
    }
    s.push_str(&crate::holdout_capture::csv_lines(st));
    s
}

/// The `set`, `test`, `pool` and `pool_test` lines of `holdout.csv` over the paths of `set`
/// of `st`, labelled `label`.
fn set_lines(st: &Study, set: &str, label: &str) -> String {
    let mut s = String::new();
    let keep = |p: &PathInfo| st.in_set(p, set);
    for r in report_rows(st).iter().filter(|r| r.rule.is_none()) {
        let sum = sum_on(r.runs, &st.paths, keep);
        let mut cells = vec![
            ("part", "set".to_string()),
            ("row", r.id.clone()),
            ("kind", r.kind.to_string()),
            ("label", r.label.clone()),
            ("shape", label.to_string()),
            ("errors", r.errors.to_string()),
        ];
        cells.extend(sum_cells(&sum));
        s.push_str(&line(&cells));
    }
    for (id, glabel, gset) in groups(st) {
        let (sum, with) = group_sum(st, &gset, keep);
        let mut cells = vec![
            ("part", "set".to_string()),
            ("row", id.to_string()),
            ("kind", "group".into()),
            ("label", glabel),
            ("shape", label.to_string()),
            ("note", format!("{with} rules with a blow-up")),
        ];
        cells.extend(sum_cells(&sum));
        s.push_str(&line(&cells));
    }
    s.push_str(&test_lines(&derive_on(st, set), label));
    s.push_str(&crate::holdout_pools::csv_lines(st, set, label));
    s
}

/// The `test` lines of `holdout.csv` for one path set (`shape` = its label).
fn test_lines(d: &Derived, set: &str) -> String {
    let mut s = String::new();
    for (stat, b, note) in [
        ("paired_bootstrap_mean_sharpe", &d.boot, "per path: survivors' mean Sharpe minus the random 50's; paths resampled within shape; p = share of resampled means <= 0"),
        ("paired_bootstrap_ew_sharpe", &d.ew_boot, "per path: Sharpe of the survivors' equal weight minus the random 50's equal weight; paths resampled within shape"),
    ] {
        s.push_str(&line(&[
            ("part", "test".into()),
            ("shape", set.into()),
            ("stat", stat.into()),
            ("paths", b.n.to_string()),
            ("value", f4(b.value)),
            ("ci_lo", f4(b.lo)),
            ("ci_hi", f4(b.hi)),
            ("p_value", f4(b.p)),
            ("note", note.into()),
        ]));
    }
    for (stat, t, note) in [
        ("subset_test_survivors", d.subset, "survivors' mean holdout Sharpe vs random 50-rule subsets of all rules (ci = the subsets' 2.5% and 97.5% points); p = share of subsets at least as good"),
        ("subset_test_random_50", d.rand_subset, "the random 50 through the same test (a sanity check: it should sit mid-range)"),
    ] {
        s.push_str(&line(&[
            ("part", "test".into()),
            ("shape", set.into()),
            ("stat", stat.into()),
            ("value", f4(t.0)),
            ("ci_lo", f4(t.1)),
            ("ci_hi", f4(t.3)),
            ("p_value", f4(t.4)),
            ("note", format!("{note}; subsets' median {}", f4(t.2))),
        ]));
    }
    for (stat, v, note) in [
        (
            "spearman_screen_holdout_100",
            d.rho_100,
            "survivors and random 50: screen OOS Sharpe vs holdout median Sharpe",
        ),
        (
            "spearman_screen_holdout_all",
            d.rho_all,
            "every generated rule",
        ),
        (
            "spearman_screen_holdout_survivors",
            d.rho_surv,
            "the 50 survivors only",
        ),
        (
            "spearman_screen_holdout_random",
            d.rho_rand,
            "the random 50 only",
        ),
    ] {
        s.push_str(&line(&[
            ("part", "test".into()),
            ("shape", set.into()),
            ("stat", stat.into()),
            ("value", f4(v)),
            ("note", note.into()),
        ]));
    }
    let k = d.screen_tops.len();
    for (j, (n, v)) in d.screen_tops.iter().enumerate() {
        let (stat, note) = if j + 1 == k {
            (
                "screen_bottom_half_holdout_median".to_string(),
                "median holdout Sharpe of the screen's bottom half".to_string(),
            )
        } else {
            (
                format!("screen_top_{n}_holdout_median"),
                format!("median holdout Sharpe of the best {n} rules by screen Sharpe"),
            )
        };
        s.push_str(&line(&[
            ("part", "test".into()),
            ("shape", set.into()),
            ("stat", stat),
            ("paths", n.to_string()),
            ("value", f4(*v)),
            ("note", note),
        ]));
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

fn pc(x: f64) -> String {
    if x.is_finite() {
        format!("{:.0}%", x * 100.0)
    } else {
        "n/a".into()
    }
}

fn pval(p: f64) -> String {
    if !p.is_finite() {
        "n/a".into()
    } else if p < 0.001 {
        "< 0.001".into()
    } else {
        format!("{p:.3}")
    }
}

/// Does the margin clear noise? (95% interval above zero.)
fn clears(b: &Boot) -> bool {
    b.lo.is_finite() && b.lo > 0.0
}

/// The shape ids of group `g`, as a list.
fn group_list(st: &Study, g: &str) -> String {
    let v: Vec<String> = st
        .shapes
        .iter()
        .filter(|s| shape_group(s.id) == g)
        .map(|s| format!("`{}`", s.id))
        .collect();
    if v.is_empty() {
        "none".into()
    } else {
        v.join(", ")
    }
}

/// One row of a study over a path set: a report row by id, or a group row (`group-...`).
pub(crate) fn row_on(st: &Study, id: &str, set: &str) -> Option<Sum> {
    let keep = |p: &PathInfo| st.in_set(p, set);
    if let Some((_, _, g)) = groups(st).into_iter().find(|g| g.0 == id) {
        return Some(group_sum(st, &g, keep).0);
    }
    report_rows(st)
        .iter()
        .find(|r| r.id == id)
        .map(|r| sum_on(r.runs, &st.paths, keep))
}

/// The by-group section of `holdout.md`: the main rows and the tests over every path set.
fn by_group(st: &Study, noise: Option<&Study>) -> String {
    let mut md = String::new();
    let mut cols: Vec<(String, &Study, &str)> = vec![
        ("all shapes".into(), st, "all"),
        ("round-19 shapes".into(), st, SET_R19),
        ("round-20 shapes".into(), st, SET_NEW),
    ];
    for g in GROUPS {
        cols.push((g.to_string(), st, g));
    }
    if let Some(n) = noise {
        cols.push(("noise check".into(), n, "all"));
    }
    let count = |s: &Study, set: &str| s.paths.iter().filter(|p| s.in_set(p, set)).count();
    let shapes_in = |s: &Study, set: &str| {
        s.shapes
            .iter()
            .enumerate()
            .filter(|(i, sc)| set == "all" || s.sets[*i] == set || shape_group(sc.id) == set)
            .count()
    };
    let _ = writeln!(md, "## By shape group (SYNTHETIC scenarios)\n");
    let _ = writeln!(md, "Every shape sits in a group fixed by design: rising {}; flat {}; falling {}. \"Round-19 shapes\" are the 84 paths of round 19 (they reproduce its numbers); the noise check is the round-19 shapes with the in-phase noise on fresh seeds (not in \"all shapes\").\n", group_list(st, "rising"), group_list(st, "flat"), group_list(st, "falling"));
    let mut head = String::from("| row |");
    let mut sep = String::from("|---|");
    for (label, s, set) in &cols {
        let _ = write!(
            head,
            " {label} ({} shapes, {} paths) |",
            shapes_in(s, set),
            count(s, set)
        );
        sep.push_str("---:|");
    }
    let rows = report_rows(st);
    let all = |r: &ReportRow| sum_on(r.runs, &st.paths, |_| true);
    let best = |kind: &str| {
        rows.iter()
            .filter(|r| r.kind == kind)
            .max_by(|a, b| all(a).sharpe_median.total_cmp(&all(b).sharpe_median))
            .map(|r| r.id.clone())
    };
    let mut ids: Vec<String> = ["hold-spy", "hold-qqq"].map(String::from).to_vec();
    ids.extend(EW_IDS.iter().map(|s| s.to_string()));
    for kind in ["blend", "template", "consensus"] {
        ids.extend(best(kind));
    }
    ids.extend(["group-survivors", "group-random-50", "group-all-rules"].map(String::from));
    let _ = writeln!(md, "Median Sharpe (over the cash yield, median over paths; the best blend, template and consensus rule by all shapes):\n");
    let _ = writeln!(md, "{head}\n{sep}");
    for id in &ids {
        let mut l = format!("| `{id}` |");
        for (_, s, set) in &cols {
            let _ = write!(
                l,
                " {} |",
                row_on(s, id, set).map_or("n/a".into(), |x| sh(x.sharpe_median))
            );
        }
        let _ = writeln!(md, "{l}");
    }
    let _ = writeln!(
        md,
        "\nCAGR median / 10th percentile, and the worst drawdown of any path:\n"
    );
    let _ = writeln!(md, "{head}\n{sep}");
    for id in [
        "hold-spy",
        "hold-qqq",
        "ew-survivors",
        "ew-random-50",
        "group-survivors",
        "group-random-50",
    ] {
        let mut l = format!("| `{id}` |");
        for (_, s, set) in &cols {
            let c = row_on(s, id, set).map_or("n/a".into(), |x| {
                format!(
                    "{} / {}, DD {}",
                    pct(x.cagr_median),
                    pct(x.cagr_p10),
                    pc(x.worst_dd)
                )
            });
            let _ = write!(l, " {c} |");
        }
        let _ = writeln!(md, "{l}");
    }
    let ds: Vec<Derived> = cols.iter().map(|(_, s, set)| derive_on(s, set)).collect();
    let _ = writeln!(md, "\nSurvivors vs random by path set (paired path bootstrap, 95% interval; random-subset p; Spearman of screen and holdout Sharpe):\n");
    let mut head = String::from("| test |");
    for (label, _, _) in &cols {
        let _ = write!(head, " {label} |");
    }
    let _ = writeln!(md, "{head}\n{sep}");
    type Cell = fn(&Derived) -> String;
    let tests: [(&str, Cell); 7] = [
        ("survivors - random 50, mean Sharpe per path", |d| {
            format!(
                "{:+.2} ({:+.2} to {:+.2})",
                d.boot.value, d.boot.lo, d.boot.hi
            )
        }),
        ("equal-weight survivors - equal-weight random 50", |d| {
            format!(
                "{:+.2} ({:+.2} to {:+.2})",
                d.ew_boot.value, d.ew_boot.lo, d.ew_boot.hi
            )
        }),
        (
            "survivors' mean holdout Sharpe (random subsets' median), p",
            |d| {
                format!(
                    "{} ({}), p {}",
                    sh(d.subset.0),
                    sh(d.subset.2),
                    pval(d.subset.4)
                )
            },
        ),
        ("Spearman, all rules", |d| sh(d.rho_all)),
        ("Spearman, within the survivors", |d| sh(d.rho_surv)),
        (
            "median holdout Sharpe, top 50 / bottom half by screen",
            |d| {
                let first = d.screen_tops.first().map_or(f64::NAN, |x| x.1);
                let last = d.screen_tops.last().map_or(f64::NAN, |x| x.1);
                format!("{} / {}", sh(first), sh(last))
            },
        ),
        ("median rule's holdout Sharpe (all rules)", |d| {
            sh(quantile(&d.h, 0.5))
        }),
    ];
    for (what, f) in tests {
        let mut l = format!("| {what} |");
        for d in &ds {
            let _ = write!(l, " {} |", f(d));
        }
        let _ = writeln!(md, "{l}");
    }
    let _ = writeln!(md);
    md
}

/// The noise check of the pool study: the round-19 shapes with and without the in-phase noise.
fn noise_pools(st: &Study, n: &Study) -> String {
    let mut md = String::from("Noise check of the pool study: the round-19 shapes as round 19 ran them, against the same shapes with the in-phase noise on fresh seeds:\n\n");
    let mut cols: Vec<(String, &Study, &str)> = vec![
        ("round-19 shapes".into(), st, SET_R19),
        ("noise check".into(), n, "all"),
    ];
    for g in GROUPS {
        if n.paths.iter().any(|p| n.in_set(p, g)) {
            cols.push((format!("noise check, {g}"), n, g));
        }
    }
    md.push_str(&crate::holdout_pools::set_table(&cols));
    md.push('\n');
    md
}

/// `holdout.md`: the main study `st` (with `d` over all its paths) and, if given, the noise
/// check `noise`.
pub fn markdown(st: &Study, d: &Derived, noise: Option<&Study>, command: &str) -> String {
    let mut md = String::new();
    let n_paths = st.paths.len();
    let bars: Vec<f64> = st.paths.iter().map(|p| p.bars as f64).collect();
    let n_of = |set: &str| st.sets.iter().filter(|x| **x == set).count();
    let _ = writeln!(
        md,
        "# Holdout of the generated survivors on SYNTHETIC scenarios (not market data)\n"
    );
    let _ = writeln!(md, "> **SYNTHETIC scenarios, not market data.** Every number here comes from generated price paths. **This is a holdout: nothing may select on it.** The {} round-19 shapes (seeds {}-{}) and the {} round-20 shapes (seeds {}-{}) below were fixed from first principles before their first run, no earlier step (screen, blends, robust, walk-forward, costs) touched them, and no rule, blend, template or setting may be picked, tuned or dropped by its numbers here.\n", n_of(SET_R19), st.first, st.first + st.seeds - 1, n_of(SET_NEW), st.first + NEW_OFFSET, st.first + NEW_OFFSET + st.seeds - 1);
    let _ = writeln!(md, "Command: `{command}` ({:.0} s)\n", st.secs);

    let _ = writeln!(md, "## Setup (SYNTHETIC scenarios)\n");
    let _ = writeln!(md, "- **Paths**: {} shapes x {} seeds = {n_paths} paths (\"all shapes\"): the {} shapes of round 19 exactly as round 19 ran them (seeds from {}), and {} round-20 shapes that rise or are mixed (seeds from {}). Each seed jitters its shape: every phase's length and its factor moves (log) times a factor in [{JITTER_LO:.1}, {:.1}), drawn from the seed, so seeds are variants of the shape. Each path starts with `stress`'s {WARMUP}-bar calm warm-up; trading starts {LEAD} bars before it ends; every number is over the whole trading window ({:.1} to {:.1} years, median {:.1}).", st.shapes.len(), st.seeds, n_of(SET_R19), st.first, n_of(SET_NEW), st.first + NEW_OFFSET, JITTER_LO + JITTER_SPAN, quantile(&bars, 0.0) / 252.0, quantile(&bars, 1.0) / 252.0, quantile(&bars, 0.5) / 252.0);
    let _ = writeln!(md, "- **Randomness inside phases (round-20 shapes only)**: each phase is cut into stretches of {CHUNK_MIN} to {CHUNK_MAX} bars. A stretch's market and tech drift wander around the phase mean (an AR(1) from stretch to stretch with lag correlation {DRIFT_RHO}, {DRIFT_SD} x the phase vol a year per unit), and its vol switches between a calm and a stormy regime (x{CALM} and x{STORM} before the phase's average variance is restored; {:.0}% chance a stretch turns stormy, {:.0}% that a stormy one calms; stormy stretches drift {} unit lower). The stretches of a phase still sum to its moves; yields and the spread still move in a straight line to its end levels; a phase shorter than {} bars stays whole. The noise would change the round-19 paths, so the round-19 shapes run without it (their numbers reproduce round 19); the noise check below runs them with it on the fresh seeds.", TO_STORM * 100.0, TO_CALM * 100.0, -STORM_DRIFT, 2 * CHUNK_MIN);
    let _ = writeln!(md, "- **Shape groups** (fixed by design, by the market factor's net move): rising {}; flat {}; falling {}.", group_list(st, "rising"), group_list(st, "flat"), group_list(st, "falling"));
    for (i, sc) in st.shapes.iter().enumerate() {
        let days: usize = sc.phases.iter().map(|p| p.days).sum();
        let _ = writeln!(
            md,
            "  - `{}` ({}; {}, {}; {days} bars before jitter): {}",
            sc.id,
            sc.title,
            if st.sets[i] == SET_R19 {
                "round 19"
            } else {
                "round 20, in-phase noise"
            },
            shape_group(sc.id),
            sc.about
        );
    }
    if let Some(n) = noise {
        let _ = writeln!(md, "- **Noise check** (not in \"all shapes\"): the {} round-19 shapes again with the in-phase noise, {} seeds each from {} (`<id>{NOISY}`, {} paths).", n.shapes.len(), n.seeds, n.first, n.paths.len());
    }
    let _ = writeln!(md, "- **Rows**: buy-and-hold SPY and QQQ; the {} survivors of `survivors.csv`; the 7 survivor blends of `blends.md`; the {} allocator templates; the {} consensus catalog rules; the control: {} rules drawn at random from all {} generated rules (seed `{RANDOM_SEED:#x}`, drawn once, {} of them survivors); and every generated rule. The survivors, the random {} and all rules also run as **equal-weight** portfolios: equal money in each rule, traded back every {REBALANCE} bars, no cost beyond each rule's own. The pool-size study adds equal-weight pools of {:?} rules (see below).", st.surv.len(), st.rows.iter().filter(|r| r.kind == "template").count(), st.rows.iter().filter(|r| r.kind == "consensus").count(), st.rand.len(), st.rules.len(), st.rand.iter().filter(|i| st.surv.contains(i)).count(), st.rand.len(), crate::holdout_pools::POOL_KS);
    let _ = writeln!(md, "- **Per row**: Sharpe over the cash yield, median over paths (with the 10th and 90th percentiles); CAGR median and 10th percentile; the worst drawdown of any path; blow-ups (paths with a drawdown of {:.0}% or more). The \"median survivor\" style rows take the median over the set's rules of each rule's own number (blow-ups summed over rules).", BLOWUP_DD * 100.0);
    let _ = writeln!(md, "- **Tests**: (1) a paired path bootstrap: on each path the survivors' mean Sharpe minus the random 50's, paths resampled within each shape {BOOT} times; (2) the same for the two equal-weight portfolios; (3) a random-subset test: each rule's holdout Sharpe is its median over the paths, and the survivors' mean is set against {BOOT} random 50-rule subsets of all rules; (4) Spearman rank correlations of the screen's out-of-sample Sharpe (`generated.csv` `oos_sharpe`, 36 screening paths, the same column for every rule) with the holdout Sharpe. A margin counts as outside noise when its 95% interval excludes zero.\n");

    // Summary.
    let rows = report_rows(st);
    let find = |id: &str| rows.iter().find(|r| r.id == id);
    let all = |r: &ReportRow| sum_on(r.runs, &st.paths, |_| true);
    let _ = writeln!(md, "## Summary (SYNTHETIC scenarios)\n");
    let gs: Vec<(Sum, usize)> = groups(st)
        .iter()
        .map(|g| group_sum(st, &g.2, |_| true))
        .collect();
    let ewx: Vec<Sum> = (0..3)
        .map(|e| sum_on(&st.ew[e], &st.paths, |_| true))
        .collect();
    let _ = writeln!(md, "- **Survivors vs the random 50, rule by rule**: median holdout Sharpe {} (median survivor) vs {} (median random rule) vs {} (median of all rules). Per path, the survivors' mean Sharpe beats the random 50's by **{}** (95% interval {} to {}, one-sided p {}): {}.", sh(gs[0].0.sharpe_median), sh(gs[1].0.sharpe_median), sh(gs[2].0.sharpe_median), sh(d.boot.value), sh(d.boot.lo), sh(d.boot.hi), pval(d.boot.p), if clears(&d.boot) { "outside noise" } else { "not outside noise" });
    let _ = writeln!(md, "- **As portfolios**: equal-weight survivors Sharpe {} (CAGR {} median, {} p10), random 50 {} ({} / {}), all rules {} ({} / {}). Per path the survivors' portfolio beats the random one by {} Sharpe (95% interval {} to {}, p {}): {}.", sh(ewx[0].sharpe_median), pct(ewx[0].cagr_median), pct(ewx[0].cagr_p10), sh(ewx[1].sharpe_median), pct(ewx[1].cagr_median), pct(ewx[1].cagr_p10), sh(ewx[2].sharpe_median), pct(ewx[2].cagr_median), pct(ewx[2].cagr_p10), sh(d.ew_boot.value), sh(d.ew_boot.lo), sh(d.ew_boot.hi), pval(d.ew_boot.p), if clears(&d.ew_boot) { "outside noise" } else { "not outside noise" });
    let _ = writeln!(md, "- **Against every random 50**: the survivors' mean holdout Sharpe {} sits against random 50-rule subsets of all rules at a median of {} (95% of subsets between {} and {}); p = {} that a random subset does at least as well. The random 50 drawn for the control: {} (p {}).", sh(d.subset.0), sh(d.subset.2), sh(d.subset.1), sh(d.subset.3), pval(d.subset.4), sh(d.rand_subset.0), pval(d.rand_subset.4));
    let sp: Vec<f64> = st.surv.iter().map(|i| d.screen_pct[*i]).collect();
    let hp: Vec<f64> = st.surv.iter().map(|i| d.h_pct[*i]).collect();
    let top10 = st.surv.iter().filter(|i| d.h_pct[**i] >= 90.0).count();
    let _ = writeln!(md, "- **Regression to the mean**: on the screen the survivors' median percentile among all rules is {:.0} (they were picked from the top); on the holdout it is {:.0}, and {top10} of {} stay in the top 10%.", quantile(&sp, 0.5), quantile(&hp, 0.5), st.surv.len());
    let tops: Vec<String> = d
        .screen_tops
        .iter()
        .enumerate()
        .map(|(j, (n, v))| {
            if j + 1 == d.screen_tops.len() {
                format!("{} for the bottom half", sh(*v))
            } else {
                format!("{} for the top {n}", sh(*v))
            }
        })
        .collect();
    let spy_sh = find("hold-spy").map_or(f64::NAN, |r| all(r).sharpe_median);
    let beat = |set: &[usize]| set.iter().filter(|i| d.h[**i] > spy_sh).count();
    let _ = writeln!(md, "- **Screen cuts on the holdout**: median holdout Sharpe of the best rules by screen Sharpe {}. Holdout Sharpe above hold SPY's ({}): {} of {} survivors, {} of {} random rules, {} of {} rules.", tops.join(", "), sh(spy_sh), beat(&st.surv), st.surv.len(), beat(&st.rand), st.rand.len(), beat(&(0..st.rules.len()).collect::<Vec<usize>>()), st.rules.len());
    let _ = writeln!(md, "- **Does the screen predict the holdout?** Spearman rank correlation of screen and holdout Sharpe: {} over the survivors and the random 50, {} over all {} rules, {} within the survivors, {} within the random 50.", sh(d.rho_100), sh(d.rho_all), st.rules.len(), sh(d.rho_surv), sh(d.rho_rand));
    let line_of = |id: &str| {
        find(id).map(|r| {
            let s = all(r);
            format!(
                "`{id}` Sharpe {}, CAGR {} / p10 {}, worst DD {}, {} blow-ups",
                sh(s.sharpe_median),
                pct(s.cagr_median),
                pct(s.cagr_p10),
                pc(s.worst_dd),
                s.blowups
            )
        })
    };
    for id in ["hold-spy", "hold-qqq"] {
        if let Some(l) = line_of(id) {
            let _ = writeln!(md, "- Reference: {l}.");
        }
    }
    let lev: Vec<String> = ["consensus_itm_calls", "gen-lev2-brake", "consensus_trend"]
        .iter()
        .filter_map(|id| line_of(id))
        .collect();
    if lev.len() == 3 {
        let _ = writeln!(md, "- Leverage without margin (round 21): {}. The calls are paid in full from cash (valid in the app); `gen-lev2-brake` borrows (lab only).", lev.join("; "));
    }
    let best = |kind: &str| {
        rows.iter()
            .filter(|r| r.kind == kind)
            .max_by(|a, b| all(a).sharpe_median.total_cmp(&all(b).sharpe_median))
            .map(|r| r.id.clone())
    };
    for (kind, what) in [
        ("blend", "best survivor blend"),
        ("template", "best template"),
        ("consensus", "best consensus rule"),
        ("survivor", "best survivor"),
        ("random", "best random rule"),
    ] {
        if let Some(l) = best(kind).and_then(|id| line_of(&id)) {
            let _ = writeln!(md, "- Holdout {what}: {l}.");
        }
    }
    let _ = writeln!(md);

    md.push_str(&by_group(st, noise));
    md.push_str(&crate::holdout_capture::markdown(st));
    let by: Vec<(&str, &str)> = GROUPS.iter().map(|g| (*g, *g)).collect();
    md.push_str(&crate::holdout_pools::markdown(st, &by));
    if let Some(n) = noise {
        md.push_str(&noise_pools(st, n));
    }

    // Main table.
    let _ = writeln!(
        md,
        "## Results (SYNTHETIC scenarios, {n_paths} holdout paths, best median Sharpe first)\n"
    );
    let _ = writeln!(md, "| # | row | kind | Sharpe median (p10 to p90) | CAGR median | CAGR p10 | worst DD | median DD | blow-ups |");
    let _ = writeln!(md, "|---:|---|---|---:|---:|---:|---:|---:|---:|");
    let mut table: Vec<(String, String, Sum, String)> = rows
        .iter()
        .filter(|r| r.rule.is_none())
        .map(|r| {
            let name = if r.kind == "template" || r.kind == "ew" {
                format!("`{}` ({})", r.id, r.label)
            } else {
                format!("`{}`", r.id)
            };
            (
                name,
                r.kind.to_string(),
                all(r),
                format!("{}/{}", all(r).blowups, all(r).paths),
            )
        })
        .collect();
    for ((id, label, set), (s, with)) in groups(st).iter().zip(&gs) {
        table.push((
            format!("`{id}` ({label})"),
            "group".into(),
            *s,
            format!("{with} of {} rules", set.len()),
        ));
    }
    table.sort_by(|a, b| b.2.sharpe_median.total_cmp(&a.2.sharpe_median));
    for (i, (name, kind, s, bl)) in table.iter().enumerate() {
        let _ = writeln!(
            md,
            "| {} | {} | {kind} | {} ({} to {}) | {} | {} | {} | {} | {bl} |",
            i + 1,
            name.replace('|', "/"),
            sh(s.sharpe_median),
            sh(s.sharpe_p10),
            sh(s.sharpe_p90),
            pct(s.cagr_median),
            pct(s.cagr_p10),
            pc(s.worst_dd),
            pc(s.dd_median),
        );
    }
    let _ = writeln!(md);

    // Per shape.
    let _ = writeln!(md, "## Median Sharpe by shape (SYNTHETIC scenarios)\n");
    let mut head = String::from("| row |");
    let mut sep = String::from("|---|");
    for sc in &st.shapes {
        let _ = write!(head, " {} |", sc.id);
        sep.push_str("---:|");
    }
    let _ = writeln!(md, "{head}\n{sep}");
    let mut shape_rows: Vec<String> = vec!["hold-spy".into(), "hold-qqq".into()];
    shape_rows.extend(EW_IDS.iter().map(|s| s.to_string()));
    for kind in ["blend", "template", "consensus"] {
        if let Some(id) = best(kind) {
            shape_rows.push(id);
        }
    }
    for id in &shape_rows {
        if let Some(r) = find(id) {
            let mut l = format!("| `{id}` |");
            for k in 0..st.shapes.len() {
                let _ = write!(
                    l,
                    " {} |",
                    sh(sum_on(r.runs, &st.paths, |p| p.shape == k).sharpe_median)
                );
            }
            let _ = writeln!(md, "{l}");
        }
    }
    for (id, _, set) in groups(st) {
        let mut l = format!("| `{id}` |");
        for k in 0..st.shapes.len() {
            let _ = write!(
                l,
                " {} |",
                sh(group_sum(st, &set, |p| p.shape == k).0.sharpe_median)
            );
        }
        let _ = writeln!(md, "{l}");
    }
    let _ = writeln!(md, "\nPaired difference by shape (survivors' mean Sharpe minus the random 50's, mean over the shape's paths):\n");
    let mut l = String::from("|");
    let mut s2 = String::from("|");
    for sc in &st.shapes {
        let _ = write!(l, " {} |", sc.id);
        s2.push_str("---:|");
    }
    let _ = writeln!(md, "{l}\n{s2}");
    let mut l = String::from("|");
    for k in 0..st.shapes.len() {
        let v: Vec<f64> = d
            .paths
            .iter()
            .map(|p| st.paths[*p])
            .zip(&d.diff)
            .filter(|(p, _)| p.shape == k)
            .map(|(_, x)| *x)
            .collect();
        let _ = write!(l, " {:+.2} |", mean(&v));
    }
    let _ = writeln!(md, "{l}\n");

    // Tests.
    let _ = writeln!(md, "## Survivors vs random: tests (SYNTHETIC scenarios)\n");
    let _ = writeln!(md, "| test | value | 95% interval | p | outside noise |");
    let _ = writeln!(md, "|---|---:|---|---:|---|");
    for (what, b) in [
        (
            "paired path bootstrap, mean Sharpe (survivors - random 50)",
            &d.boot,
        ),
        (
            "paired path bootstrap, equal-weight Sharpe (survivors - random 50)",
            &d.ew_boot,
        ),
    ] {
        let _ = writeln!(
            md,
            "| {what} | {:+.3} | {:+.3} to {:+.3} | {} | {} |",
            b.value,
            b.lo,
            b.hi,
            pval(b.p),
            if clears(b) { "yes" } else { "no" }
        );
    }
    let _ = writeln!(md, "| random-subset test: survivors' mean holdout Sharpe vs random 50-rule subsets | {:.3} | subsets {:.3} to {:.3} (median {:.3}) | {} | {} |", d.subset.0, d.subset.1, d.subset.3, d.subset.2, pval(d.subset.4), if d.subset.4 < 0.05 { "yes" } else { "no" });
    let _ = writeln!(
        md,
        "| the same for the random 50 (sanity check) | {:.3} | subsets {:.3} to {:.3} | {} | {} |",
        d.rand_subset.0,
        d.rand_subset.1,
        d.rand_subset.3,
        pval(d.rand_subset.4),
        if d.rand_subset.4 < 0.05 { "yes" } else { "no" }
    );
    for (what, v) in [
        (
            "Spearman screen vs holdout, survivors + random 50",
            d.rho_100,
        ),
        ("Spearman screen vs holdout, all rules", d.rho_all),
        ("Spearman screen vs holdout, survivors only", d.rho_surv),
        ("Spearman screen vs holdout, random 50 only", d.rho_rand),
    ] {
        let _ = writeln!(md, "| {what} | {} | | | |", sh(v));
    }
    let _ = writeln!(md, "\nThe paths of one shape share its design, and the paths of one seed number share nothing across shapes (each shape draws its own streams), so resampling within shape treats the {} seeds of a shape as independent draws of it; with only {} shapes the interval says nothing about shapes this test does not include.\n", st.seeds, st.shapes.len());

    // Rules.
    let _ = writeln!(
        md,
        "## The survivors and the random 50 (SYNTHETIC scenarios)\n"
    );
    let _ = writeln!(md, "Screen: `generated.csv`'s out-of-sample Sharpe and its percentile among all rules; holdout: median Sharpe over the {n_paths} paths and its percentile. A rule reads entry · filter · sizing · exit · vehicle.\n");
    let _ = writeln!(md, "| set | id | rule | screen Sharpe | screen pct | holdout Sharpe | holdout pct | CAGR median | worst DD | blow-ups |");
    let _ = writeln!(md, "|---|---|---|---:|---:|---:|---:|---:|---:|---:|");
    for r in rows.iter().filter(|r| r.rule.is_some()) {
        let i = r.rule.unwrap_or(0);
        let s = all(r);
        let _ = writeln!(
            md,
            "| {} | {} | {} | {} | {:.0} | {} | {:.0} | {} | {} | {}/{} |",
            r.kind,
            r.id,
            cut(&md_label(&r.label), 70),
            sh(st.screen.get(i).copied().unwrap_or(f64::NAN)),
            d.screen_pct[i],
            sh(d.h[i]),
            d.h_pct[i],
            pct(s.cagr_median),
            pc(s.worst_dd),
            s.blowups,
            s.paths
        );
    }
    let errs: Vec<String> = st
        .rows
        .iter()
        .zip(&st.row_errors)
        .map(|(r, e)| (r.id.clone(), e))
        .chain(
            st.rules
                .iter()
                .zip(&st.rule_errors)
                .map(|(r, e)| (r.id.clone(), e)),
        )
        .filter(|(_, e)| e.0 > 0)
        .map(|(id, e)| {
            format!(
                "`{id}` ({} errors: {})",
                e.0,
                e.1.clone().unwrap_or_default()
            )
        })
        .collect();
    if !errs.is_empty() {
        let _ = writeln!(
            md,
            "\nRows with errors (SYNTHETIC scenarios, left out of their sets): {}.",
            cut(&errs.join("; "), 2000)
        );
    }
    let _ = writeln!(md, "\nChart: `docs/lab/report/gen_holdout.svg` (left: screen vs holdout Sharpe for the survivors and the random 50, with the median holdout Sharpe of all rules by screen decile; right: median holdout Sharpe with the 10th-90th percentile range for the main rows).");
    md
}

// ------------------------------------------------------------------ main

/// `bm-lab generate --holdout`: the holdout run, then `holdout.csv`, `holdout.md` in `out` and
/// the chart at `chart`.
pub fn main(
    out: &Path,
    chart: &Path,
    first: u64,
    seeds: u64,
    threads: usize,
    command: &str,
) -> Result<(), String> {
    let clock = Instant::now();
    let read = |f: &str| {
        std::fs::read_to_string(out.join(f))
            .map_err(|e| format!("read {}: {e}", out.join(f).display()))
    };
    let survivors = read_survivors(&read("survivors.csv")?)?;
    let decor = decor_from_blends(&read("blends.csv")?, &survivors)?;
    let screen_by_id = screen_sharpe(&read("generated.csv")?)?;
    let rules = rules();
    let surv = survivor_columns(&survivors, &rules)?;
    let rand = draw(rules.len(), RANDOM_N, RANDOM_SEED);
    let screen: Vec<f64> = rules
        .iter()
        .map(|r| screen_by_id.get(&r.id).copied().unwrap_or(f64::NAN))
        .collect();
    let missing = screen.iter().filter(|x| x.is_nan()).count();
    if missing > 0 {
        eprintln!("holdout: {missing} rules have no screen Sharpe in generated.csv");
    }
    let rows = base_rows(&survivors, &decor)?;
    if seeds > NEW_OFFSET {
        return Err(format!(
            "--holdout-seeds {seeds} would run the round-19 seeds into the round-20 range (at most {NEW_OFFSET})"
        ));
    }
    let fam: Vec<&str> = survivors.iter().map(|s| s.family).collect();
    let pools = crate::holdout_pools::pools(&surv, &fam, rules.len());
    let specs = main_shapes(first);
    eprintln!(
        "holdout: {} rows + {} rules + {} pools on {} shapes x {seeds} seeds (from {first} and {}), then the noise check on {} shapes, {threads} threads",
        rows.len(),
        rules.len(),
        pools.len(),
        specs.len(),
        first + NEW_OFFSET,
        shapes().len()
    );
    let mut st = run(
        specs,
        seeds,
        rows.clone(),
        rules.clone(),
        surv.clone(),
        rand.clone(),
        pools.clone(),
        threads,
    );
    st.survivors = survivors.clone();
    st.screen = screen.clone();
    let mut noise = run(
        noise_shapes(first),
        seeds,
        rows,
        rules,
        surv,
        rand,
        pools,
        threads,
    );
    noise.survivors = survivors;
    noise.screen = screen;
    st.secs = clock.elapsed().as_secs_f64();
    noise.secs = st.secs;
    let d = derive(&st);
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let text = csv(&st, &d, Some(&noise));
    write(&out.join("holdout.csv"), &text)?;
    write(
        &out.join("holdout.md"),
        &markdown(&st, &d, Some(&noise), command),
    )?;
    let src = out.join("holdout.csv").display().to_string();
    let svg = crate::holdout_charts::holdout_chart(&text, &src)?;
    let pools_svg = crate::holdout_charts::pools_chart(&text, &src)?;
    if let Some(dir) = chart.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    }
    write(chart, &svg)?;
    let pools_chart = chart.with_file_name(POOLS_CHART);
    write(&pools_chart, &pools_svg)?;
    let r19 = derive_on(&st, SET_R19);
    println!(
        "holdout (SYNTHETIC): survivors - random 50 mean Sharpe {:+.3} (95% {:+.3} to {:+.3}, p {}) on all {} shapes, {:+.3} on the round-19 shapes; subset test p {}; Spearman screen vs holdout {:.2} (100 rules), {:.2} (all)",
        d.boot.value,
        d.boot.lo,
        d.boot.hi,
        pval(d.boot.p),
        st.shapes.len(),
        r19.boot.value,
        pval(d.subset.4),
        d.rho_100,
        d.rho_all
    );
    eprintln!(
        "wrote {}/{{holdout.csv,holdout.md}}, {} and {} in {:.0} s",
        out.display(),
        chart.display(),
        pools_chart.display(),
        clock.elapsed().as_secs_f64()
    );
    Ok(())
}

/// File name of the pool-size chart, next to `gen_holdout.svg`.
pub const POOLS_CHART: &str = "gen_holdout_pools.svg";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_new_fixed_and_jittered_deterministically() {
        let s = shapes();
        assert_eq!(s.len(), 7);
        let old: BTreeSet<&str> = crate::stress::scenarios()
            .iter()
            .chain(crate::stress_unseen::scenarios().iter())
            .map(|x| x.id)
            .chain([crate::generated_robust::CHAIN_ID])
            .collect();
        let ids: BTreeSet<&str> = s.iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), 7);
        assert!(ids.is_disjoint(&old), "a holdout shape reuses an id");
        for sc in &s {
            assert!(sc.phases.iter().all(|p| p.days >= 5));
            let a = variant(sc, HOLDOUT_SEED);
            let b = variant(sc, HOLDOUT_SEED);
            assert_eq!(format!("{:?}", a.phases), format!("{:?}", b.phases));
            let c = variant(sc, HOLDOUT_SEED + 1);
            assert_ne!(format!("{:?}", a.phases), format!("{:?}", c.phases));
            for (p, q) in sc.phases.iter().zip(&a.phases) {
                let l = q.days as f64 / p.days as f64;
                assert!((0.79..1.21).contains(&l), "{} {l}", sc.id);
                if p.market.abs() > 1e-9 {
                    let j = (1.0 + q.market).ln() / (1.0 + p.market).ln();
                    assert!((0.79..1.21).contains(&j), "{} {j}", sc.id);
                }
                assert_eq!((p.vol, p.tnx, p.irx), (q.vol, q.tnx, q.irx));
            }
        }
        // The sideways decade and the trend flip end flat before jitter.
        let net = |sc: &Scenario| sc.phases.iter().map(|p| (1.0 + p.market).ln()).sum::<f64>();
        assert!(net(&s[0]).abs() < 1e-9);
        assert!(net(&s[6]).abs() < 0.01);
        assert!(net(&s[5]) < -1.0, "Japan-style decline");
        // A world of a holdout path is the same twice.
        let sc = variant(&s[2], HOLDOUT_SEED);
        let w1 = generate(&sc, HOLDOUT_SEED, &[]);
        let w2 = generate(&sc, HOLDOUT_SEED, &[]);
        let close = |w: &World| w.bars["SPY"].iter().map(|b| b.close).collect::<Vec<f64>>();
        assert_eq!(close(&w1), close(&w2));
        assert!(close(&w1).iter().all(|x| x.is_finite() && *x > 0.0));
    }

    #[test]
    fn new_shapes_are_new_grouped_and_roughened_deterministically() {
        let old: BTreeSet<&str> = crate::stress::scenarios()
            .iter()
            .chain(crate::stress_unseen::scenarios().iter())
            .chain(shapes().iter())
            .map(|x| x.id)
            .chain([crate::generated_robust::CHAIN_ID])
            .collect();
        let new = new_shapes();
        assert_eq!(new.len(), 5);
        let ids: BTreeSet<&str> = new.iter().map(|x| x.id).collect();
        assert_eq!(ids.len(), 5);
        assert!(ids.is_disjoint(&old), "a round-20 shape reuses an id");
        // Groups by design agree with the market factor's net move a year.
        let yearly = |sc: &Scenario| {
            let days: usize = sc.phases.iter().map(|p| p.days).sum();
            sc.phases.iter().map(|p| (1.0 + p.market).ln()).sum::<f64>() * 252.0 / days as f64
        };
        for sc in shapes().iter().chain(&new) {
            let y = yearly(sc);
            match shape_group(sc.id) {
                "rising" => assert!(y > 0.05, "{} {y}", sc.id),
                "flat" => assert!(y.abs() < 0.01, "{} {y}", sc.id),
                "falling" => assert!(y < -0.01, "{} {y}", sc.id),
                g => panic!("{} has group {g}", sc.id),
            }
            assert_eq!(shape_group(noisy_id(sc.id)), shape_group(sc.id));
        }
        let rising = shapes()
            .iter()
            .chain(&new)
            .filter(|s| shape_group(s.id) == "rising")
            .count();
        assert_eq!(rising, 6, "6 rising shapes of 12");
        // The round-19 paths are untouched: no noise means the round-19 variant.
        for sc in &shapes() {
            let a = path_scenario(sc, HOLDOUT_SEED, false);
            assert_eq!(
                format!("{:?}", a.phases),
                format!("{:?}", variant(sc, HOLDOUT_SEED).phases)
            );
        }
        // The noise keeps each phase's length, total moves, average variance and end levels.
        for sc in &new {
            let v = variant(sc, NEW_SEED);
            let r = roughen(&v, NEW_SEED);
            assert_eq!(
                format!("{:?}", r.phases),
                format!("{:?}", roughen(&v, NEW_SEED).phases)
            );
            assert_ne!(
                format!("{:?}", r.phases),
                format!("{:?}", roughen(&v, NEW_SEED + 1).phases)
            );
            assert!(r.phases.len() > v.phases.len(), "{}", sc.id);
            let mut at = 0;
            for p in &v.phases {
                let mut days = 0;
                let (mut lm, mut lt, mut var) = (0.0, 0.0, 0.0);
                let mut last = None;
                while days < p.days {
                    let q = &r.phases[at];
                    assert_eq!(q.name, p.name);
                    assert!(q.days >= CHUNK_MIN.min(p.days), "{} {}", sc.id, q.days);
                    days += q.days;
                    lm += (1.0 + q.market).ln();
                    lt += (1.0 + q.tech).ln();
                    var += q.days as f64 * (q.vol / p.vol).powi(2);
                    last = Some(q);
                    at += 1;
                }
                assert_eq!(days, p.days);
                assert!((lm - (1.0 + p.market).ln()).abs() < 1e-9, "{}", sc.id);
                assert!((lt - (1.0 + p.tech).ln()).abs() < 1e-9, "{}", sc.id);
                assert!((var / p.days as f64 - 1.0).abs() < 1e-9, "{}", sc.id);
                let q = last.unwrap();
                assert!((q.tnx - p.tnx).abs() < 1e-12 && (q.spread - p.spread).abs() < 1e-12);
            }
            assert_eq!(at, r.phases.len());
            let w = generate(&r, NEW_SEED, &[]);
            assert!(w.bars["SPY"]
                .iter()
                .all(|b| b.close.is_finite() && b.close > 0.0));
        }
        // The main run is the 7 round-19 shapes on the round-19 seeds, then the 5 new ones.
        let m = main_shapes(HOLDOUT_SEED);
        assert_eq!(m.len(), 12);
        assert!(m[..7]
            .iter()
            .all(|x| !x.rough && x.first == HOLDOUT_SEED && x.set == SET_R19));
        assert!(m[7..]
            .iter()
            .all(|x| x.rough && x.first == NEW_SEED && x.set == SET_NEW));
        let n = noise_shapes(HOLDOUT_SEED);
        assert!(n
            .iter()
            .all(|x| x.rough && x.first == NEW_SEED && x.sc.id.ends_with(NOISY)));
    }

    /// Annualised vol of daily log returns, max drawdown of closes, and daily log returns.
    fn fund_stats(w: &World, s: &str) -> (f64, f64, Vec<f64>) {
        let c: Vec<f64> = w.bars[s][w.start..].iter().map(|b| b.close).collect();
        let r: Vec<f64> = c.windows(2).map(|x| (x[1] / x[0]).ln()).collect();
        let m = r.iter().sum::<f64>() / r.len() as f64;
        let var = r.iter().map(|x| (x - m).powi(2)).sum::<f64>() / r.len() as f64;
        let (mut peak, mut dd) = (0.0f64, 0.0f64);
        for x in &c {
            peak = peak.max(*x);
            dd = dd.max(1.0 - x / peak);
        }
        ((var * 252.0).sqrt(), dd, r)
    }

    fn corr(a: &[f64], b: &[f64]) -> f64 {
        let n = a.len() as f64;
        let (ma, mb) = (a.iter().sum::<f64>() / n, b.iter().sum::<f64>() / n);
        let cov: f64 = a.iter().zip(b).map(|(x, y)| (x - ma) * (y - mb)).sum();
        let va: f64 = a.iter().map(|x| (x - ma).powi(2)).sum();
        let vb: f64 = b.iter().map(|y| (y - mb).powi(2)).sum();
        cov / (va * vb).sqrt()
    }

    /// Round 21: every fund a rotation rule trades stays in a plausible band on every holdout
    /// shape (SYNTHETIC): annual vol near its real range, correlations with SPY of the right
    /// sign and size, bonds and gold never routinely wiped out, and no fund losing 90% on a
    /// typical path. Only the designed collapses (1929- and Japan-style) take equities near it.
    /// Pinned own noise (before round 21) passed these too: the bands guard the generator's
    /// settings, the reversal test in `stress` guards the pinning.
    #[test]
    fn holdout_funds_stay_in_realistic_bands() {
        // (fund, vol low, vol high, median drawdown cap): vol is the mean over a shape's paths.
        let bands: [(&str, f64, f64, f64); 9] = [
            ("SPY", 0.08, 0.32, 0.88),
            ("IWM", 0.10, 0.40, 0.90),
            ("EFA", 0.09, 0.30, 0.88),
            ("EEM", 0.12, 0.40, 0.92),
            ("VNQ", 0.10, 0.36, 0.90),
            ("TLT", 0.08, 0.18, 0.45),
            ("IEF", 0.03, 0.08, 0.18),
            ("GLD", 0.10, 0.21, 0.55),
            ("DBC", 0.12, 0.26, 0.70),
        ];
        let need: Vec<String> = bands.iter().map(|b| b.0.to_string()).collect();
        let seeds = 4;
        for spec in main_shapes(HOLDOUT_SEED) {
            let id = spec.sc.id;
            // Worst drawdown cap on any path: three-quarters in rising and flat markets, 90% in
            // the falling ones and 97% in the designed collapses (1929- and Japan-style).
            let worst_cap = match (id, shape_group(id)) {
                ("meltup_collapse" | "japan_decline", _) => 0.97,
                (_, "falling") => 0.9,
                _ => 0.75,
            };
            let mut vol = vec![0.0; bands.len()];
            let mut dds = vec![Vec::new(); bands.len()];
            let mut cs = [0.0; 4];
            for k in 0..seeds {
                let seed = spec.first + k;
                let w = generate(&path_scenario(&spec.sc, seed, spec.rough), seed, &need);
                let st: Vec<(f64, f64, Vec<f64>)> =
                    bands.iter().map(|b| fund_stats(&w, b.0)).collect();
                for (j, (v, dd, _)) in st.iter().enumerate() {
                    vol[j] += v / seeds as f64;
                    dds[j].push(*dd);
                }
                let spy = &st[0].2;
                for (c, j) in cs.iter_mut().zip([2, 3, 5, 7]) {
                    *c += corr(spy, &st[j].2) / seeds as f64;
                }
            }
            // `cargo test -p bm-lab holdout_funds -- --nocapture` prints the table.
            let mut line = format!("{id:18}");
            for (j, (s, lo, hi, cap)) in bands.iter().enumerate() {
                assert!((*lo..*hi).contains(&vol[j]), "{id} {s} vol {:.3}", vol[j]);
                dds[j].sort_by(f64::total_cmp);
                let _ = write!(
                    line,
                    " {s} vol {:.0}% dd {:.0}-{:.0}%",
                    vol[j] * 100.0,
                    dds[j][0] * 100.0,
                    dds[j][seeds as usize - 1] * 100.0
                );
                let med = (dds[j][1] + dds[j][2]) / 2.0;
                assert!(med < *cap, "{id} {s} median drawdown {med:.3}");
                let worst = dds[j][dds[j].len() - 1];
                assert!(worst < worst_cap, "{id} {s} worst drawdown {worst:.3}");
            }
            let [efa, eem, tlt, gld] = cs;
            println!("{line} | corr SPY: EFA {efa:.2} EEM {eem:.2} TLT {tlt:.2} GLD {gld:.2}");
            assert!((0.6..0.97).contains(&efa), "{id} SPY-EFA {efa:.2}");
            assert!((0.5..0.95).contains(&eem), "{id} SPY-EEM {eem:.2}");
            assert!((-0.6..0.4).contains(&tlt), "{id} SPY-TLT {tlt:.2}");
            assert!((-0.3..0.4).contains(&gld), "{id} SPY-GLD {gld:.2}");
        }
    }

    /// Round 21: on holdout paths (SYNTHETIC) a rotation rule's equity only ever moves as a
    /// long-only, at most fully invested mix of its funds and cash would. From one close to the
    /// next its growth lies between the worst and best fund's (or cash's) close-to-open move
    /// times the worst and best open-to-close move, less the slippage of a full turnover: no
    /// leverage, no position left open by a switch, no fund priced at zero.
    #[test]
    fn rotation_rules_move_like_an_unlevered_mix_of_their_funds_on_holdout_paths() {
        let specs: Vec<bm_backtest::GenSpec> = bm_backtest::generated_specs()
            .into_iter()
            .filter(|s| s.entry.is_rotation())
            .collect();
        assert_eq!(specs.len(), 954);
        let mut need: BTreeSet<String> = ["^IRX".to_string()].into();
        for s in &specs {
            need.extend(s.symbols());
        }
        let need: Vec<String> = need.into_iter().collect();
        let picks = ["meltup_collapse", "whipsaw_bull", "rotation_led"];
        let mut runs = 0;
        for spec in main_shapes(HOLDOUT_SEED)
            .into_iter()
            .filter(|s| picks.contains(&s.sc.id))
        {
            let seed = spec.first;
            let w = generate(&path_scenario(&spec.sc, seed, spec.rough), seed, &need);
            let irx = &w.bars["^IRX"];
            for s in specs.iter().step_by(9) {
                let req = bm_backtest::BacktestRequest {
                    strategy: s.id(),
                    start: Some(w.t[w.start]),
                    ..bm_backtest::BacktestRequest::default()
                };
                let res = bm_backtest::run(&req, &w.bars).unwrap();
                let slip = 2.0 * req.slippage_bps / 1e4 + 1e-9;
                let syms = s.symbols();
                for k in 1..res.t.len() {
                    let i = w.start + k;
                    assert_eq!(w.t[i], res.t[k]);
                    let cash = 1.0 + irx[i - 1].close / 100.0 / 252.0;
                    let (mut glo, mut ghi, mut hlo, mut hhi) = (1.0f64, cash, 1.0f64, 1.0f64);
                    for f in &syms {
                        let (p, b) = (&w.bars[f][i - 1], &w.bars[f][i]);
                        assert!(b.open > 0.0 && b.close > 0.0, "{f} bar {i}");
                        let (g, h) = (b.open / p.close, b.close / b.open);
                        (glo, ghi) = (glo.min(g), ghi.max(g));
                        (hlo, hhi) = (hlo.min(h), hhi.max(h));
                    }
                    let got = res.equity[k] / res.equity[k - 1];
                    let (lo, hi) = (glo * hlo * (1.0 - slip), ghi * hhi * (1.0 + 1e-9));
                    assert!(
                        (lo..=hi).contains(&got),
                        "{} on {} bar {i}: {got} outside {lo}..{hi}",
                        s.label(),
                        spec.sc.id
                    );
                }
                assert!(res.metrics.exposure <= 1.0);
                runs += 1;
            }
        }
        assert_eq!(runs, 3 * specs.len().div_ceil(9));
    }

    fn noisy_id(id: &str) -> &'static str {
        Box::leak(format!("{id}{NOISY}").into_boxed_str())
    }

    #[test]
    fn draws_ranks_and_tests_behave() {
        let a = draw(5243, 50, RANDOM_SEED);
        assert_eq!(a, draw(5243, 50, RANDOM_SEED));
        assert_eq!(a.len(), 50);
        assert_eq!(a.iter().collect::<BTreeSet<_>>().len(), 50);
        assert!(a.iter().all(|i| *i < 5243));
        assert_ne!(a, draw(5243, 50, RANDOM_SEED + 1));
        assert_eq!(draw(3, 5, 1), vec![0, 1, 2]);

        assert!((spearman(&[1.0, 2.0, 3.0, 4.0], &[10.0, 20.0, 30.0, 40.0]) - 1.0).abs() < 1e-12);
        assert!((spearman(&[1.0, 2.0, 3.0, 4.0], &[4.0, 3.0, 2.0, 1.0]) + 1.0).abs() < 1e-12);
        assert!(spearman(&[1.0, 2.0], &[1.0, 2.0]).is_nan());
        assert_eq!(ranks(&[3.0, 1.0, 3.0]), vec![2.5, 1.0, 2.5]);
        assert_eq!(pct_ranks(&[1.0, f64::NAN, 3.0])[2], 100.0);

        // A clear positive difference clears noise; a zero-centred one does not.
        let shape = vec![0, 0, 0, 1, 1, 1];
        let b = paired_bootstrap(&[0.2, 0.3, 0.25, 0.1, 0.15, 0.2], &shape, 2000, 7);
        assert!(b.lo > 0.0 && b.p < 0.01, "{b:?}");
        assert!((b.value - 0.2).abs() < 1e-12);
        let b = paired_bootstrap(&[0.2, -0.2, 0.1, -0.1, 0.05, -0.05], &shape, 2000, 7);
        assert!(b.lo < 0.0 && b.hi > 0.0 && b.p > 0.2, "{b:?}");

        // The best five of 100 beat random subsets; five from the middle do not.
        let h: Vec<f64> = (0..100).map(|i| i as f64 / 100.0).collect();
        let top: Vec<usize> = (95..100).collect();
        assert!(subset_test(&h, &top, 2000, 1).4 < 0.01);
        let mid: Vec<usize> = (47..52).collect();
        assert!(subset_test(&h, &mid, 2000, 1).4 > 0.2);

        // Equal weight: two rules, one doubles and one flat, traded back every REBALANCE bars.
        let n = 3 * REBALANCE + 1;
        let up: Vec<f64> = (0..n)
            .map(|k| 2f64.powf(k as f64 / REBALANCE as f64))
            .collect();
        let flat = vec![1.0; n];
        let (ru, rf) = (relative(&up, 0).unwrap(), relative(&flat, 0).unwrap());
        let sum: Vec<f64> = ru.iter().zip(&rf).map(|(a, b)| a + b).collect();
        let eq = ew_curve(&sum, 2, 0, n);
        // Each period: half grows x2, half flat -> x1.5.
        assert!((eq[REBALANCE] - 1.5).abs() < 1e-9, "{}", eq[REBALANCE]);
        assert!((eq[3 * REBALANCE] - 1.5f64.powi(3)).abs() < 1e-9);
        assert!(relative(&[1.0, f64::NAN, 2.0], 0).is_none());

        // Screen cuts: the best n by screen, then the bottom half.
        let screen: Vec<f64> = (0..2000).map(|i| i as f64).collect();
        let h: Vec<f64> = (0..2000).map(|i| -(i as f64)).collect();
        let t = screen_tops(&screen, &h);
        assert_eq!(t.len(), SCREEN_TOPS.len() + 1);
        assert_eq!(t[0], (50, -1974.5));
        assert_eq!(t[t.len() - 1], (1000, -499.5));
    }

    #[test]
    fn a_tiny_holdout_runs_and_is_labelled() {
        let ids = ["gen_0028", "gen_0346", "gen_0029", "gen_0001", "gen_0002"];
        let rules: Vec<WfRule> = ids
            .iter()
            .map(|id| {
                let s = bm_backtest::generated_spec(id).unwrap();
                WfRule {
                    id: s.id(),
                    label: s.label(),
                    family: bm_blend::family(id),
                }
            })
            .collect();
        let survivors: Vec<Survivor> = rules[..3]
            .iter()
            .map(|r| Survivor {
                id: r.id.clone(),
                label: r.label.clone(),
                entry: String::new(),
                family: r.family,
                oos_sharpe: 0.5,
            })
            .collect();
        let rows: Vec<RowDef> = base_rows(&survivors, &[0, 2])
            .unwrap()
            .into_iter()
            .filter(|r| {
                matches!(r.kind, "reference" | "consensus")
                    || r.id == "gen-decorrelated"
                    || r.id == "crash-aware-core-and-satellite-60-40"
            })
            .collect();
        assert!(rows.iter().any(|r| r.id == "consensus_slow"));
        assert!(rows.iter().any(|r| r.id == "consensus_itm_calls"));
        let sh: Vec<ShapeRun> = main_shapes(HOLDOUT_SEED)
            .into_iter()
            .filter(|s| s.sc.id == "whipsaw_bull" || s.sc.id == "low_vol_grind")
            .collect();
        let pools = crate::holdout_pools::pools(&[0, 1, 2], &["trend", "trend", "momentum"], 5);
        let mut st = run(sh, 1, rows, rules, vec![0, 1, 2], vec![2, 3], pools, 2);
        st.survivors = survivors;
        st.screen = vec![0.6, 0.5, 0.4, 0.1, f64::NAN];
        assert_eq!(st.paths.len(), 2);
        assert!(st
            .row_runs
            .iter()
            .all(|r| r.len() == 2 && r.iter().all(Option::is_some)));
        assert!(st.rule_runs.iter().all(|r| r.iter().all(Option::is_some)));
        assert!(st.ew.iter().all(|e| e.iter().all(Option::is_some)));
        // The equal weight of one rule is that rule.
        let one = run(
            main_shapes(HOLDOUT_SEED)
                .into_iter()
                .filter(|s| s.sc.id == "trend_flip_yearly")
                .collect(),
            1,
            Vec::new(),
            st.rules[..1].to_vec(),
            vec![0],
            vec![0],
            crate::holdout_pools::pools(&[0], &["trend"], 1),
            1,
        );
        let (a, b) = (one.ew[2][0].unwrap(), one.rule_runs[0][0].unwrap());
        // Trading back to equal weight with one rule changes nothing.
        assert!(
            (a.sharpe - b.sharpe).abs() < 1e-9,
            "{} {}",
            a.sharpe,
            b.sharpe
        );
        assert!((a.cagr - b.cagr).abs() < 1e-9);
        // A pool of one rule is that rule too.
        let q = one
            .pools
            .iter()
            .position(|p| p.kind == "top" && p.k == 1)
            .unwrap();
        assert!((one.pool_runs[q][0].unwrap().sharpe - b.sharpe).abs() < 1e-9);
        let d = derive(&st);
        assert_eq!(d.h.len(), 5);
        assert!(d.boot.n == 2);
        assert_eq!(derive_on(&st, SET_R19).boot.n, 1);
        assert_eq!(derive_on(&st, "rising").boot.n, 2);
        assert_eq!(derive_on(&st, "falling").boot.n, 0);
        let noise = run(
            noise_shapes(HOLDOUT_SEED)
                .into_iter()
                .filter(|s| s.sc.id == "whipsaw_bull_noisy")
                .collect(),
            1,
            st.rows.clone(),
            st.rules.clone(),
            st.surv.clone(),
            st.rand.clone(),
            st.pools.clone(),
            2,
        );
        let text = csv(&st, &d, Some(&noise));
        assert!(text.starts_with("# SYNTHETIC"));
        let t = Table::parse(&text);
        assert_eq!(t.header.len(), CSV_COLUMNS.len());
        assert!(t.rows.iter().all(|r| r.len() == CSV_COLUMNS.len()));
        for kind in [
            "reference",
            "ew",
            "survivor",
            "random",
            "consensus",
            "group",
        ] {
            assert!(
                t.rows
                    .iter()
                    .any(|r| t.get(r, "part") == "row" && t.get(r, "kind") == kind),
                "{kind}"
            );
        }
        assert!(t.rows.iter().any(|r| t.get(r, "kind") == "survivor+random"));
        for part in ["set", "pool", "pool_test"] {
            assert!(t.rows.iter().any(|r| t.get(r, "part") == part), "{part}");
        }
        for set in ["all", SET_R19, SET_NEW, "rising", SET_NOISE] {
            assert!(
                t.rows
                    .iter()
                    .any(|r| t.get(r, "part") == "pool" && t.get(r, "shape") == set),
                "{set}"
            );
        }
        // Round 22's capture lines: every row over the path sets, SPY capturing itself.
        let spy_all = t
            .rows
            .iter()
            .find(|r| {
                t.get(r, "part") == "capture"
                    && t.get(r, "row") == "hold-spy"
                    && t.get(r, "shape") == "all"
            })
            .expect("SPY's capture line");
        for (col, want) in [
            ("exposure", 1.0),
            ("up_capture", 1.0),
            ("down_capture", 1.0),
            ("beta", 1.0),
        ] {
            let v: f64 = t.get(spy_all, col).parse().unwrap();
            assert!((v - want).abs() < 0.02, "{col} {v}");
        }
        assert!(t
            .rows
            .iter()
            .any(|r| t.get(r, "part") == "capture" && t.get(r, "row") == "ew-survivors"));
        let md = markdown(&st, &d, Some(&noise), "test");
        assert!(md.contains("## Exposure and capture vs SPY (SYNTHETIC scenarios)"));
        assert!(md.contains("## Pool size (SYNTHETIC scenarios)"));
        assert!(md.contains("## By shape group (SYNTHETIC scenarios)"));
        for l in md.lines().filter(|l| l.starts_with('#')) {
            assert!(l.contains("SYNTHETIC"), "header without SYNTHETIC: {l}");
        }
        assert!(md.contains("nothing may select on it"));
        let svg = crate::holdout_charts::holdout_chart(&text, "holdout.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
        let svg = crate::holdout_charts::pools_chart(&text, "holdout.csv").unwrap();
        assert!(svg.contains("SYNTHETIC"));
    }
}
