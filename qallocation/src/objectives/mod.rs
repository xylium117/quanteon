//! Objective functions for portfolio optimization
//!
//! This module provides a unified interface for various portfolio
//! optimization objectives including mean-variance, CVaR, risk parity,
//! maximum diversification, entropy regularization, and more.

pub mod cvar;
pub mod entropy;
pub mod max_diversification;
pub mod max_return;
pub mod max_sharpe;
pub mod mean_variance;
pub mod min_variance;
pub mod risk_parity;

// Re-export objective types
pub use cvar::CVaRObjective;
pub use entropy::EntropyObjective;
pub use max_diversification::MaxDiversificationObjective;
pub use max_return::MaxReturnObjective;
pub use max_sharpe::MaxSharpeObjective;
pub use mean_variance::MeanVarianceObjective;
pub use min_variance::MinVarianceObjective;
pub use risk_parity::RiskParityObjective;

use crate::types::{
    CovarianceMatrix, DMatrix, DVector, ExpectedReturns, ObjectiveConfig, ObjectiveDirection,
    ObjectiveError, ObjectiveType, Weights,
};

/// Objective function trait
pub trait ObjectiveFunction: Send + Sync {
    /// Objective type
    fn objective_type(&self) -> ObjectiveType;

    /// Objective direction
    fn direction(&self) -> ObjectiveDirection;

    /// Compute objective value
    fn value(
        &self,
        weights: &Weights,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<f64, ObjectiveError>;

    /// Compute gradient
    #[allow(clippy::type_complexity)]
    fn gradient(
        &self,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> Result<Box<dyn Fn(&Weights) -> Weights + Send + Sync>, ObjectiveError>;

    /// Quadratic term for QP (P matrix)
    fn quadratic_term(&self, covariance: &CovarianceMatrix)
        -> Result<DMatrix<f64>, ObjectiveError>;

    /// Linear term for QP (q vector)
    fn linear_term(
        &self,
        expected_returns: &ExpectedReturns,
    ) -> Result<DVector<f64>, ObjectiveError>;
}

/// Create objective function from config
pub fn create_objective(config: ObjectiveConfig) -> Box<dyn ObjectiveFunction> {
    use crate::objectives::{
        CVaRObjective, EntropyObjective, MaxDiversificationObjective, MaxReturnObjective,
        MaxSharpeObjective, MeanVarianceObjective, MinVarianceObjective, RiskParityObjective,
    };

    match config.objective_type {
        ObjectiveType::MeanVariance => Box::new(MeanVarianceObjective::new(config)),
        ObjectiveType::CVaR => Box::new(CVaRObjective::new(config)),
        ObjectiveType::RiskParity => Box::new(RiskParityObjective::new(config)),
        ObjectiveType::MaxDiversification => Box::new(MaxDiversificationObjective::new(config)),
        ObjectiveType::Entropy => Box::new(EntropyObjective::new(config)),
        ObjectiveType::MaxSharpe => Box::new(MaxSharpeObjective::new(config)),
        ObjectiveType::MinVariance => Box::new(MinVarianceObjective::new(config)),
        ObjectiveType::MaxReturn => Box::new(MaxReturnObjective::new(config)),
        ObjectiveType::Custom => Box::new(MeanVarianceObjective::new(config)),
    }
}

/// Utility functions for objectives
pub mod utils {
    use super::*;
    use nalgebra::DVector;

    /// Portfolio variance: w' * Σ * w
    pub fn portfolio_variance(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        weights.dot(&(covariance * weights))
    }

    /// Portfolio volatility: sqrt(w' * Σ * w)
    pub fn portfolio_volatility(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        portfolio_variance(weights, covariance).sqrt()
    }

    /// Portfolio expected return: w' * μ
    pub fn portfolio_return(weights: &Weights, expected_returns: &ExpectedReturns) -> f64 {
        weights.dot(expected_returns)
    }

    /// Marginal risk contribution: Σ * w
    pub fn marginal_risk(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
        covariance * weights
    }

    /// Component risk contribution: w_i * (Σ * w)_i
    pub fn component_risk(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
        weights.component_mul(&marginal_risk(weights, covariance))
    }

    /// Risk contribution percentage
    pub fn risk_contribution_pct(weights: &Weights, covariance: &CovarianceMatrix) -> Weights {
        let comp = component_risk(weights, covariance);
        let total = comp.sum();
        if total > 0.0 {
            comp / total
        } else {
            DVector::zeros(weights.len())
        }
    }

    /// Diversification ratio
    pub fn diversification_ratio(weights: &Weights, covariance: &CovarianceMatrix) -> f64 {
        let weighted_vol = weights
            .component_mul(&covariance.diagonal().map(f64::sqrt))
            .sum();
        let port_vol = portfolio_volatility(weights, covariance);
        if port_vol > 0.0 {
            weighted_vol / port_vol
        } else {
            1.0
        }
    }

    /// Effective number of bets (entropy)
    pub fn effective_bets(weights: &Weights) -> f64 {
        let entropy = -weights
            .iter()
            .filter(|&&w| w > 1e-10)
            .map(|&w| w * w.ln())
            .sum::<f64>();
        entropy.exp()
    }

    /// Concentration (Herfindahl-Hirschman Index)
    pub fn concentration(weights: &Weights) -> f64 {
        weights.iter().map(|&w| w * w).sum()
    }

    /// Turnover
    pub fn turnover(current: &Weights, previous: &Weights) -> f64 {
        (current - previous).abs().sum()
    }

    /// Transaction costs (linear model)
    pub fn transaction_costs(weights: &Weights, previous: &Weights, costs: &DVector<f64>) -> f64 {
        (weights - previous).abs().component_mul(costs).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DMatrix, DVector, ObjectiveConfig, ObjectiveType};

    #[test]
    fn test_create_objective() {
        let config = ObjectiveConfig {
            objective_type: ObjectiveType::MeanVariance,
            risk_aversion: Some(1.0),
            ..Default::default()
        };
        let obj = create_objective(config);
        assert_eq!(obj.objective_type(), ObjectiveType::MeanVariance);
    }

    #[test]
    fn test_utils() {
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let cov = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let var = utils::portfolio_variance(&weights, &cov);
        let vol = utils::portfolio_volatility(&weights, &cov);
        let ret = utils::portfolio_return(&weights, &returns);
        let marg = utils::marginal_risk(&weights, &cov);
        let comp = utils::component_risk(&weights, &cov);
        let div = utils::diversification_ratio(&weights, &cov);
        let eb = utils::effective_bets(&weights);
        let conc = utils::concentration(&weights);

        assert!(var > 0.0);
        assert!(vol > 0.0);
        assert!(ret > 0.0);
        assert_eq!(marg.len(), 3);
        assert!((comp.sum() - var).abs() < 1e-10);
        assert!(div >= 1.0);
        assert!(eb > 0.0);
        assert!(conc > 0.0 && conc <= 1.0);
    }
}
