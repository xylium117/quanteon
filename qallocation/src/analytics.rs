//! Portfolio analytics and performance metrics
//!
//! This module provides comprehensive portfolio analytics including
//! risk decomposition, performance metrics, efficient frontier, and attribution.

use crate::types::{
    CovarianceMatrix, DMatrix, DVector, EfficientFrontier, ExpectedReturns, FrontierPoint,
    PortfolioMetrics, RiskDecomposition, Weights,
};
use nalgebra::SymmetricEigen;
use serde::{Deserialize, Serialize};
use thiserror::Error;

// Local statistical functions
fn mean(data: &[f64]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    data.iter().sum::<f64>() / data.len() as f64
}

fn std(data: &[f64]) -> f64 {
    if data.len() < 2 {
        return 0.0;
    }
    let m = mean(data);
    let variance = data.iter().map(|&x| (x - m).powi(2)).sum::<f64>() / (data.len() - 1) as f64;
    variance.sqrt()
}

/// Portfolio analytics engine
pub struct PortfolioAnalytics;

impl PortfolioAnalytics {
    /// Compute comprehensive portfolio metrics
    pub fn compute_metrics(
        weights: &Weights,
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        returns_history: Option<&DMatrix<f64>>,
        risk_free_rate: f64,
    ) -> Result<PortfolioMetrics, AnalyticsError> {
        let n = weights.len();

        if expected_returns.len() != n || covariance.nrows() != n {
            return Err(AnalyticsError::DimensionMismatch);
        }

        // Expected return
        let expected_return = weights.dot(expected_returns);

        // Portfolio variance and volatility
        let variance = weights.dot(&(covariance * weights));
        let volatility = variance.sqrt();

        // Sharpe ratio
        let sharpe_ratio = if volatility > 0.0 {
            (expected_return - risk_free_rate) / volatility
        } else {
            0.0
        };

        // Compute higher moments if history provided
        let (skewness, kurtosis, sortino_ratio, cvar, var_95, max_drawdown, calmar_ratio) =
            if let Some(history) = returns_history {
                Self::compute_higher_moments(weights, history, risk_free_rate)?
            } else {
                (0.0, 3.0, sharpe_ratio, 0.0, 0.0, 0.0, 0.0)
            };

        // Diversification ratio
        let weighted_vol = weights
            .component_mul(&covariance.diagonal().map(f64::sqrt))
            .sum();
        let diversification_ratio = if volatility > 0.0 {
            weighted_vol / volatility
        } else {
            1.0
        };

        // Effective number of bets (using entropy)
        let entropy = -weights
            .iter()
            .filter(|&&w| w > 1e-10)
            .map(|&w| w * w.ln())
            .sum::<f64>();
        let effective_bets = entropy.exp();

        // Concentration (Herfindahl index)
        let concentration = weights.iter().map(|&w| w * w).sum::<f64>();

        Ok(PortfolioMetrics {
            expected_return,
            volatility,
            sharpe_ratio,
            sortino_ratio,
            cvar,
            var: var_95,
            max_drawdown,
            calmar_ratio,
            variance,
            skewness,
            kurtosis,
            diversification_ratio,
            effective_bets,
            concentration,
            turnover: 0.0,
            transaction_costs: 0.0,
        })
    }

