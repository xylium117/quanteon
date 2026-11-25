//! Portfolio Objective Functions
//!
//! Implementation of standard portfolio optimization objectives:
//! - Mean-Variance
//! - CVaR (Conditional Value at Risk)
//! - Risk Parity
//! - Maximum Diversification
//! - Entropy Regularization
//! - Maximum Sharpe Ratio
//! - Minimum Variance
//! - Maximum Return

pub mod mean_variance;
pub mod cvar;
pub mod risk_parity;
pub mod max_diversification;
pub mod entropy;
pub mod max_sharpe;
pub mod min_variance;
pub mod max_return;

use crate::types::*;
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Errors that can occur in objective functions
#[derive(Error, Debug, Clone, Serialize, Deserialize)]
pub enum ObjectiveError {
    #[error("Invalid parameters: {0}")]
    InvalidParameters(String),
    #[error("Numerical error in {operation}: {message}")]
    NumericalError { operation: String, message: String },
    #[error("Dimension mismatch: expected {expected}, got {actual}")]
    DimensionMismatch { expected: String, actual: String },
    #[error("Optimization failed: {reason}")]
    OptimizationFailed { reason: String },
}

/// Objective function trait - evaluates portfolio quality
pub trait ObjectiveFunction: Send + Sync + std::fmt::Debug {
    /// Unique identifier for this objective
    fn id(&self) -> &str;
    /// Human-readable name
    fn name(&self) -> &str;
    /// Objective type
    fn objective_type(&self) -> ObjectiveType;
    /// Configuration
    fn config(&self) -> &ObjectiveConfig;

    /// Evaluate objective at given weights
    /// Returns objective value (higher = better for maximization)
    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64;

    /// Gradient of objective w.r.t. weights
    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights;

    /// Hessian of objective w.r.t. weights (for second-order methods)
    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix>;

    /// Check if objective is convex (for solver selection)
    fn is_convex(&self) -> bool;

    /// Get objective direction
    fn direction(&self) -> ObjectiveDirection;
}

/// Objective direction
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveDirection {
    Maximize,
    Minimize,
}

/// Objective function factory
pub fn create_objective(config: ObjectiveConfig) -> Result<Box<dyn ObjectiveFunction>, ObjectiveError> {
    match config.objective_type {
        ObjectiveType::MeanVariance => {
            let risk_aversion = config.risk_aversion.unwrap_or(1.0);
            Ok(Box::new(mean_variance::MeanVarianceObjective::new(risk_aversion)))
        }
        ObjectiveType::CVaR => {
            let confidence_level = config.confidence_level.unwrap_or(0.95);
            Ok(Box::new(cvar::CVaRObjective::new(confidence_level)))
        }
        ObjectiveType::RiskParity => {
            Ok(Box::new(risk_parity::RiskParityObjective::new()))
        }
        ObjectiveType::MaxDiversification => {
            Ok(Box::new(max_diversification::MaxDiversificationObjective::new()))
        }
        ObjectiveType::Entropy => {
            let temperature = config.custom_params.as_ref()
                .and_then(|p| p.get("temperature"))
                .copied()
                .unwrap_or(1.0);
            Ok(Box::new(entropy::EntropyObjective::new(temperature)))
        }
        ObjectiveType::MaxSharpe => {
            let risk_free_rate = config.custom_params.as_ref()
                .and_then(|p| p.get("risk_free_rate"))
                .copied()
                .unwrap_or(0.0);
            Ok(Box::new(max_sharpe::MaxSharpeObjective::new(risk_free_rate)))
        }
        ObjectiveType::MinVariance => {
            let target_return = config.target_return;
            Ok(Box::new(min_variance::MinVarianceObjective::new(target_return)))
        }
        ObjectiveType::MaxReturn => {
            let target_risk = config.target_risk;
            Ok(Box::new(max_return::MaxReturnObjective::new(target_risk)))
        }
        ObjectiveType::Custom => {
            Err(ObjectiveError::InvalidParameters("Custom objectives must be created directly".to_string()))
        }
    }
}

/// Create a custom objective function
pub fn create_custom_objective<F, G, H>(
    id: String,
    name: String,
    evaluate: F,
    gradient: G,
    hessian: Option<H>,
    direction: ObjectiveDirection,
    config: Option<ObjectiveConfig>,
) -> Box<dyn ObjectiveFunction>
where
    F: Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> f64 + Send + Sync + 'static,
    G: Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> Weights + Send + Sync + 'static,
    H: Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> CovarianceMatrix + Send + Sync + 'static,
{
    Box::new(CustomObjective {
        id,
        name,
        evaluate: Box::new(evaluate),
        gradient: Box::new(gradient),
        hessian: hessian.map(|h| Box::new(h) as Box<dyn Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> CovarianceMatrix + Send + Sync>),
        direction,
        config: config.unwrap_or_default(),
    })
}

struct CustomObjective {
    id: String,
    name: String,
    evaluate: Box<dyn Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> f64 + Send + Sync>,
    gradient: Box<dyn Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> Weights + Send + Sync>,
    hessian: Option<Box<dyn Fn(&Weights, &ExpectedReturns, &CovarianceMatrix) -> CovarianceMatrix + Send + Sync>>,
    direction: ObjectiveDirection,
    config: ObjectiveConfig,
}

impl std::fmt::Debug for CustomObjective {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CustomObjective")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("direction", &self.direction)
            .finish()
    }
}

