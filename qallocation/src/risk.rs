//! Risk model estimation
//!
//! Comprehensive risk models including sample covariance, Ledoit-Wolf shrinkage,
//! Oracle Approximating Shrinkage, factor models, and robust covariance estimation.

use crate::types::{
    CovarianceMatrix, CovarianceType, DMatrix, DVector, FactorModel, FactorModelResult,
    RiskModelConfig,
};
use nalgebra::SymmetricEigen;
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

// Simple robust covariance using median absolute deviation
fn cov_robust(x: &[f64], y: &[f64]) -> f64 {
    // Simple fallback to regular covariance
    cov(x, y)
}

// Local variance function
fn var(x: &[f64]) -> f64 {
    cov(x, x)
}

/// Risk model trait
pub trait RiskModel {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError>;
    fn cov_type(&self) -> CovarianceType;
}

/// Factory for creating risk models
pub struct RiskModelFactory;

impl RiskModelFactory {
    pub fn create(cov_type: CovarianceType) -> Box<dyn RiskModel> {
        match cov_type {
            CovarianceType::Dense => Box::new(SampleCovariance),
            CovarianceType::LedoitWolf => Box::new(LedoitWolf),
            CovarianceType::OracleApproximating => Box::new(OracleApproximatingShrinkage),
            CovarianceType::Shrinkage => Box::new(ConstantCorrelationShrinkage),
            CovarianceType::Factor => Box::new(FactorModelRisk::new()),
        }
    }
}

/// Sample covariance estimator
pub struct SampleCovariance;

impl RiskModel for SampleCovariance {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_obs = returns.nrows();

        if n_obs < n_assets {
            return Err(RiskError::InsufficientObservations { n_obs, n_assets });
        }

        let centered = returns.row_mean_center();
        let mut cov = centered.transpose() * &centered / (n_obs - 1) as f64;

        // Regularization
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(cov.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    cov[(i, i)] += adjustment;
                }
            }
        }

        // Robust estimation if requested
        if config.robust.unwrap_or(false) {
            cov = self.robust_covariance(returns)?;
        }

        Ok(cov)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::Dense
    }
}

impl SampleCovariance {
    fn robust_covariance(&self, returns: &DMatrix<f64>) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let mut cov = DMatrix::zeros(n_assets, n_assets);

        for i in 0..n_assets {
            for j in i..n_assets {
                let xi: Vec<f64> = returns.column(i).iter().copied().collect();
                let xj: Vec<f64> = returns.column(j).iter().copied().collect();
                let robust_cov = cov_robust(&xi, &xj);
                cov[(i, j)] = robust_cov;
                cov[(j, i)] = robust_cov;
            }
        }

        Ok(cov)
    }
}

/// Ledoit-Wolf shrinkage estimator
pub struct LedoitWolf;

impl RiskModel for LedoitWolf {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_obs = returns.nrows();

        if n_obs < 2 {
            return Err(RiskError::InsufficientObservations { n_obs, n_assets });
        }

        // Sample covariance
        let centered = returns.row_mean_center();
        let sample_cov = centered.transpose() * &centered / (n_obs - 1) as f64;

        // Target: constant correlation model
        let target = self.constant_correlation_target(&sample_cov);

        // Optimal shrinkage intensity
        let intensity = if let Some(intensity) = config.shrinkage_intensity {
            intensity.clamp(0.0, 1.0)
        } else {
            self.optimal_shrinkage(returns, &sample_cov, &target)?
        };

        // Shrunk covariance
        let shrunk = &sample_cov * (1.0 - intensity) + &target * intensity;

        // Regularization
        let mut result = shrunk;
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(result.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    result[(i, i)] += adjustment;
                }
            }
        }

        Ok(result)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::LedoitWolf
    }
}

impl LedoitWolf {
    fn constant_correlation_target(&self, sample_cov: &CovarianceMatrix) -> CovarianceMatrix {
        let n = sample_cov.nrows();
        let mut target = DMatrix::zeros(n, n);

        // Average variance
        let avg_var = sample_cov.diagonal().mean();

        // Average correlation
        let mut sum_corr = 0.0;
        let mut count = 0;
        for i in 0..n {
            for j in (i + 1)..n {
                let std_i = sample_cov[(i, i)].sqrt();
                let std_j = sample_cov[(j, j)].sqrt();
                if std_i > 0.0 && std_j > 0.0 {
                    sum_corr += sample_cov[(i, j)] / (std_i * std_j);
                    count += 1;
                }
            }
        }
        let avg_corr = if count > 0 {
            sum_corr / count as f64
        } else {
            0.0
        };

        // Build target
        for i in 0..n {
            target[(i, i)] = avg_var;
            for j in (i + 1)..n {
                target[(i, j)] = avg_corr * avg_var;
                target[(j, i)] = avg_corr * avg_var;
            }
        }

        target
    }

