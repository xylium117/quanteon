//! Statistical hypothesis testing module.
//!
//! This module provides implementations of common statistical hypothesis tests
//! with a focus on numerical correctness, proper handling of edge cases,
//! and clear documentation of assumptions and limitations.

use crate::stats::errors::{StatisticalError, StatsResult};
use crate::stats::traits::{
    validate_confidence_level, validate_dof, validate_finite, validate_min_length,
    validate_non_empty,
};
use num_traits::Float;
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use statrs::function::gamma::gamma_lr;

// Re-export test types for public API (from stats::t_test and stats::ks_test modules)
pub use crate::stats::ks_test::*;
pub use crate::stats::t_test::*;
// TODO: Implement chi2_test and normality_test
// pub use self::chi2_test::*;
// pub use self::normality_test::*;

/// Common test result structure for hypothesis tests.
#[derive(Debug, Clone, PartialEq)]
pub struct TestResult {
    /// The test statistic value.
    pub statistic: f64,
    /// The p-value for the test.
    pub p_value: f64,
    /// Degrees of freedom (if applicable).
    pub degrees_of_freedom: Option<f64>,
    /// Critical values for common significance levels.
    pub critical_values: Option<CriticalValues>,
    /// Confidence interval (if applicable).
    pub confidence_interval: Option<(f64, f64)>,
    /// Effect size (if applicable).
    pub effect_size: Option<f64>,
    /// Alternative hypothesis description.
    pub alternative: Alternative,
    /// Test name for identification.
    pub test_name: &'static str,
}

/// Critical values for two-sided tests at common alpha levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CriticalValues {
    /// Critical value at alpha = 0.10 (90% confidence).
    pub alpha_010: f64,
    /// Critical value at alpha = 0.05 (95% confidence).
    pub alpha_005: f64,
    /// Critical value at alpha = 0.01 (99% confidence).
    pub alpha_001: f64,
}

/// Alternative hypothesis specification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alternative {
    /// Two-sided: parameter != null_value
    TwoSided,
    /// One-sided: parameter < null_value
    Less,
    /// One-sided: parameter > null_value
    Greater,
}

impl Alternative {
    /// Compute two-sided p-value from one-sided p-value.
    fn two_sided_p(one_sided_p: f64) -> f64 {
        2.0 * one_sided_p.min(1.0 - one_sided_p)
    }

    /// Compute p-value from CDF value based on alternative hypothesis.
    fn p_value_from_cdf<T: ContinuousCDF<f64, f64>>(&self, dist: &T, stat: f64) -> f64 {
        let cdf = dist.cdf(stat);
        match self {
            Alternative::TwoSided => Self::two_sided_p(cdf),
            Alternative::Less => cdf,
            Alternative::Greater => 1.0 - cdf,
        }
    }

    /// Compute p-value from survival function (upper tail).
    fn p_value_from_sf<T: ContinuousCDF<f64, f64>>(&self, dist: &T, stat: f64) -> f64 {
        let sf = 1.0 - dist.cdf(stat);
        match self {
            Alternative::TwoSided => Self::two_sided_p(sf),
            Alternative::Less => 1.0 - sf,
            Alternative::Greater => sf,
        }
    }
}

impl TestResult {
    /// Create a new test result.
    pub fn new(
        statistic: f64,
        p_value: f64,
        alternative: Alternative,
        test_name: &'static str,
    ) -> Self {
        Self {
            statistic,
            p_value,
            degrees_of_freedom: None,
            critical_values: None,
            confidence_interval: None,
            effect_size: None,
            alternative,
            test_name,
        }
    }

    /// Set degrees of freedom.
    pub fn with_dof(mut self, dof: f64) -> Self {
        self.degrees_of_freedom = Some(dof);
        self
    }

    /// Set critical values.
    pub fn with_critical_values(mut self, critical: CriticalValues) -> Self {
        self.critical_values = Some(critical);
        self
    }

    /// Set confidence interval.
    pub fn with_confidence_interval(mut self, ci: (f64, f64)) -> Self {
        self.confidence_interval = Some(ci);
        self
    }

    /// Set effect size.
    pub fn with_effect_size(mut self, effect: f64) -> Self {
        self.effect_size = Some(effect);
        self
    }

    /// Check if null hypothesis is rejected at given alpha.
    pub fn reject(&self, alpha: f64) -> bool {
        self.p_value < alpha
    }

    /// Get degrees of freedom (if applicable).
    pub fn dof(&self) -> Option<f64> {
        self.degrees_of_freedom
    }

    /// Get a human-readable summary.
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        parts.push(format!("{} test", self.test_name));
        parts.push(format!("statistic = {:.4}", self.statistic));
        parts.push(format!("p-value = {:.4}", self.p_value));
        if let Some(dof) = self.degrees_of_freedom {
            parts.push(format!("df = {:.1}", dof));
        }
        parts.push(format!("alternative = {:?}", self.alternative));
        if let Some(ci) = self.confidence_interval {
            parts.push(format!("95% CI = [{:.4}, {:.4}]", ci.0, ci.1));
        }
        if let Some(es) = self.effect_size {
            parts.push(format!("effect size = {:.4}", es));
        }
        parts.join(", ")
    }
}