    /// Compute higher moments from return history
    fn compute_higher_moments(
        weights: &Weights,
        returns: &DMatrix<f64>,
        risk_free_rate: f64,
    ) -> Result<(f64, f64, f64, f64, f64, f64, f64), AnalyticsError> {
        let n_obs = returns.nrows();
        let portfolio_returns = returns * weights;
        let port_vec: Vec<f64> = portfolio_returns.iter().copied().collect();

        let mean_ret = mean(&port_vec);
        let std_ret = std(&port_vec);

        // Skewness
        let skewness = if std_ret > 0.0 {
            port_vec
                .iter()
                .map(|&r| ((r - mean_ret) / std_ret).powi(3))
                .sum::<f64>()
                / n_obs as f64
        } else {
            0.0
        };

        // Kurtosis
        let kurtosis = if std_ret > 0.0 {
            port_vec
                .iter()
                .map(|&r| ((r - mean_ret) / std_ret).powi(4))
                .sum::<f64>()
                / n_obs as f64
        } else {
            3.0
        };

        // Sortino ratio (downside deviation)
        let downside_returns: Vec<f64> = port_vec
            .iter()
            .filter(|&&r| r < risk_free_rate)
            .map(|&r| r - risk_free_rate)
            .collect();
        let downside_dev = if !downside_returns.is_empty() {
            (downside_returns.iter().map(|x| x * x).sum::<f64>() / downside_returns.len() as f64)
                .sqrt()
        } else {
            0.0
        };
        let sortino = if downside_dev > 0.0 {
            (mean_ret - risk_free_rate) / downside_dev
        } else {
            0.0
        };

        // VaR and CVaR
        let var_95 = Self::var(&port_vec, 0.95);
        let cvar = Self::expected_shortfall(&port_vec, 0.95);

        // Max drawdown
        let mut peak = port_vec[0];
        let mut max_dd = 0.0;
        let mut cum_ret = 1.0;
        for &r in &port_vec {
            cum_ret *= 1.0 + r;
            if cum_ret > peak {
                peak = cum_ret;
            }
            let dd = (peak - cum_ret) / peak;
            if dd > max_dd {
                max_dd = dd;
            }
        }

        // Calmar ratio
        let calmar = if max_dd > 0.0 { mean_ret / max_dd } else { 0.0 };

        Ok((skewness, kurtosis, sortino, cvar, var_95, max_dd, calmar))
    }

    /// Compute risk decomposition
    pub fn risk_decomposition(
        weights: &Weights,
        covariance: &CovarianceMatrix,
        factor_loadings: Option<&DMatrix<f64>>,
        factor_cov: Option<&DMatrix<f64>>,
    ) -> Result<RiskDecomposition, AnalyticsError> {
        let n = weights.len();

        if covariance.nrows() != n {
            return Err(AnalyticsError::DimensionMismatch);
        }

        // Marginal risk contributions
        let marginal_risk = covariance * weights;

        // Component risk contributions
        let component_risk = weights.component_mul(&marginal_risk);

        // Total variance = w' * Σ * w = sum(w_i * (Σ * w)_i) = sum(component_risk)
        let total_variance = component_risk.sum();

        // Risk contribution percentages
        let risk_contribution_pct = if total_variance > 0.0 {
            &component_risk / total_variance
        } else {
            DVector::zeros(n)
        };

        // Factor decomposition if provided
        let (factor_contributions, idiosyncratic_contributions) =
            if let (Some(loadings), Some(f_cov)) = (factor_loadings, factor_cov) {
                let n_factors = loadings.ncols();

                // Factor marginal risk
                let factor_marginal = loadings.transpose() * &marginal_risk;

                // Factor contributions
                let mut factor_contrib = DVector::zeros(n_factors);
                for k in 0..n_factors {
                    let factor_weight = (loadings.column(k).component_mul(weights)).sum();
                    factor_contrib[k] = factor_weight * factor_marginal[k];
                }

                // Idiosyncratic
                let specific_var = covariance - loadings * f_cov * loadings.transpose();
                let idio_marginal = specific_var * weights;
                let idio_contrib = weights.component_mul(&idio_marginal);

                (factor_contrib, idio_contrib)
            } else {
                (DVector::zeros(0), component_risk.clone())
            };

        Ok(RiskDecomposition {
            total_variance,
            factor_contributions,
            idiosyncratic_contributions,
            marginal_risk,
            component_risk,
            risk_contribution_pct,
        })
    }

    /// Compute efficient frontier
    pub fn efficient_frontier(
        expected_returns: &ExpectedReturns,
        covariance: &CovarianceMatrix,
        risk_free_rate: Option<f64>,
        n_points: usize,
        constraints: &[crate::Constraint],
    ) -> Result<EfficientFrontier, AnalyticsError> {
        // Min and max return portfolios
        let min_ret = expected_returns.min();
        let max_ret = expected_returns.max();

        let mut points = Vec::new();

        // Use a simple solver for each target return
        // In production, would use proper QP solver
        for i in 0..n_points {
            let target = min_ret + (max_ret - min_ret) * i as f64 / (n_points - 1) as f64;

            // Solve min variance s.t. return = target
            let w =
                Self::min_variance_for_return(expected_returns, covariance, target, constraints)?;

            let ret = w.dot(expected_returns);
            let vol = (w.dot(&(covariance * &w))).sqrt();
            let sharpe = if vol > 0.0 {
                (ret - risk_free_rate.unwrap_or(0.0)) / vol
            } else {
                0.0
            };

            points.push(FrontierPoint {
                return_: ret,
                risk: vol,
                weights: w,
                sharpe_ratio: sharpe,
            });
        }

        // Find min variance portfolio
        let min_var_idx = points
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| a.risk.partial_cmp(&b.risk).unwrap())
            .map(|(i, _)| i)
            .unwrap_or(0);
        let min_variance = points[min_var_idx].clone();

