//! Minimum Variance Objective
//!
//! Minimizes portfolio variance: w'Σw
//! Optionally with target return constraint

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

/// Minimum Variance Objective
/// Minimizes: w'Σw
/// Optionally subject to w'μ = target_return
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinVarianceObjective {
    id: String,
    name: String,
    target_return: Option<f64>,
    config: ObjectiveConfig,
}

impl MinVarianceObjective {
    /// Create a new minimum variance objective
    pub fn new(target_return: Option<f64>) -> Self {
        let name = if let Some(tr) = target_return {
            format!("Minimum Variance (Target Return: {})", tr)
        } else {
            "Minimum Variance".to_string()
        };

        Self {
            id: "min_variance".to_string(),
            name,
            target_return,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MinVariance,
                target_return,
                ..Default::default()
            },
        }
    }

    /// Get the target return (if any)
    pub fn target_return(&self) -> Option<f64> { self.target_return }
}

impl Default for MinVarianceObjective {
    fn default() -> Self { Self::new(None) }
}

impl ObjectiveFunction for MinVarianceObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MinVariance }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let var = portfolio_variance(weights, covariance);

        if let Some(target) = self.target_return {
            let ret = portfolio_return(weights, expected_returns);
            // Quadratic penalty for return constraint violation
            let penalty = 1e6 * (target - ret).max(0.0).powi(2);
            var + penalty
        } else {
            var
        }
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let mut grad = variance_gradient(weights, covariance);

        if let Some(target) = self.target_return {
            let ret = portfolio_return(weights, expected_returns);
            if ret < target {
                let penalty_grad = 2e6 * (target - ret);
                let ret_grad = return_gradient(expected_returns);
                grad -= penalty_grad * ret_grad;
            }
        }

        grad
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = variance_hessian(covariance);

        if let Some(target) = self.target_return {
            let ret = portfolio_return(weights, expected_returns);
            if ret < target {
                // Add penalty hessian: 2e6 * μ * μ'
                let ret_grad = return_gradient(expected_returns);
                for i in 0..n {
                    for j in 0..n {
                        hess[(i, j)] += 2e6 * ret_grad[i] * ret_grad[j];
                    }
                }
            }
        }

        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // Variance is convex; penalty preserves convexity
        true
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Minimize }
}

impl MinVarianceObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        Self::new(config.target_return)
    }
}

/// Global Minimum Variance Portfolio (analytical solution)
/// w* = Σ⁻¹1 / (1'Σ⁻¹1)
pub fn compute_global_min_variance_weights(
    covariance: &CovarianceMatrix,
) -> Result<Weights, Box<dyn std::error::Error>> {
    let n = covariance.nrows();

    // Vector of ones
    let ones = DVector::from_element(n, 1.0);

    // Solve Σw = 1 using Cholesky
    let cholesky = covariance.clone().cholesky()
        .ok_or("Covariance matrix is not positive definite")?;
    let w = cholesky.solve(&ones);

    // Normalize to sum to 1
    let sum = w.sum();
    if sum == 0.0 {
        Ok(DVector::from_element(n, 1.0 / n as f64))
    } else {
        Ok(w / sum)
    }
}

/// Minimum Variance with Risk Budget Constraints
/// Minimizes variance subject to risk contribution limits
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinVarianceRiskBudgetObjective {
    id: String,
    name: String,
    max_risk_contribution: Weights,
    config: ObjectiveConfig,
}

impl MinVarianceRiskBudgetObjective {
    /// Create minimum variance with risk budget objective
    pub fn new(max_risk_contribution: Weights) -> Self {
        Self {
            id: "min_variance_risk_budget".to_string(),
            name: "Minimum Variance with Risk Budget".to_string(),
            max_risk_contribution: max_risk_contribution.clone(),
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MinVariance,
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for MinVarianceRiskBudgetObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MinVariance }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let n = weights.len();
        let var = portfolio_variance(weights, covariance);

        // Add penalty for exceeding risk budgets
        let mut penalty = 0.0;
        let rc = risk_contributions(weights, covariance);
        for i in 0..n {
            if rc[i] > self.max_risk_contribution[i] {
                penalty += 1e6 * (rc[i] - self.max_risk_contribution[i]).powi(2);
            }
        }

        var + penalty
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = variance_gradient(weights, covariance);

        let var = portfolio_variance(weights, covariance);
        if var == 0.0 { return grad; }

        let rc = risk_contributions(weights, covariance);
        let sigma_w = covariance * weights;

        for i in 0..n {
            if rc[i] > self.max_risk_contribution[i] {
                let penalty_coeff = 2e6 * (rc[i] - self.max_risk_contribution[i]);

                // Gradient of risk contribution RC_i
                for k in 0..n {
                    let delta_ik = if i == k { 1.0 } else { 0.0 };
                    let term1 = (delta_ik * sigma_w[i] + weights[i] * covariance[(i, k)]) / var;
                    let term2 = 2.0 * rc[i] * sigma_w[k] / var;
                    let drc_dwk = term1 - term2;

                    grad[k] += penalty_coeff * drc_dwk;
                }
            }
        }

        grad
    }

    fn hessian(&self, _weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        // Complex - skip for now
        None
    }

    fn is_convex(&self) -> bool { true }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Minimize }
}