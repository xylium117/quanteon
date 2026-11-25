//! CVaR (Conditional Value at Risk) Objective

use crate::types::*;
use crate::objectives::utils::*;
use nalgebra::{DMatrix, DVector};
use quanteon_core::distributions::{Distribution, Normal};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Continuous};
use std::fmt::Debug;

/// CVaR Objective
/// Minimizes Conditional Value at Risk at given confidence level
/// CVaR_α = -E[R | R ≤ VaR_α]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CVaRObjective {
    id: String,
    name: String,
    confidence_level: f64,
    config: ObjectiveConfig,
}

impl CVaRObjective {
    /// Create a new CVaR objective with given confidence level
    pub fn new(confidence_level: f64) -> Self {
        assert!(confidence_level > 0.0 && confidence_level < 1.0, "Confidence level must be in (0, 1)");
        Self {
            id: "cvar".to_string(),
            name: "CVaR".to_string(),
            confidence_level,
            config: ObjectiveConfig {
                objective_type: ObjectiveType::CVaR,
                confidence_level: Some(confidence_level),
                ..Default::default()
            },
        }
    }

    /// Get the confidence level
    pub fn confidence_level(&self) -> f64 { self.confidence_level }
}

impl ObjectiveFunction for CVaRObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::CVaR }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        // For normal distribution, CVaR has closed form:
        // CVaR_α = -μ + σ * φ(Φ⁻¹(α)) / (1 - α)
        // where φ is PDF, Φ⁻¹ is quantile function of standard normal
        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);

        if vol == 0.0 {
            return -ret; // No risk, return negative return
        }

        // Standard normal quantile and PDF at confidence level
        let alpha = self.confidence_level;
        let z_alpha = statrs::distribution::Normal::new(0.0, 1.0).unwrap().inverse_cdf(alpha);
        let phi_z = (-0.5 * z_alpha * z_alpha).exp() / (2.0 * std::f64::consts::PI).sqrt();

        let cvar = -ret + vol * phi_z / (1.0 - alpha);
        -cvar // Negative because we maximize (minimize CVaR = maximize negative CVaR)
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);

        if vol == 0.0 {
            return -return_gradient(expected_returns);
        }

        let alpha = self.confidence_level;
        let z_alpha = statrs::distribution::Normal::new(0.0, 1.0).unwrap().inverse_cdf(alpha);
        let phi_z = (-0.5 * z_alpha * z_alpha).exp() / (2.0 * std::f64::consts::PI).sqrt();
        let c = phi_z / (1.0 - alpha);

        // Gradient of -CVaR = gradient of (ret - c * vol)
        // = μ - c * (Σw / vol)
        let ret_grad = return_gradient(expected_returns);
        let var_grad = variance_gradient(weights, covariance);

        ret_grad - c * var_grad / (2.0 * vol)
    }

    fn hessian(&self, weights: &Weights, _expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        let n = weights.len();
        let vol = portfolio_volatility(weights, covariance);

        if vol == 0.0 {
            return Some(DMatrix::zeros(n, n));
        }

        let alpha = self.confidence_level;
        let z_alpha = statrs::distribution::Normal::new(0.0, 1.0).unwrap().inverse_cdf(alpha);
        let phi_z = (-0.5 * z_alpha * z_alpha).exp() / (2.0 * std::f64::consts::PI).sqrt();
        let c = phi_z / (1.0 - alpha);

        // Hessian of -CVaR = -c * Hessian(vol)
        // Hessian of vol = (Σ - (Σw)(Σw)'/vol²) / vol
        let sigma_w = covariance * weights;
        let outer = &sigma_w * sigma_w.transpose();
        let hess_vol = (covariance - outer / (vol * vol)) / vol;

        Some(-c * hess_vol)
    }

    fn is_convex(&self) -> bool {
        // CVaR is convex
        true
    }

    fn direction(&self) -> ObjectiveDirection { ObjectiveDirection::Maximize } // Maximizing negative CVaR
}

impl CVaRObjective {
    /// Create from config
    pub fn from_config(config: &ObjectiveConfig) -> Self {
        let confidence_level = config.confidence_level.unwrap_or(0.95);
        Self::new(confidence_level)
    }

    /// Estimate CVaR using historical simulation (non-parametric)
    pub fn historical_cvar(
        returns: &DMatrix<f64>,
        weights: &Weights,
        confidence_level: f64,
    ) -> f64 {
        let n_obs = returns.nrows();
        let portfolio_returns = returns * weights;

        let mut sorted_returns: Vec<f64> = portfolio_returns.iter().copied().collect();
        sorted_returns.sort_by(|a, b| a.partial_cmp(b).unwrap());

        let alpha_idx = ((1.0 - confidence_level) * n_obs as f64).ceil() as usize;
        let tail_returns = &sorted_returns[..alpha_idx.min(n_obs)];

        if tail_returns.is_empty() {
            return 0.0;
        }

        -tail_returns.iter().sum::<f64>() / tail_returns.len() as f64
    }
}