        // Find max Sharpe portfolio
        let max_sharpe = if risk_free_rate.is_some() {
            points
                .iter()
                .max_by(|a, b| a.sharpe_ratio.partial_cmp(&b.sharpe_ratio).unwrap())
                .cloned()
        } else {
            None
        };

        Ok(EfficientFrontier {
            points,
            min_variance,
            max_sharpe,
            risk_free_rate,
        })
    }

    /// Min variance portfolio for target return
    fn min_variance_for_return(
        _expected_returns: &ExpectedReturns,
        _covariance: &CovarianceMatrix,
        _target_return: f64,
        _constraints: &[crate::Constraint],
    ) -> Result<Weights, AnalyticsError> {
        // This is a placeholder - would use proper QP solver
        // For now, return equal weight
        let n = _expected_returns.len();
        Ok(DVector::from_element(n, 1.0 / n as f64))
    }

    /// Portfolio attribution analysis
    pub fn attribution(
        weights: &Weights,
        benchmark_weights: &Weights,
        asset_returns: &ExpectedReturns,
        benchmark_returns: &ExpectedReturns,
    ) -> AttributionResult {
        let n = weights.len();

        // Allocation effect
        let mut allocation = 0.0;
        for i in 0..n {
            allocation += (weights[i] - benchmark_weights[i])
                * (benchmark_returns[i] - benchmark_returns.mean());
        }

        // Selection effect
        let mut selection = 0.0;
        for i in 0..n {
            selection += benchmark_weights[i] * (asset_returns[i] - benchmark_returns[i]);
        }

        // Interaction effect
        let mut interaction = 0.0;
        for i in 0..n {
            interaction +=
                (weights[i] - benchmark_weights[i]) * (asset_returns[i] - benchmark_returns[i]);
        }

        AttributionResult {
            total_active_return: weights.dot(asset_returns)
                - benchmark_weights.dot(benchmark_returns),
            allocation_effect: allocation,
            selection_effect: selection,
            interaction_effect: interaction,
        }
    }

    /// Turnover calculation
    pub fn turnover(current: &Weights, previous: &Weights) -> f64 {
        (current - previous).abs().sum()
    }

    /// Transaction cost estimation
    pub fn transaction_costs(current: &Weights, previous: &Weights, costs: &DVector<f64>) -> f64 {
        (current - previous).abs().component_mul(costs).sum()
    }

    /// Value at Risk
    fn var(data: &[f64], alpha: f64) -> f64 {
        let mut sorted = data.to_vec();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let idx = ((1.0 - alpha) * sorted.len() as f64).ceil() as usize;
        sorted[idx.min(sorted.len() - 1)]
    }

    /// Expected Shortfall (CVaR)
    fn expected_shortfall(data: &[f64], alpha: f64) -> f64 {
        let var = Self::var(data, alpha);
        let tail: Vec<f64> = data.iter().filter(|&&x| x <= var).copied().collect();
        if tail.is_empty() {
            var
        } else {
            -tail.iter().sum::<f64>() / tail.len() as f64
        }
    }
}

/// Attribution analysis result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttributionResult {
    pub total_active_return: f64,
    pub allocation_effect: f64,
    pub selection_effect: f64,
    pub interaction_effect: f64,
}

/// Portfolio optimization diagnostics
pub struct Diagnostics;

