//! Probability distributions module.
//!
//! This module provides common probability distributions with PDF, CDF,
//! and quantile (inverse CDF) functions.

use crate::stats::errors::{StatisticalError, StatsResult};
use statrs::function::erf::erfc_inv;
use std::f64::consts::{PI, SQRT_2};

/// Standard normal distribution functions.
pub struct Normal;

impl Normal {
    /// Probability density function (PDF) of standard normal.
    pub fn pdf(x: f64) -> f64 {
        (-x * x / 2.0).exp() / (2.0 * PI).sqrt()
    }

    /// Cumulative distribution function (CDF) of standard normal.
    pub fn cdf(x: f64) -> f64 {
        0.5 * (1.0 + libm::erf(x / SQRT_2))
    }

    /// Quantile function (inverse CDF) of standard normal.
    /// Uses statrs' erfc_inv for high accuracy: Φ⁻¹(p) = -√2 * erfc_inv(2p)
    pub fn quantile(p: f64) -> StatsResult<f64> {
        if !(0.0..=1.0).contains(&p) {
            return Err(StatisticalError::invalid_probability(p));
        }

        // Handle edge cases
        if p <= 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        if p >= 1.0 {
            return Ok(f64::INFINITY);
        }

        // Use statrs' erfc_inv: Φ⁻¹(p) = -√2 * erfc_inv(2p)
        // erfc_inv is the inverse complementary error function
        // For p in (0, 1), 2p is in (0, 2), and erfc_inv(2p) gives the correct quantile
        Ok(-SQRT_2 * erfc_inv(2.0 * p))
    }
}

/// General normal distribution with mean and standard deviation.
pub struct NormalDist {
    mu: f64,
    sigma: f64,
}

impl NormalDist {
    /// Create a new normal distribution.
    pub fn new(mu: f64, sigma: f64) -> StatsResult<Self> {
        if sigma <= 0.0 {
            return Err(StatisticalError::invalid_parameter(
                "sigma",
                "Standard deviation must be positive",
            ));
        }
        Ok(Self { mu, sigma })
    }

    /// Get the mean.
    pub fn mean(&self) -> f64 {
        self.mu
    }

    /// Get the standard deviation.
    pub fn std(&self) -> f64 {
        self.sigma
    }

    /// PDF at x.
    pub fn pdf(&self, x: f64) -> f64 {
        Normal::pdf((x - self.mu) / self.sigma) / self.sigma
    }

    /// CDF at x.
    pub fn cdf(&self, x: f64) -> f64 {
        Normal::cdf((x - self.mu) / self.sigma)
    }

    /// Quantile (inverse CDF) at probability p.
    pub fn quantile(&self, p: f64) -> StatsResult<f64> {
        Normal::quantile(p).map(|z| self.mu + self.sigma * z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normal_pdf() {
        // PDF at mean should be 1/sqrt(2π)
        let pdf_at_zero = Normal::pdf(0.0);
        assert!((pdf_at_zero - 1.0 / (2.0 * PI).sqrt()).abs() < 1e-10);

        // PDF should be symmetric
        assert!((Normal::pdf(1.0) - Normal::pdf(-1.0)).abs() < 1e-10);
    }

    #[test]
    fn test_normal_cdf() {
        // CDF at mean should be 0.5
        assert!((Normal::cdf(0.0) - 0.5).abs() < 1e-10);

        // CDF should go to 0 and 1 at extremes
        assert!(Normal::cdf(-10.0) < 1e-10);
        assert!(Normal::cdf(10.0) > 1.0 - 1e-10);
    }

    #[test]
    fn test_normal_quantile() {
        // Quantile at 0.5 should be 0
        assert!((Normal::quantile(0.5).unwrap() - 0.0).abs() < 1e-10);

        // Common quantiles
        let q95 = Normal::quantile(0.95).unwrap();
        eprintln!("q95 = {}", q95);
        assert!((q95 - 1.6448536269514722).abs() < 1e-6);

        let q975 = Normal::quantile(0.975).unwrap();
        eprintln!("q975 = {}", q975);
        assert!((q975 - 1.959963984540054).abs() < 1e-6);

        // Symmetry
        let q025 = Normal::quantile(0.025).unwrap();
        eprintln!("q025 = {}", q025);
        assert!((q025 + q975).abs() < 1e-10);
    }

    #[test]
    fn test_normal_dist() {
        let dist = NormalDist::new(10.0, 2.0).unwrap();
        assert_eq!(dist.mean(), 10.0);
        assert_eq!(dist.std(), 2.0);

        // PDF at mean
        let pdf = dist.pdf(10.0);
        assert!((pdf - 1.0 / (2.0 * PI).sqrt() / 2.0).abs() < 1e-10);

        // Quantile
        let q = dist.quantile(0.95).unwrap();
        assert!((q - (10.0 + 2.0 * 1.6448536269514722)).abs() < 1e-6);
    }

    #[test]
    fn test_edge_cases() {
        // Quantile at boundaries
        assert_eq!(Normal::quantile(0.0).unwrap(), f64::NEG_INFINITY);
        assert_eq!(Normal::quantile(1.0).unwrap(), f64::INFINITY);

        // Invalid probability
        assert!(Normal::quantile(-0.1).is_err());
        assert!(Normal::quantile(1.1).is_err());

        // Invalid sigma
        assert!(NormalDist::new(0.0, 0.0).is_err());
        assert!(NormalDist::new(0.0, -1.0).is_err());
    }
}
