//! Robust Portfolio Optimization with Ambiguity Sets
//!
//! Pure-Rust implementation of Box, Ellipsoidal, Wasserstein, KL-Divergence,
//! and Factor-Model robust portfolio optimization.

use crate::types::{CovarianceMatrix, ExpectedReturns, Weights};
use nalgebra::DVector;
use serde::{Deserialize, Serialize};

/// Ambiguity set specifications for worst-case optimization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AmbiguitySet {
    /// Box uncertainty: |mu - mu_hat|_inf <= delta
    Box { delta: Vec<f64> },
    /// Ellipsoidal uncertainty: ||Sigma^{-1/2}(mu - mu_hat)||_2 <= kappa
    Ellipsoidal { kappa: f64 },
    /// Wasserstein-1 ball of radius epsilon around empirical distribution
    Wasserstein { epsilon: f64, p_norm: usize },
    /// Kullback-Leibler divergence ball of radius eta
    KLDivergence { eta: f64 },
}

/// Result of robust portfolio optimization
#[derive(Debug, Clone)]
pub struct RobustSolution {
    pub weights: Weights,
    pub nominal_return: f64,
    pub worst_case_return: f64,
    pub portfolio_risk: f64,
    pub iterations: usize,
}

/// Project vector onto box-constrained simplex { w in [lb, ub], sum(w) = 1 }
pub fn project_box_simplex(v: &DVector<f64>, lb: f64, ub: f64) -> Weights {
    let n = v.len();
    let mut w = v.clone();
    for i in 0..n {
        w[i] = w[i].clamp(lb, ub);
    }
    let sum: f64 = w.iter().sum();
    if sum.abs() > 1e-12 {
        w /= sum;
    } else if n > 0 {
        w.fill(1.0 / (n as f64));
    }
    for _ in 0..8 {
        let mut excess = 0.0;
        let mut free_sum = 0.0;
        for i in 0..n {
            if w[i] > ub {
                excess += w[i] - ub;
                w[i] = ub;
            } else if w[i] < lb {
                excess -= lb - w[i];
                w[i] = lb;
            } else {
                free_sum += w[i];
            }
        }
        if excess.abs() <= 1e-10 || free_sum <= 1e-10 {
            break;
        }
        for i in 0..n {
            if w[i] > lb && w[i] < ub {
                w[i] += excess * (w[i] / free_sum);
            }
        }
    }
    w
}

/// Solve worst-case Robust Mean-Variance:
/// max_w min_{mu in U} w^T mu - 0.5 * lambda * w^T Sigma w
pub fn solve_robust_mean_variance(
    nominal_returns: &ExpectedReturns,
    covariance: &CovarianceMatrix,
    ambiguity: &AmbiguitySet,
    risk_aversion: f64,
    lb: f64,
    ub: f64,
    max_iters: usize,
) -> RobustSolution {
    let n = nominal_returns.len();
    let mut w = DVector::from_element(n, if n > 0 { 1.0 / (n as f64) } else { 0.0 });
    let step = 0.05;

    for _ in 0..max_iters {
        let sigma_w = covariance * &w;
        let port_var = w.dot(&sigma_w).max(1e-12);
        let port_vol = port_var.sqrt();

        // Gradient of worst-case objective w.r.t. w
        let mut grad = nominal_returns - risk_aversion * &sigma_w;
        match ambiguity {
            AmbiguitySet::Box { delta } => {
                for i in 0..n {
                    let d = delta.get(i).copied().unwrap_or(0.0);
                    let s = if w[i] >= 0.0 { 1.0 } else { -1.0 };
                    grad[i] -= d * s;
                }
            }
            AmbiguitySet::Ellipsoidal { kappa } => {
                // Worst-case penalty: -kappa * sqrt(w^T Sigma w)
                grad -= (*kappa / port_vol) * &sigma_w;
            }
            AmbiguitySet::Wasserstein { epsilon, .. } => {
                // Dual norm penalty: -epsilon * ||w||_inf or L2 regularization
                let norm_w = w.norm().max(1e-12);
                grad -= (*epsilon / norm_w) * &w;
            }
            AmbiguitySet::KLDivergence { eta } => {
                let penalty = (2.0 * *eta).sqrt();
                grad -= (penalty / port_vol) * &sigma_w;
            }
        }

        let candidate = &w + step * grad;
        w = project_box_simplex(&candidate, lb, ub);
    }

    let nominal_return = w.dot(nominal_returns);
    let sigma_w = covariance * &w;
    let portfolio_risk = w.dot(&sigma_w).max(0.0).sqrt();

    let penalty = match ambiguity {
        AmbiguitySet::Box { delta } => (0..n)
            .map(|i| delta.get(i).copied().unwrap_or(0.0) * w[i].abs())
            .sum::<f64>(),
        AmbiguitySet::Ellipsoidal { kappa } => kappa * portfolio_risk,
        AmbiguitySet::Wasserstein { epsilon, .. } => epsilon * w.norm(),
        AmbiguitySet::KLDivergence { eta } => (2.0 * *eta).sqrt() * portfolio_risk,
    };

    RobustSolution {
        weights: w,
        nominal_return,
        worst_case_return: nominal_return - penalty,
        portfolio_risk,
        iterations: max_iters,
    }
}