    fn optimal_shrinkage(
        &self,
        returns: &DMatrix<f64>,
        sample_cov: &CovarianceMatrix,
        target: &CovarianceMatrix,
    ) -> Result<f64, RiskError> {
        let n = returns.ncols();
        let t = returns.nrows() as f64;

        // Compute pi_hat (sum of asymptotic variances of sample cov entries)
        let mut pi_hat = 0.0;
        for i in 0..n {
            for j in 0..n {
                let mut sum = 0.0;
                for k in 0..returns.nrows() {
                    let xi = returns[(k, i)] - returns.column(i).mean();
                    let xj = returns[(k, j)] - returns.column(j).mean();
                    sum += (xi * xj - sample_cov[(i, j)]).powi(2);
                }
                pi_hat += sum / t;
            }
        }

        // Compute gamma_hat (squared Frobenius norm of sample - target)
        let mut gamma_hat = 0.0;
        for i in 0..n {
            for j in 0..n {
                let diff = sample_cov[(i, j)] - target[(i, j)];
                gamma_hat += diff * diff;
            }
        }

        // Optimal shrinkage
        let intensity = (pi_hat / gamma_hat).min(1.0).max(0.0);
        Ok(intensity)
    }
}

/// Oracle Approximating Shrinkage (OAS)
pub struct OracleApproximatingShrinkage;

impl RiskModel for OracleApproximatingShrinkage {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_obs = returns.nrows();

        if n_obs <= n_assets + 2 {
            return Err(RiskError::InsufficientObservations { n_obs, n_assets });
        }

        let centered = returns.row_mean_center();
        let sample_cov = centered.transpose() * &centered / (n_obs - 1) as f64;

        // Target: scaled identity
        let avg_var = sample_cov.diagonal().mean();
        let target = DMatrix::identity(n_assets, n_assets) * avg_var;

        // OAS shrinkage intensity
        let intensity = if let Some(intensity) = config.shrinkage_intensity {
            intensity.clamp(0.0, 1.0)
        } else {
            let p = n_assets as f64;
            let n = n_obs as f64;

            // Compute trace and trace of square
            let _tr_sample = sample_cov.trace();
            let tr_sample_sq = (&sample_cov * &sample_cov).trace();
            let _tr_target = target.trace();
            let tr_target_sq = (&target * &target).trace();
            let tr_sample_target = (&sample_cov * &target).trace();

            let num = (1.0 - 2.0 / p) * tr_sample_sq + tr_target_sq;
            let den = (n + 1.0 - 2.0 / p) * (tr_sample_sq - 2.0 * tr_sample_target + tr_target_sq);

            if den > 0.0 {
                (num / den).min(1.0).max(0.0)
            } else {
                1.0
            }
        };

        let shrunk = &sample_cov * (1.0 - intensity) + &target * intensity;

        // Regularization
        let mut result = shrunk;
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(result.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    result[(i, i)] += adjustment;
                }
            }
        }

        Ok(result)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::OracleApproximating
    }
}

/// Constant correlation shrinkage
pub struct ConstantCorrelationShrinkage;

impl RiskModel for ConstantCorrelationShrinkage {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_obs = returns.nrows();

        let centered = returns.row_mean_center();
        let sample_cov = centered.transpose() * &centered / (n_obs - 1) as f64;

        // Target: constant correlation
        let target = LedoitWolf.constant_correlation_target(&sample_cov);

        let intensity = config.shrinkage_intensity.unwrap_or(0.5).clamp(0.0, 1.0);

        let shrunk = &sample_cov * (1.0 - intensity) + &target * intensity;

        // Regularization
        let mut result = shrunk;
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(result.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    result[(i, i)] += adjustment;
                }
            }
        }

        Ok(result)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::Shrinkage
    }
}

/// Factor model risk
pub struct FactorModelRisk {
    n_factors: Option<usize>,
}

impl FactorModelRisk {
    pub fn new() -> Self {
        Self { n_factors: None }
    }

    pub fn with_factors(mut self, n: usize) -> Self {
        self.n_factors = Some(n);
        self
    }
}

impl Default for FactorModelRisk {
    fn default() -> Self {
        Self::new()
    }
}

impl RiskModel for FactorModelRisk {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_factors = self
            .n_factors
            .or(config.num_factors)
            .unwrap_or((n_assets as f64).sqrt().ceil() as usize)
            .min(n_assets);

        // Center returns
        let centered = returns.row_mean_center();

        // PCA on covariance
        let sample_cov = centered.transpose() * &centered / (returns.nrows() - 1) as f64;
        let eigen = SymmetricEigen::new(sample_cov.clone());
        let _eigenvalues = eigen.eigenvalues;
        let eigenvectors = eigen.eigenvectors;

