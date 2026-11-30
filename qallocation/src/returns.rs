//! Expected returns estimation
//!
//! Multiple methods for estimating expected returns including
//! sample mean, CAPM, factor models, Black-Litterman, and shrinkage.

use crate::types::{
    BlackLittermanConfig, BlackLittermanResult, DMatrix, DVector, ExpectedReturns,
    ExpectedReturnsMethod,
};
use nalgebra::Cholesky;
use thiserror::Error;

// Local covariance function
fn cov(x: &[f64], y: &[f64]) -> f64 {
    let n = x.len().min(y.len());
    if n == 0 {
        return 0.0;
    }
    let mean_x = x.iter().sum::<f64>() / n as f64;
    let mean_y = y.iter().sum::<f64>() / n as f64;
    let sum = x
        .iter()
        .zip(y.iter())
        .map(|(&xi, &yi)| (xi - mean_x) * (yi - mean_y))
        .sum::<f64>();
    sum / (n - 1).max(1) as f64
}

// Local mean function
fn mean(data: &[f64]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    data.iter().sum::<f64>() / data.len() as f64
}

/// Returns estimator trait
pub trait ReturnsEstimator {
    fn estimate(&self, returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError>;
    fn method(&self) -> ExpectedReturnsMethod;
}

/// Factory for creating returns estimators
pub struct ReturnsEstimatorFactory;

impl ReturnsEstimatorFactory {
    pub fn create(method: ExpectedReturnsMethod) -> Box<dyn ReturnsEstimator> {
        match method {
            ExpectedReturnsMethod::SampleMean => Box::new(SampleMeanEstimator),
            ExpectedReturnsMethod::CAPM => Box::new(CAPMEstimator),
            ExpectedReturnsMethod::FactorModel => Box::new(FactorModelEstimator::new()),
            ExpectedReturnsMethod::BlackLitterman => Box::new(BlackLittermanEstimator::default()),
            ExpectedReturnsMethod::Shrinkage => Box::new(ShrinkageEstimator::new()),
            ExpectedReturnsMethod::Custom => Box::new(SampleMeanEstimator), // fallback
        }
    }
}

/// Sample mean estimator
pub struct SampleMeanEstimator;

impl ReturnsEstimator for SampleMeanEstimator {
    fn estimate(&self, returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError> {
        let n_assets = returns.ncols();
        let mut mu = DVector::zeros(n_assets);

        for j in 0..n_assets {
            let col: Vec<f64> = returns.column(j).iter().copied().collect();
            mu[j] = mean(&col);
        }

        Ok(mu)
    }

    fn method(&self) -> ExpectedReturnsMethod {
        ExpectedReturnsMethod::SampleMean
    }
}

/// CAPM estimator
pub struct CAPMEstimator;

impl ReturnsEstimator for CAPMEstimator {
    fn estimate(&self, returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError> {
        if returns.ncols() < 2 {
            return Err(ReturnsError::InsufficientAssets);
        }

        // Last column is market
        let market_returns = returns.column(returns.ncols() - 1);
        let market_mean = mean(&market_returns.iter().copied().collect::<Vec<_>>());

        // Risk-free rate (assume 0 for now, could be parameter)
        let rf = 0.02;

        let n_assets = returns.ncols() - 1;
        let mut mu = DVector::zeros(n_assets);

        let market_var = {
            let mkt: Vec<f64> = market_returns.iter().copied().collect();
            cov(&mkt, &mkt)
        };

        for j in 0..n_assets {
            let asset_returns: Vec<f64> = returns.column(j).iter().copied().collect();
            let beta = cov(
                &asset_returns,
                &market_returns.iter().copied().collect::<Vec<_>>(),
            ) / market_var;
            mu[j] = rf + beta * (market_mean - rf);
        }

        Ok(mu)
    }

    fn method(&self) -> ExpectedReturnsMethod {
        ExpectedReturnsMethod::CAPM
    }
}

/// Factor model estimator
pub struct FactorModelEstimator {
    n_factors: Option<usize>,
}

impl FactorModelEstimator {
    pub fn new() -> Self {
        Self { n_factors: None }
    }

