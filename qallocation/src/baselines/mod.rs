//! Reference classical portfolio optimization baselines for `qallocation`.
//!
//! All methods exposed here are standard textbook estimators/optimizers housed
//! under `baselines/` for reproducible head-to-head comparison against `experimental`.

use crate::graph::hrp_allocation;
use crate::types::{CovarianceMatrix, DMatrix, ExpectedReturns, Weights};
use nalgebra::DVector;

/// Exact `O(n log n)` Euclidean projection onto the probability simplex
/// `{ w in R^n : w_i >= 0, sum_i w_i = 1 }` (Duchi et al., 2008).
pub fn project_simplex_duchi(v: &[f64], out: &mut [f64]) {
    let n = v.len();
    assert_eq!(n, out.len());
    if n == 0 {
        return;
    }
    let mut u = v.to_vec();
    u.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));

    let mut cssv = 0.0;
    let mut rho = 0usize;
    for (j, &uj) in u.iter().enumerate() {
        cssv += uj;
        let t = (cssv - 1.0) / ((j + 1) as f64);
        if uj > t {
            rho = j;
        }
    }
    let sum_top: f64 = u[..=rho].iter().sum();
    let theta = (sum_top - 1.0) / ((rho + 1) as f64);
    for i in 0..n {
        out[i] = (v[i] - theta).max(0.0);
    }
}

/// Classical Markowitz mean-variance on simplex via projected gradient descent.
pub fn baseline_markowitz(
    mu: &ExpectedReturns,
    cov: &CovarianceMatrix,
    risk_aversion: f64,
    max_iters: usize,
) -> Weights {
    let n = mu.len();
    if n == 0 {
        return DVector::zeros(0);
    }
    // Trace upper bound on spectral norm of `risk_aversion * cov`
    let mut trace = 0.0;
    for i in 0..n {
        trace += cov[(i, i)].max(0.0);
    }
    let l_est = (risk_aversion * trace).max(1e-8);
    let step = 1.0 / l_est;

    let mut w = vec![1.0 / n as f64; n];
    let mut grad = vec![0.0; n];
    let mut cand = vec![0.0; n];
    let mut w_next = vec![0.0; n];

    for _ in 0..max_iters {
        for i in 0..n {
            let mut sw = 0.0;
            for j in 0..n {
                sw += cov[(i, j)] * w[j];
            }
            grad[i] = risk_aversion * sw - mu[i];
            cand[i] = w[i] - step * grad[i];
        }
        project_simplex_duchi(&cand, &mut w_next);
        let mut diff = 0.0_f64;
        for i in 0..n {
            diff = diff.max((w_next[i] - w[i]).abs());
            w[i] = w_next[i];
        }
        if diff < 1e-10 {
            break;
        }
    }
    DVector::from_vec(w)
}

/// Classical Hierarchical Risk Parity baseline (re-exported wrapper).
pub fn baseline_hrp(cov: &CovarianceMatrix) -> Weights {
    hrp_allocation(cov)
}

/// Computes sample mean vector and Ledoit-Wolf shrinkage covariance matrix
/// toward the scaled identity target `mu_bar * I` (pure-Rust reference).
pub fn baseline_ledoit_wolf_cov(returns: &DMatrix<f64>) -> (ExpectedReturns, CovarianceMatrix) {
    let t = returns.nrows();
    let n = returns.ncols();
    assert!(t > 1 && n > 0);
    let inv_t = 1.0 / t as f64;

    let mut mean = DVector::zeros(n);
    for r in 0..t {
        for c in 0..n {
            mean[c] += returns[(r, c)] * inv_t;
        }
    }

    let mut sample = DMatrix::zeros(n, n);
    let mut xc = vec![0.0; n];
    for r in 0..t {
        for c in 0..n {
            xc[c] = returns[(r, c)] - mean[c];
        }
        for i in 0..n {
            let xi = xc[i];
            for j in i..n {
                sample[(i, j)] += xi * xc[j];
            }
        }
    }
    let scale = 1.0 / (t as f64);
    for i in 0..n {
        for j in i..n {
            let v = sample[(i, j)] * scale;
            sample[(i, j)] = v;
            sample[(j, i)] = v;
        }
    }

    let mu_bar = sample.trace() / n as f64;
    let mut delta_sq = 0.0;
    for i in 0..n {
        for j in 0..n {
            let target = if i == j { mu_bar } else { 0.0 };
            let diff = sample[(i, j)] - target;
            delta_sq += diff * diff;
        }
    }
    let mut b_sq = 0.0;
    for r in 0..t {
        for c in 0..n {
            xc[c] = returns[(r, c)] - mean[c];
        }
        let mut norm_diff_sq = 0.0;
        for i in 0..n {
            let xi = xc[i];
            for j in 0..n {
                let d = xi * xc[j] - sample[(i, j)];
                norm_diff_sq += d * d;
            }
        }
        b_sq += norm_diff_sq;
    }
    b_sq /= (t as f64) * (t as f64);
    let shrinkage = if delta_sq > 1e-18 {
        (b_sq / delta_sq).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let mut shrunk = sample * (1.0 - shrinkage);
    for i in 0..n {
        shrunk[(i, i)] += shrinkage * mu_bar + 1e-10;
    }
    (mean, shrunk)
}