impl Diagnostics {
    /// Check portfolio for common issues
    pub fn check_portfolio(
        weights: &Weights,
        covariance: &CovarianceMatrix,
        expected_returns: &ExpectedReturns,
    ) -> DiagnosticReport {
        let mut issues = Vec::new();
        let mut warnings = Vec::new();

        // Check for extreme weights
        for (i, &w) in weights.iter().enumerate() {
            if w > 0.5 {
                warnings.push(format!("Asset {} has weight > 50%: {:.2}%", i, w * 100.0));
            }
            if w < -0.1 {
                warnings.push(format!(
                    "Asset {} has large short position: {:.2}%",
                    i,
                    w * 100.0
                ));
            }
        }

        // Check concentration
        let hhi = weights.iter().map(|&w| w * w).sum::<f64>();
        if hhi > 0.5 {
            warnings.push(format!("High concentration (HHI = {:.3})", hhi));
        }

        // Check covariance matrix
        let eigen = SymmetricEigen::new(covariance.clone());
        let min_eig = eigen.eigenvalues.min();
        let max_eig = eigen.eigenvalues.max();
        let cond = max_eig / min_eig.max(1e-12);

        if cond > 1e6 {
            warnings.push(format!(
                "Ill-conditioned covariance matrix (cond = {:.2e})",
                cond
            ));
        }

        // Check expected returns
        let ret_range = expected_returns.max() - expected_returns.min();
        if ret_range < 1e-4 {
            warnings.push("Expected returns are nearly identical".to_string());
        }

        // Check for negative variance
        let port_var = weights.dot(&(covariance * weights));
        if port_var < 0.0 {
            issues.push("Negative portfolio variance detected".to_string());
        }

        DiagnosticReport {
            issues,
            warnings,
            condition_number: cond,
            min_eigenvalue: min_eig,
            concentration_hhi: hhi,
        }
    }
}

/// Diagnostic report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticReport {
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
    pub condition_number: f64,
    pub min_eigenvalue: f64,
    pub concentration_hhi: f64,
}

/// Errors for analytics
#[derive(Debug, Error)]
pub enum AnalyticsError {
    #[error("Dimension mismatch")]
    DimensionMismatch,
    #[error("Singular matrix")]
    SingularMatrix,
    #[error("Optimization failed: {0}")]
    OptimizationFailed(String),
    #[error("Insufficient data: {0}")]
    InsufficientData(String),
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{DMatrix, DVector};

    #[test]
    fn test_compute_metrics() {
        let weights = DVector::from_vec(vec![0.4, 0.3, 0.3]);
        let expected_returns = DVector::from_vec(vec![0.12, 0.10, 0.08]);
        let covariance = DMatrix::from_row_slice(
            3,
            3,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );

        let metrics = PortfolioAnalytics::compute_metrics(
            &weights,
            &expected_returns,
            &covariance,
            None,
            0.02,
        )
        .unwrap();

        assert!(metrics.expected_return > 0.0);
        assert!(metrics.volatility > 0.0);
        assert!(metrics.sharpe_ratio > 0.0);
        assert!(metrics.diversification_ratio >= 1.0);
    }

    #[test]
    fn test_risk_decomposition() {
        let weights = DVector::from_vec(vec![0.5, 0.5]);
        let covariance = DMatrix::from_row_slice(2, 2, &[0.04, 0.01, 0.01, 0.03]);

        let decomp =
            PortfolioAnalytics::risk_decomposition(&weights, &covariance, None, None).unwrap();

        assert!(decomp.total_variance > 0.0);
        assert_eq!(decomp.component_risk.len(), 2);
        assert!((decomp.component_risk.sum() - decomp.total_variance).abs() < 1e-10);
    }

    #[test]
    fn test_attribution() {
        let weights = DVector::from_vec(vec![0.5, 0.5]);
        let bench = DVector::from_vec(vec![0.4, 0.6]);
        let asset_ret = DVector::from_vec(vec![0.12, 0.08]);
        let bench_ret = DVector::from_vec(vec![0.10, 0.10]);

        let attr = PortfolioAnalytics::attribution(&weights, &bench, &asset_ret, &bench_ret);

        assert!((attr.total_active_return - 0.0).abs() < 1e-10); // Equal weight vs equal return
    }

    #[test]
    fn test_turnover() {
        let current = DVector::from_vec(vec![0.5, 0.3, 0.2]);
        let previous = DVector::from_vec(vec![0.4, 0.4, 0.2]);

        let turn = PortfolioAnalytics::turnover(&current, &previous);
        assert!((turn - 0.2).abs() < 1e-10);
    }

    #[test]
    fn test_diagnostics() {
        let weights = DVector::from_vec(vec![0.6, 0.4]);
        let covariance = DMatrix::from_row_slice(2, 2, &[0.04, 0.01, 0.01, 0.03]);
        let expected_returns = DVector::from_vec(vec![0.12, 0.10]);

        let report = Diagnostics::check_portfolio(&weights, &covariance, &expected_returns);

        assert!(!report.warnings.is_empty()); // Should warn about concentration
        assert!(report.condition_number > 1.0);
    }
}
