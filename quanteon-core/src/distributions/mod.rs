//! Probability Distribution System
//!
//! This module provides a comprehensive collection of probability distributions
//! with support for probability density/mass functions, cumulative distribution
//! functions, quantile functions, random sampling, moment calculations, and
//! maximum likelihood parameter estimation.

pub mod params;
pub mod continuous;
pub mod discrete;
pub mod composite;

use crate::distributions::params::ParameterError;
use rand::Rng;
use serde::{Deserialize, Serialize};
use std::fmt::Debug;
use thiserror::Error;

/// Errors that can occur when working with distributions.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum DistributionError {
    #[error("Invalid parameters: {0}")]
    InvalidParameters(#[from] ParameterError),

    #[error("Numerical error in {operation}: {message}")]
    NumericalError { operation: &'static str, message: String },

    #[error("Distribution {name} does not support {operation}")]
    UnsupportedOperation { name: &'static str, operation: &'static str },

    #[error("Fit failed: {reason}")]
    FitFailed { reason: String },

    #[error("Sample generation failed: {reason}")]
    SampleFailed { reason: String },
}

/// Core trait for all probability distributions.
///
/// This trait provides a unified interface for both continuous and discrete
/// distributions, supporting PDF/PMF, CDF, quantile functions, random sampling,
/// and moment calculations.
pub trait Distribution: Debug + Clone + Send + Sync {
    /// The type of parameters for this distribution.
    type Params: Debug + Clone + Send + Sync;

    /// Returns the name of this distribution.
    fn name(&self) -> &'static str;

    /// Returns the category of this distribution.
    fn category(&self) -> DistributionCategory {
        DistributionCategory::Continuous
    }

    /// Returns the support (valid domain) of this distribution.
    fn support(&self) -> Support;

    /// Validates the parameters for this distribution.
    fn validate_params(params: &Self::Params) -> Result<(), DistributionError>;

    /// Creates a new distribution instance from parameters.
    fn from_params(params: Self::Params) -> Result<Self, DistributionError>
    where
        Self: Sized;

    /// Probability density function (continuous) or probability mass function (discrete).
    fn pdf(&self, x: f64) -> f64;

    /// Log probability density/mass function.
    fn log_pdf(&self, x: f64) -> f64 {
        self.pdf(x).ln()
    }

    /// Cumulative distribution function.
    fn cdf(&self, x: f64) -> f64;

    /// Complementary CDF (survival function): 1 - CDF(x).
    fn sf(&self, x: f64) -> f64 {
        1.0 - self.cdf(x)
    }

    /// Log survival function.
    fn log_sf(&self, x: f64) -> f64 {
        self.sf(x).ln()
    }

    /// Quantile function (inverse CDF).
    fn quantile(&self, p: f64) -> Result<f64, DistributionError>;

    /// Random variate generation.
    fn sample<R: Rng + ?Sized>(&self, rng: &mut R) -> f64;

    /// Generates multiple samples.
    fn sample_n<R: Rng + ?Sized>(&self, rng: &mut R, n: usize) -> Vec<f64> {
        (0..n).map(|_| self.sample(rng)).collect()
    }

    /// Mean (expected value).
    fn mean(&self) -> f64;

    /// Variance.
    fn variance(&self) -> f64;

    /// Standard deviation.
    fn std_dev(&self) -> f64 {
        self.variance().sqrt()
    }

    /// Skewness (third standardized moment).
    fn skewness(&self) -> f64;

    /// Excess kurtosis (fourth standardized moment - 3).
    fn kurtosis(&self) -> f64;

    /// Entropy (differential entropy for continuous, Shannon entropy for discrete).
    fn entropy(&self) -> f64;

    /// Maximum likelihood estimation from data.
    fn fit(data: &[f64]) -> Result<Self::Params, DistributionError>
    where
        Self: Sized;

    /// Returns the parameters of this distribution.
    fn params(&self) -> &Self::Params;

    /// Returns the median (50th percentile).
    fn median(&self) -> f64 {
        self.quantile(0.5).unwrap_or(self.mean())
    }

    /// Returns the mode (most likely value).
    fn mode(&self) -> Option<f64> {
        None
    }
}

/// Category of a distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistributionCategory {
    Continuous,
    Discrete,
}

/// Support (domain) of a distribution.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Support {
    pub lower: f64,
    pub upper: f64,
    pub lower_inclusive: bool,
    pub upper_inclusive: bool,
}