/// Compute Cohen's d effect size for two-sample comparison.
pub fn cohens_d(x: &[f64], y: &[f64], equal_var: bool) -> f64 {
    let nx = x.len() as f64;
    let ny = y.len() as f64;

    let mean_x: f64 = x.iter().sum::<f64>() / nx;
    let mean_y: f64 = y.iter().sum::<f64>() / ny;

    let var_x: f64 = x.iter().map(|&v| (v - mean_x).powi(2)).sum::<f64>() / (nx - 1.0);
    let var_y: f64 = y.iter().map(|&v| (v - mean_y).powi(2)).sum::<f64>() / (ny - 1.0);

    let pooled_sd = if equal_var {
        let pooled_var = ((nx - 1.0) * var_x + (ny - 1.0) * var_y) / (nx + ny - 2.0);
        pooled_var.sqrt()
    } else {
        // Hedge's g uses pooled SD even for unequal variances
        let pooled_var = ((nx - 1.0) * var_x + (ny - 1.0) * var_y) / (nx + ny - 2.0);
        pooled_var.sqrt()
    };

    if pooled_sd == 0.0 {
        0.0
    } else {
        (mean_x - mean_y) / pooled_sd
    }
}

/// Compute Hedge's g (bias-corrected Cohen's d).
pub fn hedges_g(x: &[f64], y: &[f64], equal_var: bool) -> f64 {
    let d = cohens_d(x, y, equal_var);
    let n = x.len() + y.len();
    // Correction factor J = 1 - 3/(4*df - 1)
    let df = if equal_var {
        x.len() + y.len() - 2
    } else {
        // Welch-Satterthwaite approximation
        let nx = x.len() as f64;
        let ny = y.len() as f64;
        let var_x: f64 = x
            .iter()
            .map(|&v| (v - x.iter().sum::<f64>() / nx).powi(2))
            .sum::<f64>()
            / (nx - 1.0);
        let var_y: f64 = y
            .iter()
            .map(|&v| (v - y.iter().sum::<f64>() / ny).powi(2))
            .sum::<f64>()
            / (ny - 1.0);
        let num = (var_x / nx + var_y / ny).powi(2);
        let den = (var_x / nx).powi(2) / (nx - 1.0) + (var_y / ny).powi(2) / (ny - 1.0);
        (num / den) as usize
    };
    let j = 1.0 - 3.0 / (4.0 * df as f64 - 1.0);
    d * j
}

/// Compute Cohen's d for one-sample or paired test.
pub fn cohens_d_onesample(diffs: &[f64]) -> f64 {
    let n = diffs.len() as f64;
    let mean = diffs.iter().sum::<f64>() / n;
    let sd = (diffs.iter().map(|&v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    if sd == 0.0 {
        0.0
    } else {
        mean / sd
    }
}

#[cfg(test)]
mod tests_common {
    use super::*;
    use approx::assert_relative_eq;

    #[test]
    fn test_test_result_new() {
        let result = TestResult::new(2.5, 0.02, Alternative::TwoSided, "Test");
        assert_eq!(result.statistic, 2.5);
        assert_eq!(result.p_value, 0.02);
        assert_eq!(result.alternative, Alternative::TwoSided);
        assert_eq!(result.test_name, "Test");
    }

    #[test]
    fn test_test_result_reject() {
        let result = TestResult::new(2.5, 0.02, Alternative::TwoSided, "Test");
        assert!(result.reject(0.05));
        assert!(!result.reject(0.01));
    }

    #[test]
    fn test_test_result_summary() {
        let result = TestResult::new(2.5, 0.02, Alternative::TwoSided, "t-test")
            .with_dof(10.0)
            .with_confidence_interval((0.5, 2.5))
            .with_effect_size(0.8);
        let summary = result.summary();
        assert!(summary.contains("t-test"));
        assert!(summary.contains("2.5000"));
        assert!(summary.contains("0.0200"));
        assert!(summary.contains("df = 10.0"));
        assert!(summary.contains("CI = [0.5000, 2.5000]"));
        assert!(summary.contains("effect size = 0.8000"));
    }

    #[test]
    fn test_alternative_two_sided_p() {
        assert_relative_eq!(Alternative::two_sided_p(0.025), 0.05);
        assert_relative_eq!(Alternative::two_sided_p(0.975), 0.05);
        assert_relative_eq!(Alternative::two_sided_p(0.5), 1.0);
        assert_relative_eq!(Alternative::two_sided_p(0.0), 0.0);
        assert_relative_eq!(Alternative::two_sided_p(1.0), 0.0);
    }

    #[test]
    fn test_cohens_d_basic() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 3.0, 4.0, 5.0, 6.0];
        let d = cohens_d(&x, &y, true);
        // mean_x=3, mean_y=4, pooled_var=2.5, pooled_sd=sqrt(2.5)=1.581
        // d = (3-4)/1.581 = -0.632
        assert_relative_eq!(d, -0.632455532, epsilon = 1e-6);
    }

    #[test]
    fn test_cohens_d_zero_var() {
        let x = [5.0, 5.0, 5.0];
        let y = [5.0, 5.0, 5.0];
        let d = cohens_d(&x, &y, true);
        assert_eq!(d, 0.0);
    }

    #[test]
    fn test_cohens_d_onesample() {
        let diffs = [1.0, 2.0, 3.0];
        let d = cohens_d_onesample(&diffs);
        assert_relative_eq!(d, 2.0 / 1.0, epsilon = 1e-10); // mean=2, sd=1
    }

    #[test]
    fn test_hedges_g_basic() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.0, 3.0, 4.0, 5.0, 6.0];
        let g = hedges_g(&x, &y, true);
        // d = -0.632455532, df=8, J = 1 - 3/(32-1) = 28/31 = 0.9032258
        // g = d * J = -0.632455532 * 0.9032258 = -0.57125
        assert_relative_eq!(g, -0.57125, epsilon = 1e-5);
    }
}
