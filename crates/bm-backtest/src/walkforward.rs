//! Rolling walk-forward selection over precomputed equity curves.
//!
//! Every config is backtested once over the whole history (indicators warmed up, one fixed
//! calendar). For each fold the config with the best in-sample score is picked from the
//! in-sample window only, and only its out-of-sample returns are kept. Stitching the kept
//! returns gives the out-of-sample curve. A config's state at a fold boundary is the one it
//! would have had running continuously, so switching costs between folds are not charged.

use crate::stats::{stats, Score, Stats};

pub const YEAR: f64 = 365.25 * 86_400.0;

/// Half-open ranges of return indices (`r[k]` is the move from bar k to k+1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fold {
    pub is: (usize, usize),
    pub oos: (usize, usize),
}

/// One config's run over the full calendar.
pub struct Curve {
    pub r: Vec<f64>,
    /// Entry timestamps of its trades (closed or open at the end).
    pub entries: Vec<i64>,
}

/// Rolling folds: `is_years` in-sample, then `oos_years` out-of-sample, stepping by
/// `oos_years`. A final out-of-sample window shorter than half a step is dropped.
pub fn folds(t: &[i64], is_years: f64, oos_years: f64) -> Vec<Fold> {
    let n = t.len();
    let mut out = Vec::new();
    if n < 3 {
        return out;
    }
    let idx = |ts: f64| t.partition_point(|x| (*x as f64) < ts).min(n - 1);
    let t0 = t[0] as f64;
    let tend = t[n - 1] as f64;
    for k in 0.. {
        let is_start = t0 + k as f64 * oos_years * YEAR;
        let oos_start = is_start + is_years * YEAR;
        let oos_end = (oos_start + oos_years * YEAR).min(tend);
        if oos_end - oos_start < 0.5 * oos_years * YEAR {
            break;
        }
        let f = Fold {
            is: (idx(is_start), idx(oos_start)),
            oos: (idx(oos_start), idx(oos_end)),
        };
        if f.is.0 < f.is.1 && f.oos.0 < f.oos.1 {
            out.push(f);
        }
    }
    out
}

fn days(t: &[i64], (a, b): (usize, usize)) -> f64 {
    (t[b] - t[a]) as f64 / 86_400.0
}

pub fn window_stats(r: &[f64], rf: &[f64], t: &[i64], w: (usize, usize)) -> Stats {
    stats(&r[w.0..w.1], &rf[w.0..w.1], days(t, w))
}

#[derive(Debug, Clone)]
pub struct FoldRecord {
    pub chosen: usize,
    pub is_score: f64,
    pub oos_score: f64,
    pub oos_ret: f64,
    pub bench_ret: f64,
    pub default_ret: f64,
    pub oos_trades: usize,
}

/// Stitched out-of-sample returns of one series across folds.
#[derive(Debug, Clone, Default)]
pub struct Stitched {
    pub r: Vec<f64>,
    pub rf: Vec<f64>,
    pub days: f64,
}

impl Stitched {
    fn push(&mut self, r: &[f64], rf: &[f64], d: f64) {
        self.r.extend_from_slice(r);
        self.rf.extend_from_slice(rf);
        self.days += d;
    }
    pub fn stats(&self) -> Stats {
        stats(&self.r, &self.rf, self.days)
    }
}

pub struct WfOut {
    pub folds: Vec<FoldRecord>,
    pub chosen: Stitched,
    pub default: Stitched,
    pub bench: Stitched,
}

/// Config 0 must be the strategy default; it also wins ties.
pub fn walk_forward(
    curves: &[Curve],
    bench: &[f64],
    rf: &[f64],
    t: &[i64],
    folds: &[Fold],
    score: Score,
) -> WfOut {
    let mut out = WfOut {
        folds: Vec::new(),
        chosen: Stitched::default(),
        default: Stitched::default(),
        bench: Stitched::default(),
    };
    for f in folds {
        let mut best = (0usize, f64::NEG_INFINITY);
        for (i, c) in curves.iter().enumerate() {
            let s = score.of(&window_stats(&c.r, rf, t, f.is));
            if s > best.1 + 1e-12 {
                best = (i, s);
            }
        }
        let pick = &curves[best.0];
        let (a, b) = f.oos;
        let d = days(t, f.oos);
        let ps = window_stats(&pick.r, rf, t, f.oos);
        let ds = window_stats(&curves[0].r, rf, t, f.oos);
        let bs = window_stats(bench, rf, t, f.oos);
        out.folds.push(FoldRecord {
            chosen: best.0,
            is_score: best.1,
            oos_score: score.of(&ps),
            oos_ret: ps.total,
            bench_ret: bs.total,
            default_ret: ds.total,
            oos_trades: pick
                .entries
                .iter()
                .filter(|e| **e >= t[a] && **e < t[b])
                .count(),
        });
        out.chosen.push(&pick.r[a..b], &rf[a..b], d);
        out.default.push(&curves[0].r[a..b], &rf[a..b], d);
        out.bench.push(&bench[a..b], &rf[a..b], d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cal(years: f64) -> Vec<i64> {
        (0..(years * 252.0) as i64)
            .map(|i| i * 86_400 * 365 / 252)
            .collect()
    }

    #[test]
    fn folds_roll_without_overlap_between_is_and_oos() {
        let t = cal(8.0);
        let fs = folds(&t, 3.0, 1.0);
        assert!(fs.len() >= 4);
        for f in &fs {
            assert_eq!(f.is.1, f.oos.0, "oos starts where is ends");
            assert!(f.is.0 < f.is.1 && f.oos.0 < f.oos.1);
        }
        for w in fs.windows(2) {
            assert!(w[1].oos.0 >= w[0].oos.1 - 1, "oos windows do not overlap");
        }
    }

    #[test]
    fn selection_uses_in_sample_only() {
        // Config 1 is great in-sample (first 3y) and terrible out-of-sample: the walk-forward
        // must still pick it in-sample and report the bad OOS result.
        let t = cal(5.0);
        let n = t.len() - 1;
        let split = (3.0 * 252.0) as usize;
        let wiggle = |k: usize| if k.is_multiple_of(2) { 0.002 } else { -0.001 };
        let flat: Vec<f64> = (0..n).map(wiggle).collect();
        let trap: Vec<f64> = (0..n)
            .map(|k| match (k < split, k.is_multiple_of(2)) {
                (true, true) => 0.004,
                (true, false) => -0.001,
                _ => -0.01,
            })
            .collect();
        let curves = vec![
            Curve {
                r: flat,
                entries: vec![],
            },
            Curve {
                r: trap,
                entries: vec![],
            },
        ];
        let rf = vec![0.0; n];
        let bench = vec![0.0; n];
        let fs = folds(&t, 3.0, 1.0);
        let wf = walk_forward(&curves, &bench, &rf, &t, &fs[..1], Score::Sharpe);
        assert_eq!(wf.folds[0].chosen, 1);
        assert!(wf.folds[0].oos_ret < -0.5, "trap loses out of sample");
        assert!(wf.folds[0].default_ret > 0.0);
    }
}