    pub fn with_factors(mut self, n: usize) -> Self {
        self.n_factors = Some(n);
        self
    }
}

impl Default for FactorModelEstimator {
    fn default() -> Self {
        Self::new()
    }
}

impl ReturnsEstimator for FactorModelEstimator {
    fn estimate(&self, returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError> {
        let n_assets = returns.ncols();
        let n_factors = self
            .n_factors
            .unwrap_or((n_assets as f64).sqrt().ceil() as usize)
            .min(n_assets);

        // PCA on returns
        let centered = returns.row_mean_center();
        let cov = centered.transpose() * &centered / (returns.nrows() - 1) as f64;

        let eigen = nalgebra::SymmetricEigen::new(cov);
        let _eigenvalues = eigen.eigenvalues;
        let eigenvectors = eigen.eigenvectors;

        // Take top k factors
        let factor_loadings = eigenvectors.columns(n_assets - n_factors, n_factors);
        let factor_returns = &centered * &factor_loadings;

        // Factor expected returns
        let mut factor_mu = DVector::zeros(n_factors);
        for k in 0..n_factors {
            let fr: Vec<f64> = factor_returns.column(k).iter().copied().collect();
            factor_mu[k] = mean(&fr);
        }

        // Asset expected returns = loadings * factor_mu
        let mu = &factor_loadings * &factor_mu;

        Ok(mu)
    }

    fn method(&self) -> ExpectedReturnsMethod {
        ExpectedReturnsMethod::FactorModel
    }
}

/// Shrinkage estimator (James-Stein)
pub struct ShrinkageEstimator {
    shrinkage_target: Option<f64>,
    shrinkage_intensity: Option<f64>,
}

impl ShrinkageEstimator {
    pub fn new() -> Self {
        Self {
            shrinkage_target: None,
            shrinkage_intensity: None,
        }
    }

    pub fn with_target(mut self, target: f64) -> Self {
        self.shrinkage_target = Some(target);
        self
    }