impl ObjectiveFunction for CustomObjective {
    fn id(&self) -> &str { &self.id }
    fn name(&self) -> &str { &self.name }
    fn objective_type(&self) -> ObjectiveType { ObjectiveType::Custom }
    fn config(&self) -> &ObjectiveConfig { &self.config }

    fn evaluate(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> f64 {
        (self.evaluate)(weights, expected_returns, covariance)
    }

    fn gradient(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Weights {
        (self.gradient)(weights, expected_returns, covariance)
    }

    fn hessian(&self, weights: &Weights, expected_returns: &ExpectedReturns, covariance: &CovarianceMatrix) -> Option<CovarianceMatrix> {
        self.hessian.as_ref().map(|h| h(weights, expected_returns, covariance))
    }

    fn is_convex(&self) -> bool { false }

    fn direction(&self) -> ObjectiveDirection { self.direction }
}

/// Utility functions for objective evaluation
pub mod utils {
    use super::*;
    use nalgebra::{DMatrix, DVector};

    /// Compute portfolio variance: w'Σw
    pub fn portfolio_variance(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        (weights.transpose() * covariance * weights)[(0, 0)]
    }

    /// Compute portfolio expected return: w'μ
    pub fn portfolio_return(weights: &Weights, expected_returns: &ExpectedReturns) -> f64 {
        weights.dot(expected_returns)
    }

    /// Compute portfolio volatility: sqrt(w'Σw)
    pub fn portfolio_volatility(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        portfolio_variance(weights, covariance).sqrt()
    }

    /// Compute gradient of portfolio variance: 2 * Σw
    pub fn variance_gradient(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
        2.0 * covariance * weights
    }

    /// Compute gradient of portfolio return: μ
    pub fn return_gradient(expected_returns: &ExpectedReturns) -> Weights {
        expected_returns.clone()
    }

    /// Compute Hessian of portfolio variance: 2 * Σ
    pub fn variance_hessian(covariance: &CovarianceMatrix) -> CovarianceMatrix {
        2.0 * covariance
    }

    /// Compute Sharpe ratio
    pub fn sharpe_ratio(
        weights: &Weights,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        risk_free_rate: f64,
    ) -> f64 {
        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);
        if vol == 0.0 { 0.0 } else { (ret - risk_free_rate) / vol }
    }

    /// Compute gradient of Sharpe ratio
    pub fn sharpe_ratio_gradient(
        weights: &Weights,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        risk_free_rate: f64,
    ) -> Weights {
        let n = weights.len();
        let ret = portfolio_return(weights, expected_returns);
        let vol = portfolio_volatility(weights, covariance);
        let var_grad = variance_gradient(weights, covariance);
        let ret_grad = return_gradient(expected_returns);

        let mut grad = DVector::zeros(n);
        if vol == 0.0 { return grad; }

        let excess_return = ret - risk_free_rate;
        for i in 0..n {
            grad[i] = (ret_grad[i] * vol - excess_return * var_grad[i] / (2.0 * vol)) / (vol * vol);
        }
        grad
    }

    /// Compute diversification ratio: (w'σ) / sqrt(w'Σw)
    /// where σ is the vector of asset volatilities
    pub fn diversification_ratio(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        let n = weights.len();
        let asset_vols = DVector::from_iterator(n, (0..n).map(|i| covariance[(i, i)].sqrt()));

        let weighted_avg_vol = weights.dot(&asset_vols);
        let port_vol = portfolio_volatility(weights, covariance);
        if port_vol == 0.0 { 0.0 } else { weighted_avg_vol / port_vol }
    }

    /// Compute risk contributions: w_i * (Σw)_i / (w'Σw)
    pub fn risk_contributions(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
        let n = weights.len();
        let port_var = portfolio_variance(weights, covariance);
        let mut contributions = DVector::zeros(n);

        if port_var == 0.0 { return contributions; }

        let sigma_w = covariance * weights;
        for i in 0..n {
            contributions[i] = weights[i] * sigma_w[i] / port_var;
        }
        contributions
    }

    /// Compute entropy of portfolio weights: -Σ w_i log(w_i)
    pub fn portfolio_entropy(weights: &Weights) -> f64 {
        let mut entropy = 0.0;
        for w in weights.iter() {
            if *w > 0.0 {
                entropy -= w * w.ln();
            }
        }
        entropy
    }

    /// Compute gradient of entropy: -log(w) - 1
    pub fn entropy_gradient(weights: &Weights) -> Weights {
        let n = weights.len();
        let mut grad = DVector::zeros(n);
        for i in 0..n {
            let w = weights[i];
            grad[i] = if w > 0.0 { -(w.ln() + 1.0) } else { 0.0 };
        }
        grad
    }

    /// Compute Hessian of entropy: -diag(1/w)
    pub fn entropy_hessian(weights: &Weights) -> CovarianceMatrix {
        let n = weights.len();
        let mut hess = DMatrix::zeros(n, n);
        for i in 0..n {
            let w = weights[i];
            hess[(i, i)] = if w > 0.0 { -1.0 / w } else { 0.0 };
        }
        hess
    }
}

// Re-export all objective implementations
pub use mean_variance::MeanVarianceObjective;
pub use cvar::CVaRObjective;
pub use risk_parity::RiskParityObjective;
pub use max_diversification::MaxDiversificationObjective;
pub use entropy::EntropyObjective;
pub use max_sharpe::MaxSharpeObjective;
pub use min_variance::MinVarianceObjective;
pub use max_return::MaxReturnObjective;