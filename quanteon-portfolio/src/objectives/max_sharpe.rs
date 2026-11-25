//! Maximum Sharpe Ratio Objective
//!
//! Maximizes Sharpe ratio: (w'μ - r_f) / √(w'Σw)

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Debug;

/// Maximum Sharpe Ratio Objective
/// Maximizes: (w'μ - r_f) / √(w'Σw)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxSharpeObjective {
    id: String,
    name: String,
    risk_free_rate: f64,
    config: ObjectiveConfig,
}

impl MaxSharpeObjective {
    /// Create a new maximum Sharpe ratio objective
    pub fn new(risk_free_rate: f64) -> Self {
        let mut custom_params = HashMap::new();
        custom_params.insert("risk_free_rate".to_string(), risk_free_rate);

        Self {
            id: "max_sharpe".to_string(),
            name: "Maximum Sharpe Ratio".to_string(),
            risk_free_rate,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MaxSharpe,
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }

    /// Get the risk-free rate
    pub fn risk_free_rate(&self) -> f64 { self.risk_free_rate }
}

impl Default for MaxSharpeObjective {
    fn default() -> Self { Self::new(0.0) }
}

impl ObjectiveFunction for MaxSharpeObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxSharpe }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);
        if vol == 0.0 { 0.0 } else { (ret - self.risk_free_rate) / vol }
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = DVector::zeros(n);

        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);
        let var_grad = variance_gradient(weights, covariance);
        let ret_grad = return_gradient(expected_returns);

        if vol == 0.0 { return grad; }

        let excess_return = ret - self.risk_free_rate;

        for i in 0..n {
            grad[i] = (ret_grad[i] * vol - excess_return * var_grad[i] / (2.0 * vol)) / (vol * vol);
        }

        grad
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = DMatrix::zeros(n, n);

        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);
        let excess_return = ret - self.risk_free_rate;

        if vol == 0.0 { return Some(hess); }

        // Compute Σw / vol
        let sigma_w = covariance * weights;
        let sigma_w_normalized = &sigma_w / vol;

        let vol3 = vol * vol * vol;
        let vol4 = vol3 * vol;

        // Sharpe ratio Hessian
        // S = (μ'w - r_f) / σ
        // H_ij = [ -μ_i * σ_j - μ_j * σ_i ] / σ²
        //        + 2 * excessReturn * σ_i * σ_j / σ³
        //        - excessReturn * (Σ_ij / σ - σ_i * σ_j / σ²) / σ²
        // where σ_i = (Σw)_i / σ
        for i in 0..n {
            for j in 0..n {
                let mut val = 0.0;

                // - (μ_i * σ_j + μ_j * σ_i) / σ²
                val -= (expected_returns[i] * sigma_w_normalized[j] + expected_returns[j] * sigma_w_normalized[i]) / (vol * vol);

                // + 2 * excessReturn * σ_i * σ_j / σ³
                val += 2.0 * excess_return * sigma_w_normalized[i] * sigma_w_normalized[j] / vol3;

                // - excessReturn * (Σ_ij / σ - σ_i * σ_j / σ²) / σ²
                val -= excess_return * (covariance[(i, j)] / vol - sigma_w_normalized[i] * sigma_w_normalized[j] / (vol * vol)) / (vol * vol);

                hess[(i, j)] = val;
            }
        }

        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // Sharpe ratio is quasi-concave, not convex
        false
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl MaxSharpeObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        let risk_free_rate = config.custom_params.as_ref()
            .and_then(|p| p.get("risk_free_rate"))
            .copied()
            .unwrap_or(0.0);
        Self::new(risk_free_rate)
    }
}

/// Maximum Sharpe Ratio with analytical solution (unconstrained)
/// For unconstrained case: w* = Σ⁻¹(μ - r_f) / (1'Σ⁻¹(μ - r_f))
/// Can be used as a benchmark or warm start
pub struct MaxSharpeAnalyticalObjective {
    base: MaxSharpeObjective,
}

impl MaxSharpeAnalyticalObjective {
    pub fn new(risk_free_rate: f64) -> Self {
        Self {
            base: MaxSharpeObjective::new(risk_free_rate),
        }
    }
}

impl ObjectiveFunction for MaxSharpeAnalyticalObjective {
    fn id(&self) -> &str { "max_sharpe_analytical" }
    fn name(&self) -> &str { "Maximum Sharpe Ratio (Analytical)" }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxSharpe }
    fn config(&self) -> &ObjectiveConfig { self.base.config() }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        self.base.evaluate(weights, expected_returns, covariance)
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        self.base.gradient(weights, expected_returns, covariance)
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        self.base.hessian(weights, expected_returns, covariance)
    }

    fn is_convex(&self) -> bool { false }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

/// Compute analytical maximum Sharpe portfolio (unconstrained)
/// w* = Σ⁻¹(μ - r_f) / (1'Σ⁻¹(μ - r_f))
pub fn compute_max_sharpe_weights(
    expected_returns: &ExpectedReturns,
    covariance: &CovarianceMatrix,
    risk_free_rate: f64,
) -> Result<Weights, Box<dyn std::error::Error>> {
    let n = expected_returns.len();

    // Excess returns
    let excess_returns = expected_returns - risk_free_rate;

    // Solve Σw = excess_returns using Cholesky decomposition
    let cholesky = covariance.clone().cholesky()
        .ok_or("Covariance matrix is not positive definite")?;
    let w = cholesky.solve(&excess_returns);

    // Normalize to sum to 1
    let sum = w.sum();
    if sum == 0.0 {
        // Equal weights fallback
        Ok(DVector::from_element(n, 1.0 / n as f64))
    } else {
        Ok(w / sum)
    }
}

/// Compute maximum Sharpe ratio value for given weights
pub fn max_sharpe_value(
    weights: &Weights,
    expected_returns: &ExpectedReturns,
    covariance: &CovarianceMatrix,
    risk_free_rate: f64,
) -> f64 {
    let ret = portfolio_return(weights, expected_returns);
    let vol = portfolio_volatility(weights, covariance);
    if vol == 0.0 { 0.0 } else { (ret - risk_free_rate) / vol }
}