    pub fn with_intensity(mut self, intensity: f64) -> Self {
        self.shrinkage_intensity = Some(intensity.clamp(0.0, 1.0));
        self
    }
}

impl Default for ShrinkageEstimator {
    fn default() -> Self {
        Self::new()
    }
}

impl ReturnsEstimator for ShrinkageEstimator {
    fn estimate(&self, returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError> {
        let sample_mu = SampleMeanEstimator.estimate(returns)?;

        // Default shrinkage target: global mean
        let target = self.shrinkage_target.unwrap_or_else(|| sample_mu.mean());

        // Optimal shrinkage intensity (Ledoit-Wolf style)
        let intensity = self.shrinkage_intensity.unwrap_or_else(|| {
            let n = returns.nrows() as f64;
            let p = returns.ncols() as f64;
            let sample_var = sample_mu.variance();
            if sample_var > 0.0 {
                ((p - 2.0) / n * sample_var).min(1.0).max(0.0)
            } else {
                1.0
            }
        });

        let shrunk = &sample_mu * (1.0 - intensity)
            + DVector::from_element(sample_mu.len(), target) * intensity;
        Ok(shrunk)
    }

    fn method(&self) -> ExpectedReturnsMethod {
        ExpectedReturnsMethod::Shrinkage
    }
}

/// Black-Litterman estimator
pub struct BlackLittermanEstimator {
    config: BlackLittermanConfig,
}

impl BlackLittermanEstimator {
    pub fn new(config: BlackLittermanConfig) -> Self {
        Self { config }
    }
}

impl Default for BlackLittermanEstimator {
    fn default() -> Self {
        let n = 3; // placeholder
        Self {
            config: BlackLittermanConfig {
                prior_covariance: DMatrix::identity(n, n) * 0.01,
                risk_aversion: 1.0,
                market_weights: DVector::from_element(n, 1.0 / n as f64),
                views: Vec::new(),
                tau: Some(0.05),
            },
        }
    }
}

impl BlackLittermanEstimator {
    pub fn estimate(&self) -> Result<BlackLittermanResult, ReturnsError> {
        let n = self.config.prior_covariance.nrows();
        let tau = self.config.tau.unwrap_or(1.0 / n as f64);

        // Implied equilibrium returns: π = λ * Σ * w_mkt
        let pi =
            &self.config.prior_covariance * &self.config.market_weights * self.config.risk_aversion;

        if self.config.views.is_empty() {
            return Ok(BlackLittermanResult {
                posterior_returns: pi.clone(),
                posterior_covariance: self.config.prior_covariance.clone(),
                implied_returns: pi,
                view_implied_returns: DVector::zeros(n),
            });
        }

        // Build view matrix P and view vector Q
        let k = self.config.views.len();
        let mut p = DMatrix::zeros(k, n);
        let mut q = DVector::zeros(k);
        let mut omega = DMatrix::zeros(k, k);

        for (i, view) in self.config.views.iter().enumerate() {
            p.row_mut(i).copy_from(&view.portfolio.transpose());
            q[i] = view.expected_return;
            omega[(i, i)] = 1.0 / view.confidence;
        }

        // Ω = diag(1/confidence) * (P * τΣ * P') * diag(1/confidence) - wait, standard is:
        // Ω = diag(p_i' * τΣ * p_i / confidence_i)
        for i in 0..k {
            let pi = p.row(i);
            omega[(i, i)] = (pi * &(tau * &self.config.prior_covariance) * pi.transpose())[(0, 0)]
                / self.config.views[i].confidence;
        }

        // τΣ * P' * (P * τΣ * P' + Ω)^-1
        let tau_sigma = tau * &self.config.prior_covariance;
        let middle = &p * &tau_sigma * p.transpose() + &omega;

        let chol = Cholesky::new(middle).ok_or(ReturnsError::SingularMatrix)?;
        let inv_middle = chol.inverse();

        // Posterior returns: μ = π + τΣ * P' * (P * τΣ * P' + Ω)^-1 * (Q - P * π)
        let correction = &tau_sigma * p.transpose() * &inv_middle * &(q - &p * &pi);
        let posterior_returns = &pi + &correction;

        // Posterior covariance: Σ_post = Σ - τΣ * P' * (P * τΣ * P' + Ω)^-1 * P * τΣ
        let posterior_covariance = &self.config.prior_covariance
            - &tau_sigma * p.transpose() * &inv_middle * &p * &tau_sigma;

        // View-implied returns
        let view_implied = &p * &posterior_returns;

        Ok(BlackLittermanResult {
            posterior_returns,
            posterior_covariance,
            implied_returns: pi,
            view_implied_returns: view_implied,
        })
    }
}

impl ReturnsEstimator for BlackLittermanEstimator {
    fn estimate(&self, _returns: &DMatrix<f64>) -> Result<ExpectedReturns, ReturnsError> {
        self.estimate().map(|r| r.posterior_returns)
    }

