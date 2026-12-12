//! Graph-Based & Hierarchical Risk Parity (HRP) Portfolio Allocation
//!
//! Pure-Rust implementation of correlation distance matrices, single-linkage
//! hierarchical clustering, quasi-diagonalization seriation, HRP recursive
//! bisection, and graph centrality allocation.

use crate::types::{CovarianceMatrix, DMatrix, Weights};
use nalgebra::DVector;

/// Compute correlation matrix from covariance matrix
pub fn covariance_to_correlation(cov: &CovarianceMatrix) -> DMatrix<f64> {
    let n = cov.nrows();
    let mut corr = DMatrix::zeros(n, n);
    let mut vols = vec![0.0; n];
    for i in 0..n {
        vols[i] = cov[(i, i)].max(1e-12).sqrt();
    }
    for i in 0..n {
        for j in 0..n {
            corr[(i, j)] = (cov[(i, j)] / (vols[i] * vols[j])).clamp(-1.0, 1.0);
        }
    }
    corr
}

/// López de Prado correlation distance: d_{ij} = sqrt(0.5 * (1 - rho_{ij}))
pub fn correlation_distance_matrix(corr: &DMatrix<f64>) -> DMatrix<f64> {
    let n = corr.nrows();
    let mut dist = DMatrix::zeros(n, n);
    for i in 0..n {
        for j in 0..n {
            if i != j {
                dist[(i, j)] = (0.5 * (1.0 - corr[(i, j)])).max(0.0).sqrt();
            }
        }
    }
    dist
}

/// Single-linkage hierarchical clustering returning leaf order (seriation)
pub fn seriate_hierarchical(dist: &DMatrix<f64>) -> Vec<usize> {
    let n = dist.nrows();
    if n <= 1 {
        return (0..n).collect();
    }

    // Each cluster stores its ordered leaf indices
    let mut clusters: Vec<Vec<usize>> = (0..n).map(|i| vec![i]).collect();

    while clusters.len() > 1 {
        let mut best_i = 0;
        let mut best_j = 1;
        let mut best_d = f64::INFINITY;

        for i in 0..clusters.len() {
            for j in (i + 1)..clusters.len() {
                // Single-linkage distance between cluster i and j
                let mut min_d = f64::INFINITY;
                for &a in &clusters[i] {
                    for &b in &clusters[j] {
                        let d = dist[(a, b)];
                        if d < min_d {
                            min_d = d;
                        }
                    }
                }
                if min_d < best_d {
                    best_d = min_d;
                    best_i = i;
                    best_j = j;
                }
            }
        }

        let right = clusters.remove(best_j);
        clusters[best_i].extend(right);
    }

    clusters.into_iter().next().unwrap_or_default()
}

/// Compute inverse-variance cluster variance: w_ivp^T * Sigma_sub * w_ivp
fn cluster_variance(cov: &CovarianceMatrix, items: &[usize]) -> f64 {
    if items.is_empty() {
        return 0.0;
    }
    let mut ivp = vec![0.0; items.len()];
    let mut sum_inv = 0.0;
    for (idx, &asset) in items.iter().enumerate() {
        let inv = 1.0 / cov[(asset, asset)].max(1e-12);
        ivp[idx] = inv;
        sum_inv += inv;
    }
    for v in &mut ivp {
        *v /= sum_inv;
    }

    let mut var = 0.0;
    for (a, &ia) in items.iter().enumerate() {
        for (b, &ib) in items.iter().enumerate() {
            var += ivp[a] * cov[(ia, ib)] * ivp[b];
        }
    }
    var.max(1e-12)
}

/// Hierarchical Risk Parity (HRP) recursive bisection allocation
pub fn hrp_allocation(cov: &CovarianceMatrix) -> Weights {
    let n = cov.nrows();
    if n == 0 {
        return DVector::zeros(0);
    }
    if n == 1 {
        return DVector::from_element(1, 1.0);
    }

    let corr = covariance_to_correlation(cov);
    let dist = correlation_distance_matrix(&corr);
    let order = seriate_hierarchical(&dist);

    let mut weights = vec![1.0; n];
    let mut queue: Vec<Vec<usize>> = vec![order];

    while let Some(cluster) = queue.pop() {
        if cluster.len() <= 1 {
            continue;
        }
        let mid = cluster.len() / 2;
        let left = cluster[..mid].to_vec();
        let right = cluster[mid..].to_vec();

        let v_left = cluster_variance(cov, &left);
        let v_right = cluster_variance(cov, &right);
        let alpha = 1.0 - v_left / (v_left + v_right);

        for &idx in &left {
            weights[idx] *= alpha;
        }
        for &idx in &right {
            weights[idx] *= 1.0 - alpha;
        }

        if left.len() > 1 {
            queue.push(left);
        }
        if right.len() > 1 {
            queue.push(right);
        }
    }

    let mut w = DVector::from_vec(weights);
    let s = w.sum();
    if s > 1e-12 {
        w /= s;
    }
    w
}

/// Graph centrality inverse-weighting (penalizes highly central/correlated assets)
pub fn graph_centrality_allocation(cov: &CovarianceMatrix) -> Weights {
    let n = cov.nrows();
    if n == 0 {
        return DVector::zeros(0);
    }
    let corr = covariance_to_correlation(cov);
    let mut scores = vec![0.0; n];
    for i in 0..n {
        let mut degree = 0.0;
        for j in 0..n {
            if i != j {
                degree += corr[(i, j)].abs();
            }
        }
        scores[i] = 1.0 / (1.0 + degree);
    }
    let mut w = DVector::from_vec(scores);
    let s = w.sum();
    if s > 1e-12 {
        w /= s;
    }
    w
}