impl Support {
    /// Support for distributions on the real line.
    pub fn real_line() -> Self {
        Self {
            lower: f64::NEG_INFINITY,
            upper: f64::INFINITY,
            lower_inclusive: false,
            upper_inclusive: false,
        }
    }

    /// Support for positive real numbers (0, ∞).
    pub fn positive_reals() -> Self {
        Self {
            lower: 0.0,
            upper: f64::INFINITY,
            lower_inclusive: false,
            upper_inclusive: false,
        }
    }

    /// Support for non-negative real numbers [0, ∞).
    pub fn non_negative_reals() -> Self {
        Self {
            lower: 0.0,
            upper: f64::INFINITY,
            lower_inclusive: true,
            upper_inclusive: false,
        }
    }

    /// Support for the unit interval [0, 1].
    pub fn unit_interval() -> Self {
        Self {
            lower: 0.0,
            upper: 1.0,
            lower_inclusive: true,
            upper_inclusive: true,
        }
    }

    /// Support for the open unit interval (0, 1).
    pub fn unit_interval_open() -> Self {
        Self {
            lower: 0.0,
            upper: 1.0,
            lower_inclusive: false,
            upper_inclusive: false,
        }
    }

    /// Support for a bounded interval [a, b].
    pub fn bounded(lower: f64, upper: f64) -> Self {
        Self {
            lower,
            upper,
            lower_inclusive: true,
            upper_inclusive: true,
        }
    }

    /// Support for a bounded interval (a, b).
    pub fn bounded_open(lower: f64, upper: f64) -> Self {
        Self {
            lower,
            upper,
            lower_inclusive: false,
            upper_inclusive: false,
        }
    }

    /// Support for integers in [min, max].
    pub fn integer_range(min: i64, max: i64) -> Self {
        Self {
            lower: min as f64,
            upper: max as f64,
            lower_inclusive: true,
            upper_inclusive: true,
        }
    }

    /// Support for non-negative integers [0, ∞).
    pub fn non_negative_integers() -> Self {
        Self {
            lower: 0.0,
            upper: f64::INFINITY,
            lower_inclusive: true,
            upper_inclusive: false,
        }
    }

    /// Checks if a value is within the support.
    pub fn contains(&self, x: f64) -> bool {
        let lower_ok = if self.lower_inclusive { x >= self.lower } else { x > self.lower };
        let upper_ok = if self.upper_inclusive { x <= self.upper } else { x < self.upper };
        lower_ok && upper_ok
    }
}

/// Trait for distributions that support parameter estimation via MLE.
pub trait MLEEstimation: Distribution {
    /// Estimates parameters from data using maximum likelihood.
    fn mle_fit(data: &[f64]) -> Result<Self::Params, DistributionError>
    where
        Self: Sized;

    /// Estimates parameters using method of moments.
    fn mom_fit(data: &[f64]) -> Result<Self::Params, DistributionError>
    where
        Self: Sized;
}

/// Trait for distributions that have a known moment generating function.
pub trait MomentGeneratingFunction: Distribution {
    /// Moment generating function M(t) = E[exp(tX)].
    fn mgf(&self, t: f64) -> f64;

    /// Log moment generating function.
    fn log_mgf(&self, t: f64) -> f64 {
        self.mgf(t).ln()
    }
}

/// Trait for distributions that have a known characteristic function.
pub trait CharacteristicFunction: Distribution {
    /// Characteristic function φ(t) = E[exp(itX)].
    fn cf(&self, t: f64) -> num_complex::Complex<f64>;
}

/// Re-export continuous distributions.
pub use continuous::*;

/// Re-export discrete distributions.
pub use discrete::*;

/// Re-export composite distributions.
pub use composite::*;

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_support_contains() {
        let support = Support::real_line();
        assert!(support.contains(0.0));
        assert!(support.contains(-100.0));
        assert!(support.contains(100.0));

        let support = Support::positive_reals();
        assert!(!support.contains(0.0));
        assert!(support.contains(0.5));
        assert!(support.contains(100.0));

        let support = Support::unit_interval();
        assert!(support.contains(0.0));
        assert!(support.contains(1.0));
        assert!(support.contains(0.5));
        assert!(!support.contains(-0.1));
        assert!(!support.contains(1.1));
    }

    #[test]
    fn test_support_bounded() {
        let support = Support::bounded(0.0, 10.0);
        assert!(support.contains(0.0));
        assert!(support.contains(10.0));
        assert!(support.contains(5.0));
        assert!(!support.contains(-0.1));
        assert!(!support.contains(10.1));
    }
}