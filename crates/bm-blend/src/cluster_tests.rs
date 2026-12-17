//! Correlation clusters, equal risk budgets and the effective number of bets, on constructed
//! series. No number here is a result.

use super::*;

/// Column `bit` of a Hadamard-like sign pattern over `n` = 2^k days: zero mean, and orthogonal
/// to every other column, so the series are exactly uncorrelated.
fn walsh(bit: u32, n: usize, vol: f64) -> Vec<f64> {
    (0..n)
        .map(|t| if (t >> bit) & 1 == 0 { vol } else { -vol })
        .collect()
}

/// A deterministic wiggle in (-1, 1).
fn noise(k: usize, salt: u64) -> f64 {
    let mut x = (k as u64 + 1).wrapping_mul(6_364_136_223_846_793_005) ^ salt;
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    (x % 20_001) as f64 / 10_000.0 - 1.0
}

/// Three groups: 0, 1, 2 near-copies of one series; 3, 4 of another; 5 alone.
fn three_groups(n: usize) -> Vec<Vec<f64>> {
    let a: Vec<f64> = (0..n).map(|t| 0.01 * noise(t, 1)).collect();
    let b: Vec<f64> = (0..n).map(|t| 0.02 * noise(t, 2)).collect();
    let c: Vec<f64> = (0..n).map(|t| 0.03 * noise(t, 3)).collect();
    let near = |s: &[f64], salt: u64, scale: f64| -> Vec<f64> {
        s.iter()
            .enumerate()
            .map(|(t, x)| scale * x + 0.001 * noise(t, salt))
            .collect()
    };
    vec![
        near(&a, 11, 1.0),
        near(&a, 12, 2.0),
        near(&a, 13, 0.5),
        near(&b, 14, 1.0),
        near(&b, 15, 3.0),
        c,
    ]
}

#[test]
fn clusters_group_near_copies_deterministically() {
    let s = three_groups(300);
    let g = groups(&s, CLUSTER_CORR);
    assert_eq!(g, vec![vec![0, 1, 2], vec![3, 4], vec![5]]);
    // Same answer on the same input, and a stricter cut than any pair splits everything.
    assert_eq!(groups(&s, CLUSTER_CORR), g);
    assert_eq!(groups(&s, 0.99999).len(), 6);
    // A loose cut (any correlation, even negative) puts everything in one cluster.
    assert_eq!(groups(&s, -1.0), vec![vec![0, 1, 2, 3, 4, 5]]);
    // Distances: 0 identical, 1 opposite.
    assert!(distance(1.0).abs() < 1e-12 && (distance(-1.0) - 1.0).abs() < 1e-12);
    // A series in cash throughout correlates with nothing.
    let mut flat = s.clone();
    flat.push(vec![0.0; 300]);
    let c = correlations(&flat);
    assert!(c[6][..6].iter().all(|x| *x == 0.0) && c[6][6] == 1.0);
    assert_eq!(groups(&flat, CLUSTER_CORR).last(), Some(&vec![6]));
}

#[test]
fn every_cluster_gets_an_equal_risk_budget() {
    let s = three_groups(400);
    let (w, g) = risk_budget(&s, CLUSTER_CORR, 1e-9);
    assert_eq!(g.len(), 3);
    assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-12, "{w:?}");
    // Each cluster's share times the volatility of its own mix is the same.
    let risk: Vec<f64> = g
        .iter()
        .map(|c| {
            let share: f64 = c.iter().map(|&i| w[i]).sum();
            let mix: Vec<f64> = (0..400)
                .map(|t| c.iter().map(|&i| w[i] / share * s[i][t]).sum())
                .collect();
            share * stdev(&mix)
        })
        .collect();
    for r in &risk {
        assert!((r / risk[0] - 1.0).abs() < 1e-9, "{risk:?}");
    }
    // Inside a cluster, inverse vol: member 1 (twice member 0's swings) gets about half its
    // share, member 2 (half) about twice.
    assert!(
        (w[1] / w[0] - 0.5).abs() < 0.05 && (w[2] / w[0] - 2.0).abs() < 0.2,
        "{w:?}"
    );
    // Three copies of one bet do not out-weigh the bet that stands alone: a cluster's total
    // risk equals the lone strategy's.
    let lone = w[5] * stdev(&s[5]);
    assert!((lone / risk[0] - 1.0).abs() < 1e-9);
}

#[test]
fn effective_bets_count_independent_bets() {
    let n = 256;
    // Eight exactly uncorrelated series of equal volatility, equally weighted: 8 bets.
    let u: Vec<Vec<f64>> = (0..8).map(|b| walsh(b, n, 0.01)).collect();
    let cov = covariance(&u);
    let e = effective_bets(&cov, &[1.0; 8]).unwrap();
    assert!((e - 8.0).abs() < 1e-9, "{e}");
    // Unequal volatility, weighted by inverse volatility (equal risk): still 8.
    let v: Vec<Vec<f64>> = (0..8).map(|b| walsh(b, n, 0.01 * (1 + b) as f64)).collect();
    let w: Vec<f64> = (0..8).map(|b| 1.0 / (1 + b) as f64).collect();
    let e = effective_bets(&covariance(&v), &w).unwrap();
    assert!((e - 8.0).abs() < 1e-9, "{e}");
    // ...but equal money puts most of the risk in the wildest few.
    assert!(effective_bets(&covariance(&v), &[1.0; 8]).unwrap() < 6.0);
    // Eight copies of one series: one bet.
    let same: Vec<Vec<f64>> = (0..8).map(|_| walsh(3, n, 0.02)).collect();
    let e = effective_bets(&covariance(&same), &[1.0; 8]).unwrap();
    assert!((e - 1.0).abs() < 1e-6, "{e}");
    // Near copies of three bets: about three.
    let s = three_groups(400);
    let (w, _) = risk_budget(&s, CLUSTER_CORR, 1e-9);
    let e = effective_bets(&covariance(&s), &w).unwrap();
    assert!(e > 2.5 && e < 3.6, "{e}");
    // Scale does not matter; nothing held or no variance gives none.
    let a = effective_bets(&cov, &[0.1; 8]).unwrap();
    assert!((a - 8.0).abs() < 1e-9);
    assert_eq!(effective_bets(&cov, &[0.0; 8]), None);
    assert_eq!(effective_bets(&covariance(&[vec![0.0; 10]]), &[1.0]), None);
}

#[test]
fn eigen_decomposes_a_symmetric_matrix() {
    let a = vec![
        vec![4.0, 1.0, 0.5],
        vec![1.0, 3.0, 0.2],
        vec![0.5, 0.2, 2.0],
    ];
    let (vals, vecs) = eigen(&a);
    for j in 0..3 {
        for i in 0..3 {
            let av: f64 = (0..3).map(|k| a[i][k] * vecs[k][j]).sum();
            assert!((av - vals[j] * vecs[i][j]).abs() < 1e-10);
        }
    }
    assert!((vals.iter().sum::<f64>() - 9.0).abs() < 1e-10);
}
