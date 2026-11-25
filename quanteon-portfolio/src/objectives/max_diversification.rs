//! Maximum Diversification Objective
//!
//! Maximizes the diversification ratio: (w'σ) / √(w'Σw)
//! where σ is the vector of asset volatilities
//!
//! Based on Choueifaty & Coignard (2008): "Toward Maximum Diversification"

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

/// Maximum Diversification Objective
/// Maximizes diversification ratio DR = (w'σ) / √(w'Σw)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxDiversificationObjective {
    id: String,
    name: String,
    config: ObjectiveConfig,
}

impl MaxDiversificationObjective {
    /// Create a new maximum diversification objective
    pub fn new() -> Self {
        Self {
            id: "max_diversification".to_string(),
            name: "Maximum Diversification".to_string(),
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MaxDiversification,
                ..Default::default()
            },
        }
    }
}

impl Default for MaxDiversificationObjective {
    fn default() -> Self { Self::new() }
}

impl ObjectiveFunction for MaxDiversificationObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxDiversification }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        diversification_ratio(weights, covariance)
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        diversification_ratio_gradient(weights, covariance)
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        Some(diversification_ratio_hessian(weights, covariance))
    }

    fn is_convex(&self) -> bool {
        // Diversification ratio is quasi-concave, not convex
        false
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl MaxDiversificationObjective {
    /// Create from config
    pub fn from_config(_config: &ObjectiveConfig) -> Self { Self::new() }
}

/// Compute diversification ratio: (w'σ) / √(w'Σw)
pub fn diversification_ratio(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
    let n = weights.len();
    let asset_vols = DVector::from_iterator(n, (0..n).map(|i| covariance[(i, i)].sqrt()));

    let weighted_avg_vol = weights.dot(&asset_vols);
    let port_vol = portfolio_volatility(weights, covariance);
    if port_vol == 0.0 { 0.0 } else { weighted_avg_vol / port_vol }
}

/// Compute gradient of diversification ratio
/// DR = (w'σ) / √(w'Σw)
/// ∇DR = [σ * portVar - (w'σ) * (Σw)] / portVar^(3/2)
pub fn diversification_ratio_gradient(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
    let n = weights.len();
    let mut grad = DVector::zeros(n);

    // Asset volatilities
    let asset_vols = DVector::from_iterator(n, (0..n).map(|i| covariance[(i, i)].sqrt()));

    // Weighted average volatility
    let weighted_avg_vol = weights.dot(&asset_vols);

    // Portfolio variance and Σw
    let sigma_w = covariance * weights;
    let port_var = portfolio_variance(weights, covariance);
    let port_vol = port_var.sqrt();
    let port_var_32 = port_var * port_vol;

    if port_var_32 == 0.0 { return grad; }

    // Gradient: [σ * portVar - (w'σ) * (Σw)] / portVar^(3/2)
    for i in 0..n {
        grad[i] = (asset_vols[i] * port_var - weighted_avg_vol * sigma_w[i]) / port_var_32;
    }

    grad
}

/// Compute Hessian of diversification ratio
pub fn diversification_ratio_hessian(weights: &Weights, covariance: &CovarianceMatrix) -> CovarianceMatrix {
    let n = weights.len();
    let mut hess = DMatrix::zeros(n, n);

    // Asset volatilities
    let asset_vols = DVector::from_iterator(n, (0..n).map(|i| covariance[(i, i)].sqrt()));

    // Weighted average volatility
    let weighted_avg_vol = weights.dot(&asset_vols);

    // Portfolio variance and Σw
    let sigma_w = covariance * weights;
    let port_var = portfolio_variance(weights, covariance);
    let port_vol = port_var.sqrt();
    let port_var_32 = port_var * port_vol;
    let port_var_52 = port_var_32 * port_var;

    if port_var_52 == 0.0 { return hess; }

    // Hessian: ∂²DR/∂w_i∂w_j
    // H_ij = [ -σ_i * (Σw)_j - σ_j * (Σw)_i ] / portVar^(3/2)
    //        + 3 * (w'σ) * (Σw)_i * (Σw)_j / portVar^(5/2)
    //        - (w'σ) * Σ_ij / portVar^(3/2)
    //        + δ_ij / portVol (diagonal correction)
    for i in 0..n {
        for j in 0..n {
            let mut val = 0.0;

            // - (σ_i * (Σw)_j + σ_j * (Σw)_i) / portVar^(3/2)
            val -= (asset_vols[i] * sigma_w[j] + asset_vols[j] * sigma_w[i]) / port_var_32;

            // + 3 * (w'σ) * (Σw)_i * (Σw)_j / portVar^(5/2)
            val += 3.0 * weighted_avg_vol * sigma_w[i] * sigma_w[j] / port_var_52;

            // - (w'σ) * Σ_ij / portVar^(3/2)
            val -= weighted_avg_vol * covariance[(i, j)] / port_var_32;

            // Diagonal correction: + δ_ij / portVol
            if i == j {
                val += 1.0 / port_vol;
            }

            hess[(i, j)] = val;
        }
    }

    hess
}

/// Create maximum diversification objective with long-only constraint (penalty method)
/// This is the standard formulation from Choueifaty & Coignard (2008)
pub struct MaxDiversificationLongOnlyObjective {
    base: MaxDiversificationObjective,
}

impl MaxDiversificationLongOnlyObjective {
    pub fn new() -> Self {
        Self {
            base: MaxDiversificationObjective::new(),
        }
    }
}

impl ObjectiveFunction for MaxDiversificationLongOnlyObjective {
    fn id(&self) -> &str { "max_diversification_long_only" }
    fn name(&self) -> &str { "Maximum Diversification (Long-Only)" }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxDiversification }
    fn config(&self) -> &ObjectiveConfig { self.base.config() }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        // Penalize negative weights heavily
        let penalty: f64 = weights.iter().map(|w| if *w < 0.0 { 1e6 * w * w } else { 0.0 }).sum();
        self.base.evaluate(weights, expected_returns, covariance) - penalty
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = self.base.gradient(weights, expected_returns, covariance);

        // Add penalty gradient: -2e6 * w_i for w_i < 0
        for i in 0..n {
            if weights[i] < 0.0 {
                grad[i] -= 2e6 * weights[i];
            }
        }

        grad
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = self.base.hessian(weights, expected_returns, covariance).unwrap_or_else(|| DMatrix::zeros(n, n));

        // Add penalty hessian: -2e6 for w_i < 0 on diagonal
        for i in 0..n {
            if weights[i] < 0.0 {
                hess[(i, i)] -= 2e6;
            }
        }

        Some(hess)
    }

    fn is_convex(&self) -> bool { false }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}