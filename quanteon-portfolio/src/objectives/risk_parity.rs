//! Risk Parity Objective: Equalize risk contributions

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

/// Risk Parity Objective
/// Minimizes sum of squared deviations from equal risk contribution
/// Objective: Σ (RC_i - 1/n)² where RC_i = w_i * (Σw)_i / (w'Σw)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskParityObjective {
    id: String,
    name: String,
    config: ObjectiveConfig,
}

impl RiskParityObjective {
    /// Create a new risk parity objective
    pub fn new() -> Self {
        Self {
            id: "risk_parity".to_string(),
            name: "Risk Parity".to_string(),
            config: ObjectiveConfig {
                objective_type: ObjectiveType::RiskParity,
                ..Default::default()
            },
        }
    }
}

impl Default for RiskParityObjective {
    fn default() -> Self { Self::new() }
}

impl ObjectiveFunction for RiskParityObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::RiskParity }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let n = weights.len();
        let rc = risk_contributions(weights, covariance);
        let target = 1.0 / n as f64;

        // Minimize sum of squared deviations from equal risk contribution
        let mut sum_sq = 0.0;
        for i in 0..n {
            let diff = rc[i] - target;
            sum_sq += diff * diff;
        }
        -sum_sq // Negative because we maximize (minimize the deviation)
    }

    fn gradient(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let rc = risk_contributions(weights, covariance);
        let target = 1.0 / n as f64;
        let port_var = portfolio_variance(weights, covariance);
        let sigma_w = covariance * weights;

        let mut grad = DVector::zeros(n);

        if port_var == 0.0 { return grad; }

        // Gradient of risk contribution RC_i = w_i * (Σw)_i / (w'Σw)
        // ∂RC_i/∂w_j = [δ_ij * (Σw)_i + w_i * Σ_ij] / port_var - w_i * (Σw)_i * 2 * (Σw)_j / port_var²
        // = [δ_ij * sigma_w_i + w_i * Σ_ij] / port_var - 2 * RC_i * sigma_w_j / port_var

        for i in 0..n {
            for j in 0..n {
                let delta_ij = if i == j { 1.0 } else { 0.0 };
                let term1 = (delta_ij * sigma_w[i] + weights[i] * covariance[(i, j)]) / port_var;
                let term2 = 2.0 * rc[i] * sigma_w[j] / port_var;
                let drc_dw = term1 - term2;

                // Gradient of -sum((RC_i - target)^2) = -2 * sum((RC_i - target) * dRC_i/dw_j)
                grad[j] += -2.0 * (rc[i] - target) * drc_dw;
            }
        }

        grad
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let rc = risk_contributions(weights, covariance);
        let target = 1.0 / n as f64;
        let port_var = portfolio_variance(weights, covariance);
        let sigma_w = covariance * weights;

        if port_var == 0.0 {
            return Some(DMatrix::zeros(n, n));
        }

        // Hessian is complex - use approximation or skip
        // For now, return a diagonal approximation
        let mut hess = DMatrix::zeros(n, n);
        for i in 0..n {
            hess[(i, i)] = -2.0 * (rc[i] - target).abs() / port_var;
        }
        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // Risk parity objective is non-convex in general
        false
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl RiskParityObjective {
    /// Create from config
    pub fn from_config(_config: &ObjectiveConfig) -> Self { Self::new() }

    /// Compute risk budgeting objective (generalized risk parity)
    /// Minimizes: Σ (RC_i - b_i)² where b_i are target risk budgets
    pub fn risk_budgeting_objective(
        weights: &Weights,
        covariance: &CovarianceMatrix,
        risk_budgets: &Weights,
    ) -> f64 {
        let rc = risk_contributions(weights, covariance);
        let mut sum_sq = 0.0;
        for i in 0..weights.len() {
            let diff = rc[i] - risk_budgets[i];
            sum_sq += diff * diff;
        }
        -sum_sq
    }
}