    fn method(&self) -> ExpectedReturnsMethod {
        ExpectedReturnsMethod::BlackLitterman
    }
}

/// Expected returns errors
#[derive(Debug, Error)]
pub enum ReturnsError {
    #[error("Insufficient assets for estimation")]
    InsufficientAssets,
    #[error("Singular matrix in estimation")]
    SingularMatrix,
    #[error("Dimension mismatch: {0}")]
    DimensionMismatch(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("Estimation failed: {0}")]
    EstimationFailed(String),
}

/// Extension trait for DMatrix
trait MatrixExt {
    fn row_mean_center(&self) -> Self;
}

impl MatrixExt for DMatrix<f64> {
    fn row_mean_center(&self) -> Self {
        let nrows = self.nrows();
        let ncols = self.ncols();
        let mut row_means = DVector::zeros(nrows);

        // Compute row means manually
        for i in 0..nrows {
            let mut sum = 0.0;
            for j in 0..ncols {
                sum += self[(i, j)];
            }
            row_means[i] = sum / ncols as f64;
        }

        let mut centered = self.clone();
        for i in 0..nrows {
            let mean = row_means[i];
            for j in 0..ncols {
                centered[(i, j)] -= mean;
            }
        }
        centered
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BLView;
    use nalgebra::{DMatrix, DVector};

    #[test]
    fn test_sample_mean() {
        let returns = DMatrix::from_row_slice(
            4,
            3,
            &[
                0.01, 0.02, 0.015, 0.02, 0.01, 0.01, -0.01, 0.03, 0.02, 0.015, 0.01, 0.005,
            ],
        );

        let estimator = SampleMeanEstimator;
        let mu = estimator.estimate(&returns).unwrap();

        assert_eq!(mu.len(), 3);
        assert!((mu[0] - 0.00875).abs() < 1e-4);
    }

    #[test]
    fn test_shrinkage() {
        let returns = DMatrix::from_row_slice(
            10,
            3,
            &[
                0.01, 0.02, 0.015, 0.02, 0.01, 0.01, -0.01, 0.03, 0.02, 0.015, 0.01, 0.005, 0.02,
                -0.01, 0.01, 0.01, 0.02, -0.01, 0.03, 0.01, 0.02, -0.02, 0.01, 0.01, 0.01, 0.015,
                0.005, 0.02, 0.005, 0.01,
            ],
        );

        let estimator = ShrinkageEstimator::new().with_intensity(0.5);
        let mu = estimator.estimate(&returns).unwrap();

        let sample = SampleMeanEstimator.estimate(&returns).unwrap();
        let target = sample.mean();
        let expected = &sample * 0.5 + DVector::from_element(3, target) * 0.5;

        for i in 0..3 {
            assert!((mu[i] - expected[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn test_black_litterman() {
        let n = 3;
        let prior_cov = DMatrix::from_row_slice(
            n,
            n,
            &[0.04, 0.01, 0.005, 0.01, 0.03, 0.003, 0.005, 0.003, 0.02],
        );
        let market_weights = DVector::from_vec(vec![0.5, 0.3, 0.2]);
        let risk_aversion = 2.5;

        let views = vec![BLView {
            portfolio: DVector::from_vec(vec![1.0, -1.0, 0.0]),
            expected_return: 0.05,
            confidence: 10.0,
        }];

        let config = BlackLittermanConfig {
            prior_covariance: prior_cov,
            risk_aversion,
            market_weights,
            views,
            tau: Some(0.05),
        };

        let estimator = BlackLittermanEstimator::new(config);
        let result = estimator.estimate().unwrap();

        assert_eq!(result.posterior_returns.len(), 3);
        assert_eq!(result.posterior_covariance.nrows(), 3);
        assert!(result.posterior_returns.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn test_factor_model() {
        let returns = DMatrix::from_row_slice(
            20,
            5,
            &[
                0.01, 0.02, 0.015, 0.01, 0.02, 0.02, 0.01, 0.01, 0.02, 0.01, -0.01, 0.03, 0.02,
                -0.01, 0.03, 0.015, 0.01, 0.005, 0.015, 0.01, 0.02, -0.01, 0.01, 0.02, -0.01, 0.01,
                0.02, -0.01, 0.01, 0.02, 0.03, 0.01, 0.02, 0.03, 0.01, -0.02, 0.01, 0.01, -0.02,
                0.01, 0.01, 0.015, 0.005, 0.01, 0.015, 0.02, 0.005, 0.01, 0.02, 0.005, 0.01, -0.02,
                0.01, 0.01, -0.02, -0.01, 0.01, -0.02, -0.01, 0.01, 0.02, 0.02, 0.01, 0.02, 0.02,
                0.01, -0.01, 0.02, 0.01, -0.01, 0.005, 0.02, 0.01, 0.005, 0.02, -0.01, 0.005,
                -0.01, -0.01, 0.005, 0.02, 0.015, 0.005, 0.02, 0.015, 0.01, 0.02, 0.01, 0.01, 0.02,
                0.015, 0.005, 0.02, 0.015, 0.005, -0.005, 0.01, 0.015, -0.005, 0.01,
            ],
        );

        let estimator = FactorModelEstimator::new().with_factors(2);
        let mu = estimator.estimate(&returns).unwrap();

        assert_eq!(mu.len(), 5);
        assert!(mu.iter().all(|x| x.is_finite()));
    }
}