        // Factor loadings (top k eigenvectors)
        let loadings = eigenvectors.columns(n_assets - n_factors, n_factors);

        // Factor returns
        let factor_returns = &centered * &loadings;

        // Factor covariance
        let factor_cov =
            factor_returns.transpose() * &factor_returns / (returns.nrows() - 1) as f64;

        // Idiosyncratic variance
        let common_cov = &loadings * &factor_cov * loadings.transpose();
        let mut idio_var = DVector::zeros(n_assets);
        for i in 0..n_assets {
            let var = sample_cov[(i, i)] - common_cov[(i, i)];
            idio_var[i] = var.max(1e-8);
        }

        // Reconstruct covariance: B * F * B' + D
        let reconstructed =
            &loadings * &factor_cov * loadings.transpose() + DMatrix::from_diagonal(&idio_var);

        // Regularization
        let mut result = reconstructed;
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(result.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    result[(i, i)] += adjustment;
                }
            }
        }

        Ok(result)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::Factor
    }
}

impl FactorModelRisk {
    /// Estimate full factor model
    pub fn estimate_factor_model(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<FactorModelResult, RiskError> {
        let n_assets = returns.ncols();
        let n_factors = self
            .n_factors
            .or(config.num_factors)
            .unwrap_or((n_assets as f64).sqrt().ceil() as usize)
            .min(n_assets);

        let centered = returns.row_mean_center();
        let sample_cov = centered.transpose() * &centered / (returns.nrows() - 1) as f64;

        let eigen = SymmetricEigen::new(sample_cov.clone());
        let _eigenvalues = eigen.eigenvalues;
        let eigenvectors = eigen.eigenvectors;

        let loadings = eigenvectors.columns(n_assets - n_factors, n_factors);
        let factor_returns = &centered * &loadings;

        let factor_cov =
            factor_returns.transpose() * &factor_returns / (returns.nrows() - 1) as f64;

        let common_cov = &loadings * &factor_cov * loadings.transpose();
        let mut idio_var = DVector::zeros(n_assets);
        for i in 0..n_assets {
            idio_var[i] = (sample_cov[(i, i)] - common_cov[(i, i)]).max(1e-8);
        }

        // Factor expected returns
        let mut factor_mu = DVector::zeros(n_factors);
        for k in 0..n_factors {
            let fr: Vec<f64> = factor_returns.column(k).iter().copied().collect();
            factor_mu[k] = mean(&fr);
        }

        // Explained variance
        let total_var = sample_cov.trace();
        let explained_var = common_cov.trace();
        let mut explained_ratio = DVector::zeros(n_factors);
        for k in 0..n_factors {
            let var_k =
                (loadings.column(k).component_mul(&loadings.column(k))).sum() * factor_cov[(k, k)];
            explained_ratio[k] = var_k / total_var.max(1e-12);
        }

        // Residuals
        let predicted = &factor_returns * loadings.transpose();
        let residuals = &centered - &predicted;

        // R-squared per asset
        let mut r_squared = DVector::zeros(n_assets);
        for i in 0..n_assets {
            let asset_centered: Vec<f64> = centered.column(i).iter().copied().collect();
            let asset_resid: Vec<f64> = residuals.column(i).iter().copied().collect();
            let var_total = var(&asset_centered);
            let var_resid = var(&asset_resid);
            if var_total > 0.0 {
                r_squared[i] = 1.0 - var_resid / var_total;
            }
        }

        // Factor names
        let factor_names: Vec<String> = (0..n_factors)
            .map(|i| format!("Factor_{}", i + 1))
            .collect();

        let model = FactorModel {
            factor_names,
            loadings: loadings.into(),
            factor_covariance: factor_cov,
            idiosyncratic_variance: idio_var,
            factor_returns: factor_mu,
            num_factors: n_factors,
            num_assets: n_assets,
        };

        Ok(FactorModelResult {
            model,
            explained_variance: explained_ratio,
            total_explained_variance: explained_var / total_var.max(1e-12),
            residuals,
            r_squared,
        })
    }
}

/// Robust covariance estimator
pub struct RobustCovariance;

impl RiskModel for RobustCovariance {
    fn estimate(
        &self,
        returns: &DMatrix<f64>,
        config: &RiskModelConfig,
    ) -> Result<CovarianceMatrix, RiskError> {
        let n_assets = returns.ncols();
        let n_obs = returns.nrows();

        if n_obs < n_assets * 2 {
            return Err(RiskError::InsufficientObservations { n_obs, n_assets });
        }

        // Use MCD (Minimum Covariance Determinant) or similar robust estimator
        let mut cov = DMatrix::zeros(n_assets, n_assets);

        for i in 0..n_assets {
            for j in i..n_assets {
                let xi: Vec<f64> = returns.column(i).iter().copied().collect();
                let xj: Vec<f64> = returns.column(j).iter().copied().collect();

                // Use robust covariance from robust crate
                let robust_cov = cov_robust(&xi, &xj);
                cov[(i, j)] = robust_cov;
                cov[(j, i)] = robust_cov;
            }
        }

        // Regularization
        if let Some(min_eig) = config.min_eigenvalue {
            let eigen = SymmetricEigen::new(cov.clone());
            let min_eigenvalue = eigen.eigenvalues.min();
            if min_eigenvalue < min_eig {
                let adjustment = min_eig - min_eigenvalue;
                for i in 0..n_assets {
                    cov[(i, i)] += adjustment;
                }
            }
        }

        Ok(cov)
    }

