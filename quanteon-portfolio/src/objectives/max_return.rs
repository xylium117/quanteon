//! Maximum Return Objective
//!
//! Maximizes portfolio expected return: w'μ
//! Optionally with risk constraint

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Debug;

/// Maximum Return Objective
/// Maximizes: w'μ
/// Optionally subject to w'Σw ≤ target_risk²
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxReturnObjective {
    id: String,
    name: String,
    target_risk: Option<f64>,
    config: ObjectiveConfig,
}

impl MaxReturnObjective {
    /// Create a new maximum return objective
    pub fn new(target_risk: Option<f64>) -> Self {
        let name = if let Some(tr) = target_risk {
            format!("Maximum Return (Max Risk: {})", tr)
        } else {
            "Maximum Return".to_string()
        };

        Self {
            id: "max_return".to_string(),
            name,
            target_risk,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MaxReturn,
                target_risk,
                ..Default::default()
            },
        }
    }

    /// Get the target risk (if any)
    pub fn target_risk(&self) -> Option<f64> { self.target_risk }
}

impl Default for MaxReturnObjective {
    fn default() -> Self { Self::new(None) }
}

impl ObjectiveFunction for MaxReturnObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxReturn }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let ret = portfolio_return(weights, expected_returns);

        if let Some(target) = self.target_risk {
            let target_variance = target * target;
            let var = portfolio_variance(weights, covariance);

            // Quadratic penalty for risk constraint violation
            let penalty = 1e6 * (var - target_variance).max(0.0).powi(2);

            ret - penalty
        } else {
            ret
        }
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let mut grad = return_gradient(expected_returns);

        if let Some(target) = self.target_risk {
            let target_variance = target * target;
            let var = portfolio_variance(weights, covariance);

            if var > target_variance {
                let penalty_grad = 2e6 * (var - target_variance);
                let var_grad = variance_gradient(weights, covariance);
                grad -= penalty_grad * var_grad;
            }
        }

        grad
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let mut hess = DMatrix::zeros(n, n);

        if let Some(target) = self.target_risk {
            let target_variance = target * target;
            let var = portfolio_variance(weights, covariance);

            if var > target_variance {
                let penalty_coeff = 2e6;
                let var_grad = variance_gradient(weights, covariance);
                let var_hess = variance_hessian(covariance);

                // Hessian of penalty: penalty_coeff * (2 * varGrad * varGrad' + (var - targetVar) * varHess)
                for i in 0..n {
                    for j in 0..n {
                        hess[(i, j)] = -penalty_coeff * (
                            2.0 * var_grad[i] * var_grad[j] + (var - target_variance) * var_hess[(i, j)]
                        );
                    }
                }
            }
        }

        Some(hess)
    }

    fn is_convex(&self) -> bool {
        // Without constraint: linear (convex)
        // With penalty: not convex
        self.target_risk.is_none()
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl MaxReturnObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        Self::new(config.target_risk)
    }
}

/// Maximum Return with CVaR Constraint
/// Maximizes: w'μ subject to CVaR_α ≤ max_cvar
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxReturnCVaRConstrainedObjective {
    id: String,
    name: String,
    max_cvar: f64,
    confidence_level: f64,
    config: ObjectiveConfig,
}

