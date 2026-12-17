//! Correlation clustering and the effective number of bets.
//!
//! Strategies built from the same catalog on the same symbols are often near-copies: ten
//! variants of one QQQ trend rule are one bet, not ten. [`groups`] clusters return series by
//! correlation (average linkage on the distance `sqrt((1 - rho) / 2)`, cut where the average
//! correlation between two clusters falls below a threshold), so a weighting can give each
//! cluster one risk budget ([`crate::WeightMode::Cluster`]) and the search can keep one member
//! per cluster. [`effective_bets`] reports how many independent bets a split really holds
//! (Meucci 2009: the exponential of the entropy of the split's variance across its uncorrelated
//! principal portfolios), N for N uncorrelated sleeves of equal risk, 1 for N copies of one.
//!
//! Everything here is deterministic: ties go to the lowest indices, and no input order other
//! than the indices given changes a result.

/// Correlation at or above which [`crate::WeightMode::Cluster`] puts two sleeves (on average,
/// two clusters) in one cluster.
pub const CLUSTER_CORR: f64 = 0.7;

/// Pearson correlation matrix of equally long series. A series with no variance (a strategy
/// in cash throughout) has correlation 0 with every other series (1 with itself).
pub fn correlations(series: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = series.len();
    let centred: Vec<(Vec<f64>, f64)> = series
        .iter()
        .map(|s| {
            let mean = if s.is_empty() {
                0.0
            } else {
                s.iter().sum::<f64>() / s.len() as f64
            };
            let c: Vec<f64> = s.iter().map(|x| x - mean).collect();
            let ss = c.iter().map(|x| x * x).sum::<f64>();
            (c, ss.sqrt())
        })
        .collect();
    let mut out = vec![vec![0.0; n]; n];
    for i in 0..n {
        out[i][i] = 1.0;
        for j in i + 1..n {
            let (a, na) = &centred[i];
            let (b, nb) = &centred[j];
            let rho = if *na > 1e-15 && *nb > 1e-15 {
                let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
                (dot / (na * nb)).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            out[i][j] = rho;
            out[j][i] = rho;
        }
    }
    out
}

/// Correlation distance `sqrt((1 - rho) / 2)`: 0 for identical series, 1 for opposite ones.
pub fn distance(rho: f64) -> f64 {
    ((1.0 - rho.clamp(-1.0, 1.0)) / 2.0).sqrt()
}

/// Average-linkage hierarchical clustering of the items of a correlation matrix, cut at
/// `min_corr`: two clusters merge while the average distance between their members is at most
/// `distance(min_corr)` (closest pair first; ties to the lowest indices). Each cluster lists its
/// members in increasing order; clusters come in the order of their first member.
pub fn clusters(corr: &[Vec<f64>], min_corr: f64) -> Vec<Vec<usize>> {
    let n = corr.len();
    let cut = distance(min_corr) + 1e-12;
    let d: Vec<Vec<f64>> = corr
        .iter()
        .map(|row| row.iter().map(|r| distance(*r)).collect())
        .collect();
    let mut groups: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();
    loop {
        let mut best: Option<(usize, usize, f64)> = None;
        for a in 0..groups.len() {
            for b in a + 1..groups.len() {
                let mut sum = 0.0;
                for &i in &groups[a] {
                    for &j in &groups[b] {
                        sum += d[i][j];
                    }
                }
                let avg = sum / (groups[a].len() * groups[b].len()) as f64;
                if avg <= cut && best.is_none_or(|(_, _, x)| avg < x - 1e-15) {
                    best = Some((a, b, avg));
                }
            }
        }
        let Some((a, b, _)) = best else { break };
        let moved = groups.remove(b);
        groups[a].extend(moved);
        groups[a].sort_unstable();
    }
    groups.sort_by_key(|g| g[0]);
    groups
}

/// [`clusters`] of the series' correlations.
pub fn groups(series: &[Vec<f64>], min_corr: f64) -> Vec<Vec<usize>> {
    clusters(&correlations(series), min_corr)
}

/// Sample standard deviation (`n - 1` in the denominator; 0 under two values).
pub fn stdev(r: &[f64]) -> f64 {
    if r.len() < 2 {
        return 0.0;
    }
    let mean = r.iter().sum::<f64>() / r.len() as f64;
    (r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (r.len() - 1) as f64).sqrt()
}

/// Shares (summing to 1, in the order of `rets`) that give each correlation cluster of the
/// return series ([`groups`] at `min_corr`) an equal risk budget and split each cluster's share
/// by inverse volatility: inside a cluster, member `i` gets `1 / vol_i` of the cluster's share
/// (normalised); a cluster's share is `1 / vol_c` (normalised over clusters), `vol_c` the
/// volatility of the cluster's own inverse-vol mix. So `share_c x vol_c` is the same for every
/// cluster. Volatilities are floored at `vol_floor`. Also returns the clusters.
pub fn risk_budget(
    rets: &[Vec<f64>],
    min_corr: f64,
    vol_floor: f64,
) -> (Vec<f64>, Vec<Vec<usize>>) {
    let n = rets.len();
    let groups = groups(rets, min_corr);
    let len = rets.first().map_or(0, Vec::len);
    let mut inner = vec![0.0; n];
    let mut budget: Vec<f64> = Vec::with_capacity(groups.len());
    for g in &groups {
        let inv: Vec<f64> = g
            .iter()
            .map(|&i| 1.0 / stdev(&rets[i]).max(vol_floor))
            .collect();
        let sum: f64 = inv.iter().sum();
        for (&i, x) in g.iter().zip(&inv) {
            inner[i] = x / sum;
        }
        let mix: Vec<f64> = (0..len)
            .map(|t| g.iter().map(|&i| inner[i] * rets[i][t]).sum())
            .collect();
        budget.push(1.0 / stdev(&mix).max(vol_floor));
    }
    let total: f64 = budget.iter().sum();
    let mut out = vec![0.0; n];
    for (g, b) in groups.iter().zip(&budget) {
        for &i in g {
            out[i] = b / total * inner[i];
        }
    }
    (out, groups)
}

/// Sample covariance matrix of equally long series (`n - 1` in the denominator).
pub fn covariance(series: &[Vec<f64>]) -> Vec<Vec<f64>> {
    let n = series.len();
    let len = series.first().map_or(0, Vec::len);
    let mut out = vec![vec![0.0; n]; n];
    if len < 2 {
        return out;
    }
    let centred: Vec<Vec<f64>> = series
        .iter()
        .map(|s| {
            let mean = s.iter().sum::<f64>() / s.len() as f64;
            s.iter().map(|x| x - mean).collect()
        })
        .collect();
    for i in 0..n {
        for j in i..n {
            let c = centred[i]
                .iter()
                .zip(&centred[j])
                .map(|(x, y)| x * y)
                .sum::<f64>()
                / (len - 1) as f64;
            out[i][j] = c;
            out[j][i] = c;
        }
    }
    out
}

/// Eigenvalues and eigenvectors (columns of the second matrix) of a symmetric matrix, by
/// cyclic Jacobi rotations. Deterministic; fine for the few dozen sleeves a blend holds.
pub fn eigen(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = a.to_vec();
    let mut v: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    let scale: f64 = m
        .iter()
        .flat_map(|r| r.iter())
        .map(|x| x * x)
        .sum::<f64>()
        .sqrt();
    for _ in 0..100 {
        let off: f64 = (0..n)
            .flat_map(|i| (0..n).filter(move |&j| j != i).map(move |j| (i, j)))
            .map(|(i, j)| m[i][j] * m[i][j])
            .sum::<f64>()
            .sqrt();
        if off <= 1e-14 * scale.max(1e-300) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                if m[p][q].abs() <= 1e-300 {
                    continue;
                }
                let theta = (m[q][q] - m[p][p]) / (2.0 * m[p][q]);
                let sign = if theta >= 0.0 { 1.0 } else { -1.0 };
                let t = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in m.iter_mut() {
                    let (mkp, mkq) = (row[p], row[q]);
                    row[p] = c * mkp - s * mkq;
                    row[q] = s * mkp + c * mkq;
                }
                let (rp, rq) = (m[p].clone(), m[q].clone());
                for (k, (a, b)) in rp.iter().zip(&rq).enumerate() {
                    m[p][k] = c * a - s * b;
                    m[q][k] = s * a + c * b;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    ((0..n).map(|i| m[i][i]).collect(), v)
}

/// Effective number of bets of the weights `w` on assets with covariance `cov` (Meucci 2009):
/// the split's variance is spread over the uncorrelated principal portfolios of `cov`, share
/// `p_j` on the j-th; the result is `exp(-sum p_j ln p_j)`, from 1 (all risk in one bet) to the
/// number of assets held (equal risk in uncorrelated bets). Only the weights' relative sizes
/// matter. `None` when the split carries no variance.
pub fn effective_bets(cov: &[Vec<f64>], w: &[f64]) -> Option<f64> {
    let held: Vec<usize> = (0..w.len().min(cov.len()))
        .filter(|&i| w[i].abs() > 1e-12)
        .collect();
    if held.is_empty() {
        return None;
    }
    let sub: Vec<Vec<f64>> = held
        .iter()
        .map(|&i| held.iter().map(|&j| cov[i][j]).collect())
        .collect();
    let wh: Vec<f64> = held.iter().map(|&i| w[i]).collect();
    let (vals, vecs) = eigen(&sub);
    let parts: Vec<f64> = (0..held.len())
        .map(|j| {
            let e: f64 = (0..held.len()).map(|i| vecs[i][j] * wh[i]).sum();
            (e * e * vals[j]).max(0.0)
        })
        .collect();
    let total: f64 = parts.iter().sum();
    if total.is_nan() || total <= 1e-24 || !total.is_finite() {
        return None;
    }
    let h: f64 = parts
        .iter()
        .map(|x| x / total)
        .filter(|p| *p > 1e-15)
        .map(|p| -p * p.ln())
        .sum();
    Some(h.exp())
}

#[cfg(test)]
#[path = "cluster_tests.rs"]
mod tests;