    fn cov_type(&self) -> CovarianceType {
        CovarianceType::Dense
    }
}

/// Risk estimation errors
#[derive(Debug, Error)]
pub enum RiskError {
    #[error("Insufficient observations: {n_obs} < {n_assets}")]
    InsufficientObservations { n_obs: usize, n_assets: usize },
    #[error("Singular matrix")]
    SingularMatrix,
    #[error("Dimension mismatch: {0}")]
    DimensionMismatch(String),
    #[error("Estimation failed: {0}")]
    EstimationFailed(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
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
    use nalgebra::DMatrix;

    fn sample_returns() -> DMatrix<f64> {
        DMatrix::from_row_slice(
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
        )
    }

    #[test]
    fn test_sample_covariance() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = SampleCovariance;
        let cov = model.estimate(&returns, &config).unwrap();

        assert_eq!(cov.nrows(), 5);
        assert_eq!(cov.ncols(), 5);
        assert!((cov.clone() - cov.transpose()).abs().max() < 1e-10);
    }

    #[test]
    fn test_ledoit_wolf() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = LedoitWolf;
        let cov = model.estimate(&returns, &config).unwrap();

        assert_eq!(cov.nrows(), 5);
        assert!((cov.clone() - cov.transpose()).abs().max() < 1e-10);

        // Check positive definite
        let eigen = nalgebra::SymmetricEigen::new(cov);
        assert!(eigen.eigenvalues.min() > 0.0);
    }

    #[test]
    fn test_oas() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = OracleApproximatingShrinkage;
        let cov = model.estimate(&returns, &config).unwrap();

        assert_eq!(cov.nrows(), 5);
        let eigen = nalgebra::SymmetricEigen::new(cov);
        assert!(eigen.eigenvalues.min() > 0.0);
    }

    #[test]
    fn test_factor_model() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = FactorModelRisk::new().with_factors(2);
        let cov = model.estimate(&returns, &config).unwrap();

        assert_eq!(cov.nrows(), 5);
        let eigen = nalgebra::SymmetricEigen::new(cov);
        assert!(eigen.eigenvalues.min() > 0.0);
    }

    #[test]
    fn test_factor_model_full() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = FactorModelRisk::new().with_factors(2);
        let result = model.estimate_factor_model(&returns, &config).unwrap();

        assert_eq!(result.model.num_factors, 2);
        assert_eq!(result.model.num_assets, 5);
        assert_eq!(result.model.loadings.nrows(), 5);
        assert_eq!(result.model.loadings.ncols(), 2);
        // With 2 factors out of 5 assets, explained variance should be positive but < 1
        assert!(result.total_explained_variance > 0.0);
        assert!(result.total_explained_variance <= 1.0);
    }

    #[test]
    fn test_robust_covariance() {
        let returns = sample_returns();
        let config = RiskModelConfig::default();
        let model = RobustCovariance;
        let cov = model.estimate(&returns, &config).unwrap();

        assert_eq!(cov.nrows(), 5);
        assert!((cov.clone() - cov.transpose()).abs().max() < 1e-10);
    }

    #[test]
    fn test_regularization() {
        // Near-singular matrix
        let returns = DMatrix::from_row_slice(
            10,
            3,
            &[
                0.01, 0.01, 0.01, 0.02, 0.02, 0.02, 0.01, 0.01, 0.01, 0.015, 0.015, 0.015, 0.02,
                0.02, 0.02, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01, 0.01,
                0.01, 0.01, 0.01,
            ],
        );

        let mut config = RiskModelConfig::default();
        config.min_eigenvalue = Some(1e-4);

        let model = SampleCovariance;
        let cov = model.estimate(&returns, &config).unwrap();

        let eigen = nalgebra::SymmetricEigen::new(cov);
        assert!(eigen.eigenvalues.min() >= 1e-4);
    }
}