impl MaxReturnCVaRConstrainedObjective {
    /// Create maximum return with CVaR constraint
    pub fn new(max_cvar: f64, confidence_level: f64) -> Self {
        assert!(confidence_level > 0.0 && confidence_level < 1.0, "Confidence level must be in (0, 1)");

        let mut custom_params = HashMap::new();
        custom_params.insert("max_cvar".to_string(), max_cvar);
        custom_params.insert("confidence_level".to_string(), confidence_level);

        Self {
            id: "max_return_cvar_constrained".to_string(),
            name: format!("Maximum Return (Max CVaR: {} @ {}%)", max_cvar, confidence_level * 100.0),
            max_cvar,
            confidence_level,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MaxReturn,
                custom_params: Some(custom_params),
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for MaxReturnCVaRConstrainedObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxReturn }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let ret = portfolio_return(weights, expected_returns);

        // Analytical CVaR under normality
        let n = weights.len();
        let mu_p = ret;
        let var_p = portfolio_variance(weights, covariance);
        let sigma_p = var_p.sqrt().max(1e-12);

        let alpha = self.confidence_level;
        let z_alpha = statrs::distribution::Normal::new(0.0, 1.0).unwrap().inverse_cdf(alpha);
        let phi_z = (-0.5 * z_alpha * z_alpha).exp() / (2.0 * std::f64::consts::PI).sqrt();
        let cvar = -mu_p + sigma_p * phi_z / (1.0 - alpha);

        let penalty = 1e6 * (cvar - self.max_cvar).max(0.0).powi(2);

        ret - penalty
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let mut grad = return_gradient(expected_returns);

        // Portfolio stats
        let mu_p = portfolio_return(weights, expected_returns);
        let var_p = portfolio_variance(weights, covariance);
        let sigma_p = var_p.sqrt().max(1e-12);

        let alpha = self.confidence_level;
        let z_alpha = statrs::distribution::Normal::new(0.0, 1.0).unwrap().inverse_cdf(alpha);
        let phi_z = (-0.5 * z_alpha * z_alpha).exp() / (2.0 * std::f64::consts::PI).sqrt();
        let cvar = -mu_p + sigma_p * phi_z / (1.0 - alpha);

        if cvar > self.max_cvar {
            let penalty_coeff = 2e6 * (cvar - self.max_cvar);

            // Gradient of CVaR: -μ + (φ_z / (1-α)) * (Σw / σ)
            let cvar_coeff = phi_z / ((1.0 - alpha) * sigma_p);
            let var_grad = variance_gradient(weights, covariance);

            for i in 0..n {
                let cvar_grad_i = -expected_returns[i] + cvar_coeff * var_grad[i] / 2.0;
                grad[i] -= penalty_coeff * cvar_grad_i;
            }
        }

        grad
    }

    fn hessian(&self, _weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        // Complex - skip for now
        None
    }

    fn is_convex(&self) -> bool { false }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

/// Maximum Return with Drawdown Constraint (using CVaR as proxy)
/// Maximizes: w'μ subject to max_drawdown ≤ max_dd
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaxReturnDrawdownConstrainedObjective {
    id: String,
    name: String,
    max_drawdown: f64,
    config: ObjectiveConfig,
}

impl MaxReturnDrawdownConstrainedObjective {
    /// Create maximum return with drawdown constraint
    pub fn new(max_drawdown: f64) -> Self {
        Self {
            id: "max_return_drawdown_constrained".to_string(),
            name: format!("Maximum Return (Max Drawdown: {})", max_drawdown),
            max_drawdown,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MaxReturn,
                ..Default::default()
            },
        }
    }
}

impl ObjectiveFunction for MaxReturnDrawdownConstrainedObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MaxReturn }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let ret = portfolio_return(weights, expected_returns);

        // Approximate drawdown using volatility and skewness/kurtosis
        // This is a rough approximation; true drawdown requires path simulation
        let vol = portfolio_volatility(weights, covariance);

        // Very rough approximation: expected max drawdown ~ k * vol
        // where k depends on confidence level and distribution
        let approx_drawdown = 3.0 * vol; // 3-sigma approximation

        let penalty = 1e6 * (approx_drawdown - self.max_drawdown).max(0.0).powi(2);

        ret - penalty
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let mut grad = return_gradient(expected_returns);

        let vol = portfolio_volatility(weights, covariance);
        let approx_drawdown = 3.0 * vol;

        if approx_drawdown > self.max_drawdown {
            let penalty_coeff = 2e6 * (approx_drawdown - self.max_drawdown);
            let var_grad = variance_gradient(weights, covariance);

            // d(drawdown)/dw = 3 * d(vol)/dw = 3 * (Σw) / (2 * vol)
            for i in 0..weights.len() {
                let ddrawdown_dw = 3.0 * var_grad[i] / (2.0 * vol.max(1e-12));
                grad[i] -= penalty_coeff * ddrawdown_dw;
            }
        }

        grad
    }

    fn hessian(&self, _weights: &Weights, _expected_returns: &ExpectedReturns, _covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        None
    }

    fn is_convex(&self) -> bool { false }
    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}