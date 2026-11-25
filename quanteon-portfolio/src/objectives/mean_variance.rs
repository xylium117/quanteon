//! Mean-Variance Objective: w'μ - λ/2 * w'Σw

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::fmt::Debug;

/// Mean-Variance Objective
/// Maximizes: w'μ - (λ/2) * w'Σw
/// where λ is the risk aversion parameter
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeanVarianceObjective {
    id: String,
    name: String,
    risk_aversion: f64,
    config: ObjectiveConfig,
}

impl MeanVarianceObjective {
    /// Create a new mean-variance objective with given risk aversion
    pub fn new(risk_aversion: f64) -> Self {
        Self {
            id: "mean_variance".to_string(),
            name: "Mean-Variance".to_string(),
            risk_aversion,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::MeanVariance,
                risk_aversion: Some(risk_aversion),
                ..Default::default()
            },
        }
    }

    /// Get the risk aversion parameter
    pub fn risk_aversion(&self) -> f64 { self.risk_aversion }
}

impl ObjectiveFunction for MeanVarianceObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::MeanVariance }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        let ret = portfolio_return(weights, expected_returns);
        let var = portfolio_variance(weights, covariance);
        ret - 0.5 * self.risk_aversion * var
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let ret_grad = return_gradient(expected_returns);
        let var_grad = variance_gradient(weights, covariance);
        ret_grad - self.risk_aversion * var_grad
    }

    fn hessian(&self, _weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        Some(-self.risk_aversion * variance_hessian(covariance))
    }

    fn is_convex(&self) -> bool {
        // Mean-variance is concave in weights (maximizing concave = convex optimization)
        // The negative Hessian is positive semidefinite if covariance is PSD
        true
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize }
}

impl MeanVarianceObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        let risk_aversion = config.risk_aversion.unwrap_or(1.0);
        Self::new(risk_aversion)
    }
}